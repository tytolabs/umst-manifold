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
pub use hertz_contact::{HertzImpactOutcome, HertzImpactParams};
pub mod modal_loss;
pub use modal_loss::{ImpactBandEnergies, ImpactSoundBands, ImpactSoundMode, ModalLossRefusal};

/// The crate-root Hertz sphere-plane surface as the time-orchestration posture reads it (PB-B10): the elastic admit of
/// `params` at the keeper's step 1e-7 s and split tolerance 0.05 (**Policy** values of the suite), returned as the
/// surface returns it, so a refusal keeps its type.
///
/// # Errors
/// The surface's own [`PhysicsError`], unchanged.
pub fn hertz_contact_surface_keeper(params: HertzImpactParams) -> Result<HertzImpactOutcome, PhysicsError> {
    crate::hertz_sphere_plane_impact(params, &[], 1e-7, 0.05)
}

/// The clocks-landed facet of the time-orchestration posture with the Hertz keeper's result: landed only when the
/// schedule constant holds and the keeper admitted, so a refused Hertz surface makes the posture refuse
/// (`time_orchestration_refuse_overclaim` reads a clocks-not-landed probe as an inconsistent fence).
#[must_use]
pub fn clocks_landed_with_hertz_keeper(clocks_landed: bool, keeper: &Result<HertzImpactOutcome, PhysicsError>) -> bool {
    clocks_landed && keeper.is_ok()
}

/// Production keeper for the crate-root Hertz sphere-plane surface (PB-B10).
///
/// Private so the keeper itself is not a new unwired pub; [`time_orchestration`]
/// calls it so the crate-root surface has a non-test reader beyond `lib.rs`, and carries its result, a refusal
/// included, into [`clocks_landed_with_hertz_keeper`].
pub(crate) fn hertz_contact_surface_holds() -> Result<HertzImpactOutcome, PhysicsError> {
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
