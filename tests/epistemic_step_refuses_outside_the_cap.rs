// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for `EPISTEMIC-STEP-REFUSES-OUTSIDE-THE-PROVED-CAP`:
//! `MiStep::try_new` refuses estimates outside `[0, ln 2]` (using the exact `ln 2` rational
//! enclosure and estimator rounding bound `fp_ops * u`), passes in-cap values unchanged,
//! and agrees with `EmittedStepRecord::check_emitted_trace_well_formed`.

use umst_manifold::ai::epistemic_mi::{MiBoundSign, MiStep, MutualInfoEstimator};
use umst_manifold::ai::info_gain::histogram_info_gain_step;
use umst_manifold::ros::epistemic_trace::{EmittedStepRecord, EmittedStepWellFormedError};

#[test]
fn mi_step_refuses_twice_ln2_negative_and_non_finite_with_values() {
    let over = 2.0 * std::f64::consts::LN_2;
    let err_over = MiStep::try_new(over, 32).expect_err("2 * ln 2 must be refused");
    assert_eq!(err_over.sign, MiBoundSign::AboveCap);
    assert!((err_over.estimate - over).abs() < 1e-15);
    assert!(err_over.cap > 0.693_147_18 && err_over.cap < 0.693_147_19);

    let neg = -0.125_f64;
    let err_neg = MiStep::try_new(neg, 32).expect_err("negative MI must be refused");
    assert_eq!(err_neg.sign, MiBoundSign::BelowZero);
    assert!((err_neg.estimate - neg).abs() < 1e-15);

    let err_nan = MiStep::try_new(f64::NAN, 8).expect_err("NaN MI must be refused");
    assert_eq!(err_nan.sign, MiBoundSign::NonFinite);
}

#[test]
fn mi_step_inside_cap_passes_unchanged_and_agrees_with_trace_and_reward() {
    let inside = 0.41_f64;
    let step = MiStep::try_new(inside, 16).expect("in-cap MI must pass");
    assert!((step.nats() - inside).abs() < 1e-15);

    let t_k = 300.0_f64;
    let ok_rec = EmittedStepRecord::new(step.nats(), 1.0e-21);
    assert!(ok_rec.check_emitted_trace_well_formed(t_k).is_ok());

    let bad_over = EmittedStepRecord::new(2.0 * std::f64::consts::LN_2, 1.0e-21);
    assert_eq!(
        bad_over.check_emitted_trace_well_formed(t_k),
        Err(EmittedStepWellFormedError::StepMiExceedsLog2)
    );

    let bad_neg = EmittedStepRecord::new(-0.05, 1.0e-21);
    assert_eq!(
        bad_neg.check_emitted_trace_well_formed(t_k),
        Err(EmittedStepWellFormedError::StepMiNegative)
    );

    // Reward estimator path agrees with MiStep on generated samples.
    let mut est = MutualInfoEstimator::new(2, 2);
    let step_from_hist = histogram_info_gain_step(&mut est, &[0.2, 0.8], &[0.3, 0.7])
        .expect("histogram step within cap");
    let rec_from_hist = EmittedStepRecord::new(step_from_hist.nats(), 1.0e-21);
    assert!(rec_from_hist.check_emitted_trace_well_formed(t_k).is_ok());
}
