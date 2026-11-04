// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reversible unfold steps: zero erasure and an inverse (cell UNFOLD-REVERSIBLE-STEP, law L11 of
//! `workspace/docs/blueprints/UMST_UNFOLD_CROSS_DOMAIN.md`).
//!
//! The combinator's floor [`landauer_step_joules`] refuses `bits ≤ 0` (`NonPositiveBits`), so a reversible step,
//! which erases nothing, cannot run under [`crate::solve_combinator::UnfoldStop`]. The floor rule is corrected
//! here as a function of [`ErasedBits`]: a step that erases `b > 0` bits has the floor `k_B · T · ln 2 · b`
//! (Landauer, the `erase` case of SecondLaw), and a step that erases nothing has the floor zero (the `erase` case at
//! zero bits). A negative or non-finite count stays refused.
//!
//! With a zero floor the second law no longer bounds the number of steps a budget pays for (law L-E of the
//! combinator), so [`ReversibleStop`] carries its own [`StepFuel`], a Policy count, and [`unfold_reversible`] stops
//! at whichever of convergence, stall, budget or fuel comes first. Each accepted step is checked by L11: its inverse
//! restores the state exactly, which is what zero erased bits means for a deterministic step.

use crate::solve_combinator::{
    landauer_step_joules, CombinatorRefuse, EnergyBudget, EnergySpent, ProblemProgressWindow,
    ProblemTolerance, ProgressCertificate, ResidualCertificate, SolveOutcome, StallEvidence,
    StepEnergyMeter, StrategyRung,
};
use ordered_float::NotNan;

/// Bits a step erases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErasedBits {
    /// A reversible step: nothing is erased.
    Zero,
    /// An irreversible step erasing a finite positive number of bits.
    Positive(NotNan<f64>),
}

impl ErasedBits {
    /// Classify a bit count: `0` is [`ErasedBits::Zero`], a finite positive count is [`ErasedBits::Positive`].
    ///
    /// # Errors
    /// [`CombinatorRefuse::NonPositiveBits`] for a negative count and [`CombinatorRefuse::NonFiniteQuantity`] for a
    /// NaN or infinite one.
    pub fn new(bits: f64) -> Result<Self, CombinatorRefuse> {
        if !bits.is_finite() {
            return Err(CombinatorRefuse::NonFiniteQuantity);
        }
        if bits < 0.0 {
            return Err(CombinatorRefuse::NonPositiveBits);
        }
        if bits == 0.0 {
            return Ok(Self::Zero);
        }
        NotNan::new(bits)
            .map(Self::Positive)
            .map_err(|_| CombinatorRefuse::NonFiniteQuantity)
    }
}

/// The corrected floor rule: zero joules for a step that erases nothing, the enclosed Landauer floor otherwise.
/// The temperature is checked in both cases, so a reversible step at a non-positive temperature is still refused.
///
/// # Errors
/// [`CombinatorRefuse::NonPositiveTemperature`] for `T ≤ 0`, and the refusals of [`landauer_step_joules`].
pub fn landauer_floor(
    temperature_k: NotNan<f64>,
    bits: ErasedBits,
) -> Result<EnergySpent, CombinatorRefuse> {
    if temperature_k.into_inner() <= 0.0 {
        return Err(CombinatorRefuse::NonPositiveTemperature);
    }
    match bits {
        ErasedBits::Zero => Ok(EnergySpent::zero()),
        ErasedBits::Positive(b) => landauer_step_joules(temperature_k, b),
    }
}

/// A step bound stated by policy: with a zero Landauer floor the budget alone bounds no step count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepFuel(u64);

impl StepFuel {
    /// A Policy step bound.
    ///
    /// # Errors
    /// [`CombinatorRefuse::NonPositiveWindow`] for zero steps.
    pub fn policy(steps: u64) -> Result<Self, CombinatorRefuse> {
        if steps == 0 {
            return Err(CombinatorRefuse::NonPositiveWindow);
        }
        Ok(Self(steps))
    }

    /// The bound.
    pub fn steps(self) -> u64 {
        self.0
    }
}

/// Stop policy of [`unfold_reversible`]: the residual target, the energy budget, the progress window and the step
/// fuel. Its Landauer floor is zero by construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReversibleStop {
    tolerance: ProblemTolerance,
    budget: EnergyBudget,
    window: ProblemProgressWindow,
    fuel: StepFuel,
}

impl ReversibleStop {
    /// Bind a reversible stop.
    pub fn new(
        tolerance: ProblemTolerance,
        budget: EnergyBudget,
        window: ProblemProgressWindow,
        fuel: StepFuel,
    ) -> Self {
        Self {
            tolerance,
            budget,
            window,
            fuel,
        }
    }

    /// The Landauer floor of one step under this stop: [`landauer_floor`] at zero erased bits.
    ///
    /// # Errors
    /// As [`landauer_floor`].
    pub fn landauer_floor(&self) -> Result<EnergySpent, CombinatorRefuse> {
        landauer_floor(self.budget.temperature_k(), ErasedBits::Zero)
    }

    /// Problem tolerance.
    pub fn tolerance(self) -> ProblemTolerance {
        self.tolerance
    }

    /// Energy budget.
    pub fn budget(self) -> EnergyBudget {
        self.budget
    }

    /// Progress window.
    pub fn window(self) -> ProblemProgressWindow {
        self.window
    }

    /// Step fuel.
    pub fn fuel(self) -> StepFuel {
        self.fuel
    }
}

/// A step with an inverse at every rung: `inverse(forward(x)) = x` is the zero-erasure law L11.
pub trait ReversibleStep {
    /// State type.
    type State: Clone + PartialEq;
    /// Forward step at a strategy rung.
    ///
    /// # Errors
    /// A [`CombinatorRefuse`] when the step cannot be taken.
    fn forward(
        &self,
        state: &Self::State,
        rung: StrategyRung,
    ) -> Result<Self::State, CombinatorRefuse>;
    /// Inverse of [`Self::forward`] at the same rung.
    ///
    /// # Errors
    /// A [`CombinatorRefuse`] when the inverse cannot be taken.
    fn inverse(
        &self,
        state: &Self::State,
        rung: StrategyRung,
    ) -> Result<Self::State, CombinatorRefuse>;
}

/// Why a reversible unfold refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReversibleRefusal {
    /// The inverse did not restore the state at this step: the step erased information (L11 broken).
    NotReversible {
        /// Index of the step, from zero.
        step: u64,
        /// Rung it ran at.
        rung: StrategyRung,
    },
    /// The combinator, the meter or the step refused.
    Combinator(CombinatorRefuse),
}

impl From<CombinatorRefuse> for ReversibleRefusal {
    fn from(r: CombinatorRefuse) -> Self {
        Self::Combinator(r)
    }
}

/// Outcome of [`unfold_reversible`]: one of the combinator's outcomes, or the policy fuel spent.
#[derive(Clone, Debug, PartialEq)]
pub enum ReversibleOutcome<S> {
    /// Converged, stalled or budget spent, as the combinator reports them.
    Solved(SolveOutcome<S>),
    /// The policy fuel ran out before any other stop.
    FuelSpent {
        /// Best state reached.
        best: S,
        /// Steps taken.
        steps: u64,
        /// Progress at the end.
        progress_certificate: ProgressCertificate,
    },
}

/// Apply forward then inverse at one rung.
///
/// # Errors
/// The step's refusals.
pub fn round_trip<S: ReversibleStep>(
    step: &S,
    state: &S::State,
    rung: StrategyRung,
) -> Result<S::State, CombinatorRefuse> {
    let mid = step.forward(state, rung)?;
    step.inverse(&mid, rung)
}

/// Unfold a reversible step: the combinator's loop with the corrected zero floor, a measured spend debited from
/// the budget at every step, the L11 round trip checked at every step, and the policy fuel as the step bound.
///
/// # Errors
/// [`ReversibleRefusal::NotReversible`] when a step's inverse does not restore its input, and the refusals of the
/// residual, the meter and the step.
pub fn unfold_reversible<St, ResidualOf, Meter>(
    initial: St::State,
    residual_of: ResidualOf,
    step: &St,
    stop: ReversibleStop,
    meter: &Meter,
) -> Result<ReversibleOutcome<St::State>, ReversibleRefusal>
where
    St: ReversibleStep,
    ResidualOf: Fn(&St::State) -> Result<NotNan<f64>, CombinatorRefuse>,
    Meter: StepEnergyMeter,
{
    let floor = stop.landauer_floor()?.ucrs_ledger_joules()?;
    let mut state = initial;
    let mut residual = residual_of(&state)?;
    let mut best = state.clone();
    let mut best_residual = residual;
    let mut spent = EnergySpent::zero();
    let mut remaining = stop.budget.remaining_joules().into_inner();
    let mut strategy = StrategyRung::Jacobi;
    let mut stale = 0_u32;
    let cert = ResidualCertificate::of(residual, stop.tolerance);
    if cert.meets() {
        return Ok(ReversibleOutcome::Solved(SolveOutcome::Converged {
            x: state,
            certificate: cert,
        }));
    }
    for taken in 0..stop.fuel.steps() {
        let (next, cost) = meter.measure(|| step.forward(&state, strategy))?;
        let joules = cost.ucrs_ledger_joules()?;
        if joules < floor {
            return Err(CombinatorRefuse::MeasuredBelowFloor.into());
        }
        if step.inverse(&next, strategy)? != state {
            return Err(ReversibleRefusal::NotReversible {
                step: taken,
                rung: strategy,
            });
        }
        let after = remaining - joules.into_inner();
        if after < 0.0 {
            return Ok(ReversibleOutcome::Solved(SolveOutcome::BudgetSpent {
                best,
                spent,
                progress_certificate: ProgressCertificate {
                    residual: best_residual,
                    spent,
                },
            }));
        }
        remaining = after;
        spent = spent.plus(cost)?;
        state = next;
        residual = residual_of(&state)?;
        let cert = ResidualCertificate::of(residual, stop.tolerance);
        if cert.meets() {
            return Ok(ReversibleOutcome::Solved(SolveOutcome::Converged {
                x: state,
                certificate: cert,
            }));
        }
        if residual < best_residual {
            best = state.clone();
            best_residual = residual;
            stale = 0;
            continue;
        }
        stale = stale.saturating_add(1);
        if stale < stop.window.length() {
            continue;
        }
        stale = 0;
        match strategy.escalate() {
            Some(next_rung) => strategy = next_rung,
            None => {
                return Ok(ReversibleOutcome::Solved(SolveOutcome::Stalled {
                    best,
                    evidence: StallEvidence {
                        residual,
                        prior_residual: best_residual,
                        rung: strategy,
                        window: stop.window,
                    },
                }));
            }
        }
    }
    Ok(ReversibleOutcome::FuelSpent {
        best,
        steps: stop.fuel.steps(),
        progress_certificate: ProgressCertificate {
            residual: best_residual,
            spent,
        },
    })
}
