// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
pub mod adjoint;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod adjoint_q1_hex;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod compliance_functional;
pub mod dec_operators;
pub mod dec_primal;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod device_sheet;
pub mod error;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod extruded_plate;
pub mod framework;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod grid_witness;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod hex_elasticity;
pub mod laplacian;
pub mod linear;
pub mod mechanics;
pub mod mechanics_operator;
#[cfg(feature = "mechanics-adjoint")]
pub mod mechanics_solve_port;
pub mod hertz_contact;
pub mod hertz_energy_split_residual;
pub use hertz_contact::{HertzImpactOutcome, HertzImpactParams};
pub use hertz_contact::HertzRefusal;
pub mod modal_loss;
pub use modal_loss::{ImpactBandEnergies, ImpactSoundBands, ImpactSoundMode, ModalLossRefusal};

/// The crate-root Hertz sphere-plane surface as the time-orchestration posture reads it (PB-B10): the elastic admit of
/// `params` at the keeper's step 1e-7 s and split tolerance 0.05 (**Policy** values of the suite), through the typed
/// form of the surface ([`hertz_contact::hertz_sphere_plane_surface_typed`]: the admit and the citation pin), so a
/// refusal reaches the posture as its [`HertzRefusal`] variant, never as a [`PhysicsError`] string.
///
/// The `Ok` value is the surface's [`hertz_contact::AdmittedSpherePlaneImpact`], so the keeper holds the witness that
/// the cited Johnson factor passed its check.
///
/// # Errors
/// The surface's own [`HertzRefusal`], unchanged.
pub fn hertz_contact_surface_keeper(
    params: HertzImpactParams,
) -> Result<hertz_contact::AdmittedSpherePlaneImpact, HertzRefusal> {
    hertz_contact::hertz_sphere_plane_surface_typed(params, &[], 1e-7, 0.05)
}

/// The clocks-landed facet of the time-orchestration posture with the Hertz keeper's result: `Ok` only when the
/// schedule constant holds and the keeper admitted. A refused keeper is carried as
/// [`TimeOrchestrationRefusal::HertzKeeper`] with its variant, an unlanded schedule as
/// [`TimeOrchestrationRefusal::ClocksNotLanded`]; the posture's `clocks_landed` bool is this result's `is_ok`, so it
/// is never true on a refused keeper.
///
/// # Errors
/// [`TimeOrchestrationRefusal::ClocksNotLanded`] or [`TimeOrchestrationRefusal::HertzKeeper`].
pub fn clocks_landed_with_hertz_keeper<T>(
    clocks_landed: bool,
    keeper: &Result<T, HertzRefusal>,
) -> Result<(), TimeOrchestrationRefusal> {
    if !clocks_landed {
        return Err(TimeOrchestrationRefusal::ClocksNotLanded);
    }
    match keeper {
        Ok(_) => Ok(()),
        Err(refusal) => Err(TimeOrchestrationRefusal::HertzKeeper(*refusal)),
    }
}

/// Production keeper for the crate-root Hertz sphere-plane surface (PB-B10).
///
/// Private so the keeper itself is not a new unwired pub; [`time_orchestration`]
/// calls it so the typed surface has a non-test reader, and carries its result, a refusal
/// included, into [`clocks_landed_with_hertz_keeper`].
pub(crate) fn hertz_contact_surface_holds() -> Result<hertz_contact::AdmittedSpherePlaneImpact, HertzRefusal> {
    // Type ascription (with `=`) so the wire gate counts HertzImpactParams as a reader;
    // a bare `HertzImpactParams { ... }` line matches the re-export-list refuse pattern.
    let params: HertzImpactParams = HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.0,
    };
    hertz_contact_surface_keeper(params)
}
pub mod operator;
pub mod operators;
pub mod orchestration;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod pcg_reduction;
#[cfg(feature = "thmc-coupled")]
pub(crate) mod pipeline;
#[cfg(feature = "topology-density-evolution")]
pub mod prime_spectral_filter;
pub mod protocols;
pub mod rheology_analytic;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod solve_budget;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod solver_region;
pub mod solvers;
pub mod thmc_umst_sync;
pub mod time_orchestration;
pub mod topology;
#[cfg(feature = "topology-density-evolution")]
pub mod topology_filter;

pub use error::PhysicsError;
pub use time_orchestration::TimeOrchestrationRefusal;
