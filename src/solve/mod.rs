// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Manifold Track C — shared solve combinator integration (budgeted unfold callers).
//!
//! Termination is energy + problem-derived tolerance, not a compiled `max_iters` ceiling.
//! Physics solver sites adopt these wrappers in follow-on cells; this crate stays honest open.

pub mod adaptive_atlas_burn_blocks;
pub mod adaptive_guaranteed_estimator_equilibrated;
pub mod adaptive_seam_passivity_certificate;
pub mod atlas;
pub mod calibration;
pub mod calibration_cert;
pub mod calibration_fit;
pub mod cap_migration;
pub mod combinator_posture;
pub mod control_flow_iterate_budget;
pub mod dissipation_step;
pub mod distributed;
pub mod entropy_flux_step;
pub mod fluid_factor;
pub mod implicit_adjoint;
pub mod jarzynski_work;
pub mod kernel_census;
pub mod knowing_post;
pub mod landscape_composite;
pub mod lens_bayes;
pub mod manifold_state;
pub mod marking_policy;
pub mod msdf_cover;
pub mod package_energy_meter;
pub mod receding;
pub mod rk4_step;
pub mod scalar_residual_unfold;
pub mod stochastic_outcome;
pub mod surrogate_certified;
pub mod tensor_state_certificate;
pub mod transfer_lens;

pub use adaptive_atlas_burn_blocks::{BlockTensor, BlockTensorRefusal, ForwardErrorGrade};
pub use adaptive_guaranteed_estimator_equilibrated::{
    certify_frictional_contact, certify_prager_synge, EquilibratedRefusal,
    FrictionalContactCertificate, PragerSyngeCertificate,
};
pub use adaptive_seam_passivity_certificate::{
    certify_seam_passivity, MacroStepBarrierInput, SeamFacePayload, SeamPassivityCertificate,
    SeamPassivityRefusal,
};
pub use atlas::{Atlas, AtlasRefusal, FaceLaw, MaterialState, Move, Section};
pub use calibration::{
    calibration_solve, CalibrationEquilibratedInput, CalibrationFitReceipt, CalibrationSolveConfig,
    CalibrationSolveOutcome, CalibrationSolveRefuse, NextExperimentPool,
};
pub use calibration_cert::{
    barc_cert_to_json, emit_barc_cert_from_fit, CalibrationBarcCert, CalibrationCertMetadata,
    CalibrationCertRefusal, CalibrationResidualSummary,
};
pub use calibration_fit::{
    calibrate, CalibrationFit, CalibrationModel, CalibrationRefuse, IdentifiabilityQuotient,
};
pub use distributed::{merge_consensus_unfold, DistributedParticipant, DistributedRefusal, MergedCertificate};
pub use entropy_flux_step::{
    check_entropy_flux_step, chorin_split_energy_balance, ChorinSplitBalance, EntropyFluxRefusal,
    EntropyFluxStepReport,
};
pub use fluid_factor::{
    compose_fluid_unfold_factor, FieldAtomCoupling, FluidFactorRefusal, FluidUnfoldFactor,
};
pub use kernel_census::{
    audit_kernel_census, KernelCensusRefusal, KernelCensusRow, KernelDisposition,
    SOLVER_KERNEL_CENSUS,
};
pub use knowing_post::{KnowingLedger, KnowingPostEntry, KnowingPostRefusal};
pub use landscape_composite::{
    compose_landscape_step, CompositeFactor, LandscapeCompositeRefusal, LandscapeCompositeStep,
};
pub use lens_bayes::{AtlasBayesLens, AtlasSolveLens, AtlasSolveView, BayesianPosterior, LensBayesRefusal};
pub use marking_policy::{
    hysteresis_decision, independent_set_rounds, select_by, MarkingCandidate, MarkingOutcomeRow,
    MarkingPolicy, MarkingRefusal,
};
pub use receding::{certify_receding_horizon, RecedingRefusal, RecedingStepOutcome};
pub use stochastic_outcome::{
    evaluate_stochastic_outcome, gelman_rubin_r_hat, StochasticOutcome, StochasticRefusal,
};
pub use surrogate_certified::{
    certify_proposal, CertificateKind, CertificateRefusal, Certified, CheckedCertificate,
    LyapunovCert, Proposer, ResidualCert,
};
pub use transfer_lens::{TransferDefect, TransferLens};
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
pub use package_energy_meter::{FallbackPackageEnergyMeter, PackageEnergyMeter};
pub use scalar_residual_unfold::scalar_residual_unfold;
/// The exact linear problem, the tensor state of its solve and the certificate taken at convergence.
pub use tensor_state_certificate::{
    certificate_at_converged, ExactLinearProblem, TensorCertificateRefusal, TensorSolveState,
    TensorStateCertificate,
};
pub use manifold_state::{refinement_defect, ManifoldState, ManifoldStateRefusal, So2, So3};
