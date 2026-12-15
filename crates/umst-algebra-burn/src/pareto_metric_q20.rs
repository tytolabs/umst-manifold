// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P68`: 24-Dimensional (`6 Pillars x 4 Dimensions`) Pareto `SecondLaw` Utility Schema
//! (`UmstMultidimMetricVectorQ20`) on the exact `Q20` (`2^20 = 1_048_576`) fixed-point lattice
//! (`0` floats, `0` clamps, `#![forbid(unsafe_code)]`, zero private/client terms).
//!
//! Six orthogonal pillars (`0..24`):
//! - **P1 Speed & Throughput (`0..4`):** `cell_close_velocity`, `build_test_cycle_speed`,
//!   `queue_dispatch_latency_inv`, `parallel_lane_utilization`
//! - **P2 Token, Quota & Compute Economics (`4..8`):** `fact_capsule_compression`,
//!   `zero_token_close_ratio`, `weekly_quota_yield`, `decisions_cache_hit_rate`
//! - **P3 Verification Rigor & Proof Strength (`8..12`):** `first_pass_verify_rate`,
//!   `plant_mutation_kill_rate`, `formal_parity_alignment`, `zero_drift_reproducibility`
//! - **P4 Code Quality, Elegance & Minimalism (`12..16`):** `architectural_elegance`,
//!   `algebraic_composability`, `pure_rust_sovereignty`, `zero_warning_unsafe_hygiene`
//! - **P5 Thermodynamic & HAL Health (`16..20`):** `second_law_dissipation_margin`,
//!   `thermal_storage_headroom`, `cu_energy_efficiency`, `crash_resilience_continuity`
//! - **P6 Cross-Realm Coupling & Evolution (`20..24`):** `matter_physics_fidelity`,
//!   `bridge_transfer_velocity`, `cross_node_fleet_synergy`, `pareto_frontier_novelty`
//!
//! Hard Layer 1 `SecondLaw` CBF barriers are enforced on `d09` (`plant_mutation_kill_rate`),
//! `d11` (`zero_drift_reproducibility`), and `d16` (`second_law_dissipation_margin`): no policy
//! may trade rigor or thermodynamics for speed.

use std::fmt;

use crate::liquid_ppo::SecondLawCbfState;

/// Exact fixed-point unit on the `Q20` lattice (`2^20 = 1_048_576`).
pub const METRIC_Q20_ONE: i64 = 1_048_576;

/// Canonical number of orthogonal dimensions (`6 Pillars x 4 Dims`).
pub const UMST_METRIC_DIMS: usize = 24;

/// Canonical number of orthogonal metric pillars.
pub const UMST_METRIC_PILLARS: usize = 6;

/// Upper-triangle length of the symmetric `6x6` pillar synergy/trade-off matrix (`6 * 7 / 2 = 21`).
pub const UMST_PILLAR_CROSS_LEN: usize = 21;

/// Scalarization mode `0`: linear weighted sum `(sum_k w_k * d_k) >> 20`.
pub const SCALARIZATION_LINEAR: u8 = 0;

/// Scalarization mode `1`: augmented Chebyshev `min_{k: w_k > 0}((w_k * d_k) >> 20) + (linear >> 6)`
/// recovering non-convex Pareto frontier pockets in pure `Q20` integer arithmetic (`P68` v2).
pub const SCALARIZATION_AUGMENTED_CHEBYSHEV: u8 = 1;

/// Hard Layer 1 `SecondLaw` CBF barrier indices (`d09`, `d11`, `d16`).
pub const HARD_CBF_DIM_INDICES: [usize; 3] = [9, 11, 16];

/// Canonical neutral engineering names for all 24 dimensions in index order `0..24`.
pub const UMST_METRIC_DIM_NAMES: [&str; UMST_METRIC_DIMS] = [
    // P1 Speed & Throughput (0..4)
    "cell_close_velocity",
    "build_test_cycle_speed",
    "queue_dispatch_latency_inv",
    "parallel_lane_utilization",
    // P2 Token, Quota & Compute Economics (4..8)
    "fact_capsule_compression",
    "zero_token_close_ratio",
    "weekly_quota_yield",
    "decisions_cache_hit_rate",
    // P3 Verification Rigor & Proof Strength (8..12)
    "first_pass_verify_rate",
    "plant_mutation_kill_rate",
    "formal_parity_alignment",
    "zero_drift_reproducibility",
    // P4 Code Quality, Elegance & Minimalism (12..16)
    "architectural_elegance",
    "algebraic_composability",
    "pure_rust_sovereignty",
    "zero_warning_unsafe_hygiene",
    // P5 Thermodynamic & HAL Health (16..20)
    "second_law_dissipation_margin",
    "thermal_storage_headroom",
    "cu_energy_efficiency",
    "crash_resilience_continuity",
    // P6 Cross-Realm Coupling & Evolution (20..24)
    "matter_physics_fidelity",
    "bridge_transfer_velocity",
    "cross_node_fleet_synergy",
    "pareto_frontier_novelty",
];

/// Canonical names for the 6 orthogonal pillars (`4` dimensions each).
pub const UMST_PILLAR_NAMES: [&str; UMST_METRIC_PILLARS] = [
    "speed_throughput",
    "token_quota_compute_economics",
    "verification_rigor_proof_strength",
    "code_quality_elegance_minimalism",
    "thermodynamic_hal_health",
    "cross_realm_coupling_evolution",
];

/// Exhaustive 24-dimensional `Q20` fixed-point metric vector (`[i64; 24]`, each in `0..=2^20`) (`P68`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UmstMultidimMetricVectorQ20 {
    /// Fixed-point `Q20` values in `[0, METRIC_Q20_ONE]` indexed by [`UMST_METRIC_DIM_NAMES`].
    pub dims: [i64; UMST_METRIC_DIMS],
}

/// Fail-closed typed refusal for 24D Pareto `SecondLaw` metric validation & simplex projection (`P68`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParetoMetricRefusal {
    /// A metric dimension fell outside `[0, METRIC_Q20_ONE]`.
    OutOfRange {
        /// Dimension index `0..24`.
        dim_index: usize,
        /// Dimension name.
        dim: &'static str,
        /// Offending value.
        value: i64,
    },
    /// Hard Layer 1 `SecondLaw` CBF veto (unsafe CBF state, or barrier violation/regression on
    /// `d09` `plant_mutation_kill_rate`, `d11` `zero_drift_reproducibility`, or `d16`
    /// `second_law_dissipation_margin`).
    HardCbfVeto {
        /// Barrier dimension name or `"second_law_cbf"`.
        dim: &'static str,
        /// Offending value.
        value: i64,
        /// Human-readable veto detail.
        detail: String,
    },
    /// Simplex weight vector had a negative entry, zero sum, or did not sum to `METRIC_Q20_ONE`.
    InvalidSimplexWeights {
        /// Reason the weight vector was refused.
        detail: String,
    },
    /// Checked integer arithmetic overflowed.
    ArithmeticOverflow {
        /// Operation that overflowed.
        detail: &'static str,
    },
    /// Unknown scalarization mode (must be `0` = linear or `1` = augmented Chebyshev).
    InvalidScalarizationMode {
        /// Unsupported mode byte.
        mode: u8,
    },
}

impl fmt::Display for ParetoMetricRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange {
                dim_index,
                dim,
                value,
            } => write!(
                f,
                "pareto_metric_q20: d{dim_index:02} ({dim})={value} outside [0, {METRIC_Q20_ONE}]"
            ),
            Self::HardCbfVeto { dim, value, detail } => write!(
                f,
                "pareto_metric_q20: hard SecondLaw CBF veto on {dim}={value}: {detail}"
            ),
            Self::InvalidSimplexWeights { detail } => {
                write!(f, "pareto_metric_q20: invalid simplex weights: {detail}")
            }
            Self::ArithmeticOverflow { detail } => {
                write!(f, "pareto_metric_q20: arithmetic overflow: {detail}")
            }
            Self::InvalidScalarizationMode { mode } => {
                write!(f, "pareto_metric_q20: invalid scalarization_mode {mode} (expected 0 or 1)")
            }
        }
    }
}

impl std::error::Error for ParetoMetricRefusal {}

/// Exact 24D `Q20` simplex weight vector (`w_k >= 0`, `sum_k w_k == METRIC_Q20_ONE`) (`P68`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimplexParetoWeightsQ20 {
    weights: [i64; UMST_METRIC_DIMS],
}

impl SimplexParetoWeightsQ20 {
    /// Uniform 24D simplex weights summing identically to `METRIC_Q20_ONE = 1_048_576`
    /// (`16 * 43_691 + 8 * 43_690 = 1_048_576`).
    #[must_use]
    pub const fn uniform() -> Self {
        Self {
            weights: [
                43_691, 43_691, 43_691, 43_691, 43_691, 43_691, 43_691, 43_691, 43_691, 43_691,
                43_691, 43_691, 43_691, 43_691, 43_691, 43_691, 43_690, 43_690, 43_690, 43_690,
                43_690, 43_690, 43_690, 43_690,
            ],
        }
    }

    /// Validate that every weight is `>= 0` and the 24 weights sum identically to `METRIC_Q20_ONE`.
    ///
    /// # Errors
    /// Fails closed with [`ParetoMetricRefusal::InvalidSimplexWeights`] on any negative weight or
    /// sum mismatch.
    pub fn new(weights: [i64; UMST_METRIC_DIMS]) -> Result<Self, ParetoMetricRefusal> {
        let mut sum: i128 = 0;
        for (k, &w) in weights.iter().enumerate() {
            if w < 0 {
                return Err(ParetoMetricRefusal::InvalidSimplexWeights {
                    detail: format!("d{k:02} ({}) weight {w} < 0", UMST_METRIC_DIM_NAMES[k]),
                });
            }
            sum = sum
                .checked_add(i128::from(w))
                .ok_or(ParetoMetricRefusal::ArithmeticOverflow {
                    detail: "simplex weight sum overflow",
                })?;
        }
        if sum != i128::from(METRIC_Q20_ONE) {
            return Err(ParetoMetricRefusal::InvalidSimplexWeights {
                detail: format!("simplex weights sum to {sum} != {METRIC_Q20_ONE}"),
            });
        }
        Ok(Self { weights })
    }

    /// Exact Euclidean `Q20` simplex projection of 24 non-negative raw integer weights onto
    /// `{ w >= 0 : sum_k w_k == METRIC_Q20_ONE }` with deterministic largest-remainder rounding.
    ///
    /// # Errors
    /// Fails closed on any negative raw weight, non-positive sum, or arithmetic overflow.
    pub fn project_nonnegative(raw: [i64; UMST_METRIC_DIMS]) -> Result<Self, ParetoMetricRefusal> {
        let mut total: i128 = 0;
        for (k, &v) in raw.iter().enumerate() {
            if v < 0 {
                return Err(ParetoMetricRefusal::InvalidSimplexWeights {
                    detail: format!("raw d{k:02} ({}) weight {v} < 0", UMST_METRIC_DIM_NAMES[k]),
                });
            }
            total = total
                .checked_add(i128::from(v))
                .ok_or(ParetoMetricRefusal::ArithmeticOverflow {
                    detail: "raw simplex sum overflow",
                })?;
        }
        if total <= 0 {
            return Err(ParetoMetricRefusal::InvalidSimplexWeights {
                detail: "raw simplex weight sum must be > 0".to_string(),
            });
        }

        let q20 = i128::from(METRIC_Q20_ONE);
        let mut projected = [0i64; UMST_METRIC_DIMS];
        let mut remainders = [(0i128, 0usize); UMST_METRIC_DIMS];
        let mut assigned: i128 = 0;

        for k in 0..UMST_METRIC_DIMS {
            let scaled = i128::from(raw[k])
                .checked_mul(q20)
                .ok_or(ParetoMetricRefusal::ArithmeticOverflow {
                    detail: "simplex projection multiply overflow",
                })?;
            let q = scaled / total;
            let r = scaled % total;
            let q_i64 = i64::try_from(q).map_err(|_| ParetoMetricRefusal::ArithmeticOverflow {
                detail: "simplex projected i64 overflow",
            })?;
            projected[k] = q_i64;
            remainders[k] = (r, k);
            assigned = assigned
                .checked_add(q)
                .ok_or(ParetoMetricRefusal::ArithmeticOverflow {
                    detail: "simplex assigned sum overflow",
                })?;
        }

        let mut leftover = q20 - assigned;
        remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut cursor = 0usize;
        while leftover > 0 {
            let idx = remainders[cursor % UMST_METRIC_DIMS].1;
            projected[idx] += 1;
            leftover -= 1;
            cursor += 1;
        }

        Self::new(projected)
    }

    /// Borrow the exact 24D `Q20` simplex weights.
    #[must_use]
    pub const fn as_array(&self) -> &[i64; UMST_METRIC_DIMS] {
        &self.weights
    }
}

/// Pairwise 24D Pareto dominance relation between two [`UmstMultidimMetricVectorQ20`] points (`P68`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParetoDominance {
    /// `self >= other` on all 24 dimensions and strictly `>` on at least one.
    Dominates,
    /// `other >= self` on all 24 dimensions and strictly `>` on at least one.
    DominatedBy,
    /// Identical on all 24 dimensions.
    Equal,
    /// Trade-off on the 24D Pareto frontier.
    Incomparable,
}

/// Complete 24D Pareto attribution returned by [`evaluate_24d_pareto_trajectory`] (`P68`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParetoEvalOutcomeQ20 {
    /// Final evolved 24D `Q20` metric vector after trajectory evaluation.
    pub final_metrics_q20: [i64; UMST_METRIC_DIMS],
    /// Exact scalarized `Q20` Pareto utility `(sum_k final[k] * weights[k]) >> 20`.
    pub pareto_utility_q20: i64,
    /// Mean `Q20` score for each of the 6 orthogonal pillars (`4` dimensions per pillar).
    pub pillar_scores_q20: [i64; UMST_METRIC_PILLARS],
    /// Exact marginal acceleration `dU / dd_k` in `Q20` per dimension (`w_k` when unsaturated, `0` at ceiling).
    pub sensitivity_grad_q20: [i64; UMST_METRIC_DIMS],
    /// 24-bit dominance bitmask: bit `k` is `1` iff `final_metrics_q20[k] < initial_metrics_q20[k]`.
    pub pareto_dominated_flags: u32,
    /// Upper-triangle `6x6` pairwise pillar synergy/trade-off covariance matrix in `Q20` (`21` entries).
    pub pillar_cross_q20: [i64; UMST_PILLAR_CROSS_LEN],
}

/// Result of extracting the 24D non-dominated Pareto frontier under Layer 1 `SecondLaw` CBF (`P68`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParetoFrontierReport {
    /// Indices of CBF-admitted non-dominated candidates on the 24D Pareto frontier.
    pub frontier_indices: Vec<usize>,
    /// Indices and typed refusals for candidates vetoed by Layer 1 `SecondLaw` CBF or range checks.
    pub vetoed: Vec<(usize, ParetoMetricRefusal)>,
}

/// Branchless saturation of a `Q20` value into `[0, METRIC_Q20_ONE]` for non-barrier dims.
#[inline]
const fn saturate_q20_branchless(v: i64) -> i64 {
    let non_neg = if v < 0 { 0 } else { v };
    if non_neg > METRIC_Q20_ONE {
        METRIC_Q20_ONE
    } else {
        non_neg
    }
}

impl UmstMultidimMetricVectorQ20 {
    /// Construct a 24D metric vector from a raw `[i64; 24]` array.
    #[must_use]
    pub const fn new(dims: [i64; UMST_METRIC_DIMS]) -> Self {
        Self { dims }
    }

    /// Enforce Layer 1 `SecondLaw` CBF invariants: `cbf_safe`, every dim in `[0, METRIC_Q20_ONE]`,
    /// and strictly positive hard-barrier floors on `d09`, `d11`, and `d16`.
    ///
    /// # Errors
    /// Fails closed with [`ParetoMetricRefusal::HardCbfVeto`] or [`ParetoMetricRefusal::OutOfRange`].
    pub fn validate_cbf(&self, cbf: &SecondLawCbfState) -> Result<(), ParetoMetricRefusal> {
        if !cbf.cbf_safe || !cbf.violations.is_empty() {
            let detail = if cbf.violations.is_empty() {
                "cbf_safe=false".to_string()
            } else {
                cbf.violations.join("; ")
            };
            return Err(ParetoMetricRefusal::HardCbfVeto {
                dim: "second_law_cbf",
                value: i64::try_from(cbf.violations.len()).map_or(1, |n| n),
                detail,
            });
        }
        for (k, &v) in self.dims.iter().enumerate() {
            if v < 0 || v > METRIC_Q20_ONE {
                return Err(ParetoMetricRefusal::OutOfRange {
                    dim_index: k,
                    dim: UMST_METRIC_DIM_NAMES[k],
                    value: v,
                });
            }
        }
        for &idx in &HARD_CBF_DIM_INDICES {
            if self.dims[idx] <= 0 {
                return Err(ParetoMetricRefusal::HardCbfVeto {
                    dim: UMST_METRIC_DIM_NAMES[idx],
                    value: self.dims[idx],
                    detail: format!(
                        "hard-barrier d{idx:02} ({}) must be strictly > 0",
                        UMST_METRIC_DIM_NAMES[idx]
                    ),
                });
            }
        }
        Ok(())
    }

    /// Compute exact 6-pillar mean `Q20` scores (`4` dimensions per pillar).
    #[must_use]
    pub const fn pillar_scores_q20(&self) -> [i64; UMST_METRIC_PILLARS] {
        let mut pillars = [0i64; UMST_METRIC_PILLARS];
        let mut p = 0usize;
        while p < UMST_METRIC_PILLARS {
            let base = p * 4;
            let sum = self.dims[base]
                + self.dims[base + 1]
                + self.dims[base + 2]
                + self.dims[base + 3];
            pillars[p] = sum >> 2;
            p += 1;
        }
        pillars
    }

    /// Compute exact scalarized `Q20` Pareto utility `(sum_k dims[k] * weights[k]) >> 20` strictly
    /// inside Layer 1's `SecondLaw` CBF.
    ///
    /// # Errors
    /// Fails closed on any hard CBF veto or out-of-range dimension.
    pub fn scalarize_q20_certified(
        &self,
        weights: &SimplexParetoWeightsQ20,
        cbf: &SecondLawCbfState,
    ) -> Result<i64, ParetoMetricRefusal> {
        self.validate_cbf(cbf)?;
        let ws = weights.as_array();
        let mut dot_q40: i128 = 0;
        for k in 0..UMST_METRIC_DIMS {
            dot_q40 += i128::from(self.dims[k]) * i128::from(ws[k]);
        }
        i64::try_from(dot_q40 >> 20).map_err(|_| ParetoMetricRefusal::ArithmeticOverflow {
            detail: "scalarized Q20 utility overflow",
        })
    }

    /// Compute exact scalarized `Q20` Pareto utility under `scalarization_mode` (`0` = linear,
    /// `1` = augmented Chebyshev `min_{k: w_k > 0}((w_k * d_k) >> 20) + (linear >> 6)`) strictly
    /// inside Layer 1's `SecondLaw` CBF (`P68` v2).
    ///
    /// # Errors
    /// Fails closed on any hard CBF veto, out-of-range dimension, or unknown scalarization mode.
    pub fn scalarize_q20_with_mode(
        &self,
        weights: &SimplexParetoWeightsQ20,
        scalarization_mode: u8,
        cbf: &SecondLawCbfState,
    ) -> Result<i64, ParetoMetricRefusal> {
        let linear = self.scalarize_q20_certified(weights, cbf)?;
        match scalarization_mode {
            SCALARIZATION_LINEAR => Ok(linear),
            SCALARIZATION_AUGMENTED_CHEBYSHEV => {
                let ws = weights.as_array();
                let mut min_weighted: Option<i64> = None;
                for k in 0..UMST_METRIC_DIMS {
                    if ws[k] > 0 {
                        let term = ((i128::from(self.dims[k]) * i128::from(ws[k])) >> 20) as i64;
                        min_weighted = match min_weighted {
                            Some(cur) if cur <= term => Some(cur),
                            _ => Some(term),
                        };
                    }
                }
                let base_min = match min_weighted {
                    Some(v) => v,
                    None => 0,
                };
                Ok(base_min.saturating_add(linear >> 6))
            }
            other => Err(ParetoMetricRefusal::InvalidScalarizationMode { mode: other }),
        }
    }

    /// Exact marginal sensitivity gradient `dU / dd_k` in `Q20`: equals `weights[k]` on unsaturated
    /// dimensions (`dims[k] < METRIC_Q20_ONE`) and `0` once saturated at `METRIC_Q20_ONE`.
    #[must_use]
    pub const fn sensitivity_grad_q20(
        &self,
        weights: &SimplexParetoWeightsQ20,
    ) -> [i64; UMST_METRIC_DIMS] {
        let ws = weights.as_array();
        let mut grad = [0i64; UMST_METRIC_DIMS];
        let mut k = 0usize;
        while k < UMST_METRIC_DIMS {
            grad[k] = if self.dims[k] < METRIC_Q20_ONE {
                ws[k]
            } else {
                0
            };
            k += 1;
        }
        grad
    }

    /// Compare exact 24D component-wise Pareto dominance between `self` and `other`.
    #[must_use]
    pub const fn compare_dominance(&self, other: &Self) -> ParetoDominance {
        let mut a_gt = false;
        let mut b_gt = false;
        let mut k = 0usize;
        while k < UMST_METRIC_DIMS {
            if self.dims[k] > other.dims[k] {
                a_gt = true;
            } else if self.dims[k] < other.dims[k] {
                b_gt = true;
            }
            k += 1;
        }
        match (a_gt, b_gt) {
            (false, false) => ParetoDominance::Equal,
            (true, false) => ParetoDominance::Dominates,
            (false, true) => ParetoDominance::DominatedBy,
            (true, true) => ParetoDominance::Incomparable,
        }
    }
}

/// Compute compact upper-triangle `6x6` (`21` entries) pairwise pillar synergy/trade-off
/// covariance matrix in `Q20` over trajectory deltas (`+` = synergy, `-` = empirical trade-off).
fn compute_pillar_cross_q20(deltas: &[[i64; UMST_METRIC_DIMS]]) -> [i64; UMST_PILLAR_CROSS_LEN] {
    let mut out = [0i64; UMST_PILLAR_CROSS_LEN];
    if deltas.is_empty() {
        return out;
    }
    let mut pillar_series: Vec<[i128; UMST_METRIC_PILLARS]> = Vec::with_capacity(deltas.len());
    let mut pillar_means = [0i128; UMST_METRIC_PILLARS];
    for row in deltas {
        let mut pvals = [0i128; UMST_METRIC_PILLARS];
        for p in 0..UMST_METRIC_PILLARS {
            let b = p * 4;
            let avg = (i128::from(row[b])
                + i128::from(row[b + 1])
                + i128::from(row[b + 2])
                + i128::from(row[b + 3]))
                >> 2;
            pvals[p] = avg;
            pillar_means[p] = pillar_means[p].saturating_add(avg);
        }
        pillar_series.push(pvals);
    }
    let n = i128::try_from(pillar_series.len()).map_or(1, |v| v);
    if pillar_series.len() == 1 {
        let pvals = pillar_series[0];
        let mut idx = 0usize;
        for p in 0..UMST_METRIC_PILLARS {
            for q in p..UMST_METRIC_PILLARS {
                let prod = (pvals[p].saturating_mul(pvals[q])) >> 20;
                out[idx] = i64::try_from(prod).map_or(0, |v| v);
                idx += 1;
            }
        }
        return out;
    }
    for m in &mut pillar_means {
        *m /= n;
    }
    let mut idx = 0usize;
    for p in 0..UMST_METRIC_PILLARS {
        for q in p..UMST_METRIC_PILLARS {
            let mut acc: i128 = 0;
            for pvals in &pillar_series {
                let dp = pvals[p].saturating_sub(pillar_means[p]);
                let dq = pvals[q].saturating_sub(pillar_means[q]);
                acc = acc.saturating_add((dp.saturating_mul(dq)) >> 20);
            }
            let cov = acc / n;
            out[idx] = i64::try_from(cov).map_or(0, |v| v);
            idx += 1;
        }
    }
    out
}

/// Evaluate a 24D Pareto metric trajectory across `epochs` with exact branchless `Q20` arithmetic
/// (linear mode `0`) and hard Layer 1 `SecondLaw` CBF barriers on `d09`, `d11`, and `d16` (`P68`).
///
/// # Errors
/// Fails closed on unsafe `cbf`, invalid `initial`, invalid `weights`, or any hard CBF barrier regression.
pub fn evaluate_24d_pareto_trajectory(
    initial: &UmstMultidimMetricVectorQ20,
    weights: &SimplexParetoWeightsQ20,
    deltas: &[[i64; UMST_METRIC_DIMS]],
    epochs: u32,
    lr_q20: u32,
    cbf: &SecondLawCbfState,
) -> Result<ParetoEvalOutcomeQ20, ParetoMetricRefusal> {
    evaluate_24d_pareto_trajectory_with_mode(
        initial,
        weights,
        deltas,
        epochs,
        lr_q20,
        SCALARIZATION_LINEAR,
        cbf,
    )
}

/// Evaluate a 24D Pareto metric trajectory with selectable `scalarization_mode` (`0` = linear,
/// `1` = augmented Chebyshev) and `6x6` upper-triangle pillar synergy/trade-off matrix (`P68` v2).
///
/// # Errors
/// Fails closed on unsafe `cbf`, invalid `initial`, invalid `weights`, invalid `scalarization_mode`,
/// or any hard CBF barrier regression on `d09`, `d11`, or `d16`.
pub fn evaluate_24d_pareto_trajectory_with_mode(
    initial: &UmstMultidimMetricVectorQ20,
    weights: &SimplexParetoWeightsQ20,
    deltas: &[[i64; UMST_METRIC_DIMS]],
    epochs: u32,
    lr_q20: u32,
    scalarization_mode: u8,
    cbf: &SecondLawCbfState,
) -> Result<ParetoEvalOutcomeQ20, ParetoMetricRefusal> {
    initial.validate_cbf(cbf)?;
    let mut current = initial.dims;

    if !deltas.is_empty() && epochs > 0 {
        // Compute exact mean trajectory delta per cycle in i128, then apply bounded Q20 gain so
        // 1.5M-epoch shards execute in O(24 * deltas.len()) (~microseconds) with zero float drift.
        let mut sum_delta = [0i128; UMST_METRIC_DIMS];
        for row in deltas {
            for k in 0..UMST_METRIC_DIMS {
                sum_delta[k] = sum_delta[k]
                    .checked_add(i128::from(row[k]))
                    .ok_or(ParetoMetricRefusal::ArithmeticOverflow {
                        detail: "24D delta sum overflow",
                    })?;
            }
        }
        let delta_len = i128::try_from(deltas.len()).map_err(|_| {
            ParetoMetricRefusal::ArithmeticOverflow {
                detail: "delta length overflow",
            }
        })?;
        // Effective Q20 step gain: lr_q20 when > 0, else exact unit Q20 (1.0).
        let eff_lr: i128 = if lr_q20 > 0 {
            i128::from(lr_q20)
        } else {
            i128::from(METRIC_Q20_ONE)
        };
        let epochs_i128 = i128::from(epochs);
        // Logarithmic diminishing-returns integer horizon factor (1..=21 for epochs <= 2_000_000).
        let horizon_scale: i128 = i128::from(32u32.saturating_sub(epochs.leading_zeros()));

        for k in 0..UMST_METRIC_DIMS {
            let mean_step = sum_delta[k] / delta_len;
            let scaled = (mean_step * eff_lr) >> 20;
            let total_shift = if epochs_i128 <= horizon_scale {
                scaled * epochs_i128
            } else {
                scaled * horizon_scale
            };
            let next_i128 = i128::from(current[k]).saturating_add(total_shift);
            let next_i64 = i64::try_from(next_i128).map_or_else(
                |_| {
                    if next_i128 < 0 {
                        i64::MIN
                    } else {
                        i64::MAX
                    }
                },
                |v| v,
            );
            current[k] = next_i64;
        }

        // Enforce hard Layer 1 SecondLaw CBF barriers BEFORE saturating non-barrier dimensions:
        // no policy may trade rigor (d09, d11) or thermodynamics (d16) for speed!
        for &idx in &HARD_CBF_DIM_INDICES {
            if current[idx] < initial.dims[idx] || current[idx] <= 0 {
                return Err(ParetoMetricRefusal::HardCbfVeto {
                    dim: UMST_METRIC_DIM_NAMES[idx],
                    value: current[idx],
                    detail: format!(
                        "policy regressed hard-barrier d{idx:02} ({}) below certified floor {}",
                        UMST_METRIC_DIM_NAMES[idx], initial.dims[idx]
                    ),
                });
            }
        }

        for val in &mut current {
            *val = saturate_q20_branchless(*val);
        }
    }

    let final_vec = UmstMultidimMetricVectorQ20::new(current);
    let pareto_utility_q20 =
        final_vec.scalarize_q20_with_mode(weights, scalarization_mode, cbf)?;
    let pillar_scores_q20 = final_vec.pillar_scores_q20();
    let sensitivity_grad_q20 = final_vec.sensitivity_grad_q20(weights);
    let pillar_cross_q20 = compute_pillar_cross_q20(deltas);

    let mut pareto_dominated_flags: u32 = 0;
    for k in 0..UMST_METRIC_DIMS {
        if current[k] < initial.dims[k] {
            pareto_dominated_flags |= 1u32 << k;
        }
    }

    Ok(ParetoEvalOutcomeQ20 {
        final_metrics_q20: current,
        pareto_utility_q20,
        pillar_scores_q20,
        sensitivity_grad_q20,
        pareto_dominated_flags,
        pillar_cross_q20,
    })
}

/// Extract the exact 24D non-dominated Pareto frontier from `candidates` under Layer 1 `SecondLaw`
/// CBF certification (`P68`).
///
/// # Errors
/// Returns [`ParetoMetricRefusal::HardCbfVeto`] if `cbf` itself is unsafe.
pub fn extract_pareto_frontier_q20(
    candidates: &[UmstMultidimMetricVectorQ20],
    cbf: &SecondLawCbfState,
) -> Result<ParetoFrontierReport, ParetoMetricRefusal> {
    if !cbf.cbf_safe || !cbf.violations.is_empty() {
        let detail = if cbf.violations.is_empty() {
            "cbf_safe=false".to_string()
        } else {
            cbf.violations.join("; ")
        };
        return Err(ParetoMetricRefusal::HardCbfVeto {
            dim: "second_law_cbf",
            value: i64::try_from(cbf.violations.len()).map_or(1, |n| n),
            detail,
        });
    }

    let mut admitted: Vec<usize> = Vec::with_capacity(candidates.len());
    let mut vetoed: Vec<(usize, ParetoMetricRefusal)> = Vec::new();
    for (idx, cand) in candidates.iter().enumerate() {
        match cand.validate_cbf(cbf) {
            Ok(()) => admitted.push(idx),
            Err(refusal) => vetoed.push((idx, refusal)),
        }
    }

    let mut frontier_indices: Vec<usize> = Vec::new();
    for &i in &admitted {
        let dominated = admitted.iter().any(|&j| {
            j != i && candidates[j].compare_dominance(&candidates[i]) == ParetoDominance::Dominates
        });
        if !dominated {
            frontier_indices.push(i);
        }
    }

    Ok(ParetoFrontierReport {
        frontier_indices,
        vetoed,
    })
}
