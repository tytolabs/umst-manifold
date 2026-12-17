// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for `TFM-R3-PHYSICS-FORECASTER`:
//! modal ring-down decay and clock drift predicted via the costed solver unfold,
//! verifying interval containment of simulated truth and Landauer budget enforcement.

use umst_manifold::ai::forecast::physics::{
    forecast_clock_drift, forecast_ring_down, ClockDriftParams, CostedUnfoldConfig,
    PhysicsForecastRefusal, RingDownParams,
};

#[test]
fn ring_down_decay_interval_contains_simulated_truth_and_pays_landauer_cost() {
    let cfg = CostedUnfoldConfig {
        horizon_steps: 20,
        dt_s: 0.005,
        temperature_k: 300.0,
        budget_j: 1.0e-12,
        bits_per_step: 64.0,
    };
    let params = RingDownParams {
        initial_amplitude: 1.20,
        damping_rate_per_s: 14.0,
        damping_uncertainty_per_s: 1.5,
        amplitude_uncertainty: 0.05,
    };

    let traj = forecast_ring_down(&params, &cfg).expect("ring-down forecast admits");
    assert_eq!(traj.steps.len(), 20);
    assert_eq!(traj.steps_debited, 20);
    assert!(traj.landauer_step_floor_j > 0.0);
    assert!(traj.total_energy_j >= 20.0 * traj.landauer_step_floor_j * (1.0 - 1.0e-12));

    let true_amp = 1.17;
    let true_gamma = 15.1;
    for pt in &traj.steps {
        let truth = true_amp * (-true_gamma * pt.time_s).exp();
        assert!(
            pt.lower <= pt.point && pt.point <= pt.upper,
            "malformed interval at step {}",
            pt.step
        );
        assert!(
            pt.contains_truth(truth),
            "ring-down interval [{}, {}] missed truth {} at step {} (t={}s)",
            pt.lower,
            pt.upper,
            truth,
            pt.step,
            pt.time_s
        );
    }
    assert!(traj.steps.last().expect("last").point < traj.steps.first().expect("first").point);
}

#[test]
fn clock_drift_interval_contains_simulated_truth_and_pays_landauer_cost() {
    let cfg = CostedUnfoldConfig {
        horizon_steps: 12,
        dt_s: 60.0,
        temperature_k: 300.0,
        budget_j: 1.0e-12,
        bits_per_step: 32.0,
    };
    let params = ClockDriftParams {
        initial_error_s: 0.000_25,
        drift_ppb: 18.0,
        drift_uncertainty_ppb: 4.0,
        initial_error_uncertainty_s: 0.000_05,
    };

    let traj = forecast_clock_drift(&params, &cfg).expect("clock-drift forecast admits");
    assert_eq!(traj.steps.len(), 12);
    assert_eq!(traj.steps_debited, 12);
    assert!(traj.total_energy_j > 0.0);

    let true_e0 = 0.000_22;
    let true_drift_ppb = 21.4;
    for pt in &traj.steps {
        let truth = true_e0 + true_drift_ppb * 1.0e-9 * pt.time_s;
        assert!(
            pt.contains_truth(truth),
            "clock-drift interval [{}, {}] missed truth {} at step {} (t={}s)",
            pt.lower,
            pt.upper,
            truth,
            pt.step,
            pt.time_s
        );
    }
}

#[test]
fn insufficient_energy_budget_refuses_costed_unfold() {
    let cfg = CostedUnfoldConfig {
        horizon_steps: 10,
        dt_s: 0.01,
        temperature_k: 300.0,
        budget_j: 4.0e-19,
        bits_per_step: 64.0,
    };
    let params = RingDownParams {
        initial_amplitude: 1.0,
        damping_rate_per_s: 10.0,
        damping_uncertainty_per_s: 0.5,
        amplitude_uncertainty: 0.01,
    };

    let err = forecast_ring_down(&params, &cfg).expect_err("sub-horizon budget must refuse");
    assert!(
        matches!(
            err,
            PhysicsForecastRefusal::BudgetExhausted {
                completed_steps,
                requested_steps: 10
            } if completed_steps < 10
        ),
        "expected BudgetExhausted, got {err:?}"
    );
}

#[test]
fn invalid_parameters_are_refused() {
    let cfg = CostedUnfoldConfig {
        horizon_steps: 0,
        dt_s: 0.01,
        temperature_k: 300.0,
        budget_j: 1.0e-12,
        bits_per_step: 16.0,
    };
    let rd = RingDownParams {
        initial_amplitude: 1.0,
        damping_rate_per_s: 5.0,
        damping_uncertainty_per_s: 0.5,
        amplitude_uncertainty: 0.01,
    };
    assert!(matches!(
        forecast_ring_down(&rd, &cfg),
        Err(PhysicsForecastRefusal::InvalidParameter {
            field: "horizon_steps",
            ..
        })
    ));

    let bad_drift = ClockDriftParams {
        initial_error_s: f64::NAN,
        drift_ppb: 10.0,
        drift_uncertainty_ppb: 1.0,
        initial_error_uncertainty_s: 0.0,
    };
    let ok_cfg = CostedUnfoldConfig {
        horizon_steps: 5,
        ..cfg
    };
    assert!(matches!(
        forecast_clock_drift(&bad_drift, &ok_cfg),
        Err(PhysicsForecastRefusal::InvalidParameter {
            field: "initial_error_s",
            ..
        })
    ));
}
