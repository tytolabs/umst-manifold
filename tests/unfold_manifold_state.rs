// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-MANIFOLD-STATE.

use umst_manifold::solve::manifold_state::{ManifoldStateRefusal, RotationState};
use umst_math::exact::Rational;

#[test]
fn retract_composes_angles_on_the_grid() {
    let s0 = RotationState {
        theta: Rational::new(1, 4).expect("pi/4"),
    };
    let s1 = s0
        .retract(Rational::new(1, 4).expect("pi/4"))
        .expect("step");
    assert_eq!(s1.theta, Rational::new(1, 2).expect("pi/2"));
}

#[test]
fn oversized_tangent_is_refused() {
    let s0 = RotationState {
        theta: Rational::int(0),
    };
    assert_eq!(
        s0.retract(Rational::new(4, 1).expect("4")),
        Err(ManifoldStateRefusal::StepTooLarge)
    );
}
