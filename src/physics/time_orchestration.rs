// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Multi-scale simulation schedules (Refinement #1).
//!
//! Outer chemistry / agent steps use large `dt_chemistry`. Inner mechanical equilibrium uses
//! its own substeps and tolerances ([`MechanicsInnerLoopConfig`]) so integration is not forced to a
//! single global \(\Delta t\) at the fastest physics scale.
//!
//! # Honest boundary (W29-091)
//!
//! [`SimulationClocks`] + [`MechanicsInnerLoopConfig`] are the **typed schedule SSOT** for
//! chemistry-vs-mechanics decoupling. Unit contracts: `cargo test -p umst-manifold time_orchestration`.
//! Not physics GREEN, not `PRODUCTION_WIRED`, not `MASTER` / OP-5. Fast-physics (`dt_fast_physics`)
//! remains optional and does not imply EM/acoustics production wiring.

use core::num::NonZeroUsize;

use super::hertz_contact::HertzRefusal;

/// Owning slice id for multi-scale time orchestration fence facets.
pub const TIME_ORCHESTRATION_OWNING_SLICE: &str = "time-orchestration-clocks";

/// Honest posture tag — schedule SSOT landed; fleet production wiring refused.
pub const TIME_ORCHESTRATION_POSTURE_TAG: &str = "honest-time-orchestration-research-lane";

/// Honest physics posture — schedule unit contracts pass; does not certify fleet physics GREEN.
pub const TIME_ORCHESTRATION_PHYSICS_GREEN: bool = false;

/// Production wiring — not claimed by the schedule surface alone.
pub const TIME_ORCHESTRATION_PRODUCTION_WIRED: bool = false;

/// Master composition pin — not claimed by this module.
pub const TIME_ORCHESTRATION_MASTER: bool = false;

/// Whether chemistry/mechanics clock decoupling is landed as typed SSOT.
pub const TIME_ORCHESTRATION_CLOCKS_LANDED: bool = true;

/// Whether optional fast-physics dt implies EM/acoustics production wiring (honestly deferred).
pub const TIME_ORCHESTRATION_FAST_PHYSICS_PRODUCTION_WIRED: bool = false;

/// Honest deepen fence for meta / fleet probes.
pub const TIME_ORCHESTRATION_HONEST_FENCE: &str =
    "clocks_landed=true mechanics_inner_loop_decoupled=true fast_physics_production_wired=false production_wired=false master_composition_wired=false physics_green=false";

const _: () = assert!(!TIME_ORCHESTRATION_PRODUCTION_WIRED);
const _: () = assert!(!TIME_ORCHESTRATION_PHYSICS_GREEN);
const _: () = assert!(!TIME_ORCHESTRATION_MASTER);
const _: () = assert!(!TIME_ORCHESTRATION_FAST_PHYSICS_PRODUCTION_WIRED);

/// The typed refusals of the time-orchestration posture: each overclaim, an unlanded schedule, a refused Hertz keeper
/// carrying its [`HertzRefusal`] variant (PB-B10), and a fence string that does not state the honest facets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimeOrchestrationRefusal {
    /// `physics_green` claimed before fleet physics closes.
    PhysicsGreenClaimed,
    /// `production_wired` claimed before the embodied loop closes.
    ProductionWiredClaimed,
    /// `master` claimed by the schedule SSOT alone.
    MasterClaimed,
    /// Optional fast-physics dt claimed as EM/acoustics production wiring.
    FastPhysicsProductionWiredClaimed,
    /// The chemistry/mechanics clock decoupling is not landed.
    ClocksNotLanded,
    /// The crate-root Hertz sphere-plane keeper refused, with its typed refusal.
    HertzKeeper(HertzRefusal),
    /// The `clocks_landed` bool and the typed clocks-landing result disagree (a hand-built probe).
    ClocksFacetDisagrees,
    /// The honest fence string does not state `clocks_landed=true`, `production_wired=false` and `physics_green=false`.
    FenceInconsistent,
}

impl TimeOrchestrationRefusal {
    /// The static message [`time_orchestration_refuse_overclaim`] has always returned for this refusal.
    #[must_use]
    pub fn message(&self) -> &'static str {
        match self {
            Self::PhysicsGreenClaimed => "TIME_ORCHESTRATION_PHYSICS_GREEN must stay false until fleet physics closes",
            Self::ProductionWiredClaimed => {
                "TIME_ORCHESTRATION_PRODUCTION_WIRED must stay false until embodied loop closes"
            }
            Self::MasterClaimed => "TIME_ORCHESTRATION_MASTER must stay false — not claimed by schedule SSOT alone",
            Self::FastPhysicsProductionWiredClaimed => "fast_physics dt must not imply EM/acoustics production wiring",
            Self::ClocksNotLanded | Self::HertzKeeper(_) | Self::ClocksFacetDisagrees | Self::FenceInconsistent => {
                "time_orchestration posture fence inconsistent"
            }
        }
    }
}

impl core::fmt::Display for TimeOrchestrationRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::HertzKeeper(refusal) => write!(f, "{}: the Hertz keeper refused: {refusal}", self.message()),
            Self::ClocksNotLanded => write!(f, "{}: the clocks are not landed", self.message()),
            Self::ClocksFacetDisagrees => write!(f, "{}: clocks_landed disagrees with clocks_landing", self.message()),
            _ => f.write_str(self.message()),
        }
    }
}

/// Typed probe for time-orchestration posture honesty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeOrchestrationPostureProbe {
    pub physics_green: bool,
    pub production_wired: bool,
    pub master: bool,
    /// `clocks_landing.is_ok()`: never true on a refused Hertz keeper.
    pub clocks_landed: bool,
    /// The clocks-landed facet as [`super::clocks_landed_with_hertz_keeper`] returns it, the Hertz keeper's typed
    /// refusal included (PB-B10).
    pub clocks_landing: Result<(), TimeOrchestrationRefusal>,
    pub fast_physics_production_wired: bool,
    pub honest_fence: &'static str,
    pub posture_tag: &'static str,
    pub deepen_cell: &'static str,
}

/// Measured honest-posture snapshot for multi-scale time orchestration.
#[must_use]
pub fn time_orchestration_honest_posture_bundle() -> TimeOrchestrationPostureProbe {
    // Keep the Hertz sphere-plane crate-root surface linked from the schedule lane (PB-B10).
    let hertz_surface = super::hertz_contact_surface_holds();
    posture_with_clocks_landing(super::clocks_landed_with_hertz_keeper(TIME_ORCHESTRATION_CLOCKS_LANDED, &hertz_surface))
}

/// The posture probe with a given clocks-landing result: the bool facet is that result's `is_ok`, and the result
/// itself, a refused Hertz keeper's variant included, is carried into the probe.
#[must_use]
pub fn posture_with_clocks_landing(clocks_landing: Result<(), TimeOrchestrationRefusal>) -> TimeOrchestrationPostureProbe {
    TimeOrchestrationPostureProbe {
        physics_green: TIME_ORCHESTRATION_PHYSICS_GREEN,
        production_wired: TIME_ORCHESTRATION_PRODUCTION_WIRED,
        master: TIME_ORCHESTRATION_MASTER,
        // Landed only when the Hertz keeper admitted: its typed refusal travels in `clocks_landing` (PB-B10).
        clocks_landed: clocks_landing.is_ok(),
        clocks_landing,
        fast_physics_production_wired: TIME_ORCHESTRATION_FAST_PHYSICS_PRODUCTION_WIRED,
        honest_fence: TIME_ORCHESTRATION_HONEST_FENCE,
        posture_tag: TIME_ORCHESTRATION_POSTURE_TAG,
        deepen_cell: TIME_ORCHESTRATION_OWNING_SLICE,
    }
}

/// Schedule SSOT landed with production/master/GREEN composition honestly open: `true` exactly when
/// [`time_orchestration_refuse_overclaim_typed`] admits, so it is never true on a refused Hertz keeper.
#[must_use]
pub fn time_orchestration_posture_honest(probe: &TimeOrchestrationPostureProbe) -> bool {
    time_orchestration_refuse_overclaim_typed(probe).is_ok()
}

/// Refuse GREEN / PRODUCTION_WIRED / MASTER claims on the time-orchestration surface, with each refusal typed; a
/// refused Hertz keeper comes back as [`TimeOrchestrationRefusal::HertzKeeper`] with its [`HertzRefusal`] variant.
///
/// # Errors
/// The first [`TimeOrchestrationRefusal`] the probe meets.
pub fn time_orchestration_refuse_overclaim_typed(
    probe: &TimeOrchestrationPostureProbe,
) -> Result<(), TimeOrchestrationRefusal> {
    if probe.physics_green {
        return Err(TimeOrchestrationRefusal::PhysicsGreenClaimed);
    }
    if probe.production_wired {
        return Err(TimeOrchestrationRefusal::ProductionWiredClaimed);
    }
    if probe.master {
        return Err(TimeOrchestrationRefusal::MasterClaimed);
    }
    if probe.fast_physics_production_wired {
        return Err(TimeOrchestrationRefusal::FastPhysicsProductionWiredClaimed);
    }
    probe.clocks_landing?;
    if !probe.clocks_landed {
        return Err(TimeOrchestrationRefusal::ClocksFacetDisagrees);
    }
    if !(probe.honest_fence.contains("clocks_landed=true")
        && probe.honest_fence.contains("production_wired=false")
        && probe.honest_fence.contains("physics_green=false"))
    {
        return Err(TimeOrchestrationRefusal::FenceInconsistent);
    }
    Ok(())
}

/// Refuse GREEN / PRODUCTION_WIRED / MASTER claims on the time-orchestration surface: the static message of
/// [`time_orchestration_refuse_overclaim_typed`]'s refusal ([`TimeOrchestrationRefusal::message`]).
pub fn time_orchestration_refuse_overclaim(
    probe: &TimeOrchestrationPostureProbe,
) -> Result<(), &'static str> {
    time_orchestration_refuse_overclaim_typed(probe).map_err(|refusal| refusal.message())
}

/// Clocks for coupled THMC + fast physics. The cartridge advances `dt_chemistry`; mechanics and
/// future wave solvers sub-step internally.
#[derive(Clone, Debug)]
pub struct SimulationClocks {
    /// Thermo-chemical outer step (seconds); e.g. 1 hour = 3600.
    pub dt_chemistry: f32,
    /// Quasi-static mechanics inner step when marching toward equilibrium.
    pub dt_mechanics_substep: f32,
    /// Hard cap on mechanics substeps per outer chemistry step.
    pub max_mech_sub_iters_per_chem: u32,
    /// Optional step for electromagnetics / acoustics (nanoseconds).
    pub dt_fast_physics: Option<f32>,
}

impl Default for SimulationClocks {
    fn default() -> Self {
        Self {
            dt_chemistry: 3600.0,
            dt_mechanics_substep: 0.1,
            max_mech_sub_iters_per_chem:
                umst_math::numeric_tolerance::DEFAULT_MECH_SUB_ITERS_PER_CHEM_CAP,
            dt_fast_physics: Some(1e-9),
        }
    }
}

/// Why a [`SimulationClocks`] schedule is inadmissible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockValidationError {
    NonPositiveChemistryDt,
    NonPositiveMechanicsSubstep,
    ZeroMaxMechSubsteps,
    NonPositiveFastPhysicsDt,
}

impl SimulationClocks {
    /// Fail-closed positivity / finiteness fence for multi-scale schedules.
    pub fn validate(&self) -> Result<(), ClockValidationError> {
        if !(self.dt_chemistry.is_finite() && self.dt_chemistry > 0.0) {
            return Err(ClockValidationError::NonPositiveChemistryDt);
        }
        if !(self.dt_mechanics_substep.is_finite() && self.dt_mechanics_substep > 0.0) {
            return Err(ClockValidationError::NonPositiveMechanicsSubstep);
        }
        if self.max_mech_sub_iters_per_chem == 0 {
            return Err(ClockValidationError::ZeroMaxMechSubsteps);
        }
        if let Some(dt_fast) = self.dt_fast_physics {
            if !(dt_fast.is_finite() && dt_fast > 0.0) {
                return Err(ClockValidationError::NonPositiveFastPhysicsDt);
            }
        }
        Ok(())
    }

    /// Ideal substep count \(\lceil dt_{chem}/dt_{mech}\rceil\), uncapped.
    ///
    /// Returns `None` when clocks fail [`Self::validate`].
    #[must_use]
    pub fn ideal_mech_substeps_per_chem(&self) -> Option<u32> {
        self.validate().ok()?;
        let ratio = (self.dt_chemistry / self.dt_mechanics_substep).ceil();
        if !ratio.is_finite() || ratio <= 0.0 {
            return None;
        }
        // Cap at u32::MAX before cast; schedule caps apply separately.
        let ideal = ratio.min(u32::MAX as f32) as u32;
        Some(ideal.max(1))
    }

    /// Mechanics substeps actually taken per chemistry step (ideal ∩ hard cap).
    #[must_use]
    pub fn mech_substeps_per_chem(&self) -> Option<u32> {
        let ideal = self.ideal_mech_substeps_per_chem()?;
        Some(ideal.min(self.max_mech_sub_iters_per_chem).max(1))
    }

    /// Whether the hard cap truncates the ideal chemistry→mechanics ratio.
    #[must_use]
    pub fn mech_substep_cap_binds(&self) -> Option<bool> {
        let ideal = self.ideal_mech_substeps_per_chem()?;
        Some(ideal > self.max_mech_sub_iters_per_chem)
    }
}

/// Controls for mechanical equilibrium — **decoupled** from `dt_chemistry`.
#[derive(Clone, Debug)]
pub struct MechanicsInnerLoopConfig {
    /// CG iteration ceiling; `None` grants one step per unknown of the solve at hand.
    pub max_cg_iterations: Option<NonZeroUsize>,
    pub cg_tolerance: f32,
    /// Same scale as [`Self::cg_tolerance`] for preconditioned residual reporting (alias for tuning PCG).
    pub pcg_tolerance: f32,
    /// Apply diagonal (Jacobi) preconditioning in the projected CG loop (`z = M⁻¹ r`).
    pub use_preconditioner: bool,
    /// Reserved when multiple mechanic passes are needed per chem step.
    pub max_equilibrium_sub_iters: u32,
}

impl Default for MechanicsInnerLoopConfig {
    fn default() -> Self {
        use umst_math::numeric_tolerance::{LinearSolveRelativeTier, ProblemScale};
        let tol = umst_math::numeric_tolerance::linear_solve_relative_tol_f32(
            ProblemScale::unit(),
            LinearSolveRelativeTier::BarNetworkF32Default,
        );
        Self {
            max_cg_iterations: None,
            cg_tolerance: tol,
            pcg_tolerance: tol,
            use_preconditioner: true,
            max_equilibrium_sub_iters: umst_math::numeric_tolerance::DEFAULT_EQUILIBRIUM_SUB_ITERS,
        }
    }
}

impl MechanicsInnerLoopConfig {
    /// Iteration ceiling of one step per unknown, fixed at `n_unknowns` (at least one).
    #[must_use]
    pub fn for_unknowns(n_unknowns: usize) -> Self {
        Self {
            max_cg_iterations: Some(NonZeroUsize::new(n_unknowns).unwrap_or(NonZeroUsize::MIN)),
            ..Self::default()
        }
    }

    /// Caller budget, or `n_unknowns` (at least one) when [`Self::max_cg_iterations`] is `None`.
    #[must_use]
    pub fn iteration_budget(&self, n_unknowns: usize) -> usize {
        self.max_cg_iterations
            .map_or(n_unknowns.max(1), NonZeroUsize::get)
    }

    /// Fail-closed positivity fence for CG / equilibrium knobs.
    ///
    /// A zero CG budget is unrepresentable: [`Self::max_cg_iterations`] is `Option<NonZeroUsize>`.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(self.cg_tolerance.is_finite() && self.cg_tolerance > 0.0) {
            return Err("cg_tolerance must be finite and > 0");
        }
        if !(self.pcg_tolerance.is_finite() && self.pcg_tolerance > 0.0) {
            return Err("pcg_tolerance must be finite and > 0");
        }
        if self.max_equilibrium_sub_iters == 0 {
            return Err("max_equilibrium_sub_iters must be ≥ 1");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_orchestration_default_clocks_validate_and_cap() {
        let clocks = SimulationClocks::default();
        assert!(clocks.validate().is_ok());
        let ideal = clocks
            .ideal_mech_substeps_per_chem()
            .expect("default clocks must yield ideal mech substep count");
        // 3600 / 0.1 = 36000 ideal; default cap 10_000 binds.
        assert_eq!(ideal, 36_000);
        assert_eq!(clocks.mech_substeps_per_chem(), Some(10_000));
        assert_eq!(clocks.mech_substep_cap_binds(), Some(true));
    }

    #[test]
    fn time_orchestration_rejects_non_positive_dts() {
        let bad = SimulationClocks {
            dt_chemistry: 0.0,
            ..SimulationClocks::default()
        };
        assert_eq!(
            bad.validate(),
            Err(ClockValidationError::NonPositiveChemistryDt)
        );
        assert!(bad.mech_substeps_per_chem().is_none());

        let bad_mech = SimulationClocks {
            dt_mechanics_substep: -1.0,
            ..SimulationClocks::default()
        };
        assert_eq!(
            bad_mech.validate(),
            Err(ClockValidationError::NonPositiveMechanicsSubstep)
        );

        let bad_fast = SimulationClocks {
            dt_fast_physics: Some(0.0),
            ..SimulationClocks::default()
        };
        assert_eq!(
            bad_fast.validate(),
            Err(ClockValidationError::NonPositiveFastPhysicsDt)
        );

        let bad_cap = SimulationClocks {
            max_mech_sub_iters_per_chem: 0,
            ..SimulationClocks::default()
        };
        assert_eq!(
            bad_cap.validate(),
            Err(ClockValidationError::ZeroMaxMechSubsteps)
        );
    }

    #[test]
    fn time_orchestration_uncapped_when_chem_near_mech() {
        let clocks = SimulationClocks {
            dt_chemistry: 1.0,
            dt_mechanics_substep: 0.25,
            max_mech_sub_iters_per_chem:
                umst_math::numeric_tolerance::DEFAULT_MECH_SUB_ITERS_PER_CHEM_CAP,
            dt_fast_physics: None,
        };
        assert_eq!(clocks.ideal_mech_substeps_per_chem(), Some(4));
        assert_eq!(clocks.mech_substeps_per_chem(), Some(4));
        assert_eq!(clocks.mech_substep_cap_binds(), Some(false));
    }

    #[test]
    fn time_orchestration_mechanics_inner_loop_default_validates() {
        let cfg = MechanicsInnerLoopConfig::default();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.max_cg_iterations, None);
        assert_eq!(cfg.iteration_budget(40), 40);
        assert_eq!(cfg.iteration_budget(0), 1);
        assert_eq!(
            MechanicsInnerLoopConfig::for_unknowns(12).iteration_budget(99),
            12
        );
        assert_eq!(
            MechanicsInnerLoopConfig::for_unknowns(0).max_cg_iterations,
            Some(NonZeroUsize::MIN)
        );
        assert!(cfg.use_preconditioner);
        assert_eq!(cfg.max_equilibrium_sub_iters, 1);

        let bad = MechanicsInnerLoopConfig {
            max_equilibrium_sub_iters: 0,
            ..MechanicsInnerLoopConfig::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn time_orchestration_explicit_single_iteration_budget_is_kept() {
        let one = MechanicsInnerLoopConfig {
            max_cg_iterations: Some(NonZeroUsize::MIN),
            ..MechanicsInnerLoopConfig::default()
        };
        assert!(one.validate().is_ok());
        assert_eq!(one.iteration_budget(40), 1);
        assert_eq!(
            NonZeroUsize::new(0),
            None,
            "a zero CG budget has no representation"
        );
    }
}
