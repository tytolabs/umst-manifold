// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-VARIATIONAL-SWEEP.

use umst_math::exact::{Enclosure, Rational};
use umst_math::solve_variational_sweep::{RayleighEnclosure, VariationalSweepRefusal, VariationalSweepStep};

#[test]
fn monotone_sweep_admits_nonincreasing_energy() {
    let before = Enclosure::point(Rational::new(5, 1).expect("5"));
    let after = Enclosure::point(Rational::new(3, 1).expect("3"));
    let step = VariationalSweepStep::admit(
        before,
        after,
        RayleighEnclosure {
            quotient: Enclosure::point(Rational::new(2, 1).expect("2")),
        },
        Rational::new(1, 2).expect("grade"),
    )
    .expect("admit");
    assert_eq!(step.energy_drop().expect("drop").lo(), Rational::new(2, 1).expect("2"));
}

#[test]
fn increasing_energy_is_refused() {
    let err = VariationalSweepStep::admit(
        Enclosure::point(Rational::new(1, 1).expect("1")),
        Enclosure::point(Rational::new(4, 1).expect("4")),
        RayleighEnclosure {
            quotient: Enclosure::point(Rational::new(1, 1).expect("1")),
        },
        Rational::int(0),
    );
    assert!(matches!(err, Err(VariationalSweepRefusal::EnergyNotMonotone { .. })));
}
