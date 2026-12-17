// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Stateful-in-tensors equilibrium and transport solvers.
//!
//! Convention: each solver is a zero-sized type with inherent `solve_*` / future `step_*`
//! methods taking explicit **config** structs (see [`crate::physics::time_orchestration`])
//! and returning updated [`burn::tensor::Tensor`]s only — no hidden buffers — so Burn
//! autodiff sees a pure computational graph.
//!
//! ## Verification surfaces (solver lanes vs code)
//! - **[`docs/Solver-Status.md`](../../../docs/Solver-Status.md)** — main solver table and **Solver lanes — THMC**
//!   (implicit split vs monolithic guards, CI boundary, “still open at scale”).
//! - **[`docs/Solver-Status.md`](../../../docs/Solver-Status.md)** — numbered
//!   **#8** (THMC) maps follow-up §R3.1 goals to shipped hooks vs exact acceptance.
//!
//! **Post-`3394b96` THMC roadmap (honest):** commit **`3394b96`** aligned every THMC dense Newton / fail-fast guard on
//! one constant — [`THMC_DENSE_NEWTON_MAX_STACKED_DOFS`] (**64**). The shipped stack **does not** provide a dense
//! Newton solve (nor a dense Jacobian factorisation) for **more than 64** stacked THMC unknowns. A production-scale
//! monolithic step remains **sparse or matrix-free Jacobians**, **Krylov / JFNK**, and **AD-safe** termination on
//! residual norms **‖R‖** (see Solver-Status §THMC and matrix **#8** blocker / next-slice text — do **not** read this as
//! a >64 dense solve claim).

pub mod acoustics;
pub mod electrochemistry;
pub mod fixed_point;
pub mod finite_cell;
pub mod fluid_flow;
pub mod fracture_field;
pub mod krylov_host;
/// Johnson–Zollweg–Gubbins (1993) LJ EOS — `f64` reference (teqp-aligned); not the Burn bridge.
pub mod lj_johnson_1993_reference;
pub mod photonics;
pub mod rheology_flow;
pub mod statistical_mechanics;
pub mod thmc;
#[cfg(feature = "thmc-coupled")]
pub mod thmc_envelope;
#[cfg(feature = "thmc-coupled")]
pub mod thmc_epilogue;
#[cfg(feature = "solver-experimental")]
pub mod thmc_jfnk;
pub mod thmc_residual;
pub mod thmc_residual_inventory;
#[cfg(feature = "thmc-coupled")]
pub mod thmc_split_passes;
#[cfg(feature = "thmc-coupled")]
pub mod thmc_step;
pub mod topology_solver;

pub use crate::physics::mechanics::VectorMechanicsSolver;
pub use acoustics::{AcousticBarNetwork, AcousticGmresConfig, AcousticWaveSolver};
#[cfg(feature = "acoustics-newmark")]
pub use acoustics::{AcousticNewmarkBar1dPeriodic, AcousticNewmarkBar1dWork};
#[cfg(feature = "electrochemistry-mvp")]
pub use electrochemistry::pnp_backward_euler_residual_l2_chain_host_f64;
#[cfg(feature = "electrochemistry-pnp")]
pub use electrochemistry::ElectroChemicalSolver;
pub use electrochemistry::NewtonPnpContext;
pub use fluid_flow::{
    classify_fluid_regime, solve_couette_sdf, solve_poiseuille_sdf, sphere_drag_force_n,
    ChannelFlowProfile, DragLawParams, FluidFlowRefusal, FluidRegime,
};
pub use fracture_field::PhaseFieldFractureSolver;
#[cfg(feature = "fracture-at2")]
pub use fracture_field::{
    spectral_tensile_psi_plus_from_strain, strain_tensor_for_fracture_after_mechanics,
    strain_tensor_for_fracture_from_manifold, strain_tensor_from_bar_network_displacement,
    StaggeredDamageOuterLoopConfig, StaggeredFractureConfig, StaggeredOuterDamageStopCriteria,
    StaggeredPhase,
};
pub use photonics::{
    DecPatchCsrInnerMode, PhotonicsDecFacesPatch, PhotonicsDecPatchConfig,
    PhotonicsHelmholtzSolver, PhotonicsSolver,
};
pub use rheology_flow::BinghamFlowSolver;
#[cfg(feature = "thmc-coupled")]
pub use thmc::reaction_extent_rate_tensor;
#[cfg(feature = "thmc-coupled")]
pub use thmc::{
    mc2010_style_notional_shrink_strain, shrink_strain_from_saturation_loss,
    shrink_strain_from_saturation_loss_tensor,
};
pub use thmc::{
    ChemicalPlan, HydrologicPlan, MechanicalPlan, ReactionExtentKinetics, ThermalPlan,
    ThmcImplicitTAlphaNewtonConfig, ThmcMonolithicNewtonConfig, ThmcSolver, ThmcState,
};
pub use thmc_residual::{
    ResidualThmc, ThmcMonolithicImplicitUnknownLayout, THMC_DENSE_NEWTON_MAX_STACKED_DOFS,
};
#[cfg(feature = "thmc-coupled")]
pub use thmc_residual::{
    ThmcImplicitEulerThermalHumidityReactionExtentResidual,
    ThmcImplicitEulerThermalReactionExtentResidual,
};
pub use thmc_residual_inventory::{
    leg_by_id as thmc_residual_leg_by_id, matph_wire_authorized, residual_leg_close_authorized,
    thmc_residual_honesty_holds, wave3_impl_authorized as thmc_wave3_impl_authorized,
    ThmcResidualLegGateStatus, ThmcResidualLegRow, DRIP_INTEGRATION_TESTS, IDEM_INTEGRATION_TESTS,
    LEG_INVENTORY as THMC_RESIDUAL_INVENTORY, RESIDUAL_WITNESS_TEST_TOTAL, THMC_RESIDUAL_RECEIPT,
    THMC_RESIDUAL_STRING_ERROR_SITES,
};
#[cfg(feature = "thmc-coupled")]
pub use thmc_step::{wire_gate_evidence_post_step, ThmcSolverStep, ThmcStepGateEvidence};
pub use topology_solver::{
    DensityNet, TopologyOptimizer, TopologyOptimizerStub, TopologySolver, TopologySolverConfig,
};

/// Type alias: inner CG / equilibrium controls at the mechanics solver boundary.
pub type MechanicsInnerSolveConfig = crate::physics::time_orchestration::MechanicsInnerLoopConfig;
