// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B9: the modal loss factor by element strain energy, the impact sound as a damped modal sum, its
//! band energies over the pinned fractional-octave layout, and the passive modal dissipation.

use umst_manifold::physics::modal_loss::{
    impact_sound_band_energies, impact_sound_energy, impact_sound_pressure_at,
    modal_dissipation_power, modal_loss_factor_by_strain_energy, ImpactSoundBands, ImpactSoundMode,
    ModalLossRefusal,
};

/// Relative tolerance of a weighted mean of a handful of terms: a few rounding steps of f64 (Policy).
const MEAN_RTOL: f64 = 16.0 * f64::EPSILON;
/// Relative tolerance of the trapezoid at 64 samples a period against the closed form (Policy: the rule's
/// error term (omega dt)^2 / 12 is below it, and p(0)^2 has zero slope, so the end correction vanishes).
const QUADRATURE_RTOL: f64 = 1e-3;

/// A fixture layout of five octaves at three bands an octave, declared here so no test reads a production constant.
const LAYOUT: ImpactSoundBands = ImpactSoundBands {
    lo_hz: 125.0,
    hi_hz: 4000.0,
    per_octave: 3.0,
    step_hz: 5.0,
};

fn mode_at_hz(amplitude: f64, f_hz: f64, eta: f64) -> ImpactSoundMode {
    ImpactSoundMode {
        amplitude,
        omega_rad_s: 2.0 * std::f64::consts::PI * f_hz,
        eta,
    }
}

/// The centre frequency of band `b` of the pinned layout, on the geometric scale of its edges.
fn band_centre_hz(b: usize) -> f64 {
    let l = LAYOUT;
    l.lo_hz * ((b as f64 + 0.5) / l.per_octave).exp2()
}

#[test]
fn uniform_element_loss_factor_returns_itself() {
    let eta = 0.042_f64;
    let eta_e = vec![eta; 4];
    let u_e = vec![1.0, 2.0, 3.0, 4.0];
    let eta_r = modal_loss_factor_by_strain_energy(&eta_e, &u_e).expect("uniform eta");
    assert!(
        (eta_r - eta).abs() <= MEAN_RTOL * eta,
        "eta_r={eta_r} eta={eta}"
    );
}

#[test]
fn modal_loss_factor_lies_between_the_element_extremes() {
    let eta_e = vec![0.01, 0.05, 0.12, 0.03];
    let u_e = vec![2.0, 5.0, 1.0, 8.0];
    let eta_r = modal_loss_factor_by_strain_energy(&eta_e, &u_e).expect("weighted mean");
    let lo = eta_e.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = eta_e.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        eta_r >= lo && eta_r <= hi && eta_r >= 0.0,
        "eta_r={eta_r} not in [{lo}, {hi}]"
    );
    // The weight moves the mean: all energy in the stiffest-loss element returns its factor.
    let eta_one =
        modal_loss_factor_by_strain_energy(&eta_e, &[0.0, 0.0, 1.0, 0.0]).expect("one element");
    assert_eq!(eta_one, 0.12);
}

#[test]
fn negative_element_loss_factor_is_refused_with_its_index() {
    let err =
        modal_loss_factor_by_strain_energy(&[0.1, -0.01], &[1.0, 1.0]).expect_err("negative eta_e");
    assert!(
        matches!(err, ModalLossRefusal::NegativeLossFactor { index: 1, .. }),
        "{err:?}"
    );
}

#[test]
fn ill_formed_strain_energies_are_refused() {
    let zero =
        modal_loss_factor_by_strain_energy(&[0.1, 0.2], &[0.0, 0.0]).expect_err("sum U_e = 0");
    assert!(matches!(zero, ModalLossRefusal::NoStrainEnergy), "{zero:?}");
    let nan =
        modal_loss_factor_by_strain_energy(&[0.1, 0.2], &[1.0, f64::NAN]).expect_err("NaN U_e");
    assert!(
        matches!(nan, ModalLossRefusal::NonFinite { index: 1, .. }),
        "{nan:?}"
    );
    let neg =
        modal_loss_factor_by_strain_energy(&[0.1, 0.2], &[1.0, -1.0]).expect_err("negative U_e");
    assert!(
        matches!(neg, ModalLossRefusal::NegativeStrainEnergy { index: 1 }),
        "{neg:?}"
    );
    let len = modal_loss_factor_by_strain_energy(&[0.1], &[1.0, 1.0]).expect_err("length mismatch");
    assert!(
        matches!(len, ModalLossRefusal::LengthMismatch { eta: 1, energy: 2 }),
        "{len:?}"
    );
}

#[test]
fn band_layout_edges_close_on_the_top_edge() {
    let l = LAYOUT;
    let n = l.band_count();
    assert_eq!(n, 15);
    let top = l.lo_hz * (n as f64 / l.per_octave).exp2();
    assert!(
        (top - l.hi_hz).abs() <= MEAN_RTOL * l.hi_hz,
        "top edge {top} against {}",
        l.hi_hz
    );
    assert_eq!(l.band_of_hz(l.lo_hz), Some(0));
    assert_eq!(l.band_of_hz(band_centre_hz(n - 1)), Some(n - 1));
    assert_eq!(l.band_of_hz(l.hi_hz), None);
    assert_eq!(l.band_of_hz(l.lo_hz / 2.0), None);
}

#[test]
fn third_octave_and_sixth_octave_layouts_have_literal_counts_and_nest() {
    let third = ImpactSoundBands::third_octave();
    let sixth = ImpactSoundBands::sixth_octave();
    // 300 Hz to 2400 Hz is 3 octaves: 9 third-octave bands and 18 sixth-octave bands.
    assert_eq!(third.per_octave, 3.0);
    assert_eq!(sixth.per_octave, 6.0);
    assert_eq!(third.band_count(), 9);
    assert_eq!(sixth.band_count(), 18);
    // Exact octave-boundary indices on 300..2400 Hz.
    assert_eq!(third.band_of_hz(300.0), Some(0));
    assert_eq!(third.band_of_hz(600.0), Some(3));
    assert_eq!(third.band_of_hz(1200.0), Some(6));
    assert_eq!(third.band_of_hz(2400.0), None);
    assert_eq!(sixth.band_of_hz(300.0), Some(0));
    assert_eq!(sixth.band_of_hz(600.0), Some(6));
    assert_eq!(sixth.band_of_hz(1200.0), Some(12));
    assert_eq!(sixth.band_of_hz(2400.0), None);
    // Every sixth-octave band pair (2k, 2k+1) nests exactly inside third-octave band k.
    for k in 0..9_usize {
        let lo_3 = third.lo_hz * 2.0_f64.powf(k as f64 / third.per_octave);
        let hi_3 = third.lo_hz * 2.0_f64.powf((k + 1) as f64 / third.per_octave);
        let lo_6a = sixth.lo_hz * 2.0_f64.powf((2 * k) as f64 / sixth.per_octave);
        let mid_6 = sixth.lo_hz * 2.0_f64.powf((2 * k + 1) as f64 / sixth.per_octave);
        let hi_6b = sixth.lo_hz * 2.0_f64.powf((2 * k + 2) as f64 / sixth.per_octave);
        assert!((lo_6a - lo_3).abs() <= MEAN_RTOL * lo_3);
        assert!(mid_6 > lo_3 && mid_6 < hi_3);
        assert!((hi_6b - hi_3).abs() <= MEAN_RTOL * hi_3);
        assert_eq!(third.band_of_hz(0.5 * (lo_6a + mid_6)), Some(k));
        assert_eq!(third.band_of_hz(0.5 * (mid_6 + hi_6b)), Some(k));
    }
}

#[test]
fn closed_form_energy_matches_a_resolved_quadrature() {
    let modes = [mode_at_hz(1.0, 800.0, 0.05), mode_at_hz(0.6, 900.0, 0.03)];
    let exact = impact_sound_energy(&modes).expect("damped modes");
    // Trapezoid over 40 decay times of the slower mode at 64 samples per period of the faster one.
    let beta_min = modes
        .iter()
        .map(|m| m.eta * m.omega_rad_s)
        .fold(f64::INFINITY, f64::min);
    let omega_max = modes.iter().map(|m| m.omega_rad_s).fold(0.0, f64::max);
    let t_end = 40.0 / beta_min;
    let dt = 2.0 * std::f64::consts::PI / omega_max / 64.0;
    let n = (t_end / dt).ceil() as usize;
    let mut acc = 0.0;
    for k in 0..=n {
        let p = impact_sound_pressure_at(&modes, k as f64 * dt).expect("finite");
        let w = if k == 0 || k == n { 0.5 } else { 1.0 };
        acc += w * p * p;
    }
    let quad = acc * dt;
    assert!(
        (quad - exact).abs() <= QUADRATURE_RTOL * exact,
        "quadrature {quad} against closed form {exact}"
    );
}

#[test]
fn band_energies_follow_the_modal_damping() {
    let l = LAYOUT;
    let (b_lo, b_hi) = (4_usize, 5_usize);
    let (f_lo, f_hi) = (band_centre_hz(b_lo), band_centre_hz(b_hi));
    let light = 0.01;
    let heavy = 0.2;
    // The lightly damped mode rings longer, so its band carries more energy at equal amplitude.
    let a = impact_sound_band_energies(
        &[mode_at_hz(1.0, f_lo, heavy), mode_at_hz(1.0, f_hi, light)],
        &l,
    )
    .expect("in-layout modes");
    assert!(a.bands[b_hi] > a.bands[b_lo], "{:?}", a.bands);
    // Swapping the damping swaps the order: the order is the damping's, not the band's.
    let b = impact_sound_band_energies(
        &[mode_at_hz(1.0, f_lo, light), mode_at_hz(1.0, f_hi, heavy)],
        &l,
    )
    .expect("in-layout modes");
    assert!(b.bands[b_lo] > b.bands[b_hi], "{:?}", b.bands);
    // Every other band is silent, nothing falls outside, and the bands sum to the band-wise energies.
    assert!(a.outside_modes.is_empty());
    let silent: f64 = a
        .bands
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != b_lo && *i != b_hi)
        .map(|(_, e)| *e)
        .sum();
    assert_eq!(silent, 0.0);
    let solo = impact_sound_energy(&[mode_at_hz(1.0, f_hi, light)]).expect("one mode");
    assert_eq!(a.bands[b_hi], solo);
    // A mode above the layout is named, not dropped.
    let c =
        impact_sound_band_energies(&[mode_at_hz(1.0, l.hi_hz * 2.0, light)], &l).expect("outside");
    assert_eq!(c.outside_modes, vec![0]);
}

#[test]
fn empty_modes_are_refused_with_no_modes() {
    let e = impact_sound_energy(&[]).expect_err("empty modes must refuse, never return 0.0");
    assert!(matches!(e, ModalLossRefusal::NoModes), "{e:?}");
    let b_fixture = impact_sound_band_energies(&[], &LAYOUT)
        .expect_err("empty modes must refuse, never return silent bands");
    assert!(
        matches!(b_fixture, ModalLossRefusal::NoModes),
        "{b_fixture:?}"
    );
    let b_third = impact_sound_band_energies(&[], &ImpactSoundBands::third_octave())
        .expect_err("empty modes on third-octave layout must refuse");
    assert!(matches!(b_third, ModalLossRefusal::NoModes), "{b_third:?}");
    let p = impact_sound_pressure_at(&[], 0.01)
        .expect_err("empty modes pressure must refuse, never return 0.0");
    assert!(matches!(p, ModalLossRefusal::NoModes), "{p:?}");
}

#[test]
fn ill_formed_modes_are_refused_never_zeroed() {
    let undamped = impact_sound_energy(&[mode_at_hz(1.0, 800.0, 0.0)]).expect_err("eta = 0");
    assert!(
        matches!(undamped, ModalLossRefusal::UndampedMode { index: 0 }),
        "{undamped:?}"
    );
    let nan = impact_sound_pressure_at(&[mode_at_hz(f64::NAN, 800.0, 0.05)], 0.01)
        .expect_err("NaN amplitude");
    assert!(
        matches!(nan, ModalLossRefusal::NonFinite { index: 0, .. }),
        "{nan:?}"
    );
    let neg =
        impact_sound_pressure_at(&[mode_at_hz(1.0, 800.0, -0.05)], 0.01).expect_err("negative eta");
    assert!(
        matches!(neg, ModalLossRefusal::NegativeLossFactor { index: 0, .. }),
        "{neg:?}"
    );
    let t =
        impact_sound_pressure_at(&[mode_at_hz(1.0, 800.0, 0.05)], f64::NAN).expect_err("NaN time");
    assert!(matches!(t, ModalLossRefusal::NonFiniteTime), "{t:?}");
}

#[test]
fn modal_dissipation_is_non_negative_and_refuses_violations() {
    let eta_r = modal_loss_factor_by_strain_energy(&[0.02, 0.08], &[3.0, 1.0]).expect("eta_r");
    let d = modal_dissipation_power(eta_r, 500.0, 0.25).expect("admissible");
    assert!(d >= 0.0 && d.is_finite());
    // D is the decay rate of the modal energy envelope exp(-eta omega t): E(0) - E(t) > 0 for t > 0.
    let (omega, e0, t) = (500.0, 0.25, 1e-3);
    let e_t = e0 * (-eta_r * omega * t).exp();
    assert!(
        e0 - e_t > 0.0 && (e0 - e_t) <= d * t,
        "envelope loss {} against D t {}",
        e0 - e_t,
        d * t
    );
    // The passive route and the envelope's closed form agree: the route rounds four times (c, sqrt, the subgradient
    // and the pairing), the closed form twice, so the relative gap is below (1 + eps/2)^6 - 1 < 4 eps.
    for (eta, omega, e) in [
        (eta_r, 500.0, 0.25),
        (0.003, 2.0e4, 7.5),
        (0.5, 1.0, 1.0e-9),
    ] {
        let closed = eta * omega * e;
        let route = modal_dissipation_power(eta, omega, e).expect("admissible");
        assert!(
            (route - closed).abs() <= 4.0 * f64::EPSILON * closed,
            "route {route} against closed form {closed}"
        );
    }
    assert_eq!(modal_dissipation_power(eta_r, 500.0, 0.0), Ok(0.0));
    // eta omega E past the binary64 range: the bare product admitted an infinite power; the passive route refuses it.
    let err = modal_dissipation_power(1.0, f64::MAX, 4.0).expect_err("non-finite power");
    assert!(
        matches!(
            err,
            ModalLossRefusal::PotentialRefused(_) | ModalLossRefusal::DissipationRefused(_)
        ),
        "{err:?}"
    );
    let err = modal_dissipation_power(-0.01, 500.0, 0.25).expect_err("negative eta");
    assert!(
        matches!(err, ModalLossRefusal::NegativeLossFactor { .. }),
        "{err:?}"
    );
    let err = modal_dissipation_power(0.01, 500.0, -0.25).expect_err("negative energy");
    assert!(
        matches!(err, ModalLossRefusal::NegativeModalEnergy),
        "{err:?}"
    );
}
