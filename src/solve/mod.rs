// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Manifold Track C — shared solve combinator integration (budgeted unfold callers).
//!
//! Termination is energy + problem-derived tolerance, not a compiled `max_iters` ceiling.
//! Physics solver sites adopt these wrappers in follow-on cells; this crate stays honest open.

pub mod calibration_fit;
pub mod cap_migration;
pub mod combinator_posture;
pub mod control_flow_iterate_budget;
pub mod dissipation_step;
pub mod implicit_adjoint;
pub mod jarzynski_work;
pub mod manifold_state;
pub mod package_energy_meter;
pub mod scalar_residual_unfold;
pub mod tensor_state_certificate;

pub use calibration_fit::{calibrate, CalibrationModel, CalibrationRefuse};
pub use cap_migration::{CapMigrationDisposition, CapMigrationSite, CAP_MIGRATION_SITES};
pub use combinator_posture::{
    manifold_solve_combinator_honest, manifold_solve_combinator_probe,
    ManifoldSolveCombinatorProbe, MANIFOLD_SOLVE_COMBINATOR_HONEST_FENCE,
    MANIFOLD_SOLVE_COMBINATOR_PHYSICS_GREEN,
};
pub use control_flow_iterate_budget::{
    control_flow_iterate_budget, ControlFlowIterateBudget, ControlFlowIterateCertificate,
};
pub use dissipation_step::{
    admit, admitted_step, dissipative_unfold, Admitted, DissipationStepRefuse, DissipativeStep,
    StepBalance, StepKind,
};
pub use implicit_adjoint::{
    solve_then_sensitivity, AdjointRefuse, ForwardSolve, ImplicitModel,
    ImplicitSensitivity,
};
pub use package_energy_meter::PackageEnergyMeter;
pub use scalar_residual_unfold::scalar_residual_unfold;
/// The exact linear problem, the tensor state of its solve and the certificate taken at convergence.
pub use tensor_state_certificate::{
    certificate_at_converged, ExactLinearProblem, TensorCertificateRefusal, TensorSolveState,
    TensorStateCertificate,
};
pub use manifold_state::{refinement_defect, ManifoldState, ManifoldStateRefusal, So2, So3};
