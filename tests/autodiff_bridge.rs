// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell MANIFOLD-AUTODIFF-DERIVED-BRIDGE: the central-difference bracket holds the exact derivative, and a runtime
//! sensitivity is exported only inside it.

use umst_manifold::autodiff_bridge::{
    central_difference_enclosure, derived_sensitivity, AutodiffBridgeRefusal, ThirdDerivativeBound,
};
use umst_math::exact::{RatRefusal, Rational};

fn r(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("rational")
}

/// `p(x) = a x³ + b x² + c x + d` and its exact derivative; `|p'''| = 6|a|` everywhere.
#[derive(Clone, Copy)]
struct Cubic {
    a: Rational,
    b: Rational,
    c: Rational,
    d: Rational,
}

impl Cubic {
    fn eval(self, x: Rational) -> Result<Rational, RatRefusal> {
        let x2 = x.checked_mul(x)?;
        let x3 = x2.checked_mul(x)?;
        self.a
            .checked_mul(x3)?
            .checked_add(self.b.checked_mul(x2)?)?
            .checked_add(self.c.checked_mul(x)?)?
            .checked_add(self.d)
    }

    fn derivative(self, x: Rational) -> Result<Rational, RatRefusal> {
        let three_a = self.a.checked_mul(Rational::int(3))?;
        let two_b = self.b.checked_mul(Rational::int(2))?;
        three_a
            .checked_mul(x.checked_mul(x)?)?
            .checked_add(two_b.checked_mul(x)?)?
            .checked_add(self.c)
    }

    fn m3(self) -> ThirdDerivativeBound {
        let a = if self.a.is_negative() {
            self.a.checked_neg().expect("neg")
        } else {
            self.a
        };
        ThirdDerivativeBound::new(a.checked_mul(Rational::int(6)).expect("6a")).expect("m3")
    }
}

#[test]
fn bracket_holds_the_exact_derivative_of_a_cubic_at_its_inflection() {
    // x³ at 0: D_h = h², f'(0) = 0, so a bracket of zero width (the second-difference formula) misses f'(0).
    let cube = Cubic {
        a: Rational::int(1),
        b: Rational::int(0),
        c: Rational::int(0),
        d: Rational::int(0),
    };
    let h = r(1, 10);
    let e = central_difference_enclosure(|x| cube.eval(x), Rational::int(0), h, cube.m3())
        .expect("bracket");
    assert!(
        e.contains(Rational::int(0)),
        "bracket [{}, {}] misses f'(0) = 0",
        e.lo(),
        e.hi()
    );
    assert_eq!(e.hi(), r(2, 100));
}

#[test]
fn bracket_holds_the_exact_derivative_over_a_grid_of_cubics_points_and_steps() {
    let coeffs = [r(-3, 2), r(-1, 1), r(0, 1), r(1, 3), r(2, 1)];
    let mut checked = 0_u32;
    for &a in &coeffs {
        for &b in &coeffs {
            let p = Cubic {
                a,
                b,
                c: r(5, 7),
                d: r(-1, 9),
            };
            for xn in -4..=4 {
                for hd in [1_i128, 2, 8, 100] {
                    let x = r(xn, 3);
                    let e = central_difference_enclosure(|t| p.eval(t), x, r(1, hd), p.m3())
                        .expect("bracket");
                    let exact = p.derivative(x).expect("p'");
                    assert!(
                        e.contains(exact),
                        "a={a} b={b} x={x} h=1/{hd}: {exact} not in [{}, {}]",
                        e.lo(),
                        e.hi()
                    );
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 5 * 5 * 9 * 4);
}

#[test]
fn a_quadratic_has_a_point_bracket_and_admits_its_exact_runtime_value() {
    let square = Cubic {
        a: Rational::int(0),
        b: Rational::int(1),
        c: Rational::int(0),
        d: Rational::int(0),
    };
    let d = derived_sensitivity(
        4.0,
        |x| square.eval(x),
        Rational::int(2),
        r(1, 10),
        square.m3(),
    )
    .expect("derived");
    assert_eq!(d.runtime_exact(), Rational::int(4));
    assert_eq!(d.error_bound().expect("width"), Rational::int(0));
    assert_eq!(d.runtime(), 4.0);
}

#[test]
fn a_runtime_value_outside_the_bracket_is_refused() {
    let square = Cubic {
        a: Rational::int(0),
        b: Rational::int(1),
        c: Rational::int(0),
        d: Rational::int(0),
    };
    let err = derived_sensitivity(
        4.25,
        |x| square.eval(x),
        Rational::int(2),
        r(1, 10),
        square.m3(),
    );
    assert!(
        matches!(err, Err(AutodiffBridgeRefusal::OutsideEnclosure { runtime, .. }) if runtime == r(17, 4))
    );
}

#[test]
fn a_runtime_value_inside_a_wide_bracket_carries_the_bracket_width_as_its_bound() {
    let cube = Cubic {
        a: Rational::int(1),
        b: Rational::int(0),
        c: Rational::int(0),
        d: Rational::int(0),
    };
    let d = derived_sensitivity(0.0, |x| cube.eval(x), Rational::int(0), r(1, 10), cube.m3())
        .expect("derived");
    assert_eq!(d.error_bound().expect("width"), r(2, 100));
    assert!(d.enclosure().contains(d.runtime_exact()));
}

#[test]
fn degenerate_inputs_are_typed_refusals() {
    let id = |x: Rational| Ok(x);
    let zero = ThirdDerivativeBound::new(Rational::int(0)).expect("m3");
    assert_eq!(
        central_difference_enclosure(id, Rational::int(0), Rational::int(0), zero),
        Err(AutodiffBridgeRefusal::NonPositiveStep(Rational::int(0)))
    );
    assert_eq!(
        ThirdDerivativeBound::new(r(-1, 2)),
        Err(AutodiffBridgeRefusal::NegativeThirdDerivativeBound(r(
            -1, 2
        )))
    );
    assert!(matches!(
        derived_sensitivity(f64::NAN, id, Rational::int(0), r(1, 10), zero),
        Err(AutodiffBridgeRefusal::RuntimeNotFinite(_))
    ));
    let refusing = |_: Rational| Err(RatRefusal::Overflow);
    assert_eq!(
        central_difference_enclosure(refusing, Rational::int(0), r(1, 10), zero),
        Err(AutodiffBridgeRefusal::Rational(RatRefusal::Overflow))
    );
}
