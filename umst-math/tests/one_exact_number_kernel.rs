// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FLOAT-ROUTES-COMPARED-BY-ENCLOSURE: one exact-number kernel. The former rational and interval types of umst-math
//! are the kernel's types (type identity), a float enters only through `Measured::enclose` with its stated bound and a
//! non-finite one is refused, and the series enclosure of ln 2 contains the edge value. The decision, the pinned rows
//! and the Landauer floor are unit tests of the kernel modules until their first production readers make them public.

use core::any::TypeId;

use umst_math::exact::{
    Enclosure, EnclosureRefusal, LnTwoEnclosure, LnTwoRefuse, Measured, MeasuredRefusal, RatRefusal, Rational,
    LN_TWO_SCALE, LN_TWO_TERMS,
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
fn the_series_enclosure_contains_the_edge_value() {
    let series = LnTwoEnclosure::series().expect("series");
    assert!(series.contains_f64(std::f64::consts::LN_2));
    assert_eq!(series.check(), Ok(()));
}

#[test]
fn the_series_refuses_an_enclosure_its_check_refuses() {
    // One term over the series scale is far wider than 1 / LN_TWO_MAX_WIDTH_DEN: series_with refuses it itself.
    assert_eq!(LnTwoEnclosure::series_with(1, LN_TWO_SCALE), Err(LnTwoRefuse::TooWide));
    // A zero scale names no rational; a negative scale swaps the floor and ceiling sums, so the enclosure is empty
    // or misses the edge value.
    assert_eq!(LnTwoEnclosure::series_with(1, 0), Err(LnTwoRefuse::Arithmetic(RatRefusal::ZeroDenominator)));
    assert!(matches!(
        LnTwoEnclosure::series_with(LN_TWO_TERMS, -LN_TWO_SCALE),
        Err(LnTwoRefuse::Empty | LnTwoRefuse::ExcludesEdgeValue)
    ));
    // A term count whose denominators leave i128 is refused, never wrapped.
    assert_eq!(
        LnTwoEnclosure::series_with(u32::MAX, LN_TWO_SCALE),
        Err(LnTwoRefuse::Arithmetic(RatRefusal::Overflow))
    );
}
