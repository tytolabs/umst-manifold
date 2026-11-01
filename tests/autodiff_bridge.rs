// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell MANIFOLD-AUTODIFF-DERIVED-BRIDGE.

use umst_manifold::autodiff_bridge::{derived_from_finite_difference, AutodiffBridgeRefusal};
use umst_math::exact::Rational;

#[test]
fn quadratic_derivative_matches_exact_at_interior() {
    let square = |x: Rational| x.checked_mul(x).expect("sq");
    let x = Rational::new(2, 1).expect("2");
    let h = Rational::new(1, 10).expect("h");
    let d = derived_from_finite_difference(square, x, h).expect("derived");
    assert_eq!(d.value, Rational::new(4, 1).expect("4"));
    assert!(d.error_bound.lo() >= Rational::int(0));
}

#[test]
fn nonpositive_step_is_refused() {
    let id = |x: Rational| x;
    let err = derived_from_finite_difference(id, Rational::int(0), Rational::int(0));
    assert_eq!(err, Err(AutodiffBridgeRefusal::NonPositiveStep));
}
