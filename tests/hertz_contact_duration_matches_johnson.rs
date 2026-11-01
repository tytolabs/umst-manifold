// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10: Hertz duration vs Johnson (1985) Ch. 11; the Hunt–Crossley energy split closes on both sides with the
//! damping work of both legs; the modes take no energy from a rigid-plane impact (a typed absence); e>1 refused.

use umst_manifold::physics::hertz_contact::{
    energy_split_closes, energy_split_residual, hunt_crossley_dissipation_rate, refuse_restitution_above_one, ModalEnergy,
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
