// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FLOAT-ROUTES-COMPARED-BY-ENCLOSURE: one exact-number kernel. The former rational and interval types of umst-math
//! are the kernel's types (type identity), a decision taken over two points of one enclosure agrees, a float enters
//! only through `Measured::enclose` with its stated bound and a non-finite one is refused, and the ln 2 enclosure and
//! k_B are the umst-constants rows.

use core::any::TypeId;

use umst_math::exact::{
    Decision, Enclosure, EnclosureRefusal, LnTwoEnclosure, Measured, MeasuredRefusal, RatRefusal, Rational, BOLTZMANN,
};

fn q(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("fixture rational")
}

#[test]
fn the_former_types_are_the_kernel_types() {
    assert_eq!(TypeId::of::<umst_math::local_gravity::ExactRat>(), TypeId::of::<Rational>());
    assert_eq!(TypeId::of::<umst_math::local_gravity::RatRefusal>(), TypeId::of::<RatRefusal>());
    assert_eq!(TypeId::of::<umst_math::local_gravity::interval::RatInterval>(), TypeId::of::<Enclosure>());
    assert_eq!(TypeId::of::<umst_math::stats::RatInterval>(), TypeId::of::<Enclosure>());
    assert_eq!(
        TypeId::of::<umst_math::local_gravity::interval::IntervalRefusal>(),
        TypeId::of::<EnclosureRefusal>()
    );
}

#[test]
fn a_decision_over_two_points_of_one_enclosure_agrees() {
    let e = Enclosure::new(q(1, 3), q(1, 2)).expect("ordered");
    for theta in [q(1, 4), q(1, 3), q(2, 5), q(1, 2), q(3, 5)] {
        let d = e.decide(theta);
        for x in [q(1, 3), q(5, 12), q(1, 2)] {
            assert!(e.contains(x));
            match d {
                Decision::Below => assert!(x < theta),
                Decision::AtOrAbove => assert!(theta <= x),
                Decision::Straddles => {}
            }
        }
    }
    assert_eq!(e.decide(q(3, 5)), Decision::Below);
    assert_eq!(e.decide(q(1, 3)), Decision::AtOrAbove);
    assert_eq!(e.decide(q(2, 5)), Decision::Straddles);
    // A refinement keeps the decision of the coarser enclosure.
    let fine = Enclosure::new(q(2, 5), q(9, 20)).expect("ordered");
    assert!(e.encloses(&fine));
    assert_eq!(fine.decide(q(3, 5)), Decision::Below);
}

#[test]
fn two_float_routes_that_round_apart_decide_alike_inside_one_enclosure() {
    // Two f64 routes to the same exact value 1/10 that differ in their last bit (the drift a target can show).
    let a = 0.1_f64;
    let b = f64::from_bits(a.to_bits() + 1);
    let rel = f64::EPSILON;
    let (ea, eb) = (
        Measured::<f64>::enclose_relative(a, rel).expect("finite"),
        Measured::<f64>::enclose_relative(b, rel).expect("finite"),
    );
    let tenth = q(1, 10);
    assert!(ea.contains(tenth) && eb.contains(tenth));
    let threshold = q(1, 9);
    assert_eq!(ea.decide(threshold), Decision::Below);
    assert_eq!(eb.decide(threshold), ea.decide(threshold));
}

#[test]
fn a_float_enters_only_with_a_finite_stated_bound() {
    assert_eq!(Measured::new(f64::NAN, 0.0).enclose(), Err(MeasuredRefusal::ValueNotFinite));
    assert_eq!(Measured::new(1.0, f64::INFINITY).enclose(), Err(MeasuredRefusal::BoundNotFiniteNonNegative));
    assert_eq!(Measured::new(1.0, -1.0).enclose(), Err(MeasuredRefusal::BoundNotFiniteNonNegative));
    // Read exactly: 1.5 ± 0.25 is [5/4, 7/4].
    assert_eq!(Measured::new(1.5, 0.25).enclose(), Ok(Enclosure::new(q(5, 4), q(7, 4)).expect("ordered")));
    // The smallest subnormal lies below the grid 2^-126 and is enclosed by two grid points around it.
    let tiny = Measured::new(f64::from_bits(1), 0.0).enclose().expect("finite");
    assert!(tiny.lo() < tiny.hi() && !tiny.lo().is_negative());
    // Zero is read exactly.
    assert_eq!(Measured::new(0.0, 0.0).enclose(), Ok(Enclosure::point(q(0, 1))));
}

#[test]
fn ln_two_and_boltzmann_are_the_constants_rows() {
    let row = |id: &str| umst_constants::ROWS.iter().find(|r| r.id == id).expect("row");
    let exact = |id: &str| {
        let r = row(id);
        q(r.exact_num.parse().expect("num"), r.exact_den.parse().expect("den"))
    };
    assert_eq!(LnTwoEnclosure::PINNED.lower, exact("logTwoEnclosureLower"));
    assert_eq!(LnTwoEnclosure::PINNED.upper, exact("logTwoEnclosureUpper"));
    // k_B = 1.380649e-23 J/K exactly: a defining constant of the 2019 SI (BIPM, SI Brochure, 9th edition, 2019, Table 1).
    assert_eq!(BOLTZMANN, q(1_380_649, 100_000_000_000_000_000_000_000_000_000));
    let series = LnTwoEnclosure::series().expect("series");
    assert!(series.refines(&LnTwoEnclosure::PINNED));
    assert!(series.contains_f64(std::f64::consts::LN_2));
    // k_B · 300 K · ln 2 lies in [2.870978884, 2.870978887] · 10^-21 J, in quectojoules (10^-30 J).
    let floor = LnTwoEnclosure::PINNED
        .landauer_floor_quectojoules(Enclosure::point(Rational::int(300)))
        .expect("floor");
    assert!(floor.lo() > Rational::int(2_870_978_884) && floor.hi() < Rational::int(2_870_978_887));
}
