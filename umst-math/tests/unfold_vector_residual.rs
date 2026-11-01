// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-VECTOR-RESIDUAL-INTERVAL.

use umst_math::exact::Rational;
use umst_math::solve_vector_residual::VectorResidualInterval;

#[test]
fn norm_enclosure_contains_sum_of_squares() {
    let r = VectorResidualInterval::from_components(vec![
        Rational::new(3, 1).expect("3"),
        Rational::new(4, 1).expect("4"),
    ])
    .expect("vec");
    let lo = r.norm_sq_enclosure().lo();
    let hi = r.norm_sq_enclosure().hi();
    let exact = Rational::int(25);
    assert!(lo <= exact && exact <= hi, "lo={lo} hi={hi}");
}

#[test]
fn scalar_enclosure_sits_beside_vector() {
    let r = VectorResidualInterval::from_components(vec![Rational::new(1, 2).expect("half")])
        .expect("vec");
    let scalar = r.scalar_enclosure();
    assert!(scalar.lo() <= Rational::new(1, 2).expect("half"));
}
