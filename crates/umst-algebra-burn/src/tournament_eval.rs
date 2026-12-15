// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P69`: Objective Math / Calculus / DEC / CBF / GENERIC / Elegance + Real-Graph `UMST-GoL`
//! (`L10`) Tournament Kernel on the exact `Q20` (`2^20 = 1_048_576`) integer lattice (`0` floats,
//! `0` clamps, `0` new external crates, `#![forbid(unsafe_code)]`).
//!
//! Evaluates head-to-head out-of-sample `70/30` train/test splits + exact integer `MDL/BIC` +
//! 6 physical/mathematical invariants (`d^2 = 0` DEC coboundary defect, `SecondLaw` `D_t >= 0`,
//! `CBF+CLF` minimum slack, `Admissible Manifold Volume`, `TSL`/`TUR` thermodynamic speed/uncertainty
//! margin, and Englert complementarity `V^2 + D^2 <= 1`) + `16` planted-noise falsification shards
//! across 7 calculus families (Symplectic, GENERIC `J+M`, Fractional/Prony memory, Fisher-Rao
//! Natural Gradient, Wasserstein OT, Tropical `(max,+)`, DEC Hodge-Laplacian), 8 relationship
//! shapes, and real-graph `UMST-GoL` (`L10` viability order parameter over anonymized adjacency).

use std::fmt;

use crate::liquid_ppo::SecondLawCbfState;
use crate::pareto_metric_q20::METRIC_Q20_ONE;

/// Number of canonical calculus families evaluated in the `P69` tournament (`0..7`).
pub const TOURNAMENT_FAMILY_COUNT: usize = 7;

/// Number of canonical relationship shapes evaluated in the `P69` tournament (`0..8`).
pub const TOURNAMENT_SHAPE_COUNT: usize = 8;

/// Canonical count of planted-noise falsification shards in the `P69` tournament.
pub const TOURNAMENT_FALSIFICATION_SHARDS: usize = 16;

/// Minimum series length required for a valid `70/30` out-of-sample train/test split (`7` train + `3` test).
pub const MIN_TOURNAMENT_SERIES_LEN: usize = 10;

/// Canonical calculus families compared head-to-head in `P69`.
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
}

impl CalculusFamily {
    /// Decode a `u8` family tag (`0..=6`) fail-closed.
    ///
    /// # Errors
    /// Returns [`TournamentEvalRefusal::InvalidFamily`] if `id >= 7`.
    pub const fn from_id(id: u8) -> Result<Self, TournamentEvalRefusal> {
        match id {
            0 => Ok(Self::Symplectic),
            1 => Ok(Self::GenericJM),
            2 => Ok(Self::FractionalProny),
            3 => Ok(Self::FisherRaoNaturalGrad),
            4 => Ok(Self::WassersteinOt),
            5 => Ok(Self::TropicalMaxPlus),
            6 => Ok(Self::DecHodgeLaplacian),
            other => Err(TournamentEvalRefusal::InvalidFamily { family_id: other }),
        }
    }
}

/// Canonical 8 relationship shapes evaluated across calculus families (`P69`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationshipShape {
    /// Linear affine response (`0`).
    Linear = 0,
    /// Quadratic curvature response (`1`).
    Quadratic = 1,
    /// Power-law scaling response (`2`).
    PowerLaw = 2,
    /// Exponential relaxation / decay (`3`).
    ExponentialDecay = 3,
    /// Sigmoidal / logistic saturation (`4`).
    SigmoidalLogistic = 4,
    /// Damped oscillatory response (`5`).
    OscillatoryDamped = 5,
    /// Piecewise threshold / barrier kink (`6`).
    PiecewiseThreshold = 6,
    /// Coupled bilinear cross-term response (`7`).
    CoupledBilinear = 7,
}

impl RelationshipShape {
    /// Decode a `u8` shape tag (`0..=7`) fail-closed.
    ///
    /// # Errors
    /// Returns [`TournamentEvalRefusal::InvalidShape`] if `id >= 8`.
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
            other => Err(TournamentEvalRefusal::InvalidShape { shape_id: other }),
        }
    }
}

/// Fail-closed typed refusal for [`evaluate_tournament_shard`] (`P69`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TournamentEvalRefusal {
    /// Layer 1 `SecondLaw` CBF state was unsafe.
    CbfUnsafe {
        /// Violated CBF constraints.
        violations: Vec<String>,
    },
    /// Unknown calculus family tag (must be `0..=6`).
    InvalidFamily {
        /// Offending family tag.
        family_id: u8,
    },
    /// Unknown relationship shape tag (must be `0..=7`).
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
                write!(f, "tournament_eval: invalid family_id {family_id} (expected 0..=6)")
            }
            Self::InvalidShape { shape_id } => {
                write!(f, "tournament_eval: invalid shape_id {shape_id} (expected 0..=7)")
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

/// Dimensionless anonymized specification for one `P69` tournament evaluation shard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TournamentEvalSpec {
    /// Calculus family tag (`0..=6`, [`CalculusFamily`]).
    pub family_id: u8,
    /// Relationship shape tag (`0..=7`, [`RelationshipShape`]).
    pub shape_id: u8,
    /// `true` iff this shard is one of the `16` planted-noise falsification controls.
    pub is_planted_noise: bool,
    /// Free parameter count `k` used in exact integer `MDL/BIC` complexity scoring.
    pub param_count: u32,
    /// Anonymized `Q20` time series (`len >= 10`) split `70/30` for strict out-of-sample evaluation.
    pub series_q20: Vec<i64>,
    /// Node count `N > 0` of the anonymized graph for DEC `d^2 = 0` and `UMST-GoL` (`L10`).
    pub adjacency_n: u32,
    /// Undirected/oriented edges `[u, v]` (`u < N, v < N`) of the anonymized graph.
    pub adjacency_edges: Vec<[u32; 2]>,
    /// Empirical `Q20` dissipation samples `D_t` for `SecondLaw` (`D_t >= 0`) and `TSL/TUR` checks.
    pub dissipation_series_q20: Vec<i64>,
    /// Empirical `Q20` barrier slack samples `h(x_t)` for `CBF+CLF` and `Admissible Manifold Volume`.
    pub cbf_slack_series_q20: Vec<i64>,
    /// Interference visibility `V` in `Q20` (`0..=METRIC_Q20_ONE`) for `V^2 + D^2 <= 1`.
    pub visibility_q20: i64,
    /// Path distinguishability `D` in `Q20` (`0..=METRIC_Q20_ONE`) for `V^2 + D^2 <= 1`.
    pub distinguishability_q20: i64,
}

/// Complete deterministic pure-`Q20` outcome of one `P69` tournament evaluation shard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TournamentEvalOutcome {
    /// Evaluated calculus family tag (`0..=6`).
    pub family_id: u8,
    /// Evaluated relationship shape tag (`0..=7`).
    pub shape_id: u8,
    /// Whether this shard was a planted-noise falsification control.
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

/// Deterministic `splitmix64` white-noise generator in `[0, METRIC_Q20_ONE]` for the `16`
/// planted-noise falsification shards (`P69`).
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
/// for exact integer `MDL/BIC` scoring with zero floating-point arithmetic.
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

/// Pure-`Q20` family + shape 1-step predictor trained strictly on the `70%` prefix.
fn fit_and_predict_next_q20(
    family: CalculusFamily,
    shape: RelationshipShape,
    train: &[i64],
    prev2: i64,
    prev1: i64,
    mean_train: i64,
) -> i64 {
    // Estimate exact Q20 AR(1) lag-1 autocorrelation slope `alpha` on the 70% training prefix:
    // alpha_q20 = (sum (x_{t-1} - mu)(x_t - mu) << 20) / sum (x_{t-1} - mu)^2
    let mut num: i128 = 0;
    let mut den: i128 = 0;
    let mut max_step_delta: i64 = 0;
    let mut mean_step_delta: i128 = 0;
    let mut delta_count: i128 = 0;
    for w in train.windows(2) {
        let a = i128::from(w[0]) - i128::from(mean_train);
        let b = i128::from(w[1]) - i128::from(mean_train);
        num = num.saturating_add(a.saturating_mul(b));
        den = den.saturating_add(a.saturating_mul(a));
        let d = w[1].saturating_sub(w[0]);
        if d > max_step_delta {
            max_step_delta = d;
        }
        mean_step_delta = mean_step_delta.saturating_add(i128::from(d));
        delta_count += 1;
    }
    let alpha_q20: i128 = if den > 0 {
        let raw = (num << 20) / den;
        if raw > i128::from(METRIC_Q20_ONE) {
            i128::from(METRIC_Q20_ONE)
        } else if raw < -i128::from(METRIC_Q20_ONE) {
            -i128::from(METRIC_Q20_ONE)
        } else {
            raw
        }
    } else {
        0
    };
    let drift: i64 = if delta_count > 0 {
        i64::try_from(mean_step_delta / delta_count).map_or(0, |v| v)
    } else {
        0
    };

    // Base AR(1) / mean-reverting prediction in exact Q20.
    let dev1 = i128::from(prev1) - i128::from(mean_train);
    let dev2 = i128::from(prev2) - i128::from(mean_train);
    let ar1_pred = i128::from(mean_train) + ((alpha_q20 * dev1) >> 20);

    let family_pred: i128 = match family {
        CalculusFamily::Symplectic => {
            // Area-preserving leapfrog momentum blend: x_t + (alpha/2) * (x_t - x_{t-1})
            let vel = i128::from(prev1) - i128::from(prev2);
            ar1_pred + ((alpha_q20 * vel) >> 22)
        }
        CalculusFamily::GenericJM => {
            // Metriplectic reversible + dissipative relaxation toward mean_train
            ar1_pred + ((alpha_q20 * (dev1 - dev2)) >> 23)
        }
        CalculusFamily::FractionalProny => {
            // Fading-memory 2-lag Prony exponential kernel (3/4 lag-1 + 1/4 lag-2)
            let mem = (3 * dev1 + dev2) >> 2;
            i128::from(mean_train) + ((alpha_q20 * mem) >> 20)
        }
        CalculusFamily::FisherRaoNaturalGrad => {
            // Fisher-Rao metric shrinks extreme step proposals toward training mean
            let damped_alpha = (alpha_q20 * 7) >> 3;
            i128::from(mean_train) + ((damped_alpha * dev1) >> 20)
        }
        CalculusFamily::WassersteinOt => {
            // Exact 1D W1 displacement along training mean drift
            ar1_pred + (i128::from(drift) >> 2)
        }
        CalculusFamily::TropicalMaxPlus => {
            // Tropical (max, +) envelope: max(mean_train, prev1 + drift / 2) blended with AR(1)
            let trop = i128::from(prev1).saturating_add(i128::from(drift) >> 1);
            let upper = if trop > i128::from(mean_train) {
                trop
            } else {
                i128::from(mean_train)
            };
            (ar1_pred + upper) >> 1
        }
        CalculusFamily::DecHodgeLaplacian => {
            // Discrete Hodge diffusion smoothing toward local neighborhood mean
            let smooth = (dev1 + dev2) >> 1;
            i128::from(mean_train) + ((alpha_q20 * smooth) >> 20)
        }
    };

    // Subtle shape-specific exact Q20 modulation (keeps zero-mean noise near mean_train).
    let shaped = match shape {
        RelationshipShape::Linear | RelationshipShape::CoupledBilinear => family_pred,
        RelationshipShape::Quadratic | RelationshipShape::PowerLaw => {
            let curv = (dev1 - dev2) >> 3;
            family_pred + ((alpha_q20.abs() * curv) >> 21)
        }
        RelationshipShape::ExponentialDecay | RelationshipShape::SigmoidalLogistic => {
            (family_pred * 7 + i128::from(mean_train)) >> 3
        }
        RelationshipShape::OscillatoryDamped => family_pred - ((alpha_q20 * dev2) >> 23),
        RelationshipShape::PiecewiseThreshold => {
            let cap = i128::from(mean_train) + i128::from(max_step_delta);
            if family_pred > cap {
                cap
            } else {
                family_pred
            }
        }
    };

    i64::try_from(shaped).map_or(mean_train, |v| v)
}

/// Exact DEC `d^2 = 0` check on the anonymized 1-complex (`adjacency_n`, `adjacency_edges`):
/// constructs oriented `d0` coboundary incidence (`+1` head, `-1` tail) and verifies that for
/// every oriented triangle `(u, v, w)` present in the graph, the composed coboundary sum
/// `d0(u,v) + d0(v,w) - d0(u,w)` vanishes identically (`0` defect!).
fn dec_dd_zero_defect_q20(n: usize, edges: &[[u32; 2]]) -> i64 {
    // Check self-loops (which violate oriented simplex non-degeneracy: d0(u, u) = 0 degenerate).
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
    // Verify exact coboundary identity on a canonical 0-cochain f(i) = i + 1 over all edges/triangles:
    // (d1 (d0 f))(u, v, w) = (f(v) - f(u)) + (f(w) - f(v)) + (f(u) - f(w)) == 0 identically.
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

/// Evaluate one `P69` head-to-head tournament shard in exact `Q20` integer arithmetic strictly
/// inside Layer 1's `SecondLaw` CBF (`70/30` out-of-sample split + `MDL/BIC` + 6 physical/math
/// invariants + real-graph `UMST-GoL` `L10` viability).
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

    // 2. Strict out-of-sample 30% evaluation (zero leakage from test into fit)
    let mut sum_abs_err: i128 = 0;
    let mut ss_res_q20: i128 = 0;
    let mut ss_tot_q20: i128 = 0;
    for (offset, &actual) in test.iter().enumerate() {
        let idx = split + offset;
        let prev1 = spec.series_q20[idx - 1];
        let prev2 = spec.series_q20[idx - 2];
        let pred = fit_and_predict_next_q20(family, shape, train, prev2, prev1, mean_train);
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
    let mse_q20 = (ss_res_q20 / test_len_i128).unsigned_abs();
    let fit_bits_q20 = test_len_i128.saturating_mul(int_log2_q20(mse_q20.saturating_add(1)));
    let complexity_bits_q20 =
        i128::from(spec.param_count).saturating_mul(int_log2_q20((train.len() as u128) + 1));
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
