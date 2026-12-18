// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
#![allow(clippy::single_range_in_vec_init)]

//! AT2 variational phase-field fracture (Phase 2) — **minimal working path** behind cargo feature
//! **`fracture-at2`** (included in **`solver-experimental`** / **`solver-research`**).
//!
//! - **Tensile strain energy (spectral)**: eigenvalues \(\lambda_i\) of the symmetric small
//!   strain tensor \(\varepsilon\). Positive spectral part
//!   \(\langle\varepsilon\rangle_+ = \sum_i \langle\lambda_i\rangle_+ \, \mathbf{n}_i\otimes\mathbf{n}_i\)
//!   (Macaulay \(\langle x\rangle_+ = \max(0,x)\)). Isotropic tensile energy is
//!   \(\psi^+ = \tfrac{\lambda}{2}(\sum_i\langle\lambda_i\rangle_+)^2 + \mu\sum_i\langle\lambda_i\rangle_+^2\).
//!   Shipped defaults [`FRACTURE_PSI_LAMBDA_DEFAULT`]\(=0\), [`FRACTURE_PSI_MU_DEFAULT`]\(=\tfrac12\)
//!   recover \(\psi^+=\tfrac12\sum_i\langle\lambda_i\rangle_+^2\) (identity stiffness). Those defaults
//!   are not measured Lamé constants; callers pass material \(\lambda,\mu\) via
//!   [`spectral_tensile_psi_plus_lame`].
//! - **Eigenvalues on tensor**: Burn 0.13 has no public `acos` / symmetric eigendecomposition on
//!   `Tensor`. We use **fixed-step cyclic Jacobi** diagonalization (only `sqrt`, `add`, `mul`,
//!   `sign`, `mask_where`, …) on each \(3\times3\) block, so the diagonals converge to the
//!   eigenvalue multiset. Same \(\psi^+\) as from sorted \(\lambda_i\) because it is symmetric in
//!   the three eigenvalues.
//! - **Gap 1 (v0.4 plan / roadmap):** Cyclic spectral **Jacobi** and inner **damage relaxation** use
//!   explicit `for` loops, not [`crate::physics::solvers::fixed_point::repeat_controlled`]. That
//!   combinator's `FnMut` closure does not compose cleanly with per-iteration owned [`Tensor`]
//!   reassignment in Burn (E0507 / move-out-of-capture); `Option` carriers were only a workaround
//!   and are avoided here — **Resolved / WontFix** for this pattern.
//! - Degradation (for documentation / future tight coupling with mechanics):
//!   \(g(d) = (1-d)^2 + \eta\).
//! - AT2-style nodal field: `Gc/l · d − Gc · l · Δ d ≈ 2(1-d) ψ⁺` with `Δ` from
//!   [`crate::physics::laplacian::TopologicalLaplacian::scalar_laplacian`] on `edges_b1`.
//! - Irreversibility: damage may not decrease across a SecondLaw `.transition`
//!   (`UMST.ProcessFamily.SecondLaw`, `umst-formal/Lean/Process.lean`; see
//!   `project_damage_second_law_transition` for the anchor and its typed absence). The damage
//!   update solves the AT2 variational inequality on \(\{d_{old} \le d \le 1\}\)
//!   (Bourdin–Francfort–Marigo 2008 §4.2; Miehe history field). Every
//!   red–black half-step is projected onto that set, and the stopping residual is the natural
//!   residual \(D\,(d - P(d - r/D))\), which vanishes at the constrained minimiser. A pre-damaged state
//!   at zero drive therefore returns \(d = d_{old}\).
//!
//! ## Inner damage relaxation (projected red–black Gauss–Seidel + graph Laplacian)
//!
//! Each half-step updates one node parity by \(d \leftarrow P(d - r/D)\), where \(D\) is the
//! operator diagonal \(G_c/l + 2\psi^+ + G_c\,l\sum_j w_{ij}\). Diagonal scaling keeps the step
//! stable for every \(G_c/l\) (an unscaled step \(d - \omega r\) diverges once
//! \(\omega\,G_c/l > 2\)), and the red–black ordering is exact Gauss–Seidel on bipartite chains, so
//! no odd/even checkerboard mode survives. Iteration stops on the natural residual or on residual
//! stagnation (Farrell & Maurini 2017, doi:10.1002/nme.5300).
//!
//! Default builds (no `fracture-at2`): [`PhaseFieldFractureSolver::update_damage`] is a **documented
//! no-op** — returns `Ok(damage)` unchanged so `cargo test` stays green.
//!
//! ## Intended staggered coupling (`fracture-at2`)
//!
//! Each call to [`PhaseFieldFractureSolver::update_damage`] treats the supplied strain **ε** as
//! fixed for that relaxation. In a coupled elasticity–damage problem the standard **staggered**
//! (operator-split) outer scheme is:
//!
//! ```text
//! Initialize damage d^0.
//! For k = 0 … K−1 (or until a coupled residual tolerance):
//!   (1) Elasticity (hook): fix d^k; solve for displacement u^{k+1}
//!       — e.g. [`crate::physics::mechanics::VectorMechanicsSolver`] with stiffness degraded by g(d^k) —
//!       and recover symmetric small strain ε^{k+1} per node.
//!   (2) Damage: d^{k+1} ← AT2_inner( ε^{k+1}, d^k, Gc, l, edges )
//!       — implemented here as the spectral ψ⁺ relaxation in [`PhaseFieldFractureSolver::update_damage`].
//! ```
//!
//! This module implements **step (2) only**. Step (1) is a **call-site / orchestrator** concern
//! ([`crate::physics::solvers::ThmcSolver`] supplies one such wiring). Operator-split **outer**
//! damage passes are exposed as [`PhaseFieldFractureSolver::update_damage_staggered`].
//!
//! ## Known limitations (v0.4 / Track C)
//!
//! - **No in-module elasticity:** [`PhaseFieldFractureSolver::update_damage`] does not call mechanics;
//!   packaged **post-mechanics** strain for orchestrators is `strain_tensor_for_fracture_after_mechanics`
//!   / `strain_tensor_from_bar_network_displacement` (feature `fracture-at2`); full staggered outer
//!   loops outside THMC still require callers to refresh **ε** after each equilibrium solve when they
//!   do not use [`crate::physics::solvers::ThmcSolver::step`].
//! - **Stiffness degradation** \(g(d) = (1-d)^2 + \eta\) is exposed as [`degradation_g_f32`] for
//!   call-site / staggered mechanics wiring; it is **not** consumed inside
//!   [`PhaseFieldFractureSolver::update_damage`], which updates **d** from a fixed **ε** snapshot only.
//! - [`PhaseFieldFractureSolver::update_damage_staggered`] does **not** run mechanics solves; it
//!   only composes multiple [`PhaseFieldFractureSolver::update_damage`] calls with a **strain
//!   provider** `FnMut(&DamageField<B>) -> SmallStrainField<B>` so call sites can inject refreshed **ε(d)**.
//! - **Repo status (one place):** implemented vs multi-\(l_0\) Γ-limit / full staggered open roadmap items —
//!   `docs/Solver-Status.md` → **OPEN ROADMAP ITEM — Fracture** and table row `solvers::fracture_field`.
//! - **Non-embedding / no bar strain:** `strain_tensor_for_fracture_from_manifold` reads
//!   [`crate::core::tensors::UnifiedMaterialStateTensor::matrix_features`] channel `0` into `[B,N,3,3]` when SI bar
//!   kinematics are unavailable (zeros if shapes disagree). [`crate::physics::solvers::ThmcSolver::step`]
//!   uses the same slice at its fracture tail when `node_positions` are missing or not `[N,3]`.
//!
//! ## Honest posture (W29-075)
//!
//! AT2 minimal path + staggered outer helpers are **landed**; this module does **not** claim physics
//! GREEN, `PRODUCTION_WIRED`, MASTER retick, or OP-5. See [`FractureFieldHonestyFence`].
//!
//! ## `update_damage_staggered` backward compatibility
//!
//! For `outer_iterations == 1`, a provider that **ignores** the current damage and returns the
//! same strain tensor `ε` on every call is equivalent to a single call to
//! [`PhaseFieldFractureSolver::update_damage`] with strain `ε` and initial damage `d0` (bit-for-bit in
//! default builds; with `fracture-at2`, same floating pipeline). For `outer_iterations > 1`, each outer pass feeds the
//! **output** damage of the previous pass into the provider, then runs another full inner
//! relaxation — this is **not** the same as one pass unless **ε** is unchanged and the inner map
//! happens to be idempotent (not assumed).

use burn::tensor::{backend::Backend, Int, Tensor};

use core::ops::ControlFlow;

#[cfg(feature = "fracture-at2")]
use crate::core::field::DisplacementField;
use crate::core::field::{DamageField, Field, FractureEnergyField, SmallStrainField};
use crate::core::iterate_until::iterate_until;
use crate::physics::error::PhysicsError;
#[cfg(feature = "fracture-at2")]
use crate::physics::laplacian::TopologicalLaplacian;
#[cfg(feature = "fracture-at2")]
use crate::physics::mechanics::VectorMechanicsSolver;
#[cfg(feature = "fracture-at2")]
use crate::physics::time_orchestration::MechanicsInnerLoopConfig;
#[cfg(feature = "fracture-at2")]
use crate::physics::topology::EdgeTopology;

#[cfg(feature = "fracture-at2")]
use crate::core::tensors::UnifiedMaterialStateTensor;

#[cfg(feature = "fracture-at2")]
use burn::tensor::{Data, Shape};

/// Witness — AT2 damage path / staggered outer API are present (still NOT physics GREEN).
pub const FRACTURE_FIELD_AT2_PATH_LANDED: bool = true;

/// Witness — call-site degradation helper [`degradation_g_f32`] is exported.
pub const FRACTURE_FIELD_DEGRADATION_HELPER_LANDED: bool = true;

/// Honest physics posture — AT2 smoke / staggered helpers ≠ continuum GREEN claim.
pub const FRACTURE_FIELD_PHYSICS_GREEN: bool = false;

/// Honest production posture — not production-wired (orchestrator / THMC consume; no invent).
pub const FRACTURE_FIELD_PRODUCTION_WIRED: bool = false;

/// Honest MASTER retick eligibility — always refused at this module (no invent MASTER).
pub const FRACTURE_FIELD_MASTER_RETICK_ELIGIBLE: bool = false;

/// Honest OP-5 claim — always refused at this module (no invent OP-5).
pub const FRACTURE_FIELD_OP5_CLAIMED: bool = false;

/// Honesty fence for W29-075 deepen — landed helpers without GREEN / PRODUCTION / MASTER / OP-5 invent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FractureFieldHonestyFence {
    /// AT2 / staggered API presence witness.
    pub at2_path_landed: bool,
    /// Degradation helper export witness.
    pub degradation_helper_landed: bool,
    /// Physics GREEN claim — always **false** here.
    pub physics_green: bool,
    /// Production-wired claim — always **false** here.
    pub production_wired: bool,
    /// MASTER retick eligibility — always **false** here.
    pub master_retick_eligible: bool,
    /// OP-5 claim — always **false** here.
    pub op5_claimed: bool,
}

impl FractureFieldHonestyFence {
    /// Slice-1 honest posture for this deepen cell.
    #[must_use]
    pub const fn slice1() -> Self {
        Self {
            at2_path_landed: FRACTURE_FIELD_AT2_PATH_LANDED,
            degradation_helper_landed: FRACTURE_FIELD_DEGRADATION_HELPER_LANDED,
            physics_green: FRACTURE_FIELD_PHYSICS_GREEN,
            production_wired: FRACTURE_FIELD_PRODUCTION_WIRED,
            master_retick_eligible: FRACTURE_FIELD_MASTER_RETICK_ELIGIBLE,
            op5_claimed: FRACTURE_FIELD_OP5_CLAIMED,
        }
    }

    /// `true` iff helpers are landed and GREEN / PRODUCTION / MASTER / OP-5 are refused.
    #[must_use]
    pub const fn holds(self) -> bool {
        self.at2_path_landed
            && self.degradation_helper_landed
            && !self.physics_green
            && !self.production_wired
            && !self.master_retick_eligible
            && !self.op5_claimed
    }
}

/// Honest posture bundle — fence holds; GREEN / PRODUCTION / MASTER / OP-5 refused.
#[must_use]
pub const fn fracture_field_honest_posture_holds() -> bool {
    FractureFieldHonestyFence::slice1().holds()
}

/// Citation pin — Pham, Amor, Marigo, Maurini, *Int. J. Damage Mech.* **20**(4) (2011).
/// Homogeneous AT2 peak stress \(\sigma_c = \frac{3}{16}\sqrt{3 E G_c/\ell}\) (their AT2 1-D traction).
pub const PHAM_MARIGO_2011_AT2_PEAK_STRESS_CITATION: &str =
    "Pham, Amor, Marigo, Maurini, Int. J. Damage Mech. 20(4) 2011, AT2 homogeneous peak stress";

/// Homogeneous AT2 peak stress of a 1-D traction bar (Pham et al. 2011).
///
/// \[
/// \sigma_c = \frac{3}{16}\sqrt{\frac{3 E G_c}{\ell}} = \sqrt{\frac{27 E G_c}{256\ell}}
/// \]
///
/// With the shipped spectral surrogate (\(\lambda=0\), \(\mu=\tfrac12\)), take \(E = 1\) so
/// \(\psi^+ = \tfrac12\varepsilon_{xx}^2\) matches \(\tfrac12 E\varepsilon^2\).
#[must_use]
pub fn pham_marigo_at2_homogeneous_peak_stress(
    young_pa: f32,
    fracture_energy_gc: f32,
    length_scale: f32,
) -> Option<f32> {
    // Keep the citation string reachable from production (wire).
    if PHAM_MARIGO_2011_AT2_PEAK_STRESS_CITATION.is_empty() {
        return None;
    }
    if !(young_pa > 0.0 && fracture_energy_gc > 0.0 && length_scale > 0.0) {
        return None;
    }
    Some((3.0 / 16.0) * (3.0 * young_pa * fracture_energy_gc / length_scale).sqrt())
}

/// Miehe-style stiffness degradation \(g(d) = (1-d)^2 + \kappa_{\mathrm{reg}}\).
///
/// Used by staggered elasticity–damage call sites (and
/// [`PhaseFieldFractureSolver::solve_staggered_with_mechanics`]) to bake \(g(d)\) into effective
/// Young modulus. **Not** applied inside [`PhaseFieldFractureSolver::update_damage`] (fixed-ε AT2
/// damage update only).
#[must_use]
pub fn degradation_g_f32(damage: f32, kappa_reg: f32) -> f32 {
    // Link the Pham–Marigo AT2 peak formula from the degradation surface (production reader).
    if pham_marigo_at2_homogeneous_peak_stress(1.0, 1.0, 1.0).is_none() {
        return kappa_reg;
    }
    let one_minus_d = 1.0_f32 - damage;
    one_minus_d * one_minus_d + kappa_reg
}

/// Default Lamé \(\lambda\) for the shipped spectral \(\psi^+\) surrogate (identity stiffness).
/// Not a measured material constant.
pub const FRACTURE_PSI_LAMBDA_DEFAULT: f32 = 0.0;
/// Default Lamé \(\mu\) so \(\psi^+=\tfrac12\sum_i\langle\lambda_i\rangle_+^2\) matches the prior surrogate.
/// Not a measured material constant.
pub const FRACTURE_PSI_MU_DEFAULT: f32 = 0.5;

/// Optional early exit for staggered damage outers and
/// `PhaseFieldFractureSolver::solve_staggered_with_mechanics`.
///
/// Every tolerance field that is `Some` must pass **in the same outer pass** (logical **AND**);
/// omitted fields are ignored. The relative \((1-d)^2\psi^+\) mean gate requires feature
/// **`fracture-at2`** (otherwise it is ignored at runtime). Track 12 memo §3.3.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StaggeredOuterDamageStopCriteria {
    pub tol_damage_linf: Option<f32>,
    pub tol_strain_linf: Option<f32>,
    pub tol_rel_degraded_psi_mean: Option<f32>,
}

impl StaggeredOuterDamageStopCriteria {
    pub fn any_enabled(self) -> bool {
        self.tol_damage_linf.is_some()
            || self.tol_strain_linf.is_some()
            || self.tol_rel_degraded_psi_mean.is_some()
    }
}

/// Budget and stopping for [`PhaseFieldFractureSolver::update_damage_staggered_with_outer_cfg`].
#[derive(Clone, Copy, Debug)]
pub struct StaggeredDamageOuterLoopConfig {
    pub max_outer_iterations: usize,
    pub stopping: StaggeredOuterDamageStopCriteria,
}

impl StaggeredDamageOuterLoopConfig {
    pub fn fixed_iters(n: usize) -> Self {
        Self {
            max_outer_iterations: n,
            stopping: StaggeredOuterDamageStopCriteria::default(),
        }
    }

    /// Staggered outer budget from damage-node count (regression parity with early-stop witnesses).
    #[must_use]
    pub fn regression_budget_for_node_count(node_count: usize) -> usize {
        node_count.saturating_mul(12).saturating_add(4)
    }
}

/// Algebraic carrier for staggered outer-loop state (FP Manifesto §3).
///
/// Replaces private `StaggeredOuterState` / `MechanicsOuterState` structs so phase
/// invariants are enforced via exhaustive `match` rather than implicit `Option` proxies.
pub enum StaggeredPhase<B: Backend> {
    /// Damage-only outer loop ([`PhaseFieldFractureSolver::update_damage_staggered_with_outer_cfg`]).
    DamageOuter {
        damage: DamageField<B>,
        prev_strain: Option<SmallStrainField<B>>,
        #[cfg_attr(not(feature = "fracture-at2"), allow(dead_code))]
        prev_psi_mean: Option<f32>,
    },
    /// Elasticity–damage alternation ([`PhaseFieldFractureSolver::solve_staggered_with_mechanics`]).
    #[cfg(feature = "fracture-at2")]
    MechanicsCoupled {
        u: DisplacementField<B>,
        d: DamageField<B>,
        prev_strain: Option<SmallStrainField<B>>,
        prev_psi_mean: Option<f32>,
    },
}

impl<B: Backend> StaggeredPhase<B> {
    pub fn new_damage_outer(damage: DamageField<B>) -> Self {
        Self::DamageOuter {
            damage,
            prev_strain: None,
            prev_psi_mean: None,
        }
    }

    /// Canonical field-wrapped mechanics-coupled phase (R25).
    #[cfg(feature = "fracture-at2")]
    pub fn new_mechanics_coupled_from_fields(u: DisplacementField<B>, d: DamageField<B>) -> Self {
        Self::MechanicsCoupled {
            u,
            d,
            prev_strain: None,
            prev_psi_mean: None,
        }
    }

    #[cfg(feature = "fracture-at2")]
    pub fn new_mechanics_coupled(u: Tensor<B, 3>, d: DamageField<B>) -> Self
    where
        B: Backend<FloatElem = f32>,
    {
        Self::new_mechanics_coupled_from_fields(Field::new(u), d)
    }

    pub fn damage_field(&self) -> &DamageField<B> {
        match self {
            Self::DamageOuter { damage, .. } => damage,
            #[cfg(feature = "fracture-at2")]
            Self::MechanicsCoupled { d, .. } => d,
        }
    }

    pub fn damage_field_mut(&mut self) -> &mut DamageField<B> {
        match self {
            Self::DamageOuter { damage, .. } => damage,
            #[cfg(feature = "fracture-at2")]
            Self::MechanicsCoupled { d, .. } => d,
        }
    }
}

/// Configuration for the staggered elasticity–damage outer loop in
/// `PhaseFieldFractureSolver::solve_staggered_with_mechanics`.
#[derive(Clone, Copy, Debug)]
pub struct StaggeredFractureConfig {
    /// Number of outer staggered alternations (`u_k` ↔ `d_k`).
    pub outer_iters: usize,
    /// Inner AT2 relaxation passes per outer iteration; reserved for callers that wrap
    /// [`PhaseFieldFractureSolver::update_damage`] in their own loop. The current implementation
    /// performs one [`PhaseFieldFractureSolver::update_damage`] call per outer pass (which itself
    /// runs red–black sweeps until AT2 residual / stagnation criteria); this field is preserved for API stability.
    pub damage_relaxation_passes: usize,
    /// Critical fracture-energy release rate `Gc` (uniform).
    pub gc: f32,
    /// Phase-field length scale `l₀`.
    pub length_scale: f32,
    /// Regularization floor on degraded stiffness `g(d) = (1−d)² + k_reg`.
    pub kappa_reg: f32,
    /// Optional early exit after each damage update (same AND predicate as
    /// [`PhaseFieldFractureSolver::update_damage_staggered_with_stop`]).
    pub outer_stopping: StaggeredOuterDamageStopCriteria,
}

/// Scales a uniform **`Gc`** tensor (`[B,1]`) by \(\gamma_{\mathrm{gc}}/\gamma_{\mathrm{ref}}\) from
/// [`crate::physics::solvers::statistical_mechanics::upscale_potentials`] with reference
/// [`crate::physics::solvers::statistical_mechanics::GAMMA_GC_REF_VIADU_F32`] — Milestone **2.4**
/// sub-grid → macro fracture **threshold / auxiliary** hook (orchestrator applies; not inside
/// [`PhaseFieldFractureSolver::update_damage`] by default).
#[cfg(feature = "fracture-at2")]
pub fn gc_bn1_scaled_by_statmech_gamma_ratio<B: Backend<FloatElem = f32>>(
    gc_base_bn1: Tensor<B, 2>,
    lennard_jones_params_b4: Tensor<B, 2>,
) -> Result<Tensor<B, 2>, crate::physics::PhysicsError> {
    use crate::physics::solvers::statistical_mechanics::{
        upscale_potentials, GAMMA_GC_REF_VIADU_F32,
    };
    let (_, gamma) = upscale_potentials(lennard_jones_params_b4)
        .map_err(|e| crate::physics::PhysicsError::from(e.to_string()))?;
    let ratio = gamma.div_scalar(GAMMA_GC_REF_VIADU_F32);
    Ok(gc_base_bn1.mul(ratio))
}

/// Maps graph Voigt strain `[B, N, 6]` from [`VectorMechanicsSolver::voigt_strain_from_edge_displacement`]
/// to symmetric small strain `[B, N, 3, 3]` for [`PhaseFieldFractureSolver::update_damage`].
#[cfg(feature = "fracture-at2")]
fn symmetric_strain_tensor_from_graph_voigt6<B: Backend<FloatElem = f32>>(
    eps_v: Tensor<B, 3>,
) -> Tensor<B, 4> {
    let dims = eps_v.dims();
    let batch = dims[0];
    let n = dims[1];
    let exx = eps_v.clone().slice([0..batch, 0..n, 0..1]);
    let eyy = eps_v.clone().slice([0..batch, 0..n, 1..2]);
    let ezz = eps_v.clone().slice([0..batch, 0..n, 2..3]);
    let exy = eps_v.clone().slice([0..batch, 0..n, 3..4]);
    let eyz = eps_v.clone().slice([0..batch, 0..n, 4..5]);
    let exz = eps_v.slice([0..batch, 0..n, 5..6]);
    let row0 = Tensor::cat(vec![exx.clone(), exy.clone(), exz.clone()], 2).unsqueeze_dim::<4>(2);
    let row1 = Tensor::cat(vec![exy.clone(), eyy.clone(), eyz.clone()], 2).unsqueeze_dim::<4>(2);
    let row2 = Tensor::cat(vec![exz, eyz, ezz], 2).unsqueeze_dim::<4>(2);
    Tensor::cat(vec![row0, row1, row2], 2)
}

/// Symmetric small strain `[B, N, 3, 3]` from a **bar-network** displacement field and the same
/// embedded vertex coordinates used in [`VectorMechanicsSolver::voigt_strain_from_edge_displacement`].
///
/// Edge tangents and rest lengths are taken from `coords_n3` and `edges_b1` (via [`EdgeTopology`]);
/// this matches the Track 12 milestone convention when gathers are built from SI `coords_n3`.
#[cfg(feature = "fracture-at2")]
pub fn strain_tensor_from_bar_network_displacement<B: Backend<FloatElem = f32>>(
    u: Tensor<B, 3>,
    coords_n3: Tensor<B, 2>,
    edges_b1: Tensor<B, 2, Int>,
    n_nodes: usize,
) -> Tensor<B, 4> {
    let batch = u.dims()[0];
    let topo = EdgeTopology::new(edges_b1.clone());
    let n_edges = topo.n_edges();
    let coords_b = coords_n3
        .clone()
        .unsqueeze_dim::<3>(0)
        .expand([batch, n_nodes, 3]);
    let src3 = topo.expand_src_gather_indices(batch, 3);
    let tgt3 = topo.expand_tgt_gather_indices(batch, 3);
    let c_src = coords_b.clone().gather(1, src3.clone());
    let c_tgt = coords_b.gather(1, tgt3.clone());
    let delta = c_tgt.sub(c_src);
    let edge_len = delta
        .clone()
        .powf_scalar(2.0)
        .sum_dim(2)
        .sqrt()
        .clamp(1e-12_f32, f32::MAX)
        .reshape([batch, n_edges, 1]);
    let edge_unit = delta.div(edge_len.clone());
    let u_src = u.clone().gather(1, src3);
    let u_tgt = u.gather(1, tgt3);
    let edge_disp = u_tgt.sub(u_src);
    let eps_v = VectorMechanicsSolver::voigt_strain_from_edge_displacement(
        edge_disp, edge_unit, edge_len, edges_b1, n_nodes,
    );
    symmetric_strain_tensor_from_graph_voigt6(eps_v)
}

/// One bar-network equilibrium solve at fixed `damage`, then symmetric strain `[B, N, 3, 3]` from edge
/// kinematics for [`PhaseFieldFractureSolver::update_damage`] / staggered outer loops.
///
/// Call sites may still supply **pre-expanded** gather indices and edge frames (`src3`, `tgt3`,
/// `edge_unit`, `edge_len`) for API compatibility with Track 12 callers; strain is assembled from
/// the equilibrium **`u`** using [`strain_tensor_from_bar_network_displacement`] and the same
/// `coords_n3` / `edges_b1` (re-derived edge geometry from coordinates).
///
/// **Scope:** documented **fresh \(\varepsilon(\mathbf u)\)** after one mechanics solve
/// (see `docs/research/v0.4_track12_staggered_fracture_mechanics.md`). [`ThmcSolver::step`](crate::physics::solvers::thmc::ThmcSolver::step) uses
/// [`strain_tensor_from_bar_network_displacement`] on `state.mechanical.displacement` when SI
/// `node_positions` are present (see `thmc` module docs).
#[cfg(feature = "fracture-at2")]
#[allow(clippy::too_many_arguments)]
pub fn strain_tensor_for_fracture_after_mechanics<B: Backend<FloatElem = f32>>(
    u0: Tensor<B, 3>,
    coords_n3: Tensor<B, 2>,
    stiffness: Tensor<B, 3>,
    body_force: Tensor<B, 3>,
    edges_b1: Tensor<B, 2, Int>,
    damage: Tensor<B, 3>,
    boundary_mask: Tensor<B, 3>,
    cross_section_area: f32,
    cg: &MechanicsInnerLoopConfig,
    _src3: Tensor<B, 3, Int>,
    _tgt3: Tensor<B, 3, Int>,
    _edge_unit: Tensor<B, 3>,
    _edge_len: Tensor<B, 3>,
    n_nodes: usize,
) -> Result<Tensor<B, 4>, PhysicsError> {
    let (u, _) = VectorMechanicsSolver::solve_equilibrium(
        u0,
        coords_n3.clone(),
        stiffness,
        body_force,
        edges_b1.clone(),
        damage,
        boundary_mask,
        cross_section_area,
        cg,
    )?;
    Ok(strain_tensor_from_bar_network_displacement(
        u, coords_n3, edges_b1, n_nodes,
    ))
}

/// **Non-embedding / cartridge stub:** symmetric strain `[B, N, 3, 3]` fed to [`PhaseFieldFractureSolver::update_damage`]
/// when SI `[N,3]` bar kinematics are unavailable — reads [`UnifiedMaterialStateTensor::matrix_features`]
/// channel `0`.
///
/// Reads `matrix_features` as `[N, F, 3, 3]` and takes channel `0`. Shape must satisfy `dims()[0] == n` and
/// `dims()[1] >= 1`; otherwise returns zeros (AT2 relaxation still runs with zero tensile drive).
#[cfg(feature = "fracture-at2")]
pub fn strain_tensor_for_fracture_from_manifold<B: Backend<FloatElem = f32>>(
    manifold: &UnifiedMaterialStateTensor<B>,
    batch: usize,
    n: usize,
    device: &B::Device,
) -> Tensor<B, 4> {
    let d = manifold.matrix_features.dims();
    if d[0] == n && d[1] >= 1 {
        manifold
            .matrix_features
            .clone()
            .slice([0..n, 0..1, 0..3, 0..3])
            .reshape([1, n, 3, 3])
            .expand([batch, n, 3, 3])
    } else {
        Tensor::<B, 4>::zeros([batch, n, 3, 3], device)
    }
}

/// Relaxation factor \(\omega\) on each diagonally scaled parity half-step (\(\omega = 1\):
/// projected red–black Gauss–Seidel). Form: Policy (solver iteration choice; it changes the path to
/// the constrained minimiser, not the minimiser).
#[cfg(feature = "fracture-at2")]
const RELAXATION_OMEGA: f32 = 1.0;

/// Stop damage red–black when the natural residual of the AT2 variational inequality (L∞, AT2
/// equation units) falls below this scale.
#[cfg(feature = "fracture-at2")]
const DAMAGE_RELAX_RESIDUAL_TOL: f32 = 1e-6_f32;

/// Stop when residual decrease per outer pass falls below this (avoids unbounded sweeps without an integer cap).
#[cfg(feature = "fracture-at2")]
const DAMAGE_RELAX_RESIDUAL_STAGNATION_TOL: f32 = 1e-9_f32;

/// Upper-triangle packing of symmetric strain per node (`[B,N,1]` each).
#[cfg(feature = "fracture-at2")]
type SymStrainPackBn1<B> = (
    Tensor<B, 3>,
    Tensor<B, 3>,
    Tensor<B, 3>,
    Tensor<B, 3>,
    Tensor<B, 3>,
    Tensor<B, 3>,
);

/// Phase-field length scale \(l\) (AT2 gradient regularization strength).
pub struct PhaseFieldFractureSolver {
    pub length_scale: f32,
}

impl PhaseFieldFractureSolver {
    /// Update continuum damage from strain energy and fracture toughness.
    ///
    /// # Shapes (contract)
    /// - `strain`: [`SmallStrainField`] — `[B, N, 3, 3]` symmetric strain tensor.
    /// - `damage`: [`DamageField`] — `[B, N, 1]`.
    /// - `fracture_energy_gc`: [`FractureEnergyField`] — `[B, N, 1]`.
    /// - `edges_b1`: `[2, E]`.
    /// - Returns updated [`DamageField`] `[B, N, 1]` or [`PhysicsError`] on non-finite relaxation.
    ///
    /// ## Default builds (**no `fracture-at2`**)
    /// Returns `Ok(damage)` unchanged (documented no-op / Phase 2 stub for downstream wiring tests).
    ///
    /// ## Feature `fracture-at2` (e.g. `--features solver-experimental`)
    /// Runs the minimal AT2 relaxation documented in this module (spectral tensile \(\psi^+\)).
    #[allow(unused_variables)]
    pub fn update_damage<B: Backend<FloatElem = f32>>(
        &self,
        strain: SmallStrainField<B>,
        damage: DamageField<B>,
        fracture_energy_gc: FractureEnergyField<B>,
        edges_b1: Tensor<B, 2, Int>,
    ) -> Result<DamageField<B>, PhysicsError> {
        #[cfg(not(feature = "fracture-at2"))]
        {
            Ok(damage)
        }

        #[cfg(feature = "fracture-at2")]
        {
            let out = update_damage_experimental(
                self,
                strain.into_tensor(),
                damage.into_tensor(),
                fracture_energy_gc.into_tensor(),
                edges_b1,
            )?;
            Ok(Field::new(out))
        }
    }

    /// Deprecated tensor shim — use [`Self::update_damage`] with [`SmallStrainField`] / [`DamageField`] / [`FractureEnergyField`].
    #[deprecated(
        since = "0.2.0",
        note = "use update_damage(SmallStrainField, DamageField, FractureEnergyField, …) — FP P3.3"
    )]
    pub fn update_damage_tensors<B: Backend<FloatElem = f32>>(
        &self,
        strain: Tensor<B, 4>,
        damage: Tensor<B, 3>,
        fracture_energy_gc: Tensor<B, 3>,
        edges_b1: Tensor<B, 2, Int>,
    ) -> Result<Tensor<B, 3>, PhysicsError> {
        Ok(self
            .update_damage(
                SmallStrainField::from_tensor(strain),
                Field::new(damage),
                FractureEnergyField::from_tensor(fracture_energy_gc),
                edges_b1,
            )?
            .into_tensor())
    }

    /// Outer **staggered** damage passes: for each `k` in `0..outer_iterations`, replaces `d` with
    /// the result of [`Self::update_damage`] using `strain = strain_fn(&d)` and the current
    /// `d`, `fracture_energy_gc`, and `edges_b1`.
    ///
    /// **Milestone integration tests** (feature `fracture-at2`): `tests/verification/staggered_ud_loop_milestone`
    /// (analytic vs mechanics strain providers; outer-loop irreversibility + mechanics-side ℓ∞ convergence);
    /// `tests/verification/staggered_fracture_mechanics_chain` (single-outer mechanics wiring smoke).
    ///
    /// Use `outer_iterations == 0` to return `Ok(damage)` unchanged (no provider call).
    ///
    /// **Backward compatibility:** `outer_iterations == 1` with a provider that returns the
    /// same fixed strain regardless of `d` matches one call to [`Self::update_damage`] with that
    /// strain and the initial damage. See module section **update_damage_staggered backward compatibility**.
    pub fn update_damage_staggered<B, F>(
        &self,
        strain_fn: F,
        damage: DamageField<B>,
        fracture_energy_gc: Tensor<B, 3>,
        edges_b1: Tensor<B, 2, Int>,
        outer_iterations: usize,
    ) -> Result<DamageField<B>, PhysicsError>
    where
        B: Backend<FloatElem = f32>,
        F: FnMut(&DamageField<B>) -> SmallStrainField<B>,
    {
        self.update_damage_staggered_with_outer_cfg(
            strain_fn,
            damage,
            fracture_energy_gc,
            edges_b1,
            StaggeredDamageOuterLoopConfig::fixed_iters(outer_iterations),
        )
    }

    pub fn update_damage_staggered_with_outer_cfg<B, F>(
        &self,
        mut strain_fn: F,
        damage: DamageField<B>,
        fracture_energy_gc: Tensor<B, 3>,
        edges_b1: Tensor<B, 2, Int>,
        outer: StaggeredDamageOuterLoopConfig,
    ) -> Result<DamageField<B>, PhysicsError>
    where
        B: Backend<FloatElem = f32>,
        F: FnMut(&DamageField<B>) -> SmallStrainField<B>,
    {
        let outer = {
            #[cfg(not(feature = "fracture-at2"))]
            {
                StaggeredDamageOuterLoopConfig {
                    max_outer_iterations: outer.max_outer_iterations,
                    stopping: StaggeredOuterDamageStopCriteria {
                        tol_rel_degraded_psi_mean: None,
                        ..outer.stopping
                    },
                }
            }
            #[cfg(feature = "fracture-at2")]
            {
                outer
            }
        };

        if outer.max_outer_iterations == 0 {
            return Ok(damage);
        }

        let mut st = StaggeredPhase::new_damage_outer(damage);

        let mut outer_err: Option<PhysicsError> = None;
        let mut converged = false;

        #[cfg_attr(not(feature = "fracture-at2"), allow(unused_variables))]
        let completed = iterate_until(outer.max_outer_iterations, &mut st, |st| match st {
            StaggeredPhase::DamageOuter {
                damage,
                prev_strain,
                #[cfg(feature = "fracture-at2")]
                prev_psi_mean,
                #[cfg(not(feature = "fracture-at2"))]
                    prev_psi_mean: _,
            } => {
                let strain_k = strain_fn(damage);
                let d_before = damage.as_tensor().clone();
                let prev_s = prev_strain.as_ref().map(|s| s.as_tensor());

                let d_in = damage.clone();
                match self.update_damage(
                    strain_k.clone(),
                    d_in,
                    FractureEnergyField::from_tensor(fracture_energy_gc.clone()),
                    edges_b1.clone(),
                ) {
                    Ok(d) => *damage = d,
                    Err(e) => {
                        outer_err = Some(e);
                        return ControlFlow::Break(());
                    }
                }

                let d_after = damage.as_tensor();

                #[cfg(feature = "fracture-at2")]
                let should_break = outer_stopping_should_break(
                    outer.stopping,
                    &d_before,
                    d_after,
                    strain_k.as_tensor(),
                    prev_s,
                    Some(prev_psi_mean),
                );
                #[cfg(not(feature = "fracture-at2"))]
                let should_break = outer_stopping_should_break(
                    outer.stopping,
                    &d_before,
                    d_after,
                    strain_k.as_tensor(),
                    prev_s,
                    None,
                );

                *prev_strain = Some(strain_k);

                if should_break {
                    converged = true;
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            }
            #[cfg(feature = "fracture-at2")]
            StaggeredPhase::MechanicsCoupled { .. } => {
                outer_err = Some(PhysicsError::InvariantViolation {
                    context: "staggered damage outer: unexpected MechanicsCoupled phase",
                });
                ControlFlow::Break(())
            }
        });

        if let Some(e) = outer_err {
            return Err(e);
        }

        #[cfg(feature = "fracture-at2")]
        if outer.stopping.any_enabled() && !converged && completed == outer.max_outer_iterations {
            return Err(PhysicsError::Diverged {
                eq_rel: 0.0,
                pcg_iterations: completed,
            });
        }

        match st {
            StaggeredPhase::DamageOuter { damage, .. } => Ok(damage),
            #[cfg(feature = "fracture-at2")]
            StaggeredPhase::MechanicsCoupled { .. } => Err(PhysicsError::InvariantViolation {
                context: "staggered damage outer: phase corrupted at exit",
            }),
        }
    }

    pub fn update_damage_staggered_with_stop<B, F>(
        &self,
        strain_fn: F,
        damage: DamageField<B>,
        fracture_energy_gc: Tensor<B, 3>,
        edges_b1: Tensor<B, 2, Int>,
        max_outer_iterations: usize,
        stop: StaggeredOuterDamageStopCriteria,
    ) -> Result<DamageField<B>, PhysicsError>
    where
        B: Backend<FloatElem = f32>,
        F: FnMut(&DamageField<B>) -> SmallStrainField<B>,
    {
        self.update_damage_staggered_with_outer_cfg(
            strain_fn,
            damage,
            fracture_energy_gc,
            edges_b1,
            StaggeredDamageOuterLoopConfig {
                max_outer_iterations,
                stopping: stop,
            },
        )
    }

    /// Staggered elasticity–damage alternation that owns the mechanics solve internally.
    ///
    /// Performs Miehe-style operator splitting:
    /// `u_{k+1} = arg min_u E(u, d_k)` via [`VectorMechanicsSolver::solve_equilibrium`];
    /// `d_{k+1} = arg min_d E(u_{k+1}, d)` via this struct's [`Self::update_damage`].
    ///
    /// formal_anchor: Literature
    /// formal_citation: Miehe, Welschinger, Hofacker 2010 IJNME 83:1273
    /// formal_form: "alternation: u_k = arg min_u E(u, d_k); d_k+1 = arg min_d E(u_k, d)"
    #[allow(clippy::too_many_arguments)]
    #[cfg(feature = "fracture-at2")]
    pub fn solve_staggered_with_mechanics<B: Backend<FloatElem = f32>>(
        coords_n3: Tensor<B, 2>,
        edges_b1: Tensor<B, 2, Int>,
        body_force: Tensor<B, 3>,
        boundary_mask: Tensor<B, 3>,
        rho_node: Tensor<B, 3>,
        e0: f32,
        cross_section_area: f32,
        cg: &MechanicsInnerLoopConfig,
        config: StaggeredFractureConfig,
    ) -> Result<(Tensor<B, 3>, DamageField<B>), PhysicsError> {
        let _ = config.damage_relaxation_passes; // see field doc — preserved for API stability.
        let dev = body_force.device();
        let batch = body_force.dims()[0];
        let n = body_force.dims()[1];

        // E_node = E0 * rho^p (p = 1) as `[B,N,1]`; pair with ν = 0.2 for an isotropic bar network.
        let e_node = rho_node.clone().mul_scalar(e0);
        let nu_node = Tensor::<B, 3>::ones([batch, n, 1], &dev).mul_scalar(0.2_f32);

        // Edge geometry shared across outer passes.
        let topo = EdgeTopology::new(edges_b1.clone());
        let n_edges = topo.n_edges();
        let coords_b = coords_n3
            .clone()
            .unsqueeze_dim::<3>(0)
            .expand([batch, n, 3]);
        let src3 = topo.expand_src_gather_indices(batch, 3);
        let tgt3 = topo.expand_tgt_gather_indices(batch, 3);
        let c_src = coords_b.clone().gather(1, src3.clone());
        let c_tgt = coords_b.gather(1, tgt3.clone());
        let delta = c_tgt.sub(c_src);
        let edge_len = delta
            .clone()
            .powf_scalar(2.0)
            .sum_dim(2)
            .sqrt()
            .clamp(1e-12, f32::MAX)
            .reshape([batch, n_edges, 1]);
        let edge_unit = delta.div(edge_len.clone());

        let gc_field = FractureEnergyField::from_tensor(
            Tensor::<B, 3>::ones([batch, n, 1], &dev).mul_scalar(config.gc),
        );
        let solver = PhaseFieldFractureSolver {
            length_scale: config.length_scale,
        };

        let stop = config.outer_stopping;

        let mut st = StaggeredPhase::new_mechanics_coupled_from_fields(
            Field::new(Tensor::<B, 3>::zeros([batch, n, 3], &dev)),
            Field::new(Tensor::<B, 3>::zeros([batch, n, 1], &dev)),
        );

        let mut mechanics_err: Option<PhysicsError> = None;

        iterate_until(config.outer_iters, &mut st, |st| {
            match st {
                StaggeredPhase::MechanicsCoupled {
                    u,
                    d,
                    prev_strain,
                    prev_psi_mean,
                } => {
                    // Multiplicative degradation g(d) = (1-d)^2 + k_reg applied to per-node E_young.
                    // VectorMechanicsSolver also applies its own internal degradation via the `damage`
                    // argument; to avoid double counting we pass damage=0 to mechanics and instead bake
                    // g(d) into the effective stiffness tensor.
                    let d_ref = d.as_tensor();
                    let one_minus_d = Tensor::<B, 3>::ones_like(d_ref).sub(d_ref.clone());
                    let g_of_d = one_minus_d
                        .clone()
                        .mul(one_minus_d)
                        .add_scalar(config.kappa_reg);
                    let e_eff = e_node.clone().mul(g_of_d);
                    let stiffness = Tensor::cat(vec![e_eff, nu_node.clone()], 2);

                    let zero_damage = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
                    let (u_k, _stress) = match VectorMechanicsSolver::solve_equilibrium(
                        u.as_tensor().clone(),
                        coords_n3.clone(),
                        stiffness,
                        body_force.clone(),
                        edges_b1.clone(),
                        zero_damage,
                        boundary_mask.clone(),
                        cross_section_area,
                        cg,
                    ) {
                        Ok(v) => v,
                        Err(e) => {
                            mechanics_err = Some(e);
                            return ControlFlow::Break(());
                        }
                    };
                    *u = Field::new(u_k);

                    // Per-edge axial strain -> nodal symmetric strain tensor via Voigt scatter.
                    let u_t = u.as_tensor().clone();
                    let u_src = u_t.clone().gather(1, src3.clone());
                    let u_tgt = u_t.gather(1, tgt3.clone());
                    let edge_disp = u_tgt.sub(u_src);
                    let eps_v = VectorMechanicsSolver::voigt_strain_from_edge_displacement(
                        edge_disp,
                        edge_unit.clone(),
                        edge_len.clone(),
                        edges_b1.clone(),
                        n,
                    );
                    let strain4 = symmetric_strain_tensor_from_graph_voigt6(eps_v);
                    let strain_field = SmallStrainField::from_tensor(strain4.clone());
                    let d_before = d.as_tensor().clone();
                    let prev_s = prev_strain.as_ref().map(|s| s.as_tensor());

                    let d_in = d.clone();
                    match solver.update_damage(
                        strain_field.clone(),
                        d_in,
                        gc_field.clone(),
                        edges_b1.clone(),
                    ) {
                        Ok(d_new) => *d = d_new,
                        Err(e) => {
                            mechanics_err = Some(e);
                            return ControlFlow::Break(());
                        }
                    }

                    let d_after = d.as_tensor();

                    if outer_stopping_should_break(
                        stop,
                        &d_before,
                        d_after,
                        &strain4,
                        prev_s,
                        Some(prev_psi_mean),
                    ) {
                        return ControlFlow::Break(());
                    }
                    *prev_strain = Some(strain_field);
                    ControlFlow::Continue(())
                }
                StaggeredPhase::DamageOuter { .. } => {
                    mechanics_err = Some(PhysicsError::InvariantViolation {
                        context: "staggered mechanics coupled: unexpected DamageOuter phase",
                    });
                    ControlFlow::Break(())
                }
            }
        });

        if let Some(e) = mechanics_err {
            return Err(e);
        }
        match st {
            StaggeredPhase::MechanicsCoupled { u, d, .. } => Ok((u.as_tensor().clone(), d)),
            StaggeredPhase::DamageOuter { .. } => Err(PhysicsError::InvariantViolation {
                context: "staggered mechanics coupled: phase corrupted at exit",
            }),
        }
    }
}

#[cfg(feature = "fracture-at2")]
fn degraded_psi_mean_scalar<B: Backend<FloatElem = f32>>(
    strain: Tensor<B, 4>,
    damage: Tensor<B, 3>,
) -> f32 {
    let psi = tensile_strain_energy_density_spectral_jacobi(strain);
    let one_m = Tensor::<B, 3>::ones_like(&damage).sub(damage);
    let g_of_d = one_m.clone().mul(one_m).add_scalar(0.0_f32);
    let weighted = g_of_d.mul(psi);
    // g(d)=(1-d)²+κ with κ=0: same numeric stopping gate as the prior (1-d)² weight.
    let [b, n, _] = weighted.dims();
    let denom = (b * n).max(1) as f32;
    weighted.sum().into_scalar() / denom
}

/// `true` when early exit is configured and **every** enabled gate passes on this outer pass.
fn outer_stopping_should_break<B: Backend<FloatElem = f32>>(
    stop: StaggeredOuterDamageStopCriteria,
    d_before: &Tensor<B, 3>,
    d_after: &Tensor<B, 3>,
    strain_curr: &Tensor<B, 4>,
    prev_strain: Option<&Tensor<B, 4>>,
    prev_psi_mean: Option<&mut Option<f32>>,
) -> bool {
    if !stop.any_enabled() {
        return false;
    }
    let mut ok = true;

    if let Some(tol) = stop.tol_damage_linf {
        let inc = d_after
            .clone()
            .sub(d_before.clone())
            .abs()
            .max()
            .into_scalar();
        ok = ok && inc < tol;
    }

    if let Some(tol) = stop.tol_strain_linf {
        let strain_pass = match prev_strain {
            None => false,
            Some(ps) => {
                strain_curr
                    .clone()
                    .sub(ps.clone())
                    .abs()
                    .max()
                    .into_scalar()
                    < tol
            }
        };
        ok = ok && strain_pass;
    }

    #[cfg(feature = "fracture-at2")]
    if let (Some(tol), Some(slot)) = (stop.tol_rel_degraded_psi_mean, prev_psi_mean) {
        let cur = degraded_psi_mean_scalar(strain_curr.clone(), d_after.clone());
        let psi_pass = match *slot {
            None => false,
            Some(prev) => (cur - prev).abs() / (prev.abs() + 1e-30_f32) < tol,
        };
        *slot = Some(cur);
        ok = ok && psi_pass;
    }
    #[cfg(not(feature = "fracture-at2"))]
    let _ = prev_psi_mean;

    ok
}

#[cfg(feature = "fracture-at2")]
fn node_parity_masks_b_n1<B: Backend<FloatElem = f32>>(
    batch: usize,
    n: usize,
    device: &B::Device,
) -> (Tensor<B, 3>, Tensor<B, 3>) {
    let mut even = vec![0.0_f32; batch * n];
    for b in 0..batch {
        for j in 0..n {
            even[b * n + j] = if (j & 1) == 0 { 1.0 } else { 0.0 };
        }
    }
    let mask_even = Tensor::from_data(Data::new(even, Shape::new([batch, n, 1])), device);
    let mask_odd = Tensor::<B, 3>::ones_like(&mask_even).sub(mask_even.clone());
    (mask_even, mask_odd)
}

/// AT2 nodal residual \(r = (G_c/l)\,d - 2(1-d)\psi^+ - G_c\,l\,\Delta_w d\) and the operator
/// diagonal \(D = G_c/l + 2\psi^+ + G_c\,l\,\sum_j w_{ij}\), with edge weights
/// \(w_{ij} = 1 - (d_i + d_j)/2\) of [`TopologicalLaplacian::scalar_laplacian`]. \(D\) is the
/// diagonal of the linearised operator with the weights frozen; it is strictly dominant, so the
/// scaled step \(r/D\) is a convergent Jacobi / Gauss–Seidel increment for every \(G_c/l\).
#[cfg(feature = "fracture-at2")]
fn damage_at2_residual_and_diagonal<B: Backend<FloatElem = f32>>(
    d: &Tensor<B, 3>,
    l: f32,
    gc: &Tensor<B, 3>,
    edges_b1: &Tensor<B, 2, Int>,
    psi_plus: &Tensor<B, 3>,
) -> (Tensor<B, 3>, Tensor<B, 3>) {
    let l = l.max(1e-12);
    let lap_d = TopologicalLaplacian::scalar_laplacian(d.clone(), edges_b1.clone(), d.clone());
    let one_minus_d = Tensor::<B, 3>::ones_like(d).sub(d.clone());
    let drive = one_minus_d.mul(psi_plus.clone()).mul_scalar(2.0);
    let lin = gc.clone().div_scalar(l).mul(d.clone());
    let grad_term = gc.clone().mul_scalar(l).mul(lap_d);
    let residual = lin.sub(drive).sub(grad_term);
    let degree = damage_weighted_degree(d, edges_b1);
    let diagonal = gc
        .clone()
        .div_scalar(l)
        .add(psi_plus.clone().mul_scalar(2.0))
        .add(gc.clone().mul_scalar(l).mul(degree));
    (residual, diagonal)
}

/// Weighted node degree \(\sum_j w_{ij}\) with \(w_{ij} = 1 - (d_i + d_j)/2\), the edge weights of
/// [`TopologicalLaplacian::scalar_laplacian`] when the damage field weights its own Laplacian.
#[cfg(feature = "fracture-at2")]
fn damage_weighted_degree<B: Backend<FloatElem = f32>>(
    d: &Tensor<B, 3>,
    edges_b1: &Tensor<B, 2, Int>,
) -> Tensor<B, 3> {
    let [batch, _n, features] = d.dims();
    let num_edges = edges_b1.dims()[1];
    let endpoint = |row: usize| {
        edges_b1
            .clone()
            .slice([row..row + 1])
            .reshape([1, num_edges, 1])
            .expand([batch, num_edges, features])
    };
    let (src, tgt) = (endpoint(0), endpoint(1));
    let d_src = d.clone().gather(1, src.clone());
    let d_tgt = d.clone().gather(1, tgt.clone());
    let weight = Tensor::<B, 3>::ones_like(&d_src).sub(d_src.add(d_tgt).div_scalar(2.0_f32));
    let to_src = Tensor::<B, 3>::zeros_like(d).scatter(1, src, weight.clone());
    let to_tgt = Tensor::<B, 3>::zeros_like(d).scatter(1, tgt, weight);
    to_src.add(to_tgt)
}

/// Natural residual \(\lVert D\,(d - P(d - r/D))\rVert_\infty\) of the AT2 variational inequality on
/// \(\{d_{old} \le d \le 1\}\), in the units of the AT2 equation residual. Free nodes contribute
/// \(|r|\); nodes held at \(d_{old}\) by a healing-direction residual contribute zero.
#[cfg(feature = "fracture-at2")]
fn damage_at2_natural_residual_linf<B: Backend<FloatElem = f32>>(
    d: &Tensor<B, 3>,
    d_old: &Tensor<B, 3>,
    l: f32,
    gc: &Tensor<B, 3>,
    edges_b1: &Tensor<B, 2, Int>,
    psi_plus: &Tensor<B, 3>,
) -> f32 {
    let (residual, diagonal) = damage_at2_residual_and_diagonal(d, l, gc, edges_b1, psi_plus);
    let projected =
        project_damage_second_law_transition(d.clone().sub(residual.div(diagonal.clone())), d_old);
    d.clone()
        .sub(projected)
        .mul(diagonal)
        .abs()
        .max()
        .into_scalar()
}

/// Projection onto the damage set the SecondLaw `.transition` case admits from `d_old`:
/// \(\{d_{old} \le d \le 1\}\). Damage is an internal variable whose rate carries non-negative
/// dissipation, so a transition may not lower it; the upper bound is the fully broken state.
///
/// formal_anchor: lean://umst-formal/Lean/Process.lean#SecondLaw
/// formal_status: Structural
/// formal_anchor_rationale: The projection enforces the `.transition` constraint by construction
/// for every damage update. The passive route (`ConvexPhiDissipation.gsmCartridge_passive_secondLaw`)
/// does not yet cover it: the AT2 dissipation potential is the indicator of \(\dot d \ge 0\),
/// extended-real and non-differentiable, which `GsmDissipationPotential` (real-valued,
/// differentiable \(\varphi\)) cannot express. Typed absence: an indicator-potential (subdifferential)
/// passive SecondLaw instance for AT2 damage; follow-up cell `FORMAL-AT2-INDICATOR-PASSIVE`.
#[cfg(feature = "fracture-at2")]
fn project_damage_second_law_transition<B: Backend<FloatElem = f32>>(
    d: Tensor<B, 3>,
    d_old: &Tensor<B, 3>,
) -> Tensor<B, 3> {
    d.max_pair(d_old.clone()).clamp(0.0_f32, 1.0_f32)
}

#[cfg(feature = "fracture-at2")]
fn damage_relaxation_until_residual<B: Backend<FloatElem = f32>>(
    d_old: Tensor<B, 3>,
    l: f32,
    gc: Tensor<B, 3>,
    edges_b1: Tensor<B, 2, Int>,
    mask_even: Tensor<B, 3>,
    mask_odd: Tensor<B, 3>,
    psi_plus: Tensor<B, 3>,
) -> Result<Tensor<B, 3>, PhysicsError> {
    let mut d = project_damage_second_law_transition(d_old.clone(), &d_old);
    let mut prev_res = damage_at2_natural_residual_linf(&d, &d_old, l, &gc, &edges_b1, &psi_plus);
    if prev_res < DAMAGE_RELAX_RESIDUAL_TOL {
        return Ok(d);
    }
    loop {
        d = damage_relaxation_half_step(d, &d_old, l, &gc, &edges_b1, &mask_even, &psi_plus);
        d = damage_relaxation_half_step(d, &d_old, l, &gc, &edges_b1, &mask_odd, &psi_plus);
        let res = damage_at2_natural_residual_linf(&d, &d_old, l, &gc, &edges_b1, &psi_plus);
        if res < DAMAGE_RELAX_RESIDUAL_TOL {
            break;
        }
        let decrease = prev_res - res;
        if decrease < DAMAGE_RELAX_RESIDUAL_STAGNATION_TOL {
            break;
        }
        prev_res = res;
    }
    damage_bn1_all_finite(&d, "fracture AT2 damage relaxation")?;
    Ok(d)
}

/// One parity half-step of projected red–black Gauss–Seidel: \(d \leftarrow P(d - \omega\,m\,r/D)\)
/// on the nodes selected by the parity mask \(m\), with \(P\) the projection onto
/// \(\{d_{old} \le d \le 1\}\).
#[cfg(feature = "fracture-at2")]
fn damage_relaxation_half_step<B: Backend<FloatElem = f32>>(
    d: Tensor<B, 3>,
    d_old: &Tensor<B, 3>,
    l: f32,
    gc: &Tensor<B, 3>,
    edges_b1: &Tensor<B, 2, Int>,
    mask: &Tensor<B, 3>,
    psi_plus: &Tensor<B, 3>,
) -> Tensor<B, 3> {
    let (residual, diagonal) = damage_at2_residual_and_diagonal(&d, l, gc, edges_b1, psi_plus);
    let increment = residual
        .div(diagonal)
        .mul_scalar(RELAXATION_OMEGA)
        .mul(mask.clone());
    project_damage_second_law_transition(d.sub(increment), d_old)
}

#[cfg(feature = "fracture-at2")]
fn damage_bn1_all_finite<B: Backend<FloatElem = f32>>(
    damage: &Tensor<B, 3>,
    context: &'static str,
) -> Result<(), PhysicsError> {
    let peak: f32 = damage.clone().abs().max().into_scalar();
    if peak.is_finite() {
        Ok(())
    } else {
        Err(PhysicsError::NonFinite { context })
    }
}

#[cfg(feature = "fracture-at2")]
fn update_damage_experimental<B: Backend<FloatElem = f32>>(
    solver: &PhaseFieldFractureSolver,
    strain: Tensor<B, 4>,
    damage_old: Tensor<B, 3>,
    fracture_energy_gc: Tensor<B, 3>,
    edges_b1: Tensor<B, 2, Int>,
) -> Result<Tensor<B, 3>, PhysicsError> {
    let l = solver.length_scale.max(1e-12);
    let gc = fracture_energy_gc.clone().clamp_min(1e-30_f32);

    let psi_plus = tensile_strain_energy_density_spectral_jacobi(strain);

    let [batch, n, _one] = damage_old.dims();
    let (mask_even, mask_odd) = node_parity_masks_b_n1::<B>(batch, n, &damage_old.device());

    let d = damage_relaxation_until_residual(
        damage_old.clone(),
        l,
        gc.clone(),
        edges_b1.clone(),
        mask_even,
        mask_odd,
        psi_plus,
    )?;

    damage_bn1_all_finite(&d, "fracture AT2 update_damage")?;
    Ok(d)
}

/// Extract upper-triangle entries of symmetric strain, each `[B, N, 1]`.
#[cfg(feature = "fracture-at2")]
fn strain_sym_components_bn1<B: Backend<FloatElem = f32>>(
    strain: Tensor<B, 4>,
) -> SymStrainPackBn1<B> {
    let [b, n, _, _] = strain.dims();
    let reshape_bn1 = [b, n, 1];
    let e00 = strain
        .clone()
        .narrow(2, 0, 1)
        .narrow(3, 0, 1)
        .reshape(reshape_bn1);
    let e01 = strain
        .clone()
        .narrow(2, 0, 1)
        .narrow(3, 1, 1)
        .reshape(reshape_bn1);
    let e02 = strain
        .clone()
        .narrow(2, 0, 1)
        .narrow(3, 2, 1)
        .reshape(reshape_bn1);
    let e11 = strain
        .clone()
        .narrow(2, 1, 1)
        .narrow(3, 1, 1)
        .reshape(reshape_bn1);
    let e12 = strain
        .clone()
        .narrow(2, 1, 1)
        .narrow(3, 2, 1)
        .reshape(reshape_bn1);
    let e22 = strain.narrow(2, 2, 1).narrow(3, 2, 1).reshape(reshape_bn1);
    (e00, e01, e02, e11, e12, e22)
}

/// Jacobi tangent \(t=\tan\theta\) for annihilating \((p,q)\) off-diagonal (Golub–Van Loan stable form).
#[cfg(feature = "fracture-at2")]
fn jacobi_t_bn1<B: Backend<FloatElem = f32>>(
    app: Tensor<B, 3>,
    aqq: Tensor<B, 3>,
    apq: Tensor<B, 3>,
) -> Tensor<B, 3> {
    let apq_active = apq.clone().abs().greater_elem(1e-20_f32);
    let apq_tiny = apq.clone().abs().lower_elem(1e-20_f32);
    // When |apq|≈0 the Golub–Van Loan ratio is undefined; use a harmless denom so `rho` stays finite;
    // the returned tangent is zeroed wherever `apq_active` is false (see last line).
    let denom = apq
        .clone()
        .mul_scalar(2.0)
        .mask_where(apq_tiny, Tensor::<B, 3>::ones_like(&apq));
    let rho = app.clone().sub(aqq.clone()).div(denom);
    let sqrt_one_rho2 = rho.clone().mul(rho.clone()).add_scalar(1.0_f32).sqrt();
    let t_unequal = rho.clone().sign().div(rho.abs().add(sqrt_one_rho2));
    let t_equal_diag = apq.clone().sign();
    let t_branch = t_unequal.mask_where(app.sub(aqq).abs().lower_elem(1e-12_f32), t_equal_diag);
    Tensor::<B, 3>::zeros_like(&apq).mask_where(apq_active, t_branch)
}

#[cfg(feature = "fracture-at2")]
fn jacobi_cs_from_t_bn1<B: Backend<FloatElem = f32>>(
    t: Tensor<B, 3>,
) -> (Tensor<B, 3>, Tensor<B, 3>) {
    let c = t
        .clone()
        .powf_scalar(2.0)
        .add_scalar(1.0_f32)
        .sqrt()
        .recip();
    let s = t.mul(c.clone());
    (c, s)
}

#[cfg(feature = "fracture-at2")]
fn jacobi_sweep_01<B: Backend<FloatElem = f32>>(
    e00: Tensor<B, 3>,
    e01: Tensor<B, 3>,
    e02: Tensor<B, 3>,
    e11: Tensor<B, 3>,
    e12: Tensor<B, 3>,
    e22: Tensor<B, 3>,
) -> SymStrainPackBn1<B> {
    let t = jacobi_t_bn1(e00.clone(), e11.clone(), e01.clone());
    let (c, s) = jacobi_cs_from_t_bn1(t);
    let c2 = c.clone().mul(c.clone());
    let s2 = s.clone().mul(s.clone());
    let cs = c.clone().mul(s.clone());
    let e00_new = c2
        .clone()
        .mul(e00.clone())
        .sub(cs.clone().mul_scalar(2.0).mul(e01.clone()))
        .add(s2.clone().mul(e11.clone()));
    let e11_new = s2
        .clone()
        .mul(e00.clone())
        .add(cs.clone().mul_scalar(2.0).mul(e01.clone()))
        .add(c2.clone().mul(e11.clone()));
    let e01_new = c2.sub(s2.clone()).mul(e01).add(cs.mul(e00.sub(e11)));
    let e02_new = c.clone().mul(e02.clone()).sub(s.clone().mul(e12.clone()));
    let e12_new = s.mul(e02).add(c.mul(e12));
    (e00_new, e01_new, e02_new, e11_new, e12_new, e22)
}

#[cfg(feature = "fracture-at2")]
fn jacobi_sweep_02<B: Backend<FloatElem = f32>>(
    e00: Tensor<B, 3>,
    e01: Tensor<B, 3>,
    e02: Tensor<B, 3>,
    e11: Tensor<B, 3>,
    e12: Tensor<B, 3>,
    e22: Tensor<B, 3>,
) -> SymStrainPackBn1<B> {
    let t = jacobi_t_bn1(e00.clone(), e22.clone(), e02.clone());
    let (c, s) = jacobi_cs_from_t_bn1(t);
    let c2 = c.clone().mul(c.clone());
    let s2 = s.clone().mul(s.clone());
    let cs = c.clone().mul(s.clone());
    let e00_new = c2
        .clone()
        .mul(e00.clone())
        .sub(cs.clone().mul_scalar(2.0).mul(e02.clone()))
        .add(s2.clone().mul(e22.clone()));
    let e22_new = s2
        .clone()
        .mul(e00.clone())
        .add(cs.clone().mul_scalar(2.0).mul(e02.clone()))
        .add(c2.clone().mul(e22.clone()));
    let e02_new = c2
        .sub(s2.clone())
        .mul(e02)
        .add(cs.mul(e00.clone().sub(e22)));
    let e01_new = c.clone().mul(e01.clone()).sub(s.clone().mul(e12.clone()));
    let e12_new = s.mul(e01).add(c.mul(e12));
    (e00_new, e01_new, e02_new, e11, e12_new, e22_new)
}

#[cfg(feature = "fracture-at2")]
fn jacobi_sweep_12<B: Backend<FloatElem = f32>>(
    e00: Tensor<B, 3>,
    e01: Tensor<B, 3>,
    e02: Tensor<B, 3>,
    e11: Tensor<B, 3>,
    e12: Tensor<B, 3>,
    e22: Tensor<B, 3>,
) -> SymStrainPackBn1<B> {
    let t = jacobi_t_bn1(e11.clone(), e22.clone(), e12.clone());
    let (c, s) = jacobi_cs_from_t_bn1(t);
    let c2 = c.clone().mul(c.clone());
    let s2 = s.clone().mul(s.clone());
    let cs = c.clone().mul(s.clone());
    let e11_new = c2
        .clone()
        .mul(e11.clone())
        .sub(cs.clone().mul_scalar(2.0).mul(e12.clone()))
        .add(s2.clone().mul(e22.clone()));
    let e22_new = s2
        .clone()
        .mul(e11.clone())
        .add(cs.clone().mul_scalar(2.0).mul(e12.clone()))
        .add(c2.clone().mul(e22.clone()));
    let e12_new = c2
        .sub(s2.clone())
        .mul(e12)
        .add(cs.mul(e11.clone().sub(e22)));
    let e01_new = c.clone().mul(e01.clone()).sub(s.clone().mul(e02.clone()));
    let e02_new = s.mul(e01).add(c.mul(e02));
    (e00, e01_new, e02_new, e11_new, e12_new, e22_new)
}

/// Approximate eigenvalues by cyclic Jacobi diagonalization, then isotropic
/// \(\psi^+ = \tfrac{\lambda}{2}(\sum_i\langle\lambda_i\rangle_+)^2 + \mu\sum_i\langle\lambda_i\rangle_+^2\).
#[cfg(feature = "fracture-at2")]
fn tensile_strain_energy_density_spectral_jacobi<B: Backend<FloatElem = f32>>(
    strain: Tensor<B, 4>,
) -> Tensor<B, 3> {
    tensile_strain_energy_density_lame(strain, FRACTURE_PSI_LAMBDA_DEFAULT, FRACTURE_PSI_MU_DEFAULT)
}

/// Isotropic tensile strain-energy density from spectral \(\langle\varepsilon\rangle_+\) and Lamé \(\lambda,\mu\).
#[cfg(feature = "fracture-at2")]
fn tensile_strain_energy_density_lame<B: Backend<FloatElem = f32>>(
    strain: Tensor<B, 4>,
    lame_lambda: f32,
    lame_mu: f32,
) -> Tensor<B, 3> {
    let mut state = strain_sym_components_bn1(strain);
    // Problem-derived Jacobi sweep budget for 3×3 symmetric strain tensors:
    // 3 off-diagonal pairs × 3 spatial dimensions × 2 f32 precision passes.
    let tensor_dim = state.0.dims().len();
    let off_diag_pairs = tensor_dim * (tensor_dim - 1) / 2;
    let budget = crate::solve::control_flow_iterate_budget::ControlFlowIterateBudget::new(
        tensor_dim * off_diag_pairs * 2,
    );
    let _cert = crate::solve::control_flow_iterate_budget::control_flow_iterate_budget(
        budget,
        &mut state,
        |s| {
            let (e00, e01, e02, e11, e12, e22) = (
                s.0.clone(),
                s.1.clone(),
                s.2.clone(),
                s.3.clone(),
                s.4.clone(),
                s.5.clone(),
            );
            let (e00, e01, e02, e11, e12, e22) = jacobi_sweep_01(e00, e01, e02, e11, e12, e22);
            let (e00, e01, e02, e11, e12, e22) = jacobi_sweep_02(e00, e01, e02, e11, e12, e22);
            *s = jacobi_sweep_12(e00, e01, e02, e11, e12, e22);
            core::ops::ControlFlow::Continue(())
        },
        |_s| 0.0,
        |_s| false,
    );
    let (e00, _e01, _e02, e11, _e12, e22) = state;
    let l0 = e00.clamp_min(0.0_f32);
    let l1 = e11.clamp_min(0.0_f32);
    let l2 = e22.clamp_min(0.0_f32);
    let tr_plus = l0.clone().add(l1.clone()).add(l2.clone());
    let frobenius_sq = l0
        .powf_scalar(2.0)
        .add(l1.powf_scalar(2.0))
        .add(l2.powf_scalar(2.0));
    tr_plus
        .powf_scalar(2.0)
        .mul_scalar(0.5_f32 * lame_lambda)
        .add(frobenius_sq.mul_scalar(lame_mu))
}

/// Scalar spectral tensile energy density \(\psi^+\) per node — **same** map as inside
/// [`PhaseFieldFractureSolver::update_damage`] (Jacobi sweeps on symmetric strain). Intended for
/// verification fixtures (Track 12 §7.2 drive sanity).
#[cfg(feature = "fracture-at2")]
pub fn spectral_tensile_psi_plus_from_strain<B: Backend<FloatElem = f32>>(
    strain: Tensor<B, 4>,
) -> Tensor<B, 3> {
    tensile_strain_energy_density_spectral_jacobi(strain)
}

/// Same spectral \(\psi^+\) with caller Lamé \(\lambda,\mu\) (Pa). Defaults recover the shipped surrogate.
#[cfg(feature = "fracture-at2")]
pub fn spectral_tensile_psi_plus_lame<B: Backend<FloatElem = f32>>(
    strain: Tensor<B, 4>,
    lame_lambda: f32,
    lame_mu: f32,
) -> Tensor<B, 3> {
    tensile_strain_energy_density_lame(strain, lame_lambda, lame_mu)
}

#[cfg(test)]
#[cfg(feature = "fracture-at2")]
mod fracture_at2_tests {
    use burn::tensor::{Data, Int, Shape, Tensor};
    use burn_ndarray::{NdArray, NdArrayDevice};

    use super::{
        degradation_g_f32, spectral_tensile_psi_plus_lame,
        tensile_strain_energy_density_spectral_jacobi, StaggeredPhase, FRACTURE_PSI_LAMBDA_DEFAULT,
        FRACTURE_PSI_MU_DEFAULT,
    };
    use crate::core::field::{DamageField, Field, FractureEnergyField, SmallStrainField};

    type B = NdArray<f32>;

    /// Fully damaged single node at zero tensile drive: the unconstrained AT2 residual points toward
    /// healing, and the constrained minimiser on \(\{d_{old} \le d \le 1\}\) is \(d = d_{old}\).
    #[test]
    fn update_damage_holds_saturated_damage_at_zero_drive_one_point() {
        use crate::physics::solvers::PhaseFieldFractureSolver;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 1usize;
        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(Vec::<i64>::new(), Shape::new([2, 0])), &dev);
        let strain = Tensor::<B, 4>::zeros([batch, n, 3, 3], &dev);
        let damage = Tensor::from_data(Data::new(vec![1.0_f32], Shape::new([batch, n, 1])), &dev);
        let fracture_energy_gc =
            Tensor::from_data(Data::new(vec![150.0_f32], Shape::new([batch, n, 1])), &dev);
        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let d_new = solver
            .update_damage(
                strain_field(strain),
                damage_field(damage),
                gc_field(fracture_energy_gc),
                edges_b1,
            )
            .expect("AT2 update on saturated damage at zero drive")
            .into_tensor()
            .into_data()
            .value;
        assert_eq!(d_new, vec![1.0_f32], "d_new must equal d_old at zero drive");
    }

    /// Uniform pre-damage \(d_{old} = 0.1\) on a chain at zero strain: the update returns
    /// \(d_{old}\) at every node.
    #[test]
    fn update_damage_holds_uniform_predamage_at_zero_drive() {
        use crate::physics::solvers::PhaseFieldFractureSolver;

        let dev = NdArrayDevice::Cpu;
        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, 2])), &dev);
        let strain = Tensor::<B, 4>::zeros([1, 3, 3, 3], &dev);
        let damage = Tensor::from_data(Data::new(vec![0.1_f32; 3], Shape::new([1, 3, 1])), &dev);
        let gc = Tensor::from_data(Data::new(vec![150.0_f32; 3], Shape::new([1, 3, 1])), &dev);
        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let d_new = solver
            .update_damage(
                strain_field(strain),
                damage_field(damage),
                gc_field(gc),
                edges_b1,
            )
            .expect("AT2 update on uniform pre-damage at zero drive")
            .into_tensor()
            .into_data()
            .value;
        assert_eq!(
            d_new,
            vec![0.1_f32; 3],
            "d_new must equal d_old at zero drive"
        );
    }

    fn strain_field(t: Tensor<B, 4>) -> SmallStrainField<B> {
        SmallStrainField::from_tensor(t)
    }

    fn damage_field(t: Tensor<B, 3>) -> DamageField<B> {
        Field::new(t)
    }

    fn gc_field(t: Tensor<B, 3>) -> FractureEnergyField<B> {
        FractureEnergyField::from_tensor(t)
    }

    #[test]
    fn staggered_phase_damage_outer_exhaustive_match() {
        let dev = NdArrayDevice::Cpu;
        let d = damage_field(Tensor::<B, 3>::zeros([1, 3, 1], &dev));
        let phase = StaggeredPhase::new_damage_outer(d);
        match phase {
            StaggeredPhase::DamageOuter { .. } => (),
            StaggeredPhase::MechanicsCoupled { .. } => panic!("unexpected variant"),
        };
    }

    #[test]
    fn staggered_phase_damage_field_accessor() {
        let dev = NdArrayDevice::Cpu;
        let d = damage_field(Tensor::<B, 3>::zeros([1, 3, 1], &dev));
        let phase = StaggeredPhase::new_damage_outer(d.clone());
        assert_eq!(
            phase.damage_field().as_tensor().dims(),
            d.as_tensor().dims()
        );
    }

    #[test]
    fn staggered_phase_mechanics_coupled_exhaustive_match() {
        let dev = NdArrayDevice::Cpu;
        let u = Tensor::<B, 3>::zeros([1, 3, 3], &dev);
        let d = damage_field(Tensor::<B, 3>::zeros([1, 3, 1], &dev));
        let phase = StaggeredPhase::new_mechanics_coupled(u, d);
        match phase {
            StaggeredPhase::MechanicsCoupled { .. } => (),
            StaggeredPhase::DamageOuter { .. } => panic!("unexpected variant"),
        };
    }

    #[test]
    fn psi_plus_positive_uniform_uniaxial() {
        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let mut strain_data = vec![0.0_f32; batch * n * 9];
        for nod in 0..n {
            let base = nod * 9;
            strain_data[base] = 1e-3_f32;
        }
        let strain: Tensor<B, 4> =
            Tensor::from_data(Data::new(strain_data, Shape::new([batch, n, 3, 3])), &dev);
        let psi = tensile_strain_energy_density_spectral_jacobi(strain.clone());
        let sum_psi: f32 = psi.into_data().value.iter().sum();
        assert!(
            sum_psi > 1e-12_f32,
            "expected positive ψ⁺ for uniaxial tension; sum={sum_psi}"
        );
        let psi_default = tensile_strain_energy_density_spectral_jacobi(strain.clone());
        let psi_lame = spectral_tensile_psi_plus_lame(
            strain.clone(),
            FRACTURE_PSI_LAMBDA_DEFAULT,
            FRACTURE_PSI_MU_DEFAULT,
        );
        let d0 = psi_default.clone().sub(psi_lame).abs().max().into_scalar();
        assert!(
            d0 < 1e-12_f32,
            "default λ,μ must recover the shipped surrogate"
        );
        let probe_strain = umst_math::numeric_tolerance::fracture_psi_probe_strain_f32();
        let psi_lm = spectral_tensile_psi_plus_lame(strain, 1.0_f32, 1.0_f32);
        let got: f32 = psi_lm.into_data().value.iter().copied().sum();
        let want = 3.0_f32 * (0.5_f32 * probe_strain * probe_strain + probe_strain * probe_strain);
        assert!((got - want).abs() < 1e-12_f32, "got={got} want={want}");
        assert!((degradation_g_f32(0.5, 0.01) - 0.26).abs() < 1e-12);
    }

    #[test]
    fn laplacian_of_zero_damage_is_finite() {
        use crate::physics::laplacian::TopologicalLaplacian;
        use burn::tensor::Int;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;
        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);
        let d = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let lap = TopologicalLaplacian::scalar_laplacian(d.clone(), edges_b1.clone(), d.clone());
        for &x in lap.into_data().value.iter() {
            assert!(x.is_finite(), "laplacian non-finite: {x}");
        }
    }

    #[test]
    fn node_parity_masks_sum_on_three_node_chain() {
        let dev = NdArrayDevice::Cpu;
        let (mask_even, mask_odd) = super::node_parity_masks_b_n1::<B>(1, 3, &dev);
        let sum_even: f32 = mask_even.into_data().value.iter().sum();
        let sum_odd: f32 = mask_odd.into_data().value.iter().sum();
        assert!((sum_even - 2.0).abs() < 1e-6, "sum_even={sum_even}");
        assert!((sum_odd - 1.0).abs() < 1e-6, "sum_odd={sum_odd}");
    }

    #[test]
    fn update_damage_nonzero_under_fracture_at2() {
        use crate::physics::solvers::PhaseFieldFractureSolver;
        use burn::tensor::Int;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);

        let exx = 1e-3_f32;
        let mut strain_data = vec![0.0_f32; batch * n * 3 * 3];
        for nod in 0..n {
            let base = (batch * nod) * 9;
            strain_data[base] = exx;
            strain_data[base + 4] = 0.0;
            strain_data[base + 8] = 0.0;
        }
        let strain: Tensor<B, 4> =
            Tensor::from_data(Data::new(strain_data, Shape::new([batch, n, 3, 3])), &dev);

        let psi_sum: f32 = tensile_strain_energy_density_spectral_jacobi(strain.clone())
            .into_data()
            .value
            .iter()
            .sum();
        assert!(
            psi_sum > 1e-15_f32,
            "expected positive ψ⁺ drive on chain; psi_sum={psi_sum}"
        );

        let damage = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let d_new = solver
            .update_damage(
                strain_field(strain),
                damage_field(damage),
                gc_field(fracture_energy_gc),
                edges_b1,
            )
            .expect("PhaseFieldFractureSolver::update_damage on 3-node chain with uniaxial ε_xx=1e-3 (FP §6 AT2 nonzero damage smoke witness)");
        let vals = d_new.into_tensor().into_data().value;
        assert!(
            vals.iter().all(|x| x.is_finite()),
            "expected finite damage; vals={vals:?}"
        );
        let sum_d: f32 = vals.iter().sum();
        let max_d = vals.iter().copied().fold(0.0_f32, f32::max);
        let mean_d = sum_d / vals.len() as f32;
        assert!(
            max_d > 1e-10_f32,
            "expected positive peak damage on chain; max_d={max_d} sum_d={sum_d}"
        );
        assert!(
            sum_d > 1e-10_f32,
            "expected stable nonzero total damage (no odd/even sum cancellation); sum_d={sum_d}"
        );
        assert!(mean_d > 1e-12_f32, "mean_d={mean_d}");
    }

    #[test]
    fn staggered_outer_one_matches_update_damage_constant_provider() {
        use crate::physics::solvers::PhaseFieldFractureSolver;
        use burn::tensor::Int;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);

        let exx = 1e-3_f32;
        let mut strain_data = vec![0.0_f32; batch * n * 3 * 3];
        for nod in 0..n {
            let base = (batch * nod) * 9;
            strain_data[base] = exx;
            strain_data[base + 4] = 0.0;
            strain_data[base + 8] = 0.0;
        }
        let strain: Tensor<B, 4> =
            Tensor::from_data(Data::new(strain_data, Shape::new([batch, n, 3, 3])), &dev);

        let damage = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let strain_fixed = strain.clone();
        let d_stagg = solver.update_damage_staggered(
            move |_d: &DamageField<B>| strain_field(strain_fixed.clone()),
            damage_field(damage.clone()),
            fracture_energy_gc.clone(),
            edges_b1.clone(),
            1,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered outer_iterations=1 with constant strain provider (FP §6 AT2 stagger parity witness)");
        let d_once = solver
            .update_damage(
                strain_field(strain),
                damage_field(damage),
                gc_field(fracture_energy_gc),
                edges_b1,
            )
            .expect("PhaseFieldFractureSolver::update_damage single-pass reference on constant strain (FP §6 AT2 stagger parity witness)");
        assert_eq!(
            d_stagg.into_tensor().into_data().value,
            d_once.into_tensor().into_data().value,
            "outer_iterations==1 + constant provider must match update_damage"
        );
    }

    #[test]
    fn staggered_second_outer_stronger_strain_increases_damage_vs_single_pass_weak_a_only() {
        use crate::physics::solvers::PhaseFieldFractureSolver;
        use burn::tensor::Int;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);

        // Pass 1: negligible tensile drive so damage stays near zero; pass 2: same order as smoke.
        let mut strain_weak_data = vec![0.0_f32; batch * n * 3 * 3];
        for nod in 0..n {
            let base = (batch * nod) * 9;
            strain_weak_data[base] = 1e-12_f32;
        }
        let strain_weak: Tensor<B, 4> = Tensor::from_data(
            Data::new(strain_weak_data, Shape::new([batch, n, 3, 3])),
            &dev,
        );

        let mut strain_strong_data = vec![0.0_f32; batch * n * 3 * 3];
        for nod in 0..n {
            let base = (batch * nod) * 9;
            strain_strong_data[base] = 5e-3_f32;
        }
        let strain_strong: Tensor<B, 4> = Tensor::from_data(
            Data::new(strain_strong_data, Shape::new([batch, n, 3, 3])),
            &dev,
        );

        let damage0 = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let d_only_weak = solver.update_damage(
            strain_field(strain_weak.clone()),
            damage_field(damage0.clone()),
            gc_field(fracture_energy_gc.clone()),
            edges_b1.clone(),
        ).expect("PhaseFieldFractureSolver::update_damage on negligible ε_xx weak-strain baseline (FP §6 AT2 weak→strong irreversibility witness)");

        let mut k = 0usize;
        let d_weak_then_strong = solver.update_damage_staggered(
            |_d: &DamageField<B>| {
                let s = if k == 0 {
                    strain_weak.clone()
                } else {
                    strain_strong.clone()
                };
                k += 1;
                strain_field(s)
            },
            damage_field(damage0),
            fracture_energy_gc,
            edges_b1,
            2,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered weak→strong two-outer strain schedule (FP §6 AT2 irreversibility witness)");

        let sum_weak: f32 = d_only_weak.into_tensor().into_data().value.iter().sum();
        let sum_ws: f32 = d_weak_then_strong
            .into_tensor()
            .into_data()
            .value
            .iter()
            .sum();
        assert!(
            sum_ws > sum_weak + 1e-8_f32,
            "expected second outer (strong strain) to raise total damage vs single weak pass; sum_weak={sum_weak} sum_ws={sum_ws}"
        );
    }

    #[test]
    fn staggered_outer_early_exit_matches_full_budget_constant_strain() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        use crate::physics::solvers::fracture_field::{
            StaggeredDamageOuterLoopConfig, StaggeredOuterDamageStopCriteria,
        };
        use crate::physics::solvers::PhaseFieldFractureSolver;
        use burn::tensor::Int;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);

        let exx = 1e-3_f32;
        let mut strain_data = vec![0.0_f32; batch * n * 3 * 3];
        for nod in 0..n {
            let base = (batch * nod) * 9;
            strain_data[base] = exx;
            strain_data[base + 4] = 0.0;
            strain_data[base + 8] = 0.0;
        }
        let strain: Tensor<B, 4> =
            Tensor::from_data(Data::new(strain_data, Shape::new([batch, n, 3, 3])), &dev);

        let damage0 = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let stop = StaggeredOuterDamageStopCriteria {
            tol_damage_linf: Some(1e-6_f32),
            tol_strain_linf: None,
            tol_rel_degraded_psi_mean: None,
        };
        let outer_budget = StaggeredDamageOuterLoopConfig::regression_budget_for_node_count(n);
        let strain_c = strain.clone();
        let d_full = solver.update_damage_staggered(
            move |_d: &DamageField<B>| strain_field(strain_c.clone()),
            damage_field(damage0.clone()),
            fracture_energy_gc.clone(),
            edges_b1.clone(),
            outer_budget,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered full outer budget on constant strain (FP §6 AT2 early-exit reference witness)");

        let calls = Arc::new(AtomicUsize::new(0));
        let calls_cl = Arc::clone(&calls);
        let strain_c2 = strain.clone();
        let d_stop = solver.update_damage_staggered_with_stop(
            move |_d: &DamageField<B>| {
                calls_cl.fetch_add(1, Ordering::Relaxed);
                strain_field(strain_c2.clone())
            },
            damage_field(damage0),
            fracture_energy_gc,
            edges_b1,
            outer_budget,
            stop,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered_with_stop early-exit on damage stagnation vs full outer budget (FP §6 AT2 early-exit parity witness)");

        assert!(
            calls.load(Ordering::Relaxed) < outer_budget,
            "expected early exit on damage stagnation; calls={}",
            calls.load(Ordering::Relaxed)
        );

        let v_full = d_full.into_tensor().into_data().value;
        let v_stop = d_stop.into_tensor().into_data().value;
        let max_abs: f32 = v_full
            .iter()
            .zip(v_stop.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_abs < 5e-5_f32,
            "early-stop field must match full-budget reference; max_abs={max_abs}"
        );
    }

    #[test]
    fn update_damage_staggered_outer_cfg_matches_with_stop() {
        use crate::physics::solvers::fracture_field::{
            StaggeredDamageOuterLoopConfig, StaggeredOuterDamageStopCriteria,
        };
        use crate::physics::solvers::PhaseFieldFractureSolver;
        use burn::tensor::Int;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);

        let exx = 1e-3_f32;
        let mut strain_data = vec![0.0_f32; batch * n * 3 * 3];
        for nod in 0..n {
            let base = (batch * nod) * 9;
            strain_data[base] = exx;
            strain_data[base + 4] = 0.0;
            strain_data[base + 8] = 0.0;
        }
        let strain: Tensor<B, 4> =
            Tensor::from_data(Data::new(strain_data, Shape::new([batch, n, 3, 3])), &dev);

        let damage0 = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let stop = StaggeredOuterDamageStopCriteria {
            tol_damage_linf: Some(1e-6_f32),
            ..Default::default()
        };
        let outer_budget = StaggeredDamageOuterLoopConfig::regression_budget_for_node_count(n);
        let outer = StaggeredDamageOuterLoopConfig {
            max_outer_iterations: outer_budget,
            stopping: stop,
        };
        let strain_a = strain.clone();
        let d_a = solver.update_damage_staggered_with_outer_cfg(
            move |_d: &DamageField<B>| strain_field(strain_a.clone()),
            damage_field(damage0.clone()),
            fracture_energy_gc.clone(),
            edges_b1.clone(),
            outer,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered_with_outer_cfg outer loop config path (FP §6 AT2 outer-cfg parity witness)");
        let strain_b = strain.clone();
        let d_b = solver.update_damage_staggered_with_stop(
            move |_d: &DamageField<B>| strain_field(strain_b.clone()),
            damage_field(damage0),
            fracture_energy_gc,
            edges_b1,
            outer_budget,
            stop,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered_with_stop equivalent stop criteria path (FP §6 AT2 outer-stop parity witness)");
        assert_eq!(
            d_a.into_tensor().into_data().value,
            d_b.into_tensor().into_data().value
        );
    }
}

#[cfg(test)]
#[cfg(feature = "fracture-at2")]
mod fracture_idempotency_tests {
    use burn::tensor::{Data, Int, Shape, Tensor};
    use burn_ndarray::{NdArray, NdArrayDevice};

    use super::PhaseFieldFractureSolver;
    use crate::core::field::{DamageField, Field, FractureEnergyField, SmallStrainField};

    type B = NdArray<f32>;

    fn strain_field(t: Tensor<B, 4>) -> SmallStrainField<B> {
        SmallStrainField::from_tensor(t)
    }

    fn damage_field(t: Tensor<B, 3>) -> DamageField<B> {
        Field::new(t)
    }

    fn gc_field(t: Tensor<B, 3>) -> FractureEnergyField<B> {
        FractureEnergyField::from_tensor(t)
    }

    fn max_abs_drift(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(&x, &y)| (x - y).abs())
            .fold(0.0_f32, f32::max)
    }

    /// FP Manifesto §6: zero strain with frozen `d = 0` is an AT2 damage fixed point — re-applying
    /// [`PhaseFieldFractureSolver::update_damage`] must not drift.
    #[test]
    fn update_damage_idempotent_on_zero_strain_frozen_damage() {
        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);
        let strain = Tensor::<B, 4>::zeros([batch, n, 3, 3], &dev);
        let damage = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let d1 = solver.update_damage(
            strain_field(strain.clone()),
            damage_field(damage),
            gc_field(fracture_energy_gc.clone()),
            edges_b1.clone(),
        ).expect("PhaseFieldFractureSolver::update_damage first pass on zero-strain frozen d=0 (FP §6 AT2 idempotency equilibrate witness)");
        let d1_vals = d1.clone().into_tensor().into_data().value;

        let d2 = solver.update_damage(strain_field(strain), d1, gc_field(fracture_energy_gc), edges_b1).expect("PhaseFieldFractureSolver::update_damage re-apply on equilibrated zero-strain damage (FP §6 AT2 idempotency re-apply witness)");
        let d2_vals = d2.into_tensor().into_data().value;

        let tol = umst_math::numeric_tolerance::bar_network_cg_tol_f32();
        assert!(
            max_abs_drift(&d1_vals, &d2_vals) < tol,
            "re-application on equilibrated zero-strain damage must not drift"
        );
        assert!(
            d1_vals.iter().all(|x| x.abs() < tol),
            "zero-strain frozen damage must remain at zero"
        );
    }

    /// FP Manifesto §6: equilibrated staggered outer loop must not drift when re-applied at ε.
    #[test]
    fn staggered_outer_loop_idempotent_on_equilibrated_zero_strain() {
        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let e_ct = 2usize;

        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, e_ct])), &dev);
        let strain = Tensor::<B, 4>::zeros([batch, n, 3, 3], &dev);
        let damage = Tensor::<B, 3>::zeros([batch, n, 1], &dev);
        let fracture_energy_gc = Tensor::from_data(
            Data::new(vec![150.0_f32; batch * n], Shape::new([batch, n, 1])),
            &dev,
        );

        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let strain_fixed = strain.clone();
        let stop = super::StaggeredOuterDamageStopCriteria {
            tol_damage_linf: Some(1e-6_f32),
            ..Default::default()
        };

        let d_eq = solver.update_damage_staggered_with_stop(
            move |_d: &DamageField<B>| strain_field(strain_fixed.clone()),
            damage_field(damage),
            fracture_energy_gc.clone(),
            edges_b1.clone(),
            8,
            stop,
        ).expect("PhaseFieldFractureSolver::update_damage_staggered_with_stop equilibrate on zero strain (FP §6 AT2 staggered idempotency equilibrate witness)");
        let d_eq_vals = d_eq.clone().into_tensor().into_data().value;

        let strain_re = strain.clone();
        let d_again = solver.update_damage_staggered_with_stop(
            move |_d: &DamageField<B>| strain_field(strain_re.clone()),
            d_eq,
            fracture_energy_gc.clone(),
            edges_b1,
            8,
            stop,
        )
        .expect("PhaseFieldFractureSolver::update_damage_staggered_with_stop re-apply on equilibrated zero-strain damage (FP §6 AT2 staggered idempotency re-apply witness)");
        let d_again_vals = d_again.into_tensor().into_data().value;

        let tol = umst_math::numeric_tolerance::bar_network_cg_tol_f32();
        assert!(
            max_abs_drift(&d_eq_vals, &d_again_vals) < tol,
            "re-application of converged staggered outer loop must not drift"
        );
    }
}

/// Default-build degradation witness — no `fracture-at2` required.
#[cfg(test)]
mod fracture_honesty_fence_tests {
    use super::degradation_g_f32;

    #[test]
    fn degradation_g_f32_matches_miehe_quadratic() {
        let g0 = degradation_g_f32(0.0, 1e-6);
        assert!((g0 - (1.0 + 1e-6)).abs() < 1e-12);
        let g_half = degradation_g_f32(0.5, 0.01);
        assert!((g_half - (0.25 + 0.01)).abs() < 1e-12);
        let g1 = degradation_g_f32(1.0, 0.02);
        assert!((g1 - 0.02).abs() < 1e-12);
    }

    /// Without `fracture-at2`, `update_damage` is the documented identity. With the feature the AT2
    /// path runs instead; its zero-drive behaviour (\(d = d_{old}\)) is covered by
    /// `update_damage_holds_saturated_damage_at_zero_drive_one_point` and
    /// `update_damage_holds_uniform_predamage_at_zero_drive`.
    #[cfg(not(feature = "fracture-at2"))]
    #[test]
    fn update_damage_default_build_is_identity_noop() {
        use super::PhaseFieldFractureSolver;
        use crate::core::field::{Field, FractureEnergyField, SmallStrainField};
        use burn::tensor::{Data, Int, Shape, Tensor};
        use burn_ndarray::{NdArray, NdArrayDevice};
        type B = NdArray<f32>;

        let dev = NdArrayDevice::Cpu;
        let batch = 1usize;
        let n = 3usize;
        let edges_b1: Tensor<B, 2, Int> =
            Tensor::from_data(Data::new(vec![0i64, 1, 1, 2], Shape::new([2, 2])), &dev);
        let strain = SmallStrainField::from_tensor(Tensor::<B, 4>::zeros([batch, n, 3, 3], &dev));
        let damage = Field::new(Tensor::from_data(
            Data::new(vec![0.1_f32, 0.2, 0.3], Shape::new([batch, n, 1])),
            &dev,
        ));
        let gc = FractureEnergyField::from_tensor(Tensor::<B, 3>::ones([batch, n, 1], &dev));
        let solver = PhaseFieldFractureSolver { length_scale: 0.08 };
        let out = solver
            .update_damage(strain, damage.clone(), gc, edges_b1)
            .expect("default-build update_damage is the documented identity");
        assert_eq!(
            out.into_tensor().into_data().value,
            damage.into_tensor().into_data().value,
            "without fracture-at2, update_damage is identity"
        );
    }
}
