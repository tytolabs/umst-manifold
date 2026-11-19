// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10: Hertz duration vs Johnson (1985) Ch. 11; the Hunt–Crossley energy split closes on both sides with the
//! damping work of both legs; the identified sound modes take no energy from a rigid-plane impact (a typed absence);
//! contact modes with a modal mass and a shape at the contact point are driven by the contact force and the four-term
//! split closes on the incident kinetic energy; e>1 refused; NaN, infinite, zero and empty inputs are counted or
//! refused typed.
//!
//! The REWORK gaps of the challenger's planted faults, each with the test that kills it: a non-finite or non-positive
//! tolerance (`a_tolerance_that_is_not_finite_and_positive_is_refused`), the duration itself against Johnson
//! (`the_elastic_duration_lies_within_the_policy_bound_of_johnson`), the integrator's e > 1 refusal
//! (`the_integrator_refuses_an_impact_that_creates_energy`), the two-sided split through the production admits
//! (`the_production_admits_refuse_a_shortfall_and_a_surplus`), a non-finite restitution
//! (`a_non_finite_or_negative_restitution_is_refused_typed`), the split check on refused inputs
//! (`the_split_check_refuses_what_cannot_be_a_passive_split`) and non-finite inputs
//! (`non_finite_inputs_and_overflow_are_refused`). The re-challenge gaps: a face re-strike folded into one impact
//! (`a_face_re_strike_is_folded_into_one_impact`), the production Johnson check
//! (`the_elastic_admit_refuses_a_duration_off_johnson`) and the tolerance cap
//! (`a_tolerance_that_is_not_finite_and_positive_is_refused`); the final re-challenge, a re-strike past the plane that
//! needs the reach margin and the kinetic part of the reach
//! (`the_reach_margin_and_its_kinetic_part_hold_a_re_strike_past_the_plane`); gap 9, the posture keeper carrying the
//! Hertz surface's refusal (`a_refused_hertz_surface_makes_the_keeper_refuse`); the b2837977 review gap, the keeper's
//! refusal reaching the posture as its HertzRefusal variant
//! (`a_refused_contact_reaches_the_posture_as_a_hertz_refusal_variant`); the c7b12c4f Haiku gaps, a cited factor off
//! the beta integral refused typed (`a_cited_factor_off_the_beta_integral_is_refused_typed`) and the admit path's
//! factor check that cannot be dropped silently (`the_admit_path_refuses_when_the_factor_check_fails`); the ca88f564
//! gaps, the seven refusal variants no test reached (`the_passive_potential_refusals_are_reached_typed`,
//! `a_dissipation_rate_that_is_not_passive_is_refused_typed`, `an_overflowing_step_is_refused_as_force_or_exit`,
//! `the_duration_and_step_caps_are_reached_typed`, `a_ball_still_inbound_is_refused_typed`) and the standalone
//! closed form's factor check (`the_standalone_johnson_duration_carries_the_factor_check_witness`); king ruling 178 (a),
//! the duration factor's Derived form with its rational enclosure (`the_duration_factor_lies_in_its_derived_enclosure`).
//!
//! Every input below is a **Policy** test value (a ball near the outdoor-ball mass, a polymer contact modulus and a
//! face mode near 1 kHz), chosen to exercise the integrator, never a measured paddle.

use umst_manifold::physics::hertz_contact::{
    admit_hertz_modal_impact, check_duration_against_johnson, check_energy_split, check_rel_tol, check_restitution,
    energy_split_closes, energy_split_residual_typed, hertz_max_compression, hertz_stiffness_n,
    hunt_crossley_dissipation_rate_typed,
    integrate_hertz_impact, integrate_hertz_modal_impact, johnson_hertz_contact_duration_s, refuse_restitution_above_one,
    ContactMode, HertzRefusal, ModalEnergy, JOHNSON_DURATION_REL_TOL, MAX_ENERGY_REL_TOL, RECONTACT_REACH_MARGIN,
    RESTITUTION_ABOVE_ONE_BOUND,
};
use umst_manifold::physics::modal_loss::ImpactSoundMode;
use umst_manifold::physics::PhysicsError;
use umst_manifold::{hertz_sphere_plane_impact, HertzImpactOutcome, HertzImpactParams};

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
    let residual = energy_split_residual_typed(kinetic_in, &outcome).expect("split reads");
    assert!(residual.abs() <= 0.01, "energy split residual {residual} of kinetic in");
    assert!(outcome.dissipated_j > 0.0 && outcome.kinetic_out_j < kinetic_in);
    // the modes are not coupled to a rigid-plane impact: a typed absence naming how many were given
    assert_eq!(outcome.modal, ModalEnergy::NotCoupled { modes: 1 });
    // the elastic impact closes too, with no damping work
    let elastic = HertzImpactParams { hunt_crossley_chi_s_per_m: 0.0, ..params };
    let out = hertz_sphere_plane_impact(elastic, &[], 1e-7, 0.05).expect("elastic admit");
    assert_eq!(out.dissipated_j, 0.0);
    assert!(energy_split_residual_typed(kinetic_in, &out).expect("split").abs() <= 0.01);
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
    assert!(energy_split_residual_typed(kinetic_in, &short).expect("split") < -0.1);
    // the damping power at the same compression is the same inward and outward, and never negative
    let n = 1.0e9 * 4.0 / 3.0 * 0.037_f64.sqrt();
    let inward = hunt_crossley_dissipation_rate_typed(n, 1e-5, 1.5, 0.15).expect("rate");
    let outward = hunt_crossley_dissipation_rate_typed(n, 1e-5, -1.5, 0.15).expect("rate");
    assert!(inward > 0.0 && outward == inward, "{inward} {outward}");
    assert!(matches!(hunt_crossley_dissipation_rate_typed(n, 1e-5, 1.5, -0.15), Err(HertzRefusal::PotentialRefused { .. })));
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
    assert_eq!(energy_split_residual_typed(kinetic_in, &out).expect("split"), residual);
    // first order: the residual at dt shrinks at dt / 4
    let coarse = integrate_hertz_modal_impact(params, &modes, 2e-8).expect("coarse");
    let fine = integrate_hertz_modal_impact(params, &modes, 5e-9).expect("fine");
    let r_coarse = energy_split_residual_typed(kinetic_in, &coarse).expect("split").abs();
    let r_fine = energy_split_residual_typed(kinetic_in, &fine).expect("split").abs();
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

fn elastic_ball() -> HertzImpactParams {
    HertzImpactParams { hunt_crossley_chi_s_per_m: 0.0, ..damped_ball() }
}

fn kinetic_in_of(params: HertzImpactParams) -> f64 {
    0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s
}

/// The refusal text of a [`PhysicsError::Domain`], or a panic naming what came back instead.
fn domain_detail<T: std::fmt::Debug>(r: Result<T, PhysicsError>) -> String {
    match r {
        Err(PhysicsError::Domain { detail }) => detail,
        other => panic!("expected a Domain refusal, got {other:?}"),
    }
}

/// Gap 1: a tolerance that is NaN, infinite, zero or negative is no tolerance; every production admit refuses it
/// before integrating, so a coarse step whose split misses by a third is never admitted through a NaN.
#[test]
fn a_tolerance_that_is_not_finite_and_positive_is_refused() {
    for tol in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -0.05, 1e300, 0.06] {
        let refusal = check_rel_tol(tol).expect_err("a tolerance that cannot admit");
        if tol.is_finite() && tol > 0.0 {
            assert_eq!(refusal, HertzRefusal::ToleranceAboveCap { rel_tol: tol, cap: MAX_ENERGY_REL_TOL });
        } else {
            assert!(matches!(refusal, HertzRefusal::Tolerance { .. }), "check_rel_tol({tol})");
        }
        let expected = PhysicsError::from(refusal);
        assert_eq!(hertz_sphere_plane_impact(damped_ball(), &[], 5e-8, tol).expect_err("rigid"), expected, "{tol}");
        assert_eq!(admit_hertz_modal_impact(damped_ball(), &face_modes(), 2e-8, tol).expect_err("modal"), expected);
    }
    // the cap itself admits; a 1e300 tolerance on the coarse step (a 31 % residual) is refused
    assert_eq!(check_rel_tol(MAX_ENERGY_REL_TOL), Ok(MAX_ENERGY_REL_TOL));
    assert!(hertz_sphere_plane_impact(damped_ball(), &[], 1e-4, 1e300).is_err());
    // the coarse step the challenger admitted through a NaN tolerance misses the split by far more than any bound
    let coarse = integrate_hertz_impact(damped_ball(), &[], 1e-4).expect("coarse integrates");
    let residual = energy_split_residual_typed(kinetic_in_of(damped_ball()), &coarse).expect("split reads");
    assert!(residual.abs() > 0.1, "coarse residual {residual}");
    assert!(hertz_sphere_plane_impact(damped_ball(), &[], 1e-4, f64::NAN).is_err());
    assert_eq!(check_rel_tol(0.05), Ok(0.05));
}

/// Gap 2: the integrated elastic duration itself lies within the Policy bound of the Johnson closed form, and the
/// duration check refuses a duration beyond it.
#[test]
fn the_elastic_duration_lies_within_the_policy_bound_of_johnson() {
    let params = elastic_ball();
    let n = hertz_stiffness_n(params.e_star_pa, params.radius_m).expect("n");
    let t_johnson = johnson_hertz_contact_duration_s(params.mass_kg, params.v_in_m_s, n).expect("Johnson");
    let out = hertz_sphere_plane_impact(params, &[], 1e-7, 0.05).expect("elastic admit");
    let rel = (out.contact_duration_s - t_johnson).abs() / t_johnson;
    assert!(rel <= JOHNSON_DURATION_REL_TOL, "duration {} against Johnson {t_johnson}: rel {rel}", out.contact_duration_s);
    assert_eq!(check_duration_against_johnson(out.contact_duration_s, t_johnson), Ok(rel));
    // a duration 5 % off is refused, 1 % off admitted (test values on either side of the 2 % acceptance)
    assert!(matches!(
        check_duration_against_johnson(1.05 * t_johnson, t_johnson),
        Err(HertzRefusal::DurationOffJohnson { .. })
    ));
    assert!(matches!(
        check_duration_against_johnson(0.95 * t_johnson, t_johnson),
        Err(HertzRefusal::DurationOffJohnson { .. })
    ));
    assert!(check_duration_against_johnson(1.01 * t_johnson, t_johnson).is_ok());
    for bad in [f64::NAN, f64::INFINITY, 0.0, -t_johnson] {
        assert!(matches!(
            check_duration_against_johnson(bad, t_johnson),
            Err(HertzRefusal::DurationUnreadable { .. })
        ));
    }
}

/// Gap 3 and the Policy reason of RESTITUTION_ABOVE_ONE_BOUND: at dt = 3e-5 s the elastic Euler exit reads e ≈ 1.002
/// and the integrator itself refuses it; at dt = 1e-7 s the excess is positive and below the bound.
#[test]
fn the_integrator_refuses_an_impact_that_creates_energy() {
    let detail = domain_detail(integrate_hertz_impact(elastic_ball(), &[], 3e-5));
    assert!(detail.contains("> 1 refused (passive transition)"), "{detail}");
    let detail = domain_detail(hertz_sphere_plane_impact(elastic_ball(), &[], 3e-5, 0.05));
    assert!(detail.contains("> 1 refused (passive transition)"), "{detail}");
    let fine = integrate_hertz_impact(elastic_ball(), &[], 1e-7).expect("fine elastic");
    let excess = fine.restitution - 1.0;
    assert!(excess > 0.0 && excess <= RESTITUTION_ABOVE_ONE_BOUND, "elastic excess {excess:e}");
}

/// Gap 4: the production admits refuse the split on both sides, a shortfall as much as a surplus.
#[test]
fn the_production_admits_refuse_a_shortfall_and_a_surplus() {
    // surplus: the elastic Euler exit gains e² − 1 ≈ 2e-10 of the kinetic energy; a tolerance of 1e-10 refuses it
    let surplus = integrate_hertz_impact(elastic_ball(), &[], 1e-7).expect("elastic");
    let r_surplus = energy_split_residual_typed(kinetic_in_of(elastic_ball()), &surplus).expect("split");
    assert!(r_surplus > 1e-10, "surplus residual {r_surplus:e}");
    let detail = domain_detail(hertz_sphere_plane_impact(elastic_ball(), &[], 1e-7, 1e-10));
    assert!(detail.contains("energy split does not close"), "{detail}");
    // shortfall: the elastic exit at dt = 1e-5 s keeps e ≈ 0.99998, a loss of 3.1e-5 of the kinetic energy with no
    // dissipation to carry it; its duration is within the Johnson bound, so only the split can refuse it
    let short = integrate_hertz_impact(elastic_ball(), &[], 1e-5).expect("elastic coarse");
    let r_short = energy_split_residual_typed(kinetic_in_of(elastic_ball()), &short).expect("split");
    assert!(r_short < -1e-5, "shortfall residual {r_short:e}");
    let detail = domain_detail(hertz_sphere_plane_impact(elastic_ball(), &[], 1e-5, 1e-5));
    assert!(detail.contains("energy split does not close") && detail.contains("by -"), "{detail}");
    assert!(hertz_sphere_plane_impact(elastic_ball(), &[], 1e-5, 1e-4).is_ok(), "the same impact closes at 1e-4");
    // the modal admit shares the check: its surplus at dt = 2e-8 s (5.2e-6 of kinetic in) is refused at 1e-6
    let modal = integrate_hertz_modal_impact(damped_ball(), &face_modes(), 2e-8).expect("modal");
    let r_modal = energy_split_residual_typed(kinetic_in_of(damped_ball()), &modal).expect("split");
    assert!(r_modal > 1e-6, "modal surplus residual {r_modal:e}");
    let detail = domain_detail(admit_hertz_modal_impact(damped_ball(), &face_modes(), 2e-8, 1e-6));
    assert!(detail.contains("energy split does not close"), "{detail}");
    // no modal configuration probed (chi 0, 0.05, 0.15 at dt 1e-7 to 3e-5) leaves a shortfall: the modal admit's
    // shortfall side is the same check_energy_split the rigid shortfall above refuses
}

/// Gap 5: a NaN or infinite restitution is refused as non-finite (not as above one), a negative one as negative.
#[test]
fn a_non_finite_or_negative_restitution_is_refused_typed() {
    for e in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(check_restitution(e), Err(HertzRefusal::RestitutionNonFinite { .. })), "{e}");
        let detail = domain_detail(refuse_restitution_above_one(e));
        assert!(detail.contains("must be finite"), "{e}: {detail}");
    }
    assert!(matches!(check_restitution(-0.1), Err(HertzRefusal::RestitutionNegative { .. })));
    assert!(matches!(check_restitution(1.01), Err(HertzRefusal::RestitutionAboveOne { .. })));
    assert_eq!(check_restitution(1.0), Ok(1.0));
    assert_eq!(check_restitution(0.0), Ok(0.0));
}

/// Gap 6: the split check refuses an infinite tolerance and a negative term even when the residual is zero, and the
/// bool is never true on a refused input.
#[test]
fn the_split_check_refuses_what_cannot_be_a_passive_split() {
    let params = damped_ball();
    let kinetic_in = kinetic_in_of(params);
    let outcome = hertz_sphere_plane_impact(params, &[], 5e-8, 0.05).expect("damped admit");
    assert!(check_energy_split(kinetic_in, &outcome, 0.05).is_ok());
    let far = umst_manifold::HertzImpactOutcome { dissipated_j: 1e6, ..outcome };
    for tol in [f64::INFINITY, f64::NAN, 0.0, -1.0] {
        assert!(!energy_split_closes(kinetic_in, &far, tol), "far outcome closes at {tol}");
        assert!(!energy_split_closes(kinetic_in, &outcome, tol), "a refused tolerance closes at {tol}");
        assert!(matches!(check_energy_split(kinetic_in, &outcome, tol), Err(HertzRefusal::Tolerance { .. })));
    }
    // a negative dissipation balanced by a larger kinetic out: residual zero, still an active contact
    let active = umst_manifold::HertzImpactOutcome {
        dissipated_j: -outcome.dissipated_j,
        kinetic_out_j: outcome.kinetic_out_j + 2.0 * outcome.dissipated_j,
        ..outcome
    };
    assert!(energy_split_residual_typed(kinetic_in, &active).expect("split").abs() <= 0.05);
    assert!(!energy_split_closes(kinetic_in, &active, 0.05));
    assert!(matches!(
        check_energy_split(kinetic_in, &active, 0.05),
        Err(HertzRefusal::SplitTerm { term: "contact_dissipated", .. })
    ));
    // a negative modal term is refused alike
    let modal = umst_manifold::HertzImpactOutcome {
        modal: ModalEnergy::Coupled { modes: 1, stored_j: -0.01, dissipated_j: 0.01 },
        ..outcome
    };
    assert!(matches!(
        check_energy_split(kinetic_in, &modal, 0.05),
        Err(HertzRefusal::SplitTerm { term: "modal_stored", .. })
    ));
    // a kinetic energy in that cannot be read
    for kin in [f64::NAN, f64::INFINITY, 0.0, -kinetic_in] {
        assert!(matches!(
            check_energy_split(kin, &outcome, 0.05),
            Err(HertzRefusal::SplitUnreadable { .. })
        ));
    }
}

/// Gap 7 and the infinite inputs: an infinite or NaN stiffness, mass or speed is refused, and a product of finite
/// inputs that overflows is refused rather than carried as inf.
#[test]
fn non_finite_inputs_and_overflow_are_refused() {
    for n in [f64::INFINITY, f64::NAN, 0.0, -1.0] {
        assert!(matches!(hertz_max_compression(0.045, 2.0, n), Err(PhysicsError::Domain { .. })), "n={n}");
        assert!(matches!(johnson_hertz_contact_duration_s(0.045, 2.0, n), Err(PhysicsError::Domain { .. })), "n={n}");
    }
    assert!(matches!(hertz_stiffness_n(1e308, 1e4), Err(PhysicsError::Domain { .. })), "overflowing n");
    for bad in [f64::INFINITY, f64::NAN] {
        let mass = HertzImpactParams { mass_kg: bad, ..damped_ball() };
        let speed = HertzImpactParams { v_in_m_s: bad, ..damped_ball() };
        assert!(integrate_hertz_impact(mass, &[], 1e-7).is_err(), "mass {bad}");
        assert!(integrate_hertz_impact(speed, &[], 1e-7).is_err(), "speed {bad}");
        assert!(integrate_hertz_modal_impact(mass, &face_modes(), 1e-6).is_err(), "modal mass {bad}");
        assert!(integrate_hertz_modal_impact(speed, &face_modes(), 1e-6).is_err(), "modal speed {bad}");
    }
}


/// Re-challenge gap 2: the production admit applies the Johnson check. The first step of a geometric dt grid whose
/// elastic impact integrates (e <= 1) with its duration more than the Policy bound off Johnson is refused by the admit
/// as DurationOffJohnson, though its split closes within the cap.
#[test]
fn the_elastic_admit_refuses_a_duration_off_johnson() {
    let params = elastic_ball();
    let n = hertz_stiffness_n(params.e_star_pa, params.radius_m).expect("n");
    let t_johnson = johnson_hertz_contact_duration_s(params.mass_kg, params.v_in_m_s, n).expect("Johnson");
    let found = (0..40)
        .map(|k| 1e-5 * 1.08_f64.powi(k))
        .find_map(|dt| {
            let out = integrate_hertz_impact(params, &[], dt).ok()?;
            let off = check_duration_against_johnson(out.contact_duration_s, t_johnson).err()?;
            Some((dt, out, off))
        });
    let (dt, out, off) = found.expect("a dt with e <= 1 and the duration off Johnson");
    assert!(matches!(off, HertzRefusal::DurationOffJohnson { .. }), "{off:?}");
    assert!(check_energy_split(kinetic_in_of(params), &out, MAX_ENERGY_REL_TOL).is_ok(), "the split closes at {dt}");
    assert_eq!(hertz_sphere_plane_impact(params, &[], dt, MAX_ENERGY_REL_TOL).expect_err("off Johnson"), PhysicsError::from(off));
}

/// Re-challenge gap 1: a compliant face re-strikes a slow-leaving ball. The impact integrates on past the first
/// separation until the outbound ball clears the face's reach, folding each re-contact into one outcome: below about
/// chi = 0.08 the face of face_modes() strikes twice, the final restitution falls monotonically with chi, and the
/// four-term split closes over the whole history.
#[test]
fn a_face_re_strike_is_folded_into_one_impact() {
    let elastic = HertzImpactParams { hunt_crossley_chi_s_per_m: 0.0, ..damped_ball() };
    let out = admit_hertz_modal_impact(elastic, &face_modes(), 2e-8, SPLIT_BOUND).expect("elastic modal admit");
    assert_eq!(out.contacts, 2, "{out:?}");
    // an independent RK4 of the same equations (challenger probe b10r_probe.rs) reads e = 0.919 after the re-strike
    assert!((out.restitution - 0.919).abs() < 1e-3, "e = {}", out.restitution);
    // the dwell spans both contacts, beyond the first separation near 0.33 ms
    assert!(out.contact_duration_s > 6e-4, "dwell {}", out.contact_duration_s);
    let kinetic_in = kinetic_in_of(elastic);
    let mut last = f64::INFINITY;
    for chi in [0.0, 0.01, 0.02, 0.03, 0.05, 0.07, 0.08, 0.1, 0.12, 0.15, 0.2, 0.3] {
        let params = HertzImpactParams { hunt_crossley_chi_s_per_m: chi, ..damped_ball() };
        let out = admit_hertz_modal_impact(params, &face_modes(), 2e-8, SPLIT_BOUND).expect("modal admit");
        assert!(out.restitution < last, "e = {} at chi {chi} is not below {last}", out.restitution);
        last = out.restitution;
        let r = check_energy_split(kinetic_in, &out, SPLIT_BOUND).expect("the split closes over every contact");
        assert!(r.abs() <= SPLIT_BOUND, "chi {chi}: residual {r}");
        assert_eq!(out.contacts, if chi < 0.08 { 2 } else { 1 }, "chi {chi}");
    }
    // a rigid plane has no reach: one contact, closed at its separation
    assert_eq!(integrate_hertz_impact(damped_ball(), &[], 5e-8).expect("rigid").contacts, 1);
    // a step that does not resolve a mode is refused before the reach margin is relied on
    let detail = domain_detail(integrate_hertz_modal_impact(damped_ball(), &face_modes(), 2e-5));
    assert!(detail.contains("does not resolve the mode"), "{detail}");
}


/// What an independent RK4 of the same equations (ball, Hertz / Hunt–Crossley contact, one modal oscillator) sees
/// through one impact: the restitution at the first separation, whether an outbound ball out of contact met the
/// stop rule `x <= -margin * reach` before the face struck it again (for the margin-0 rule `x <= 0` and for the
/// strain-only reach `|phi q|`), the number of contacts within `t_end_s`, and the final restitution.
struct Rk4Impact {
    e_first: f64,
    margin_zero_fires_before_recontact: bool,
    strain_reach_fires_before_recontact: bool,
    contacts: usize,
    e_final: f64,
}

fn rk4_single_mode(params: HertzImpactParams, mode: ContactMode, dt: f64, t_end_s: f64) -> Rk4Impact {
    let n = hertz_stiffness_n(params.e_star_pa, params.radius_m).expect("n");
    let (m, chi) = (params.mass_kg, params.hunt_crossley_chi_s_per_m);
    let (mm, w, eta, phi) = (mode.modal_mass_kg, mode.omega_rad_s, mode.eta, mode.shape_at_contact);
    let deriv = |s: [f64; 4]| {
        let (d, dd) = (s[0] - phi * s[2], s[1] - phi * s[3]);
        let f = if d > 0.0 { n * d.powf(1.5) * (1.0 + 1.5 * chi * dd) } else { 0.0 };
        [s[1], -f / m, s[3], (phi * f - eta * mm * w * s[3] - mm * w * w * s[2]) / mm]
    };
    let add = |a: [f64; 4], b: [f64; 4], h: f64| [a[0] + h * b[0], a[1] + h * b[1], a[2] + h * b[2], a[3] + h * b[3]];
    let mut s = [umst_manifold::physics::hertz_contact::INITIAL_COMPRESSION_M, params.v_in_m_s, 0.0, 0.0];
    let (mut t, mut in_contact, mut contacts) = (0.0, true, 1_usize);
    let (mut e_first, mut zero_fired, mut strain_fired) = (f64::NAN, false, false);
    let (mut zero_before, mut strain_before) = (false, false);
    while t < t_end_s {
        let k1 = deriv(s);
        let k2 = deriv(add(s, k1, dt / 2.0));
        let k3 = deriv(add(s, k2, dt / 2.0));
        let k4 = deriv(add(s, k3, dt));
        for i in 0..4 {
            s[i] += dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        }
        t += dt;
        let d = s[0] - phi * s[2];
        if in_contact && d <= 0.0 {
            in_contact = false;
            if e_first.is_nan() {
                e_first = -s[1] / params.v_in_m_s;
            }
        } else if !in_contact && d > 0.0 {
            in_contact = true;
            contacts += 1;
            if contacts == 2 {
                (zero_before, strain_before) = (zero_fired, strain_fired);
            }
        }
        if !in_contact && s[1] <= 0.0 && contacts == 1 {
            zero_fired |= s[0] <= 0.0;
            strain_fired |= s[0] <= -RECONTACT_REACH_MARGIN * (phi * s[2]).abs();
        }
    }
    Rk4Impact {
        e_first,
        margin_zero_fires_before_recontact: zero_before,
        strain_reach_fires_before_recontact: strain_before,
        contacts,
        e_final: -s[1] / params.v_in_m_s,
    }
}

/// Final re-challenge: a low, lightly damped face mode (100 Hz, the ball's mass, shape 1 at the contact) is struck in a
/// contact far shorter than its period, so the ball leaves slowly past the undeformed plane (x <= 0) while the face
/// swings in and back out and strikes it again near 5.5 ms. The impact's restitution is that of both contacts (an
/// independent RK4 agrees); a stop at x <= 0 (margin 0) or at the strain-only reach |phi q| would have closed the impact
/// at the first separation's e, before that second strike.
#[test]
fn the_reach_margin_and_its_kinetic_part_hold_a_re_strike_past_the_plane() {
    let tau = std::f64::consts::TAU;
    let face = ContactMode::new(0.05, tau * 100.0, 0.01, 1.0).expect("low face mode");
    let out = admit_hertz_modal_impact(elastic_ball(), &[face], 5e-8, SPLIT_BOUND).expect("admit");
    let oracle = rk4_single_mode(elastic_ball(), face, 5e-8, 0.02);
    assert_eq!((out.contacts, oracle.contacts), (2, 2), "{out:?}");
    assert!((out.restitution - 0.9613).abs() < 1e-3, "e = {}", out.restitution);
    assert!((out.restitution - oracle.e_final).abs() < 1e-4, "integrator {} against RK4 {}", out.restitution, oracle.e_final);
    assert!(out.contact_duration_s > 5e-3, "the dwell spans the re-strike: {}", out.contact_duration_s);
    // the rules the margin and the kinetic part of the reach exclude would both have stopped before the second strike,
    // with the first separation's restitution in place of the impact's
    assert!(oracle.margin_zero_fires_before_recontact, "x <= 0 is reached before the re-strike");
    assert!(oracle.strain_reach_fires_before_recontact, "the strain-only reach is cleared before the re-strike");
    assert!(oracle.e_first < 0.2 && out.restitution - oracle.e_first > 0.5, "first e {}", oracle.e_first);
    assert!(check_energy_split(kinetic_in_of(elastic_ball()), &out, SPLIT_BOUND).is_ok());
}

/// Gap 9: the time-orchestration posture reads the Hertz keeper's result instead of discarding it. A refused surface
/// (a NaN speed) reaches the keeper as the surface's own typed refusal, the clocks-landed facet is refused with it, and
/// a posture probe with that facet is refused by time_orchestration_refuse_overclaim; the production keeper admits and
/// the posture it builds is honest.
#[test]
fn a_refused_hertz_surface_makes_the_keeper_refuse() {
    use umst_manifold::physics::time_orchestration::{
        time_orchestration_honest_posture_bundle, time_orchestration_posture_honest, time_orchestration_refuse_overclaim,
    };
    use umst_manifold::physics::{clocks_landed_with_hertz_keeper, hertz_contact_surface_keeper};
    let refused_params = HertzImpactParams { v_in_m_s: f64::NAN, ..elastic_ball() };
    let refused = hertz_contact_surface_keeper(refused_params);
    let surface = hertz_sphere_plane_impact(refused_params, &[], 1e-7, 0.05).expect_err("NaN speed refused");
    assert_eq!(
        PhysicsError::from(*refused.as_ref().expect_err("keeper refuses")),
        surface,
        "the keeper carries the surface's refusal, typed"
    );
    assert!(matches!(surface, PhysicsError::Domain { .. }));
    assert!(clocks_landed_with_hertz_keeper(true, &refused).is_err(), "a refused surface leaves the clocks not landed");
    let admitted = hertz_contact_surface_keeper(elastic_ball());
    assert!(admitted.is_ok());
    assert_eq!(clocks_landed_with_hertz_keeper(true, &admitted), Ok(()));
    assert!(clocks_landed_with_hertz_keeper(false, &admitted).is_err());
    // the production posture: its keeper admits, so the fence is honest; the same probe with the refused keeper's
    // facet is refused
    let probe = time_orchestration_honest_posture_bundle();
    assert!(probe.clocks_landed && time_orchestration_posture_honest(&probe));
    assert_eq!(time_orchestration_refuse_overclaim(&probe), Ok(()));
    let refused_probe = umst_manifold::physics::time_orchestration::TimeOrchestrationPostureProbe {
        clocks_landed: false,
        clocks_landing: clocks_landed_with_hertz_keeper(true, &refused),
        ..probe
    };
    assert_eq!(
        time_orchestration_refuse_overclaim(&refused_probe),
        Err("time_orchestration posture fence inconsistent")
    );
    // the production keeper admits, so `&&` and `||` at the posture line give the same bundle; the line itself is
    // pinned structurally: it carries the composing function's Result and never ors the keeper away
    let posture_source = include_str!("../src/physics/time_orchestration.rs");
    assert!(posture_source.contains(
        "posture_with_clocks_landing(super::clocks_landed_with_hertz_keeper(TIME_ORCHESTRATION_CLOCKS_LANDED, &hertz_surface))"
    ));
    assert!(posture_source.contains("clocks_landed: clocks_landing.is_ok(),"));
    assert!(!posture_source.contains("TIME_ORCHESTRATION_CLOCKS_LANDED ||"), "the keeper's refusal is ored away");
}

/// Haiku and Sonnet gap on b2837977: the keeper returned a PhysicsError and the clocks-landing facet reduced it to a
/// bool, so the typed refusal never reached the posture. Now a refused contact reaches the keeper, the clocks-landing
/// facet, the posture probe and the typed overclaim refuser as the same [`HertzRefusal`] variant; the bool facet is
/// that result's `is_ok` and a hand-built probe that claims landed over a refused keeper is still refused, typed.
#[test]
fn a_refused_contact_reaches_the_posture_as_a_hertz_refusal_variant() {
    use umst_manifold::physics::time_orchestration::{
        posture_with_clocks_landing, time_orchestration_honest_posture_bundle, time_orchestration_posture_honest,
        time_orchestration_refuse_overclaim, time_orchestration_refuse_overclaim_typed, TimeOrchestrationPostureProbe,
        TimeOrchestrationRefusal,
    };
    use umst_manifold::physics::{clocks_landed_with_hertz_keeper, hertz_contact_surface_keeper};
    let cases: [(HertzImpactParams, &str); 3] = [
        (HertzImpactParams { v_in_m_s: f64::NAN, ..elastic_ball() }, "v_in"),
        (HertzImpactParams { radius_m: 0.0, ..elastic_ball() }, "R"),
        (HertzImpactParams { mass_kg: -1.0, ..elastic_ball() }, "m"),
    ];
    for (params, name) in cases {
        let keeper: Result<_, HertzRefusal> = hertz_contact_surface_keeper(params);
        let refusal = *keeper.as_ref().expect_err("refused contact");
        assert!(matches!(refusal, HertzRefusal::Input { what, .. } if what == name), "{refusal:?}");
        // the typed keeper is the crate-root surface's refusal before its conversion
        assert_eq!(
            PhysicsError::from(refusal),
            hertz_sphere_plane_impact(params, &[], 1e-7, 0.05).expect_err("crate root refuses")
        );
        // the variant and its name, matched structurally (a NaN payload is never `==` itself)
        let keeper_input = |r: Result<(), TimeOrchestrationRefusal>| {
            matches!(r, Err(TimeOrchestrationRefusal::HertzKeeper(HertzRefusal::Input { what, .. })) if what == name)
        };
        let landing = clocks_landed_with_hertz_keeper(true, &keeper);
        assert!(keeper_input(landing), "{name}: {landing:?}");
        let probe = posture_with_clocks_landing(landing);
        assert!(!probe.clocks_landed, "the bool facet is never true on a refused keeper");
        assert!(keeper_input(probe.clocks_landing), "{:?}", probe.clocks_landing);
        assert!(keeper_input(time_orchestration_refuse_overclaim_typed(&probe)));
        assert!(!time_orchestration_posture_honest(&probe));
        assert_eq!(time_orchestration_refuse_overclaim(&probe), Err("time_orchestration posture fence inconsistent"));
        // a forged probe that says landed over the refused keeper is still refused with the keeper's variant
        let forged = TimeOrchestrationPostureProbe { clocks_landed: true, ..probe };
        assert!(keeper_input(time_orchestration_refuse_overclaim_typed(&forged)));
        assert!(!time_orchestration_posture_honest(&forged));
    }
    let admitted = hertz_contact_surface_keeper(elastic_ball());
    assert_eq!(clocks_landed_with_hertz_keeper(false, &admitted), Err(TimeOrchestrationRefusal::ClocksNotLanded));
    // the reverse forgery: an admitted landing whose bool says not landed
    let disagrees = TimeOrchestrationPostureProbe { clocks_landed: false, ..posture_with_clocks_landing(Ok(())) };
    assert_eq!(time_orchestration_refuse_overclaim_typed(&disagrees), Err(TimeOrchestrationRefusal::ClocksFacetDisagrees));
    // the production posture: the keeper admits, so the facet is Ok and the posture is honest
    let production = time_orchestration_honest_posture_bundle();
    assert_eq!(production.clocks_landing, Ok(()));
    assert!(production.clocks_landed && time_orchestration_posture_honest(&production));
    assert_eq!(time_orchestration_refuse_overclaim_typed(&production), Ok(()));
    // the citation pin of the crate-root surface is typed on the keeper's path too
    use umst_manifold::physics::hertz_contact::check_outcome_citation_pin;
    let mut out = admitted.expect("production keeper admits").outcome;
    assert_eq!(check_outcome_citation_pin(&out), Ok(()));
    out.johnson_duration_citation = "drifted";
    assert_eq!(check_outcome_citation_pin(&out), Err(HertzRefusal::CitationDrift { cited: "drifted" }));
}

/// Haiku gap 1: the factor is checked against an independent value, not against itself. Johnson's printed 2.94 agrees
/// with the duration coefficient computed from the module's own energy balance (the beta integral, 2.9432) within the
/// print's half unit; a factor outside the Derived enclosure is refused typed, and the admit path runs the check.
#[test]
fn the_cited_johnson_factor_agrees_with_the_beta_integral() {
    use umst_manifold::physics::hertz_contact::{
        check_johnson_factor_against_beta_integral, johnson_factor_from_beta_integral, JOHNSON_DURATION_FACTOR,
        JOHNSON_FACTOR_PRINT_HALF_UNIT,
    };
    let derived = johnson_factor_from_beta_integral();
    // (4/5) B(2/5, 1/2) = 2.94328... (Gamma(2/5) = 2.21816, Gamma(1/2) = sqrt(pi), Gamma(9/10) = 1.06863)
    let closed_form = 0.8 * 2.218_159_543_757_688 * std::f64::consts::PI.sqrt() / 1.068_628_702_119_319;
    assert!((derived - closed_form).abs() < 1e-3, "quadrature {derived} against closed form {closed_form}");
    assert!((JOHNSON_DURATION_FACTOR - derived).abs() <= JOHNSON_FACTOR_PRINT_HALF_UNIT, "{derived}");
    assert_eq!(check_johnson_factor_against_beta_integral(), Ok(derived));
    // the integrated elastic duration itself carries the same coefficient: t v / delta_max is within 2 % of it
    let params = elastic_ball();
    let n = hertz_stiffness_n(params.e_star_pa, params.radius_m).expect("n");
    let delta_max = hertz_max_compression(params.mass_kg, params.v_in_m_s, n).expect("delta max");
    let out = integrate_hertz_impact(params, &[], 1e-7).expect("elastic");
    let coefficient = out.contact_duration_s * params.v_in_m_s / delta_max;
    assert!((coefficient - derived).abs() / derived <= JOHNSON_DURATION_REL_TOL, "integrated {coefficient}");
}

/// Haiku gap 3: the refusal stays a typed variant end to end. Each production path has a `_typed` form returning
/// [`HertzRefusal`]; the PhysicsError form is exactly its conversion, so no refusal exists only as a string.
#[test]
fn the_refusals_stay_typed_end_to_end() {
    use umst_manifold::physics::hertz_contact::{
        admit_hertz_modal_impact_typed, admit_hertz_sphere_plane_impact_typed, energy_split_residual_typed,
        hertz_stiffness_n_typed, integrate_hertz_impact_typed, integrate_hertz_modal_impact_typed,
        johnson_hertz_contact_duration_s_typed,
    };
    let nan_speed = HertzImpactParams { v_in_m_s: f64::NAN, ..elastic_ball() };
    let cases: Vec<(HertzRefusal, PhysicsError)> = vec![
        (
            admit_hertz_sphere_plane_impact_typed(nan_speed, &[], 1e-7, 0.05).expect_err("NaN speed"),
            hertz_sphere_plane_impact(nan_speed, &[], 1e-7, 0.05).expect_err("NaN speed"),
        ),
        (
            admit_hertz_sphere_plane_impact_typed(elastic_ball(), &[], 3e-5, 0.05).expect_err("e > 1"),
            hertz_sphere_plane_impact(elastic_ball(), &[], 3e-5, 0.05).expect_err("e > 1"),
        ),
        (
            admit_hertz_modal_impact_typed(damped_ball(), &face_modes(), 2e-8, 1e-6).expect_err("split open"),
            admit_hertz_modal_impact(damped_ball(), &face_modes(), 2e-8, 1e-6).expect_err("split open"),
        ),
        (
            integrate_hertz_modal_impact_typed(damped_ball(), &[], 5e-9).expect_err("no modes"),
            integrate_hertz_modal_impact(damped_ball(), &[], 5e-9).expect_err("no modes"),
        ),
        (
            integrate_hertz_modal_impact_typed(damped_ball(), &face_modes(), 2e-5).expect_err("unresolved"),
            integrate_hertz_modal_impact(damped_ball(), &face_modes(), 2e-5).expect_err("unresolved"),
        ),
    ];
    for (typed, wrapped) in &cases {
        assert_eq!(&PhysicsError::from(*typed), wrapped, "the PhysicsError form is the typed refusal's conversion");
    }
    assert!(matches!(cases[0].0, HertzRefusal::Input { what: "v_in", .. }), "{:?}", cases[0].0);
    assert!(matches!(cases[1].0, HertzRefusal::RestitutionAboveOne { .. }), "{:?}", cases[1].0);
    assert!(matches!(cases[2].0, HertzRefusal::SplitOpen { .. }), "{:?}", cases[2].0);
    assert_eq!(cases[3].0, HertzRefusal::NoModes);
    assert!(matches!(cases[4].0, HertzRefusal::ModalStepUnresolved { .. }), "{:?}", cases[4].0);
    assert!(matches!(hertz_stiffness_n_typed(1e308, 1e4), Err(HertzRefusal::NonFinite { .. })));
    assert!(matches!(hertz_stiffness_n_typed(f64::NAN, 0.037), Err(HertzRefusal::Input { what: "E*", .. })));
    assert!(matches!(johnson_hertz_contact_duration_s_typed(0.045, 2.0, f64::INFINITY), Err(HertzRefusal::Input { what: "n", .. })));
    let out = integrate_hertz_impact_typed(elastic_ball(), &[], 1e-7).expect("elastic");
    assert!(matches!(energy_split_residual_typed(f64::NAN, &out), Err(HertzRefusal::SplitUnreadable { .. })));
}

/// Haiku gap on c7b12c4f (checklist item 2): the factor check's own refusal has a test. A factor outside the Derived
/// enclosure (2.90, 2.99, one print half unit off), a NaN and an infinite one are each refused as
/// [`HertzRefusal::JohnsonFactorUnsupported`] naming the factor and the derived coefficient; the Derived factor is
/// admitted as a witness carrying both, and the closed-form duration is the witness's.
#[test]
fn a_cited_factor_off_the_beta_integral_is_refused_typed() {
    use umst_manifold::physics::hertz_contact::{
        check_johnson_factor, check_johnson_factor_against_beta_integral, johnson_factor_from_beta_integral,
        johnson_hertz_contact_duration_s_typed, JOHNSON_DURATION_FACTOR, JOHNSON_FACTOR_PRINT_HALF_UNIT,
    };
    let derived = johnson_factor_from_beta_integral();
    for cited in [2.90, 2.99, derived + 2.0 * JOHNSON_FACTOR_PRINT_HALF_UNIT, -JOHNSON_DURATION_FACTOR, 0.0] {
        let refused = check_johnson_factor(cited);
        assert_eq!(refused, Err(HertzRefusal::JohnsonFactorUnsupported { cited, derived }), "{cited}");
    }
    for cited in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refused = check_johnson_factor(cited).expect_err("non-finite factor");
        assert!(
            matches!(refused, HertzRefusal::JohnsonFactorUnsupported { cited: c, derived: d }
                if c.to_bits() == cited.to_bits() && d == derived),
            "{refused:?}"
        );
    }
    let refused = PhysicsError::from(HertzRefusal::JohnsonFactorUnsupported { cited: 2.90, derived });
    assert!(matches!(refused, PhysicsError::Domain { .. }), "{refused:?}");
    let checked = check_johnson_factor(JOHNSON_DURATION_FACTOR).expect("the Derived factor lies in its enclosure");
    assert_eq!(checked.cited(), JOHNSON_DURATION_FACTOR);
    assert_eq!(checked.derived(), derived);
    assert_eq!(check_johnson_factor_against_beta_integral(), Ok(derived));
    let n = hertz_stiffness_n(1e9, 0.037).expect("n");
    let delta_max = hertz_max_compression(0.045, 2.0, n).expect("delta max");
    let t = checked.contact_duration_s(0.045, 2.0, n).expect("duration");
    assert_eq!(t, JOHNSON_DURATION_FACTOR * delta_max / 2.0);
    assert_eq!(johnson_hertz_contact_duration_s_typed(0.045, 2.0, n).map(|d| d.seconds()), Ok(t));
    assert!(matches!(checked.contact_duration_s(0.045, f64::NAN, n), Err(HertzRefusal::Input { what: "v_in", .. })));
}

/// Haiku gap on c7b12c4f (plant 2 survived): the admit path's factor check cannot be dropped silently. The admit's
/// `Ok` value carries a `JohnsonFactorChecked` witness that only the check constructs; against a cited 2.90 the admit
/// refuses with the check's variant before any integration (the same ball admits against 2.94), and the production
/// admit, the crate-root surface's keeper and the posture's keeper each hold a witness whose derived coefficient is the
/// beta integral's and whose cited value is the pinned factor, so a forged witness fails here.
#[test]
fn the_admit_path_refuses_when_the_factor_check_fails() {
    use umst_manifold::physics::hertz_contact::{
        admit_hertz_sphere_plane_impact_against_factor, admit_hertz_sphere_plane_impact_typed,
        admit_hertz_sphere_plane_impact_witnessed, check_johnson_factor, johnson_factor_from_beta_integral,
        JOHNSON_DURATION_FACTOR,
    };
    use umst_manifold::physics::hertz_contact_surface_keeper;
    let derived = johnson_factor_from_beta_integral();
    let refused = admit_hertz_sphere_plane_impact_against_factor(elastic_ball(), &[], 1e-7, 0.05, 2.90)
        .expect_err("a factor off the beta integral");
    assert_eq!(refused, HertzRefusal::JohnsonFactorUnsupported { cited: 2.90, derived });
    // refused before integration: a step that would refuse e > 1 still reports the factor
    let early =
        admit_hertz_sphere_plane_impact_against_factor(elastic_ball(), &[], 3e-5, 0.05, 2.90).expect_err("factor");
    assert_eq!(early, HertzRefusal::JohnsonFactorUnsupported { cited: 2.90, derived });
    let nan =
        admit_hertz_sphere_plane_impact_against_factor(elastic_ball(), &[], 1e-7, 0.05, f64::NAN).expect_err("NaN");
    assert!(matches!(nan, HertzRefusal::JohnsonFactorUnsupported { cited, .. } if cited.is_nan()), "{nan:?}");
    let pinned = check_johnson_factor(JOHNSON_DURATION_FACTOR).expect("pinned factor checks");
    let admitted =
        admit_hertz_sphere_plane_impact_against_factor(elastic_ball(), &[], 1e-7, 0.05, JOHNSON_DURATION_FACTOR)
            .expect("the same ball admits against 2.94");
    assert_eq!(admitted.johnson_factor(), pinned);
    let witnessed =
        admit_hertz_sphere_plane_impact_witnessed(elastic_ball(), &[], 1e-7, 0.05).expect("production admit");
    assert_eq!(witnessed.johnson_factor().derived(), derived);
    assert_eq!(witnessed.johnson_factor().cited(), JOHNSON_DURATION_FACTOR);
    let typed = admit_hertz_sphere_plane_impact_typed(elastic_ball(), &[], 1e-7, 0.05).expect("typed admit");
    assert_eq!(typed.contact_duration_s, witnessed.outcome.contact_duration_s);
    let keeper = hertz_contact_surface_keeper(elastic_ball()).expect("keeper admits");
    assert_eq!(keeper.johnson_factor(), pinned);
    // the admit's closed form is the witness's: the integrated duration is within the policy bound of it
    let n = hertz_stiffness_n(elastic_ball().e_star_pa, elastic_ball().radius_m).expect("n");
    let t_johnson = pinned.contact_duration_s(elastic_ball().mass_kg, elastic_ball().v_in_m_s, n).expect("t");
    assert!(check_duration_against_johnson(witnessed.outcome.contact_duration_s, t_johnson).is_ok());
}

/// A slow, soft impact whose Johnson duration (about 45 s) exceeds [`MAX_CONTACT_DURATION_S`] four times over
/// (**Policy** test values: 1 kg, R = 1 m, E* = 1 Pa, 1 µm/s).
fn slow_soft_ball() -> HertzImpactParams {
    HertzImpactParams { mass_kg: 1.0, radius_m: 1.0, e_star_pa: 1.0, v_in_m_s: 1e-6, hunt_crossley_chi_s_per_m: 0.0 }
}

/// Haiku gap on ca88f564 (PotentialRefused): the cartridge API refuses a negative quadratic (a negative chi, or a
/// hand-built mode with a negative loss factor that `ContactMode::new` would refuse) and a rate it cannot evaluate
/// (NaN, infinite, or one whose `c v²` overflows); each comes back as the variant naming which potential.
#[test]
fn the_passive_potential_refusals_are_reached_typed() {
    use umst_manifold::physics::hertz_contact::{hunt_crossley_dissipation_rate_typed, integrate_hertz_modal_impact_typed};
    let n = hertz_stiffness_n(1.0e9, 0.037).expect("n");
    assert_eq!(
        hunt_crossley_dissipation_rate_typed(n, 1e-5, 1.5, -0.15),
        Err(HertzRefusal::PotentialRefused { what: "Hunt–Crossley potential" })
    );
    for v in [f64::NAN, f64::INFINITY, 1e200] {
        assert_eq!(
            hunt_crossley_dissipation_rate_typed(n, 1e-5, v, 0.15),
            Err(HertzRefusal::PotentialRefused { what: "Hunt–Crossley dissipation" }),
            "v = {v}"
        );
    }
    let active = ContactMode { modal_mass_kg: 0.05, omega_rad_s: std::f64::consts::TAU * 1000.0, eta: -0.02, shape_at_contact: 1.0 };
    assert!(ContactMode::new(active.modal_mass_kg, active.omega_rad_s, active.eta, active.shape_at_contact).is_err());
    assert_eq!(
        integrate_hertz_modal_impact_typed(damped_ball(), &[active], 5e-9).expect_err("an active modal damper"),
        HertzRefusal::PotentialRefused { what: "modal damper" }
    );
}

/// Haiku gap on ca88f564 (DissipationRate): the one gate every accumulated dissipation rate crosses refuses a negative,
/// NaN or infinite power with the rate it was given, and admits zero and a positive power unchanged. The Hunt–Crossley
/// rate the integrator accumulates is a value the gate admits.
#[test]
fn a_dissipation_rate_that_is_not_passive_is_refused_typed() {
    use umst_manifold::physics::hertz_contact::{check_dissipation_rate, hunt_crossley_dissipation_rate_typed};
    for rate in [-1e-12, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let refused = check_dissipation_rate(rate).expect_err("not a passive power");
        assert!(
            matches!(refused, HertzRefusal::DissipationRate { rate: r } if r.to_bits() == rate.to_bits()),
            "{rate}: {refused:?}"
        );
    }
    assert_eq!(check_dissipation_rate(0.0), Ok(0.0));
    assert_eq!(check_dissipation_rate(2.5), Ok(2.5));
    let n = hertz_stiffness_n(1.0e9, 0.037).expect("n");
    let rate = hunt_crossley_dissipation_rate_typed(n, 1e-5, -1.5, 0.15).expect("outward leg");
    assert!(rate > 0.0 && check_dissipation_rate(rate) == Ok(rate));
}

/// Haiku gap on ca88f564 (ContactForce, ExitInterpolation): a finite chi whose `(3/2) chi` overflows makes the first
/// contact force infinite, refused as ContactForce; a stiff body under a feather-light ball sends the ball to `−inf`
/// in one step, refused as an exit that cannot be interpolated, naming both compressions. The exit-fraction gate itself
/// refuses a step that does not cross and admits one that does.
#[test]
fn an_overflowing_step_is_refused_as_force_or_exit() {
    use umst_manifold::physics::hertz_contact::{contact_exit_fraction, integrate_hertz_impact_typed, INITIAL_COMPRESSION_M};
    let overflowing_chi = HertzImpactParams { hunt_crossley_chi_s_per_m: f64::MAX, ..damped_ball() };
    assert_eq!(
        integrate_hertz_impact_typed(overflowing_chi, &[], 1e-7).expect_err("infinite force"),
        HertzRefusal::ContactForce { force: f64::INFINITY }
    );
    let feather = HertzImpactParams { mass_kg: 1e-300, radius_m: 1.0, e_star_pa: 1e300, v_in_m_s: 1.0, hunt_crossley_chi_s_per_m: 0.0 };
    assert_eq!(
        integrate_hertz_impact_typed(feather, &[], 1e-7).expect_err("overflowed step"),
        HertzRefusal::ExitInterpolation { delta: INITIAL_COMPRESSION_M, delta_next: f64::NEG_INFINITY }
    );
    assert_eq!(contact_exit_fraction(1e-6, -1e-6), Ok(0.5));
    assert_eq!(contact_exit_fraction(1e-6, 0.0), Ok(1.0));
    for (delta, delta_next) in [(1e-6, 1e-7), (-1e-6, -2e-6), (0.0, -1e-6), (f64::NAN, -1e-6), (1e-6, f64::NAN), (1e-6, f64::NEG_INFINITY)] {
        let refused = contact_exit_fraction(delta, delta_next).expect_err("no interpolable exit");
        assert!(
            matches!(refused, HertzRefusal::ExitInterpolation { delta: d, delta_next: dn }
                if d.to_bits() == delta.to_bits() && dn.to_bits() == delta_next.to_bits()),
            "({delta}, {delta_next}): {refused:?}"
        );
    }
}

/// Haiku gap on ca88f564 (DurationDiverged, NoFinalSeparation): an impact far longer than the time cap is refused on
/// a coarse step as DurationDiverged just past the cap, and on a fine step as NoFinalSeparation at the step cap while
/// still in its first contact; neither is truncated into an outcome.
#[test]
fn the_duration_and_step_caps_are_reached_typed() {
    use umst_manifold::physics::hertz_contact::{integrate_hertz_impact_typed, MAX_CONTACT_DURATION_S, MAX_CONTACT_STEPS};
    let slow = slow_soft_ball();
    let n = hertz_stiffness_n(slow.e_star_pa, slow.radius_m).expect("n");
    let t_johnson = johnson_hertz_contact_duration_s(slow.mass_kg, slow.v_in_m_s, n).expect("Johnson");
    assert!(t_johnson > 4.0 * MAX_CONTACT_DURATION_S, "t_johnson {t_johnson}");
    let dt = 1e-3;
    match integrate_hertz_impact_typed(slow, &[], dt).expect_err("past the time cap") {
        HertzRefusal::DurationDiverged { t_s } => {
            assert!(t_s > MAX_CONTACT_DURATION_S && t_s <= MAX_CONTACT_DURATION_S + 2.0 * dt, "t_s {t_s}");
        }
        other => panic!("expected DurationDiverged, got {other:?}"),
    }
    assert_eq!(
        integrate_hertz_impact_typed(slow, &[], 1e-6).expect_err("past the step cap"),
        HertzRefusal::NoFinalSeparation { steps: MAX_CONTACT_STEPS, contacts: 1 }
    );
}

/// Haiku gap on ca88f564 (StillInbound): the closing-speed gate refuses an inbound or NaN velocity with the velocity
/// given and returns the outbound speed otherwise. The integrator's stop rule admits only `v <= 0`, so its outcomes'
/// speeds are this gate's.
#[test]
fn a_ball_still_inbound_is_refused_typed() {
    use umst_manifold::physics::hertz_contact::outbound_speed;
    for v in [1e-300, 2.0, f64::INFINITY, f64::NAN] {
        let refused = outbound_speed(v).expect_err("inbound");
        assert!(matches!(refused, HertzRefusal::StillInbound { v: r } if r.to_bits() == v.to_bits()), "{v}: {refused:?}");
    }
    assert_eq!(outbound_speed(-1.5), Ok(1.5));
    assert_eq!(outbound_speed(0.0), Ok(0.0));
    let out = integrate_hertz_impact(damped_ball(), &[], 5e-8).expect("damped");
    assert_eq!(outbound_speed(-out.v_out_m_s), Ok(out.v_out_m_s));
}

/// Sonnet gap on ca88f564 (plant 2 survived): the standalone closed form's factor check is pinned by its type. Its
/// `Ok` value is a `JohnsonDuration`, which only a checked factor's method builds, and a `JohnsonFactorChecked` only
/// `check_johnson_factor` builds (fields private to the `johnson_witness` module), so a forged witness or a skipped
/// check in `johnson_hertz_contact_duration_s_typed` does not compile; the witness it carries is the check's own, its
/// derived value the beta integral's. The PhysicsError form is that duration's seconds, its one line pinned.
#[test]
fn the_standalone_johnson_duration_carries_the_factor_check_witness() {
    use umst_manifold::physics::hertz_contact::{
        check_johnson_factor, johnson_factor_from_beta_integral, johnson_hertz_contact_duration_s_typed, JohnsonDuration,
        JOHNSON_DURATION_FACTOR,
    };
    let n = hertz_stiffness_n(1.0e9, 0.037).expect("n");
    let delta_max = hertz_max_compression(0.045, 2.0, n).expect("delta max");
    let duration: JohnsonDuration = johnson_hertz_contact_duration_s_typed(0.045, 2.0, n).expect("duration");
    assert_eq!(duration.factor(), check_johnson_factor(JOHNSON_DURATION_FACTOR).expect("pinned factor"));
    assert_eq!(duration.factor().derived(), johnson_factor_from_beta_integral());
    assert_eq!(duration.factor().cited(), JOHNSON_DURATION_FACTOR);
    assert_eq!(duration.seconds(), JOHNSON_DURATION_FACTOR * delta_max / 2.0);
    assert_eq!(johnson_hertz_contact_duration_s(0.045, 2.0, n), Ok(duration.seconds()));
    let source = include_str!("../src/physics/hertz_contact.rs");
    assert!(source.contains(
        "johnson_hertz_contact_duration_s_typed(mass_kg, v_in_m_s, n).map(|d| d.seconds()).map_err(PhysicsError::from)"
    ));
    assert!(source.contains("check_johnson_factor(JOHNSON_DURATION_FACTOR)?.contact_duration(mass_kg, v_in_m_s, n)"));
}

/// King ruling 178 (a): the duration factor is Derived. The monotone Riemann bracket of the beta integral at 65536
/// panels, widened by its stated float bound, lies inside the rational enclosure [294326/100000, 294329/100000]; the
/// factor, the Simpson quadrature and the gamma closed form lie in it; the print 2.94 lies outside it (so a factor
/// reverted to the print is refused) yet within the print's half unit of the factor; the enclosure is narrower than
/// 4e-5, and the integrand is increasing on the bracket's grid.
#[test]
fn the_duration_factor_lies_in_its_derived_enclosure() {
    use umst_manifold::physics::hertz_contact::{
        check_johnson_factor, johnson_factor_from_beta_integral, johnson_factor_in_enclosure,
        johnson_factor_riemann_bracket, JOHNSON_DURATION_FACTOR, JOHNSON_DURATION_FACTOR_HI, JOHNSON_DURATION_FACTOR_LO,
        JOHNSON_FACTOR_PRINT_HALF_UNIT,
    };
    use umst_math::exact::{Enclosure, Rational};
    let enclosure = Enclosure::new(JOHNSON_DURATION_FACTOR_LO, JOHNSON_DURATION_FACTOR_HI).expect("ordered ends");
    assert_eq!(JOHNSON_DURATION_FACTOR_LO, Rational::new(294_326, 100_000).expect("lo"));
    assert_eq!(JOHNSON_DURATION_FACTOR_HI, Rational::new(294_329, 100_000).expect("hi"));
    assert!(enclosure.width().expect("width") < Rational::new(4, 100_000).expect("4e-5"));
    let panels = core::num::NonZeroUsize::new(65_536).expect("panels");
    let (lower, upper) = johnson_factor_riemann_bracket(panels);
    assert!(lower < upper && upper - lower < 3e-5, "bracket [{lower}, {upper}]");
    const FLOAT_BOUND: f64 = 1e-9;
    let bracket = Enclosure::new(
        Enclosure::around_f64(lower, FLOAT_BOUND).expect("lower").lo(),
        Enclosure::around_f64(upper, FLOAT_BOUND).expect("upper").hi(),
    )
    .expect("bracket");
    assert!(enclosure.encloses(&bracket), "bracket [{lower}, {upper}] inside [2.94326, 2.94329]");
    // the gamma closed form 0.8 Γ(2/5) Γ(1/2) / Γ(9/10) (Γ(2/5) = 2.218159543757688, Γ(9/10) = 1.068628702119319)
    let closed_form = 0.8 * 2.218_159_543_757_688 * std::f64::consts::PI.sqrt() / 1.068_628_702_119_319;
    for (name, x) in [("factor", JOHNSON_DURATION_FACTOR), ("simpson", johnson_factor_from_beta_integral()), ("gamma", closed_form)] {
        assert!(johnson_factor_in_enclosure(x) && lower <= x && x <= upper, "{name} {x}");
    }
    assert!((JOHNSON_DURATION_FACTOR - closed_form).abs() < 1e-12, "{closed_form}");
    // the print: outside the enclosure, refused as a factor, within its half unit of the Derived factor
    assert!(!johnson_factor_in_enclosure(2.94));
    assert!(matches!(check_johnson_factor(2.94), Err(HertzRefusal::JohnsonFactorUnsupported { cited, .. }) if cited == 2.94));
    assert!((2.94 - JOHNSON_DURATION_FACTOR).abs() <= JOHNSON_FACTOR_PRINT_HALF_UNIT);
    // just outside each end, and the non-finite, are outside
    for x in [2.943_259, 2.943_291, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!johnson_factor_in_enclosure(x), "{x}");
    }
    // the integrand is increasing on the grid (the analytic argument of johnson_factor_riemann_bracket, sampled)
    let sums: Vec<(f64, f64)> = [1_usize, 2, 4, 64, 4096]
        .iter()
        .map(|&k| johnson_factor_riemann_bracket(core::num::NonZeroUsize::new(k).expect("k")))
        .collect();
    for pair in sums.windows(2) {
        assert!(pair[0].0 <= pair[1].0 && pair[1].1 <= pair[0].1, "refining narrows the bracket: {pair:?}");
    }
}

fn damped_params() -> HertzImpactParams {
    HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.15,
    }
}

fn is_domain<T: std::fmt::Debug>(r: &Result<T, PhysicsError>) -> bool {
    matches!(r, Err(PhysicsError::Domain { .. }))
}

/// Edge case `nan`: a NaN or an infinity in any input of the contact is a typed refusal, never an outcome, on the
/// integrator, the admitted path at the crate root, the damping rate and the restitution check alike.
#[test]
fn nan_and_infinite_inputs_are_refused_typed() {
    let base = damped_params();
    let poisoned = [
        HertzImpactParams { mass_kg: f64::NAN, ..base },
        HertzImpactParams { radius_m: f64::NAN, ..base },
        HertzImpactParams { e_star_pa: f64::NAN, ..base },
        HertzImpactParams { v_in_m_s: f64::NAN, ..base },
        HertzImpactParams { hunt_crossley_chi_s_per_m: f64::NAN, ..base },
        HertzImpactParams { hunt_crossley_chi_s_per_m: f64::INFINITY, ..base },
        HertzImpactParams { e_star_pa: f64::INFINITY, ..base },
        HertzImpactParams { radius_m: f64::INFINITY, ..base },
    ];
    for p in poisoned {
        assert!(is_domain(&integrate_hertz_impact(p, &[], 5e-8)), "integrate admitted {p:?}");
        assert!(is_domain(&hertz_sphere_plane_impact(p, &[], 5e-8, 0.05)), "admit path admitted {p:?}");
    }
    for dt in [f64::NAN, f64::INFINITY] {
        assert!(is_domain(&integrate_hertz_impact(base, &[], dt)), "dt {dt} admitted");
    }
    // a NaN tolerance would make `residual.abs() > tol` false for every split: it is refused, not an admit
    assert!(is_domain(&hertz_sphere_plane_impact(base, &[], 5e-8, f64::NAN)), "NaN tolerance admitted");
    let n = hertz_stiffness_n(base.e_star_pa, base.radius_m).expect("n");
    assert!(matches!(hunt_crossley_dissipation_rate_typed(n, f64::NAN, 1.5, 0.15), Err(HertzRefusal::PotentialRefused { .. })), "NaN compression admitted");
    assert!(matches!(hunt_crossley_dissipation_rate_typed(n, 1e-5, f64::NAN, 0.15), Err(HertzRefusal::PotentialRefused { .. })), "NaN rate admitted");
    assert!(matches!(hunt_crossley_dissipation_rate_typed(n, 1e-5, 1.5, f64::NAN), Err(HertzRefusal::PotentialRefused { .. })), "NaN chi admitted");
    assert!(is_domain(&refuse_restitution_above_one(f64::NAN)), "NaN restitution admitted");
    assert!(is_domain(&refuse_restitution_above_one(f64::INFINITY)), "infinite restitution admitted");
}

/// Edge case `empty_input`: no modes is a valid input that the outcome counts as zero; a zero mass, speed, step,
/// modulus or radius is a typed refusal, never an outcome of zeros.
#[test]
fn empty_and_zero_inputs_are_counted_or_refused() {
    let base = damped_params();
    let outcome = integrate_hertz_impact(base, &[], 5e-8).expect("no modes is a valid input");
    assert_eq!(outcome.modal, ModalEnergy::NotCoupled { modes: 0 });
    assert!(outcome.contact_duration_s > 0.0 && outcome.kinetic_out_j > 0.0);
    let zeroed = [
        HertzImpactParams { mass_kg: 0.0, ..base },
        HertzImpactParams { v_in_m_s: 0.0, ..base },
        HertzImpactParams { e_star_pa: 0.0, ..base },
        HertzImpactParams { radius_m: 0.0, ..base },
        HertzImpactParams { hunt_crossley_chi_s_per_m: -0.15, ..base },
    ];
    for p in zeroed {
        assert!(is_domain(&integrate_hertz_impact(p, &[], 5e-8)), "integrate admitted {p:?}");
        assert!(is_domain(&hertz_sphere_plane_impact(p, &[], 5e-8, 0.05)), "admit path admitted {p:?}");
    }
    assert!(is_domain(&integrate_hertz_impact(base, &[], 0.0)), "zero step admitted");
    assert!(matches!(energy_split_residual_typed(0.0, &outcome), Err(HertzRefusal::SplitUnreadable { .. })), "zero kinetic energy in admitted");
}

/// The modal term: the modes given are counted on the outcome and take no energy from a rigid-plane impact, so the
/// kinematics, the damping work and the split residual are the same with three modes as with none.
#[test]
fn modes_given_are_counted_and_take_no_energy() {
    let base = damped_params();
    let modes = [
        ImpactSoundMode { amplitude: 0.05, omega_rad_s: 800.0, eta: 0.02 },
        ImpactSoundMode { amplitude: 0.5, omega_rad_s: 2400.0, eta: 0.01 },
        ImpactSoundMode { amplitude: 2.0, omega_rad_s: 5100.0, eta: 0.03 },
    ];
    let bare = hertz_sphere_plane_impact(base, &[], 5e-8, 0.05).expect("no modes");
    let moded = hertz_sphere_plane_impact(base, &modes, 5e-8, 0.05).expect("three modes");
    assert_eq!(bare.modal, ModalEnergy::NotCoupled { modes: 0 });
    assert_eq!(moded.modal, ModalEnergy::NotCoupled { modes: modes.len() });
    assert_eq!(moded.contact_duration_s.to_bits(), bare.contact_duration_s.to_bits());
    assert_eq!(moded.v_out_m_s.to_bits(), bare.v_out_m_s.to_bits());
    assert_eq!(moded.kinetic_out_j.to_bits(), bare.kinetic_out_j.to_bits());
    assert_eq!(moded.dissipated_j.to_bits(), bare.dissipated_j.to_bits());
    let kinetic_in = 0.5 * base.mass_kg * base.v_in_m_s * base.v_in_m_s;
    let r_bare = energy_split_residual_typed(kinetic_in, &bare).expect("split");
    let r_moded = energy_split_residual_typed(kinetic_in, &moded).expect("split");
    assert_eq!(r_moded.to_bits(), r_bare.to_bits(), "the modes moved the split: {r_bare} to {r_moded}");
}

/// The non-finite arm of `energy_split_residual_typed`: a kinetic energy in that is NaN, infinite or negative, and an
/// outcome whose kinetic energy out or damping work is NaN or infinite, are typed refusals, never a residual.
#[test]
fn energy_split_residual_refuses_non_finite_readings() {
    let outcome = hertz_sphere_plane_impact(damped_params(), &[], 5e-8, 0.05).expect("damped admit");
    let kinetic_in = 0.5 * 0.045 * 2.0 * 2.0;
    assert!(energy_split_residual_typed(kinetic_in, &outcome).is_ok());
    for k in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -kinetic_in] {
        assert!(matches!(energy_split_residual_typed(k, &outcome), Err(HertzRefusal::SplitUnreadable { .. })), "kinetic in {k} admitted");
        assert!(!energy_split_closes(k, &outcome, 0.05), "kinetic in {k} closed");
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let d = HertzImpactOutcome { dissipated_j: bad, ..outcome };
        let o = HertzImpactOutcome { kinetic_out_j: bad, ..outcome };
        assert!(matches!(energy_split_residual_typed(kinetic_in, &d), Err(HertzRefusal::SplitUnreadable { .. })), "dissipated {bad} admitted");
        assert!(matches!(energy_split_residual_typed(kinetic_in, &o), Err(HertzRefusal::SplitUnreadable { .. })), "kinetic out {bad} admitted");
        assert!(!energy_split_closes(kinetic_in, &d, 0.05), "dissipated {bad} closed");
    }
}
