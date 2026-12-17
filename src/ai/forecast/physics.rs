// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Physics forecasters (`TFM-R3-PHYSICS-FORECASTER`, `UMST_TIME_FM_PREDICTION.md` §3.2):
//! modal ring-down decay and clock drift unfolded via the costed coalgebraic solver
//! [`umst_math::solve_combinator::unfold`].
//!
//! Every horizon step debits at least the Landauer floor (`k_B T ln 2 * bits_per_step`)
//! through [`UnfoldStop`] and [`LandauerFloorMeter`], and returns an outward-widened interval
//! `[lower, upper]` guaranteed to enclose the simulated physical truth under the declared
//! parameter uncertainty bounds.

use ordered_float::NotNan;
use serde::{Deserialize, Serialize};
use std::fmt;
use umst_math::solve_combinator::{
    landauer_step_joules, unfold, CombinatorRefuse, EnergyBudget, EnergySpent,
    ProblemProgressWindow, ProblemTolerance, SolveOutcome, StepEnergyMeter, StrategyRung,
    UnfoldStop,
};

/// Definition (SI prefix nano = 10^-9): reciprocal parts-per-billion conversion factor.
const PPB_RECIPROCAL_SCALE: u32 = 1_000_000_000;

/// Policy (IEEE-754 outward interval rounding): ULP safety multiplier for forecast bounds.
const OUTWARD_ULP_SAFETY_MULTIPLIER: u32 = 8;

/// Definition (discrete step counter): denominator of the half-step convergence threshold
/// (`residual < 1 / 2` iff remaining steps `== 0`).
const DISCRETE_STEP_TOLERANCE_DENOM: u32 = 2;

/// Typed refusal for physics forecaster inputs or costed-unfold termination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicsForecastRefusal {
    /// One of the physical or horizon parameters is non-finite, negative, or out of domain.
    InvalidParameter {
        /// Parameter name.
        field: &'static str,
        /// Human-readable reason.
        detail: &'static str,
    },
    /// The supplied energy budget could not pay the Landauer cost of the full horizon.
    BudgetExhausted {
        /// Steps completed before exhaustion.
        completed_steps: usize,
        /// Requested horizon length.
        requested_steps: usize,
    },
    /// The coalgebraic unfold stalled before reaching the horizon.
    UnfoldStalled {
        /// Steps completed before stall.
        completed_steps: usize,
    },
    /// Underlying costed-unfold combinator refused the configuration.
    Combinator {
        /// Combinator refusal detail.
        detail: String,
    },
}

impl fmt::Display for PhysicsForecastRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter { field, detail } => {
                write!(f, "InvalidParameter({field}): {detail}")
            }
            Self::BudgetExhausted {
                completed_steps,
                requested_steps,
            } => write!(
                f,
                "BudgetExhausted: completed {completed_steps} of {requested_steps} steps"
            ),
            Self::UnfoldStalled { completed_steps } => {
                write!(f, "UnfoldStalled after {completed_steps} steps")
            }
            Self::Combinator { detail } => write!(f, "Combinator: {detail}"),
        }
    }
}

impl From<CombinatorRefuse> for PhysicsForecastRefusal {
    fn from(err: CombinatorRefuse) -> Self {
        Self::Combinator {
            detail: format!("{err:?}"),
        }
    }
}

/// Shared costed-unfold configuration for physics forecasters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CostedUnfoldConfig {
    /// Number of discrete forecast steps (`>= 1`).
    pub horizon_steps: usize,
    /// Step duration in seconds (`> 0`).
    pub dt_s: f64,
    /// Bath temperature in kelvin (`> 0`).
    pub temperature_k: f64,
    /// Available energy budget in joules (`> 0`).
    pub budget_j: f64,
    /// Irreversible bits erased per unfold step (`> 0`).
    pub bits_per_step: f64,
}

/// Parameters for modal ring-down envelope decay `A(t) = A_0 * exp(-gamma * t)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RingDownParams {
    /// Initial envelope amplitude (`> 0`).
    pub initial_amplitude: f64,
    /// Nominal exponential decay rate in `1/s` (`> 0`).
    pub damping_rate_per_s: f64,
    /// Symmetric uncertainty bound on `damping_rate_per_s` (`0 <= delta <= damping_rate_per_s`).
    pub damping_uncertainty_per_s: f64,
    /// Symmetric uncertainty bound on `initial_amplitude` (`0 <= delta <= initial_amplitude`).
    pub amplitude_uncertainty: f64,
}

/// Parameters for linear clock timing-error drift `e(t) = e_0 + drift_ppb * 1e-9 * t`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClockDriftParams {
    /// Initial timing error in seconds (finite).
    pub initial_error_s: f64,
    /// Nominal frequency drift in parts per billion (finite).
    pub drift_ppb: f64,
    /// Symmetric uncertainty bound on `drift_ppb` (`>= 0`).
    pub drift_uncertainty_ppb: f64,
    /// Symmetric uncertainty bound on `initial_error_s` (`>= 0`).
    pub initial_error_uncertainty_s: f64,
}

/// One forecast horizon step with point estimate and certified enclosing interval.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ForecastPoint {
    /// 1-based horizon step index.
    pub step: usize,
    /// Elapsed forecast time in seconds (`step * dt_s`).
    pub time_s: f64,
    /// Nominal physics prediction.
    pub point: f64,
    /// Certified lower bound (`<= point`).
    pub lower: f64,
    /// Certified upper bound (`>= point`).
    pub upper: f64,
}

impl ForecastPoint {
    /// True iff `truth` is finite and lies inside `[self.lower, self.upper]`.
    #[must_use]
    pub fn contains_truth(&self, truth: f64) -> bool {
        truth.is_finite() && truth >= self.lower && truth <= self.upper
    }
}

/// Complete output of a costed physics-forecaster unfold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicsForecastTrajectory {
    /// Predicted horizon points (`len == cfg.horizon_steps`).
    pub steps: Vec<ForecastPoint>,
    /// Number of Landauer-priced steps debited by `unfold`.
    pub steps_debited: u64,
    /// Certified Landauer floor per step in joules (`k_B T ln 2 * bits_per_step`).
    pub landauer_step_floor_j: f64,
    /// Total energy debited across the horizon (`steps_debited * landauer_step_floor_j`).
    pub total_energy_j: f64,
}

#[derive(Clone)]
struct UnfoldCarrier {
    completed: usize,
    horizon: usize,
    steps: Vec<ForecastPoint>,
}

fn validate_config(cfg: &CostedUnfoldConfig) -> Result<(UnfoldStop, f64), PhysicsForecastRefusal> {
    if cfg.horizon_steps == 0 {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "horizon_steps",
            detail: "horizon must be at least 1 step",
        });
    }
    if !cfg.dt_s.is_finite() || cfg.dt_s <= 0.0 {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "dt_s",
            detail: "step duration must be finite and positive",
        });
    }
    let budget = EnergyBudget::from_joules_at(cfg.budget_j, cfg.temperature_k)?;
    let half_step_tol = 1.0 / f64::from(DISCRETE_STEP_TOLERANCE_DENOM);
    let tolerance = ProblemTolerance::from_problem(1.0, half_step_tol)?;
    let window = ProblemProgressWindow::from_krylov_restart(1)?;
    let stop = UnfoldStop::new(tolerance, budget, window, cfg.bits_per_step)?;
    let floor_j = landauer_step_joules(budget.temperature_k(), stop.bits_per_step())?
        .ucrs_ledger_joules()?
        .into_inner();
    Ok((stop, floor_j))
}

#[derive(Clone, Copy, Debug, Default)]
struct LandauerFloorMeter;

impl StepEnergyMeter for LandauerFloorMeter {
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let value = step()?;
        Ok((value, EnergySpent::absent()))
    }
}

fn run_costed_unfold<StepFn>(
    cfg: &CostedUnfoldConfig,
    mut step_point: StepFn,
) -> Result<PhysicsForecastTrajectory, PhysicsForecastRefusal>
where
    StepFn: FnMut(usize, f64) -> Result<ForecastPoint, PhysicsForecastRefusal>,
{
    let (stop, floor_j) = validate_config(cfg)?;
    let initial = UnfoldCarrier {
        completed: 0,
        horizon: cfg.horizon_steps,
        steps: Vec::with_capacity(cfg.horizon_steps),
    };

    let residual_of = |s: &UnfoldCarrier| -> Result<NotNan<f64>, CombinatorRefuse> {
        let rem = s.horizon.saturating_sub(s.completed) as f64;
        NotNan::new(rem).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
    };

    let dt_s = cfg.dt_s;
    let step_fn =
        |s: &UnfoldCarrier, _rung: StrategyRung| -> Result<UnfoldCarrier, CombinatorRefuse> {
            let next_step = s.completed + 1;
            let t = (next_step as f64) * dt_s;
            let pt = step_point(next_step, t).map_err(|_| CombinatorRefuse::NonFiniteQuantity)?;
            let mut next_steps = s.steps.clone();
            next_steps.push(pt);
            Ok(UnfoldCarrier {
                completed: next_step,
                horizon: s.horizon,
                steps: next_steps,
            })
        };

    let meter = LandauerFloorMeter;
    let outcome = unfold(initial, residual_of, step_fn, stop, &meter)?;
    match outcome {
        SolveOutcome::Converged { x, .. } => {
            let steps_debited = x.completed as u64;
            let total_energy_j = (steps_debited as f64) * floor_j;
            Ok(PhysicsForecastTrajectory {
                steps: x.steps,
                steps_debited,
                landauer_step_floor_j: floor_j,
                total_energy_j,
            })
        }
        SolveOutcome::BudgetSpent { best, .. } => Err(PhysicsForecastRefusal::BudgetExhausted {
            completed_steps: best.completed,
            requested_steps: cfg.horizon_steps,
        }),
        SolveOutcome::Stalled { best, .. } => Err(PhysicsForecastRefusal::UnfoldStalled {
            completed_steps: best.completed,
        }),
    }
}

/// Forecast modal ring-down decay `A(t) = A_0 * exp(-gamma * t)` using the costed solver unfold.
pub fn forecast_ring_down(
    params: &RingDownParams,
    cfg: &CostedUnfoldConfig,
) -> Result<PhysicsForecastTrajectory, PhysicsForecastRefusal> {
    if !params.initial_amplitude.is_finite() || params.initial_amplitude <= 0.0 {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "initial_amplitude",
            detail: "initial amplitude must be finite and positive",
        });
    }
    if !params.damping_rate_per_s.is_finite() || params.damping_rate_per_s <= 0.0 {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "damping_rate_per_s",
            detail: "damping rate must be finite and positive",
        });
    }
    if !params.damping_uncertainty_per_s.is_finite()
        || params.damping_uncertainty_per_s < 0.0
        || params.damping_uncertainty_per_s > params.damping_rate_per_s
    {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "damping_uncertainty_per_s",
            detail: "damping uncertainty must lie in [0, damping_rate_per_s]",
        });
    }
    if !params.amplitude_uncertainty.is_finite()
        || params.amplitude_uncertainty < 0.0
        || params.amplitude_uncertainty > params.initial_amplitude
    {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "amplitude_uncertainty",
            detail: "amplitude uncertainty must lie in [0, initial_amplitude]",
        });
    }

    let a_nom = params.initial_amplitude;
    let a_lo = params.initial_amplitude - params.amplitude_uncertainty;
    let a_hi = params.initial_amplitude + params.amplitude_uncertainty;
    let g_nom = params.damping_rate_per_s;
    let g_fast = params.damping_rate_per_s + params.damping_uncertainty_per_s;
    let g_slow = params.damping_rate_per_s - params.damping_uncertainty_per_s;
    let pad_factor = f64::from(OUTWARD_ULP_SAFETY_MULTIPLIER) * f64::EPSILON;

    run_costed_unfold(cfg, |step, t| {
        let point = a_nom * (-g_nom * t).exp();
        let raw_lo = a_lo * (-g_fast * t).exp() * (1.0 - pad_factor);
        let raw_hi = a_hi * (-g_slow * t).exp() * (1.0 + pad_factor);
        let lower = if raw_lo < 0.0 { 0.0 } else { raw_lo };
        let upper = if raw_hi < point { point } else { raw_hi };
        if !point.is_finite() || !lower.is_finite() || !upper.is_finite() {
            return Err(PhysicsForecastRefusal::InvalidParameter {
                field: "horizon_steps",
                detail: "non-finite ring-down envelope at horizon step",
            });
        }
        Ok(ForecastPoint {
            step,
            time_s: t,
            point,
            lower,
            upper,
        })
    })
}

/// Forecast clock timing-error drift `e(t) = e_0 + drift_ppb * 1e-9 * t` using the costed solver
/// unfold (matching `umst-ucrs` `LocalClock::predicted_error_at`).
pub fn forecast_clock_drift(
    params: &ClockDriftParams,
    cfg: &CostedUnfoldConfig,
) -> Result<PhysicsForecastTrajectory, PhysicsForecastRefusal> {
    if !params.initial_error_s.is_finite() {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "initial_error_s",
            detail: "initial timing error must be finite",
        });
    }
    if !params.drift_ppb.is_finite() {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "drift_ppb",
            detail: "clock drift must be finite",
        });
    }
    if !params.drift_uncertainty_ppb.is_finite() || params.drift_uncertainty_ppb < 0.0 {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "drift_uncertainty_ppb",
            detail: "drift uncertainty must be finite and non-negative",
        });
    }
    if !params.initial_error_uncertainty_s.is_finite() || params.initial_error_uncertainty_s < 0.0 {
        return Err(PhysicsForecastRefusal::InvalidParameter {
            field: "initial_error_uncertainty_s",
            detail: "initial error uncertainty must be finite and non-negative",
        });
    }

    let ppb_scale = 1.0 / f64::from(PPB_RECIPROCAL_SCALE);
    let e0 = params.initial_error_s;
    let de0 = params.initial_error_uncertainty_s;
    let d_nom = params.drift_ppb * ppb_scale;
    let d_lo = (params.drift_ppb - params.drift_uncertainty_ppb) * ppb_scale;
    let d_hi = (params.drift_ppb + params.drift_uncertainty_ppb) * ppb_scale;
    let ulp_mult = f64::from(OUTWARD_ULP_SAFETY_MULTIPLIER) * f64::EPSILON;

    run_costed_unfold(cfg, |step, t| {
        let point = e0 + d_nom * t;
        let raw_lo = (e0 - de0) + d_lo * t;
        let raw_hi = (e0 + de0) + d_hi * t;
        let mag = raw_lo.abs() + raw_hi.abs() + 1.0;
        let pad = mag * ulp_mult;
        let lower = raw_lo - pad;
        let upper = raw_hi + pad;
        if !point.is_finite() || !lower.is_finite() || !upper.is_finite() {
            return Err(PhysicsForecastRefusal::InvalidParameter {
                field: "horizon_steps",
                detail: "non-finite clock drift at horizon step",
            });
        }
        Ok(ForecastPoint {
            step,
            time_s: t,
            point,
            lower,
            upper,
        })
    })
}
