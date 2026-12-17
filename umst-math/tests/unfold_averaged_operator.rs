// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold averaged-operator Krasnoselskii-Mann and splitting tests (`UNFOLD-AVERAGED-OPERATOR`).

use umst_math::solve_averaged_operator::{
    forward_backward_splitting_step, krasnoselskii_mann_step, AveragedOperatorRefusal,
};

#[test]
fn krasnoselskii_mann_and_splitting_certify_contraction_modulus_and_error_bound() {
    let km = krasnoselskii_mann_step(2.0, 1.0, 0.5, 0.5).expect("valid km step");
    assert!((km.next_x - 1.5).abs() < 1e-12);
    assert!((km.contraction_modulus - 0.75).abs() < 1e-12);
    assert!((km.error_upper_bound - 1.5).abs() < 1e-12);

    let fb = forward_backward_splitting_step(4.0, 8.0, |z| z.max(0.0), 0.25, 2.0, 2.0)
        .expect("valid splitting step");
    assert!((fb.next_x - 2.0).abs() < 1e-12);
    assert!((fb.contraction_modulus - 0.5).abs() < 1e-12);
    assert!((fb.error_upper_bound - 2.0).abs() < 1e-12);

    let bad_alpha = krasnoselskii_mann_step(1.0, 0.5, 0.0, 0.5);
    assert!(matches!(
        bad_alpha,
        Err(AveragedOperatorRefusal::InvalidRelaxation(_))
    ));
    let bad_mod = krasnoselskii_mann_step(1.0, 0.5, 0.5, 1.0);
    assert!(matches!(
        bad_mod,
        Err(AveragedOperatorRefusal::NonContractiveModulus(_))
    ));
    let bad_gamma = forward_backward_splitting_step(1.0, 1.0, |z| z, 1.5, 1.0, 2.0);
    assert!(matches!(
        bad_gamma,
        Err(AveragedOperatorRefusal::InvalidStepSize { .. })
    ));
}
