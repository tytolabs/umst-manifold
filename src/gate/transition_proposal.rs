// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Plain (serde-free) bulk / thermodynamic snapshots and transition checks ported from
//! `umst-prototype` `science/thermodynamic_filter.rs` — mass bound, Clausius–Duhem scalar gate,
//! and strength monotonicity under a cartridge-supplied closure model.

#[path = "constants_registry_mix_calibrated.rs"]
pub mod constants_registry_mix_calibrated;

#[path = "constants_registry_gate_census_fixture.rs"]
pub mod constants_registry_gate_census_fixture;

use super::core_gate::{
    core_gate, mass_conserved_between_densities, scalar_response_from_transition, CoreGateOutcome,
};
use super::material_gate::{
    compose_core_and_material_conjuncts, MaterialConjuncts, MaterialGateOutcome,
    MaterialTransitionWitness,
};
use super::verdict::{AdmissibilityVerdict, ConjunctVerdict, GateRejectReason};
use crate::core::material_transition::{
    intrinsic_strength_or_unmodelled_mpa, reaction_closure_free_energy_j_per_kg,
    MaterialTransitionParams, SubstrateMaterialParams,
};
use umst_gate::material_gate::evaluate_material_conjuncts;

pub use self::constants_registry_gate_census_fixture::{
    CENSUS_BINDER_LIQUID_RATIO, CENSUS_DT_ONE_HOUR_S, CENSUS_FREE_ENERGY_DROP_J,
    CENSUS_GOLDEN_IDENTITY_ENTROPY, CENSUS_GOLDEN_IDENTITY_FREE_ENERGY_J,
    CENSUS_GOLDEN_IDENTITY_REACTION_EXTENT, CENSUS_GOLDEN_IDENTITY_STRENGTH_MPA,
    CENSUS_GOLDEN_MASS_REJECT_ENTROPY, CENSUS_GOLDEN_MASS_REJECT_STRENGTH_MPA,
    CENSUS_GOLDEN_NEGATIVE_DISSIPATION_ENTROPY, CENSUS_GOLDEN_NEGATIVE_DISSIPATION_FREE_ENERGY_J,
    CENSUS_GOLDEN_NEGATIVE_DISSIPATION_FREE_ENERGY_SPIKE_J,
    CENSUS_GOLDEN_NEGATIVE_DISSIPATION_STRENGTH_MPA, CENSUS_HTTP_ADMISSIBILITY_REL_MARGIN,
    CENSUS_HTTP_AGE_DAYS, CENSUS_HTTP_AIR_VOID_FRACTION, CENSUS_HTTP_CONSTITUENT_PRIMARY_KG,
    CENSUS_HTTP_PREDICTED_STRENGTH_MPA, CENSUS_HTTP_TEMPERATURE_C, CENSUS_HTTP_WATER_KG,
    CENSUS_INTRINSIC_STRENGTH_MPA, CENSUS_MASS_REJECT_DENSITY_KG_M3,
    CENSUS_MASS_VIOLATION_DELTA_KG_M3, CENSUS_MIX_CALIBRATED_DENSITY_KG_M3,
    CENSUS_NEGATIVE_DISSIPATION_DENSITY_KG_M3, CENSUS_OPEN_SYSTEM_POWER_W,
    CENSUS_REACTION_EXTENT_HIGH, CENSUS_REACTION_EXTENT_INCREMENT, CENSUS_REACTION_EXTENT_LOW,
    CENSUS_REACTION_EXTENT_MID, CENSUS_REACTION_EXTENT_NEAR_COMPLETE, CENSUS_REACTION_EXTENT_OVER,
    CENSUS_REACTION_EXTENT_REGRESSION, CENSUS_STRENGTH_INTRINSIC_MPA, CENSUS_STRENGTH_MPA_MID,
    CENSUS_STRENGTH_OPEN_SYSTEM_MPA, CENSUS_STRENGTH_REGRESSION_MPA,
};
pub use self::constants_registry_mix_calibrated::{
    mix_calibrated_density_kg_m3, mix_strength_closure_x,
    MIX_CALIBRATION_REFERENCE_TEMPERATURE_K as MIX_CALIBRATION_REFERENCE_TEMPERATURE_GROUNDED,
    MIX_ENTROPY_ALPHA_COEFF, MIX_IDLE_SURFACE_TEMPERATURE_K, SUBSTRATE_REFERENCE_DENSITY_KG_M3,
};
pub use crate::constants::CELSIUS_TO_KELVIN_OFFSET_K;

/// Reference bath for mix-calibrated thermodynamic snapshots (K).
pub const MIX_CALIBRATION_REFERENCE_TEMPERATURE_K: f64 =
    MIX_CALIBRATION_REFERENCE_TEMPERATURE_GROUNDED.value;

/// Minimal JSON-shaped proposal for a bulk material patch (host gate IO).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionScalars {
    pub binder_liquid_ratio: f64,
    pub reaction_extent: f64,
    pub temperature_k: f64,
    /// Intrinsic strength scale (MPa); omit in JSON to use injected [`MaterialTransitionParams`].
    pub s_intrinsic_mpa: Option<f64>,
}

impl TransitionScalars {
    pub fn thermodynamic_snapshot(&self) -> ThermodynamicStateSnapshot {
        self.thermodynamic_snapshot_with_params(&SubstrateMaterialParams)
    }

    pub fn thermodynamic_snapshot_with_params(
        &self,
        params: &impl MaterialTransitionParams,
    ) -> ThermodynamicStateSnapshot {
        let s_intrinsic = self
            .s_intrinsic_mpa
            .unwrap_or_else(|| intrinsic_strength_or_unmodelled_mpa(params));
        ThermodynamicStateSnapshot::from_mix_calibrated_with_params(
            self.binder_liquid_ratio,
            self.reaction_extent,
            self.temperature_k,
            s_intrinsic,
            params,
        )
    }
}

/// Duplicate of thermodynamic gate scalar fields (no wasm / serde).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermodynamicStateSnapshot {
    pub density: f64,
    pub temperature: f64,
    pub free_energy: f64,
    pub entropy: f64,
    pub reaction_extent: f64,
    pub strength: f64,
}

impl ThermodynamicStateSnapshot {
    pub fn new_idle() -> Self {
        ThermodynamicStateSnapshot {
            density: SUBSTRATE_REFERENCE_DENSITY_KG_M3.value,
            temperature: MIX_IDLE_SURFACE_TEMPERATURE_K.value,
            free_energy: 0.0,
            entropy: 0.0,
            reaction_extent: 0.0,
            strength: 0.0,
        }
    }

    pub fn from_mix(w_c: f64, alpha: f64, temp: f64) -> Self {
        Self::from_mix_with_params(w_c, alpha, temp, &SubstrateMaterialParams)
    }

    pub fn from_mix_with_params(
        w_c: f64,
        alpha: f64,
        temp: f64,
        params: &impl MaterialTransitionParams,
    ) -> Self {
        Self::from_mix_calibrated_with_params(
            w_c,
            alpha,
            temp,
            intrinsic_strength_or_unmodelled_mpa(params),
            params,
        )
    }

    pub fn from_mix_calibrated(w_c: f64, alpha: f64, temp: f64, s_intrinsic: f64) -> Self {
        Self::from_mix_calibrated_with_params(
            w_c,
            alpha,
            temp,
            s_intrinsic,
            &SubstrateMaterialParams,
        )
    }

    pub fn from_mix_calibrated_with_params(
        w_c: f64,
        alpha: f64,
        temp: f64,
        s_intrinsic: f64,
        params: &impl MaterialTransitionParams,
    ) -> Self {
        let x = mix_strength_closure_x(w_c, alpha);
        let fc = s_intrinsic * x.powi(3);
        let psi = reaction_closure_free_energy_j_per_kg(params, alpha);

        ThermodynamicStateSnapshot {
            density: mix_calibrated_density_kg_m3(w_c),
            temperature: temp,
            free_energy: psi,
            entropy: alpha * MIX_ENTROPY_ALPHA_COEFF.value,
            reaction_extent: alpha,
            strength: fc,
        }
    }
}

/// Outcome parallel to prototype [`AdmissibilityResult`] fields before reason stringification.
#[allow(missing_docs)] // Legacy bool mirrors — prefer [`Self::conjunct_verdict`] / [`Self::is_accepted`]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermodynamicTransitionOutcome {
    /// Primary discriminant — core ∧ material conjunct cluster.
    pub verdict: ConjunctVerdict,
    /// Legacy mirror of [`ConjunctVerdict::is_accepted`] — prefer [`Self::is_accepted`].
    #[deprecated(
        since = "0.2.0",
        note = "use ThermodynamicTransitionOutcome::is_accepted() or verdict.is_accepted()"
    )]
    pub accepted: bool,
    pub dissipation: f64,
    /// Legacy core conjunct witness — prefer [`CoreGateOutcome`] via open-system route.
    #[deprecated(
        since = "0.2.0",
        note = "use ThermodynamicTransitionOutcome::is_mass_conserved() or CoreGateOutcome::mass_conserved"
    )]
    pub mass_conserved: bool,
    /// Legacy CD ∧ strength fold — prefer [`Self::is_energy_positive`] / [`Self::rest_verdict`].
    #[deprecated(
        since = "0.2.0",
        note = "use ThermodynamicTransitionOutcome::is_energy_positive() or rest_verdict()"
    )]
    pub energy_positive: bool,
    /// Reaction-extent monotonicity (`gate_sdf` conjunct).
    #[deprecated(
        since = "0.2.0",
        note = "use ThermodynamicTransitionOutcome::is_reaction_extent_irreversible() or verdict"
    )]
    pub reaction_extent_irreversible: bool,
}

impl ThermodynamicTransitionOutcome {
    /// Borrow the primary [`ConjunctVerdict`] discriminant (FP P2.4 SSOT).
    #[inline]
    #[must_use]
    pub fn conjunct_verdict(self) -> ConjunctVerdict {
        self.verdict
    }

    /// Whether the composed transition cluster accepted (wire bytes unchanged).
    #[inline]
    #[must_use]
    pub fn is_accepted(self) -> bool {
        self.verdict.is_accepted()
    }

    /// Legacy mass-balance conjunct witness (unchanged semantics).
    #[inline]
    #[must_use]
    #[allow(deprecated)]
    pub fn is_mass_conserved(self) -> bool {
        self.mass_conserved
    }

    /// Legacy CD ∧ strength fold witness (unchanged semantics — not Core-only CD).
    #[inline]
    #[must_use]
    #[allow(deprecated)]
    pub fn is_energy_positive(self) -> bool {
        self.energy_positive
    }

    /// Legacy reaction-extent irreversibility witness (unchanged semantics).
    #[inline]
    #[must_use]
    #[allow(deprecated)]
    pub fn is_reaction_extent_irreversible(self) -> bool {
        self.reaction_extent_irreversible
    }

    /// REST-stable verdict via locked transition conjunct ladder (legacy `energy_positive` fold).
    pub fn rest_verdict(&self) -> AdmissibilityVerdict {
        AdmissibilityVerdict::from_transition_conjuncts(
            self.is_accepted(),
            self.is_mass_conserved(),
            self.is_energy_positive(),
        )
    }

    /// Alias for [`Self::rest_verdict`] — preserved for call-site compatibility.
    pub fn verdict(&self) -> AdmissibilityVerdict {
        self.rest_verdict()
    }
}

/// Stateful filter with tolerance and counters (prototype semantics).
#[derive(Debug, Clone)]
pub struct TransitionFilter {
    tolerance: f64,
    rejections: u64,
    acceptances: u64,
}

impl Default for TransitionFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl TransitionFilter {
    pub fn new() -> Self {
        TransitionFilter {
            tolerance: umst_math::numeric_tolerance::transition_tolerance_f64(),
            rejections: 0,
            acceptances: 0,
        }
    }

    pub fn with_tolerance(tolerance: f64) -> Self {
        TransitionFilter {
            tolerance,
            rejections: 0,
            acceptances: 0,
        }
    }

    /// Algorithm 1 from prototype: mass jump bound, `D_int = −ρ ψ̇`, strength monotonicity.
    ///
    /// Telemetry wrapper around [`transition_outcome`]; mutates accept/reject counters only.
    pub fn check_transition(
        &mut self,
        old_state: &ThermodynamicStateSnapshot,
        new_state: &ThermodynamicStateSnapshot,
        dt: f64,
    ) -> ThermodynamicTransitionOutcome {
        let outcome = transition_outcome(old_state, new_state, dt, self.tolerance);
        if outcome.is_accepted() {
            self.acceptances += 1;
        } else {
            self.rejections += 1;
        }
        outcome
    }

    pub fn acceptances(&self) -> u64 {
        self.acceptances
    }

    pub fn rejections(&self) -> u64 {
        self.rejections
    }

    pub fn reset_stats(&mut self) {
        self.acceptances = 0;
        self.rejections = 0;
    }
}

/// Default numeric tolerance for scalar transition gates (C-ABI and host evaluators).
pub const TRANSITION_TOLERANCE: f64 = 1e-6;

/// Mass jump band (kg/m³) — re-exported from Core gate (canonical owner: [`super::core_gate`]).
pub use super::core_gate::GATE_MASS_TOLERANCE_KG_M3;

/// Shared writer: legacy bool mirrors from Core ∧ Material witnesses (REST ladder SSOT).
#[must_use]
#[allow(deprecated)]
pub(super) fn transition_outcome_from_gate_witnesses(
    verdict: ConjunctVerdict,
    core: CoreGateOutcome,
    material: MaterialGateOutcome,
) -> ThermodynamicTransitionOutcome {
    let energy_positive = core.is_clausius_duhem() && material.is_strength_monotonic();
    let mass_conserved = core.is_mass_conserved();
    let reaction_extent_irreversible = material.is_reaction_extent_irreversible();
    let accepted = mass_conserved && energy_positive && reaction_extent_irreversible;
    ThermodynamicTransitionOutcome {
        verdict,
        accepted,
        dissipation: core.dissipation,
        mass_conserved,
        energy_positive,
        reaction_extent_irreversible,
    }
}

#[must_use]
fn transition_snapshot_well_formed(s: &ThermodynamicStateSnapshot) -> bool {
    s.density.is_finite()
        && s.temperature.is_finite()
        && s.temperature > 0.0
        && s.free_energy.is_finite()
        && s.entropy.is_finite()
        && s.reaction_extent.is_finite()
        && s.strength.is_finite()
}

/// Pure Core thermodynamic state carrying only mass and Clausius–Duhem fields
/// (no material-specific strength or reaction extent).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreThermodynamicState {
    /// Bulk density [kg/m³].
    pub density: f64,
    /// Absolute temperature [K].
    pub temperature: f64,
    /// Specific Helmholtz free energy [J/kg].
    pub free_energy: f64,
    /// Specific entropy [J/(kg·K)].
    pub entropy: f64,
}

impl CoreThermodynamicState {
    /// Whether all Core thermodynamic scalars are finite and temperature is strictly positive.
    #[must_use]
    pub fn is_well_formed(&self) -> bool {
        self.density.is_finite()
            && self.temperature.is_finite()
            && self.temperature > 0.0
            && self.free_energy.is_finite()
            && self.entropy.is_finite()
    }
}

/// Typed refusal when evaluating the Core thermodynamic gate on a transition step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CoreTransitionRefusal {
    /// Old or new Core state had a non-finite field or non-positive temperature.
    MalformedState,
    /// Time step `dt` was non-finite or non-positive.
    NonPositiveDt {
        /// Offending `dt` value.
        dt: f64,
    },
    /// Open-system power input was non-finite.
    NonFinitePowerInput {
        /// Offending power input value.
        power_input: f64,
    },
    /// Tolerance was non-finite or negative.
    InvalidTolerance {
        /// Offending tolerance value.
        tolerance: f64,
    },
}

impl std::fmt::Display for CoreTransitionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MalformedState => {
                f.write_str("core thermodynamic state has non-finite field or non-positive temperature")
            }
            Self::NonPositiveDt { dt } => write!(f, "time step dt must be finite and > 0 (got {dt})"),
            Self::NonFinitePowerInput { power_input } => {
                write!(f, "open-system power_input must be finite (got {power_input})")
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "gate tolerance must be finite and >= 0 (got {tolerance})")
            }
        }
    }
}

impl std::error::Error for CoreTransitionRefusal {}

/// Typed refusal from a composed Core + [`MaterialConjuncts`] gate evaluation.
#[derive(Debug, Clone, PartialEq)]
pub enum MaterialGateRefusal<R> {
    /// Core thermodynamic inputs were malformed.
    Core(CoreTransitionRefusal),
    /// Material conjunct evaluator refused its witness.
    Material(R),
}

impl<R: std::fmt::Display> std::fmt::Display for MaterialGateRefusal<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Core(err) => write!(f, "core gate refusal: {err}"),
            Self::Material(err) => write!(f, "material conjunct refusal: {err}"),
        }
    }
}

impl<R: std::fmt::Debug + std::fmt::Display> std::error::Error for MaterialGateRefusal<R> {}

/// Outcome of composing the Core gate (`mass ∧ Clausius–Duhem`) with any [`MaterialConjuncts`]
/// implementation through [`ConjunctVerdict::compose`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComposedGateOutcome {
    /// Composed Core ∧ Material verdict (short-circuits on Core rejection).
    pub verdict: ConjunctVerdict,
    /// Core gate outcome (`mass ∧ Clausius–Duhem`).
    pub core: CoreGateOutcome,
    /// Material-specific conjunct verdict.
    pub material_verdict: ConjunctVerdict,
}

impl ComposedGateOutcome {
    /// Whether both Core and Material conjuncts accepted the transition.
    #[must_use]
    pub fn is_accepted(&self) -> bool {
        self.verdict.is_accepted()
    }
}

/// Evaluate only the Core gate (`mass ∧ Clausius–Duhem`) on pure [`CoreThermodynamicState`] inputs.
///
/// # Errors
/// Returns [`CoreTransitionRefusal`] when states, `dt`, `power_input`, or `tolerance` are malformed.
pub fn core_gate_from_states(
    old_state: &CoreThermodynamicState,
    new_state: &CoreThermodynamicState,
    dt: f64,
    power_input: f64,
    tolerance: f64,
) -> Result<CoreGateOutcome, CoreTransitionRefusal> {
    if !old_state.is_well_formed() || !new_state.is_well_formed() {
        return Err(CoreTransitionRefusal::MalformedState);
    }
    if !dt.is_finite() || dt <= 0.0 {
        return Err(CoreTransitionRefusal::NonPositiveDt { dt });
    }
    if !power_input.is_finite() {
        return Err(CoreTransitionRefusal::NonFinitePowerInput { power_input });
    }
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(CoreTransitionRefusal::InvalidTolerance { tolerance });
    }
    let mass_conserved = mass_conserved_between_densities(old_state.density, new_state.density);
    let response = scalar_response_from_transition(
        old_state.density,
        new_state.density,
        old_state.free_energy,
        new_state.free_energy,
        dt,
        power_input,
    );
    Ok(core_gate(&response, mass_conserved, tolerance))
}

/// Passive transition evaluator parameterized by any `M: MaterialConjuncts`.
///
/// Evaluates the frozen Core gate (`P_input = 0`) on [`CoreThermodynamicState`] and composes it
/// with `material.evaluate(witness)` via [`ConjunctVerdict::compose`].
///
/// # Errors
/// Returns [`MaterialGateRefusal::Core`] when Core inputs are malformed, or
/// [`MaterialGateRefusal::Material`] when `material` refuses `witness`.
pub fn transition_outcome_with_material<M: MaterialConjuncts>(
    old_state: &CoreThermodynamicState,
    new_state: &CoreThermodynamicState,
    dt: f64,
    tolerance: f64,
    material: &M,
    witness: &M::Witness,
) -> Result<ComposedGateOutcome, MaterialGateRefusal<M::Refuse>> {
    let core = core_gate_from_states(old_state, new_state, dt, 0.0, tolerance)
        .map_err(MaterialGateRefusal::Core)?;
    let material_verdict = material
        .evaluate(witness)
        .map_err(MaterialGateRefusal::Material)?;
    let verdict = compose_core_and_material_conjuncts(core.verdict, material, witness)
        .map_err(MaterialGateRefusal::Material)?;
    Ok(ComposedGateOutcome {
        verdict,
        core,
        material_verdict,
    })
}

struct LegacyMaterialWitnessConjuncts {
    tolerance: f64,
}

impl MaterialConjuncts for LegacyMaterialWitnessConjuncts {
    type Witness = MaterialTransitionWitness;
    type Refuse = std::convert::Infallible;

    fn class(&self) -> umst_cartridge_api::material_class::MaterialClass {
        umst_cartridge_api::material_class::MaterialClass::HydraulicBinderMix
    }

    fn conjuncts(
        &self,
    ) -> Result<
        Vec<umst_cartridge_api::material_conjuncts::ConjunctSpec>,
        umst_cartridge_api::material_conjuncts::ConjunctSpecRefusal,
    > {
        Ok(vec![])
    }

    fn evaluate(&self, witness: &Self::Witness) -> Result<ConjunctVerdict, Self::Refuse> {
        Ok(evaluate_material_conjuncts(witness, self.tolerance).conjunct_verdict())
    }
}

/// Pure transition evaluator: `(old, new, dt, ε) → outcome` with no filter state.
///
/// **Composition:** [`core_gate`] (Mass + CD, `P_input=0`) ∧ consumer [`evaluate_material_conjuncts`] (strength + reaction).
/// Legacy field `energy_positive` bundles CD with strength monotonicity for parity — use
/// [`CoreGateOutcome`] / [`MaterialGateOutcome`] directly when you need the §17.3 split.
///
/// Aligns with [`thermodynamic_transition_admissible_tol`] and umst-math [`gate_sdf`].
/// Telemetry-only wrapper: [`TransitionFilter::check_transition`].
#[must_use]
#[allow(deprecated)]
pub fn transition_outcome(
    old_state: &ThermodynamicStateSnapshot,
    new_state: &ThermodynamicStateSnapshot,
    dt: f64,
    tolerance: f64,
) -> ThermodynamicTransitionOutcome {
    if !transition_snapshot_well_formed(old_state)
        || !transition_snapshot_well_formed(new_state)
        || !dt.is_finite()
        || dt <= 0.0
    {
        return ThermodynamicTransitionOutcome {
            verdict: ConjunctVerdict::Rejected(GateRejectReason::MalformedInput),
            accepted: false,
            dissipation: 0.0,
            mass_conserved: false,
            energy_positive: false,
            reaction_extent_irreversible: false,
        };
    }

    let old_core = CoreThermodynamicState {
        density: old_state.density,
        temperature: old_state.temperature,
        free_energy: old_state.free_energy,
        entropy: old_state.entropy,
    };
    let new_core = CoreThermodynamicState {
        density: new_state.density,
        temperature: new_state.temperature,
        free_energy: new_state.free_energy,
        entropy: new_state.entropy,
    };
    let witness = MaterialTransitionWitness {
        old_strength: old_state.strength,
        new_strength: new_state.strength,
        old_reaction_extent: old_state.reaction_extent,
        new_reaction_extent: new_state.reaction_extent,
    };
    let material = evaluate_material_conjuncts(&witness, tolerance);
    let legacy_conjuncts = LegacyMaterialWitnessConjuncts { tolerance };
    match transition_outcome_with_material(
        &old_core,
        &new_core,
        dt,
        tolerance,
        &legacy_conjuncts,
        &witness,
    ) {
        Ok(composed) => {
            transition_outcome_from_gate_witnesses(composed.verdict, composed.core, material)
        }
        Err(MaterialGateRefusal::Core(_)) | Err(MaterialGateRefusal::Material(_)) => {
            ThermodynamicTransitionOutcome {
                verdict: ConjunctVerdict::Rejected(GateRejectReason::MalformedInput),
                accepted: false,
                dissipation: 0.0,
                mass_conserved: false,
                energy_positive: false,
                reaction_extent_irreversible: false,
            }
        }
    }
}

/// Pure transition predicate — explicit inputs → admissibility (no filter handle, no counters).
///
/// Matches the material-agnostic C-ABI semantics: mass jump bound, Clausius–Duhem
/// dissipation, reaction-extent irreversibility, strength monotonicity, and upper strength cap.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn thermodynamic_transition_admissible(
    old_density: f64,
    old_free_energy: f64,
    old_reaction_extent: f64,
    old_strength: f64,
    new_density: f64,
    new_free_energy: f64,
    new_reaction_extent: f64,
    new_strength: f64,
    new_max_strength: f64,
    dt: f64,
) -> bool {
    thermodynamic_transition_admissible_tol(
        old_density,
        old_free_energy,
        old_reaction_extent,
        old_strength,
        new_density,
        new_free_energy,
        new_reaction_extent,
        new_strength,
        new_max_strength,
        dt,
        TRANSITION_TOLERANCE,
    )
}

/// Tolerance-parameterized variant for tests and calibrated hosts.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn thermodynamic_transition_admissible_tol(
    old_density: f64,
    old_free_energy: f64,
    old_reaction_extent: f64,
    old_strength: f64,
    new_density: f64,
    new_free_energy: f64,
    new_reaction_extent: f64,
    new_strength: f64,
    new_max_strength: f64,
    dt: f64,
    tolerance: f64,
) -> bool {
    if !old_density.is_finite()
        || !old_free_energy.is_finite()
        || !old_reaction_extent.is_finite()
        || !old_strength.is_finite()
        || !new_density.is_finite()
        || !new_free_energy.is_finite()
        || !new_reaction_extent.is_finite()
        || !new_strength.is_finite()
        || !new_max_strength.is_finite()
        || !dt.is_finite()
        || dt <= 0.0
    {
        return false;
    }
    let mass_conserved = (new_density - old_density).abs() < GATE_MASS_TOLERANCE_KG_M3;
    let rho = (old_density + new_density) / 2.0;
    let psi_dot = (new_free_energy - old_free_energy) / (dt + 1e-10);
    let d_int = -rho * psi_dot;
    let strength_monotonic = new_strength >= old_strength - tolerance;
    let reaction_extent_irreversible = new_reaction_extent >= old_reaction_extent - tolerance;
    let strength_bounded = new_strength <= new_max_strength;
    mass_conserved
        && d_int >= -tolerance
        && strength_monotonic
        && reaction_extent_irreversible
        && strength_bounded
}

/// Convenience: evaluate directly from JSON-shaped proposals without building snapshots manually.
pub fn evaluate_transition(
    filter: &mut TransitionFilter,
    old: &TransitionScalars,
    new: &TransitionScalars,
    dt_seconds: f64,
) -> ThermodynamicTransitionOutcome {
    evaluate_transition_with_params(filter, old, new, dt_seconds, &SubstrateMaterialParams)
}

/// Pure proposal evaluation with an injected closure witness (no filter counters).
#[must_use]
pub fn evaluate_transition_pure_with_params(
    old: &TransitionScalars,
    new: &TransitionScalars,
    dt_seconds: f64,
    params: &impl MaterialTransitionParams,
    tolerance: f64,
) -> ThermodynamicTransitionOutcome {
    let old_s = old.thermodynamic_snapshot_with_params(params);
    let new_s = new.thermodynamic_snapshot_with_params(params);
    transition_outcome(&old_s, &new_s, dt_seconds, tolerance)
}

/// Proposal evaluation with injected witness; telemetry via optional filter counters.
pub fn evaluate_transition_with_params(
    filter: &mut TransitionFilter,
    old: &TransitionScalars,
    new: &TransitionScalars,
    dt_seconds: f64,
    params: &impl MaterialTransitionParams,
) -> ThermodynamicTransitionOutcome {
    let old_s = old.thermodynamic_snapshot_with_params(params);
    let new_s = new.thermodynamic_snapshot_with_params(params);
    filter.check_transition(&old_s, &new_s, dt_seconds)
}

#[deprecated(note = "renamed to evaluate_transition")]
pub fn evaluate_mix_transition(
    filter: &mut TransitionFilter,
    old: &TransitionScalars,
    new: &TransitionScalars,
    dt_seconds: f64,
) -> ThermodynamicTransitionOutcome {
    evaluate_transition(filter, old, new, dt_seconds)
}

#[deprecated(note = "renamed to TransitionScalars")]
pub type MixProposalScalars = TransitionScalars;

#[deprecated(note = "renamed to TransitionFilter")]
pub type ThermodynamicMixFilter = TransitionFilter;

#[cfg(test)]
#[allow(deprecated)]
mod transition_outcome_tests {
    use super::*;
    use umst_math::manifold::csg::{gate_sdf, thermo_gate_from_reaction_extent, ThermoGateState};

    fn snapshot_to_gate(s: &ThermodynamicStateSnapshot, max_strength: f64) -> ThermoGateState {
        thermo_gate_from_reaction_extent(
            s.density,
            s.free_energy,
            s.reaction_extent,
            s.strength,
            max_strength,
        )
    }

    #[test]
    fn transition_outcome_matches_thermodynamic_admissible_tol() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let mut new = old;
        new.reaction_extent = CENSUS_REACTION_EXTENT_MID.value;
        new.free_energy = old.free_energy - CENSUS_FREE_ENERGY_DROP_J.value;
        let dt = 1.0;
        let tol = TRANSITION_TOLERANCE;
        let outcome = transition_outcome(&old, &new, dt, tol);
        let adm = thermodynamic_transition_admissible_tol(
            old.density,
            old.free_energy,
            old.reaction_extent,
            old.strength,
            new.density,
            new.free_energy,
            new.reaction_extent,
            new.strength,
            CENSUS_STRENGTH_INTRINSIC_MPA.value,
            dt,
            tol,
        );
        assert_eq!(outcome.is_accepted(), adm);
        assert!(outcome.is_reaction_extent_irreversible());
    }

    #[test]
    fn transition_outcome_rejects_reaction_extent_regression() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_HIGH.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let mut new = old;
        new.reaction_extent = CENSUS_REACTION_EXTENT_REGRESSION.value;
        let outcome = transition_outcome(&old, &new, 1.0, TRANSITION_TOLERANCE);
        assert!(!outcome.is_reaction_extent_irreversible());
        assert!(!outcome.is_accepted());
    }

    #[test]
    fn transition_outcome_conjunct_verdict_matches_rest_ladder() {
        fn rest_from_conjunct(v: ConjunctVerdict) -> AdmissibilityVerdict {
            match v {
                ConjunctVerdict::Accepted => AdmissibilityVerdict::Accepted,
                ConjunctVerdict::Rejected(reason) => reason.to_rest_verdict(),
            }
        }

        let scenarios = [
            (
                ThermodynamicStateSnapshot::from_mix_calibrated(
                    CENSUS_BINDER_LIQUID_RATIO.value,
                    CENSUS_REACTION_EXTENT_LOW.value,
                    MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
                    CENSUS_INTRINSIC_STRENGTH_MPA.value,
                ),
                ThermodynamicStateSnapshot::from_mix_calibrated(
                    CENSUS_BINDER_LIQUID_RATIO.value,
                    CENSUS_REACTION_EXTENT_MID.value,
                    MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
                    CENSUS_STRENGTH_MPA_MID.value,
                ),
            ),
            (
                ThermodynamicStateSnapshot::from_mix_calibrated(
                    CENSUS_BINDER_LIQUID_RATIO.value,
                    CENSUS_REACTION_EXTENT_HIGH.value,
                    MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
                    CENSUS_INTRINSIC_STRENGTH_MPA.value,
                ),
                {
                    let mut n = ThermodynamicStateSnapshot::from_mix_calibrated(
                        CENSUS_BINDER_LIQUID_RATIO.value,
                        CENSUS_REACTION_EXTENT_HIGH.value,
                        MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
                        CENSUS_INTRINSIC_STRENGTH_MPA.value,
                    );
                    n.reaction_extent = 0.1;
                    n
                },
            ),
            (
                ThermodynamicStateSnapshot::from_mix_calibrated(
                    CENSUS_BINDER_LIQUID_RATIO.value,
                    CENSUS_REACTION_EXTENT_LOW.value,
                    MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
                    CENSUS_INTRINSIC_STRENGTH_MPA.value,
                ),
                {
                    let mut n = ThermodynamicStateSnapshot::from_mix_calibrated(
                        CENSUS_BINDER_LIQUID_RATIO.value,
                        CENSUS_REACTION_EXTENT_MID.value,
                        MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
                        CENSUS_STRENGTH_MPA_MID.value,
                    );
                    n.strength = 10.0;
                    n
                },
            ),
        ];

        for (old, new) in scenarios {
            let outcome = transition_outcome(&old, &new, 1.0, TRANSITION_TOLERANCE);
            assert_eq!(
                outcome.verdict(),
                AdmissibilityVerdict::from_transition_conjuncts(
                    outcome.is_accepted(),
                    outcome.is_mass_conserved(),
                    outcome.is_energy_positive(),
                ),
                "REST ladder must match stored bool conjuncts"
            );
            if outcome.is_accepted() {
                assert_eq!(outcome.verdict, ConjunctVerdict::Accepted);
            } else {
                assert_ne!(outcome.verdict, ConjunctVerdict::Accepted);
            }
            assert_eq!(
                rest_from_conjunct(outcome.verdict),
                outcome.verdict(),
                "composed ConjunctVerdict REST map must match legacy ladder"
            );
            if matches!(
                outcome.verdict,
                ConjunctVerdict::Rejected(GateRejectReason::StrengthRegression)
            ) {
                assert!(
                    !outcome.is_energy_positive(),
                    "strength regression must fold into energy_positive=false"
                );
                assert_eq!(
                    outcome.verdict(),
                    AdmissibilityVerdict::NegativeDissipation,
                    "strength regression → NEGATIVE_DISSIPATION via legacy fold"
                );
            }
        }
    }

    #[test]
    fn transition_outcome_rejects_malformed_input() {
        let idle = ThermodynamicStateSnapshot::new_idle();
        let outcome = transition_outcome(&idle, &idle, -1.0, TRANSITION_TOLERANCE);
        assert_eq!(
            outcome.verdict,
            ConjunctVerdict::Rejected(GateRejectReason::MalformedInput)
        );
        assert!(!outcome.is_accepted());
    }

    #[test]
    fn transition_outcome_aligns_with_gate_sdf_sign() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let new = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_MID.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_STRENGTH_MPA_MID.value,
        );
        let outcome = transition_outcome(&old, &new, 1.0, TRANSITION_TOLERANCE);
        let g = gate_sdf(
            &snapshot_to_gate(&old, CENSUS_STRENGTH_INTRINSIC_MPA.value),
            &snapshot_to_gate(&new, 80.0),
        );
        if outcome.is_accepted() {
            assert!(g <= TRANSITION_TOLERANCE, "accepted ⇒ gate_sdf ≤ ε ({g})");
        }
    }

    #[test]
    fn transition_outcome_rejects_strength_regression() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_NEAR_COMPLETE.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_STRENGTH_INTRINSIC_MPA.value,
        );
        let mut new = old;
        new.strength = CENSUS_STRENGTH_REGRESSION_MPA.value;
        new.reaction_extent = old.reaction_extent + CENSUS_REACTION_EXTENT_INCREMENT.value;
        assert!(old.strength > new.strength);
        let outcome = transition_outcome(&old, &new, 1.0, TRANSITION_TOLERANCE);
        assert!(!outcome.is_accepted());
        assert!(!outcome.is_energy_positive());
        assert_eq!(
            outcome.verdict,
            ConjunctVerdict::Rejected(GateRejectReason::StrengthRegression)
        );
    }

    #[test]
    fn transition_outcome_rejects_non_positive_temperature() {
        let mut bad = ThermodynamicStateSnapshot::new_idle();
        bad.temperature = 0.0;
        let idle = ThermodynamicStateSnapshot::new_idle();
        let outcome = transition_outcome(&idle, &bad, 1.0, TRANSITION_TOLERANCE);
        assert_eq!(
            outcome.verdict,
            ConjunctVerdict::Rejected(GateRejectReason::MalformedInput)
        );
    }

    #[test]
    fn transition_outcome_rejects_nan_snapshot_field() {
        let mut nan = ThermodynamicStateSnapshot::new_idle();
        nan.density = f64::NAN;
        let idle = ThermodynamicStateSnapshot::new_idle();
        let outcome = transition_outcome(&idle, &nan, 1.0, TRANSITION_TOLERANCE);
        assert_eq!(
            outcome.verdict,
            ConjunctVerdict::Rejected(GateRejectReason::MalformedInput)
        );
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod transition_constants_tests {
    use super::*;

    #[test]
    fn transition_tolerance_constant_pinned() {
        assert_eq!(TRANSITION_TOLERANCE, 1e-6);
    }

    /// The census mass-violation fixture jumps density by more than the gate's mass band, and the gate
    /// rejects that jump on mass while it accepts a jump inside the band.
    #[test]
    fn census_mass_violation_lies_outside_the_gate_mass_band() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let mut inside = old;
        inside.density += 0.5 * GATE_MASS_TOLERANCE_KG_M3;
        let mut outside = old;
        outside.density += CENSUS_MASS_VIOLATION_DELTA_KG_M3.value;
        assert!(transition_outcome(&old, &inside, 1.0, TRANSITION_TOLERANCE).is_mass_conserved());
        assert!(!transition_outcome(&old, &outside, 1.0, TRANSITION_TOLERANCE).is_mass_conserved());
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod transition_filter_tests {
    use super::*;

    #[test]
    fn transition_filter_counters_and_reset() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let good = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_MID.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_STRENGTH_MPA_MID.value,
        );
        let mut bad = old;
        bad.reaction_extent = 0.1;
        let mut filter = TransitionFilter::new();
        assert_eq!(filter.acceptances(), 0);
        assert_eq!(filter.rejections(), 0);

        assert!(filter.check_transition(&old, &good, 1.0).is_accepted());
        assert!(!filter.check_transition(&old, &bad, 1.0).is_accepted());
        assert_eq!(filter.acceptances(), 1);
        assert_eq!(filter.rejections(), 1);

        filter.reset_stats();
        assert_eq!(filter.acceptances(), 0);
        assert_eq!(filter.rejections(), 0);
    }

    #[test]
    fn transition_filter_with_tolerance_accepts_boundary() {
        let tol = TRANSITION_TOLERANCE;
        let mut filter = TransitionFilter::with_tolerance(tol);
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_HIGH.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let mut new = old;
        new.reaction_extent = old.reaction_extent - tol;
        new.strength = old.strength - tol;
        let outcome = filter.check_transition(&old, &new, 1.0);
        assert!(outcome.is_accepted());
        assert_eq!(filter.acceptances(), 1);
    }

    #[test]
    fn evaluate_transition_increments_filter_counters() {
        let old = TransitionScalars {
            binder_liquid_ratio: CENSUS_BINDER_LIQUID_RATIO.value,
            reaction_extent: CENSUS_REACTION_EXTENT_LOW.value,
            temperature_k: MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            s_intrinsic_mpa: Some(CENSUS_INTRINSIC_STRENGTH_MPA.value),
        };
        let new = TransitionScalars {
            binder_liquid_ratio: CENSUS_BINDER_LIQUID_RATIO.value,
            reaction_extent: CENSUS_REACTION_EXTENT_MID.value,
            temperature_k: MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            s_intrinsic_mpa: Some(CENSUS_STRENGTH_MPA_MID.value),
        };
        let mut filter = TransitionFilter::new();
        let outcome = evaluate_transition(&mut filter, &old, &new, 1.0);
        assert!(outcome.is_accepted());
        assert_eq!(filter.acceptances(), 1);
        assert_eq!(filter.rejections(), 0);
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod transition_scalars_tests {
    use super::*;
    use crate::core::material_transition::SubstrateMaterialParams;

    #[test]
    fn transition_scalars_snapshot_matches_from_mix_calibrated() {
        let scalars = TransitionScalars {
            binder_liquid_ratio: CENSUS_BINDER_LIQUID_RATIO.value,
            reaction_extent: CENSUS_REACTION_EXTENT_MID.value,
            temperature_k: MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            s_intrinsic_mpa: Some(CENSUS_STRENGTH_MPA_MID.value),
        };
        let via_scalars = scalars.thermodynamic_snapshot();
        let direct = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_MID.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_STRENGTH_MPA_MID.value,
        );
        assert_eq!(via_scalars.density, direct.density);
        assert_eq!(via_scalars.temperature, direct.temperature);
        assert_eq!(via_scalars.free_energy, direct.free_energy);
        assert_eq!(via_scalars.reaction_extent, direct.reaction_extent);
        assert_eq!(via_scalars.strength, direct.strength);
    }

    #[test]
    fn evaluate_transition_pure_matches_transition_outcome() {
        let old = TransitionScalars {
            binder_liquid_ratio: CENSUS_BINDER_LIQUID_RATIO.value,
            reaction_extent: CENSUS_REACTION_EXTENT_LOW.value,
            temperature_k: MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            s_intrinsic_mpa: Some(CENSUS_INTRINSIC_STRENGTH_MPA.value),
        };
        let new = TransitionScalars {
            binder_liquid_ratio: CENSUS_BINDER_LIQUID_RATIO.value,
            reaction_extent: CENSUS_REACTION_EXTENT_MID.value,
            temperature_k: MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            s_intrinsic_mpa: Some(CENSUS_STRENGTH_MPA_MID.value),
        };
        let params = SubstrateMaterialParams;
        let pure =
            evaluate_transition_pure_with_params(&old, &new, 1.0, &params, TRANSITION_TOLERANCE);
        let old_s = old.thermodynamic_snapshot_with_params(&params);
        let new_s = new.thermodynamic_snapshot_with_params(&params);
        let direct = transition_outcome(&old_s, &new_s, 1.0, TRANSITION_TOLERANCE);
        assert_eq!(pure.is_accepted(), direct.is_accepted());
        assert_eq!(pure.verdict, direct.verdict);
    }

    #[test]
    fn hydration_progression_from_mix_calibrated_accepted() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            0.45,
            0.0,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            80.0,
        );
        let new = ThermodynamicStateSnapshot::from_mix_calibrated(
            0.45,
            0.5,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            80.0,
        );
        let dt = 28.0 * 24.0 * 3600.0;
        let outcome = transition_outcome(&old, &new, dt, TRANSITION_TOLERANCE);
        assert!(outcome.is_accepted());
        assert!(new.reaction_extent > old.reaction_extent);
        assert!(new.strength >= old.strength);
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod transition_admissible_tests {
    use super::*;

    #[test]
    fn thermodynamic_admissible_delegates_to_tol() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let new = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_MID.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_STRENGTH_MPA_MID.value,
        );
        let dt = 1.0;
        let adm = thermodynamic_transition_admissible(
            old.density,
            old.free_energy,
            old.reaction_extent,
            old.strength,
            new.density,
            new.free_energy,
            new.reaction_extent,
            new.strength,
            CENSUS_STRENGTH_INTRINSIC_MPA.value,
            dt,
        );
        let adm_tol = thermodynamic_transition_admissible_tol(
            old.density,
            old.free_energy,
            old.reaction_extent,
            old.strength,
            new.density,
            new.free_energy,
            new.reaction_extent,
            new.strength,
            CENSUS_STRENGTH_INTRINSIC_MPA.value,
            dt,
            TRANSITION_TOLERANCE,
        );
        assert_eq!(adm, adm_tol);
        assert!(adm);
    }

    #[test]
    fn thermodynamic_admissible_tol_rejects_strength_cap() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let mut new = old;
        new.strength = 90.0;
        assert!(transition_outcome(&old, &new, 1.0, TRANSITION_TOLERANCE).is_accepted());
        assert!(!thermodynamic_transition_admissible_tol(
            old.density,
            old.free_energy,
            old.reaction_extent,
            old.strength,
            new.density,
            new.free_energy,
            new.reaction_extent,
            new.strength,
            80.0,
            1.0,
            TRANSITION_TOLERANCE,
        ));
    }

    #[test]
    fn thermodynamic_admissible_tol_rejects_malformed_dt() {
        let s = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        assert!(!thermodynamic_transition_admissible_tol(
            s.density,
            s.free_energy,
            s.reaction_extent,
            s.strength,
            s.density,
            s.free_energy,
            s.reaction_extent,
            s.strength,
            CENSUS_STRENGTH_INTRINSIC_MPA.value,
            -1.0,
            TRANSITION_TOLERANCE,
        ));
    }

    #[test]
    fn c01_c02_agree_when_strength_cap_inactive() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let mut new = old;
        new.reaction_extent = CENSUS_REACTION_EXTENT_MID.value;
        new.free_energy = old.free_energy - CENSUS_FREE_ENERGY_DROP_J.value;
        let dt = 1.0;
        let tol = TRANSITION_TOLERANCE;
        let outcome = transition_outcome(&old, &new, dt, tol);
        let tol_adm = thermodynamic_transition_admissible_tol(
            old.density,
            old.free_energy,
            old.reaction_extent,
            old.strength,
            new.density,
            new.free_energy,
            new.reaction_extent,
            new.strength,
            CENSUS_STRENGTH_INTRINSIC_MPA.value,
            dt,
            tol,
        );
        assert_eq!(outcome.is_accepted(), tol_adm);
    }
}

/// Golden vectors from [`tests/gate_parity_fixture.rs`] / `docs/GOLDEN_FIXTURES.md`.
#[cfg(test)]
#[allow(deprecated)]
mod golden_fixture_transition_tests {
    use super::*;
    use crate::constants::AMBIENT_REFERENCE_TEMPERATURE_K;
    use crate::gate::verdict::AdmissibilityVerdict;

    fn golden_identity_admissible() -> (ThermodynamicStateSnapshot, ThermodynamicStateSnapshot, f64)
    {
        let s = ThermodynamicStateSnapshot {
            density: SUBSTRATE_REFERENCE_DENSITY_KG_M3.value,
            temperature: MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            free_energy: CENSUS_GOLDEN_IDENTITY_FREE_ENERGY_J.value,
            entropy: CENSUS_GOLDEN_IDENTITY_ENTROPY.value,
            reaction_extent: CENSUS_GOLDEN_IDENTITY_REACTION_EXTENT.value,
            strength: CENSUS_GOLDEN_IDENTITY_STRENGTH_MPA.value,
        };
        (s, s, 1.0)
    }

    fn golden_mass_reject() -> (ThermodynamicStateSnapshot, ThermodynamicStateSnapshot, f64) {
        let old = ThermodynamicStateSnapshot {
            density: SUBSTRATE_REFERENCE_DENSITY_KG_M3.value,
            temperature: MIX_IDLE_SURFACE_TEMPERATURE_K.value,
            free_energy: 0.0,
            entropy: CENSUS_GOLDEN_MASS_REJECT_ENTROPY.value,
            reaction_extent: CENSUS_REACTION_EXTENT_LOW.value,
            strength: CENSUS_GOLDEN_MASS_REJECT_STRENGTH_MPA.value,
        };
        let mut new = old;
        new.density = CENSUS_MASS_REJECT_DENSITY_KG_M3.value;
        (old, new, CENSUS_DT_ONE_HOUR_S.value)
    }

    fn golden_negative_dissipation_reject(
    ) -> (ThermodynamicStateSnapshot, ThermodynamicStateSnapshot, f64) {
        let old = ThermodynamicStateSnapshot {
            density: CENSUS_NEGATIVE_DISSIPATION_DENSITY_KG_M3.value,
            temperature: AMBIENT_REFERENCE_TEMPERATURE_K,
            free_energy: CENSUS_GOLDEN_NEGATIVE_DISSIPATION_FREE_ENERGY_J.value,
            entropy: CENSUS_GOLDEN_NEGATIVE_DISSIPATION_ENTROPY.value,
            reaction_extent: 0.5,
            strength: CENSUS_GOLDEN_NEGATIVE_DISSIPATION_STRENGTH_MPA.value,
        };
        let mut new = old;
        new.free_energy = CENSUS_GOLDEN_NEGATIVE_DISSIPATION_FREE_ENERGY_SPIKE_J.value;
        (old, new, 1.0)
    }

    #[test]
    fn golden_identity_admissible_via_transition_outcome() {
        let (old, new, dt) = golden_identity_admissible();
        let outcome = transition_outcome(&old, &new, dt, TRANSITION_TOLERANCE);
        assert!(outcome.is_accepted());
        assert_eq!(outcome.rest_verdict(), AdmissibilityVerdict::Accepted);
    }

    #[test]
    fn golden_mass_reject_via_transition_outcome() {
        let (old, new, dt) = golden_mass_reject();
        let outcome = transition_outcome(&old, &new, dt, TRANSITION_TOLERANCE);
        assert!(!outcome.is_accepted());
        assert!(!outcome.is_mass_conserved());
        assert_eq!(outcome.rest_verdict(), AdmissibilityVerdict::MassViolation);
    }

    #[test]
    fn golden_negative_dissipation_via_transition_outcome() {
        let (old, new, dt) = golden_negative_dissipation_reject();
        let outcome = transition_outcome(&old, &new, dt, TRANSITION_TOLERANCE);
        assert!(!outcome.is_accepted());
        assert!(!outcome.is_energy_positive());
        assert_eq!(
            outcome.rest_verdict(),
            AdmissibilityVerdict::NegativeDissipation
        );
    }

    #[test]
    fn golden_negative_dissipation_fixture_uses_ambient_reference() {
        let (old, _, _) = golden_negative_dissipation_reject();
        assert_eq!(old.temperature, AMBIENT_REFERENCE_TEMPERATURE_K);
    }
}

#[cfg(test)]
#[allow(deprecated)]
mod transition_witness_tests {
    use super::*;
    use crate::gate::core_gate::{core_gate, scalar_response_from_transition};
    use crate::gate::material_gate::MaterialTransitionWitness;
    use crate::gate::verdict::ConjunctVerdict;
    use umst_gate::material_gate::evaluate_material_conjuncts;

    #[test]
    fn transition_outcome_from_gate_witnesses_composes_core_and_material() {
        let old = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_LOW.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_INTRINSIC_STRENGTH_MPA.value,
        );
        let new = ThermodynamicStateSnapshot::from_mix_calibrated(
            CENSUS_BINDER_LIQUID_RATIO.value,
            CENSUS_REACTION_EXTENT_MID.value,
            MIX_CALIBRATION_REFERENCE_TEMPERATURE_K,
            CENSUS_STRENGTH_MPA_MID.value,
        );
        let response = scalar_response_from_transition(
            old.density,
            new.density,
            old.free_energy,
            new.free_energy,
            1.0,
            0.0,
        );
        let core = core_gate(&response, true, TRANSITION_TOLERANCE);
        let material = evaluate_material_conjuncts(
            &MaterialTransitionWitness {
                old_strength: old.strength,
                new_strength: new.strength,
                old_reaction_extent: old.reaction_extent,
                new_reaction_extent: new.reaction_extent,
            },
            TRANSITION_TOLERANCE,
        );
        let verdict = ConjunctVerdict::compose(core.verdict, material.verdict);
        let composed = transition_outcome_from_gate_witnesses(verdict, core, material);
        let direct = transition_outcome(&old, &new, 1.0, TRANSITION_TOLERANCE);
        assert_eq!(composed.is_accepted(), direct.is_accepted());
        assert_eq!(composed.verdict, direct.verdict);
        assert_eq!(composed.dissipation, direct.dissipation);
    }

    #[test]
    fn w8e14_transition_outcome_from_witnesses_matches_direct_on_idle() {
        let idle = ThermodynamicStateSnapshot::new_idle();
        let direct = transition_outcome(&idle, &idle, 1.0, TRANSITION_TOLERANCE);
        let response = scalar_response_from_transition(
            idle.density,
            idle.density,
            idle.free_energy,
            idle.free_energy,
            1.0,
            0.0,
        );
        let core = core_gate(&response, true, TRANSITION_TOLERANCE);
        let material = evaluate_material_conjuncts(
            &MaterialTransitionWitness {
                old_strength: idle.strength,
                new_strength: idle.strength,
                old_reaction_extent: idle.reaction_extent,
                new_reaction_extent: idle.reaction_extent,
            },
            TRANSITION_TOLERANCE,
        );
        let verdict = ConjunctVerdict::compose(core.verdict, material.verdict);
        let composed = transition_outcome_from_gate_witnesses(verdict, core, material);
        assert_eq!(composed.is_accepted(), direct.is_accepted());
    }
}

#[cfg(test)]
mod mix_calibration_temperature_ssot_tests {
    use super::*;

    #[test]
    fn celsius_offset_plus_twenty_k_is_mix_calibration_bath() {
        assert!(
            (CELSIUS_TO_KELVIN_OFFSET_K + 20.0 - MIX_CALIBRATION_REFERENCE_TEMPERATURE_K).abs()
                < 1e-9
        );
    }

    #[test]
    fn celsius_offset_pins_substrate_neutral_boost_ref() {
        use crate::core::material_transition::ReactionExtentKineticsSpec;
        let boost = ReactionExtentKineticsSpec::substrate_neutral().t_boost_ref_k;
        assert!((boost - CELSIUS_TO_KELVIN_OFFSET_K as f32).abs() < 1e-4);
    }

    #[test]
    fn http_manifest_sources_use_mix_calibration_constants() {
        let manifest = include_str!("http_manifest.rs");
        assert!(manifest.contains("CELSIUS_TO_KELVIN_OFFSET_K"));
        assert!(manifest.contains("MIX_CALIBRATION_REFERENCE_TEMPERATURE_K"));
        assert!(!manifest.contains("+ 273.15"));
    }
}
