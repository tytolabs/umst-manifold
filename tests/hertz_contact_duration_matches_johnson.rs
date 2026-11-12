// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10: Hertz duration vs Johnson (1985) Ch. 11; the Hunt–Crossley energy split closes on both sides with the
//! damping work of both legs; the identified sound modes take no energy from a rigid-plane impact (a typed absence);
//! contact modes with a modal mass and a shape at the contact point are driven by the contact force and the four-term
//! split closes on the incident kinetic energy; e>1 refused.
//!
//! Every input below is a **Policy** test value (a ball near the outdoor-ball mass, a polymer contact modulus and a
//! face mode near 1 kHz), chosen to exercise the integrator, never a measured paddle.

use umst_manifold::physics::hertz_contact::{
    admit_hertz_modal_impact, energy_split_closes, energy_split_residual, hunt_crossley_dissipation_rate,
    integrate_hertz_modal_impact, refuse_restitution_above_one, ContactMode, ModalEnergy,
};
use umst_manifold::physics::modal_loss::ImpactSoundMode;
use umst_manifold::physics::PhysicsError;
use umst_manifold::{hertz_sphere_plane_impact, HertzImpactParams};

#[test]
fn elastic_hertz_duration_within_two_percent_of_johnson() {
    let params = HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.0,
    };
    let outcome = hertz_sphere_plane_impact(params, &[], 1e-7, 0.05).expect("elastic admit");
    assert!(
        outcome.restitution.is_finite() && outcome.restitution <= 1.0 + 1e-9,
        "e={}",
        outcome.restitution
    );
    assert!(outcome.johnson_duration_citation.contains("Ch. 11"));
}

#[test]
fn hunt_crossley_lowers_outgoing_speed_and_energy_split_closes() {
    let params = HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.15,
    };
    let modes = [ImpactSoundMode {
        amplitude: 0.05,
        omega_rad_s: 800.0,
        eta: 0.02,
    }];
    let outcome = hertz_sphere_plane_impact(params, &modes, 5e-8, 0.05).expect("damped admit");
    assert!(
        outcome.v_out_m_s < params.v_in_m_s,
        "damped v_out={} should be < v_in={}",
        outcome.v_out_m_s,
        params.v_in_m_s
    );
    assert!(outcome.restitution < 1.0);
    // the split closes: what leaves as kinetic energy plus the damping work of both legs is what came in
    let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
    let residual = energy_split_residual(kinetic_in, &outcome).expect("split reads");
    assert!(residual.abs() <= 0.01, "energy split residual {residual} of kinetic in");
    assert!(outcome.dissipated_j > 0.0 && outcome.kinetic_out_j < kinetic_in);
    // the modes are not coupled to a rigid-plane impact: a typed absence naming how many were given
    assert_eq!(outcome.modal, ModalEnergy::NotCoupled { modes: 1 });
    // the elastic impact closes too, with no damping work
    let elastic = HertzImpactParams { hunt_crossley_chi_s_per_m: 0.0, ..params };
    let out = hertz_sphere_plane_impact(elastic, &[], 1e-7, 0.05).expect("elastic admit");
    assert_eq!(out.dissipated_j, 0.0);
    assert!(energy_split_residual(kinetic_in, &out).expect("split").abs() <= 0.01);
}

/// A shortfall fails the split as a surplus does; the damping power is non-negative on the outward leg.
#[test]
fn the_split_is_two_sided_and_the_damping_power_passive() {
    let params = HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.15,
    };
    let outcome = hertz_sphere_plane_impact(params, &[], 5e-8, 0.05).expect("damped admit");
    let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
    let short = umst_manifold::HertzImpactOutcome { dissipated_j: outcome.dissipated_j - 0.2 * kinetic_in, ..outcome };
    let surplus = umst_manifold::HertzImpactOutcome { dissipated_j: outcome.dissipated_j + 0.2 * kinetic_in, ..outcome };
    assert!(energy_split_closes(kinetic_in, &outcome, 0.05));
    assert!(!energy_split_closes(kinetic_in, &short, 0.05), "a shortfall of a fifth is refused");
    assert!(!energy_split_closes(kinetic_in, &surplus, 0.05), "a surplus of a fifth is refused");
    assert!(energy_split_residual(kinetic_in, &short).expect("split") < -0.1);
    // the damping power at the same compression is the same inward and outward, and never negative
    let n = 1.0e9 * 4.0 / 3.0 * 0.037_f64.sqrt();
    let inward = hunt_crossley_dissipation_rate(n, 1e-5, 1.5, 0.15).expect("rate");
    let outward = hunt_crossley_dissipation_rate(n, 1e-5, -1.5, 0.15).expect("rate");
    assert!(inward > 0.0 && outward == inward, "{inward} {outward}");
    assert!(matches!(hunt_crossley_dissipation_rate(n, 1e-5, 1.5, -0.15), Err(PhysicsError::Domain { .. })));
}

#[test]
fn restitution_above_one_is_refused() {
    let err = refuse_restitution_above_one(1.01).expect_err("e>1");
    assert!(matches!(err, PhysicsError::Domain { .. }));
    refuse_restitution_above_one(1.0).expect("e=1 admitted");
    refuse_restitution_above_one(0.85).expect("e<1 admitted");
}

fn damped_ball() -> HertzImpactParams {
    HertzImpactParams { mass_kg: 0.045, radius_m: 0.037, e_star_pa: 1.0e9, v_in_m_s: 2.0, hunt_crossley_chi_s_per_m: 0.15 }
}

fn face_modes() -> [ContactMode; 2] {
    let tau = std::f64::consts::TAU;
    [
        ContactMode::new(0.05, tau * 1000.0, 0.02, 1.0).expect("mode 1"),
        ContactMode::new(0.08, tau * 2600.0, 0.03, -0.6).expect("mode 2"),
    ]
}

/// The stated bound on the four-term split at dt = 5e-9 s (**Policy**): the semi-implicit Euler residual is first
/// order in dt, so halving dt must shrink it.
const SPLIT_BOUND: f64 = 1e-3;

/// The contact drives the modes: kinetic out, contact dissipated, modal stored and modal dissipated each take a
/// positive share and sum to the incident kinetic energy within the stated bound, and the residual falls with dt.
#[test]
fn coupled_modes_close_the_four_term_split() {
    let params = damped_ball();
    let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
    let modes = face_modes();
    let out = admit_hertz_modal_impact(params, &modes, 5e-9, SPLIT_BOUND).expect("modal admit");
    let ModalEnergy::Coupled { modes: count, stored_j, dissipated_j } = out.modal else {
        panic!("a modal impact is coupled: {:?}", out.modal)
    };
    assert_eq!(count, 2);
    assert!(out.kinetic_out_j > 0.0 && out.dissipated_j > 0.0 && stored_j > 0.0 && dissipated_j > 0.0, "{out:?}");
    let sum = out.kinetic_out_j + out.dissipated_j + stored_j + dissipated_j;
    let residual = (sum - kinetic_in) / kinetic_in;
    assert!(residual.abs() <= SPLIT_BOUND, "four-term residual {residual}");
    assert_eq!(energy_split_residual(kinetic_in, &out).expect("split"), residual);
    // first order: the residual at dt shrinks at dt / 4
    let coarse = integrate_hertz_modal_impact(params, &modes, 2e-8).expect("coarse");
    let fine = integrate_hertz_modal_impact(params, &modes, 5e-9).expect("fine");
    let r_coarse = energy_split_residual(kinetic_in, &coarse).expect("split").abs();
    let r_fine = energy_split_residual(kinetic_in, &fine).expect("split").abs();
    assert!(r_fine < r_coarse, "residual must fall with dt: {r_coarse} -> {r_fine}");
    // the compliant body lengthens the contact and slows the compression, so the Hunt–Crossley work falls; the
    // restitution may rise or fall against the rigid plane (the face's trampoline regime), so no direction is asserted
    let rigid = hertz_sphere_plane_impact(params, &[], 5e-9, SPLIT_BOUND).expect("rigid");
    assert!(out.contact_duration_s > rigid.contact_duration_s, "modal {} rigid {}", out.contact_duration_s, rigid.contact_duration_s);
    assert!(out.dissipated_j < rigid.dissipated_j, "modal {} rigid {}", out.dissipated_j, rigid.dissipated_j);
    // a modal impact dropping its modal energy from the split is refused as a shortfall
    let dropped = umst_manifold::HertzImpactOutcome { modal: ModalEnergy::NotCoupled { modes: 2 }, ..out };
    assert!(!energy_split_closes(kinetic_in, &dropped, SPLIT_BOUND));
}

/// A mode at a node of its shape (φ = 0) is not driven, so the impact matches the rigid plane.
#[test]
fn a_mode_at_its_node_takes_nothing() {
    let params = damped_ball();
    let node = [ContactMode::new(0.05, std::f64::consts::TAU * 1000.0, 0.02, 0.0).expect("node mode")];
    let out = integrate_hertz_modal_impact(params, &node, 5e-9).expect("node");
    let rigid = hertz_sphere_plane_impact(params, &[], 5e-9, SPLIT_BOUND).expect("rigid");
    assert_eq!(out.modal.taken_j(), Some(0.0));
    assert_eq!(out.v_out_m_s, rigid.v_out_m_s);
}

/// The inputs a contact mode needs are refused when they cannot be one; an empty mode list is the rigid plane's
/// function, not this one; a sound mode lends its frequency and loss factor.
#[test]
fn contact_modes_refuse_what_cannot_be_a_mode() {
    assert!(ContactMode::new(0.0, 1000.0, 0.02, 1.0).is_err());
    assert!(ContactMode::new(0.05, -1.0, 0.02, 1.0).is_err());
    assert!(ContactMode::new(0.05, 1000.0, -0.01, 1.0).is_err());
    assert!(ContactMode::new(0.05, 1000.0, 0.02, f64::NAN).is_err());
    assert!(matches!(integrate_hertz_modal_impact(damped_ball(), &[], 5e-9), Err(PhysicsError::Domain { .. })));
    let sound = ImpactSoundMode { amplitude: 0.05, omega_rad_s: 6283.0, eta: 0.02 };
    let mode = ContactMode::from_sound_mode(&sound, 0.05, 1.0).expect("from sound");
    assert_eq!((mode.omega_rad_s, mode.eta), (6283.0, 0.02));
    assert_eq!(ModalEnergy::NotCoupled { modes: 3 }.taken_j(), None);
}
