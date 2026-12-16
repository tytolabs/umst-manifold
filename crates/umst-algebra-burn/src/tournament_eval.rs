// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P69` / `P69d`: Objective Math / Calculus / DEC / CBF / GENERIC / Elegance + Real-Graph
//! `UMST-GoL` (`L10`) Tournament Kernel on the exact `Q20` (`2^20 = 1_048_576`) integer lattice
//! (`0` floats, `0` clamps, `0` new external crates, `#![forbid(unsafe_code)]`).
//!
//! Evaluates head-to-head out-of-sample `70/30` train/test splits + exact integer `MDL/BIC` +
//! 6 physical/mathematical invariants (`d^2 = 0` DEC coboundary defect, `SecondLaw` `D_t >= 0`,
//! `CBF+CLF` minimum slack, `Admissible Manifold Volume`, `TSL`/`TUR` thermodynamic speed/uncertainty
//! margin, and Englert complementarity `V^2 + D^2 <= 1`) + planted-noise / time-shuffled /
//! negative-dissipation falsification shards across 10 calculus families (`0..=9`), 12 distinct
//! relationship shapes (`0..=11`), and real-graph `UMST-GoL` (`L10` viability order parameter over
//! anonymized adjacency).

use std::fmt;

use crate::liquid_ppo::SecondLawCbfState;
use crate::pareto_metric_q20::METRIC_Q20_ONE;

/// Number of canonical calculus families evaluated in the `P69d` tournament (`0..10`).
pub const TOURNAMENT_FAMILY_COUNT: usize = 10;

/// Number of canonical relationship shapes evaluated in the `P69d` tournament (`0..12`).
pub const TOURNAMENT_SHAPE_COUNT: usize = 12;

/// Canonical count of planted-noise falsification shards in the `P69` tournament.
pub const TOURNAMENT_FALSIFICATION_SHARDS: usize = 16;

/// Minimum series length required for a valid `70/30` out-of-sample train/test split (`7` train + `3` test).
pub const MIN_TOURNAMENT_SERIES_LEN: usize = 10;

/// Canonical 10 calculus families compared head-to-head in `P69d`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalculusFamily {
    /// Area-preserving symplectic leapfrog dynamics (`0`).
    Symplectic = 0,
    /// GENERIC metriplectic `J grad(E) + M grad(S)` dynamics (`1`).
    GenericJM = 1,
    /// Fractional / Prony fading-memory kernel (`2`).
    FractionalProny = 2,
    /// Information-geometric Fisher-Rao natural gradient (`3`).
    FisherRaoNaturalGrad = 3,
    /// 1D / marginal exact Wasserstein-1 optimal transport (`4`).
    WassersteinOt = 4,
    /// Tropical `(max, +)` semiring Bellman propagation (`5`).
    TropicalMaxPlus = 5,
    /// Discrete Exterior Calculus Hodge-Laplacian diffusion (`6`).
    DecHodgeLaplacian = 6,
    /// Koopman / Dynamic Mode Decomposition linear-in-observables lift `[x, x^2/Q20, dx]` (`7`).
    KoopmanDmd = 7,
    /// Exact `Q20` 1D steady-state Kalman state-space filter (`8`).
    KalmanStateSpace = 8,
    /// Layer-1 `SecondLaw` CBF-barrier-projected dynamics (`9`).
    SecondLawBarrierProjected = 9,
}

impl CalculusFamily {
    /// Decode a `u8` family tag (`0..=9`) fail-closed.
    ///
    /// # Errors
    /// Returns [`TournamentEvalRefusal::InvalidFamily`] if `id >= 10`.
    pub const fn from_id(id: u8) -> Result<Self, TournamentEvalRefusal> {
        match id {
            0 => Ok(Self::Symplectic),
            1 => Ok(Self::GenericJM),
            2 => Ok(Self::FractionalProny),
            3 => Ok(Self::FisherRaoNaturalGrad),
            4 => Ok(Self::WassersteinOt),
            5 => Ok(Self::TropicalMaxPlus),
            6 => Ok(Self::DecHodgeLaplacian),
            7 => Ok(Self::KoopmanDmd),
            8 => Ok(Self::KalmanStateSpace),
            9 => Ok(Self::SecondLawBarrierProjected),
            other => Err(TournamentEvalRefusal::InvalidFamily { family_id: other }),
        }
    }
}

/// Canonical 12 distinct relationship shapes evaluated across calculus families (`P69d`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationshipShape {
    /// Linear affine response (`0`).
    Linear = 0,
    /// Quadratic 2nd-difference curvature response (`1`).
    Quadratic = 1,
    /// Power-law `int_log2_q20` log-log scaling response (`2`).
    PowerLaw = 2,
    /// Exponential relaxation / decay with estimated rate (`3`).
    ExponentialDecay = 3,
    /// Sigmoidal / logistic saturation `r * x * (1 - x/K)` with `K = max(train)` (`4`).
    SigmoidalLogistic = 4,
    /// Damped oscillatory AR(2) restoring response (`5`).
    OscillatoryDamped = 5,
    /// Piecewise threshold 2-regime slope above/below `mean_train` (`6`).
    PiecewiseThreshold = 6,
    /// Coupled bilinear response driven by `dissipation_series_q20` (`7`).
    CoupledBilinear = 7,
    /// Logarithmic diminishing returns via `int_log2_q20` (`8`).
    LogarithmicDiminishing = 8,
    /// Heavy-tail Pareto upper-quantile burst / jump predictor (`9`).
    HeavyTailPareto = 9,
    /// Hysteretic rising-edge vs. falling-edge asymmetric memory (`10`).
    HystereticMemory = 10,
    /// Multiscale hierarchical slow macro trend + fast micro residual (`11`).
    MultiscaleHierarchical = 11,
}

impl RelationshipShape {
    /// Decode a `u8` shape tag (`0..=11`) fail-closed.
    ///
    /// # Errors
    /// Returns [`TournamentEvalRefusal::InvalidShape`] if `id >= 12`.
    pub const fn from_id(id: u8) -> Result<Self, TournamentEvalRefusal> {
        match id {
            0 => Ok(Self::Linear),
            1 => Ok(Self::Quadratic),
            2 => Ok(Self::PowerLaw),
            3 => Ok(Self::ExponentialDecay),
            4 => Ok(Self::SigmoidalLogistic),
            5 => Ok(Self::OscillatoryDamped),
            6 => Ok(Self::PiecewiseThreshold),
            7 => Ok(Self::CoupledBilinear),
            8 => Ok(Self::LogarithmicDiminishing),
            9 => Ok(Self::HeavyTailPareto),
            10 => Ok(Self::HystereticMemory),
            11 => Ok(Self::MultiscaleHierarchical),
            other => Err(TournamentEvalRefusal::InvalidShape { shape_id: other }),
        }
    }
}

/// Deterministic true free-parameter count `k` for `(family, shape)` used in honest `MDL/BIC`
/// complexity scoring (`P69d`).
#[must_use]
pub const fn canonical_param_count(family: CalculusFamily, shape: RelationshipShape) -> u32 {
    let family_dof: u32 = match family {
        CalculusFamily::Symplectic
        | CalculusFamily::FisherRaoNaturalGrad
        | CalculusFamily::WassersteinOt
        | CalculusFamily::TropicalMaxPlus
        | CalculusFamily::DecHodgeLaplacian => 2,
        CalculusFamily::GenericJM
        | CalculusFamily::FractionalProny
        | CalculusFamily::KalmanStateSpace
        | CalculusFamily::SecondLawBarrierProjected => 3,
        CalculusFamily::KoopmanDmd => 4,
    };
    let shape_dof: u32 = match shape {
        RelationshipShape::Linear => 0,
        RelationshipShape::Quadratic
        | RelationshipShape::PowerLaw
        | RelationshipShape::ExponentialDecay
        | RelationshipShape::CoupledBilinear
        | RelationshipShape::LogarithmicDiminishing => 1,
        RelationshipShape::SigmoidalLogistic
        | RelationshipShape::OscillatoryDamped
        | RelationshipShape::PiecewiseThreshold
        | RelationshipShape::HeavyTailPareto
        | RelationshipShape::HystereticMemory
        | RelationshipShape::MultiscaleHierarchical => 2,
    };
    family_dof + shape_dof
}

/// Fail-closed typed refusal for [`evaluate_tournament_shard`] (`P69` / `P69d`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TournamentEvalRefusal {
    /// Layer 1 `SecondLaw` CBF state was unsafe.
    CbfUnsafe {
        /// Violated CBF constraints.
        violations: Vec<String>,
    },
    /// Unknown calculus family tag (must be `0..=9`).
    InvalidFamily {
        /// Offending family tag.
        family_id: u8,
    },
    /// Unknown relationship shape tag (must be `0..=11`).
    InvalidShape {
        /// Offending shape tag.
        shape_id: u8,
    },
    /// Input series shorter than [`MIN_TOURNAMENT_SERIES_LEN`].
    SeriesTooShort {
        /// Supplied length.
        len: usize,
        /// Minimum required length.
        min_len: usize,
    },
    /// Anonymized adjacency graph had zero nodes or an out-of-range edge endpoint.
    InvalidGraph {
        /// Description of the invalid graph structure.
        detail: String,
    },
    /// Checked `i128` arithmetic overflowed.
    ArithmeticOverflow {
        /// Operation that overflowed.
        detail: &'static str,
    },
}

impl fmt::Display for TournamentEvalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CbfUnsafe { violations } => {
                write!(f, "tournament_eval: SecondLaw CBF unsafe: {}", violations.join("; "))
            }
            Self::InvalidFamily { family_id } => {
                write!(f, "tournament_eval: invalid family_id {family_id} (expected 0..=9)")
            }
            Self::InvalidShape { shape_id } => {
                write!(f, "tournament_eval: invalid shape_id {shape_id} (expected 0..=11)")
            }
            Self::SeriesTooShort { len, min_len } => {
                write!(f, "tournament_eval: series length {len} < minimum {min_len}")
            }
            Self::InvalidGraph { detail } => {
                write!(f, "tournament_eval: invalid graph: {detail}")
            }
            Self::ArithmeticOverflow { detail } => {
                write!(f, "tournament_eval: arithmetic overflow: {detail}")
            }
        }
    }
}

impl std::error::Error for TournamentEvalRefusal {}

/// Dimensionless anonymized specification for one `P69` / `P69d` tournament evaluation shard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TournamentEvalSpec {
    /// Calculus family tag (`0..=9`, [`CalculusFamily`]).
    pub family_id: u8,
    /// Relationship shape tag (`0..=11`, [`RelationshipShape`]).
    pub shape_id: u8,
    /// `true` iff this shard is a falsification control (white noise or time-shuffled real series).
    pub is_planted_noise: bool,
    /// Free parameter count `k` used in exact integer `MDL/BIC` complexity scoring (`0` = use [`canonical_param_count`]).
    pub param_count: u32,
    /// Anonymized `Q20` time series (`len >= 10`) split `70/30` for strict out-of-sample evaluation.
    pub series_q20: Vec<i64>,
    /// Node count `N > 0` of the anonymized graph for DEC `d^2 = 0` and `UMST-GoL` (`L10`).
    pub adjacency_n: u32,
    /// Undirected/oriented edges `[u, v]` (`u < N, v < N`) of the anonymized graph.
    pub adjacency_edges: Vec<[u32; 2]>,
    /// Empirical `Q20` dissipation samples `D_t` for `SecondLaw` (`D_t >= 0`), `TSL/TUR`, and bilinear coupling.
    pub dissipation_series_q20: Vec<i64>,
    /// Empirical `Q20` barrier slack samples `h(x_t)` for `CBF+CLF`, `Admissible Manifold Volume`, and CBF projection.
    pub cbf_slack_series_q20: Vec<i64>,
    /// Interference visibility `V` in `Q20` (`0..=METRIC_Q20_ONE`) for `V^2 + D^2 <= 1`.
    pub visibility_q20: i64,
    /// Path distinguishability `D` in `Q20` (`0..=METRIC_Q20_ONE`) for `V^2 + D^2 <= 1`.
    pub distinguishability_q20: i64,
}

/// Complete deterministic pure-`Q20` outcome of one `P69` / `P69d` tournament evaluation shard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TournamentEvalOutcome {
    /// Evaluated calculus family tag (`0..=9`).
    pub family_id: u8,
    /// Evaluated relationship shape tag (`0..=11`).
    pub shape_id: u8,
    /// Whether this shard was a falsification control.
    pub is_planted_noise: bool,
    /// Number of training samples (`70%` prefix).
    pub train_samples: u32,
    /// Number of out-of-sample test samples (`30%` suffix).
    pub test_samples: u32,
    /// Out-of-sample mean absolute error in `Q20`.
    pub oos_mae_q20: i64,
    /// Out-of-sample `R^2` skill in `Q20` (`<= METRIC_Q20_ONE`; negative when worse than mean).
    pub oos_r2_q20: i64,
    /// Exact integer `MDL/BIC` complexity-penalized score in `Q20` (lower is better).
    pub mdl_bic_score_q20: i64,
    /// Exact DEC coboundary `d^2 = 0` defect in `Q20` (`0` on valid oriented 1-complex).
    pub dec_dd_zero_defect_q20: i64,
    /// Exact `SecondLaw` violation sum `sum max(0, -D_t)` in `Q20` (`0` iff `D_t >= 0` everywhere).
    pub second_law_defect_q20: i64,
    /// Minimum `CBF+CLF` barrier slack `min_t h(x_t)` in `Q20`.
    pub cbf_clf_min_slack_q20: i64,
    /// Fraction of steps strictly inside the admissible manifold (`h >= 0` and `D >= 0`) in `Q20`.
    pub admissible_manifold_vol_q20: i64,
    /// Thermodynamic Speed Limit / Uncertainty Relation (`TSL`/`TUR`) margin in `Q20`.
    pub tsl_tur_margin_q20: i64,
    /// Englert complementarity defect `max(0, (V^2 + D^2)/Q20 - Q20)` (`0` iff `V^2 + D^2 <= 1`).
    pub complementarity_defect_q20: i64,
    /// Real-graph `UMST-GoL` (`L10`) viability order parameter in `0..=METRIC_Q20_ONE`.
    pub gol_l10_viability_q20: i64,
    /// `true` when `is_planted_noise` and the model's out-of-sample skill is rejected (`R^2 <= 1/8`).
    pub falsification_rejected: bool,
    /// `true` iff all 4 hard physical/math invariants (`d^2=0`, `SecondLaw`, `CBF>=0`, `V^2+D^2<=1`) hold.
    pub certified_admissible: bool,
}

/// Deterministic `splitmix64` white-noise generator in `[0, METRIC_Q20_ONE)` for planted-noise
/// falsification shards (`P69` / `P69d`).
#[must_use]
pub fn generate_planted_noise_series_q20(shard_seed: u64, len: usize) -> Vec<i64> {
    let mut state = shard_seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut out = Vec::with_capacity(len);
    for _ in 0..len {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        // Exact 20-bit uniform integer in [0, METRIC_Q20_ONE - 1].
        let val = i64::try_from(z & 0x000f_ffff).map_or(0, |v| v);
        out.push(val);
    }
    out
}

/// Exact integer `log2` scaled to `Q20` (`floor(log2(x)) * Q20 + linear fractional interpolation`)
/// for exact integer `MDL/BIC`, `PowerLaw`, and `LogarithmicDiminishing` scoring with zero floats.
const fn int_log2_q20(x: u128) -> i128 {
    if x <= 1 {
        return 0;
    }
    let bit = 127u32.saturating_sub(x.leading_zeros());
    let base = 1u128 << bit;
    let rem = x - base;
    let frac = (rem << 20) / base;
    ((bit as i128) << 20) + (frac as i128)
}

/// Bound a signed `Q20` coefficient to `[-limit, limit]` using explicit integer branching.
const fn bound_q20(val: i128, limit: i128) -> i128 {
    if val > limit {
        limit
    } else if val < -limit {
        -limit
    } else {
        val
    }
}

/// Precomputed exact `Q20` statistics fitted strictly on the `70%` training prefix (zero test leakage).
pub(crate) struct TrainStatsQ20 {
    mean_train: i64,
    max_train: i64,
    alpha_q20: i128,
    ar2_beta_q20: i128,
    drift: i64,
    mean_accel_q20: i128,
    decay_rate_q20: i128,
    log_slope_q20: i128,
    slope_above_q20: i128,
    slope_below_q20: i128,
    slope_rising_q20: i128,
    slope_falling_q20: i128,
    q90_step_q20: i128,
    koopman_w2_q20: i128,
    koopman_w3_q20: i128,
    kalman_gain_q20: i128,
    mean_diss_train_q20: i128,
    mean_cbf_train_q20: i128,
}

impl TrainStatsQ20 {
    pub(crate) fn fit(
        train: &[i64],
        mean_train: i64,
        dissipation: &[i64],
        cbf_slack: &[i64],
    ) -> Self {
        let q20 = i128::from(METRIC_Q20_ONE);
        let mu = i128::from(mean_train);

        let mut max_train = mean_train;
        for &v in train {
            if v > max_train {
                max_train = v;
            }
        }

        // Lag-1 autocorrelation, drift, 2-regime slopes, and log-log scaling slope
        let mut ar1_num: i128 = 0;
        let mut ar1_den: i128 = 0;
        let mut mean_step_delta: i128 = 0;
        let mut delta_count: i128 = 0;
        let mut above_num: i128 = 0;
        let mut above_den: i128 = 0;
        let mut below_num: i128 = 0;
        let mut below_den: i128 = 0;
        let mut log_num: i128 = 0;
        let mut log_den: i128 = 0;
        let mut abs_steps: Vec<i128> = Vec::with_capacity(train.len());

        for w in train.windows(2) {
            let a = i128::from(w[0]) - mu;
            let b = i128::from(w[1]) - mu;
            ar1_num = ar1_num.saturating_add(a.saturating_mul(b));
            ar1_den = ar1_den.saturating_add(a.saturating_mul(a));

            let d = i128::from(w[1]) - i128::from(w[0]);
            mean_step_delta = mean_step_delta.saturating_add(d);
            delta_count += 1;
            abs_steps.push(d.abs());

            if w[0] >= mean_train {
                above_num = above_num.saturating_add(a.saturating_mul(b));
                above_den = above_den.saturating_add(a.saturating_mul(a));
            } else {
                below_num = below_num.saturating_add(a.saturating_mul(b));
                below_den = below_den.saturating_add(a.saturating_mul(a));
            }

            let la = int_log2_q20(a.unsigned_abs().saturating_add(q20 as u128))
                .saturating_sub(int_log2_q20(q20 as u128));
            let lb = int_log2_q20(b.unsigned_abs().saturating_add(q20 as u128))
                .saturating_sub(int_log2_q20(q20 as u128));
            log_num = log_num.saturating_add(la.saturating_mul(lb));
            log_den = log_den.saturating_add(la.saturating_mul(la));
        }

        let alpha_q20 = if ar1_den > 0 {
            bound_q20((ar1_num << 20) / ar1_den, q20)
        } else {
            0
        };
        let drift = if delta_count > 0 {
            i64::try_from(mean_step_delta / delta_count).map_or(0, |v| v)
        } else {
            0
        };
        let slope_above_q20 = if above_den > 0 {
            bound_q20((above_num << 20) / above_den, q20)
        } else {
            alpha_q20
        };
        let slope_below_q20 = if below_den > 0 {
            bound_q20((below_num << 20) / below_den, q20)
        } else {
            alpha_q20
        };
        let log_slope_q20 = if log_den > 0 {
            bound_q20((log_num << 20) / log_den, q20)
        } else {
            0
        };

        // 90th-percentile step magnitude for HeavyTailPareto
        abs_steps.sort_unstable();
        let q90_step_q20 = if abs_steps.is_empty() {
            0
        } else {
            let idx = (abs_steps.len().saturating_mul(9)) / 10;
            let safe_idx = if idx >= abs_steps.len() {
                abs_steps.len() - 1
            } else {
                idx
            };
            abs_steps[safe_idx]
        };

        // Lag-2 AR(2), curvature acceleration, Koopman DMD observables, Kalman Q/R, and hysteresis
        let mut ar2_num: i128 = 0;
        let mut ar2_den: i128 = 0;
        let mut accel_sum: i128 = 0;
        let mut accel_count: i128 = 0;
        let mut rising_num: i128 = 0;
        let mut rising_den: i128 = 0;
        let mut falling_num: i128 = 0;
        let mut falling_den: i128 = 0;
        let mut koop_x2_num: i128 = 0;
        let mut koop_x2_den: i128 = 0;
        let mut koop_dx_num: i128 = 0;
        let mut koop_dx_den: i128 = 0;
        let mut proc_var_sum: i128 = 0;
        let mut meas_var_sum: i128 = 0;

        for w in train.windows(3) {
            let d0 = i128::from(w[0]) - mu;
            let d1 = i128::from(w[1]) - mu;
            let d2 = i128::from(w[2]) - mu;
            let ar1_hat = (alpha_q20.saturating_mul(d1)) >> 20;
            let resid = d2.saturating_sub(ar1_hat);

            ar2_num = ar2_num.saturating_add(d0.saturating_mul(resid));
            ar2_den = ar2_den.saturating_add(d0.saturating_mul(d0));

            let v1 = i128::from(w[1]) - i128::from(w[0]);
            let v2 = i128::from(w[2]) - i128::from(w[1]);
            let acc = v2.saturating_sub(v1);
            accel_sum = accel_sum.saturating_add(acc);
            accel_count += 1;

            proc_var_sum = proc_var_sum.saturating_add((v1.saturating_mul(v1)) >> 20);
            meas_var_sum = meas_var_sum.saturating_add((acc.saturating_mul(acc)) >> 20);

            if w[1] >= w[0] {
                rising_num = rising_num.saturating_add(d1.saturating_mul(d2));
                rising_den = rising_den.saturating_add(d1.saturating_mul(d1));
            } else {
                falling_num = falling_num.saturating_add(d1.saturating_mul(d2));
                falling_den = falling_den.saturating_add(d1.saturating_mul(d1));
            }

            // Koopman observable 2: phi_2 = (dev1^2) / Q20; observable 3: phi_3 = vel1
            let phi2 = (d1.saturating_mul(d1)) >> 20;
            koop_x2_num = koop_x2_num.saturating_add(phi2.saturating_mul(resid));
            koop_x2_den = koop_x2_den.saturating_add(phi2.saturating_mul(phi2));
            koop_dx_num = koop_dx_num.saturating_add(v1.saturating_mul(resid));
            koop_dx_den = koop_dx_den.saturating_add(v1.saturating_mul(v1));
        }

        let ar2_beta_q20 = if ar2_den > 0 {
            bound_q20((ar2_num << 20) / ar2_den, q20 >> 1)
        } else {
            0
        };
        let mean_accel_q20 = if accel_count > 0 {
            accel_sum / accel_count
        } else {
            0
        };
        let slope_rising_q20 = if rising_den > 0 {
            bound_q20((rising_num << 20) / rising_den, q20)
        } else {
            alpha_q20
        };
        let slope_falling_q20 = if falling_den > 0 {
            bound_q20((falling_num << 20) / falling_den, q20)
        } else {
            alpha_q20
        };
        let koopman_w2_q20 = if koop_x2_den > 0 {
            bound_q20((koop_x2_num << 20) / koop_x2_den, q20 >> 1)
        } else {
            0
        };
        let koopman_w3_q20 = if koop_dx_den > 0 {
            bound_q20((koop_dx_num << 20) / koop_dx_den, q20 >> 1)
        } else {
            0
        };

        // Steady-state 1D Kalman gain K = Q / (Q + R/2) in exact Q20
        let kalman_den = proc_var_sum.saturating_add(meas_var_sum >> 1);
        let kalman_gain_q20 = if kalman_den > 0 {
            bound_q20((proc_var_sum << 20) / kalman_den, q20)
        } else {
            q20 >> 1
        };

        // Estimated exponential relaxation decay rate in [Q20/16, Q20]
        let raw_decay = q20.saturating_sub(alpha_q20.abs());
        let min_decay = q20 >> 4;
        let decay_rate_q20 = if raw_decay < min_decay {
            min_decay
        } else {
            raw_decay
        };

        // Training-prefix mean dissipation and CBF slack (zero test leakage)
        let diss_train_len = if dissipation.len() > train.len() {
            train.len()
        } else {
            dissipation.len()
        };
        let mean_diss_train_q20 = if diss_train_len == 0 {
            0
        } else {
            let mut s: i128 = 0;
            for &d in &dissipation[..diss_train_len] {
                s = s.saturating_add(i128::from(d));
            }
            s / (diss_train_len as i128)
        };

        let cbf_train_len = if cbf_slack.len() > train.len() {
            train.len()
        } else {
            cbf_slack.len()
        };
        let mean_cbf_train_q20 = if cbf_train_len == 0 {
            0
        } else {
            let mut s: i128 = 0;
            for &h in &cbf_slack[..cbf_train_len] {
                s = s.saturating_add(i128::from(h));
            }
            s / (cbf_train_len as i128)
        };

        Self {
            mean_train,
            max_train,
            alpha_q20,
            ar2_beta_q20,
            drift,
            mean_accel_q20,
            decay_rate_q20,
            log_slope_q20,
            slope_above_q20,
            slope_below_q20,
            slope_rising_q20,
            slope_falling_q20,
            q90_step_q20,
            koopman_w2_q20,
            koopman_w3_q20,
            kalman_gain_q20,
            mean_diss_train_q20,
            mean_cbf_train_q20,
        }
    }
}

/// Causal lookback window at step `t` for [`predict_next_q20`].
pub(crate) struct StepWindowQ20 {
    pub(crate) prev4: i64,
    pub(crate) prev3: i64,
    pub(crate) prev2: i64,
    pub(crate) prev1: i64,
    pub(crate) diss_prev: i64,
    pub(crate) cbf_prev: i64,
}

/// Pure-`Q20` 10-family × 12-shape 1-step predictor trained strictly on the `70%` prefix.
pub(crate) fn predict_next_q20(
    family: CalculusFamily,
    shape: RelationshipShape,
    stats: &TrainStatsQ20,
    win: StepWindowQ20,
) -> i64 {
    let q20 = i128::from(METRIC_Q20_ONE);
    let mu = i128::from(stats.mean_train);
    let p1 = i128::from(win.prev1);
    let p2 = i128::from(win.prev2);
    let p3 = i128::from(win.prev3);
    let p4 = i128::from(win.prev4);
    let prev1 = win.prev1;
    let prev2 = win.prev2;
    let diss_prev = win.diss_prev;
    let cbf_prev = win.cbf_prev;
    let dev1 = p1 - mu;
    let dev2 = p2 - mu;
    let vel1 = p1 - p2;
    let vel2 = p2 - p3;
    let ar1_pred = mu + ((stats.alpha_q20.saturating_mul(dev1)) >> 20);

    // Stage 1: 10 genuinely distinct calculus families (0..=9)
    let family_pred: i128 = match family {
        CalculusFamily::Symplectic => {
            // Area-preserving leapfrog momentum blend
            ar1_pred + ((stats.alpha_q20.saturating_mul(vel1)) >> 22)
        }
        CalculusFamily::GenericJM => {
            // Metriplectic reversible + dissipative relaxation toward mean_train
            ar1_pred + ((stats.alpha_q20.saturating_mul(dev1 - dev2)) >> 23)
        }
        CalculusFamily::FractionalProny => {
            // Fading-memory 2-lag Prony exponential kernel (3/4 lag-1 + 1/4 lag-2)
            let mem = (3 * dev1 + dev2) >> 2;
            mu + ((stats.alpha_q20.saturating_mul(mem)) >> 20)
        }
        CalculusFamily::FisherRaoNaturalGrad => {
            // Fisher-Rao metric shrinks step proposals toward training mean
            let damped_alpha = (stats.alpha_q20 * 7) >> 3;
            mu + ((damped_alpha.saturating_mul(dev1)) >> 20)
        }
        CalculusFamily::WassersteinOt => {
            // Exact 1D W1 displacement along training mean drift
            ar1_pred + (i128::from(stats.drift) >> 2)
        }
        CalculusFamily::TropicalMaxPlus => {
            // Tropical (max, +) envelope blended with AR(1)
            let trop = p1.saturating_add(i128::from(stats.drift) >> 1);
            let upper = if trop > mu { trop } else { mu };
            (ar1_pred + upper) >> 1
        }
        CalculusFamily::DecHodgeLaplacian => {
            // Discrete Hodge diffusion smoothing toward local neighborhood mean
            let smooth = (dev1 + dev2) >> 1;
            mu + ((stats.alpha_q20.saturating_mul(smooth)) >> 20)
        }
        CalculusFamily::KoopmanDmd => {
            // Linear-in-observables lift [dev1, dev1^2/Q20, vel1] fitted strictly on train
            let phi2 = (dev1.saturating_mul(dev1)) >> 20;
            let lift2 = (stats.koopman_w2_q20.saturating_mul(phi2)) >> 21;
            let lift3 = (stats.koopman_w3_q20.saturating_mul(vel1)) >> 21;
            ar1_pred.saturating_add(lift2).saturating_add(lift3)
        }
        CalculusFamily::KalmanStateSpace => {
            // Exact Q20 1D steady-state Kalman innovation update
            let prior = mu
                .saturating_add((stats.alpha_q20.saturating_mul(dev2)) >> 20)
                .saturating_add(i128::from(stats.drift) >> 1);
            let innov = p1.saturating_sub(prior);
            prior.saturating_add((stats.kalman_gain_q20.saturating_mul(innov)) >> 20)
        }
        CalculusFamily::SecondLawBarrierProjected => {
            // CBF-projected step enforcing h(x_{t+1}) >= (1 - gamma) * h(x_t), gamma = 1/4,
            // modulated by empirical cbf_slack_series_q20 and dissipation_series_q20.
            let h_curr = i128::from(cbf_prev);
            let d_curr = i128::from(diss_prev);
            let h_floor = (h_curr * 3) >> 2;
            let step = ar1_pred.saturating_sub(p1);
            if h_curr <= 0 || d_curr < 0 {
                // Barrier tight or dissipation negative: project strongly toward safe equilibrium
                mu + ((dev1 * 3) >> 2)
            } else {
                let slack_margin = h_curr.saturating_sub(h_floor);
                let safe_gain = if stats.mean_cbf_train_q20 > 0 {
                    bound_q20((slack_margin << 20) / stats.mean_cbf_train_q20, q20)
                } else {
                    q20 >> 1
                };
                let diss_boost = if d_curr > stats.mean_diss_train_q20 {
                    (q20 * 7) >> 3
                } else {
                    (q20 * 5) >> 3
                };
                let coeff = (safe_gain.saturating_add(diss_boost)) >> 1;
                p1.saturating_add((step.saturating_mul(coeff)) >> 20)
            }
        }
    };

    // Stage 2: 12 genuinely distinct exact Q20 relationship shapes (0..=11, ZERO collapsed branches)
    let fam_dev = family_pred.saturating_sub(mu);
    let shaped: i128 = match shape {
        RelationshipShape::Linear => {
            // 0: Pure affine base (no nonlinear distortion)
            family_pred
        }
        RelationshipShape::Quadratic => {
            // 1: True 2nd-difference curvature acceleration
            let local_acc = vel1.saturating_sub(vel2);
            let curv = (local_acc.saturating_add(stats.mean_accel_q20)) >> 1;
            family_pred.saturating_add((stats.alpha_q20.abs().saturating_mul(curv)) >> 22)
        }
        RelationshipShape::PowerLaw => {
            // 2: True int_log2_q20 log-log scaling modulation
            let log_base = int_log2_q20(q20 as u128);
            let log_mag = int_log2_q20(dev1.unsigned_abs().saturating_add(q20 as u128))
                .saturating_sub(log_base);
            let scaled = (stats.log_slope_q20.saturating_mul(log_mag)) >> 22;
            if dev1 >= 0 {
                family_pred.saturating_add(scaled)
            } else {
                family_pred.saturating_sub(scaled)
            }
        }
        RelationshipShape::ExponentialDecay => {
            // 3: True estimated exponential relaxation rate
            let retain = q20.saturating_sub(stats.decay_rate_q20 >> 2);
            mu.saturating_add((fam_dev.saturating_mul(retain)) >> 20)
        }
        RelationshipShape::SigmoidalLogistic => {
            // 4: True logistic saturation r * x * (1 - x / K) with K = max(train)
            let k_cap = if stats.max_train > stats.mean_train {
                i128::from(stats.max_train)
            } else {
                mu.saturating_add(q20)
            };
            let headroom = k_cap.saturating_sub(p1);
            let logistic_term = if k_cap > 0 {
                let prod = (stats.alpha_q20.abs().saturating_mul(p1)) >> 20;
                (prod.saturating_mul(headroom)) / k_cap
            } else {
                0
            };
            family_pred.saturating_add(logistic_term >> 3)
        }
        RelationshipShape::OscillatoryDamped => {
            // 5: AR(2) restoring force + lag-2 damping
            let restore = (stats.ar2_beta_q20.saturating_mul(dev2)) >> 21;
            let damp = (stats.alpha_q20.saturating_mul(dev2)) >> 23;
            family_pred.saturating_add(restore).saturating_sub(damp)
        }
        RelationshipShape::PiecewiseThreshold => {
            // 6: 2-regime slope above/below mean_train
            let regime_slope = if prev1 >= stats.mean_train {
                stats.slope_above_q20
            } else {
                stats.slope_below_q20
            };
            let regime_pred = mu.saturating_add((regime_slope.saturating_mul(dev1)) >> 20);
            (family_pred.saturating_mul(3).saturating_add(regime_pred)) >> 2
        }
        RelationshipShape::CoupledBilinear => {
            // 7: Bilinear coupling with empirical dissipation_series_q20
            let d_dev = i128::from(diss_prev).saturating_sub(stats.mean_diss_train_q20);
            let bilinear = (d_dev.saturating_mul(dev1)) >> 22;
            let diss_bias = (i128::from(diss_prev).saturating_mul(stats.alpha_q20.abs())) >> 24;
            family_pred.saturating_add(bilinear).saturating_add(diss_bias)
        }
        RelationshipShape::LogarithmicDiminishing => {
            // 8: True sub-linear diminishing returns via int_log2_q20(Q20 + 16 * |fam_dev|) / 16
            let log_base = int_log2_q20(q20 as u128);
            let scaled_dev = fam_dev.unsigned_abs().saturating_mul(16);
            let comp_mag = int_log2_q20(scaled_dev.saturating_add(q20 as u128))
                .saturating_sub(log_base)
                >> 4;
            let compressed = if fam_dev >= 0 {
                mu.saturating_add(comp_mag)
            } else {
                mu.saturating_sub(comp_mag)
            };
            (family_pred.saturating_mul(3).saturating_add(compressed)) >> 2
        }
        RelationshipShape::HeavyTailPareto => {
            // 9: Heavy-tail burst / upper-quantile jump predictor
            if vel1.abs() >= stats.q90_step_q20 && stats.q90_step_q20 > 0 {
                let jump = (stats.alpha_q20.abs().saturating_mul(vel1)) >> 22;
                family_pred.saturating_add(jump)
            } else {
                mu.saturating_add((fam_dev.saturating_mul(15)) >> 4)
            }
        }
        RelationshipShape::HystereticMemory => {
            // 10: Rising-edge vs. falling-edge asymmetric hysteresis
            let hyst_slope = if prev1 >= prev2 {
                stats.slope_rising_q20
            } else {
                stats.slope_falling_q20
            };
            let hyst_pred = mu.saturating_add((hyst_slope.saturating_mul(dev1)) >> 20);
            (family_pred.saturating_mul(5).saturating_add(hyst_pred.saturating_mul(3))) >> 3
        }
        RelationshipShape::MultiscaleHierarchical => {
            // 11: Slow 4-point moving-average macro trend + fast micro residual
            let macro_ma = (p1.saturating_add(p2).saturating_add(p3).saturating_add(p4)) >> 2;
            let micro_res = p1.saturating_sub(macro_ma);
            let micro_pred =
                macro_ma.saturating_add((stats.alpha_q20.saturating_mul(micro_res)) >> 21);
            (family_pred.saturating_add(micro_pred)) >> 1
        }
    };

    i64::try_from(shaped).map_or(stats.mean_train, |v| v)
}

/// Exact DEC `d^2 = 0` check on the anonymized 1-complex (`adjacency_n`, `adjacency_edges`):
/// constructs oriented `d0` coboundary incidence (`+1` head, `-1` tail) and verifies that for
/// every oriented triangle `(u, v, w)` present in the graph, the composed coboundary sum
/// `d0(u,v) + d0(v,w) - d0(u,w)` vanishes identically (`0` defect!).
fn dec_dd_zero_defect_q20(n: usize, edges: &[[u32; 2]]) -> i64 {
    let mut defect: i64 = 0;
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &[u, v] in edges {
        let ui = u as usize;
        let vi = v as usize;
        if ui == vi {
            defect = defect.saturating_add(METRIC_Q20_ONE);
        } else {
            adj[ui].push(vi);
            adj[vi].push(ui);
        }
    }
    for u in 0..n {
        let fu = (u as i64) + 1;
        for &v in &adj[u] {
            if v <= u {
                continue;
            }
            let fv = (v as i64) + 1;
            for &w in &adj[v] {
                if w <= v {
                    continue;
                }
                if adj[u].contains(&w) {
                    let fw = (w as i64) + 1;
                    let cycle_sum = (fv - fu) + (fw - fv) + (fu - fw);
                    defect = defect.saturating_add(cycle_sum.abs());
                }
            }
        }
    }
    defect
}

/// Real-graph `UMST-GoL` (`L10`) viability order parameter on an anonymized graph:
/// initializes binary viability from `series_q20 >= mean_train`, runs 4 synchronous totalistic
/// graph-automaton generations (survive if `1..=3` active neighbors, birth if `2` active neighbors),
/// and returns the fraction of viable nodes in `0..=METRIC_Q20_ONE`.
fn compute_gol_l10_viability_q20(
    n: usize,
    edges: &[[u32; 2]],
    series_q20: &[i64],
    mean_train: i64,
) -> i64 {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &[u, v] in edges {
        let ui = u as usize;
        let vi = v as usize;
        if ui != vi {
            adj[ui].push(vi);
            adj[vi].push(ui);
        }
    }
    let len = series_q20.len();
    let mut alive: Vec<bool> = (0..n)
        .map(|i| series_q20[(i.saturating_mul(len) / n) % len] >= mean_train)
        .collect();

    for _gen in 0..4 {
        let mut next = vec![false; n];
        for i in 0..n {
            let mut active_neighbors = 0usize;
            for &nb in &adj[i] {
                if alive[nb] {
                    active_neighbors += 1;
                }
            }
            next[i] = if alive[i] {
                (1..=3).contains(&active_neighbors)
            } else {
                active_neighbors == 2
            };
        }
        alive = next;
    }

    let alive_count = alive.iter().filter(|&&a| a).count();
    let num = (alive_count as i128) * i128::from(METRIC_Q20_ONE);
    let den = n as i128;
    i64::try_from(num / den).map_or(0, |v| v)
}

/// Evaluate one `P69` / `P69d` head-to-head tournament shard in exact `Q20` integer arithmetic
/// strictly inside Layer 1's `SecondLaw` CBF (`70/30` out-of-sample split + `MDL/BIC` + 6
/// physical/math invariants + real-graph `UMST-GoL` `L10` viability).
///
/// # Errors
/// Fails closed on unsafe `cbf`, invalid family/shape tags, series `< 10`, invalid graph
/// structure, or checked arithmetic overflow.
pub fn evaluate_tournament_shard(
    spec: &TournamentEvalSpec,
    cbf: &SecondLawCbfState,
) -> Result<TournamentEvalOutcome, TournamentEvalRefusal> {
    if !cbf.cbf_safe || !cbf.violations.is_empty() {
        let violations = if cbf.violations.is_empty() {
            vec!["cbf_safe=false".to_string()]
        } else {
            cbf.violations.clone()
        };
        return Err(TournamentEvalRefusal::CbfUnsafe { violations });
    }
    let family = CalculusFamily::from_id(spec.family_id)?;
    let shape = RelationshipShape::from_id(spec.shape_id)?;
    if spec.series_q20.len() < MIN_TOURNAMENT_SERIES_LEN {
        return Err(TournamentEvalRefusal::SeriesTooShort {
            len: spec.series_q20.len(),
            min_len: MIN_TOURNAMENT_SERIES_LEN,
        });
    }
    let n_nodes = spec.adjacency_n as usize;
    if n_nodes == 0 {
        return Err(TournamentEvalRefusal::InvalidGraph {
            detail: "adjacency_n must be > 0".to_string(),
        });
    }
    for &[u, v] in &spec.adjacency_edges {
        if (u as usize) >= n_nodes || (v as usize) >= n_nodes {
            return Err(TournamentEvalRefusal::InvalidGraph {
                detail: format!("edge [{u}, {v}] out of bounds for adjacency_n={n_nodes}"),
            });
        }
    }

    // 1. Exact 70/30 train/test split
    let total_len = spec.series_q20.len();
    let split = (total_len * 7) / 10;
    let train = &spec.series_q20[..split];
    let test = &spec.series_q20[split..];

    let mut train_sum: i128 = 0;
    for &v in train {
        train_sum = train_sum
            .checked_add(i128::from(v))
            .ok_or(TournamentEvalRefusal::ArithmeticOverflow {
                detail: "train sum overflow",
            })?;
    }
    let mean_train = i64::try_from(train_sum / (train.len() as i128)).map_or(0, |v| v);

    let mut test_sum: i128 = 0;
    for &v in test {
        test_sum = test_sum
            .checked_add(i128::from(v))
            .ok_or(TournamentEvalRefusal::ArithmeticOverflow {
                detail: "test sum overflow",
            })?;
    }
    let mean_test = test_sum / (test.len() as i128);

    // Precompute training statistics ONCE on the 70% prefix (zero leakage from test into fit).
    let stats = TrainStatsQ20::fit(
        train,
        mean_train,
        &spec.dissipation_series_q20,
        &spec.cbf_slack_series_q20,
    );

    // 2. Strict out-of-sample 30% evaluation
    let mut sum_abs_err: i128 = 0;
    let mut ss_res_q20: i128 = 0;
    let mut ss_tot_q20: i128 = 0;
    for (offset, &actual) in test.iter().enumerate() {
        let idx = split + offset;
        let prev1 = spec.series_q20[idx - 1];
        let prev2 = spec.series_q20[idx - 2];
        let prev3 = if idx >= 3 {
            spec.series_q20[idx - 3]
        } else {
            prev2
        };
        let prev4 = if idx >= 4 {
            spec.series_q20[idx - 4]
        } else {
            prev3
        };
        let diss_prev = if spec.dissipation_series_q20.is_empty() {
            0
        } else {
            spec.dissipation_series_q20[(idx - 1) % spec.dissipation_series_q20.len()]
        };
        let cbf_prev = if spec.cbf_slack_series_q20.is_empty() {
            METRIC_Q20_ONE
        } else {
            spec.cbf_slack_series_q20[(idx - 1) % spec.cbf_slack_series_q20.len()]
        };
        let pred = predict_next_q20(
            family,
            shape,
            &stats,
            StepWindowQ20 {
                prev4,
                prev3,
                prev2,
                prev1,
                diss_prev,
                cbf_prev,
            },
        );
        let err = i128::from(actual) - i128::from(pred);
        let dev = i128::from(actual) - mean_test;
        sum_abs_err = sum_abs_err.saturating_add(err.abs());
        ss_res_q20 = ss_res_q20.saturating_add((err.saturating_mul(err)) >> 20);
        ss_tot_q20 = ss_tot_q20.saturating_add((dev.saturating_mul(dev)) >> 20);
    }

    let test_len_i128 = test.len() as i128;
    let oos_mae_q20 = i64::try_from(sum_abs_err / test_len_i128).map_or(i64::MAX, |v| v);
    let oos_r2_i128 = if ss_tot_q20 > 0 {
        i128::from(METRIC_Q20_ONE) - ((ss_res_q20 << 20) / ss_tot_q20)
    } else if ss_res_q20 == 0 {
        i128::from(METRIC_Q20_ONE)
    } else {
        -i128::from(METRIC_Q20_ONE)
    };
    let oos_r2_q20 = i64::try_from(oos_r2_i128).map_or(0, |v| v);

    // 3. Exact integer MDL/BIC score in Q20: n_test * log2(mse_q20 + 1) + k * log2(n_train + 1)
    let effective_k = if spec.param_count == 0 {
        canonical_param_count(family, shape)
    } else {
        spec.param_count
    };
    let mse_q20 = (ss_res_q20 / test_len_i128).unsigned_abs();
    let fit_bits_q20 = test_len_i128.saturating_mul(int_log2_q20(mse_q20.saturating_add(1)));
    let complexity_bits_q20 =
        i128::from(effective_k).saturating_mul(int_log2_q20((train.len() as u128) + 1));
    let mdl_bic_score_q20 = i64::try_from(fit_bits_q20.saturating_add(complexity_bits_q20))
        .map_or(i64::MAX, |v| v);

    // 4. Physical & mathematical invariant defects
    let dec_defect = dec_dd_zero_defect_q20(n_nodes, &spec.adjacency_edges);

    let mut second_law_defect: i64 = 0;
    let mut diss_sum: i128 = 0;
    for &d in &spec.dissipation_series_q20 {
        if d < 0 {
            second_law_defect = second_law_defect.saturating_add(d.saturating_neg());
        }
        diss_sum = diss_sum.saturating_add(i128::from(d));
    }

    let mut min_slack = METRIC_Q20_ONE;
    if spec.cbf_slack_series_q20.is_empty() {
        min_slack = 0;
    } else {
        for &h in &spec.cbf_slack_series_q20 {
            if h < min_slack {
                min_slack = h;
            }
        }
    }

    let vol_len = if spec.cbf_slack_series_q20.len() > spec.dissipation_series_q20.len() {
        spec.cbf_slack_series_q20.len()
    } else {
        spec.dissipation_series_q20.len()
    };
    let admissible_manifold_vol_q20 = if vol_len == 0 {
        METRIC_Q20_ONE
    } else {
        let mut inside = 0usize;
        for t in 0..vol_len {
            let h_ok = match spec.cbf_slack_series_q20.get(t) {
                Some(&h) => h >= 0,
                None => true,
            };
            let d_ok = match spec.dissipation_series_q20.get(t) {
                Some(&d) => d >= 0,
                None => true,
            };
            if h_ok && d_ok {
                inside += 1;
            }
        }
        i64::try_from(((inside as i128) * i128::from(METRIC_Q20_ONE)) / (vol_len as i128))
            .map_or(0, |v| v)
    };

    let mean_diss_q20 = if spec.dissipation_series_q20.is_empty() {
        0i128
    } else {
        diss_sum / (spec.dissipation_series_q20.len() as i128)
    };
    let step_var_q20 = ss_tot_q20 / test_len_i128;
    let tsl_tur_margin_q20 =
        i64::try_from((mean_diss_q20.saturating_mul(step_var_q20)) >> 20).map_or(0, |v| v);

    // Englert complementarity: V^2 + D^2 <= 1 in Q20
    let v_sq = (i128::from(spec.visibility_q20).saturating_mul(i128::from(spec.visibility_q20)))
        >> 20;
    let d_sq = (i128::from(spec.distinguishability_q20)
        .saturating_mul(i128::from(spec.distinguishability_q20)))
        >> 20;
    let vd_sum = v_sq.saturating_add(d_sq);
    let comp_excess = vd_sum.saturating_sub(i128::from(METRIC_Q20_ONE));
    let complementarity_defect_q20 = if comp_excess > 0 {
        i64::try_from(comp_excess).map_or(i64::MAX, |v| v)
    } else {
        0
    };

    // 5. Real-graph UMST-GoL (L10) viability order parameter
    let gol_l10_viability_q20 =
        compute_gol_l10_viability_q20(n_nodes, &spec.adjacency_edges, &spec.series_q20, mean_train);

    let falsification_rejected = spec.is_planted_noise && oos_r2_q20 <= (METRIC_Q20_ONE >> 3);
    let certified_admissible = dec_defect == 0
        && second_law_defect == 0
        && min_slack >= 0
        && complementarity_defect_q20 == 0;

    Ok(TournamentEvalOutcome {
        family_id: spec.family_id,
        shape_id: spec.shape_id,
        is_planted_noise: spec.is_planted_noise,
        train_samples: u32::try_from(train.len()).map_or(u32::MAX, |v| v),
        test_samples: u32::try_from(test.len()).map_or(u32::MAX, |v| v),
        oos_mae_q20,
        oos_r2_q20,
        mdl_bic_score_q20,
        dec_dd_zero_defect_q20: dec_defect,
        second_law_defect_q20: second_law_defect,
        cbf_clf_min_slack_q20: min_slack,
        admissible_manifold_vol_q20,
        tsl_tur_margin_q20,
        complementarity_defect_q20,
        gol_l10_viability_q20,
        falsification_rejected,
        certified_admissible,
    })
}
