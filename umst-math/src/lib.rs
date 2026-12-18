// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! UMST mathematical kernel — pure Rust mirror of identities proved in
//! `tytolabs/umst-formal` and `tytolabs/umst-formal-double-slit`.
//!
//! Each public function cites the Lean module and Zenodo DOI in its doc comment.
//! See `theorem_registry::THEOREM_REGISTRY` for a compile-time index.
//!
//! # Crate invariants
//! - **`#![forbid(unsafe_code)]`** — no `unsafe` in this crate.
//! - Prefer **`NotNan<f64>`** on hot numerical boundaries (oracle / closed-loop).

#![cfg_attr(feature = "simd", feature(portable_simd))]
#![forbid(unsafe_code)]
#![deny(warnings)]
#![warn(missing_docs)]

mod kahan;

/// Phase 1 catalog → scalar-layout functor witness (pure; no I/O).
pub mod catalog_functor;
pub mod constants;
/// Formal constants table (`umst-constants`); runtime reads one SSOT through this re-export.
pub use umst_constants;
pub mod content_address;
pub mod credit;
/// §14bis.f-S-0 — PQC primitives (ML-KEM / ML-DSA / SLH-DSA / SHA3-256).
#[allow(missing_docs)]
pub mod crypto;
/// The hybrid KEM combiner's types (FORMAL-PQ-HYBRID-COMBINER-AND-DOWNGRADE-REFUSAL). Their filed production reader
/// is the session admission of HYBRID-KEM-REQUIRED-ON-SYNC-SESSIONS, which calls `crypto::kem::hybrid::combine`.
pub use crypto::kem::hybrid::{
    AgeComparison, ClassicalComponent, ClassicalScheme, CombinerInput, ComponentFault,
    DomainAbsence, Field, HybridLayout, HybridRefusal, PqComponent,
};
pub mod density;
pub mod dignity;
pub mod dpi;
pub mod englert;
pub mod formal_catalog;
pub mod epistemic;
pub mod erasure;
pub mod eta_cog;
pub mod fixtures;
/// §14bis.f-H-8: hardware abstraction *trait* surface (category **𝓗**; FORWARD-PLAN v1.2) — no backends
#[allow(missing_docs)]
pub mod hal;
pub mod hypergraph;
pub mod info_entropy;
pub mod io;
/// Finite-sample Jarzynski free-energy estimator with bias bounds, self-tested on the two-level quench.
pub mod jarzynski;
/// Integral-fluctuation alarm against a known free-energy change, with the tally of its false alarms.
pub mod jarzynski_meter;
pub mod kernels;
pub mod klein;
pub mod kraus;
pub mod landauer;
/// P3 CODATA / Landauer compile-time registry (`math-constants` feature).
#[cfg(feature = "math-constants")]
pub mod landauer_registry;
/// `P53`: Zero-new-crate PQ Level-5 (`ML-KEM-1024` + `BLAKE3` + `ML-DSA-65`) job & result envelopes.
pub mod pq_job_bundle;
pub mod lindblad;
/// Stream fold stops at an RCC floor through the stream-D contraction.
pub mod stream_fold;
/// L1a: matrix-free linear operators with certified structure witnesses (design §2.1).
pub mod linear_operator;
/// Free-fall gravity gate pinned to `UMST.FreeFall.freeFall_gravity_lower_bound`, over exact rationals.
/// The exact-number kernel: one rational, one enclosure, the pinned ln 2 and k_B, and the one entry for floats.
pub mod exact;
pub mod local_gravity;
/// §14bis.f-M-0: M-Arc **manifold** pure math (S², SDF/CSG, Hilbert, octree; GMD) — no I/O
#[allow(missing_docs)]
pub mod manifold;
/// The merge-safety predicate and merge of content-bound history objects (`Memory.MergeSafe`), once.
pub mod merge_safe;
pub use merge_safe::{MergeObject, MergeRefusal};
/// The three memory tiers, their disjoint entry sets and promotion edges (`Memory.TierDisjoint`), once.
pub mod memory_tier;
pub use memory_tier::{
    AttestationRefusal, MemoryTier, OperatorAttestation, TierEntry, TierPromotionRefusal,
};
pub mod median_convergence;
pub mod mi;
pub mod order_statistics_band;
pub mod pmic;
/// L1a: matrix-free preconditioners paired with [`linear_operator`].
pub mod preconditioner;
/// M6: two-part tone joint of a luminance sample set (image columns, video frame halves) as a 2 ⊗ 2 density.
pub mod raster_joint;
pub mod rho_estimator;
pub mod schrodinger;
/// THEOREM-BOUND: scalar Kalman + Joseph EKF smoothers (§14bis.e-TUI-7; vendor umst-prototype-2a)
pub mod smoothing;
/// L1a: typed structural refusals before iterative solve (SOLVER_COMPOSITION_DESIGN §2.2).
pub mod solver_refusal;
/// Black-boxing of linear passive sub-diagrams with the Baez-Fong functor law (Law L-C).
pub mod adaptive_fold_blackbox_functor;
/// Product resolution lattice `H × P × M × F × T × S` with `StrategyRung` as `S`.
pub mod resolution_lattice;
/// Krasnoselskii-Mann and forward-backward splitting steps with verified contraction modulus.
pub mod solve_averaged_operator;
/// Track C coalgebraic solve combinator — Thermo unfold, certified outcomes.
pub mod solve_combinator;
/// Nested solves composed as Kleisli arrows under `unfold`: budget shares, sub-meters, tolerance chain.
pub mod solve_kleisli;
/// Costed lax discretisation functor `D_h`: defect grade (L4), refinement witness (L5), order-free event ledger (F9).
pub mod solve_lax_discretisation;
pub mod solve_reversible_step;
pub mod solve_strategy;
pub mod solve_variational_sweep;
pub mod solve_vector_residual;
/// n_unknowns is escalation evidence for unfold, not a stop.
pub mod problem_size_escalation;
/// Burn-free 64-lane carrier semantic-lane schema (`SEMANTIC-LANE-SCHEMA-ONCE-WITHOUT-BURN`).
pub mod carrier_lane_schema;
/// CG stall window: median gap between strict residual improvements.
pub mod cg_stall_window;
/// CG stall window from the Lanczos spectrum of the coefficient trace.
pub mod cg_spectral_window;
/// Outer loop stops on a KKT certificate or the budget.
pub mod kkt_outer_stop;
/// Solver / regression numeric tolerance SSOT (derive from [`numeric_tolerance::ProblemScale`]).
pub mod numeric_tolerance;
/// Symmetric profile (skyline) matrices, their `L D Lᵀ` factor, definiteness and inertia certificates.
pub mod profile_ldlt;
/// Certified lowest eigenpairs of a symmetric pencil: shift-invert Lanczos as a budgeted unfold.
pub mod generalized_eigen;
pub mod sparse;
/// Exact rational enclosures of binomial and contingency statistics (one home).
pub mod stats;
pub mod tensor;
pub mod theorem_blurbs;
pub mod theorem_registry;
pub mod vne;

/// Action SDF root re-exports (`UMST-MATH-ROOT-REEXPORTS-ACTION-SDF`).
pub use manifold::action_sdf::{
    action_geometry_quotient_key, action_quotient_id, action_sdf_canonicalize,
    compose_chair_action, Action, ActionSdf, ActionShapeId, ComposeOp,
};
/// L1a: linear operator witnesses and matvec trait.
pub use linear_operator::{
    semidefinite_from_nullspace, semidefinite_nullspace, semidefinite_operator,
    spd_from_diagonal_positive, spd_operator, symmetric_from_bilinear_test, symmetric_from_spd,
    symmetric_operator, DiagonalOperator, IdentityOperator, LinearOperator, NullspaceWitness,
    OpError, Semidefinite, Spd, Symmetric,
};
/// L1a: preconditioner trait and diagonal / identity implementations.
pub use preconditioner::{DiagonalPreconditioner, IdentityPreconditioner, Preconditioner};
/// L1a: pre-iteration structural refusal witnesses (§2.2).
pub use solver_refusal::{
    Inconsistent, Mechanism, PrecisionInsufficient, SolverRefusal, SolverRefusalCertifyRefuse,
    Underconstrained,
};
/// CONSTANT-BOUND: CGD registry row types (re-export for wire gate on registry edits).
pub use constants::registry::{ConstantEntry, ConstantTier};
/// CONSTANT-BOUND: compiler pin snapshot parsed from `TOOLCHAIN_PIN.txt`.
pub use constants::toolchain_pin::ToolchainSnapshot;
/// Derivation of a registry row, its census, and the Lean declaration a theorem row names.
pub use constants::derivation::{Derivation, DerivationCensus, LeanDecl};
/// The pinned formal catalog as a set of Lean declarations, and the theorem–constant crosswalk coverage.
pub use theorem_registry::{CatalogDeclarations, CatalogReadError, CrosswalkStats};
/// THEOREM-BOUND: `combine_density_between` (re-export: density diagonal / CGD struct)
pub use density::DensityDiag;
/// THEOREM-BOUND: `clausiusDuhemFwd` (re-export: Englert duality / thermo bridge)
pub use englert::{englert_bound_holds, englert_lhs};
/// CONSTANT-BOUND: `landauer_floor_j_per_bit` (re-export: Landauer bit cost)
pub use landauer::landauer_cost_diagonal_bits;
/// Track C: certified solve outcomes + UCRS Landauer budget types.
pub use solve_combinator::{
    landauer_step_joules, unfold, BoundedPackageMeter, CombinatorRefuse, EnergyBudget,
    EnergySpendProvenance, EnergySpent, FixedJouleMeter, MeasuredPackageMeter, PackagePowerReader,
    ProblemProgressWindow, ProblemTolerance, ProgressCertificate, ResidualCertificate,
    SolveOutcome, StallEvidence, StepEnergyMeter, StrategyRung, Thermo, UnfoldStop,
    UnmeasuredMeter,
};
/// Nested solves composed as Kleisli arrows: the converged composite, its refusal, spends and certificates.
pub use solve_kleisli::{
    nested_unfold, Converged, Nested, NestedRefuse, NestedSpend, SpendLedger, SubMeter,
    SumEnclosure, ToleranceChain,
};
/// Costed lax discretisation functor `D_h`: grade, lax composition (L4), refinement (L5), order-free event ledger (F9).
pub use solve_lax_discretisation::{
    check_refinement, compose_lax, discretised_selection_descends, DiscretisationGrade,
    DiscretisationRefusal, EventLedger, LaxDiscretised, RefinementWitness, StampedCellEvent,
    LAX_DISCRETISATION_FORMAL_KEYS,
};
/// The vector residual beside the unfold's scalar residual: its norms' rational enclosures and the admitted scalar.
pub use solve_vector_residual::{
    ResidualNorm, ScalarBesideVector, VectorResidual, VectorResidualRefusal,
};
/// The monotone-energy variational sweep: the exact Rayleigh quotient of a symmetric operator, the sweep certificate
/// with its ground-energy upper bound, the ledger of a run and its additive truncation grade (L2).
pub use solve_variational_sweep::{
    lift_exact, SweepCertificate, SweepLedger, SymmetricOperator, TruncationGrade,
    VariationalSweepRefusal,
};
/// The per-class strategy chains: the lattice laws, the Newton and Gauss–Newton ladders and their disjoint union.
pub use solve_strategy::{
    ascent, lattice_step, rung_in, ClassRung, GaussNewtonRung, NewtonRung, ProblemClass,
    StrategyLattice, StrategyLatticeRefusal,
};
/// The reversible step: the erased-bit floor, step fuel, the stop rule, the round trip and its outcome.
pub use solve_reversible_step::{
    landauer_floor, round_trip, unfold_reversible, ErasedBits, ReversibleOutcome, ReversibleRefusal,
    ReversibleStep, ReversibleStop, StepFuel,
};
/// CG stall window from the Lanczos spectrum of a CG coefficient trace.
pub use cg_spectral_window::{CgCoeff, SpectralWindow, SpectralWindowRefuse};
/// Profile matrices, their `L D Lᵀ` factor, and the definiteness and inertia certificates it carries.
pub use profile_ldlt::{
    ldlt, spd_factor, Clique, Inertia, LdltFactor, ProfilePattern, ProfileRefuse, SpdFactor,
    SymmetricProfile,
};
/// Certified lowest eigenpairs of a symmetric pencil (shift-invert Lanczos as a budgeted unfold).
pub use generalized_eigen::{
    lowest_eigenpairs, symmetric_eigen_small, tridiagonal_eigen, CertifiedEigenpair, Completeness,
    Deflation, EigenBound,
    EigenRefuse, EigenRequest, GeneralizedEigenSolution, Pencil,
};
/// The typed `M`-norm and the Sturm count with its evidence and refusals.
pub use generalized_eigen::{
    mass_norm, rounding_gamma, sturm_count, MassNorm, SturmEvidence, SturmTrial, SturmUpper, UncheckedReason,
};
/// The progress window of the eigen unfold with its typed overflow refusal.
pub use generalized_eigen::progress_window_len;
/// THEOREM-BOUND: Clausius–Duhem admissibility (`Gate.lean` conjunct; SSOT for ucrs/formal drift)
pub use manifold::csg::{clausius_duhem_admissible, ThermoGateState};
/// Canonical signed-distance field trait re-exported at the crate root for flow solves and design instances.
pub use manifold::Sdf;
/// THEOREM-BOUND: `credit_greedy_optimal` (re-export: PMIC / residual coherence capacity)
pub use crypto::signed_frame::{
    verify_chain, FrameChainRefusal, FrameChainWriter, FrameDigest, SignedFrame, VerifiedChain,
};
pub use pmic::residual_coherence_capacity;
