// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Forecast conformal tests.

use umst_manifold::ai::forecast::conformal::{
    AdaptiveConformalState, ConformalRefusal, SplitConformalCalibrator,
};

#[test]
fn split_conformal_reaches_nominal_coverage_on_recorded_series() {
    // Calibration residuals 0.1, 0.2, ..., 2.0 (20 samples) at alpha = 0.2 -> nominal >= 80%.
    let cal: Vec<f64> = (1..=20).map(|i| f64::from(i) * 0.1).collect();
    let split = SplitConformalCalibrator::try_new(&cal, 0.2).expect("valid split");
    assert_eq!(split.calibration_len(), 20);
    assert!((split.alpha() - 0.2).abs() < 1e-12);
    // ceil(21 * 0.8) = ceil(16.8) = 17 -> 17th order statistic = 1.7.
    assert!((split.quantile() - 1.7).abs() < 1e-12);

    // Recorded test series with identical error distribution.
    let mut covered = 0_usize;
    for &err in &cal {
        let iv = split.predict(10.0).expect("finite forecast");
        if iv.contains(10.0 + err) {
            covered += 1;
        }
    }
    let coverage = covered as f64 / cal.len() as f64;
    assert!(
        coverage >= 0.80,
        "split conformal coverage {coverage} below nominal 0.80"
    );
}

#[test]
fn adaptive_conformal_widens_after_miss_and_refuses_invalid_inputs() {
    let cal: Vec<f64> = (1..=20).map(|i| f64::from(i) * 0.1).collect();
    let mut aci = AdaptiveConformalState::try_new(0.2, 0.15, &cal).expect("valid aci");
    let width_before = aci.current_radius() * 2.0;

    // Force a miss far outside the current interval -> alpha_t drops and next interval widens.
    let miss = aci.predict_and_update(10.0, 50.0).expect("miss step");
    assert!(!miss.covered);
    assert!(miss.alpha_after < miss.alpha_before);

    let after_miss = aci.predict_and_update(10.0, 10.5).expect("recovery step");
    assert!(
        after_miss.interval.width() > width_before,
        "ACI must widen after a miss: before={width_before}, after={}",
        after_miss.interval.width()
    );
    assert!(after_miss.covered);
    assert_eq!(aci.empirical_coverage(), Some(0.5));

    // Typed refusals on invalid alpha, gamma, and empty calibration.
    assert!(matches!(
        SplitConformalCalibrator::try_new(&[], 0.1),
        Err(ConformalRefusal::EmptyCalibration)
    ));
    assert!(matches!(
        SplitConformalCalibrator::try_new(&cal, 0.0),
        Err(ConformalRefusal::InvalidAlpha { .. })
    ));
    assert!(matches!(
        AdaptiveConformalState::try_new(0.1, -0.05, &cal),
        Err(ConformalRefusal::InvalidStepSize { .. })
    ));
}
