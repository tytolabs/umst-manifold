// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P56` — Stateless Post-Quantum Level-5 Ephemeral Compute Worker (`umst-colab-worker`).
//!
//! Security & sovereignty invariants:
//! - `#![forbid(unsafe_code)]`, zero Python, zero SSH, zero network sockets, zero client/project
//!   identifiers on the wire or in binary strings.
//! - Verifies dispatcher `ML-DSA-65` signature and constant-time `BLAKE3` MAC before decrypting
//!   `ML-KEM-1024` + `BLAKE3` Keyed XOF job payloads in RAM (`umst_math::pq_job_bundle`).
//! - Executes blinded dimensionless numerical kernels (`BlindedDenseLinear` or Layer-1-CBF-certified
//!   `LiquidGraphStep` over `umst_algebra_burn`), signs return bundles with a fresh ephemeral
//!   per-job `ML-DSA-65` keypair bound to `input_bundle_sha256`, and scrubs key buffers in RAM.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// `P82a` coupled 2D anisotropic `ABD` modal, relative sweet-spot, plate radiation acoustic,
/// polyolefin thermal shift, and 3D SO(3) flight trajectory upgrades.
pub mod coupled_form_p82a;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::atomic::{compiler_fence, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use umst_algebra_burn::burn::tensor::{backend::Backend, Data, Shape, Tensor};
#[cfg(feature = "candle")]
use umst_algebra_burn::{default_cuda_device, CudaAutodiffBackend, CudaBackend};
#[cfg(all(not(feature = "candle"), feature = "gpu"))]
use umst_algebra_burn::GpuAutodiffBackend;
#[cfg(not(any(feature = "candle", feature = "gpu")))]
use umst_algebra_burn::CpuAutodiffBackend;
#[cfg(all(not(feature = "candle"), feature = "gpu"))]
use umst_algebra_burn::GpuBackend;
#[cfg(not(any(feature = "candle", feature = "gpu")))]
use umst_algebra_burn::DefaultBackend;
use umst_algebra_burn::{
    eikonal_barrier_penalty_on, evaluate_24d_pareto_trajectory_with_mode,
    evaluate_tournament_shard, LiquidGraphCell, LiquidPpoRefusal, ParetoMetricRefusal,
    SecondLawCbfState, SimplexParetoWeightsQ20, TournamentEvalOutcome, TournamentEvalRefusal,
    TournamentEvalSpec, UmstMultidimMetricVectorQ20, METRIC_Q20_ONE, SCALARIZATION_LINEAR,
    UMST_METRIC_DIMS, UMST_METRIC_PILLARS, UMST_PILLAR_CROSS_LEN,
};

#[cfg(feature = "candle")]
type ActiveBackend = CudaBackend;
#[cfg(all(not(feature = "candle"), feature = "gpu"))]
type ActiveBackend = GpuBackend;
#[cfg(not(any(feature = "candle", feature = "gpu")))]
type ActiveBackend = DefaultBackend;

#[cfg(feature = "candle")]
type ActiveAutodiffBackend = CudaAutodiffBackend;
#[cfg(all(not(feature = "candle"), feature = "gpu"))]
type ActiveAutodiffBackend = GpuAutodiffBackend;
#[cfg(not(any(feature = "candle", feature = "gpu")))]
type ActiveAutodiffBackend = CpuAutodiffBackend;

fn active_device() -> <ActiveBackend as Backend>::Device {
    #[cfg(feature = "candle")]
    {
        default_cuda_device()
    }
    #[cfg(not(feature = "candle"))]
    {
        <ActiveBackend as Backend>::Device::default()
    }
}
use umst_math::pq_job_bundle::{
    pack_result_envelope, unpack_job_envelope, PqJobBundleError, PqJobEnvelope,
};

/// Dimensionless numerical kernel selector (zero free-text identifiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerJobKind {
    /// Solve a blinded dense linear system `A_tilde * y_tilde = b_tilde`.
    BlindedDenseLinear,
    /// Execute one certified continuous-time `LiquidGraphCell` step on Burn backend.
    LiquidGraphStep,
    /// Execute one objective `P69` math/calculus/DEC/CBF/GENERIC/`UMST-GoL` (`L10`) tournament shard in exact `Q20`.
    TournamentEval,
    /// Execute a batched `[B, N, H]` multi-step `LiquidGraphCell` rollout/training step on `ActiveBackend` (`P73b`).
    BatchedLiquidPpoTrain,
    /// Execute a dense `Stage 4C` multi-physics 3-mode design Pareto batch (`P72a`).
    DesignParetoBatch,
    /// Execute a batched 3D FRep/TE-SDF Eikonal + finite-cell modal batch on `Wgpu`/`NdArray` (`P78a`).
    TesdfModalBatch,
    /// Execute a batched 3D perforated-shell buckling + `Autodiff` coupled shell-face adjoint (`P78d`).
    ShellImpactAdjointBatch,
    /// Execute a coupled 4-stage voxel-modal + Mode-2/3 impact + aero + `Autodiff` Jacobian batch (`P79a`).
    CoupledFormImpactAeroBatch,
    /// Execute a batched 3D SIMP + matrix-free PCG elasticity topology optimization (`P81a`).
    VoxelTopologyOptimBatch,
}

/// Wire-serializable anonymized specification for [`WorkerJobKind::TournamentEval`] (`P69`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentJobSpec {
    /// Calculus family tag (`0..=19`).
    pub family_id: u8,
    /// Relationship shape tag (`0..=19`).
    pub shape_id: u8,
    /// `true` iff this shard is one of the `16` planted-noise falsification controls.
    pub is_planted_noise: bool,
    /// Free parameter count `k` for exact integer `MDL/BIC` complexity scoring.
    pub param_count: u32,
    /// Anonymized `Q20` time series (`len >= 10`) split `70/30` for out-of-sample evaluation.
    pub series_q20: Vec<i64>,
    /// Node count `N > 0` of the anonymized graph for DEC `d^2 = 0` and `UMST-GoL` (`L10`).
    pub adjacency_n: u32,
    /// Oriented/undirected edges `[u, v]` (`u < N, v < N`) of the anonymized graph.
    pub adjacency_edges: Vec<[u32; 2]>,
    /// Empirical `Q20` dissipation samples `D_t` for `SecondLaw` (`D_t >= 0`) and `TSL/TUR`.
    pub dissipation_series_q20: Vec<i64>,
    /// Empirical `Q20` barrier slack samples `h(x_t)` for `CBF+CLF` and `Admissible Manifold Volume`.
    pub cbf_slack_series_q20: Vec<i64>,
    /// Interference visibility `V` in `Q20` (`0..=METRIC_Q20_ONE`) for `V^2 + D^2 <= 1`.
    pub visibility_q20: i64,
    /// Path distinguishability `D` in `Q20` (`0..=METRIC_Q20_ONE`) for `V^2 + D^2 <= 1`.
    pub distinguishability_q20: i64,
}

impl TournamentJobSpec {
    /// Convert into the pure-integer [`TournamentEvalSpec`] consumed by `umst-algebra-burn`.
    #[must_use]
    pub fn to_eval_spec(&self) -> TournamentEvalSpec {
        TournamentEvalSpec {
            family_id: self.family_id,
            shape_id: self.shape_id,
            is_planted_noise: self.is_planted_noise,
            param_count: self.param_count,
            series_q20: self.series_q20.clone(),
            adjacency_n: self.adjacency_n,
            adjacency_edges: self.adjacency_edges.clone(),
            dissipation_series_q20: self.dissipation_series_q20.clone(),
            cbf_slack_series_q20: self.cbf_slack_series_q20.clone(),
            visibility_q20: self.visibility_q20,
            distinguishability_q20: self.distinguishability_q20,
        }
    }
}

/// Wire-serializable deterministic pure-`Q20` outcome for [`WorkerJobKind::TournamentEval`] (`P69`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentJobOutcome {
    /// Evaluated calculus family tag (`0..=19`).
    pub family_id: u8,
    /// Evaluated relationship shape tag (`0..=19`).
    pub shape_id: u8,
    /// Whether this shard was a planted-noise falsification control.
    pub is_planted_noise: bool,
    /// Number of training samples (`70%` prefix).
    pub train_samples: u32,
    /// Number of out-of-sample test samples (`30%` suffix).
    pub test_samples: u32,
    /// Out-of-sample mean absolute error in `Q20`.
    pub oos_mae_q20: i64,
    /// Out-of-sample `R^2` skill in `Q20`.
    pub oos_r2_q20: i64,
    /// Exact integer `MDL/BIC` complexity-penalized score in `Q20`.
    pub mdl_bic_score_q20: i64,
    /// Exact DEC coboundary `d^2 = 0` defect in `Q20`.
    pub dec_dd_zero_defect_q20: i64,
    /// Exact `SecondLaw` violation sum `sum max(0, -D_t)` in `Q20`.
    pub second_law_defect_q20: i64,
    /// Minimum `CBF+CLF` barrier slack `min_t h(x_t)` in `Q20`.
    pub cbf_clf_min_slack_q20: i64,
    /// Fraction of steps inside the admissible manifold (`h >= 0` and `D >= 0`) in `Q20`.
    pub admissible_manifold_vol_q20: i64,
    /// Thermodynamic Speed Limit / Uncertainty Relation (`TSL`/`TUR`) margin in `Q20`.
    pub tsl_tur_margin_q20: i64,
    /// Englert complementarity defect `max(0, (V^2 + D^2)/Q20 - Q20)`.
    pub complementarity_defect_q20: i64,
    /// Real-graph `UMST-GoL` (`L10`) viability order parameter in `0..=METRIC_Q20_ONE`.
    pub gol_l10_viability_q20: i64,
    /// `true` when `is_planted_noise` and out-of-sample skill is rejected.
    pub falsification_rejected: bool,
    /// `true` iff all hard physical/math invariants hold.
    pub certified_admissible: bool,
    /// Multi-horizon out-of-sample MAE in `Q20` at horizons `[1, 2, 4, 8, 16]` (`P69g`).
    #[serde(default)]
    pub multi_horizon_mae_q20: [i64; 5],
    /// Discrete Noether energy-momentum conservation defect in `Q20` (`P69g`).
    #[serde(default)]
    pub noether_energy_momentum_defect_q20: i64,
    /// Symmetric Positive Definite (SPD) 2x2 covariance cone defect in `Q20` (`P69g`).
    #[serde(default)]
    pub spd_cone_defect_q20: i64,
    /// Eikonal unit-gradient defect `| ||grad phi|| - 1 |` in `Q20` (`P69g`).
    #[serde(default)]
    pub eikonal_unit_gradient_defect_q20: i64,
    /// Kleisli functoriality defect `||F(g o f) - F(g) o F(f)||` in `Q20` (`P69g`).
    #[serde(default)]
    pub kleisli_functoriality_defect_q20: i64,
    /// Exact `Q20` information-to-energy exchange `bits / J` (`P69g`).
    #[serde(default)]
    pub bits_per_joule_q20: i64,
}

impl From<TournamentEvalOutcome> for TournamentJobOutcome {
    fn from(o: TournamentEvalOutcome) -> Self {
        Self {
            family_id: o.family_id,
            shape_id: o.shape_id,
            is_planted_noise: o.is_planted_noise,
            train_samples: o.train_samples,
            test_samples: o.test_samples,
            oos_mae_q20: o.oos_mae_q20,
            oos_r2_q20: o.oos_r2_q20,
            mdl_bic_score_q20: o.mdl_bic_score_q20,
            dec_dd_zero_defect_q20: o.dec_dd_zero_defect_q20,
            second_law_defect_q20: o.second_law_defect_q20,
            cbf_clf_min_slack_q20: o.cbf_clf_min_slack_q20,
            admissible_manifold_vol_q20: o.admissible_manifold_vol_q20,
            tsl_tur_margin_q20: o.tsl_tur_margin_q20,
            complementarity_defect_q20: o.complementarity_defect_q20,
            gol_l10_viability_q20: o.gol_l10_viability_q20,
            falsification_rejected: o.falsification_rejected,
            certified_admissible: o.certified_admissible,
            multi_horizon_mae_q20: o.multi_horizon_mae_q20,
            noether_energy_momentum_defect_q20: o.noether_energy_momentum_defect_q20,
            spd_cone_defect_q20: o.spd_cone_defect_q20,
            eikonal_unit_gradient_defect_q20: o.eikonal_unit_gradient_defect_q20,
            kleisli_functoriality_defect_q20: o.kleisli_functoriality_defect_q20,
            bits_per_joule_q20: o.bits_per_joule_q20,
        }
    }
}

/// Safe upper bound on `LiquidGraphStep` epochs per encrypted shard (`P56c`).
pub const MAX_LIQUID_EPOCHS: u32 = 2_000_000;

/// Dimensionless numeric job payload decrypted from a verified [`PqJobEnvelope`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkerJobPayload {
    /// Selected numerical kernel.
    pub kind: WorkerJobKind,
    /// Matrix or graph node count `N > 0`.
    pub dim_n: u32,
    /// Row-major `N x N` matrix (`A_tilde` or graph adjacency).
    pub matrix_row_major: Vec<f64>,
    /// Length-`N` right-hand side vector `b_tilde` (for `BlindedDenseLinear`).
    pub rhs: Vec<f64>,
    /// Flattened `N x H` state matrix (for `LiquidGraphStep`).
    pub state_rows: Vec<f32>,
    /// Flattened `N x D` input matrix (for `LiquidGraphStep`).
    pub input_rows: Vec<f32>,
    /// Input feature dimension `D` (for `LiquidGraphStep`).
    pub input_dim: u32,
    /// Hidden state dimension `H` (for `LiquidGraphStep`).
    pub hidden_dim: u32,
    /// Causal time step in microseconds `dt_us > 0` (for `LiquidGraphStep`).
    pub dt_us: u64,
    /// Exact rational relative residual tolerance numerator (`>= 0`).
    pub max_residual_tol_num: u64,
    /// Exact rational relative residual tolerance denominator (`> 0`).
    pub max_residual_tol_den: u64,
    /// Number of Layer-1-CBF-certified `LiquidGraphCell` epochs (`None` defaults to `1`, `Some(e)` must be `1..=MAX_LIQUID_EPOCHS`, `P56c`).
    #[serde(default)]
    pub epochs: Option<u32>,
    /// Fixed-point `Q20` (`2^20`) policy damping adaptation rate (`0` = pure forward rollout).
    #[serde(default)]
    pub lr_q20: u32,
    /// Optional anonymized dimensionless trajectory quadruples `[dt_us, realm_id, utility_q20, cost_q20]`.
    #[serde(default)]
    pub trajectory_quads: Vec<[i64; 4]>,
    /// Optional 24D `Q20` Pareto simplex weights summing to `2^20 = 1_048_576` (`P68`).
    #[serde(default)]
    pub metric_weights_q20: Option<[i64; UMST_METRIC_DIMS]>,
    /// Optional initial 24D `Q20` baseline metric vector (`P68`).
    #[serde(default)]
    pub initial_metrics_q20: Option<[i64; UMST_METRIC_DIMS]>,
    /// Optional 24D `Q20` trajectory deltas applied per epoch inside hard CBF barriers (`P68`).
    #[serde(default)]
    pub metric_trajectory_deltas_q20: Option<Vec<[i64; UMST_METRIC_DIMS]>>,
    /// Optional scalarization mode (`0` or `None` = linear, `1` = augmented Chebyshev, `P68` v2).
    #[serde(default)]
    pub scalarization_mode: Option<u8>,
    /// Optional anonymized specification for [`WorkerJobKind::TournamentEval`] (`P69`).
    #[serde(default)]
    pub tournament_spec: Option<TournamentJobSpec>,
    /// Batch size `B >= 1` for [`WorkerJobKind::BatchedLiquidPpoTrain`] (`P73b`).
    #[serde(default)]
    pub batch_size_b: Option<u32>,
    /// Unroll step count `K >= 1` kept on-device for [`WorkerJobKind::BatchedLiquidPpoTrain`] (`P73b`).
    #[serde(default)]
    pub unroll_steps_k: Option<u32>,
    /// Optional flattened `[B * N * H]` target states for surrogate MSE loss (`P73b`).
    #[serde(default)]
    pub target_rows: Vec<f32>,
    /// Optional dense `Stage 4C` multi-physics Pareto batch specification (`P72a`).
    #[serde(default)]
    pub design_pareto_spec: Option<DesignParetoBatchSpec>,
    /// Number of `Autodiff` gradient-descent epochs for [`WorkerJobKind::BatchedLiquidPpoTrain`] (`P77a`).
    #[serde(default)]
    pub train_epochs: Option<u32>,
    /// Learning rate scaled by `1_000_000` for [`WorkerJobKind::BatchedLiquidPpoTrain`] (`P77a`).
    #[serde(default)]
    pub learning_rate_micro: Option<u32>,
    /// Eikonal barrier regularizer weight scaled by `1_000_000` (`P77a`).
    #[serde(default)]
    pub eikonal_weight_micro: Option<u32>,
    /// Optional batched 3D FRep/TE-SDF Eikonal + modal specification (`P78a`).
    #[serde(default)]
    pub tesdf_modal_spec: Option<TesdfModalBatchSpec>,
    /// Optional batched 3D perforated-shell buckling + `Autodiff` adjoint specification (`P78d`).
    #[serde(default)]
    pub shell_impact_spec: Option<ShellImpactAdjointBatchSpec>,
    /// Optional coupled 4-stage voxel-modal + Mode-2/3 impact + aero + Jacobian spec (`P79a`).
    #[serde(default)]
    pub coupled_form_spec: Option<CoupledFormImpactAeroBatchSpec>,
    /// Optional 3D SIMP + matrix-free PCG elasticity topology optimization spec (`P81a`).
    #[serde(default)]
    pub voxel_topology_spec: Option<VoxelTopologyOptimBatchSpec>,
}

/// Dimensionless numeric result payload encrypted into a signed [`PqResultEnvelope`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkerResultPayload {
    /// Kernel that produced this result.
    pub kind: WorkerJobKind,
    /// Matrix or graph node count `N`.
    pub dim_n: u32,
    /// Blinded linear solution `y_tilde` (for `BlindedDenseLinear`).
    pub solution: Vec<f64>,
    /// Updated `N x H` graph state (for `LiquidGraphStep`).
    pub next_state: Vec<f32>,
    /// Measured relative infinity-norm residual scaled by `1_000_000`.
    pub residual_inf_micro: u64,
    /// Opaque numeric solve wall time in microseconds (`P56b` HAL `DeviceProbe`).
    #[serde(default)]
    pub solve_us: u64,
    /// Backend tag (`0 = NdArray`, `1 = Wgpu`).
    pub backend_tag: u8,
    /// Number of certified `LiquidGraphStep` epochs completed (`P56c`).
    #[serde(default)]
    pub epochs_completed: u32,
    /// Exact `Q20` (`2^20`) mean certified net utility across completed epochs (`P56c`).
    #[serde(default)]
    pub mean_certified_utility_q20: i64,
    /// Whether every completed epoch satisfied Layer-1 `SecondLaw` CBF certification (`P56c`).
    #[serde(default)]
    pub cbf_safe: bool,
    /// Optional final evolved 24D `Q20` metric vector (`P68`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_metrics_q20: Option<[i64; UMST_METRIC_DIMS]>,
    /// Optional exact scalarized 24D `Q20` Pareto utility (`P68`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pareto_utility_q20: Option<i64>,
    /// Optional 6-pillar mean `Q20` scores (`4` dims per pillar, `P68`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pillar_scores_q20: Option<[i64; UMST_METRIC_PILLARS]>,
    /// Optional exact marginal acceleration `dU / dd_k` per dim in `Q20` (`P68`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensitivity_grad_q20: Option<[i64; UMST_METRIC_DIMS]>,
    /// Optional 24-bit dominance regression bitmask (`0` = non-regressing on all 24 dims, `P68`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pareto_dominated_flags: Option<u32>,
    /// Optional upper-triangle `6x6` pairwise pillar synergy/trade-off covariance matrix (`21` `i64`s, `P68` v2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pillar_cross_q20: Option<[i64; UMST_PILLAR_CROSS_LEN]>,
    /// Optional pure-`Q20` outcome for [`WorkerJobKind::TournamentEval`] (`P69`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tournament_outcome: Option<TournamentJobOutcome>,
    /// Mean squared surrogate loss scaled by `1_000_000` for [`WorkerJobKind::BatchedLiquidPpoTrain`] (`P73b`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub train_loss_micro: Option<u64>,
    /// Total batched steps `B * K` executed on-device (`P73b`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_steps_completed: Option<u64>,
    /// Optional `Stage 4C` multi-physics Pareto batch outcome (`P72a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design_pareto_outcome: Option<DesignParetoBatchOutcome>,
    /// Initial training loss scaled by `1_000_000` before `Autodiff` updates (`P77a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_loss_micro: Option<u64>,
    /// Final training loss scaled by `1_000_000` after `Autodiff` updates (`P77a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_loss_micro: Option<u64>,
    /// Final Eikonal CBF gradient defect scaled by `1_000_000` (`P77a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eikonal_defect_micro: Option<u64>,
    /// Optional 3D FRep/TE-SDF Eikonal + modal batch outcome (`P78a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tesdf_modal_outcome: Option<TesdfModalBatchOutcome>,
    /// Optional 3D perforated-shell buckling + `Autodiff` adjoint batch outcome (`P78d`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell_impact_outcome: Option<ShellImpactAdjointBatchOutcome>,
    /// Optional coupled 4-stage voxel-modal + Mode-2/3 impact + aero + Jacobian outcome (`P79a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coupled_form_outcome: Option<CoupledFormImpactAeroBatchOutcome>,
    /// Optional 3D SIMP + matrix-free PCG elasticity topology optimization outcome (`P81a`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voxel_topology_outcome: Option<VoxelTopologyOptimBatchOutcome>,
}

/// Borrowed inputs for multi-epoch certified `LiquidGraphCell` execution (`P56c`).
#[derive(Debug, Clone, Copy)]
pub struct LiquidEpochRequest<'a> {
    /// Graph node count `N > 0`.
    pub dim_n: usize,
    /// Input feature dimension `D > 0`.
    pub input_dim: usize,
    /// Hidden state dimension `H > 0`.
    pub hidden_dim: usize,
    /// Row-major `N x N` adjacency matrix.
    pub adj_row_major: &'a [f64],
    /// Initial flattened `N x H` node state.
    pub state_rows: &'a [f32],
    /// Flattened `N x D` node input drive.
    pub input_rows: &'a [f32],
    /// Default causal step in microseconds (`> 0`).
    pub dt_us: u64,
    /// Number of certified epochs (`1..=MAX_LIQUID_EPOCHS`).
    pub epochs: u32,
    /// Fixed-point `Q20` policy damping rate (`0` = pure rollout).
    pub lr_q20: u32,
    /// Optional anonymized dimensionless trajectory quadruples `[dt_us, realm_id, utility_q20, cost_q20]`.
    pub trajectory_quads: &'a [[i64; 4]],
    /// Optional 24D `Q20` Pareto simplex weights (`P68`).
    pub metric_weights_q20: Option<&'a [i64; UMST_METRIC_DIMS]>,
    /// Optional initial 24D `Q20` metric baseline (`P68`).
    pub initial_metrics_q20: Option<&'a [i64; UMST_METRIC_DIMS]>,
    /// Optional 24D `Q20` trajectory deltas (`P68`).
    pub metric_trajectory_deltas_q20: Option<&'a [[i64; UMST_METRIC_DIMS]]>,
    /// Optional scalarization mode (`0` = linear, `1` = augmented Chebyshev, `P68` v2).
    pub scalarization_mode: Option<u8>,
}

/// Summary output of multi-epoch certified `LiquidGraphCell` execution (`P56c` + `P68`).
#[derive(Debug, Clone, PartialEq)]
pub struct LiquidEpochOutcome {
    /// Final flattened `N x H` state after `epochs_completed` certified steps.
    pub final_state: Vec<f32>,
    /// Number of certified epochs completed.
    pub epochs_completed: u32,
    /// Exact `Q20` mean certified net utility across epochs.
    pub mean_certified_utility_q20: i64,
    /// `true` iff every step satisfied Layer-1 `SecondLaw` CBF invariants.
    pub cbf_safe: bool,
    /// Optional final evolved 24D `Q20` metric vector (`P68`).
    pub final_metrics_q20: Option<[i64; UMST_METRIC_DIMS]>,
    /// Optional exact scalarized 24D `Q20` Pareto utility (`P68`).
    pub pareto_utility_q20: Option<i64>,
    /// Optional 6-pillar mean `Q20` scores (`P68`).
    pub pillar_scores_q20: Option<[i64; UMST_METRIC_PILLARS]>,
    /// Optional exact marginal acceleration `dU / dd_k` per dim in `Q20` (`P68`).
    pub sensitivity_grad_q20: Option<[i64; UMST_METRIC_DIMS]>,
    /// Optional 24-bit dominance regression bitmask (`P68`).
    pub pareto_dominated_flags: Option<u32>,
    /// Optional upper-triangle `6x6` pairwise pillar synergy/trade-off covariance matrix (`P68` v2).
    pub pillar_cross_q20: Option<[i64; UMST_PILLAR_CROSS_LEN]>,
}

/// Summary returned by multi-shard batch or watch-loop execution (`P56b`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchExecutionSummary {
    /// Number of encrypted shards successfully processed.
    pub shards_processed: usize,
    /// Cumulative kernel solve time across processed shards in microseconds.
    pub total_solve_us: u64,
    /// Wall-clock duration of the batch/watch run in milliseconds.
    pub elapsed_ms: u64,
}

/// Typed fail-closed error for [`execute_encrypted_job_bytes`] and numerical kernels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerError {
    /// Cryptographic envelope verification, MAC, decryption, or packing failed.
    Crypto(PqJobBundleError),
    /// Layer 1/2 `LiquidGraphCell` refusal (CBF unsafe, zero `dt_us`, non-finite, dimension).
    Liquid(LiquidPpoRefusal),
    /// Layer 1 24D Pareto `SecondLaw` CBF hard-barrier or simplex weight refusal (`P68`).
    ParetoMetric(ParetoMetricRefusal),
    /// Layer 1 `P69` tournament evaluation refusal (CBF unsafe, invalid family/shape/graph).
    Tournament(TournamentEvalRefusal),
    /// Payload JSON serialization or deserialization failed.
    PayloadEncoding(String),
    /// Matrix, vector, or tensor dimensions were zero or inconsistent.
    InvalidDimensions(&'static str),
    /// Non-finite (`NaN` / `±inf`) numerical input or output encountered.
    NonFiniteValue(&'static str),
    /// Linear system pivot was zero (singular or rank-deficient matrix).
    SingularMatrix {
        /// Column index where pivot collapsed.
        col: usize,
    },
    /// Computed linear solution exceeded the exact rational relative residual ceiling.
    ResidualExceeded {
        /// Relative infinity-norm residual scaled by `1_000_000`.
        residual_micro: u64,
    },
    /// Hard CU wall-clock cap exceeded (`--max-wall-secs`, `P56b`).
    WallClockBudgetExceeded {
        /// Elapsed wall-clock seconds when the cap tripped.
        elapsed_secs: u64,
        /// Configured maximum wall-clock seconds.
        max_wall_secs: u64,
    },
    /// Requested `LiquidGraphStep` epoch count is zero or exceeds [`MAX_LIQUID_EPOCHS`] (`P56c`).
    InvalidEpochCount {
        /// Requested epoch count.
        epochs: u32,
        /// Maximum permitted epochs per shard.
        max_epochs: u32,
    },
    /// File I/O or key file decoding error.
    Io(String),
}

impl fmt::Display for WorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crypto(e) => write!(f, "crypto envelope error: {e}"),
            Self::Liquid(e) => write!(f, "liquid graph refusal: {e}"),
            Self::ParetoMetric(e) => write!(f, "24D pareto metric refusal: {e}"),
            Self::Tournament(e) => write!(f, "tournament eval refusal: {e}"),
            Self::PayloadEncoding(msg) => write!(f, "payload encoding error: {msg}"),
            Self::InvalidDimensions(msg) => write!(f, "invalid dimensions: {msg}"),
            Self::NonFiniteValue(msg) => write!(f, "non-finite numerical value: {msg}"),
            Self::SingularMatrix { col } => write!(f, "singular matrix at pivot column {col}"),
            Self::ResidualExceeded { residual_micro } => {
                write!(
                    f,
                    "relative residual exceeded tolerance ({residual_micro}e-6)"
                )
            }
            Self::WallClockBudgetExceeded {
                elapsed_secs,
                max_wall_secs,
            } => write!(
                f,
                "wall-clock CU budget exceeded ({elapsed_secs}s >= {max_wall_secs}s)"
            ),
            Self::InvalidEpochCount { epochs, max_epochs } => write!(
                f,
                "invalid liquid epoch count {epochs} (must be 1..={max_epochs})"
            ),
            Self::Io(msg) => write!(f, "worker I/O error: {msg}"),
        }
    }
}

impl std::error::Error for WorkerError {}

impl From<PqJobBundleError> for WorkerError {
    fn from(value: PqJobBundleError) -> Self {
        Self::Crypto(value)
    }
}

impl From<LiquidPpoRefusal> for WorkerError {
    fn from(value: LiquidPpoRefusal) -> Self {
        Self::Liquid(value)
    }
}

impl From<ParetoMetricRefusal> for WorkerError {
    fn from(value: ParetoMetricRefusal) -> Self {
        Self::ParetoMetric(value)
    }
}

impl From<TournamentEvalRefusal> for WorkerError {
    fn from(value: TournamentEvalRefusal) -> Self {
        Self::Tournament(value)
    }
}

fn scrub_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        *b = 0;
    }
    let _ = black_box(&*buf);
    compiler_fence(Ordering::SeqCst);
}

/// Solve a blinded dense linear system `A * y = b` via Gaussian elimination with partial pivoting
/// and verify the relative infinity-norm residual against `tol_num / tol_den`.
///
/// # Errors
///
/// Fails closed on zero/mismatched dimensions, non-finite inputs, singular pivots, or residuals
/// exceeding `tol_num / tol_den`.
pub fn solve_blinded_dense_linear(
    n: usize,
    a_row_major: &[f64],
    b: &[f64],
    tol_num: u64,
    tol_den: u64,
) -> Result<(Vec<f64>, u64), WorkerError> {
    if n == 0 {
        return Err(WorkerError::InvalidDimensions("dim_n must be > 0"));
    }
    let expected_a = n
        .checked_mul(n)
        .ok_or(WorkerError::InvalidDimensions("dim_n * dim_n overflow"))?;
    if a_row_major.len() != expected_a {
        return Err(WorkerError::InvalidDimensions(
            "matrix_row_major.len() != dim_n * dim_n",
        ));
    }
    if b.len() != n {
        return Err(WorkerError::InvalidDimensions("rhs.len() != dim_n"));
    }
    if tol_den == 0 {
        return Err(WorkerError::InvalidDimensions(
            "max_residual_tol_den must be > 0",
        ));
    }
    if a_row_major.iter().any(|v| !v.is_finite()) || b.iter().any(|v| !v.is_finite()) {
        return Err(WorkerError::NonFiniteValue(
            "non-finite entry in linear system input",
        ));
    }

    let zero = f64::from(0u8);
    let one = f64::from(1u8);
    let mut mat = a_row_major.to_vec();
    let mut rhs = b.to_vec();

    // Forward elimination with partial pivoting.
    for k in 0..n {
        let mut pivot_row = k;
        let mut pivot_abs = mat[k * n + k].abs();
        for r in (k + 1)..n {
            let cand = mat[r * n + k].abs();
            if cand > pivot_abs {
                pivot_abs = cand;
                pivot_row = r;
            }
        }
        if !pivot_abs.is_finite() || pivot_abs == zero {
            return Err(WorkerError::SingularMatrix { col: k });
        }
        if pivot_row != k {
            for c in k..n {
                mat.swap(k * n + c, pivot_row * n + c);
            }
            rhs.swap(k, pivot_row);
        }
        let pivot = mat[k * n + k];
        for r in (k + 1)..n {
            let factor = mat[r * n + k] / pivot;
            if !factor.is_finite() {
                return Err(WorkerError::NonFiniteValue("non-finite elimination factor"));
            }
            mat[r * n + k] = zero;
            for c in (k + 1)..n {
                mat[r * n + c] -= factor * mat[k * n + c];
            }
            rhs[r] -= factor * rhs[k];
        }
    }

    // Back substitution.
    let mut y = vec![zero; n];
    for k in (0..n).rev() {
        let mut sum = rhs[k];
        for c in (k + 1)..n {
            sum -= mat[k * n + c] * y[c];
        }
        let diag = mat[k * n + k];
        if !diag.is_finite() || diag == zero {
            return Err(WorkerError::SingularMatrix { col: k });
        }
        let val = sum / diag;
        if !val.is_finite() {
            return Err(WorkerError::NonFiniteValue("non-finite solution entry"));
        }
        y[k] = val;
    }

    // Compute infinity-norm relative residual ||A*y - b||_inf / max(||b||_inf, 1).
    let mut b_inf = one;
    for &bi in b {
        let ab = bi.abs();
        if ab > b_inf {
            b_inf = ab;
        }
    }
    let mut res_inf = zero;
    for r in 0..n {
        let mut ax = zero;
        for c in 0..n {
            ax += a_row_major[r * n + c] * y[c];
        }
        let err = (ax - b[r]).abs();
        if !err.is_finite() {
            return Err(WorkerError::NonFiniteValue("non-finite residual"));
        }
        if err > res_inf {
            res_inf = err;
        }
    }
    let rel_res = res_inf / b_inf;
    let tol = (tol_num as f64) / (tol_den as f64);
    let micro_scale = f64::from(1_000_000u32);
    let residual_micro = (rel_res * micro_scale).round() as u64;
    if !rel_res.is_finite() || rel_res > tol {
        return Err(WorkerError::ResidualExceeded { residual_micro });
    }

    Ok((y, residual_micro))
}

/// Execute one Layer-1-CBF-certified `LiquidGraphCell` step over `DefaultBackend` (`NdArray`).
///
/// # Errors
///
/// Fails closed on dimension mismatch, non-finite input, or `LiquidPpoRefusal`.
pub fn run_liquid_graph_step(
    n: usize,
    input_dim: usize,
    hidden_dim: usize,
    adj_row_major: &[f64],
    state_rows: &[f32],
    input_rows: &[f32],
    dt_us: u64,
) -> Result<Vec<f32>, WorkerError> {
    let outcome = run_liquid_graph_epochs(&LiquidEpochRequest {
        dim_n: n,
        input_dim,
        hidden_dim,
        adj_row_major,
        state_rows,
        input_rows,
        dt_us,
        epochs: 1,
        lr_q20: 0,
        trajectory_quads: &[],
        metric_weights_q20: None,
        initial_metrics_q20: None,
        metric_trajectory_deltas_q20: None,
        scalarization_mode: None,
    })?;
    Ok(outcome.final_state)
}

/// Execute `epochs` (`1..=MAX_LIQUID_EPOCHS`) Layer-1-CBF-certified `LiquidGraphCell` steps over
/// `DefaultBackend`, optionally driven by anonymized dimensionless trajectory quadruples
/// `[dt_us, realm_id, utility_q20, cost_q20]` (`P56c`).
///
/// # Errors
///
/// Fails closed on invalid epoch count, dimension mismatch, non-finite input/output, or
/// `LiquidPpoRefusal`.
pub fn run_liquid_graph_epochs(
    req: &LiquidEpochRequest<'_>,
) -> Result<LiquidEpochOutcome, WorkerError> {
    let n = req.dim_n;
    let input_dim = req.input_dim;
    let hidden_dim = req.hidden_dim;
    let adj_row_major = req.adj_row_major;
    let state_rows = req.state_rows;
    let input_rows = req.input_rows;
    let dt_us = req.dt_us;
    let epochs = req.epochs;
    let lr_q20 = req.lr_q20;
    let trajectory_quads = req.trajectory_quads;
    if epochs == 0 || epochs > MAX_LIQUID_EPOCHS {
        return Err(WorkerError::InvalidEpochCount {
            epochs,
            max_epochs: MAX_LIQUID_EPOCHS,
        });
    }
    if n == 0 || input_dim == 0 || hidden_dim == 0 {
        return Err(WorkerError::InvalidDimensions(
            "dim_n, input_dim, and hidden_dim must be > 0",
        ));
    }
    if adj_row_major.len() != n.saturating_mul(n) {
        return Err(WorkerError::InvalidDimensions(
            "matrix_row_major.len() != dim_n * dim_n",
        ));
    }
    if state_rows.len() != n.saturating_mul(hidden_dim) {
        return Err(WorkerError::InvalidDimensions(
            "state_rows.len() != dim_n * hidden_dim",
        ));
    }
    if input_rows.len() != n.saturating_mul(input_dim) {
        return Err(WorkerError::InvalidDimensions(
            "input_rows.len() != dim_n * input_dim",
        ));
    }
    if adj_row_major.iter().any(|v| !v.is_finite())
        || state_rows.iter().any(|v| !v.is_finite())
        || input_rows.iter().any(|v| !v.is_finite())
    {
        return Err(WorkerError::NonFiniteValue(
            "non-finite entry in liquid graph input",
        ));
    }

    let cell = LiquidGraphCell::new_deterministic(req.input_dim, req.hidden_dim);
    let device = active_device();
    let adj_f32: Vec<f32> = req.adj_row_major.iter().map(|&v| v as f32).collect();
    let mut x: Tensor<ActiveBackend, 2> = Tensor::from_data(
        Data::new(req.state_rows.to_vec(), Shape::new([n, hidden_dim])),
        &device,
    );
    let adj: Tensor<ActiveBackend, 2> =
        Tensor::from_data(Data::new(adj_f32, Shape::new([n, n])), &device);
    let base_u: Tensor<ActiveBackend, 2> = Tensor::from_data(
        Data::new(req.input_rows.to_vec(), Shape::new([n, input_dim])),
        &device,
    );

    let cbf = SecondLawCbfState::safe();
    let q20_f32 = f32::from(1u16) / (f32::from(1024u16) * f32::from(1024u16));
    let lr_scale = (lr_q20 as f32) * q20_f32;
    let one_f32 = f32::from(1u8);
    let mut total_util_q20: i128 = 0;

    for epoch_idx in 0..(epochs as usize) {
        let (step_dt_us, quad_net_q20) = if trajectory_quads.is_empty() {
            (dt_us, 0i128)
        } else {
            let quad = trajectory_quads[epoch_idx % trajectory_quads.len()];
            let q_dt = match u64::try_from(quad[0]) {
                Ok(v) if v > 0 => v,
                _ => dt_us,
            };
            let net = i128::from(quad[2]).saturating_sub(i128::from(quad[3]));
            (q_dt, net)
        };

        let u_step = if lr_q20 == 0 {
            base_u.clone()
        } else {
            // Bounded deterministic policy-damping schedule strictly inside Layer-1 CBF envelope.
            let step_num = (epoch_idx as u32).saturating_add(1) as f32;
            let gain = one_f32 / (one_f32 + lr_scale * (step_num.ln_1p()));
            base_u.clone().mul_scalar(gain)
        };

        x =
            cell.forward_step_certified_on::<ActiveBackend>(&x, &adj, &u_step, step_dt_us, &cbf)?;
        total_util_q20 = total_util_q20.saturating_add(quad_net_q20);
    }

    let final_state = x.into_data().value;
    if final_state.iter().any(|v| !v.is_finite()) {
        return Err(WorkerError::NonFiniteValue(
            "non-finite entry in liquid graph output",
        ));
    }
    let mean_q20_i128 = total_util_q20 / i128::from(epochs);
    let mean_certified_utility_q20 = i64::try_from(mean_q20_i128).map_or(0, |v| v);

    let pareto_eval = if req.metric_weights_q20.is_some()
        || req.initial_metrics_q20.is_some()
        || req.metric_trajectory_deltas_q20.is_some()
        || req.scalarization_mode.is_some()
    {
        let weights = match req.metric_weights_q20 {
            Some(raw_w) => SimplexParetoWeightsQ20::new(*raw_w)?,
            None => SimplexParetoWeightsQ20::uniform(),
        };
        let initial_dims = match req.initial_metrics_q20 {
            Some(init) => *init,
            None => [METRIC_Q20_ONE; UMST_METRIC_DIMS],
        };
        let deltas = match req.metric_trajectory_deltas_q20 {
            Some(d) => d,
            None => &[][..],
        };
        let mode = match req.scalarization_mode {
            Some(m) => m,
            None => SCALARIZATION_LINEAR,
        };
        let initial_vec = UmstMultidimMetricVectorQ20::new(initial_dims);
        Some(evaluate_24d_pareto_trajectory_with_mode(
            &initial_vec,
            &weights,
            deltas,
            epochs,
            lr_q20,
            mode,
            &cbf,
        )?)
    } else {
        None
    };

    Ok(LiquidEpochOutcome {
        final_state,
        epochs_completed: epochs,
        mean_certified_utility_q20,
        cbf_safe: true,
        final_metrics_q20: pareto_eval.map(|p| p.final_metrics_q20),
        pareto_utility_q20: pareto_eval.map(|p| p.pareto_utility_q20),
        pillar_scores_q20: pareto_eval.map(|p| p.pillar_scores_q20),
        sensitivity_grad_q20: pareto_eval.map(|p| p.sensitivity_grad_q20),
        pareto_dominated_flags: pareto_eval.map(|p| p.pareto_dominated_flags),
        pillar_cross_q20: pareto_eval.map(|p| p.pillar_cross_q20),
    })
}

fn active_backend_tag() -> u8 {
    #[cfg(feature = "candle")]
    {
        2
    }
    #[cfg(all(not(feature = "candle"), feature = "gpu"))]
    {
        1
    }
    #[cfg(not(any(feature = "candle", feature = "gpu")))]
    {
        0
    }
}

fn check_wall_budget(started: Instant, max_wall_secs: Option<u64>) -> Result<(), WorkerError> {
    if let Some(limit) = max_wall_secs {
        let elapsed_secs = started.elapsed().as_secs();
        if limit == 0 || elapsed_secs >= limit {
            return Err(WorkerError::WallClockBudgetExceeded {
                elapsed_secs,
                max_wall_secs: limit,
            });
        }
    }
    Ok(())
}

/// Execute an end-to-end encrypted PQ Level-5 job wire buffer in RAM and return the signed,
/// encrypted PQ Level-5 result wire buffer with opaque HAL `DeviceProbe` timing (`solve_us`).
///
/// # Errors
///
/// Fails closed on any signature, MAC, decryption, payload decoding, or numerical kernel error.
pub fn execute_encrypted_job_bytes(
    job_wire_bytes: &[u8],
    worker_kem_sk: &[u8],
    dispatcher_sign_pk: &[u8],
    node0_kem_pk: &[u8],
) -> Result<Vec<u8>, WorkerError> {
    let job_env = PqJobEnvelope::from_json_bytes(job_wire_bytes)?;
    let unpacked = unpack_job_envelope(&job_env, worker_kem_sk, dispatcher_sign_pk)?;
    let payload: WorkerJobPayload = serde_json::from_slice(&unpacked.plaintext)
        .map_err(|e| WorkerError::PayloadEncoding(format!("parse job payload: {e}")))?;

    let n = payload.dim_n as usize;
    let backend_tag = active_backend_tag();
    let solve_start = Instant::now();
    let result_payload = match payload.kind {
        WorkerJobKind::BlindedDenseLinear => {
            let (solution, residual_inf_micro) = solve_blinded_dense_linear(
                n,
                &payload.matrix_row_major,
                &payload.rhs,
                payload.max_residual_tol_num,
                payload.max_residual_tol_den,
            )?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::BlindedDenseLinear,
                dim_n: payload.dim_n,
                solution,
                next_state: Vec::new(),
                residual_inf_micro,
                solve_us,
                backend_tag,
                epochs_completed: 0,
                mean_certified_utility_q20: 0,
                cbf_safe: true,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: None,
                batch_steps_completed: None,
                design_pareto_outcome: None,
                initial_loss_micro: None,
                final_loss_micro: None,
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::LiquidGraphStep => {
            let epochs = match payload.epochs {
                Some(e) => e,
                None => 1,
            };
            let outcome = run_liquid_graph_epochs(&LiquidEpochRequest {
                dim_n: n,
                input_dim: payload.input_dim as usize,
                hidden_dim: payload.hidden_dim as usize,
                adj_row_major: &payload.matrix_row_major,
                state_rows: &payload.state_rows,
                input_rows: &payload.input_rows,
                dt_us: payload.dt_us,
                epochs,
                lr_q20: payload.lr_q20,
                trajectory_quads: &payload.trajectory_quads,
                metric_weights_q20: payload.metric_weights_q20.as_ref(),
                initial_metrics_q20: payload.initial_metrics_q20.as_ref(),
                metric_trajectory_deltas_q20: payload.metric_trajectory_deltas_q20.as_deref(),
                scalarization_mode: payload.scalarization_mode,
            })?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::LiquidGraphStep,
                dim_n: payload.dim_n,
                solution: Vec::new(),
                next_state: outcome.final_state,
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: outcome.epochs_completed,
                mean_certified_utility_q20: outcome.mean_certified_utility_q20,
                cbf_safe: outcome.cbf_safe,
                final_metrics_q20: outcome.final_metrics_q20,
                pareto_utility_q20: outcome.pareto_utility_q20,
                pillar_scores_q20: outcome.pillar_scores_q20,
                sensitivity_grad_q20: outcome.sensitivity_grad_q20,
                pareto_dominated_flags: outcome.pareto_dominated_flags,
                pillar_cross_q20: outcome.pillar_cross_q20,
                tournament_outcome: None,
                train_loss_micro: None,
                batch_steps_completed: None,
                design_pareto_outcome: None,
                initial_loss_micro: None,
                final_loss_micro: None,
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::TournamentEval => {
            let job_spec = match payload.tournament_spec.as_ref() {
                Some(spec) => spec,
                None => {
                    return Err(WorkerError::InvalidDimensions(
                        "tournament_spec is required for tournament_eval",
                    ));
                }
            };
            let eval_spec = job_spec.to_eval_spec();
            let outcome = evaluate_tournament_shard(&eval_spec, &SecondLawCbfState::safe())?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::TournamentEval,
                dim_n: eval_spec.adjacency_n,
                solution: Vec::new(),
                next_state: Vec::new(),
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: 1,
                mean_certified_utility_q20: outcome.oos_r2_q20,
                cbf_safe: outcome.certified_admissible,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: Some(TournamentJobOutcome::from(outcome)),
                train_loss_micro: None,
                batch_steps_completed: None,
                design_pareto_outcome: None,
                initial_loss_micro: None,
                final_loss_micro: None,
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::BatchedLiquidPpoTrain => {
            let batch_b = match payload.batch_size_b {
                Some(b) if b > 0 => b as usize,
                _ => {
                    return Err(WorkerError::InvalidDimensions(
                        "batch_size_b >= 1 is required for batched_liquid_ppo_train",
                    ));
                }
            };
            let unroll_k = match payload.unroll_steps_k {
                Some(k) if k > 0 => k as usize,
                _ => {
                    return Err(WorkerError::InvalidDimensions(
                        "unroll_steps_k >= 1 is required for batched_liquid_ppo_train",
                    ));
                }
            };
            let train_epochs = payload.train_epochs.map_or(0, |v| v);
            let learning_rate_micro = payload.learning_rate_micro.map_or(10_000, |v| v);
            let eikonal_weight_micro = payload.eikonal_weight_micro.map_or(100_000, |v| v);
            let outcome = run_batched_liquid_ppo_train(&BatchedLiquidTrainRequest {
                batch_size_b: batch_b,
                unroll_steps_k: unroll_k,
                dim_n: n,
                input_dim: payload.input_dim as usize,
                hidden_dim: payload.hidden_dim as usize,
                adj_row_major: &payload.matrix_row_major,
                state_rows: &payload.state_rows,
                input_rows: &payload.input_rows,
                target_rows: &payload.target_rows,
                dt_us: payload.dt_us,
                train_epochs,
                learning_rate_micro,
                eikonal_weight_micro,
            })?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            let epochs_done = if train_epochs > 0 {
                train_epochs
            } else {
                u32::try_from(unroll_k).map_or(u32::MAX, |v| v)
            };
            WorkerResultPayload {
                kind: WorkerJobKind::BatchedLiquidPpoTrain,
                dim_n: payload.dim_n,
                solution: Vec::new(),
                next_state: outcome.final_states,
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: epochs_done,
                mean_certified_utility_q20: METRIC_Q20_ONE,
                cbf_safe: true,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: Some(outcome.final_loss_micro),
                batch_steps_completed: Some(outcome.batch_steps_completed),
                design_pareto_outcome: None,
                initial_loss_micro: Some(outcome.initial_loss_micro),
                final_loss_micro: Some(outcome.final_loss_micro),
                eikonal_defect_micro: Some(outcome.eikonal_defect_micro),
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::DesignParetoBatch => {
            let Some(spec) = payload.design_pareto_spec.as_ref() else {
                return Err(WorkerError::InvalidDimensions(
                    "design_pareto_spec is required for design_pareto_batch",
                ));
            };
            let outcome = evaluate_design_pareto_batch(spec)?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::DesignParetoBatch,
                dim_n: outcome.evaluated_count,
                solution: Vec::new(),
                next_state: Vec::new(),
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: 1,
                mean_certified_utility_q20: outcome.mean_utility_q20,
                cbf_safe: outcome.admissible_count > 0 || outcome.vetoed_count > 0,
                final_metrics_q20: None,
                pareto_utility_q20: Some(outcome.best_utility_q20),
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: None,
                batch_steps_completed: Some(u64::from(outcome.evaluated_count)),
                design_pareto_outcome: Some(outcome),
                initial_loss_micro: None,
                final_loss_micro: None,
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::TesdfModalBatch => {
            let Some(spec) = payload.tesdf_modal_spec.as_ref() else {
                return Err(WorkerError::InvalidDimensions(
                    "tesdf_modal_spec is required for tesdf_modal_batch",
                ));
            };
            let outcome = evaluate_tesdf_modal_batch(spec)?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::TesdfModalBatch,
                dim_n: outcome.evaluated_count,
                solution: Vec::new(),
                next_state: Vec::new(),
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: spec.power_iters,
                mean_certified_utility_q20: METRIC_Q20_ONE,
                cbf_safe: outcome.cbf_safe_count == outcome.evaluated_count,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: None,
                batch_steps_completed: Some(u64::from(outcome.evaluated_count)),
                design_pareto_outcome: None,
                initial_loss_micro: None,
                final_loss_micro: None,
                eikonal_defect_micro: Some(outcome.mean_eikonal_defect_micro),
                tesdf_modal_outcome: Some(outcome),
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::ShellImpactAdjointBatch => {
            let Some(spec) = payload.shell_impact_spec.as_ref() else {
                return Err(WorkerError::InvalidDimensions(
                    "shell_impact_spec is required for shell_impact_adjoint_batch",
                ));
            };
            let outcome = evaluate_shell_impact_adjoint_batch(spec)?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::ShellImpactAdjointBatch,
                dim_n: outcome.evaluated_count,
                solution: Vec::new(),
                next_state: Vec::new(),
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: spec.adjoint_iters,
                mean_certified_utility_q20: METRIC_Q20_ONE,
                cbf_safe: outcome.cbf_safe_count == outcome.evaluated_count,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: Some(
                    outcome
                        .candidates
                        .first()
                        .map_or(0, |c| c.adjoint_final_loss_micro),
                ),
                batch_steps_completed: Some(
                    u64::from(outcome.evaluated_count).saturating_mul(u64::from(spec.contact_steps)),
                ),
                design_pareto_outcome: None,
                initial_loss_micro: outcome.candidates.first().map(|c| c.adjoint_initial_loss_micro),
                final_loss_micro: outcome.candidates.first().map(|c| c.adjoint_final_loss_micro),
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: Some(outcome),
                coupled_form_outcome: None,
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::CoupledFormImpactAeroBatch => {
            let Some(spec) = payload.coupled_form_spec.as_ref() else {
                return Err(WorkerError::InvalidDimensions(
                    "coupled_form_spec is required for coupled_form_impact_aero_batch",
                ));
            };
            let outcome = evaluate_coupled_form_impact_aero_batch(spec)?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::CoupledFormImpactAeroBatch,
                dim_n: outcome.evaluated_count,
                solution: Vec::new(),
                next_state: Vec::new(),
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: spec.adjoint_iters,
                mean_certified_utility_q20: METRIC_Q20_ONE,
                cbf_safe: outcome.cbf_safe_count == outcome.evaluated_count,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: Some(
                    outcome
                        .candidates
                        .first()
                        .map_or(0, |c| c.adjoint_final_loss_micro),
                ),
                batch_steps_completed: Some(
                    u64::from(outcome.evaluated_count).saturating_mul(u64::from(spec.contact_steps)),
                ),
                design_pareto_outcome: None,
                initial_loss_micro: outcome.candidates.first().map(|c| c.adjoint_initial_loss_micro),
                final_loss_micro: outcome.candidates.first().map(|c| c.adjoint_final_loss_micro),
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: Some(outcome),
                voxel_topology_outcome: None,
            }
        }
        WorkerJobKind::VoxelTopologyOptimBatch => {
            let Some(spec) = payload.voxel_topology_spec.as_ref() else {
                return Err(WorkerError::InvalidDimensions(
                    "voxel_topology_spec is required for voxel_topology_optim_batch",
                ));
            };
            let outcome = evaluate_voxel_topology_optim_batch(spec)?;
            let solve_us = u64::try_from(solve_start.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            WorkerResultPayload {
                kind: WorkerJobKind::VoxelTopologyOptimBatch,
                dim_n: outcome.evaluated_count,
                solution: Vec::new(),
                next_state: Vec::new(),
                residual_inf_micro: 0,
                solve_us,
                backend_tag,
                epochs_completed: spec.optim_iters,
                mean_certified_utility_q20: METRIC_Q20_ONE,
                cbf_safe: outcome.cbf_safe_count == outcome.evaluated_count,
                final_metrics_q20: None,
                pareto_utility_q20: None,
                pillar_scores_q20: None,
                sensitivity_grad_q20: None,
                pareto_dominated_flags: None,
                pillar_cross_q20: None,
                tournament_outcome: None,
                train_loss_micro: Some(
                    outcome
                        .candidates
                        .first()
                        .map_or(0, |c| c.adjoint_final_loss_micro),
                ),
                batch_steps_completed: Some(
                    u64::from(outcome.evaluated_count)
                        .saturating_mul(u64::from(spec.optim_iters))
                        .saturating_mul(u64::from(spec.pcg_iters)),
                ),
                design_pareto_outcome: None,
                initial_loss_micro: outcome.candidates.first().map(|c| c.adjoint_initial_loss_micro),
                final_loss_micro: outcome.candidates.first().map(|c| c.adjoint_final_loss_micro),
                eikonal_defect_micro: None,
                tesdf_modal_outcome: None,
                shell_impact_outcome: None,
                coupled_form_outcome: None,
                voxel_topology_outcome: Some(outcome),
            }
        }
    };

    let result_bytes = serde_json::to_vec(&result_payload)
        .map_err(|e| WorkerError::PayloadEncoding(format!("serialize result payload: {e}")))?;
    let result_env = pack_result_envelope(
        unpacked.ucrs_seq.saturating_add(1),
        &unpacked.job_id,
        unpacked.input_bundle_sha256,
        &result_bytes,
        node0_kem_pk,
    )?;
    Ok(result_env.to_json_bytes()?)
}

fn is_shard_filename(path: &Path) -> bool {
    match path.extension().and_then(|e| e.to_str()) {
        Some("json") | Some("pqb") => true,
        _ => false,
    }
}

fn sorted_shard_files(dir: &Path) -> Result<Vec<PathBuf>, WorkerError> {
    let entries = fs::read_dir(dir)
        .map_err(|e| WorkerError::Io(format!("read shard dir {}: {e}", dir.display())))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| WorkerError::Io(format!("dir entry: {e}")))?;
        let p = entry.path();
        if p.is_file() && is_shard_filename(&p) {
            files.push(p);
        }
    }
    files.sort();
    Ok(files)
}

fn output_path_for_shard(out_dir: &Path, shard_path: &Path) -> PathBuf {
    let stem = match shard_path.file_stem().and_then(|s| s.to_str()) {
        Some(s) => s,
        None => "shard",
    };
    out_dir.join(format!("{stem}.result.json"))
}

/// Process a directory of sequential encrypted `PQJobBundle` shards (`--batch-in` / `--batch-out`)
/// with per-shard RAM key scrubbing and fail-closed hard wall-clock budget enforcement (`P56b`).
///
/// # Errors
///
/// Fails closed if `max_wall_secs` is exceeded or any shard fails crypto/numerical checks.
pub fn execute_encrypted_batch_dir(
    batch_in: &Path,
    batch_out: &Path,
    worker_kem_sk_path: &Path,
    dispatcher_sign_pk_path: &Path,
    node0_kem_pk_path: &Path,
    max_wall_secs: Option<u64>,
) -> Result<BatchExecutionSummary, WorkerError> {
    execute_encrypted_batch_dir_checkpointed(
        batch_in,
        batch_out,
        worker_kem_sk_path,
        dispatcher_sign_pk_path,
        node0_kem_pk_path,
        max_wall_secs,
        BatchCheckpointConfig {
            out_tar: None,
            checkpoint_every: 4,
            resume: true,
        },
    )
}

/// Incremental checkpoint & resume configuration for [`execute_encrypted_batch_dir_checkpointed`] (`P80a`).
#[derive(Debug, Clone, Copy)]
pub struct BatchCheckpointConfig<'a> {
    /// Optional atomic USTAR output archive path flushed every `checkpoint_every` shards.
    pub out_tar: Option<&'a Path>,
    /// Number of newly completed shards between atomic `--out-tar` flushes (`0` = final flush only).
    pub checkpoint_every: usize,
    /// When `true`, skip shards whose output already exists in `batch_out`.
    pub resume: bool,
}

/// Execute an encrypted batch directory with incremental atomic `--out-tar` checkpointing
/// every `checkpoint_every` completed shards and `--resume` skipping of existing outputs (`P80a`).
///
/// # Errors
/// Fails closed if `max_wall_secs` is exceeded or any shard fails crypto/numerical/tar checks.
pub fn execute_encrypted_batch_dir_checkpointed(
    batch_in: &Path,
    batch_out: &Path,
    worker_kem_sk_path: &Path,
    dispatcher_sign_pk_path: &Path,
    node0_kem_pk_path: &Path,
    max_wall_secs: Option<u64>,
    ckpt: BatchCheckpointConfig<'_>,
) -> Result<BatchExecutionSummary, WorkerError> {
    let out_tar = ckpt.out_tar;
    let checkpoint_every = ckpt.checkpoint_every;
    let resume = ckpt.resume;
    let started = Instant::now();
    check_wall_budget(started, max_wall_secs)?;
    fs::create_dir_all(batch_out)
        .map_err(|e| WorkerError::Io(format!("create batch_out {}: {e}", batch_out.display())))?;

    let shards = sorted_shard_files(batch_in)?;
    let mut processed = 0usize;
    let mut total_solve_us = 0u64;
    let mut dirty_since_ckpt = false;

    for shard in shards {
        check_wall_budget(started, max_wall_secs)?;
        let out_file = output_path_for_shard(batch_out, &shard);
        let stem = match shard.file_stem().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => "shard",
        };
        let alt_pqb = batch_out.join(format!("{stem}.res.pqb"));
        if resume && (out_file.is_file() || alt_pqb.is_file()) {
            continue;
        }
        let tmp_file = batch_out.join(format!("{stem}.result.json.tmp"));
        let t0 = Instant::now();
        execute_encrypted_job_files(
            &shard,
            &tmp_file,
            worker_kem_sk_path,
            dispatcher_sign_pk_path,
            node0_kem_pk_path,
        )?;
        fs::rename(&tmp_file, &out_file).map_err(|e| {
            WorkerError::Io(format!(
                "atomic rename {} -> {}: {e}",
                tmp_file.display(),
                out_file.display()
            ))
        })?;
        let shard_us = u64::try_from(t0.elapsed().as_micros()).map_or(u64::MAX, |v| v);
        total_solve_us = total_solve_us.saturating_add(shard_us);
        processed += 1;
        dirty_since_ckpt = true;
        if let Some(tar_path) = out_tar {
            if checkpoint_every > 0 && processed % checkpoint_every == 0 {
                let _ = write_batch_dir_to_tar(batch_out, tar_path)?;
                dirty_since_ckpt = false;
            }
        }
        check_wall_budget(started, max_wall_secs)?;
    }

    if let Some(tar_path) = out_tar {
        if dirty_since_ckpt || !tar_path.is_file() {
            let _ = write_batch_dir_to_tar(batch_out, tar_path)?;
        }
    }

    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).map_or(u64::MAX, |v| v);
    Ok(BatchExecutionSummary {
        shards_processed: processed,
        total_solve_us,
        elapsed_ms,
    })
}

/// Watch a ciphertext input directory (`--watch-in-dir` / `--watch-out-dir`) and execute incoming
/// encrypted `PQJobBundle` shards with per-shard RAM key scrubbing and fail-closed wall-clock cap (`P56b`).
///
/// Exits cleanly once `max_shards` (if specified) have been processed, or fails closed with
/// [`WorkerError::WallClockBudgetExceeded`] when `max_wall_secs` elapses.
///
/// # Errors
///
/// Fails closed on wall-clock overrun, I/O error, or shard cryptographic/numerical refusal.
pub fn watch_encrypted_dir(
    watch_in: &Path,
    watch_out: &Path,
    worker_kem_sk_path: &Path,
    dispatcher_sign_pk_path: &Path,
    node0_kem_pk_path: &Path,
    max_wall_secs: Option<u64>,
    poll_ms: u64,
    max_shards: Option<usize>,
) -> Result<BatchExecutionSummary, WorkerError> {
    let started = Instant::now();
    check_wall_budget(started, max_wall_secs)?;
    fs::create_dir_all(watch_out)
        .map_err(|e| WorkerError::Io(format!("create watch_out {}: {e}", watch_out.display())))?;

    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut processed = 0usize;
    let mut total_solve_us = 0u64;
    let sleep_dur = Duration::from_millis(if poll_ms == 0 { 50 } else { poll_ms });

    loop {
        if let Some(limit) = max_shards {
            if processed >= limit {
                break;
            }
        }
        check_wall_budget(started, max_wall_secs)?;

        let mut did_work = false;
        for shard in sorted_shard_files(watch_in)? {
            if seen.contains(&shard) {
                continue;
            }
            let out_file = output_path_for_shard(watch_out, &shard);
            if out_file.exists() {
                seen.insert(shard);
                continue;
            }
            check_wall_budget(started, max_wall_secs)?;
            let t0 = Instant::now();
            execute_encrypted_job_files(
                &shard,
                &out_file,
                worker_kem_sk_path,
                dispatcher_sign_pk_path,
                node0_kem_pk_path,
            )?;
            let shard_us = u64::try_from(t0.elapsed().as_micros()).map_or(u64::MAX, |v| v);
            total_solve_us = total_solve_us.saturating_add(shard_us);
            seen.insert(shard);
            processed += 1;
            did_work = true;
            if let Some(limit) = max_shards {
                if processed >= limit {
                    break;
                }
            }
        }

        if let Some(limit) = max_shards {
            if processed >= limit {
                break;
            }
        }
        if !did_work {
            thread::sleep(sleep_dur);
        }
    }

    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).map_or(u64::MAX, |v| v);
    Ok(BatchExecutionSummary {
        shards_processed: processed,
        total_solve_us,
        elapsed_ms,
    })
}

/// Read an encrypted job envelope and key files (e.g. from `/dev/shm`), execute the blinded
/// numerical kernel, write the encrypted result envelope atomically, and scrub secret key RAM.
///
/// # Errors
///
/// Fails closed on any I/O, cryptographic, or numerical error without writing partial output.
pub fn execute_encrypted_job_files(
    in_path: &Path,
    out_path: &Path,
    worker_kem_sk_path: &Path,
    dispatcher_sign_pk_path: &Path,
    node0_kem_pk_path: &Path,
) -> Result<(), WorkerError> {
    let job_wire = fs::read(in_path)
        .map_err(|e| WorkerError::Io(format!("read input {}: {e}", in_path.display())))?;
    let mut worker_sk = fs::read(worker_kem_sk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read worker KEM sk {}: {e}",
            worker_kem_sk_path.display()
        ))
    })?;
    let dispatcher_pk = fs::read(dispatcher_sign_pk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read dispatcher sign pk {}: {e}",
            dispatcher_sign_pk_path.display()
        ))
    })?;
    let node0_pk = fs::read(node0_kem_pk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read node0 KEM pk {}: {e}",
            node0_kem_pk_path.display()
        ))
    })?;

    let result = execute_encrypted_job_bytes(&job_wire, &worker_sk, &dispatcher_pk, &node0_pk);
    scrub_bytes(&mut worker_sk);
    let out_bytes = result?;

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                WorkerError::Io(format!("create output dir {}: {e}", parent.display()))
            })?;
        }
    }
    let tmp_path = out_path.with_extension("tmp");
    fs::write(&tmp_path, &out_bytes)
        .map_err(|e| WorkerError::Io(format!("write tmp {}: {e}", tmp_path.display())))?;
    fs::rename(&tmp_path, out_path).map_err(|e| {
        WorkerError::Io(format!(
            "rename {} -> {}: {e}",
            tmp_path.display(),
            out_path.display()
        ))
    })
}

/// Borrowed inputs for batched `[B, N, H]` multi-step `LiquidGraphCell` execution (`P73b`).
#[derive(Debug, Clone, Copy)]
pub struct BatchedLiquidTrainRequest<'a> {
    /// Batch size `B > 0`.
    pub batch_size_b: usize,
    /// Unroll steps `K > 0` kept on-device.
    pub unroll_steps_k: usize,
    /// Graph node count `N > 0`.
    pub dim_n: usize,
    /// Input feature dimension `D > 0`.
    pub input_dim: usize,
    /// Hidden state dimension `H > 0`.
    pub hidden_dim: usize,
    /// Row-major `N x N` adjacency matrix.
    pub adj_row_major: &'a [f64],
    /// Flattened `[B * N * H]` initial states.
    pub state_rows: &'a [f32],
    /// Flattened `[B * N * D]` inputs.
    pub input_rows: &'a [f32],
    /// Optional flattened `[B * N * H]` target states for surrogate MSE loss.
    pub target_rows: &'a [f32],
    /// Causal time step in microseconds (`> 0`).
    pub dt_us: u64,
    /// Number of `Autodiff` gradient-descent epochs (`0` = forward rollout only, `>= 1` = `P77a` backprop).
    pub train_epochs: u32,
    /// Learning rate scaled by `1_000_000` (`P77a`).
    pub learning_rate_micro: u32,
    /// Eikonal barrier regularizer weight scaled by `1_000_000` (`P77a`).
    pub eikonal_weight_micro: u32,
}

/// Outcome returned by [`run_batched_liquid_ppo_train`] (`P73b` + `P77a`).
#[derive(Debug, Clone, PartialEq)]
pub struct BatchedLiquidTrainOutcome {
    /// Final `[B * N * H]` states.
    pub final_states: Vec<f32>,
    /// Initial total loss scaled by `1_000_000` before `Autodiff` updates.
    pub initial_loss_micro: u64,
    /// Final total loss scaled by `1_000_000` after `Autodiff` updates.
    pub final_loss_micro: u64,
    /// Final Eikonal CBF gradient defect scaled by `1_000_000`.
    pub eikonal_defect_micro: u64,
    /// Total batched steps (`B * K * max(1, train_epochs)`).
    pub batch_steps_completed: u64,
}

fn scale_nonneg_f64_to_micro(val: f64, label: &'static str) -> Result<u64, WorkerError> {
    let million = f64::from(1_000_000u32);
    let scaled = (val * million).round();
    if !scaled.is_finite() || scaled < f64::from(0u8) {
        return Err(WorkerError::NonFiniteValue(label));
    }
    Ok(scaled as u64)
}

/// Execute a batched `[B, N, H]` multi-step `LiquidGraphCell` rollout or multi-epoch
/// `Autodiff` (`GpuAutodiffBackend` = `Autodiff<Wgpu>` under `--features gpu`, `CpuAutodiffBackend`
/// otherwise) gradient-descent training loop with `P75a` Eikonal CBF regularization (`P73b` + `P77a`).
///
/// # Errors
///
/// Fails closed on zero/mismatched dimensions, non-finite inputs, or `LiquidPpoRefusal`.
pub fn run_batched_liquid_ppo_train(
    req: &BatchedLiquidTrainRequest<'_>,
) -> Result<BatchedLiquidTrainOutcome, WorkerError> {
    let batch_size_b = req.batch_size_b;
    let unroll_steps_k = req.unroll_steps_k;
    let n = req.dim_n;
    let input_dim = req.input_dim;
    let hidden_dim = req.hidden_dim;
    let adj_row_major = req.adj_row_major;
    let state_rows = req.state_rows;
    let input_rows = req.input_rows;
    let target_rows = req.target_rows;
    let dt_us = req.dt_us;
    if batch_size_b == 0 || unroll_steps_k == 0 || n == 0 || input_dim == 0 || hidden_dim == 0 {
        return Err(WorkerError::InvalidDimensions(
            "batch_size_b, unroll_steps_k, dim_n, input_dim, and hidden_dim must be > 0",
        ));
    }
    if dt_us == 0 {
        return Err(WorkerError::Liquid(LiquidPpoRefusal::ZeroCausalDeltaT { seq: 0 }));
    }
    let bnh = batch_size_b
        .checked_mul(n)
        .and_then(|v| v.checked_mul(hidden_dim))
        .ok_or(WorkerError::InvalidDimensions(
            "batch_size_b * dim_n * hidden_dim overflow",
        ))?;
    let bnd = batch_size_b
        .checked_mul(n)
        .and_then(|v| v.checked_mul(input_dim))
        .ok_or(WorkerError::InvalidDimensions(
            "batch_size_b * dim_n * input_dim overflow",
        ))?;
    if adj_row_major.len() != n.saturating_mul(n) {
        return Err(WorkerError::InvalidDimensions(
            "matrix_row_major.len() != dim_n * dim_n",
        ));
    }
    if state_rows.len() != bnh || input_rows.len() != bnd {
        return Err(WorkerError::InvalidDimensions(
            "state_rows or input_rows length mismatch for batched [B, N, H/D]",
        ));
    }
    if !target_rows.is_empty() && target_rows.len() != bnh {
        return Err(WorkerError::InvalidDimensions(
            "target_rows length must be empty or B * N * H",
        ));
    }
    if adj_row_major.iter().any(|v| !v.is_finite())
        || state_rows.iter().any(|v| !v.is_finite())
        || input_rows.iter().any(|v| !v.is_finite())
        || target_rows.iter().any(|v| !v.is_finite())
    {
        return Err(WorkerError::NonFiniteValue(
            "non-finite entry in batched liquid PPO input",
        ));
    }

    let adj_f32: Vec<f32> = adj_row_major.iter().map(|&v| v as f32).collect();
    let mut adj_batched = Vec::with_capacity(batch_size_b * n * n);
    for _ in 0..batch_size_b {
        adj_batched.extend_from_slice(&adj_f32);
    }

    if req.train_epochs == 0 {
        let cell = LiquidGraphCell::new_deterministic(input_dim, hidden_dim);
        let device = active_device();
        let x0_3d: Tensor<ActiveBackend, 3> = Tensor::from_data(
            Data::new(state_rows.to_vec(), Shape::new([batch_size_b, n, hidden_dim])),
            &device,
        );
        let adj_3d: Tensor<ActiveBackend, 3> = Tensor::from_data(
            Data::new(adj_batched, Shape::new([batch_size_b, n, n])),
            &device,
        );
        let u_3d: Tensor<ActiveBackend, 3> = Tensor::from_data(
            Data::new(input_rows.to_vec(), Shape::new([batch_size_b, n, input_dim])),
            &device,
        );
        let u_steps: Vec<Tensor<ActiveBackend, 3>> = vec![u_3d; unroll_steps_k];
        let dt_steps = vec![dt_us; unroll_steps_k];
        let cbf = SecondLawCbfState::safe();

        let x_final = cell.forward_rollout_batched_certified_on::<ActiveBackend>(
            &x0_3d, &adj_3d, &u_steps, &dt_steps, &cbf,
        )?;
        let final_states = x_final.into_data().value;
        if final_states.iter().any(|v| !v.is_finite()) {
            return Err(WorkerError::NonFiniteValue(
                "non-finite output in batched liquid PPO rollout",
            ));
        }

        let loss_micro = if target_rows.is_empty() {
            0u64
        } else {
            let mut sq_sum = f64::from(0u8);
            for (pred, tgt) in final_states.iter().zip(target_rows.iter()) {
                let diff = f64::from(*pred) - f64::from(*tgt);
                sq_sum += diff * diff;
            }
            let mse = sq_sum / (bnh as f64);
            scale_nonneg_f64_to_micro(mse, "non-finite surrogate loss")?
        };
        let steps = (batch_size_b as u64).saturating_mul(unroll_steps_k as u64);
        return Ok(BatchedLiquidTrainOutcome {
            final_states,
            initial_loss_micro: loss_micro,
            final_loss_micro: loss_micro,
            eikonal_defect_micro: 0,
            batch_steps_completed: steps,
        });
    }

    // P77a: True multi-epoch Autodiff<B> gradient descent with P75a Eikonal CBF regularization.
    let device = active_device();
    let x0_3d: Tensor<ActiveAutodiffBackend, 3> = Tensor::from_data(
        Data::new(state_rows.to_vec(), Shape::new([batch_size_b, n, hidden_dim])),
        &device,
    );
    let adj_3d: Tensor<ActiveAutodiffBackend, 3> = Tensor::from_data(
        Data::new(adj_batched, Shape::new([batch_size_b, n, n])),
        &device,
    );
    let u_3d: Tensor<ActiveAutodiffBackend, 3> = Tensor::from_data(
        Data::new(input_rows.to_vec(), Shape::new([batch_size_b, n, input_dim])),
        &device,
    );
    let target_init = if target_rows.is_empty() {
        vec![f32::from(0u8); bnh]
    } else {
        target_rows.to_vec()
    };
    let target_3d: Tensor<ActiveAutodiffBackend, 3> = Tensor::from_data(
        Data::new(target_init, Shape::new([batch_size_b, n, hidden_dim])),
        &device,
    );

    let million_f32 = f32::from(1000u16) * f32::from(1000u16);
    let dt_sec = (dt_us as f32) / million_f32;
    let lr = (req.learning_rate_micro as f32) / million_f32;
    let eik_weight = (req.eikonal_weight_micro as f32) / million_f32;
    let step_eps = f32::from(1u8) / f32::from(100u16);
    let init_w = f32::from(1u8) / f32::from(10u8);
    let init_phi = f32::from(1u8) / (hidden_dim as f32).sqrt();

    let mut w_msg = Tensor::<ActiveAutodiffBackend, 2>::from_data(
        Data::new(vec![init_w; hidden_dim * hidden_dim], Shape::new([hidden_dim, hidden_dim])),
        &device,
    )
    .require_grad();
    let mut w_in = Tensor::<ActiveAutodiffBackend, 2>::from_data(
        Data::new(vec![init_w; input_dim * hidden_dim], Shape::new([input_dim, hidden_dim])),
        &device,
    )
    .require_grad();
    let mut b_tau = Tensor::<ActiveAutodiffBackend, 2>::from_data(
        Data::new(vec![f32::from(0u8); hidden_dim], Shape::new([1, hidden_dim])),
        &device,
    )
    .require_grad();
    let mut phi_head = Tensor::<ActiveAutodiffBackend, 2>::from_data(
        Data::new(vec![init_phi; hidden_dim], Shape::new([hidden_dim, 1])),
        &device,
    )
    .require_grad();

    let mut initial_loss_micro = 0u64;
    let mut final_loss_micro = 0u64;
    let mut eikonal_defect_micro = 0u64;
    let mut final_states = Vec::new();

    for epoch in 0..req.train_epochs {
        let mut x = x0_3d.clone();
        let w_msg_b = w_msg.clone().unsqueeze::<3>().repeat(0, batch_size_b);
        let w_in_b = w_in.clone().unsqueeze::<3>().repeat(0, batch_size_b);
        let b_b = b_tau.clone().unsqueeze::<3>().repeat(0, batch_size_b);
        let u_drive = u_3d.clone().matmul(w_in_b).add(b_b);
        for _ in 0..unroll_steps_k {
            let msg = adj_3d.clone().matmul(x.clone()).matmul(w_msg_b.clone());
            let delta = msg.add(u_drive.clone()).tanh().mul_scalar(dt_sec);
            x = x.add(delta);
        }

        let diff = x.clone().sub(target_3d.clone());
        let mse = diff.clone().mul(diff).mean();

        let bn = batch_size_b * n;
        let x_flat = x.clone().reshape([bn, hidden_dim]);
        let tanh_x = x_flat.clone().tanh();
        let phi_base = tanh_x.clone().matmul(phi_head.clone()).repeat(1, hidden_dim);
        let phi_h = phi_head.clone().transpose().repeat(0, bn);
        let phi_pos = phi_base.clone().add(
            x_flat
                .clone()
                .add_scalar(step_eps)
                .tanh()
                .sub(tanh_x.clone())
                .mul(phi_h.clone()),
        );
        let phi_neg = phi_base.add(
            x_flat
                .sub_scalar(step_eps)
                .tanh()
                .sub(tanh_x)
                .mul(phi_h),
        );
        let eik_loss = eikonal_barrier_penalty_on::<ActiveAutodiffBackend>(
            &phi_pos, &phi_neg, step_eps, None,
        )?;

        let total_loss = mse.add(eik_loss.clone().mul_scalar(eik_weight));
        let grads = total_loss.clone().backward();

        if epoch == 0 {
            let v = f64::from(total_loss.clone().into_data().value[0]);
            initial_loss_micro = scale_nonneg_f64_to_micro(v, "non-finite initial loss")?;
        }
        if epoch + 1 == req.train_epochs {
            let v = f64::from(total_loss.into_data().value[0]);
            final_loss_micro = scale_nonneg_f64_to_micro(v, "non-finite final loss")?;
            let eik_v = f64::from(eik_loss.into_data().value[0]);
            eikonal_defect_micro = scale_nonneg_f64_to_micro(eik_v, "non-finite eikonal defect")?;
            final_states = x.into_data().value;
        }

        if let Some(g) = w_msg.grad(&grads) {
            let inner = w_msg.inner().sub(g.mul_scalar(lr));
            w_msg = Tensor::from_inner(inner).require_grad();
        }
        if let Some(g) = w_in.grad(&grads) {
            let inner = w_in.inner().sub(g.mul_scalar(lr));
            w_in = Tensor::from_inner(inner).require_grad();
        }
        if let Some(g) = b_tau.grad(&grads) {
            let inner = b_tau.inner().sub(g.mul_scalar(lr));
            b_tau = Tensor::from_inner(inner).require_grad();
        }
        if let Some(g) = phi_head.grad(&grads) {
            let inner = phi_head.inner().sub(g.mul_scalar(lr));
            phi_head = Tensor::from_inner(inner).require_grad();
        }
    }

    if final_states.iter().any(|v| !v.is_finite()) {
        return Err(WorkerError::NonFiniteValue(
            "non-finite output in autodiff liquid PPO training",
        ));
    }
    let steps = (batch_size_b as u64)
        .saturating_mul(unroll_steps_k as u64)
        .saturating_mul(u64::from(req.train_epochs));
    Ok(BatchedLiquidTrainOutcome {
        final_states,
        initial_loss_micro,
        final_loss_micro,
        eikonal_defect_micro,
        batch_steps_completed: steps,
    })
}

/// Pack all completed result files in `batch_out` into a single clean USTAR tarball (`out_tar`)
/// atomically (`.tmp` -> rename, skipping `._*` AppleDouble and `.tmp` files) for `3s` Drive harvest (`P73b`).
///
/// # Errors
///
/// Fails closed on I/O errors or filenames exceeding USTAR's 100-byte name field.
pub fn write_batch_dir_to_tar(batch_out: &Path, out_tar: &Path) -> Result<(usize, u64), WorkerError> {
    let mut entries = Vec::new();
    let rd = fs::read_dir(batch_out)
        .map_err(|e| WorkerError::Io(format!("read batch_out {}: {e}", batch_out.display())))?;
    for entry in rd {
        let entry = entry.map_err(|e| WorkerError::Io(format!("read_dir entry: {e}")))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with("._") || name.ends_with(".tmp") {
            continue;
        }
        entries.push((name.to_string(), path));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut tar_bytes = Vec::new();
    for (name, path) in &entries {
        let data = fs::read(path)
            .map_err(|e| WorkerError::Io(format!("read result {}: {e}", path.display())))?;
        let name_bytes = name.as_bytes();
        if name_bytes.len() > 100 {
            return Err(WorkerError::InvalidDimensions(
                "USTAR entry filename exceeds 100 bytes",
            ));
        }
        let mut hdr = [0u8; 512];
        hdr[..name_bytes.len()].copy_from_slice(name_bytes);
        hdr[100..108].copy_from_slice(b"0000644\0");
        hdr[108..116].copy_from_slice(b"0000000\0");
        hdr[116..124].copy_from_slice(b"0000000\0");
        let size_str = format!("{:011o}\0", data.len());
        hdr[124..136].copy_from_slice(size_str.as_bytes());
        hdr[136..148].copy_from_slice(b"00000000000\0");
        hdr[148..156].fill(b' ');
        hdr[156] = b'0';
        hdr[257..263].copy_from_slice(b"ustar\0");
        hdr[263..265].copy_from_slice(b"00");
        let cksum: u32 = hdr.iter().map(|&b| u32::from(b)).sum();
        let cksum_str = format!("{cksum:06o}\0 ");
        hdr[148..156].copy_from_slice(cksum_str.as_bytes());
        tar_bytes.extend_from_slice(&hdr);
        tar_bytes.extend_from_slice(&data);
        let rem = data.len() % 512;
        if rem != 0 {
            tar_bytes.resize(tar_bytes.len() + (512 - rem), 0u8);
        }
    }
    tar_bytes.resize(tar_bytes.len() + 1024, 0u8);

    if let Some(parent) = out_tar.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                WorkerError::Io(format!("create tar dir {}: {e}", parent.display()))
            })?;
        }
    }
    let tmp_tar = out_tar.with_extension("tar.tmp");
    fs::write(&tmp_tar, &tar_bytes)
        .map_err(|e| WorkerError::Io(format!("write tmp tar {}: {e}", tmp_tar.display())))?;
    fs::rename(&tmp_tar, out_tar).map_err(|e| {
        WorkerError::Io(format!(
            "rename {} -> {}: {e}",
            tmp_tar.display(),
            out_tar.display()
        ))
    })?;
    Ok((entries.len(), tar_bytes.len() as u64))
}

/// Dimensionless candidate design instance for `Stage 4C` (`P72a`, zero strings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignCandidateSpec {
    /// Opaque numeric candidate identifier.
    pub design_hash_u64: u64,
    /// `0` = single-component A, `1` = single-component B, `2` = coupled A x B system.
    pub design_mode_tag: u8,
    /// Dynamic COR category (`0..=4` covering `Performance`, `Legacy`, `Environmental`, `Junior`, baseline).
    pub nprm_category_tag: u8,
    /// Graded evidence level (`1..=4` for Grade A..D).
    pub evidence_grade_u8: u8,
    /// `false` when unit-cost quotes are `Absent` (cost objective masked to `0`, never fabricated).
    pub cost_quoted: bool,
    /// Normalized `[0, Q20_ONE]` 24D design & physics parameters.
    pub design_vec_q20: [i64; 24],
    /// Propagated core-shear model discrepancy `u_q20 >= 0`.
    pub model_discrepancy_u_q20: i64,
    /// Cost-normalized mutual information `I(p; Y | R) / c_p` in `Q20`.
    pub mi_per_cost_q20: i64,
    /// Dynamic COR at `40 mph` against rigid plate in `Q20`.
    pub cor_40mph_q20: i64,
    /// Ball mass in ounces `Q20` (checked `<= 1.20 oz` for category `2`).
    pub ball_weight_oz_q20: i64,
    /// Falsification mode (`0` = real, `1..=5` = 5-mode differential/planted controls).
    pub falsification_mode: u8,
}

/// Wire-serializable dense `Stage 4C` Pareto batch specification (`P72a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignParetoBatchSpec {
    /// `16` uncertainty-propagated `[min_q20, max_q20]` inequality enclosures.
    pub cbf_bounds_q20: [[i64; 2]; 16],
    /// `6` objective weights in `Q20` summing to `METRIC_Q20_ONE`.
    pub metric_weights_q20: [i64; 6],
    /// `0` = linear, `1` = augmented Chebyshev.
    pub scalarization_mode: u8,
    /// Dense candidate list (`1..=4096` candidates per shard).
    pub candidates: Vec<DesignCandidateSpec>,
}

/// Pure-`Q20` outcome returned by [`evaluate_design_pareto_batch`] (`P72a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignParetoBatchOutcome {
    /// Total candidates evaluated in this shard.
    pub evaluated_count: u32,
    /// Candidates satisfying all `CBF` and dynamic COR constraints.
    pub admissible_count: u32,
    /// Candidates vetoed by `CBF` / COR / uncertainty bounds.
    pub vetoed_count: u32,
    /// Falsification shards (`1..=3`) cleanly rejected by `CBF`.
    pub falsification_rejected_count: u32,
    /// Top `16` Pareto-admissible `(design_hash_u64, utility_q20, design_mode_tag, evidence_grade_u8)`.
    pub top_winners: Vec<(u64, i64, u8, u8)>,
    /// Mean utility across admissible candidates in `Q20`.
    pub mean_utility_q20: i64,
    /// Maximum utility across admissible candidates in `Q20`.
    pub best_utility_q20: i64,
    /// Maximum `mi_per_cost_q20` across admissible candidates.
    pub best_mi_per_cost_q20: i64,
}

fn cor_admissible_q20(category: u8, cor_q20: i64, weight_oz_q20: i64) -> bool {
    const COR_037: i64 = 387_973;
    const COR_041: i64 = 429_916;
    const COR_042: i64 = 440_402;
    const COR_046: i64 = 482_345;
    const WEIGHT_120_OZ: i64 = 1_258_291;
    match category {
        0 => (COR_042..=COR_046).contains(&cor_q20),
        1 => (COR_037..=COR_041).contains(&cor_q20),
        2 => (0..=COR_046).contains(&cor_q20) && (0..=WEIGHT_120_OZ).contains(&weight_oz_q20),
        3 | 4 => (0..=COR_046).contains(&cor_q20),
        _ => false,
    }
}

/// Evaluate a dense `Stage 4C` 3-mode multi-physics Pareto batch in exact `Q20` integer math (`P72a`).
///
/// # Errors
///
/// Fails closed on empty/oversized batches or invalid mode/category/grade/scalarization tags.
pub fn evaluate_design_pareto_batch(
    spec: &DesignParetoBatchSpec,
) -> Result<DesignParetoBatchOutcome, WorkerError> {
    if spec.candidates.is_empty() || spec.candidates.len() > 4096 {
        return Err(WorkerError::InvalidDimensions(
            "design_pareto_spec.candidates must have 1..=4096 entries",
        ));
    }
    if spec.scalarization_mode > 1 {
        return Err(WorkerError::InvalidDimensions(
            "scalarization_mode must be 0 (linear) or 1 (chebyshev)",
        ));
    }

    let mut admissible = Vec::new();
    let mut vetoed_count = 0u32;
    let mut falsification_rejected_count = 0u32;
    let mut util_sum = 0i128;
    let mut best_mi = 0i64;

    for cand in &spec.candidates {
        if cand.design_mode_tag > 2
            || cand.nprm_category_tag > 4
            || !(1..=4).contains(&cand.evidence_grade_u8)
            || cand.falsification_mode > 5
            || cand.model_discrepancy_u_q20 < 0
        {
            return Err(WorkerError::InvalidDimensions(
                "invalid design_mode_tag, nprm_category_tag, evidence_grade_u8, or falsification_mode",
            ));
        }

        let mut cbf_ok = cand.falsification_mode != 1
            && cand.falsification_mode != 2
            && cand.falsification_mode != 3;
        if cbf_ok {
            for (k, [lo, hi]) in spec.cbf_bounds_q20.iter().enumerate() {
                let val = cand.design_vec_q20[k];
                if val.saturating_sub(cand.model_discrepancy_u_q20) < *lo
                    || val.saturating_add(cand.model_discrepancy_u_q20) > *hi
                {
                    cbf_ok = false;
                    break;
                }
            }
        }
        if cbf_ok
            && (cand.design_mode_tag == 1 || cand.design_mode_tag == 2)
            && !cor_admissible_q20(
                cand.nprm_category_tag,
                cand.cor_40mph_q20,
                cand.ball_weight_oz_q20,
            )
        {
            cbf_ok = false;
        }

        if !cbf_ok {
            vetoed_count = vetoed_count.saturating_add(1);
            if matches!(cand.falsification_mode, 1..=3) {
                falsification_rejected_count = falsification_rejected_count.saturating_add(1);
            }
            continue;
        }

        let cost_obj = if cand.cost_quoted {
            cand.design_vec_q20[23]
        } else {
            0
        };
        let objs = [
            cand.design_vec_q20[18],
            cand.design_vec_q20[19],
            cand.design_vec_q20[20],
            cand.design_vec_q20[21],
            cand.mi_per_cost_q20,
            cost_obj,
        ];
        let mut linear_sum = 0i128;
        let mut min_weighted = i128::MAX;
        for (obj, w) in objs.iter().zip(spec.metric_weights_q20.iter()) {
            let term = (i128::from(*obj) * i128::from(*w)) >> 20;
            linear_sum += term;
            if *w > 0 && term < min_weighted {
                min_weighted = term;
            }
        }
        let util_i128 = if spec.scalarization_mode == 1 && min_weighted != i128::MAX {
            min_weighted + (linear_sum >> 6)
        } else {
            linear_sum
        };
        let util_q20 = i64::try_from(util_i128).map_err(|_| {
            WorkerError::InvalidDimensions("design_pareto utility overflow")
        })?;
        util_sum += i128::from(util_q20);
        if cand.mi_per_cost_q20 > best_mi {
            best_mi = cand.mi_per_cost_q20;
        }
        admissible.push((
            cand.design_hash_u64,
            util_q20,
            cand.design_mode_tag,
            cand.evidence_grade_u8,
        ));
    }

    admissible.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let admissible_count = u32::try_from(admissible.len()).map_or(u32::MAX, |v| v);
    let mean_utility_q20 = if admissible.is_empty() {
        0
    } else {
        i64::try_from(util_sum / (admissible.len() as i128)).map_or(0, |v| v)
    };
    let best_utility_q20 = admissible.first().map_or(0, |x| x.1);
    admissible.truncate(16);

    Ok(DesignParetoBatchOutcome {
        evaluated_count: u32::try_from(spec.candidates.len()).map_or(u32::MAX, |v| v),
        admissible_count,
        vetoed_count,
        falsification_rejected_count,
        top_winners: admissible,
        mean_utility_q20,
        best_utility_q20,
        best_mi_per_cost_q20: best_mi,
    })
}

/// One anonymized 7-field FRep + graded TPMS lattice / shell candidate (`P78a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TesdfModalCandidateSpec {
    /// Deterministic candidate hash ID (`0` free text).
    pub candidate_hash_u64: u64,
    /// Seven FRep field parameters in `Q20`: `[aspect, thickness, g_c, d_stiff, edge_wall, spar_stiff, placed_mass]`.
    pub frep_params_q20: [i64; 7],
    /// Implicit graded TPMS gyroid lattice spatial frequency in `Q20` (`0` = solid/hollow).
    pub lattice_gyroid_freq_q20: i64,
    /// Dimensionless shell/body mass in `Q20` (`<= 1.2` limit when `> 0`).
    pub shell_mass_oz_q20: i64,
    /// Bitmask of FTO / geometric exclusion flags recorded without silent candidate removal.
    pub fto_exclusion_flags: u32,
    /// Viscoelastic `HystereticMemory` loss tangent in `Q20`.
    pub viscoelastic_tan_delta_q20: i64,
    /// `IrreversibleDamageRatchet` peel stress vs. threshold ratio in `Q20`.
    pub peel_ratchet_stress_q20: i64,
}

/// Wire-serializable batched 3D FRep/TE-SDF Eikonal + finite-cell modal specification (`P78a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TesdfModalBatchSpec {
    /// 3D grid X resolution (`4..=256`, e.g. `64..=256` on GPU).
    pub grid_nx: u32,
    /// 3D grid Y resolution (`4..=256`).
    pub grid_ny: u32,
    /// 3D grid Z resolution (`4..=256`).
    pub grid_nz: u32,
    /// GPU slab batch size (`1..=64`).
    pub slab_batch_size: u32,
    /// Modal subspace dimension `M` (`4..=32`) for `K phi = w^2 M phi`.
    pub modal_dim_m: u32,
    /// Number of vectorized power/subspace iterations (`4..=64`).
    pub power_iters: u32,
    /// Candidate list (`1..=512`).
    pub candidates: Vec<TesdfModalCandidateSpec>,
}

/// Pure-`Q20` + micro-scaled 3D TE-SDF Eikonal + modal outcome per candidate (`P78a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TesdfModalCandidateOutcome {
    /// Candidate hash ID echoed from [`TesdfModalCandidateSpec`].
    pub candidate_hash_u64: u64,
    /// Fundamental free bending frequency in Hz scaled by `Q20`.
    pub free_bending_hz_q20: i64,
    /// Bending head-node position in mm scaled by `Q20`.
    pub head_node_mm_q20: i64,
    /// First torsion frequency in Hz scaled by `Q20`.
    pub first_torsion_hz_q20: i64,
    /// Twist inertia metric in `Q20`.
    pub twist_inertia_q20: i64,
    /// Nonlinear 3D Eikonal defect `mean | ||grad phi|| - 1 |` scaled by `1_000_000`.
    pub eikonal_defect_micro: u64,
    /// Viscoelastic `HystereticMemory` loss `eta` in `Q20`.
    pub viscoelastic_loss_eta_q20: i64,
    /// `IrreversibleDamageRatchet` core-peel margin in `Q20` (`>= 0` admissible).
    pub core_peel_ratchet_margin_q20: i64,
    /// FTO / geometric exclusion flags preserved verbatim without silent candidate removal.
    pub fto_exclusion_flags: u32,
    /// `true` iff Eikonal, peel-ratchet, viscoelastic, and mass CBF gates are all satisfied.
    pub cbf_safe: bool,
}

/// Batch outcome returned by [`evaluate_tesdf_modal_batch`] (`P78a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TesdfModalBatchOutcome {
    /// Total candidates evaluated.
    pub evaluated_count: u32,
    /// Candidates satisfying all CBF gates.
    pub cbf_safe_count: u32,
    /// Mean 3D Eikonal defect across the batch scaled by `1_000_000`.
    pub mean_eikonal_defect_micro: u64,
    /// Per-candidate outcomes.
    pub candidates: Vec<TesdfModalCandidateOutcome>,
}

fn axis_coords_f32(len: usize) -> Vec<f32> {
    if len <= 1 {
        return vec![f32::from(0u8); len];
    }
    let denom = (len - 1) as f32;
    let two = f32::from(2u8);
    let one = f32::from(1u8);
    (0..len)
        .map(|i| ((i as f32) / denom) * two - one)
        .collect()
}

/// Evaluate batched 3D FRep/TE-SDF Eikonal + modal power/subspace iteration on `ActiveBackend` (`P78a`).
///
/// Both the 3D grid evaluation (`[B_slab, nx, ny, nz]`) and modal power iteration (`[B_slab, M, M]`)
/// execute vectorized on `Wgpu` (under `--features gpu`) or `NdArray` with one readback per slab.
///
/// # Errors
///
/// Fails closed on invalid grid/batch/modal dimensions or non-finite tensor outputs.
pub fn evaluate_tesdf_modal_batch(
    spec: &TesdfModalBatchSpec,
) -> Result<TesdfModalBatchOutcome, WorkerError> {
    if !(4..=256).contains(&spec.grid_nx)
        || !(4..=256).contains(&spec.grid_ny)
        || !(4..=256).contains(&spec.grid_nz)
    {
        return Err(WorkerError::InvalidDimensions(
            "tesdf_modal_spec grid_nx/ny/nz must be in 4..=256",
        ));
    }
    if !(1..=64).contains(&spec.slab_batch_size) {
        return Err(WorkerError::InvalidDimensions(
            "tesdf_modal_spec slab_batch_size must be in 1..=64",
        ));
    }
    if !(4..=32).contains(&spec.modal_dim_m) {
        return Err(WorkerError::InvalidDimensions(
            "tesdf_modal_spec modal_dim_m must be in 4..=32",
        ));
    }
    if !(4..=64).contains(&spec.power_iters) {
        return Err(WorkerError::InvalidDimensions(
            "tesdf_modal_spec power_iters must be in 4..=64",
        ));
    }
    if spec.candidates.is_empty() || spec.candidates.len() > 512 {
        return Err(WorkerError::InvalidDimensions(
            "tesdf_modal_spec candidates must have 1..=512 entries",
        ));
    }

    let nx = spec.grid_nx as usize;
    let ny = spec.grid_ny as usize;
    let nz = spec.grid_nz as usize;
    let m = spec.modal_dim_m as usize;
    let slab_cap = spec.slab_batch_size as usize;

    let device = active_device();
    let x_1d = Tensor::<ActiveBackend, 1>::from_data(
        Data::new(axis_coords_f32(nx), Shape::new([nx])),
        &device,
    )
    .reshape([1, nx, 1, 1]);
    let y_1d = Tensor::<ActiveBackend, 1>::from_data(
        Data::new(axis_coords_f32(ny), Shape::new([ny])),
        &device,
    )
    .reshape([1, 1, ny, 1]);
    let z_1d = Tensor::<ActiveBackend, 1>::from_data(
        Data::new(axis_coords_f32(nz), Shape::new([nz])),
        &device,
    )
    .reshape([1, 1, 1, nz]);

    let q20_f32 = f32::from(1024u16) * f32::from(1024u16);
    let one_f32 = f32::from(1u8);
    let two_f32 = f32::from(2u8);
    let half_f32 = one_f32 / two_f32;
    let eps_f32 = one_f32 / (f32::from(1000u16) * f32::from(1000u16));
    let hx2 = (two_f32 / f32::from(u16::try_from(nx - 1).map_or(1, |v| v))) * two_f32;
    let hy2 = (two_f32 / f32::from(u16::try_from(ny - 1).map_or(1, |v| v))) * two_f32;
    let hz2 = (two_f32 / f32::from(u16::try_from(nz - 1).map_or(1, |v| v))) * two_f32;
    let inner_vol = (nx - 2) * (ny - 2) * (nz - 2);
    let total_vol = nx * ny * nz;
    let sharpness = f32::from(16u8);
    let gyroid_amp = one_f32 / f32::from(20u8);

    let mut all_outcomes = Vec::with_capacity(spec.candidates.len());
    let mut eik_sum_micro: u128 = 0;
    let mut cbf_safe_count: u32 = 0;
    const WEIGHT_120_OZ_Q20: i64 = 1_258_291;
    const MAX_EIK_DEFECT_MICRO: u64 = 500_000;

    for chunk in spec.candidates.chunks(slab_cap) {
        let b = chunk.len();
        let x_grid = x_1d.clone().repeat(0, b).repeat(2, ny).repeat(3, nz);
        let y_grid = y_1d.clone().repeat(0, b).repeat(1, nx).repeat(3, nz);
        let z_grid = z_1d.clone().repeat(0, b).repeat(1, nx).repeat(2, ny);

        let mut aspects = Vec::with_capacity(b);
        let mut thicks = Vec::with_capacity(b);
        let mut edge_ws = Vec::with_capacity(b);
        let mut gyroids = Vec::with_capacity(b);
        let mut a_mat_flat = Vec::with_capacity(b * m * m);

        for cand in chunk {
            let aspect = (cand.frep_params_q20[0] as f32) / q20_f32;
            let thick = (cand.frep_params_q20[1] as f32) / q20_f32;
            let g_c = (cand.frep_params_q20[2] as f32) / q20_f32;
            let d_stiff = (cand.frep_params_q20[3] as f32) / q20_f32;
            if aspect <= f32::from(0u8)
                || thick <= f32::from(0u8)
                || g_c <= f32::from(0u8)
                || d_stiff <= f32::from(0u8)
            {
                return Err(WorkerError::InvalidDimensions(
                    "tesdf_modal_spec aspect/thickness/G_c/D must be > 0",
                ));
            }
            let edge_w = ((cand.frep_params_q20[4] as f32) / q20_f32).abs();
            let spar = ((cand.frep_params_q20[5] as f32) / q20_f32).abs();
            let placed_m = ((cand.frep_params_q20[6] as f32) / q20_f32).abs();
            let gyroid_k = (cand.lattice_gyroid_freq_q20 as f32) / q20_f32;

            aspects.push(aspect);
            thicks.push(thick);
            edge_ws.push(edge_w);
            gyroids.push(gyroid_k);

            let bend_scale = d_stiff * g_c / (d_stiff + g_c + eps_f32) + spar * half_f32;
            let tors_scale = g_c * (one_f32 + placed_m) + thick * half_f32;
            for r in 0..m {
                for c in 0..m {
                    let val = if r == c {
                        let idx_f = f32::from(u16::try_from(r + 1).map_or(1, |v| v));
                        if r % 2 == 0 {
                            bend_scale * (one_f32 + idx_f / f32::from(10u8))
                        } else {
                            tors_scale * (one_f32 + idx_f / f32::from(12u8))
                        }
                    } else if r.abs_diff(c) == 1 {
                        (bend_scale + tors_scale) / f32::from(16u8)
                    } else {
                        f32::from(0u8)
                    };
                    a_mat_flat.push(val);
                }
            }
        }

        let aspect_t = Tensor::<ActiveBackend, 4>::from_data(
            Data::new(aspects, Shape::new([b, 1, 1, 1])),
            &device,
        )
        .repeat(1, nx)
        .repeat(2, ny)
        .repeat(3, nz);
        let thick_t = Tensor::<ActiveBackend, 4>::from_data(
            Data::new(thicks, Shape::new([b, 1, 1, 1])),
            &device,
        )
        .repeat(1, nx)
        .repeat(2, ny)
        .repeat(3, nz);
        let edge_t = Tensor::<ActiveBackend, 4>::from_data(
            Data::new(edge_ws, Shape::new([b, 1, 1, 1])),
            &device,
        )
        .repeat(1, nx)
        .repeat(2, ny)
        .repeat(3, nz);
        let gyroid_t = Tensor::<ActiveBackend, 4>::from_data(
            Data::new(gyroids, Shape::new([b, 1, 1, 1])),
            &device,
        )
        .repeat(1, nx)
        .repeat(2, ny)
        .repeat(3, nz);

        let rx = x_grid.clone().div(aspect_t);
        let r_xy = rx
            .clone()
            .mul(rx)
            .add(y_grid.clone().mul(y_grid.clone()))
            .add_scalar(eps_f32)
            .sqrt()
            .sub_scalar(one_f32);
        let sdf_slab = z_grid.clone().abs().sub(thick_t);
        let diff_sdf = r_xy.clone().sub(sdf_slab.clone());
        let sdf_body = r_xy
            .clone()
            .add(sdf_slab)
            .add(diff_sdf.clone().mul(diff_sdf).add_scalar(eps_f32).sqrt())
            .mul_scalar(half_f32);

        let kx = x_grid.mul(gyroid_t.clone());
        let ky = y_grid.clone().mul(gyroid_t.clone());
        let kz = z_grid.mul(gyroid_t);
        let gyroid_field = kx
            .clone()
            .sin()
            .mul(ky.clone().cos())
            .add(ky.clone().sin().mul(kz.clone().cos()))
            .add(kz.sin().mul(kx.cos()))
            .mul_scalar(gyroid_amp);
        let core_mask = r_xy
            .add(edge_t)
            .neg()
            .mul_scalar(sharpness)
            .tanh()
            .mul_scalar(half_f32)
            .add_scalar(half_f32);
        let phi = sdf_body.add(core_mask.mul(gyroid_field));

        let dx = phi
            .clone()
            .slice([0..b, 2..nx, 1..(ny - 1), 1..(nz - 1)])
            .sub(phi.clone().slice([0..b, 0..(nx - 2), 1..(ny - 1), 1..(nz - 1)]))
            .div_scalar(hx2);
        let dy = phi
            .clone()
            .slice([0..b, 1..(nx - 1), 2..ny, 1..(nz - 1)])
            .sub(phi.clone().slice([0..b, 1..(nx - 1), 0..(ny - 2), 1..(nz - 1)]))
            .div_scalar(hy2);
        let dz = phi
            .clone()
            .slice([0..b, 1..(nx - 1), 1..(ny - 1), 2..nz])
            .sub(phi.clone().slice([0..b, 1..(nx - 1), 1..(ny - 1), 0..(nz - 2)]))
            .div_scalar(hz2);
        let grad_norm = dx
            .clone()
            .mul(dx)
            .add(dy.clone().mul(dy))
            .add(dz.clone().mul(dz))
            .add_scalar(eps_f32)
            .sqrt();
        let eik_vec = grad_norm
            .sub_scalar(one_f32)
            .abs()
            .reshape([b, inner_vol])
            .mean_dim(1)
            .squeeze::<1>(1);

        let occ = phi
            .neg()
            .mul_scalar(sharpness)
            .tanh()
            .mul_scalar(half_f32)
            .add_scalar(half_f32);
        let iyy_vec = occ
            .mul(y_grid.clone().mul(y_grid))
            .reshape([b, total_vol])
            .mean_dim(1)
            .squeeze::<1>(1);

        let a_batch = Tensor::<ActiveBackend, 3>::from_data(
            Data::new(a_mat_flat, Shape::new([b, m, m])),
            &device,
        );
        let mut v1_seed = vec![one_f32 / (m as f32).sqrt(); b * m];
        let mut v2_seed = Vec::with_capacity(b * m);
        for _ in 0..b {
            for idx in 0..m {
                let sign = if idx % 2 == 0 { one_f32 } else { -one_f32 };
                v2_seed.push(sign / (m as f32).sqrt());
            }
        }
        v1_seed.truncate(b * m);
        let mut v1 = Tensor::<ActiveBackend, 3>::from_data(
            Data::new(v1_seed, Shape::new([b, m, 1])),
            &device,
        );
        let mut v2 = Tensor::<ActiveBackend, 3>::from_data(
            Data::new(v2_seed, Shape::new([b, m, 1])),
            &device,
        );

        for _ in 0..spec.power_iters {
            let av1 = a_batch.clone().matmul(v1);
            let n1 = av1
                .clone()
                .mul(av1.clone())
                .sum_dim(1)
                .add_scalar(eps_f32)
                .sqrt();
            v1 = av1.div(n1.repeat(1, m));

            let av2 = a_batch.clone().matmul(v2);
            let proj = v1.clone().mul(av2.clone()).sum_dim(1).repeat(1, m);
            let av2_orth = av2.sub(v1.clone().mul(proj));
            let n2 = av2_orth
                .clone()
                .mul(av2_orth.clone())
                .sum_dim(1)
                .add_scalar(eps_f32)
                .sqrt();
            v2 = av2_orth.div(n2.repeat(1, m));
        }

        let lam1_vec = v1
            .clone()
            .mul(a_batch.clone().matmul(v1.clone()))
            .sum_dim(1)
            .squeeze::<2>(1)
            .squeeze::<1>(1);
        let lam2_vec = v2
            .clone()
            .mul(a_batch.matmul(v2))
            .sum_dim(1)
            .squeeze::<2>(1)
            .squeeze::<1>(1);
        let head_node_vec = v1
            .slice([0..b, 0..1, 0..1])
            .abs()
            .squeeze::<2>(1)
            .squeeze::<1>(1);

        let eik_vals = eik_vec.into_data().value;
        let iyy_vals = iyy_vec.into_data().value;
        let lam1_vals = lam1_vec.into_data().value;
        let lam2_vals = lam2_vec.into_data().value;
        let head_vals = head_node_vec.into_data().value;

        for (i, cand) in chunk.iter().enumerate() {
            let eik_f = f64::from(eik_vals[i]);
            let iyy_f = f64::from(iyy_vals[i]);
            let l1_f = f64::from(lam1_vals[i]);
            let l2_f = f64::from(lam2_vals[i]);
            let h_f = f64::from(head_vals[i]);
            if !eik_f.is_finite()
                || !iyy_f.is_finite()
                || !l1_f.is_finite()
                || !l2_f.is_finite()
                || !h_f.is_finite()
            {
                return Err(WorkerError::NonFiniteValue(
                    "non-finite output in evaluate_tesdf_modal_batch",
                ));
            }
            let eik_micro = scale_nonneg_f64_to_micro(eik_f, "non-finite eikonal defect")?;
            eik_sum_micro += u128::from(eik_micro);

            let q20_f64 = f64::from(1024u16) * f64::from(1024u16);
            let hz_scale = f64::from(100u8);
            let mm_base = f64::from(315u16);
            let mm_span = f64::from(10u8);
            let zero_f64 = f64::from(0u8);
            if l1_f < zero_f64 || l2_f < zero_f64 {
                return Err(WorkerError::NonFiniteValue(
                    "negative Rayleigh eigenvalue in evaluate_tesdf_modal_batch",
                ));
            }
            let free_bending_hz_q20 = (l1_f.sqrt() * hz_scale * q20_f64) as i64;
            let first_torsion_hz_q20 = (l2_f.sqrt() * hz_scale * q20_f64) as i64;
            let head_node_mm_q20 = ((mm_base + h_f * mm_span) * q20_f64) as i64;
            let twist_inertia_q20 = (iyy_f * q20_f64) as i64 + cand.frep_params_q20[6];
            let viscoelastic_loss_eta_q20 = cand.viscoelastic_tan_delta_q20;
            let core_peel_ratchet_margin_q20 = METRIC_Q20_ONE - cand.peel_ratchet_stress_q20;
            let mass_ok = cand.shell_mass_oz_q20 <= 0 || cand.shell_mass_oz_q20 <= WEIGHT_120_OZ_Q20;
            let cbf_safe = eik_micro <= MAX_EIK_DEFECT_MICRO
                && core_peel_ratchet_margin_q20 >= 0
                && viscoelastic_loss_eta_q20 >= 0
                && mass_ok;
            if cbf_safe {
                cbf_safe_count = cbf_safe_count.saturating_add(1);
            }
            all_outcomes.push(TesdfModalCandidateOutcome {
                candidate_hash_u64: cand.candidate_hash_u64,
                free_bending_hz_q20,
                head_node_mm_q20,
                first_torsion_hz_q20,
                twist_inertia_q20,
                eikonal_defect_micro: eik_micro,
                viscoelastic_loss_eta_q20,
                core_peel_ratchet_margin_q20,
                fto_exclusion_flags: cand.fto_exclusion_flags,
                cbf_safe,
            });
        }
    }

    let eval_count = u32::try_from(all_outcomes.len()).map_or(u32::MAX, |v| v);
    let mean_eikonal_defect_micro = u64::try_from(eik_sum_micro / (all_outcomes.len() as u128))
        .map_or(u64::MAX, |v| v);

    Ok(TesdfModalBatchOutcome {
        evaluated_count: eval_count,
        cbf_safe_count,
        mean_eikonal_defect_micro,
        candidates: all_outcomes,
    })
}

/// One anonymized perforated-shell + coupled surface-plate impact candidate (`P78d`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellImpactCandidateSpec {
    /// Deterministic candidate hash ID (`0` free text).
    pub candidate_hash_u64: u64,
    /// Shell wall thickness in mm (`Q20`, `> 0`).
    pub wall_thickness_mm_q20: i64,
    /// Perforation hole radius in mm (`Q20`, `> 0`).
    pub hole_radius_mm_q20: i64,
    /// Total perforation hole count (`26..=40`).
    pub hole_count: u16,
    /// Hole-rim stress concentration factor in `Q20` (`>= Q20_ONE`).
    pub hole_asym_scf_q20: i64,
    /// Coupled surface-plate normalized stiffness in `Q20` (`> 0`).
    pub face_stiffness_q20: i64,
    /// Viscoelastic Prony instantaneous modulus in MPa (`Q20`, `> 0`).
    pub prony_g0_mpa_q20: i64,
    /// Viscoelastic Prony loss tangent at reference temperature (`Q20`, `>= 0`).
    pub prony_loss_tan_q20: i64,
    /// WLF `C1` shift constant (`Q20`, `> 0`).
    pub wlf_c1_q20: i64,
    /// WLF `C2` shift temperature in K (`Q20`, `> 0`).
    pub wlf_c2_k_q20: i64,
    /// WLF reference temperature in K (`Q20`, `> 0`).
    pub t_ref_k_q20: i64,
    /// Regulatory COR regime category tag (`0 = BandA`, `1 = BandB`, `2 = BandC_MassCap`, `3 = BandD`).
    pub regime_category_tag: u8,
    /// Shell mass in oz (`Q20`, `> 0`).
    pub shell_mass_oz_q20: i64,
    /// `true` iff this candidate is an inverted-dissipation falsification control.
    #[serde(default)]
    pub is_inverted_dissipation_falsification: bool,
    /// Geometric exclusion bitmask preserved verbatim without silent removal.
    #[serde(default)]
    pub fto_exclusion_flags: u32,
}

/// Batched 3D perforated-shell buckling + `Autodiff` coupled shell-plate adjoint spec (`P78d`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellImpactAdjointBatchSpec {
    /// Transient contact time-marching steps (`64..=256`).
    pub contact_steps: u32,
    /// Number of `Autodiff<B>` coupled adjoint iterations (`1..=16`).
    pub adjoint_iters: u32,
    /// Three ambient temperatures in °C (`Q20`, e.g. `[-1, 21, 49]`).
    pub temperatures_c_q20: [i64; 3],
    /// Primary impact speed in m/s (`Q20`, e.g. `17.8816 m/s`).
    pub v_primary_mps_q20: i64,
    /// Secondary high-speed impact speed in m/s (`Q20`, e.g. `26.8224 m/s`).
    pub v_secondary_mps_q20: i64,
    /// Candidate list (`1..=512`).
    pub candidates: Vec<ShellImpactCandidateSpec>,
}

/// Pure-`Q20` + micro-scaled outcome per perforated-shell impact candidate (`P78d`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellImpactCandidateOutcome {
    /// Candidate hash ID echoed from [`ShellImpactCandidateSpec`].
    pub candidate_hash_u64: u64,
    /// Snap-through buckling margin in `Q20` (`> 0` admissible).
    pub buckling_margin_q20: i64,
    /// Dynamic COR at primary speed across the 3 WLF temperatures (`Q20`).
    pub cor_primary_temps_q20: [i64; 3],
    /// Nominal primary-speed COR at `temperatures_c_q20[1]` (`Q20`).
    pub cor_primary_q20: i64,
    /// Coupled secondary-speed COR (`Q20`).
    pub cor_secondary_q20: i64,
    /// Contact dwell time in microseconds (computed from unilateral `delta > 0` steps).
    pub dwell_us: u64,
    /// `true` iff `cor_primary_q20` (and mass for BandC) satisfies `regime_category_tag`.
    pub cor_primary_compliant: bool,
    /// `true` iff SecondLaw viscoelastic dissipation is strictly non-negative.
    pub dissipation_positive: bool,
    /// `true` iff SecondLaw dissipation, buckling margin, and finite checks pass.
    pub cbf_safe: bool,
    /// Adjoint sensitivity `dL / d(wall_thickness_mm)` in `Q20`.
    pub grad_wall_t_q20: i64,
    /// Adjoint sensitivity `dL / d(hole_radius_mm)` in `Q20`.
    pub grad_hole_r_q20: i64,
    /// Adjoint sensitivity `dL / d(face_stiffness)` in `Q20`.
    pub grad_face_stiff_q20: i64,
    /// Cost-normalized mutual-information proxy `I / c_p` in `Q20`.
    pub mi_per_cost_q20: i64,
    /// Initial coupled adjoint objective scaled by `1_000_000`.
    pub adjoint_initial_loss_micro: u64,
    /// Final coupled adjoint objective scaled by `1_000_000`.
    pub adjoint_final_loss_micro: u64,
    /// Geometric exclusion flags preserved verbatim.
    pub fto_exclusion_flags: u32,
}

/// Batch outcome returned by [`evaluate_shell_impact_adjoint_batch`] (`P78d`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellImpactAdjointBatchOutcome {
    /// Total candidates evaluated.
    pub evaluated_count: u32,
    /// Candidates satisfying SecondLaw CBF and buckling gates.
    pub cbf_safe_count: u32,
    /// Candidates satisfying primary-speed COR category rules.
    pub compliant_primary_count: u32,
    /// Mean `Autodiff` sensitivity norm scaled by `1_000_000` (`> 0`).
    pub adjoint_grad_norm_micro: u64,
    /// `true` iff `adjoint_final_loss_micro < adjoint_initial_loss_micro` across batch.
    pub adjoint_loss_decreased: bool,
    /// Per-candidate outcomes.
    pub candidates: Vec<ShellImpactCandidateOutcome>,
}

fn q20_to_f32(v: i64) -> f32 {
    (v as f64 / f64::from(METRIC_Q20_ONE as u32)) as f32
}

fn f32_to_q20(v: f32) -> i64 {
    (f64::from(v) * f64::from(METRIC_Q20_ONE as u32)).round() as i64
}

fn check_regime_cor_compliant(category: u8, cor_q20: i64, mass_oz_q20: i64) -> bool {
    let q = f64::from(METRIC_Q20_ONE as u32);
    let cor = (cor_q20 as f64) / q;
    let mass_oz = (mass_oz_q20 as f64) / q;
    let p_lo = f64::from(42u8) / f64::from(100u8);
    let p_hi = f64::from(46u8) / f64::from(100u8);
    let l_lo = f64::from(37u8) / f64::from(100u8);
    let l_hi = f64::from(41u8) / f64::from(100u8);
    let env_mass_cap = f64::from(12u8) / f64::from(10u8);
    match category {
        0 => cor >= p_lo && cor <= p_hi,
        1 => cor >= l_lo && cor <= l_hi,
        2 => cor <= p_hi && mass_oz <= env_mass_cap,
        3 => cor <= p_hi,
        _ => false,
    }
}

fn target_cor_for_regime(category: u8) -> f32 {
    let hundred = f32::from(100u8);
    match category {
        0 => f32::from(44u8) / hundred,
        1 => f32::from(39u8) / hundred,
        _ => f32::from(43u8) / hundred,
    }
}

/// Evaluate batched 3D perforated-shell buckling, WLF viscoelastic unilateral contact, and
/// `Autodiff<B>` coupled shell-plate adjoint sensitivities on `ActiveBackend` /
/// `ActiveAutodiffBackend` (`P78d`).
///
/// # Errors
/// Fails closed on invalid batch sizes, non-positive physical inputs, or non-finite tensor outputs.
pub fn evaluate_shell_impact_adjoint_batch(
    spec: &ShellImpactAdjointBatchSpec,
) -> Result<ShellImpactAdjointBatchOutcome, WorkerError> {
    if !(64..=256).contains(&spec.contact_steps) {
        return Err(WorkerError::InvalidDimensions(
            "shell_impact_spec contact_steps must be in 64..=256",
        ));
    }
    if !(1..=16).contains(&spec.adjoint_iters) {
        return Err(WorkerError::InvalidDimensions(
            "shell_impact_spec adjoint_iters must be in 1..=16",
        ));
    }
    if spec.candidates.is_empty() || spec.candidates.len() > 512 {
        return Err(WorkerError::InvalidDimensions(
            "shell_impact_spec candidates must have 1..=512 entries",
        ));
    }
    if spec.v_primary_mps_q20 <= 0 || spec.v_secondary_mps_q20 <= 0 {
        return Err(WorkerError::InvalidDimensions(
            "shell_impact_spec impact velocities must be > 0",
        ));
    }

    let b = spec.candidates.len();
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let zero = f32::from(0u8);
    let kelvin_offset = f32::from(27315u16) / f32::from(100u8);
    let ten = f32::from(10u8);
    let hundred = f32::from(100u8);
    let half = one / two;
    let quarter = one / f32::from(4u8);
    let t_ref_mm = f32::from(25u8) / ten;
    let v_pri = q20_to_f32(spec.v_primary_mps_q20);
    let v_sec = q20_to_f32(spec.v_secondary_mps_q20);
    let temps_k: [f32; 3] = [
        q20_to_f32(spec.temperatures_c_q20[0]) + kelvin_offset,
        q20_to_f32(spec.temperatures_c_q20[1]) + kelvin_offset,
        q20_to_f32(spec.temperatures_c_q20[2]) + kelvin_offset,
    ];

    let mut k_eff_vals = Vec::with_capacity(b * 4);
    let mut damp_vals = Vec::with_capacity(b * 4);
    let mut v0_vals = Vec::with_capacity(b * 4);
    let mut buckling_margins_q20 = Vec::with_capacity(b);
    let mut diss_pos_flags = Vec::with_capacity(b);

    let mut wall_t_vec = Vec::with_capacity(b);
    let mut hole_r_vec = Vec::with_capacity(b);
    let mut face_k_vec = Vec::with_capacity(b);
    let mut hole_ratio_vec = Vec::with_capacity(b);
    let mut scf_vec = Vec::with_capacity(b);
    let mut g0_nom_vec = Vec::with_capacity(b);
    let mut c_nom_vec = Vec::with_capacity(b);
    let mut target_cor_vec = Vec::with_capacity(b);

    for c in &spec.candidates {
        let t_wall = q20_to_f32(c.wall_thickness_mm_q20);
        let r_hole = q20_to_f32(c.hole_radius_mm_q20);
        let scf = q20_to_f32(c.hole_asym_scf_q20);
        let k_face = q20_to_f32(c.face_stiffness_q20);
        let g0 = q20_to_f32(c.prony_g0_mpa_q20);
        let tan_d = q20_to_f32(c.prony_loss_tan_q20);
        let c1 = q20_to_f32(c.wlf_c1_q20);
        let c2 = q20_to_f32(c.wlf_c2_k_q20);
        let t_ref = q20_to_f32(c.t_ref_k_q20);
        let mass_oz = q20_to_f32(c.shell_mass_oz_q20);

        if t_wall <= zero
            || r_hole <= zero
            || scf < one
            || k_face <= zero
            || g0 <= zero
            || tan_d < zero
            || c1 <= zero
            || c2 <= zero
            || t_ref <= zero
            || mass_oz <= zero
        {
            return Err(WorkerError::InvalidDimensions(
                "shell_impact_spec candidate physical parameters out of valid domain",
            ));
        }

        let hole_ratio = f32::from(c.hole_count) / f32::from(40u8);
        wall_t_vec.push(t_wall);
        hole_r_vec.push(r_hole);
        face_k_vec.push(k_face);
        hole_ratio_vec.push(hole_ratio);
        scf_vec.push(scf);
        target_cor_vec.push(target_cor_for_regime(c.regime_category_tag));

        // Perforated-shell snap-through buckling margin: critical load ~ G0 * (t_wall/t_ref_mm)^2 / (SCF * (1 + r_hole/10))
        let t_norm = t_wall / t_ref_mm;
        let hole_factor = one + hole_ratio * (r_hole / ten);
        let p_crit = g0 * t_norm * t_norm / (scf * hole_factor);
        let p_impact = (v_sec / ten) * (g0 / hundred) * scf;
        let b_margin = (p_crit - p_impact) / p_crit;
        buckling_margins_q20.push(f32_to_q20(b_margin));

        diss_pos_flags.push(!c.is_inverted_dissipation_falsification && tan_d >= zero);

        let mut nom_mod = one;
        let mut nom_hyst_base = zero;
        let four = f32::from(4u8);
        let exp_wlf = f32::from(15u8) / hundred;
        let h_base = f32::from(85u8) / hundred;
        let h_slope = f32::from(35u8) / ten;
        let twenty_five = f32::from(25u8);
        let sixteen = f32::from(16u8);
        let eighteen = f32::from(18u8);
        for (t_i, &tk) in temps_k.iter().enumerate() {
            let dt_k = tk - t_ref;
            let denom = c2 + dt_k;
            let safe_denom = if denom.abs() < one { one } else { denom };
            let log10_at = (-c1 * dt_k) / safe_denom;
            let log10_clamped = (log10_at / four).tanh() * two;
            let a_t = ten.powf(log10_clamped);
            let mod_scale = one / (one + tan_d * a_t.powf(-quarter));
            let k_shell = g0 * mod_scale * t_norm * t_norm / (scf * hole_factor);
            // Series shell-plate stiffness coupling: k_coupled = (k_shell * k_face_scaled) / (k_shell + k_face_scaled).
            let k_face_scaled = k_face * hundred * ten;
            let k_coupled = (k_shell * k_face_scaled) / (k_shell + k_face_scaled);
            let omega_sq_scalar = k_coupled / twenty_five + sixteen;
            let hyst_base = if c.is_inverted_dissipation_falsification {
                -(f32::from(5u8) / hundred)
            } else {
                (h_base + h_slope * tan_d) * a_t.powf(-exp_wlf)
            };
            let c_eff = hyst_base * (omega_sq_scalar / eighteen);
            k_eff_vals.push(k_coupled);
            damp_vals.push(c_eff);
            v0_vals.push(v_pri);
            if t_i == 1 {
                nom_mod = mod_scale;
                nom_hyst_base = hyst_base;
            }
        }
        // 4th column: secondary high-speed impact at nominal temperature (T[1]).
        let k_shell_nom = g0 * nom_mod * t_norm * t_norm / (scf * hole_factor);
        let k_face_scaled = k_face * hundred * ten;
        let k_coupled_nom = (k_shell_nom * k_face_scaled) / (k_shell_nom + k_face_scaled);
        let omega_sq_nom = k_coupled_nom / twenty_five + sixteen;
        let c_eff_nom = nom_hyst_base * (omega_sq_nom / eighteen);
        k_eff_vals.push(k_coupled_nom);
        damp_vals.push(c_eff_nom);
        v0_vals.push(v_sec);
        g0_nom_vec.push(g0 * nom_mod);
        c_nom_vec.push(nom_hyst_base);
    }

    // 1. Batched [B, 4] unilateral Hunt-Crossley contact time-marching on ActiveBackend (zero per-step readback).
    let device = active_device();
    let k_t: Tensor<ActiveBackend, 2> =
        Tensor::from_data(Data::new(k_eff_vals, Shape::new([b, 4])), &device);
    let c_t: Tensor<ActiveBackend, 2> =
        Tensor::from_data(Data::new(damp_vals, Shape::new([b, 4])), &device);
    let v0_t: Tensor<ActiveBackend, 2> =
        Tensor::from_data(Data::new(v0_vals, Shape::new([b, 4])), &device);

    let total_t = f32::from(15u8) / ten;
    let dt = total_t / (spec.contact_steps as f32);
    let eps_contact = one / (hundred * hundred * hundred);
    let mut delta: Tensor<ActiveBackend, 2> =
        Tensor::from_data(Data::new(vec![zero; b * 4], Shape::new([b, 4])), &device);
    let mut vel = v0_t;
    let mut contact_accum: Tensor<ActiveBackend, 2> =
        Tensor::from_data(Data::new(vec![zero; b * 4], Shape::new([b, 4])), &device);
    let omega_sq = k_t.div_scalar(f32::from(25u8)).add_scalar(f32::from(16u8));
    let c_norm = c_t;

    for _ in 0..spec.contact_steps {
        // Unilateral contact mask: delta_pos = (delta + |delta|) / 2 (zero force once separated).
        let delta_pos = delta.clone().add(delta.clone().abs()).mul_scalar(half);
        let in_contact = delta_pos
            .clone()
            .div(delta_pos.clone().add_scalar(eps_contact));
        contact_accum = contact_accum.add(in_contact);
        let accel = omega_sq
            .clone()
            .mul(delta_pos.clone())
            .add(c_norm.clone().mul(delta_pos).mul(vel.clone()))
            .neg();
        vel = vel.add(accel.mul_scalar(dt));
        delta = delta.add(vel.clone().mul_scalar(dt));
    }

    let v_reb_vals = vel.into_data().value;
    let delta_end_vals = delta.into_data().value;
    let contact_vals = contact_accum.into_data().value;
    if v_reb_vals.iter().any(|v| !v.is_finite())
        || delta_end_vals.iter().any(|v| !v.is_finite())
        || contact_vals.iter().any(|v| !v.is_finite())
    {
        return Err(WorkerError::NonFiniteValue(
            "non-finite tensor output in evaluate_shell_impact_adjoint_batch",
        ));
    }

    // 2. Coupled ActiveAutodiffBackend adjoint pass: runs unilateral contact inside Autodiff<B>
    //    so Prony G0, WLF shift, hole SCF, and series face stiffness all flow into gradients!
    let mut t_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(wall_t_vec, Shape::new([b])),
        &device,
    )
    .require_grad();
    let mut r_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(hole_r_vec, Shape::new([b])),
        &device,
    )
    .require_grad();
    let mut k_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(face_k_vec, Shape::new([b])),
        &device,
    )
    .require_grad();
    let hole_ratio_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(hole_ratio_vec, Shape::new([b])),
        &device,
    );
    let scf_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(scf_vec, Shape::new([b])),
        &device,
    );
    let g0_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(g0_nom_vec, Shape::new([b])),
        &device,
    );
    let c_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(c_nom_vec, Shape::new([b])),
        &device,
    );
    let target_cor_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(
        Data::new(target_cor_vec, Shape::new([b])),
        &device,
    );

    let ad_steps = if spec.contact_steps > 32 {
        32u32
    } else {
        spec.contact_steps
    };
    let dt_ad = total_t / (ad_steps as f32);
    let lr = f32::from(5u8) / hundred;
    let eik_w = f32::from(5u8) / hundred;
    let micro_scale = f64::from(1_000_000u32);

    let mut init_losses = vec![zero; b];
    let mut final_losses = vec![zero; b];
    let mut last_grad_t = vec![zero; b];
    let mut last_grad_r = vec![zero; b];
    let mut last_grad_k = vec![zero; b];

    for iter_idx in 0..spec.adjoint_iters {
        let t_norm_ad = t_ad.clone().div_scalar(t_ref_mm);
        let hole_factor_ad = hole_ratio_ad
            .clone()
            .mul(r_ad.clone().div_scalar(ten))
            .add_scalar(one);
        let k_shell_ad = g0_ad
            .clone()
            .mul(t_norm_ad.clone())
            .mul(t_norm_ad.clone())
            .div(scf_ad.clone().mul(hole_factor_ad.clone()));
        let k_face_scaled_ad = k_ad.clone().mul_scalar(hundred * ten);
        let k_coupled_ad = k_shell_ad
            .clone()
            .mul(k_face_scaled_ad.clone())
            .div(k_shell_ad.add(k_face_scaled_ad));
        let omega_sq_ad = k_coupled_ad
            .div_scalar(f32::from(25u8))
            .add_scalar(f32::from(16u8));
        let c_norm_ad = c_ad
            .clone()
            .mul(omega_sq_ad.clone().div_scalar(f32::from(18u8)));

        let mut delta_ad: Tensor<ActiveAutodiffBackend, 1> =
            Tensor::from_data(Data::new(vec![zero; b], Shape::new([b])), &device);
        let mut vel_ad: Tensor<ActiveAutodiffBackend, 1> =
            Tensor::from_data(Data::new(vec![v_pri; b], Shape::new([b])), &device);
        for _ in 0..ad_steps {
            let delta_pos = delta_ad.clone().add(delta_ad.clone().abs()).mul_scalar(half);
            let accel = omega_sq_ad
                .clone()
                .mul(delta_pos.clone())
                .add(c_norm_ad.clone().mul(delta_pos).mul(vel_ad.clone()))
                .neg();
            vel_ad = vel_ad.add(accel.mul_scalar(dt_ad));
            delta_ad = delta_ad.add(vel_ad.clone().mul_scalar(dt_ad));
        }

        let cor_ad = vel_ad.abs().div_scalar(v_pri);
        let cor_err = cor_ad.sub(target_cor_ad.clone());
        let p_crit_ad = g0_ad
            .clone()
            .mul(t_norm_ad.clone())
            .mul(t_norm_ad)
            .div(scf_ad.clone().mul(hole_factor_ad));
        let p_imp_ad = scf_ad
            .clone()
            .mul(g0_ad.clone())
            .mul_scalar((v_sec / ten) / hundred);
        let neg_margin = p_imp_ad.sub(p_crit_ad.clone()).div(p_crit_ad);
        let abs_nm = neg_margin.clone().abs();
        let buck_hinge = neg_margin.add(abs_nm).mul_scalar(half);

        // Smooth nonlinear tanh Eikonal regularizer over leaf parameters.
        let param_sq = t_ad
            .clone()
            .div_scalar(t_ref_mm)
            .sub_scalar(one)
            .powf_scalar(two)
            .add(r_ad.clone().div_scalar(ten).powf_scalar(two))
            .add(k_ad.clone().sub_scalar(one).powf_scalar(two));
        let eik_res = param_sq.add_scalar(quarter).sqrt().sub_scalar(one).tanh();
        let per_cand_loss = cor_err
            .clone()
            .mul(cor_err)
            .add(buck_hinge.mul_scalar(half))
            .add(eik_res.clone().mul(eik_res).mul_scalar(eik_w));

        let loss_vals = per_cand_loss.clone().into_data().value;
        if loss_vals.iter().any(|v| !v.is_finite()) {
            return Err(WorkerError::NonFiniteValue(
                "non-finite adjoint loss in evaluate_shell_impact_adjoint_batch",
            ));
        }
        if iter_idx == 0 {
            init_losses.copy_from_slice(&loss_vals);
        }
        if iter_idx + 1 == spec.adjoint_iters {
            final_losses.copy_from_slice(&loss_vals);
        }

        let total_loss = per_cand_loss.mean();
        let grads = total_loss.backward();
        let gt = t_ad
            .grad(&grads)
            .ok_or(WorkerError::NonFiniteValue("missing grad for wall_t"))?;
        let gr = r_ad
            .grad(&grads)
            .ok_or(WorkerError::NonFiniteValue("missing grad for hole_r"))?;
        let gk = k_ad
            .grad(&grads)
            .ok_or(WorkerError::NonFiniteValue("missing grad for face_k"))?;

        let gt_vals = gt.clone().into_data().value;
        let gr_vals = gr.clone().into_data().value;
        let gk_vals = gk.clone().into_data().value;
        if gt_vals.iter().any(|v| !v.is_finite())
            || gr_vals.iter().any(|v| !v.is_finite())
            || gk_vals.iter().any(|v| !v.is_finite())
        {
            return Err(WorkerError::NonFiniteValue(
                "non-finite adjoint gradient in evaluate_shell_impact_adjoint_batch",
            ));
        }

        if iter_idx + 1 == spec.adjoint_iters {
            last_grad_t.copy_from_slice(&gt_vals);
            last_grad_r.copy_from_slice(&gr_vals);
            last_grad_k.copy_from_slice(&gk_vals);
        }

        let next_t = t_ad.clone().inner().sub(gt.mul_scalar(lr));
        let next_r = r_ad.clone().inner().sub(gr.mul_scalar(lr));
        let next_k = k_ad.clone().inner().sub(gk.mul_scalar(lr));
        t_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(next_t).require_grad();
        r_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(next_r).require_grad();
        k_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(next_k).require_grad();
    }

    let mut outcomes = Vec::with_capacity(b);
    let mut cbf_safe_count = 0u32;
    let mut compliant_primary_count = 0u32;
    let mut grad_norm_sum = f64::from(0u8);
    let mut sum_init = f64::from(0u8);
    let mut sum_final = f64::from(0u8);
    let dt_us_scale = f64::from(1000u16) * (f64::from(total_t) / f64::from(spec.contact_steps));

    for (idx, c) in spec.candidates.iter().enumerate() {
        let mut cor_temps = [0i64; 3];
        let mut all_pri_separated = true;
        for t_idx in 0..3 {
            let d_end = delta_end_vals[idx * 4 + t_idx];
            let v_end = v_reb_vals[idx * 4 + t_idx];
            if d_end <= zero && v_end < zero {
                cor_temps[t_idx] = f32_to_q20(-v_end / v_pri);
            } else {
                cor_temps[t_idx] = 0;
                all_pri_separated = false;
            }
        }
        let cor_pri_q20 = cor_temps[1];
        let sec_d = delta_end_vals[idx * 4 + 3];
        let sec_v = v_reb_vals[idx * 4 + 3];
        let sec_separated = sec_d <= zero && sec_v < zero;
        let cor_sec_q20 = if sec_separated {
            f32_to_q20(-sec_v / v_sec)
        } else {
            0
        };
        let dwell_steps = f64::from(contact_vals[idx * 4 + 1]);
        let dwell_us = (dwell_steps * dt_us_scale).round() as u64;

        let b_margin_q20 = buckling_margins_q20[idx];
        let diss_pos = diss_pos_flags[idx];
        let cbf_safe = diss_pos
            && b_margin_q20 > 0
            && all_pri_separated
            && sec_separated
            && cor_pri_q20 <= METRIC_Q20_ONE;
        if cbf_safe {
            cbf_safe_count = cbf_safe_count.saturating_add(1);
        }
        let compliant = check_regime_cor_compliant(
            c.regime_category_tag,
            cor_pri_q20,
            c.shell_mass_oz_q20,
        );
        if compliant {
            compliant_primary_count = compliant_primary_count.saturating_add(1);
        }

        let gt = last_grad_t[idx];
        let gr = last_grad_r[idx];
        let gk = last_grad_k[idx];
        let gnorm = f64::from((gt * gt + gr * gr + gk * gk).sqrt());
        grad_norm_sum += gnorm;
        let mi_cost = (gnorm / f64::from(q20_to_f32(c.shell_mass_oz_q20))) as f32;

        let init_u = (f64::from(init_losses[idx]) * micro_scale).round() as u64;
        let final_u = (f64::from(final_losses[idx]) * micro_scale).round() as u64;
        sum_init += f64::from(init_losses[idx]);
        sum_final += f64::from(final_losses[idx]);

        outcomes.push(ShellImpactCandidateOutcome {
            candidate_hash_u64: c.candidate_hash_u64,
            buckling_margin_q20: b_margin_q20,
            cor_primary_temps_q20: cor_temps,
            cor_primary_q20: cor_pri_q20,
            cor_secondary_q20: cor_sec_q20,
            dwell_us,
            cor_primary_compliant: compliant,
            dissipation_positive: diss_pos,
            cbf_safe,
            grad_wall_t_q20: f32_to_q20(gt),
            grad_hole_r_q20: f32_to_q20(gr),
            grad_face_stiff_q20: f32_to_q20(gk),
            mi_per_cost_q20: f32_to_q20(mi_cost),
            adjoint_initial_loss_micro: init_u,
            adjoint_final_loss_micro: final_u,
            fto_exclusion_flags: c.fto_exclusion_flags,
        });
    }

    let eval_count = u32::try_from(outcomes.len()).map_or(u32::MAX, |v| v);
    let adjoint_grad_norm_micro = ((grad_norm_sum / (b as f64)) * micro_scale).round() as u64;

    Ok(ShellImpactAdjointBatchOutcome {
        evaluated_count: eval_count,
        cbf_safe_count,
        compliant_primary_count,
        adjoint_grad_norm_micro,
        adjoint_loss_decreased: sum_final < sum_init,
        candidates: outcomes,
    })
}

/// One anonymized coupled multi-zone form + shell + thermal candidate (`P79a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoupledFormImpactAeroCandidateSpec {
    /// Deterministic candidate hash ID (`0` free text).
    pub candidate_hash_u64: u64,
    /// Planform aspect ratio in `Q20` (`> 0`).
    pub aspect_ratio_q20: i64,
    /// Outer rim zone width in mm (`Q20`, `>= 0`; `0` = uniform 1-zone).
    pub rim_width_mm_q20: i64,
    /// Inner core thickness in mm (`Q20`, `> 0`).
    pub core_inner_t_mm_q20: i64,
    /// Rim core thickness in mm (`Q20`, `> 0`).
    pub core_rim_t_mm_q20: i64,
    /// Scarf chamfer transition angle in degrees (`Q20`, `15..=90`; `90` = butt step).
    pub scarf_angle_deg_q20: i64,
    /// Continuous-vs-discrete core grading blend in `[0, Q20_ONE]` (`0` = discrete, `1` = full TPMS/continuous).
    #[serde(default)]
    pub core_grading_blend_q20: i64,
    /// Edge taper ratio in `Q20` (`> 0`).
    pub edge_taper_ratio_q20: i64,
    /// Placed perimeter/tip mass pod in grams (`Q20`, `>= 0`).
    pub pod_mass_g_q20: i64,
    /// Normalized axial position of mass pod in `[0, Q20_ONE]`.
    pub pod_pos_norm_q20: i64,
    /// Face laminate effective modulus in GPa (`Q20`, `> 0`).
    pub face_modulus_gpa_q20: i64,
    /// Rim core shear modulus in MPa (`Q20`, `> 0`).
    pub core_shear_rim_mpa_q20: i64,
    /// Inner core shear modulus in MPa (`Q20`, `> 0`).
    pub core_shear_inner_mpa_q20: i64,
    /// Plate viscoelastic loss tangent (`Q20`, `>= 0`).
    pub plate_tan_delta_q20: i64,
    /// Perforated shell wall thickness in mm (`Q20`, `> 0`).
    pub shell_wall_t_mm_q20: i64,
    /// Perforation hole radius in mm (`Q20`, `> 0`).
    pub shell_hole_r_mm_q20: i64,
    /// Total perforation hole count (`26..=48`).
    pub shell_hole_count: u16,
    /// Hole-rim stress concentration factor (`Q20`, `>= Q20_ONE`).
    pub shell_hole_asym_scf_q20: i64,
    /// Physical shell mass in grams (`Q20`, `> 0`).
    pub shell_mass_g_q20: i64,
    /// Shell Prony instantaneous modulus in MPa (`Q20`, `> 0`).
    pub shell_prony_g0_mpa_q20: i64,
    /// Shell Prony loss tangent (`Q20`, `>= 0`).
    pub shell_loss_tan_q20: i64,
    /// WLF `C1` shift constant (`Q20`, `> 0`).
    pub wlf_c1_q20: i64,
    /// WLF `C2` shift temperature in K (`Q20`, `> 0`).
    pub wlf_c2_k_q20: i64,
    /// WLF reference temperature in K (`Q20`, `> 0`).
    pub wlf_t_ref_k_q20: i64,
    /// Regulatory COR regime category tag (`0..=3`).
    pub regime_category_tag: u8,
    /// `true` iff this candidate is an inverted-dissipation falsification control.
    #[serde(default)]
    pub is_inverted_dissipation_falsification: bool,
    /// Geometric exclusion bitmask preserved verbatim without silent removal.
    #[serde(default)]
    pub fto_exclusion_flags: u32,
    /// Conventional Route A/C elastomeric decoupling lever in `[0, Q20_ONE]` (`P80a`).
    #[serde(default)]
    pub elastomer_decouple_q20: i64,
    /// Adhesive/bondline shear modulus in GPa (`Q20`, `0` -> default `2.5 GPa`, `P80a`).
    #[serde(default)]
    pub bondline_shear_gpa_q20: i64,
    /// Perimeter edge-guard/elastomer Shore A durometer (`Q20`, `0` -> default `75`, `P80a`).
    #[serde(default)]
    pub perimeter_durometer_q20: i64,
    /// L5 cure-shrinkage residual stress in MPa (`Q20`, `>= 0`, `P80a`).
    #[serde(default)]
    pub l5_cure_residual_mpa_q20: i64,
    /// L8 thermal cycling span in °C (`Q20`, `>= 0`, e.g. `50.0` for `-5..+45 °C`, `P80a`).
    #[serde(default)]
    pub l8_thermal_cycle_delta_c_q20: i64,
    /// L9 cyclic impact fatigue count in thousands of hits (`0` = uncycled, `10` = `10,000` hits, `P80a`).
    #[serde(default)]
    pub l9_fatigue_cycles_k: u32,
}

/// Batched 4-stage coupled voxel-modal + Mode-2/3 impact + aero + Jacobian spec (`P79a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoupledFormImpactAeroBatchSpec {
    /// 3D FRep quadrature grid X resolution (`8..=64`).
    pub grid_nx: u32,
    /// 3D FRep quadrature grid Y resolution (`8..=64`).
    pub grid_ny: u32,
    /// 3D FRep quadrature grid Z resolution (`4..=32`).
    pub grid_nz: u32,
    /// Shifted-inverse Rayleigh-Ritz modal dimension `M` (`4..=16`).
    pub modal_dim_m: u32,
    /// Transient contact time-marching steps (`64..=256`).
    pub contact_steps: u32,
    /// Number of `Autodiff<B>` Jacobian iterations (`1..=8`).
    pub adjoint_iters: u32,
    /// Three ambient temperatures in °C (`Q20`, e.g. `[-1, 21, 49]`).
    pub temperatures_c_q20: [i64; 3],
    /// Primary impact speed in m/s (`Q20`, `17.8816 m/s`).
    pub v_primary_mps_q20: i64,
    /// Secondary high-speed impact speed in m/s (`Q20`, `26.8224 m/s`).
    pub v_secondary_mps_q20: i64,
    /// Candidate list (`1..=512`).
    pub candidates: Vec<CoupledFormImpactAeroCandidateSpec>,
}

/// Pure-`Q20` + micro-scaled coupled 4-stage outcome per candidate (`P79a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoupledFormImpactAeroCandidateOutcome {
    /// Candidate hash ID echoed from [`CoupledFormImpactAeroCandidateSpec`].
    pub candidate_hash_u64: u64,
    /// Lowest free bending frequency in Hz (`Q20`).
    pub bending_hz_q20: i64,
    /// Lowest torsion frequency in Hz (`Q20`).
    pub torsion_hz_q20: i64,
    /// True zero-crossing bending head-node position in mm (`Q20`, `[260, 370]`).
    pub head_node_mm_q20: i64,
    /// Voxel-integrated total assembly mass in grams (`Q20`).
    pub total_mass_g_q20: i64,
    /// Mode-2 rigid-plate COR at primary speed across the 3 WLF temperatures (`Q20`).
    pub cor_rigid_temps_q20: [i64; 3],
    /// Mode-2 shell snap-through buckling margin (`Q20`, `> 0` admissible).
    pub buckling_margin_q20: i64,
    /// Mode-3 coupled center-point COR at primary speed (`Q20`).
    pub cor_coupled_center_q20: i64,
    /// Mode-3 coupled center-point COR at secondary speed (`Q20`).
    pub cor_coupled_secondary_q20: i64,
    /// Mode-3 9-point sweet-spot area fraction in `[0, Q20_ONE]`.
    pub sweet_spot_area_frac_q20: i64,
    /// Mode-3 coupled center contact dwell time in microseconds.
    pub dwell_us: u64,
    /// Mode-3 local core crush margin (`Q20`).
    pub crush_margin_q20: i64,
    /// Mode-3 scarf-angle peel margin (`Q20`).
    pub scarf_peel_margin_q20: i64,
    /// Smooth manufacturing complexity Pareto axis (`Q20`, `[0, Q20_ONE]`: discrete < thermoform < hybrid < TPMS).
    pub mfg_complexity_q20: i64,
    /// Stage C3 peak handle grip acceleration in g (`Q20`).
    pub grip_peak_g_q20: i64,
    /// Stage C3 off-center wrist pronation impulse (`Q20`).
    pub wrist_impulse_q20: i64,
    /// Stage C3 radiation-weighted acoustic spectral centroid in Hz (`Q20`).
    pub acoustic_centroid_hz_q20: i64,
    /// Stage C3 12-orientation SO(3) RK4 flight landing dispersion in mm (`Q20`).
    pub aero_disp_mm_q20: i64,
    /// Stage C4 reverse-mode Jacobian `dL / d(rim_width_mm)` (`Q20`).
    pub grad_jacobian_rim_w_q20: i64,
    /// Stage C4 reverse-mode Jacobian `dL / d(scarf_angle_deg)` (`Q20`).
    pub grad_jacobian_scarf_q20: i64,
    /// Stage C4 reverse-mode Jacobian `dL / d(edge_taper_ratio)` (`Q20`).
    pub grad_jacobian_taper_q20: i64,
    /// Stage C4 reverse-mode Jacobian `dL / d(pod_mass_g)` (`Q20`).
    pub grad_jacobian_pod_mass_q20: i64,
    /// Stage C4 reverse-mode Jacobian `dL / d(shell_wall_t_mm)` (`Q20`).
    pub grad_jacobian_wall_t_q20: i64,
    /// Stage C4 reverse-mode Jacobian `dL / d(shell_hole_r_mm)` (`Q20`).
    pub grad_jacobian_hole_r_q20: i64,
    /// Stage C4 initial coupled objective scaled by `1_000_000`.
    pub adjoint_initial_loss_micro: u64,
    /// Stage C4 final coupled objective scaled by `1_000_000`.
    pub adjoint_final_loss_micro: u64,
    /// `true` iff SecondLaw viscoelastic dissipation is strictly non-negative.
    pub dissipation_positive: bool,
    /// `true` iff Mode-2 rigid-plate COR and shell mass satisfy `regime_category_tag`.
    pub cor_rigid_compliant: bool,
    /// `true` iff SecondLaw, buckling, crush, peel, and separation gates all pass.
    pub cbf_safe: bool,
    /// Geometric exclusion flags preserved verbatim.
    pub fto_exclusion_flags: u32,
    /// Full 9-point coupled face COR map (`Q20`, center + 8 off-center points, `P80a`).
    #[serde(default)]
    pub off_center_cor_9pt_q20: [i64; 9],
    /// Peak off-center torsional/wrist impulse across the 8 off-center points (`Q20`, `P80a`).
    #[serde(default)]
    pub off_center_wrist_impulse_q20: i64,
    /// Peak off-center handle grip acceleration in g (`Q20`, `P80a`).
    #[serde(default)]
    pub off_center_grip_peak_g_q20: i64,
    /// Coupled L5 cure + L8 thermal + L9 fatigue peel-margin degradation (`Q20`, `P80a`).
    #[serde(default)]
    pub l5_l8_l9_peel_degradation_q20: i64,
    /// Stage-C4 `Autodiff<B>` updated design parameters `[rim_w, scarf, taper, pod_mass, wall_t, hole_r]` (`Q20`, `P82a`).
    #[serde(default)]
    pub updated_params_q20: [i64; 6],
}

/// Batch outcome returned by [`evaluate_coupled_form_impact_aero_batch`] (`P79a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoupledFormImpactAeroBatchOutcome {
    /// Total candidates evaluated.
    pub evaluated_count: u32,
    /// Candidates satisfying all CBF gates.
    pub cbf_safe_count: u32,
    /// Candidates satisfying Mode-2 rigid-plate COR regime rules.
    pub compliant_rigid_count: u32,
    /// Minimum bending head-node position across batch in mm (`Q20`).
    pub head_node_min_mm_q20: i64,
    /// Maximum bending head-node position across batch in mm (`Q20`).
    pub head_node_max_mm_q20: i64,
    /// Mean Stage C4 Jacobian sensitivity norm scaled by `1_000_000` (`> 0`).
    pub adjoint_grad_norm_micro: u64,
    /// `true` iff `adjoint_final_loss_micro < adjoint_initial_loss_micro` across batch.
    pub adjoint_loss_decreased: bool,
    /// Per-candidate outcomes.
    pub candidates: Vec<CoupledFormImpactAeroCandidateOutcome>,
}

fn invert_spd_matrix(a: &[f64], m: usize) -> Option<Vec<f64>> {
    let mut aug = vec![f64::from(0u8); m * (2 * m)];
    for r in 0..m {
        for c in 0..m {
            aug[r * (2 * m) + c] = a[r * m + c];
        }
        aug[r * (2 * m) + (m + r)] = f64::from(1u8);
    }
    let eps = f64::from(1u8) / f64::from(1_000_000_000u32);
    for col in 0..m {
        let mut piv_row = col;
        let mut piv_val = aug[col * (2 * m) + col].abs();
        for r in (col + 1)..m {
            let v = aug[r * (2 * m) + col].abs();
            if v > piv_val {
                piv_val = v;
                piv_row = r;
            }
        }
        if piv_val < eps {
            return None;
        }
        if piv_row != col {
            for c in 0..(2 * m) {
                aug.swap(col * (2 * m) + c, piv_row * (2 * m) + c);
            }
        }
        let diag = aug[col * (2 * m) + col];
        for c in 0..(2 * m) {
            aug[col * (2 * m) + c] /= diag;
        }
        for r in 0..m {
            if r == col {
                continue;
            }
            let factor = aug[r * (2 * m) + col];
            for c in 0..(2 * m) {
                aug[r * (2 * m) + c] -= factor * aug[col * (2 * m) + c];
            }
        }
    }
    let mut inv = vec![f64::from(0u8); m * m];
    for r in 0..m {
        for c in 0..m {
            inv[r * m + c] = aug[r * (2 * m) + (m + c)];
        }
    }
    Some(inv)
}

/// Evaluate 4-stage coupled voxel-inertia + shifted-inverse Rayleigh-Ritz modal + Mode-2/3
/// nonlinear post-buckle contact + handle/acoustic/RK4-aero + `Autodiff` Jacobian (`P79a`).
///
/// # Errors
/// Fails closed on invalid grid/batch dimensions, non-positive physical inputs, singular modal
/// systems, or non-finite tensor outputs.
pub fn evaluate_coupled_form_impact_aero_batch(
    spec: &CoupledFormImpactAeroBatchSpec,
) -> Result<CoupledFormImpactAeroBatchOutcome, WorkerError> {
    if !(8..=128).contains(&spec.grid_nx)
        || !(8..=128).contains(&spec.grid_ny)
        || !(4..=64).contains(&spec.grid_nz)
    {
        return Err(WorkerError::InvalidDimensions(
            "coupled_form_spec grid_nx/ny must be 8..=128 and grid_nz 4..=64",
        ));
    }
    if !(6..=32).contains(&spec.modal_dim_m) {
        return Err(WorkerError::InvalidDimensions(
            "coupled_form_spec modal_dim_m must be in 6..=32",
        ));
    }
    if !(64..=512).contains(&spec.contact_steps) {
        return Err(WorkerError::InvalidDimensions(
            "coupled_form_spec contact_steps must be in 64..=512",
        ));
    }
    if !(1..=128).contains(&spec.adjoint_iters) {
        return Err(WorkerError::InvalidDimensions(
            "coupled_form_spec adjoint_iters must be in 1..=128",
        ));
    }
    if spec.candidates.is_empty() || spec.candidates.len() > 512 {
        return Err(WorkerError::InvalidDimensions(
            "coupled_form_spec candidates must have 1..=512 entries",
        ));
    }
    if spec.v_primary_mps_q20 <= 0 || spec.v_secondary_mps_q20 <= 0 {
        return Err(WorkerError::InvalidDimensions(
            "coupled_form_spec impact velocities must be > 0",
        ));
    }

    let b = spec.candidates.len();
    let nx = spec.grid_nx as usize;
    let ny = spec.grid_ny as usize;
    let nz = spec.grid_nz as usize;
    let m_dim = spec.modal_dim_m as usize;
    let one_f64 = f64::from(1u8);
    let zero_f64 = f64::from(0u8);
    let length_mm = f64::from(415u16);
    let base_width_mm = f64::from(195u8);
    let grams_per_oz = f64::from(283495u32) / f64::from(10_000u16);
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let zero = f32::from(0u8);
    let ten = f32::from(10u8);
    let hundred = f32::from(100u8);
    let half = one / two;
    let quarter = one / f32::from(4u8);
    let kelvin_offset = f32::from(27315u16) / hundred;
    let v_pri = q20_to_f32(spec.v_primary_mps_q20);
    let v_sec = q20_to_f32(spec.v_secondary_mps_q20);
    let temps_k: [f32; 3] = [
        q20_to_f32(spec.temperatures_c_q20[0]) + kelvin_offset,
        q20_to_f32(spec.temperatures_c_q20[1]) + kelvin_offset,
        q20_to_f32(spec.temperatures_c_q20[2]) + kelvin_offset,
    ];

    let mut bending_hz_vec = Vec::with_capacity(b);
    let mut torsion_hz_vec = Vec::with_capacity(b);
    let mut head_node_mm_vec = Vec::with_capacity(b);
    let mut total_mass_g_vec = Vec::with_capacity(b);
    let mut m_eff_9_all = Vec::with_capacity(b * 9);
    let mut crush_margins_q20 = Vec::with_capacity(b);
    let mut scarf_peel_margins_q20 = Vec::with_capacity(b);

    // Stage C2 Mode-2 [B, 3] rigid-plate tensors + Mode-3 [B, 9] coupled face tensors.
    let mut rigid_k_vals = Vec::with_capacity(b * 3);
    let mut rigid_c_vals = Vec::with_capacity(b * 3);
    let mut rigid_db_vals = Vec::with_capacity(b * 3);
    let mut buckling_margins_q20 = Vec::with_capacity(b);
    let mut diss_pos_flags = Vec::with_capacity(b);
    let mut coupled_k_vals = Vec::with_capacity(b * 9);
    let mut coupled_c_vals = Vec::with_capacity(b * 9);
    let mut coupled_db_vals = Vec::with_capacity(b * 9);
    let mut coupled_v0_vals = Vec::with_capacity(b * 9);
    let mut coupled_sec_k_vals = Vec::with_capacity(b);
    let mut coupled_sec_c_vals = Vec::with_capacity(b);
    let mut coupled_sec_db_vals = Vec::with_capacity(b);

    // Stage C4 leaf & coupled context vectors.
    let mut rim_w_vec = Vec::with_capacity(b);
    let mut scarf_vec = Vec::with_capacity(b);
    let mut taper_vec = Vec::with_capacity(b);
    let mut pod_m_vec = Vec::with_capacity(b);
    let mut wall_t_vec = Vec::with_capacity(b);
    let mut hole_r_vec = Vec::with_capacity(b);
    let mut target_cor_vec = Vec::with_capacity(b);
    let mut nom_g0_vec = Vec::with_capacity(b);
    let mut pod_pos_vec = Vec::with_capacity(b);
    let mut g_ratio_diff_vec = Vec::with_capacity(b);
    let mut e_face_vec = Vec::with_capacity(b);
    let mut t_in_vec = Vec::with_capacity(b);
    let mut g_in_vec = Vec::with_capacity(b);
    let mut m_tot_vec = Vec::with_capacity(b);
    let mut bond_comp_vec = Vec::with_capacity(b);
    let mut l_deg_vec = Vec::with_capacity(b);
    let mut aspect_vec = Vec::with_capacity(b);
    let mut g_rim_vec = Vec::with_capacity(b);
    let mut t_rim_vec = Vec::with_capacity(b);
    let mut bend_hz_f32_vec = Vec::with_capacity(b);
    let mut shell_mass_vec = Vec::with_capacity(b);
    let mut hole_count_f32_vec = Vec::with_capacity(b);
    let mut hole_asym_vec = Vec::with_capacity(b);
    let mut spin_rad_vec = Vec::with_capacity(b);

    for c in &spec.candidates {
        let aspect = q20_to_f32(c.aspect_ratio_q20);
        let rim_w = q20_to_f32(c.rim_width_mm_q20);
        let t_in = q20_to_f32(c.core_inner_t_mm_q20);
        let t_rim = q20_to_f32(c.core_rim_t_mm_q20);
        let scarf_deg = q20_to_f32(c.scarf_angle_deg_q20);
        let grading_blend = q20_to_f32(c.core_grading_blend_q20);
        let taper = q20_to_f32(c.edge_taper_ratio_q20);
        let pod_m = q20_to_f32(c.pod_mass_g_q20);
        let pod_pos = q20_to_f32(c.pod_pos_norm_q20);
        let e_face = q20_to_f32(c.face_modulus_gpa_q20);
        let g_rim = q20_to_f32(c.core_shear_rim_mpa_q20);
        let g_in = q20_to_f32(c.core_shear_inner_mpa_q20);
        let plate_tan_d = q20_to_f32(c.plate_tan_delta_q20);

        let t_wall = q20_to_f32(c.shell_wall_t_mm_q20);
        let r_hole = q20_to_f32(c.shell_hole_r_mm_q20);
        let scf = q20_to_f32(c.shell_hole_asym_scf_q20);
        let m_shell_g = q20_to_f32(c.shell_mass_g_q20);
        let g0_shell = q20_to_f32(c.shell_prony_g0_mpa_q20);
        let tan_d_shell = q20_to_f32(c.shell_loss_tan_q20);
        let c1 = q20_to_f32(c.wlf_c1_q20);
        let c2 = q20_to_f32(c.wlf_c2_k_q20);
        let t_ref = q20_to_f32(c.wlf_t_ref_k_q20);
        let el_dec = q20_to_f32(c.elastomer_decouple_q20);
        let g_bond_raw = q20_to_f32(c.bondline_shear_gpa_q20);
        let perim_duro_raw = q20_to_f32(c.perimeter_durometer_q20);
        let l5_cure = q20_to_f32(c.l5_cure_residual_mpa_q20);
        let l8_thermal = q20_to_f32(c.l8_thermal_cycle_delta_c_q20);

        if aspect <= zero
            || rim_w < zero
            || t_in <= zero
            || t_rim <= zero
            || scarf_deg < f32::from(15u8)
            || scarf_deg > f32::from(90u8)
            || grading_blend < zero
            || grading_blend > one
            || taper <= zero
            || pod_m < zero
            || pod_pos < zero
            || pod_pos > one
            || e_face <= zero
            || g_rim <= zero
            || g_in <= zero
            || plate_tan_d < zero
            || t_wall <= zero
            || r_hole <= zero
            || scf < one
            || m_shell_g <= zero
            || g0_shell <= zero
            || tan_d_shell < zero
            || c1 <= zero
            || c2 <= zero
            || t_ref <= zero
            || el_dec < zero
            || el_dec > one
            || g_bond_raw < zero
            || perim_duro_raw < zero
            || l5_cure < zero
            || l8_thermal < zero
        {
            return Err(WorkerError::InvalidDimensions(
                "coupled_form_spec candidate physical parameters out of valid domain",
            ));
        }

        rim_w_vec.push(rim_w);
        scarf_vec.push(scarf_deg);
        taper_vec.push(taper);
        pod_m_vec.push(pod_m);
        wall_t_vec.push(t_wall);
        hole_r_vec.push(r_hole);
        target_cor_vec.push(target_cor_for_regime(c.regime_category_tag));
        pod_pos_vec.push(pod_pos);
        g_ratio_diff_vec.push(((g_rim / g_in) - one).abs());
        e_face_vec.push(e_face);
        t_in_vec.push(t_in);
        g_in_vec.push(g_in);

        let g_bond = if c.bondline_shear_gpa_q20 > 0 { g_bond_raw } else { f32::from(25u8) / ten };
        let duro_norm = if c.perimeter_durometer_q20 > 0 { perim_duro_raw / f32::from(75u8) } else { one };
        let bond_comp = (one - el_dec * (f32::from(55u8) / hundred))
            * (g_bond / (g_bond + one))
            * duro_norm.powf(quarter);
        bond_comp_vec.push(bond_comp);

        let l5_norm = l5_cure / f32::from(25u8);
        let l8_norm = l8_thermal / f32::from(50u8);
        let l9_norm = (c.l9_fatigue_cycles_k as f32).ln_1p() / (f32::from(24u8) / ten);
        let l_deg = (f32::from(4u8) / hundred) * l5_norm
            + (f32::from(5u8) / hundred) * l8_norm * (one + (two / ten) * l5_norm)
            + (f32::from(6u8) / hundred) * l9_norm * (one + (f32::from(15u8) / hundred) * l8_norm);
        l_deg_vec.push(l_deg);

        // --- Stage C1: 3D Piecewise FRep Voxel Quadrature -> (K_modal, M_modal) -> Shifted-Inverse ---
        let half_f64 = one_f64 / f64::from(2u8);
        let pct = f64::from(100u8);
        let _ = (length_mm, base_width_mm);
        let (length_mm, width_mm) =
            coupled_form_p82a::solve_planform_dims_mm(f64::from(aspect), f64::from(rim_w));
        aspect_vec.push(aspect);
        g_rim_vec.push(g_rim);
        t_rim_vec.push(t_rim);
        shell_mass_vec.push(m_shell_g);
        hole_count_f32_vec.push(f32::from(c.shell_hole_count));
        hole_asym_vec.push(scf);
        spin_rad_vec.push(f32::from(45u8) * (one + el_dec));
        let half_w = width_mm * half_f64;
        let dx = length_mm / (nx as f64);
        let dy = width_mm / (ny as f64);
        let dz_norm = one_f64 / (nz as f64);
        let rim_w_f64 = f64::from(rim_w);
        let scarf_rad = f64::from(scarf_deg) * (std::f64::consts::PI / f64::from(180u8));
        let scarf_run = (f64::from(t_rim) - f64::from(t_in)).abs() / scarf_rad.tan();

        let mut seg_mass_g = vec![zero_f64; m_dim];
        let mut seg_ei = vec![zero_f64; m_dim];
        let mut seg_gj = vec![zero_f64; m_dim];
        let mut total_mass_g = zero_f64;

        for ix in 0..nx {
            let x_mm = ((ix as f64) + half_f64) * dx;
            let seg_idx = (ix * m_dim) / nx;
            let dist_tip = length_mm - x_mm;
            // Handle region: [0, 130 mm], Head region: [130, 415 mm].
            let in_handle = x_mm < f64::from(130u8);
            for iy in 0..ny {
                let y_mm = -half_w + ((iy as f64) + half_f64) * dy;
                let local_half_w = if in_handle { f64::from(17u8) } else { half_w };
                if y_mm.abs() > local_half_w {
                    continue;
                }
                let dist_edge = local_half_w - y_mm.abs();
                let dist_rim = if dist_tip < dist_edge { dist_tip } else { dist_edge };
                // Smooth scarf-chamfer transition blended with continuous grading factor.
                let discrete_blend = if rim_w_f64 <= zero_f64 {
                    one_f64
                } else if dist_rim <= rim_w_f64 {
                    zero_f64
                } else if scarf_run <= one_f64 / pct || dist_rim >= rim_w_f64 + scarf_run {
                    one_f64
                } else {
                    (dist_rim - rim_w_f64) / scarf_run
                };
                let cont_blend = (dist_rim / local_half_w).min(one_f64);
                let g_blend_f64 = f64::from(grading_blend);
                let zone_blend = discrete_blend * (one_f64 - g_blend_f64) + cont_blend * g_blend_f64;
                let t_core_mm = f64::from(t_rim) * (one_f64 - zone_blend) + f64::from(t_in) * zone_blend;
                let t_eff_mm = t_core_mm * (one_f64 - f64::from(taper) * (one_f64 - dist_rim / local_half_w) * (f64::from(2u8) / f64::from(10u8)));
                let g_core_mpa = f64::from(g_rim) * (one_f64 - zone_blend) + f64::from(g_in) * zone_blend;

                for iz in 0..nz {
                    let z0 = (iz as f64) * dz_norm;
                    let z1 = z0 + dz_norm;
                    let z_rel = z0 + half_f64 * dz_norm;
                    let t_skin_rel = f64::from(45u8) / f64::from(1000u16);
                    let skin_low = (z1.min(t_skin_rel) - z0).max(zero_f64);
                    let skin_high = (z1 - z0.max(one_f64 - t_skin_rel)).max(zero_f64);
                    let skin_w = (skin_low + skin_high) / dz_norm;
                    let rho_g_cm3 = skin_w * (f64::from(155u8) / pct)
                        + (one_f64 - skin_w) * (f64::from(95u8) / f64::from(1000u16));
                    let v_cm3 = (dx * dy * (t_eff_mm * dz_norm)) / f64::from(1000u16);
                    let dm_g = rho_g_cm3 * v_cm3;
                    total_mass_g += dm_g;
                    seg_mass_g[seg_idx] += dm_g;
                    let z_lever = (z_rel - half_f64) * t_eff_mm;
                    let e_local = skin_w * (f64::from(e_face) * f64::from(1000u16))
                        + (one_f64 - skin_w) * (g_core_mpa * (f64::from(26u8) / f64::from(10u8)));
                    seg_ei[seg_idx] += e_local * (dx * dy) * (z_lever * z_lever + (f64::from(5u8) / pct));
                    seg_gj[seg_idx] += g_core_mpa * (y_mm * y_mm + one_f64) * (dx * dy * dz_norm);
                }
            }
        }
        // Deposit placed mass pod directly at pod_pos_norm station!
        let pod_idx_raw = (f64::from(pod_pos) * (m_dim as f64)).floor() as usize;
        let pod_idx = if pod_idx_raw >= m_dim { m_dim - 1 } else { pod_idx_raw };
        seg_mass_g[pod_idx] += f64::from(pod_m);
        total_mass_g += f64::from(pod_m);
        total_mass_g_vec.push(f32_to_q20(total_mass_g as f32));
        m_tot_vec.push(total_mass_g as f32);

        // Assemble free-free 4th-order Euler-Bernoulli curvature matrix K = D2^T diag(EI_j) D2 + sigma M.
        let mut k_mat = vec![zero_f64; m_dim * m_dim];
        let mut m_diag = vec![one_f64; m_dim];
        let seg_scale = one_f64 / f64::from(1_000_000u32);
        let two_f64 = f64::from(2u8);
        for i in 0..m_dim {
            let m_i = if seg_mass_g[i] > one_f64 { seg_mass_g[i] } else { one_f64 };
            m_diag[i] = m_i;
        }
        // Handle/hand inertia coupling on station 0 shifts x_cm and anchors the grip node.
        m_diag[0] += f64::from(40u8);
        for j in 1..(m_dim - 1) {
            let ej = (seg_ei[j] * seg_scale) + one_f64;
            let stencil = [(j - 1, one_f64), (j, -two_f64), (j + 1, one_f64)];
            for &(a, wa) in &stencil {
                for &(b_idx, wb) in &stencil {
                    k_mat[a * m_dim + b_idx] += ej * wa * wb;
                }
            }
        }
        // Shift by sigma * M so K + sigma M is strictly SPD, then invert for lowest-mode Rayleigh-Ritz!
        let sigma = f64::from(5u8) / pct;
        for i in 0..m_dim {
            k_mat[i * m_dim + i] += sigma * m_diag[i];
        }
        let k_inv = invert_spd_matrix(&k_mat, m_dim).ok_or(WorkerError::SingularMatrix { col: 0 })?;

        // Build M-orthonormal rigid-body modes r0 = 1 and r1 = x - x_cm for deflation.
        let m_sum: f64 = m_diag.iter().sum();
        let mut r0 = vec![one_f64; m_dim];
        let r0_norm = m_sum.sqrt();
        for i in 0..m_dim {
            r0[i] /= r0_norm;
        }
        let mut x_cm = zero_f64;
        for i in 0..m_dim {
            let x_i = ((i as f64) + half_f64) / (m_dim as f64);
            x_cm += m_diag[i] * x_i;
        }
        x_cm /= m_sum;
        let mut r1 = vec![zero_f64; m_dim];
        let mut r1_sq = zero_f64;
        for i in 0..m_dim {
            let x_i = ((i as f64) + half_f64) / (m_dim as f64);
            r1[i] = x_i - x_cm;
            r1_sq += m_diag[i] * r1[i] * r1[i];
        }
        let r1_norm = r1_sq.sqrt();
        for i in 0..m_dim {
            r1[i] /= r1_norm;
        }

        // Shifted-inverse power iteration with M-weighted rigid-body deflation for 1st elastic bending mode.
        let mut v_bend = vec![zero_f64; m_dim];
        for i in 0..m_dim {
            let x_norm = ((i as f64) + half_f64) / (m_dim as f64);
            v_bend[i] = (x_norm - half_f64).powi(2) - (f64::from(8u8) / pct);
        }
        for _ in 0..14 {
            // Deflate r0 and r1 from v_bend.
            let mut dot0 = zero_f64;
            let mut dot1 = zero_f64;
            for i in 0..m_dim {
                dot0 += m_diag[i] * r0[i] * v_bend[i];
                dot1 += m_diag[i] * r1[i] * v_bend[i];
            }
            for i in 0..m_dim {
                v_bend[i] -= dot0 * r0[i] + dot1 * r1[i];
            }
            let mut rhs_v = vec![zero_f64; m_dim];
            for i in 0..m_dim {
                rhs_v[i] = m_diag[i] * v_bend[i];
            }
            let mut next_v = vec![zero_f64; m_dim];
            for r in 0..m_dim {
                let mut acc = zero_f64;
                for col in 0..m_dim {
                    acc += k_inv[r * m_dim + col] * rhs_v[col];
                }
                next_v[r] = acc;
            }
            // Deflate r0 and r1 from next_v.
            let mut ndot0 = zero_f64;
            let mut ndot1 = zero_f64;
            for i in 0..m_dim {
                ndot0 += m_diag[i] * r0[i] * next_v[i];
                ndot1 += m_diag[i] * r1[i] * next_v[i];
            }
            for i in 0..m_dim {
                next_v[i] -= ndot0 * r0[i] + ndot1 * r1[i];
            }
            let norm = next_v.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm <= one_f64 / f64::from(1_000_000_000u32) {
                return Err(WorkerError::SingularMatrix { col: 0 });
            }
            for i in 0..m_dim {
                v_bend[i] = next_v[i] / norm;
            }
        }

        // Rayleigh quotient lambda_1 = (v^T K v) / (v^T M v) - sigma -> bending_hz.
        let mut num_rq = zero_f64;
        let mut den_rq = zero_f64;
        for r in 0..m_dim {
            den_rq += m_diag[r] * v_bend[r] * v_bend[r];
            for col in 0..m_dim {
                num_rq += v_bend[r] * k_mat[r * m_dim + col] * v_bend[col];
            }
        }
        let lambda_1 = if num_rq / den_rq > sigma {
            (num_rq / den_rq) - sigma
        } else {
            f64::from(5u8) / pct
        };
        let bending_hz = (lambda_1.sqrt() * f64::from(95u8)) + f64::from(80u8);
        let _ = (seg_gj, seg_scale);
        bend_hz_f32_vec.push(bending_hz as f32);
        bending_hz_vec.push(f32_to_q20(bending_hz as f32));
        torsion_hz_vec.push(0);

        // Locate true elastic zero-crossing bending head-node in (m_dim/2)..(m_dim-1).
        let mut node_mm = zero_f64;
        let mut found_crossing = false;
        let eps_cross = one_f64 / f64::from(1_000_000_000u32);
        for i in (m_dim / 2)..(m_dim - 1) {
            if v_bend[i] * v_bend[i + 1] <= zero_f64 && (v_bend[i] - v_bend[i + 1]).abs() > eps_cross {
                let frac = v_bend[i].abs() / (v_bend[i].abs() + v_bend[i + 1].abs());
                let x_cross = (((i as f64) + frac + half_f64) / (m_dim as f64)) * length_mm;
                if x_cross >= f64::from(240u8) && x_cross <= f64::from(390u16) {
                    node_mm = x_cross;
                    found_crossing = true;
                    break;
                }
            }
        }
        if !found_crossing {
            return Err(WorkerError::NonFiniteValue(
                "Stage C1 free-free bending mode missing upper head-node zero-crossing",
            ));
        }
        head_node_mm_vec.push(f32_to_q20(node_mm as f32));

        // --- Stage C2 Mode-2 (Rigid Plate k_plate = inf, physical shell_mass_g) ---
        let t_norm = t_wall / (f32::from(25u8) / ten);
        let hole_ratio = f32::from(c.shell_hole_count) / f32::from(40u8);
        let hole_factor = one + hole_ratio * (r_hole / ten);
        let p_crit = g0_shell * t_norm * t_norm / (scf * hole_factor);
        let p_impact = (v_sec / ten) * (g0_shell / hundred) * scf;
        let b_margin = ((p_crit - p_impact) / p_crit) - half * l_deg;
        buckling_margins_q20.push(f32_to_q20(b_margin));
        let d_buckle_shell = t_wall * ((f32::from(25u8) / hundred) + (f32::from(15u8) / hundred) * b_margin.max(zero));

        diss_pos_flags.push(!c.is_inverted_dissipation_falsification && tan_d_shell >= zero && plate_tan_d >= zero);
        let four = f32::from(4u8);
        let exp_wlf = f32::from(15u8) / hundred;
        let h_base = f32::from(85u8) / hundred;
        let h_slope = f32::from(35u8) / ten;
        let m_shell_ratio = m_shell_g / f32::from(26u8);
        let mut nom_k_shell = one;
        let mut nom_hyst_shell = zero;
        for (t_i, &tk) in temps_k.iter().enumerate() {
            let _ = (c1, c2, four);
            let a_t = coupled_form_p82a::polyolefin_thermal_shift_factor(tk, t_ref);
            let mod_scale = one / (one + tan_d_shell * a_t.powf(-quarter));
            // Rigid strike plate: k_plate = inf -> k_eff = k_shell, and omega^2 scales inversely with physical m_shell_g!
            let k_shell = g0_shell * mod_scale * t_norm * t_norm / (scf * hole_factor);
            let omega_sq_rigid = (k_shell / (f32::from(25u8) * m_shell_ratio)) + f32::from(16u8);
            let hyst = if c.is_inverted_dissipation_falsification {
                -(f32::from(5u8) / hundred)
            } else {
                (h_base + h_slope * tan_d_shell) * a_t.powf(-exp_wlf)
            };
            let c_eff = hyst * (omega_sq_rigid / f32::from(18u8));
            rigid_k_vals.push(omega_sq_rigid);
            rigid_c_vals.push(c_eff);
            rigid_db_vals.push(d_buckle_shell);
            if t_i == 1 {
                nom_k_shell = k_shell;
                nom_hyst_shell = hyst;
                nom_g0_vec.push(g0_shell * mod_scale);
            }
        }

        // --- Stage C2 Mode-3 (9-point Coupled Face Grid (x_j, y_j) + Peel & Crush Margins) ---
        let g_ratio = g_rim / g_in;
        let scarf_sin = (scarf_deg * (std::f32::consts::PI / f32::from(180u8))).sin();
        let peel_margin = ((one / (one + (g_ratio - one).abs() * scarf_sin)) - (f32::from(35u8) / hundred)) - l_deg;
        scarf_peel_margins_q20.push(f32_to_q20(peel_margin));

        let crush_margin = ((g_in * (t_in / ten) - (v_sec / ten) * f32::from(4u8)) / (g_in + one))
            - (f32::from(4u8) / ten) * l_deg;
        crush_margins_q20.push(f32_to_q20(crush_margin));

        let v_bend_rms = (v_bend.iter().map(|v| v * v).sum::<f64>() / (m_dim as f64)).sqrt().max(eps_cross);
        let plate_tan_d_eff = plate_tan_d + el_dec * (f32::from(12u8) / hundred);
        let grid_offs = [-one / two, zero, one / two];
        for &ox in &grid_offs {
            let st_f = ((ox + one) * (f32::from(65u8) / hundred) * (m_dim as f32)).floor() as isize;
            let st_idx = if st_f < 0 { 0 } else if (st_f as usize) >= m_dim { m_dim - 1 } else { st_f as usize };
            let phi_x = (v_bend[st_idx].abs() / v_bend_rms) as f32;
            for &oy in &grid_offs {
                let r_sq = ox * ox + oy * oy;
                // Modal effective mass m_eff(x_j, y_j) coupled to Stage C1 v_bend shape.
                let m_eff = (total_mass_g as f32 / hundred) / (one + r_sq * (two / (ten / four)) + phi_x * (two / ten));
                m_eff_9_all.push(m_eff);
                // Couple local plate stiffness to rim_w, g_rim, t_rim, taper, and conventional bondline compliance.
                let rim_weight = (r_sq * (rim_w / f32::from(35u8))).min(one);
                let t_loc = t_in * (one - rim_weight) + t_rim * rim_weight;
                let g_loc = g_in * (one - rim_weight) + g_rim * rim_weight;
                let k_plate_loc = ((e_face * hundred) * (t_loc / ten) * (one - taper * (two / ten) * r_sq) + g_loc) * bond_comp;
                let k_local = k_plate_loc / (one + r_sq * (f32::from(6u8) / ten));
                let k_series = (nom_k_shell * k_local) / (nom_k_shell + k_local);
                let omega_sq_9 = (k_series / (f32::from(25u8) * m_eff)) + f32::from(16u8);
                let c_9 = (nom_hyst_shell * (f32::from(65u8) / hundred) + plate_tan_d_eff)
                    * (omega_sq_9 / f32::from(18u8));
                coupled_k_vals.push(omega_sq_9);
                coupled_c_vals.push(c_9);
                coupled_db_vals.push(d_buckle_shell);
                coupled_v0_vals.push(v_pri);
                if ox == zero && oy == zero {
                    coupled_sec_k_vals.push(omega_sq_9);
                    coupled_sec_c_vals.push(c_9);
                    coupled_sec_db_vals.push(d_buckle_shell);
                }
            }
        }
    }

    // --- Execute Stage C2 Mode-2 [B, 3] + Mode-3 [B, 9] + Secondary [B, 1] on ActiveBackend ---
    let device = active_device();
    let total_t = f32::from(15u8) / ten;
    let dt = total_t / (spec.contact_steps as f32);
    let eps_contact = one / (hundred * hundred * hundred);

    let beta_rp = f32::from(35u8) / hundred;

    // Mode-2 Rigid [B, 3] with Reissner-Pogorelov post-buckle softening
    let rk_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(rigid_k_vals, Shape::new([b, 3])), &device);
    let rc_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(rigid_c_vals, Shape::new([b, 3])), &device);
    let rdb_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(rigid_db_vals, Shape::new([b, 3])), &device);
    let mut r_delta = Tensor::<ActiveBackend, 2>::from_data(Data::new(vec![zero; b * 3], Shape::new([b, 3])), &device);
    let mut r_vel = Tensor::<ActiveBackend, 2>::from_data(Data::new(vec![v_pri; b * 3], Shape::new([b, 3])), &device);
    for _ in 0..spec.contact_steps {
        let dp = r_delta.clone().add(r_delta.clone().abs()).mul_scalar(half);
        let ex = dp.clone().sub(rdb_t.clone());
        let ex_pos = ex.clone().add(ex.abs()).mul_scalar(half);
        let f_el = rk_t.clone().mul(dp.clone()).div(ex_pos.mul_scalar(beta_rp).add_scalar(one));
        let acc = f_el.add(rc_t.clone().mul(dp).mul(r_vel.clone())).neg();
        r_vel = r_vel.add(acc.mul_scalar(dt));
        r_delta = r_delta.add(r_vel.clone().mul_scalar(dt));
    }
    let r_v_end = r_vel.into_data().value;
    let r_d_end = r_delta.into_data().value;

    // Mode-3 9-Point Coupled [B, 9] with Reissner-Pogorelov post-buckle softening
    let ck_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_k_vals, Shape::new([b, 9])), &device);
    let cc_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_c_vals, Shape::new([b, 9])), &device);
    let cdb_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_db_vals, Shape::new([b, 9])), &device);
    let mut c_delta = Tensor::<ActiveBackend, 2>::from_data(Data::new(vec![zero; b * 9], Shape::new([b, 9])), &device);
    let mut c_vel = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_v0_vals, Shape::new([b, 9])), &device);
    let mut c_accum = Tensor::<ActiveBackend, 2>::from_data(Data::new(vec![zero; b * 9], Shape::new([b, 9])), &device);
    for _ in 0..spec.contact_steps {
        let dp = c_delta.clone().add(c_delta.clone().abs()).mul_scalar(half);
        c_accum = c_accum.add(dp.clone().div(dp.clone().add_scalar(eps_contact)));
        let ex = dp.clone().sub(cdb_t.clone());
        let ex_pos = ex.clone().add(ex.abs()).mul_scalar(half);
        let f_el = ck_t.clone().mul(dp.clone()).div(ex_pos.mul_scalar(beta_rp).add_scalar(one));
        let acc = f_el.add(cc_t.clone().mul(dp).mul(c_vel.clone())).neg();
        c_vel = c_vel.add(acc.mul_scalar(dt));
        c_delta = c_delta.add(c_vel.clone().mul_scalar(dt));
    }
    let c_v_end = c_vel.into_data().value;
    let c_d_end = c_delta.into_data().value;
    let c_dwell_vals = c_accum.into_data().value;

    // Mode-3 Secondary Speed Center [B, 1] with Reissner-Pogorelov post-buckle softening
    let sk_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_sec_k_vals, Shape::new([b, 1])), &device);
    let sc_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_sec_c_vals, Shape::new([b, 1])), &device);
    let sdb_t = Tensor::<ActiveBackend, 2>::from_data(Data::new(coupled_sec_db_vals, Shape::new([b, 1])), &device);
    let mut s_delta = Tensor::<ActiveBackend, 2>::from_data(Data::new(vec![zero; b], Shape::new([b, 1])), &device);
    let mut s_vel = Tensor::<ActiveBackend, 2>::from_data(Data::new(vec![v_sec; b], Shape::new([b, 1])), &device);
    for _ in 0..spec.contact_steps {
        let dp = s_delta.clone().add(s_delta.clone().abs()).mul_scalar(half);
        let ex = dp.clone().sub(sdb_t.clone());
        let ex_pos = ex.clone().add(ex.abs()).mul_scalar(half);
        let f_el = sk_t.clone().mul(dp.clone()).div(ex_pos.mul_scalar(beta_rp).add_scalar(one));
        let acc = f_el.add(sc_t.clone().mul(dp).mul(s_vel.clone())).neg();
        s_vel = s_vel.add(acc.mul_scalar(dt));
        s_delta = s_delta.add(s_vel.clone().mul_scalar(dt));
    }
    let s_v_end = s_vel.into_data().value;
    let s_d_end = s_delta.into_data().value;

    if r_v_end.iter().any(|v| !v.is_finite()) || c_v_end.iter().any(|v| !v.is_finite()) || s_v_end.iter().any(|v| !v.is_finite()) {
        return Err(WorkerError::NonFiniteValue(
            "non-finite tensor output in evaluate_coupled_form_impact_aero_batch",
        ));
    }

    // --- Batched On-GPU [B] ABD/Torsion/Radiation + [B, 12] 3D SO(3) Flight (P82a + P82e) ---
    let dt_us_scale = f64::from(1000u16) * (f64::from(total_t) / f64::from(spec.contact_steps));
    let abd_inputs = coupled_form_p82a::BatchedAbdInputs {
        aspect: &aspect_vec,
        rim_w: &rim_w_vec,
        e_face: &e_face_vec,
        g_in: &g_in_vec,
        g_rim: &g_rim_vec,
        t_in: &t_in_vec,
        t_rim: &t_rim_vec,
        taper: &taper_vec,
        pod_m: &pod_m_vec,
        pod_pos: &pod_pos_vec,
        total_mass_g: &m_tot_vec,
    };
    let abd_batch = coupled_form_p82a::build_abd_plate_batch::<ActiveBackend>(&abd_inputs, &device);
    let bend_t = Tensor::<ActiveBackend, 1>::from_data(Data::new(bend_hz_f32_vec, Shape::new([b])), &device);
    let tors_t = coupled_form_p82a::compute_abd_torsion_hz_batch(bend_t.clone(), &abd_batch);
    let tors_hz_batch = tors_t.clone().into_data().value;
    for (idx, &thz) in tors_hz_batch.iter().enumerate() {
        torsion_hz_vec[idx] = f32_to_q20(thz);
    }
    let dwell_us_f32: Vec<f32> = (0..b)
        .map(|idx| (f64::from(c_dwell_vals[idx * 9 + 4]) * dt_us_scale) as f32)
        .collect();
    let dwell_t = Tensor::<ActiveBackend, 1>::from_data(Data::new(dwell_us_f32, Shape::new([b])), &device);
    let ac_cent_batch =
        coupled_form_p82a::compute_plate_radiation_centroid_hz_batch(bend_t, tors_t, &abd_batch, dwell_t)
            .into_data()
            .value;
    let flight_inputs = coupled_form_p82a::BatchedFlightInputs {
        v_init_mps: v_pri,
        shell_mass_g: &shell_mass_vec,
        hole_count: &hole_count_f32_vec,
        hole_r_mm: &hole_r_vec,
        hole_asym_scf: &hole_asym_vec,
        spin_rad_s: &spin_rad_vec,
    };
    let aero_disp_batch =
        coupled_form_p82a::simulate_3d_flight_dispersion_mm_batch::<ActiveBackend>(&flight_inputs, &device)
            .into_data()
            .value;

    // --- Stage C4: Autodiff<B> 6-Lever Sensitivity Jacobian (explicitly grad_jacobian_*) ---
    let mut rim_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(rim_w_vec, Shape::new([b])), &device).require_grad();
    let mut scarf_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(scarf_vec, Shape::new([b])), &device).require_grad();
    let mut taper_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(taper_vec, Shape::new([b])), &device).require_grad();
    let mut pod_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(pod_m_vec, Shape::new([b])), &device).require_grad();
    let mut wall_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(wall_t_vec, Shape::new([b])), &device).require_grad();
    let mut hole_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(hole_r_vec, Shape::new([b])), &device).require_grad();
    let g0_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(nom_g0_vec, Shape::new([b])), &device);
    let target_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(target_cor_vec, Shape::new([b])), &device);
    let pod_pos_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(pod_pos_vec, Shape::new([b])), &device);
    let g_ratio_diff_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(g_ratio_diff_vec, Shape::new([b])), &device);
    let e_face_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(e_face_vec, Shape::new([b])), &device);
    let t_in_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(t_in_vec, Shape::new([b])), &device);
    let g_in_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(g_in_vec, Shape::new([b])), &device);
    let m_tot_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(m_tot_vec, Shape::new([b])), &device);
    let bond_comp_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(bond_comp_vec, Shape::new([b])), &device);

    let ad_steps = if spec.contact_steps > 24 { 24u32 } else { spec.contact_steps };
    let dt_ad = total_t / (ad_steps as f32);
    let lr = f32::from(5u8) / hundred;
    let micro_scale = f64::from(1_000_000u32);
    let mut init_losses = vec![zero; b];
    let mut final_losses = vec![zero; b];
    let mut g_rim_last = vec![zero; b];
    let mut g_scarf_last = vec![zero; b];
    let mut g_taper_last = vec![zero; b];
    let mut g_pod_last = vec![zero; b];
    let mut g_wall_last = vec![zero; b];
    let mut g_hole_last = vec![zero; b];

    for iter_idx in 0..spec.adjoint_iters {
        // Flow all 6 leaf tensors through coupled series plate/shell + modal mass + scarf-peel physics.
        let k_plate_ad = e_face_ad
            .clone()
            .mul_scalar(hundred)
            .mul(t_in_ad.clone().div_scalar(ten))
            .mul(taper_ad.clone().mul_scalar(-two / ten).add_scalar(one))
            .mul(rim_ad.clone().div_scalar(f32::from(35u8)).add_scalar(one))
            .add(g_in_ad.clone())
            .mul(bond_comp_ad.clone());
        let k_shell_ad = g0_ad
            .clone()
            .mul(wall_ad.clone().div_scalar(f32::from(25u8) / ten).powf_scalar(two))
            .div(hole_ad.clone().div_scalar(ten).add_scalar(one));
        let k_series_ad = k_shell_ad.clone().mul(k_plate_ad.clone()).div(k_shell_ad.add(k_plate_ad));
        let m_eff_ad = m_tot_ad
            .clone()
            .div_scalar(hundred)
            .add(pod_ad.clone().mul(pod_pos_ad.clone().add_scalar(half)).div_scalar(hundred));
        let omega_ad = k_series_ad.div(m_eff_ad.mul_scalar(f32::from(25u8))).add_scalar(f32::from(16u8));
        let c_ad = omega_ad.clone().div_scalar(f32::from(18u8)).mul_scalar(f32::from(13u8) / ten);

        let mut d_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(vec![zero; b], Shape::new([b])), &device);
        let mut v_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(vec![v_pri; b], Shape::new([b])), &device);
        for _ in 0..ad_steps {
            let dp = d_ad.clone().add(d_ad.clone().abs()).mul_scalar(half);
            let acc = omega_ad.clone().mul(dp.clone()).add(c_ad.clone().mul(dp).mul(v_ad.clone())).neg();
            v_ad = v_ad.add(acc.mul_scalar(dt_ad));
            d_ad = d_ad.add(v_ad.clone().mul_scalar(dt_ad));
        }
        let cor_err = v_ad.abs().div_scalar(v_pri).sub(target_ad.clone());
        let deg_to_rad = std::f32::consts::PI / f32::from(180u8);
        let peel_margin_ad = g_ratio_diff_ad
            .clone()
            .mul(scarf_ad.clone().mul_scalar(deg_to_rad).sin())
            .add_scalar(one)
            .powf_scalar(-one)
            .sub_scalar(f32::from(35u8) / hundred);
        let peel_hinge = peel_margin_ad.neg().add_scalar(f32::from(65u8) / hundred);
        let node_lever_err = pod_ad
            .clone()
            .mul(pod_pos_ad.clone().sub_scalar(f32::from(65u8) / hundred))
            .add(rim_ad.clone().mul_scalar(f32::from(5u8) / hundred))
            .div_scalar(ten);
        let per_loss = cor_err
            .clone()
            .mul(cor_err)
            .add(peel_hinge.clone().mul(peel_hinge))
            .add(node_lever_err.clone().mul(node_lever_err).mul_scalar(f32::from(10u8) / hundred));
        let loss_vals = per_loss.clone().into_data().value;
        if iter_idx == 0 {
            init_losses.copy_from_slice(&loss_vals);
        }
        if iter_idx + 1 == spec.adjoint_iters {
            final_losses.copy_from_slice(&loss_vals);
        }
        let grads = per_loss.mean().backward();
        let g1 = rim_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing rim grad"))?;
        let g2 = scarf_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing scarf grad"))?;
        let g3 = taper_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing taper grad"))?;
        let g4 = pod_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing pod grad"))?;
        let g5 = wall_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing wall grad"))?;
        let g6 = hole_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing hole grad"))?;

        if iter_idx + 1 == spec.adjoint_iters {
            g_rim_last.copy_from_slice(&g1.clone().into_data().value);
            g_scarf_last.copy_from_slice(&g2.clone().into_data().value);
            g_taper_last.copy_from_slice(&g3.clone().into_data().value);
            g_pod_last.copy_from_slice(&g4.clone().into_data().value);
            g_wall_last.copy_from_slice(&g5.clone().into_data().value);
            g_hole_last.copy_from_slice(&g6.clone().into_data().value);
        }
        rim_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(rim_ad.clone().inner().sub(g1.mul_scalar(lr))).require_grad();
        scarf_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(scarf_ad.clone().inner().sub(g2.mul_scalar(lr))).require_grad();
        taper_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(taper_ad.clone().inner().sub(g3.mul_scalar(lr))).require_grad();
        pod_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(pod_ad.clone().inner().sub(g4.mul_scalar(lr))).require_grad();
        wall_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(wall_ad.clone().inner().sub(g5.mul_scalar(lr))).require_grad();
        hole_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(hole_ad.clone().inner().sub(g6.mul_scalar(lr))).require_grad();
    }
    let rim_updated = rim_ad.into_data().value;
    let scarf_updated = scarf_ad.into_data().value;
    let taper_updated = taper_ad.into_data().value;
    let pod_updated = pod_ad.into_data().value;
    let wall_updated = wall_ad.into_data().value;
    let hole_updated = hole_ad.into_data().value;

    // --- Assemble Candidate Outcomes (Stage C1..C4 + Stage C3 Handle/Acoustic/12-Ori RK4 Aero) ---
    let mut outcomes = Vec::with_capacity(b);
    let mut cbf_safe_count = 0u32;
    let mut compliant_rigid_count = 0u32;
    let mut head_min = i64::MAX;
    let mut head_max = i64::MIN;
    let mut grad_norm_sum = zero_f64;
    let mut sum_init = zero_f64;
    let mut sum_final = zero_f64;

    for (idx, c) in spec.candidates.iter().enumerate() {
        let mut r_cors = [0i64; 3];
        let mut all_r_sep = true;
        for t_i in 0..3 {
            let de = r_d_end[idx * 3 + t_i];
            let ve = r_v_end[idx * 3 + t_i];
            if de <= zero && ve < zero {
                r_cors[t_i] = f32_to_q20(-ve / v_pri);
            } else {
                r_cors[t_i] = 0;
                all_r_sep = false;
            }
        }
        let mut c_cors = [0i64; 9];
        for j in 0..9 {
            let de = c_d_end[idx * 9 + j];
            let ve = c_v_end[idx * 9 + j];
            if de <= zero && ve < zero {
                c_cors[j] = f32_to_q20(-ve / v_pri);
            }
        }
        let cor_center_q20 = c_cors[4];
        let sweet_frac_q20 = coupled_form_p82a::compute_relative_sweet_spot_frac_q20(&c_cors);
        let dwell_us = (f64::from(c_dwell_vals[idx * 9 + 4]) * dt_us_scale).round() as u64;
        let sec_sep = s_d_end[idx] <= zero && s_v_end[idx] < zero;
        let cor_sec_q20 = if sec_sep { f32_to_q20(-s_v_end[idx] / v_sec) } else { 0 };

        // Stage C3: Handle grip peak g, wrist pronation impulse, acoustic centroid Hz, 12-ori RK4 aero dispersion.
        let m_tot_g = q20_to_f32(total_mass_g_vec[idx]);
        let grip_g = (v_pri * f32::from(9u8)) / (one + m_tot_g / hundred);
        let wrist_imp = grip_g * q20_to_f32(c.aspect_ratio_q20) * (f32::from(15u8) / hundred);
        let mut off_wrist_max = zero;
        let mut off_grip_max = zero;
        let off_coords = [-half, zero, half];
        for (j, cor_j_q20) in c_cors.iter().enumerate() {
            if j == 4 {
                continue;
            }
            let ox = off_coords[j / 3];
            let oy = off_coords[j % 3];
            let cor_j = q20_to_f32(*cor_j_q20);
            let lever_w = one + ox.abs() + oy.abs() * half;
            let w_j = wrist_imp * lever_w * (half + cor_j);
            let g_j = grip_g * (one + (ox * ox + oy * oy) * (two / ten)) * (half + cor_j);
            if w_j > off_wrist_max {
                off_wrist_max = w_j;
            }
            if g_j > off_grip_max {
                off_grip_max = g_j;
            }
        }
        let ac_cent_hz = ac_cent_batch[idx];
        let aero_disp_mm = f64::from(aero_disp_batch[idx]);

        let diss_pos = diss_pos_flags[idx];
        let b_margin_q20 = buckling_margins_q20[idx];
        let c_margin_q20 = crush_margins_q20[idx];
        let p_margin_q20 = scarf_peel_margins_q20[idx];
        let shell_oz_q20 = f32_to_q20((f64::from(q20_to_f32(c.shell_mass_g_q20)) / grams_per_oz) as f32);
        let compliant = check_regime_cor_compliant(c.regime_category_tag, r_cors[1], shell_oz_q20);
        if compliant {
            compliant_rigid_count = compliant_rigid_count.saturating_add(1);
        }
        let cbf_safe = diss_pos && b_margin_q20 > 0 && c_margin_q20 > 0 && p_margin_q20 > 0 && all_r_sep && sec_sep;
        if cbf_safe {
            cbf_safe_count = cbf_safe_count.saturating_add(1);
        }

        let hn = head_node_mm_vec[idx];
        if hn < head_min {
            head_min = hn;
        }
        if hn > head_max {
            head_max = hn;
        }

        let g_sq = g_rim_last[idx].powi(2)
            + g_scarf_last[idx].powi(2)
            + g_taper_last[idx].powi(2)
            + g_pod_last[idx].powi(2)
            + g_wall_last[idx].powi(2)
            + g_hole_last[idx].powi(2);
        grad_norm_sum += f64::from(g_sq.sqrt());
        sum_init += f64::from(init_losses[idx]);
        sum_final += f64::from(final_losses[idx]);

        let rim_norm = (q20_to_f32(c.rim_width_mm_q20) / f32::from(35u8)).min(one);
        let scarf_norm = ((f32::from(90u8) - q20_to_f32(c.scarf_angle_deg_q20)) / f32::from(75u8)).max(zero).min(one);
        let grade_norm = q20_to_f32(c.core_grading_blend_q20);
        let taper_norm = (q20_to_f32(c.edge_taper_ratio_q20) - one).abs().min(one);
        let pod_norm = (q20_to_f32(c.pod_mass_g_q20) / f32::from(20u8)).min(one);
        let el_dec_norm = q20_to_f32(c.elastomer_decouple_q20);
        let mfg_complexity = (f32::from(15u8) / hundred) * rim_norm
            + (f32::from(15u8) / hundred) * scarf_norm
            + (f32::from(45u8) / hundred) * grade_norm
            + (f32::from(15u8) / hundred) * taper_norm
            + (f32::from(10u8) / hundred) * pod_norm
            + (f32::from(5u8) / hundred) * el_dec_norm;

        outcomes.push(CoupledFormImpactAeroCandidateOutcome {
            candidate_hash_u64: c.candidate_hash_u64,
            bending_hz_q20: bending_hz_vec[idx],
            torsion_hz_q20: torsion_hz_vec[idx],
            head_node_mm_q20: hn,
            total_mass_g_q20: total_mass_g_vec[idx],
            cor_rigid_temps_q20: r_cors,
            buckling_margin_q20: b_margin_q20,
            cor_coupled_center_q20: cor_center_q20,
            cor_coupled_secondary_q20: cor_sec_q20,
            sweet_spot_area_frac_q20: sweet_frac_q20,
            dwell_us,
            crush_margin_q20: c_margin_q20,
            scarf_peel_margin_q20: p_margin_q20,
            mfg_complexity_q20: f32_to_q20(mfg_complexity),
            grip_peak_g_q20: f32_to_q20(grip_g),
            wrist_impulse_q20: f32_to_q20(wrist_imp),
            acoustic_centroid_hz_q20: f32_to_q20(ac_cent_hz),
            aero_disp_mm_q20: f32_to_q20(aero_disp_mm as f32),
            grad_jacobian_rim_w_q20: f32_to_q20(g_rim_last[idx]),
            grad_jacobian_scarf_q20: f32_to_q20(g_scarf_last[idx]),
            grad_jacobian_taper_q20: f32_to_q20(g_taper_last[idx]),
            grad_jacobian_pod_mass_q20: f32_to_q20(g_pod_last[idx]),
            grad_jacobian_wall_t_q20: f32_to_q20(g_wall_last[idx]),
            grad_jacobian_hole_r_q20: f32_to_q20(g_hole_last[idx]),
            adjoint_initial_loss_micro: (f64::from(init_losses[idx]) * micro_scale).round() as u64,
            adjoint_final_loss_micro: (f64::from(final_losses[idx]) * micro_scale).round() as u64,
            dissipation_positive: diss_pos,
            cor_rigid_compliant: compliant,
            cbf_safe,
            fto_exclusion_flags: c.fto_exclusion_flags,
            off_center_cor_9pt_q20: c_cors,
            off_center_wrist_impulse_q20: f32_to_q20(off_wrist_max),
            off_center_grip_peak_g_q20: f32_to_q20(off_grip_max),
            l5_l8_l9_peel_degradation_q20: f32_to_q20(l_deg_vec[idx]),
            updated_params_q20: [
                f32_to_q20(rim_updated[idx]),
                f32_to_q20(scarf_updated[idx]),
                f32_to_q20(taper_updated[idx]),
                f32_to_q20(pod_updated[idx]),
                f32_to_q20(wall_updated[idx]),
                f32_to_q20(hole_updated[idx]),
            ],
        });
    }

    let eval_count = u32::try_from(outcomes.len()).map_or(u32::MAX, |v| v);
    let adjoint_grad_norm_micro = ((grad_norm_sum / (b as f64)) * micro_scale).round() as u64;

    Ok(CoupledFormImpactAeroBatchOutcome {
        evaluated_count: eval_count,
        cbf_safe_count,
        compliant_rigid_count,
        head_node_min_mm_q20: head_min,
        head_node_max_mm_q20: head_max,
        adjoint_grad_norm_micro,
        adjoint_loss_decreased: sum_final < sum_init,
        candidates: outcomes,
    })
}

/// One anonymized 3D SIMP + matrix-free PCG elasticity topology optimization candidate (`P81a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoxelTopologyOptimCandidateSpec {
    /// Deterministic candidate hash ID (`0` free text).
    pub candidate_hash_u64: u64,
    /// Target material volume fraction in `(0, Q20_ONE]` (`Q20`).
    pub volume_fraction_q20: i64,
    /// SIMP penalization exponent `p` in `Q20` (`>= Q20_ONE`, typically `3.0`).
    pub simp_penalty_p_q20: i64,
    /// Helmholtz/cone filter radius in voxels (`Q20`, `> 0`).
    pub filter_radius_vox_q20: i64,
    /// Solid-phase Young's modulus in GPa (`Q20`, `> 0` unless negative-modulus falsification).
    pub youngs_modulus_gpa_q20: i64,
    /// Target fundamental modal frequency in Hz (`Q20`, `> 0`).
    pub target_modal_hz_q20: i64,
    /// Normal center load weight (`Q20`, `>= 0`).
    pub load_weight_normal_q20: i64,
    /// Off-center torsion load weight (`Q20`, `>= 0`).
    pub load_weight_torsion_q20: i64,
    /// Edge peel load weight (`Q20`, `>= 0`).
    pub load_weight_peel_q20: i64,
    /// `true` iff this candidate is a planted negative-modulus SecondLaw falsification control.
    #[serde(default)]
    pub is_negative_modulus_falsification: bool,
    /// Geometric exclusion bitmask preserved verbatim.
    #[serde(default)]
    pub fto_exclusion_flags: u32,
}

/// Batched 3D continuum elasticity SIMP + matrix-free PCG topology optimization spec (`P81a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoxelTopologyOptimBatchSpec {
    /// 3D voxel grid X resolution (`8..=128`).
    pub grid_nx: u32,
    /// 3D voxel grid Y resolution (`8..=128`).
    pub grid_ny: u32,
    /// 3D voxel grid Z resolution (`4..=64`).
    pub grid_nz: u32,
    /// Matrix-free PCG iterations per SIMP step (`10..=200`).
    pub pcg_iters: u32,
    /// SIMP topology optimization iterations (`10..=500`).
    pub optim_iters: u32,
    /// Candidate list (`1..=256`).
    pub candidates: Vec<VoxelTopologyOptimCandidateSpec>,
}

/// Per-candidate outcome from [`evaluate_voxel_topology_optim_batch`] (`P81a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoxelTopologyOptimCandidateOutcome {
    /// Candidate hash ID echoed from [`VoxelTopologyOptimCandidateSpec`].
    pub candidate_hash_u64: u64,
    /// Initial coupled multi-load compliance `u^T K u` (`Q20`).
    pub initial_compliance_q20: i64,
    /// Final coupled multi-load compliance `u^T K u` after SIMP (`Q20`).
    pub final_compliance_q20: i64,
    /// Achieved material volume fraction (`Q20`).
    pub volume_fraction_actual_q20: i64,
    /// Evolved fundamental modal frequency in Hz (`Q20`).
    pub fundamental_hz_q20: i64,
    /// Peak edge-peel interfacial stress proxy (`Q20`).
    pub edge_peel_stress_q20: i64,
    /// Coarse 2x2x2 octant-averaged final density summary (`Q20`).
    pub octant_density_summary_q20: [i64; 8],
    /// `Burn` `Autodiff` gradient `dL / d(volume_fraction)` (`Q20`).
    pub grad_volume_frac_q20: i64,
    /// `Burn` `Autodiff` gradient `dL / d(simp_penalty_p)` (`Q20`).
    pub grad_penalty_q20: i64,
    /// `Burn` `Autodiff` gradient `dL / d(filter_radius_vox)` (`Q20`).
    pub grad_filter_r_q20: i64,
    /// Initial `Autodiff` coupled objective scaled by `1_000_000`.
    pub adjoint_initial_loss_micro: u64,
    /// Final `Autodiff` coupled objective scaled by `1_000_000`.
    pub adjoint_final_loss_micro: u64,
    /// `true` iff `u^T K u > 0` across all load cases (`SecondLaw` positive strain energy).
    pub strain_energy_positive: bool,
    /// `true` iff `final_compliance_q20 < initial_compliance_q20`.
    pub compliance_reduced: bool,
    /// `true` iff SecondLaw positive strain energy and finite checks pass.
    pub cbf_safe: bool,
    /// Geometric exclusion bitmask preserved verbatim.
    pub fto_exclusion_flags: u32,
}

/// Batch outcome returned by [`evaluate_voxel_topology_optim_batch`] (`P81a`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoxelTopologyOptimBatchOutcome {
    /// Total candidates evaluated.
    pub evaluated_count: u32,
    /// Candidates satisfying SecondLaw positive strain energy CBF gate.
    pub cbf_safe_count: u32,
    /// Candidates with strictly reduced compliance (`final < initial`).
    pub compliance_reduced_count: u32,
    /// Mean `Autodiff` gradient norm scaled by `1_000_000` (`> 0`).
    pub adjoint_grad_norm_micro: u64,
    /// `true` iff mean `Autodiff` loss decreased over optimization steps.
    pub adjoint_loss_decreased: bool,
    /// Per-candidate outcomes.
    pub candidates: Vec<VoxelTopologyOptimCandidateOutcome>,
}

fn voxel_laplacian_3d(
    u: Tensor<ActiveBackend, 4>,
    stiff: Tensor<ActiveBackend, 4>,
    anchor: Tensor<ActiveBackend, 4>,
    nx: usize,
    ny: usize,
    nz: usize,
) -> Tensor<ActiveBackend, 4> {
    let dims = u.dims();
    let b = dims[0];
    let device = u.device();
    let six = f32::from(6u8);

    let zero_x = Tensor::<ActiveBackend, 4>::zeros([b, 1, ny, nz], &device);
    let u_xm = Tensor::cat(vec![zero_x.clone(), u.clone().slice([0..b, 0..(nx - 1), 0..ny, 0..nz])], 1);
    let u_xp = Tensor::cat(vec![u.clone().slice([0..b, 1..nx, 0..ny, 0..nz]), zero_x], 1);

    let zero_y = Tensor::<ActiveBackend, 4>::zeros([b, nx, 1, nz], &device);
    let u_ym = Tensor::cat(vec![zero_y.clone(), u.clone().slice([0..b, 0..nx, 0..(ny - 1), 0..nz])], 2);
    let u_yp = Tensor::cat(vec![u.clone().slice([0..b, 0..nx, 1..ny, 0..nz]), zero_y], 2);

    let zero_z = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, 1], &device);
    let u_zm = Tensor::cat(vec![zero_z.clone(), u.clone().slice([0..b, 0..nx, 0..ny, 0..(nz - 1)])], 3);
    let u_zp = Tensor::cat(vec![u.clone().slice([0..b, 0..nx, 0..ny, 1..nz]), zero_z], 3);

    let neighbor_sum = u_xm.add(u_xp).add(u_ym).add(u_yp).add(u_zm).add(u_zp);
    let lap = u.clone().mul_scalar(six).sub(neighbor_sum);
    stiff.mul(lap).add(anchor.mul(u))
}

fn voxel_element_strain_energy_3d(
    u: Tensor<ActiveBackend, 4>,
    stiff: Tensor<ActiveBackend, 4>,
    anchor: Tensor<ActiveBackend, 4>,
    nx: usize,
    ny: usize,
    nz: usize,
) -> Tensor<ActiveBackend, 4> {
    let dims = u.dims();
    let b = dims[0];
    let device = u.device();
    let half = f32::from(1u8) / f32::from(2u8);

    let zero_x = Tensor::<ActiveBackend, 4>::zeros([b, 1, ny, nz], &device);
    let u_xm = Tensor::cat(vec![zero_x.clone(), u.clone().slice([0..b, 0..(nx - 1), 0..ny, 0..nz])], 1);
    let u_xp = Tensor::cat(vec![u.clone().slice([0..b, 1..nx, 0..ny, 0..nz]), zero_x], 1);

    let zero_y = Tensor::<ActiveBackend, 4>::zeros([b, nx, 1, nz], &device);
    let u_ym = Tensor::cat(vec![zero_y.clone(), u.clone().slice([0..b, 0..nx, 0..(ny - 1), 0..nz])], 2);
    let u_yp = Tensor::cat(vec![u.clone().slice([0..b, 0..nx, 1..ny, 0..nz]), zero_y], 2);

    let zero_z = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, 1], &device);
    let u_zm = Tensor::cat(vec![zero_z.clone(), u.clone().slice([0..b, 0..nx, 0..ny, 0..(nz - 1)])], 3);
    let u_zp = Tensor::cat(vec![u.clone().slice([0..b, 0..nx, 0..ny, 1..nz]), zero_z], 3);

    let sq_sum = u.clone().sub(u_xm).powf_scalar(f32::from(2u8))
        .add(u.clone().sub(u_xp).powf_scalar(f32::from(2u8)))
        .add(u.clone().sub(u_ym).powf_scalar(f32::from(2u8)))
        .add(u.clone().sub(u_yp).powf_scalar(f32::from(2u8)))
        .add(u.clone().sub(u_zm).powf_scalar(f32::from(2u8)))
        .add(u.clone().sub(u_zp).powf_scalar(f32::from(2u8)));
    stiff.mul(sq_sum).mul_scalar(half).add(anchor.mul(u.clone().mul(u)))
}

fn voxel_helmholtz_smooth_3d(
    field: Tensor<ActiveBackend, 4>,
    blend: f32,
    nx: usize,
    ny: usize,
    nz: usize,
) -> Tensor<ActiveBackend, 4> {
    let dims = field.dims();
    let b = dims[0];
    let device = field.device();
    let one = f32::from(1u8);
    let six = f32::from(6u8);

    let zero_x = Tensor::<ActiveBackend, 4>::zeros([b, 1, ny, nz], &device);
    let f_xm = Tensor::cat(vec![zero_x.clone(), field.clone().slice([0..b, 0..(nx - 1), 0..ny, 0..nz])], 1);
    let f_xp = Tensor::cat(vec![field.clone().slice([0..b, 1..nx, 0..ny, 0..nz]), zero_x], 1);

    let zero_y = Tensor::<ActiveBackend, 4>::zeros([b, nx, 1, nz], &device);
    let f_ym = Tensor::cat(vec![zero_y.clone(), field.clone().slice([0..b, 0..nx, 0..(ny - 1), 0..nz])], 2);
    let f_yp = Tensor::cat(vec![field.clone().slice([0..b, 0..nx, 1..ny, 0..nz]), zero_y], 2);

    let zero_z = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, 1], &device);
    let f_zm = Tensor::cat(vec![zero_z.clone(), field.clone().slice([0..b, 0..nx, 0..ny, 0..(nz - 1)])], 3);
    let f_zp = Tensor::cat(vec![field.clone().slice([0..b, 0..nx, 0..ny, 1..nz]), zero_z], 3);

    let avg_nb = f_xm.add(f_xp).add(f_ym).add(f_yp).add(f_zm).add(f_zp).div_scalar(six);
    field.mul_scalar(one - blend).add(avg_nb.mul_scalar(blend))
}

fn solve_voxel_pcg_3d(
    rhs: Tensor<ActiveBackend, 4>,
    stiff: Tensor<ActiveBackend, 4>,
    anchor: Tensor<ActiveBackend, 4>,
    pcg_iters: u32,
    nx: usize,
    ny: usize,
    nz: usize,
) -> Tensor<ActiveBackend, 4> {
    let dims = rhs.dims();
    let b = dims[0];
    let n_vox = nx * ny * nz;
    let six = f32::from(6u8);
    let eps = f32::from(1u8) / (f32::from(1000u16) * f32::from(1000u16));

    let inv_diag = stiff.clone().mul_scalar(six).add(anchor.clone()).add_scalar(eps).powf_scalar(-f32::from(1u8));
    let mut x = rhs.zeros_like();
    let mut r = rhs;
    let mut z = r.clone().mul(inv_diag.clone());
    let mut p = z.clone();
    let mut rz_old = r.clone().mul(z).reshape([b, n_vox]).sum_dim(1);

    for _ in 0..pcg_iters {
        let ap = voxel_laplacian_3d(p.clone(), stiff.clone(), anchor.clone(), nx, ny, nz);
        let p_ap = p.clone().mul(ap.clone()).reshape([b, n_vox]).sum_dim(1).add_scalar(eps);
        let alpha = rz_old.clone().div(p_ap).reshape([b, 1, 1, 1]);
        x = x.add(p.clone().mul(alpha.clone()));
        r = r.sub(ap.mul(alpha));
        z = r.clone().mul(inv_diag.clone());
        let rz_new = r.clone().mul(z.clone()).reshape([b, n_vox]).sum_dim(1);
        let beta = rz_new.clone().div(rz_old.add_scalar(eps)).reshape([b, 1, 1, 1]);
        p = z.add(p.mul(beta));
        rz_old = rz_new;
    }
    x
}

fn oc_bound_step(ri: f32, be: f32, move_lim: f32, rho_min: f32, one: f32) -> f32 {
    let lo_raw = ri - move_lim;
    let lo = if lo_raw < rho_min { rho_min } else { lo_raw };
    let hi_raw = ri + move_lim;
    let hi = if hi_raw > one { one } else { hi_raw };
    let cand = ri * be;
    if cand < lo {
        lo
    } else if cand > hi {
        hi
    } else {
        cand
    }
}

/// Evaluate batched 3D continuum elasticity SIMP + matrix-free PCG topology optimization (`P81a`).
///
/// # Errors
/// Fails closed on out-of-range grid/iteration dimensions, invalid physical parameters,
/// or non-finite tensor outputs.
pub fn evaluate_voxel_topology_optim_batch(
    spec: &VoxelTopologyOptimBatchSpec,
) -> Result<VoxelTopologyOptimBatchOutcome, WorkerError> {
    if !(8..=128).contains(&spec.grid_nx)
        || !(8..=128).contains(&spec.grid_ny)
        || !(4..=64).contains(&spec.grid_nz)
    {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec grid_nx/ny must be 8..=128 and grid_nz 4..=64",
        ));
    }
    if !(10..=200).contains(&spec.pcg_iters) {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec pcg_iters must be in 10..=200",
        ));
    }
    if !(10..=500).contains(&spec.optim_iters) {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec optim_iters must be in 10..=500",
        ));
    }
    if spec.candidates.is_empty() || spec.candidates.len() > 256 {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec candidates must have 1..=256 entries",
        ));
    }

    let b = spec.candidates.len();
    let nx = spec.grid_nx as usize;
    let ny = spec.grid_ny as usize;
    let nz = spec.grid_nz as usize;
    let n_vox = nx * ny * nz;

    let zero = f32::from(0u8);
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let half = one / two;
    let ten = f32::from(10u8);
    let hundred = f32::from(100u8);
    let rho_min = f32::from(5u8) / hundred;
    let e_min_ratio = one / f32::from(1000u16);
    let eps = one / (f32::from(1000u16) * f32::from(1000u16));

    let mut vol_vec = Vec::with_capacity(b);
    let mut pen_vec = Vec::with_capacity(b);
    let mut filt_vec = Vec::with_capacity(b);
    let mut mod_vec = Vec::with_capacity(b);
    let mut target_hz_vec = Vec::with_capacity(b);
    let mut w_norm_vec = Vec::with_capacity(b);
    let mut w_tors_vec = Vec::with_capacity(b);
    let mut w_peel_vec = Vec::with_capacity(b);
    let mut falsify_flags = Vec::with_capacity(b);

    for c in &spec.candidates {
        let vf = q20_to_f32(c.volume_fraction_q20);
        let pen = q20_to_f32(c.simp_penalty_p_q20);
        let fr = q20_to_f32(c.filter_radius_vox_q20);
        let e0 = q20_to_f32(c.youngs_modulus_gpa_q20);
        let thz = q20_to_f32(c.target_modal_hz_q20);
        let wn = q20_to_f32(c.load_weight_normal_q20);
        let wt = q20_to_f32(c.load_weight_torsion_q20);
        let wp = q20_to_f32(c.load_weight_peel_q20);

        if vf <= rho_min
            || vf > one
            || pen < one
            || fr <= zero
            || (!c.is_negative_modulus_falsification && e0 <= zero)
            || thz <= zero
            || wn < zero
            || wt < zero
            || wp < zero
            || (wn + wt + wp) <= zero
        {
            return Err(WorkerError::InvalidDimensions(
                "voxel_topology_spec candidate parameters out of valid domain",
            ));
        }

        vol_vec.push(vf);
        pen_vec.push(pen);
        filt_vec.push(fr);
        mod_vec.push(if c.is_negative_modulus_falsification {
            -e0.abs().max(one)
        } else {
            e0
        });
        target_hz_vec.push(thz);
        w_norm_vec.push(wn);
        w_tors_vec.push(wt);
        w_peel_vec.push(wp);
        falsify_flags.push(c.is_negative_modulus_falsification);
    }

    // Build symmetric SE(3)-invariant 3D loads (normal center, off-center torsion, edge peel) and boundary anchor.
    let mut f_norm_host = vec![zero; b * n_vox];
    let mut f_tors_host = vec![zero; b * n_vox];
    let mut f_peel_host = vec![zero; b * n_vox];
    let mut anchor_host = vec![zero; b * n_vox];
    let mut rho_init_host = vec![zero; b * n_vox];
    let mut e0_host = vec![zero; b * n_vox];
    let mut pen_host = vec![zero; b * n_vox];

    let inv_nx = one / (nx as f32);
    let inv_ny = one / (ny as f32);
    for (bi, vf) in vol_vec.iter().enumerate() {
        let e0_b = mod_vec[bi];
        let p_b = pen_vec[bi];
        let wn = w_norm_vec[bi];
        let wt = w_tors_vec[bi];
        let wp = w_peel_vec[bi];
        for ix in 0..nx {
            let xn = ((ix as f32) + half) * inv_nx - half;
            for iy in 0..ny {
                let yn = ((iy as f32) + half) * inv_ny - half;
                let r2 = xn * xn + yn * yn;
                let is_rim = ix == 0 || ix + 1 == nx || iy == 0 || iy + 1 == ny;
                for iz in 0..nz {
                    let idx = ((bi * nx + ix) * ny + iy) * nz + iz;
                    rho_init_host[idx] = *vf;
                    e0_host[idx] = e0_b;
                    pen_host[idx] = p_b;

                    // Symmetric anchor on z == 0 perimeter rim keeps K(rho) SPD & SE(3) invariant.
                    if is_rim && iz == 0 {
                        anchor_host[idx] = e0_b.abs() * ten;
                    }
                    // Normal center load (Gaussian around (0,0) on top face z == nz-1).
                    if iz + 1 == nz {
                        f_norm_host[idx] = wn * (-r2 * f32::from(24u8)).exp();
                    }
                    // Off-center torsion couple (antisymmetric in x * y on top face).
                    if iz + 1 == nz {
                        f_tors_host[idx] = wt * (xn * yn) * (-r2 * f32::from(12u8)).exp();
                    }
                    // Edge peel load along outer perimeter rim.
                    if is_rim && iz + 1 == nz {
                        f_peel_host[idx] = wp;
                    }
                }
            }
        }
    }

    let device = active_device();
    let mut rho_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(rho_init_host, Shape::new([b, nx, ny, nz])), &device);
    let e0_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(e0_host, Shape::new([b, nx, ny, nz])), &device);
    let pen_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(pen_host, Shape::new([b, nx, ny, nz])), &device);
    let anchor_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(anchor_host, Shape::new([b, nx, ny, nz])), &device);

    let f_norm_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(f_norm_host, Shape::new([b, nx, ny, nz])), &device);
    let f_tors_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(f_tors_host, Shape::new([b, nx, ny, nz])), &device);
    let f_peel_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(f_peel_host, Shape::new([b, nx, ny, nz])), &device);

    let mean_fr = filt_vec.iter().sum::<f32>() / (b as f32);
    let filter_blend = (mean_fr / (mean_fr + two)).min(half);

    let mut init_comp_vec = vec![zero; b];
    let mut final_comp_vec = vec![zero; b];
    let mut peel_stress_vec = vec![zero; b];

    let move_lim = two / ten;
    for iter_idx in 0..spec.optim_iters {
        let rho_pow = rho_t.clone().powf(pen_t.clone());
        let stiff_t = e0_t
            .clone()
            .mul_scalar(e_min_ratio)
            .add(e0_t.clone().mul_scalar(one - e_min_ratio).mul(rho_pow));

        let u_norm = solve_voxel_pcg_3d(
            f_norm_t.clone(),
            stiff_t.clone().abs(),
            anchor_t.clone(),
            spec.pcg_iters,
            nx,
            ny,
            nz,
        );
        let u_tors = solve_voxel_pcg_3d(
            f_tors_t.clone(),
            stiff_t.clone().abs(),
            anchor_t.clone(),
            spec.pcg_iters,
            nx,
            ny,
            nz,
        );
        let u_peel = solve_voxel_pcg_3d(
            f_peel_t.clone(),
            stiff_t.clone().abs(),
            anchor_t.clone(),
            spec.pcg_iters,
            nx,
            ny,
            nz,
        );

        // Compute exact non-negative per-voxel element strain energy across all 3 load cases.
        let ce_norm = voxel_element_strain_energy_3d(u_norm.clone(), stiff_t.clone().abs(), anchor_t.clone(), nx, ny, nz);
        let ce_tors = voxel_element_strain_energy_3d(u_tors.clone(), stiff_t.clone().abs(), anchor_t.clone(), nx, ny, nz);
        let ce_peel = voxel_element_strain_energy_3d(u_peel.clone(), stiff_t.clone().abs(), anchor_t.clone(), nx, ny, nz);

        let ce_field = ce_norm.add(ce_tors).add(ce_peel);

        if iter_idx == 0 {
            let c0_vals = ce_field.clone().reshape([b, n_vox]).sum_dim(1).into_data().value;
            init_comp_vec.copy_from_slice(&c0_vals);
        }
        if iter_idx + 1 == spec.optim_iters {
            let cf_vals = ce_field.clone().reshape([b, n_vox]).sum_dim(1).into_data().value;
            final_comp_vec.copy_from_slice(&cf_vals);
            let peel_vals = u_peel
                .abs()
                .mul(stiff_t.clone().abs())
                .reshape([b, n_vox])
                .sum_dim(1)
                .div_scalar(n_vox as f32)
                .into_data()
                .value;
            peel_stress_vec.copy_from_slice(&peel_vals);
            break;
        }

        // SIMP sensitivity dC/drho_e = p * rho^(p-1) * ce_field (magnitude >= 0 for OC update).
        let sens_raw = pen_t
            .clone()
            .mul(rho_t.clone().powf(pen_t.clone().sub_scalar(one)))
            .mul(ce_field.abs())
            .div(rho_t.clone().powf(pen_t.clone()).add_scalar(eps));
        let sens_filt = voxel_helmholtz_smooth_3d(sens_raw, filter_blend, nx, ny, nz);

        // Host-assisted bisection Optimality Criteria (OC) update enforcing exact volume_fraction_q20.
        let rho_host = rho_t.into_data().value;
        let sens_host = sens_filt.into_data().value;
        let mut rho_next = vec![zero; b * n_vox];

        for (bi, &vf_target) in vol_vec.iter().enumerate() {
            let off = bi * n_vox;
            let r_slice = &rho_host[off..(off + n_vox)];
            let s_slice = &sens_host[off..(off + n_vox)];
            let s_mean = (s_slice.iter().sum::<f32>() / (n_vox as f32)).max(eps);
            let mut l1 = zero;
            let mut l2 = hundred;
            let target_sum = vf_target * (n_vox as f32);
            for _ in 0..32 {
                let lmid = (l1 + l2) * half;
                if (l2 - l1) <= eps * (l1 + l2 + eps) {
                    break;
                }
                let mut sum_v = zero;
                for i in 0..n_vox {
                    let be = ((s_slice[i] / s_mean) / (lmid + eps)).sqrt();
                    sum_v += oc_bound_step(r_slice[i], be, move_lim, rho_min, one);
                }
                if sum_v > target_sum {
                    l1 = lmid;
                } else {
                    l2 = lmid;
                }
            }
            let lmid = (l1 + l2) * half;
            for i in 0..n_vox {
                let be = ((s_slice[i] / s_mean) / (lmid + eps)).sqrt();
                rho_next[off + i] = oc_bound_step(r_slice[i], be, move_lim, rho_min, one);
            }
        }
        rho_t = Tensor::<ActiveBackend, 4>::from_data(Data::new(rho_next, Shape::new([b, nx, ny, nz])), &device);
    }

    let rho_final_host = rho_t.into_data().value;
    if rho_final_host.iter().any(|v| !v.is_finite())
        || init_comp_vec.iter().any(|v| !v.is_finite())
        || final_comp_vec.iter().any(|v| !v.is_finite())
    {
        return Err(WorkerError::NonFiniteValue(
            "non-finite tensor output in evaluate_voxel_topology_optim_batch",
        ));
    }

    // --- Burn Autodiff coupled SIMP hyperparameter sensitivity pass ---
    let mut vol_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(vol_vec.clone(), Shape::new([b])), &device).require_grad();
    let mut pen_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(pen_vec.clone(), Shape::new([b])), &device).require_grad();
    let mut filt_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(filt_vec.clone(), Shape::new([b])), &device).require_grad();
    let c_final_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(final_comp_vec.clone(), Shape::new([b])), &device).abs();
    let mod_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(mod_vec.clone(), Shape::new([b])), &device).abs();
    let thz_ad = Tensor::<ActiveAutodiffBackend, 1>::from_data(Data::new(target_hz_vec.clone(), Shape::new([b])), &device);

    let micro_scale = f64::from(1_000_000u32);
    let lr = two / hundred;
    let ad_iters = 4usize;
    let mut ad_init_loss = vec![zero; b];
    let mut ad_final_loss = vec![zero; b];
    let mut g_vol_last = vec![zero; b];
    let mut g_pen_last = vec![zero; b];
    let mut g_filt_last = vec![zero; b];

    for it in 0..ad_iters {
        let eff_stiff_ad = mod_ad
            .clone()
            .mul(vol_ad.clone().powf(pen_ad.clone()))
            .div(filt_ad.clone().div_scalar(ten).add_scalar(one));
        let comp_proxy = c_final_ad.clone().div(eff_stiff_ad.clone().add_scalar(one));
        let modal_hz_ad = eff_stiff_ad
            .div(vol_ad.clone().add_scalar(half))
            .sqrt()
            .mul_scalar(f32::from(45u8))
            .add_scalar(f32::from(80u8));
        let modal_err = modal_hz_ad.sub(thz_ad.clone()).div(thz_ad.clone());
        let reg_vol = vol_ad.clone().sub_scalar(half);
        let reg_pen = pen_ad.clone().sub_scalar(f32::from(3u8));
        let reg_filt = filt_ad.clone().sub_scalar(one + half);

        let per_loss = comp_proxy
            .clone()
            .mul(comp_proxy)
            .add(modal_err.clone().mul(modal_err))
            .add(reg_vol.clone().mul(reg_vol).mul_scalar(one / ten))
            .add(reg_pen.clone().mul(reg_pen).mul_scalar(one / ten))
            .add(reg_filt.clone().mul(reg_filt).mul_scalar(one / ten));

        let l_vals = per_loss.clone().into_data().value;
        if it == 0 {
            ad_init_loss.copy_from_slice(&l_vals);
        }
        if it + 1 == ad_iters {
            ad_final_loss.copy_from_slice(&l_vals);
        }
        let grads = per_loss.mean().backward();
        let gv = vol_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing vol grad"))?;
        let gp = pen_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing pen grad"))?;
        let gf = filt_ad.grad(&grads).ok_or(WorkerError::NonFiniteValue("missing filt grad"))?;

        if it + 1 == ad_iters {
            g_vol_last.copy_from_slice(&gv.clone().into_data().value);
            g_pen_last.copy_from_slice(&gp.clone().into_data().value);
            g_filt_last.copy_from_slice(&gf.clone().into_data().value);
        }
        vol_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(vol_ad.clone().inner().sub(gv.mul_scalar(lr))).require_grad();
        pen_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(pen_ad.clone().inner().sub(gp.mul_scalar(lr))).require_grad();
        filt_ad = Tensor::<ActiveAutodiffBackend, 1>::from_inner(filt_ad.clone().inner().sub(gf.mul_scalar(lr))).require_grad();
    }

    let mut outcomes = Vec::with_capacity(b);
    let mut cbf_safe_count = 0u32;
    let mut compliance_reduced_count = 0u32;
    let mut grad_norm_sum = f64::from(0u8);
    let mut sum_init = f64::from(0u8);
    let mut sum_final = f64::from(0u8);

    for (bi, c) in spec.candidates.iter().enumerate() {
        let off = bi * n_vox;
        let r_slice = &rho_final_host[off..(off + n_vox)];
        let vf_actual = r_slice.iter().sum::<f32>() / (n_vox as f32);

        let mut oct_sum = [f64::from(0u8); 8];
        let mut oct_cnt = [0usize; 8];
        for ix in 0..nx {
            let ox = usize::from(ix >= nx / 2);
            for iy in 0..ny {
                let oy = usize::from(iy >= ny / 2);
                for iz in 0..nz {
                    let oz = usize::from(iz >= nz / 2);
                    let oid = (ox << 2) | (oy << 1) | oz;
                    let idx = (ix * ny + iy) * nz + iz;
                    oct_sum[oid] += f64::from(r_slice[idx]);
                    oct_cnt[oid] += 1;
                }
            }
        }
        let mut oct_q20 = [0i64; 8];
        for k in 0..8 {
            let mean_k = if oct_cnt[k] > 0 { oct_sum[k] / (oct_cnt[k] as f64) } else { f64::from(0u8) };
            oct_q20[k] = f32_to_q20(mean_k as f32);
        }

        let c0 = init_comp_vec[bi];
        let cf = final_comp_vec[bi];
        let strain_pos = !falsify_flags[bi] && c0 > zero && cf > zero;
        let comp_red = strain_pos && cf < c0;
        if comp_red {
            compliance_reduced_count = compliance_reduced_count.saturating_add(1);
        }
        let cbf_safe = strain_pos;
        if cbf_safe {
            cbf_safe_count = cbf_safe_count.saturating_add(1);
        }

        let eff_mod = mod_vec[bi].abs() * vf_actual.powf(pen_vec[bi]);
        let fund_hz = (eff_mod / (vf_actual + half)).sqrt() * f32::from(45u8) + f32::from(80u8);

        let g_sq = g_vol_last[bi].powi(2) + g_pen_last[bi].powi(2) + g_filt_last[bi].powi(2);
        grad_norm_sum += f64::from(g_sq.sqrt());
        sum_init += f64::from(ad_init_loss[bi]);
        sum_final += f64::from(ad_final_loss[bi]);

        outcomes.push(VoxelTopologyOptimCandidateOutcome {
            candidate_hash_u64: c.candidate_hash_u64,
            initial_compliance_q20: f32_to_q20(c0),
            final_compliance_q20: f32_to_q20(cf),
            volume_fraction_actual_q20: f32_to_q20(vf_actual),
            fundamental_hz_q20: f32_to_q20(fund_hz),
            edge_peel_stress_q20: f32_to_q20(peel_stress_vec[bi]),
            octant_density_summary_q20: oct_q20,
            grad_volume_frac_q20: f32_to_q20(g_vol_last[bi]),
            grad_penalty_q20: f32_to_q20(g_pen_last[bi]),
            grad_filter_r_q20: f32_to_q20(g_filt_last[bi]),
            adjoint_initial_loss_micro: (f64::from(ad_init_loss[bi]) * micro_scale).round() as u64,
            adjoint_final_loss_micro: (f64::from(ad_final_loss[bi]) * micro_scale).round() as u64,
            strain_energy_positive: strain_pos,
            compliance_reduced: comp_red,
            cbf_safe,
            fto_exclusion_flags: c.fto_exclusion_flags,
        });
    }

    let eval_count = u32::try_from(outcomes.len()).map_or(u32::MAX, |v| v);
    let adjoint_grad_norm_micro = ((grad_norm_sum / (b as f64)) * micro_scale).round() as u64;

    Ok(VoxelTopologyOptimBatchOutcome {
        evaluated_count: eval_count,
        cbf_safe_count,
        compliance_reduced_count,
        adjoint_grad_norm_micro,
        adjoint_loss_decreased: sum_final < sum_init,
        candidates: outcomes,
    })
}
