// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-VARIATIONAL-SWEEP: exact Rayleigh quotients bound the ground energy from above, the sweep refuses an
//! energy rise, certificates are rechecked in ℚ (L8) and truncation grades compose as a monoid (L2).

use umst_math::exact::Rational;
use umst_math::solve_variational_sweep::{
    lift_exact, SweepCertificate, SweepLedger, SymmetricOperator, TruncationGrade,
    VariationalSweepRefusal,
};

fn r(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("rational")
}

/// `[[2, 1], [1, 2]]`, eigenvalues 1 and 3.
fn h() -> SymmetricOperator {
    SymmetricOperator::new(2, vec![r(2, 1), r(1, 1), r(1, 1), r(2, 1)]).expect("symmetric")
}

#[test]
fn rayleigh_quotients_lie_between_the_extreme_eigenvalues() {
    let h = h();
    assert_eq!(h.order(), 2);
    let entries = [r(-3, 1), r(-1, 2), r(0, 1), r(1, 3), r(2, 1)];
    let mut checked = 0_u32;
    for &a in &entries {
        for &b in &entries {
            match h.rayleigh_quotient(&[a, b]) {
                Ok(q) => {
                    assert!(r(1, 1) <= q && q <= r(3, 1), "R({a}, {b}) = {q}");
                    checked += 1;
                }
                Err(e) => assert_eq!(
                    (a, b, e),
                    (r(0, 1), r(0, 1), VariationalSweepRefusal::ZeroVector)
                ),
            }
        }
    }
    assert_eq!(checked, 24);
}

#[test]
fn a_descending_sweep_is_admitted_and_its_ledger_bounds_the_ground_energy() {
    let h = h();
    let psi = [[r(1, 1), r(0, 1)], [r(1, 1), r(-1, 2)], [r(1, 1), r(-1, 1)]];
    let s1 = SweepCertificate::admit(&h, &psi[0], &psi[1], r(1, 10)).expect("first sweep");
    let s2 = SweepCertificate::admit(&h, &psi[1], &psi[2], r(1, 20)).expect("second sweep");
    assert_eq!((s1.energy_before(), s1.energy_after()), (r(2, 1), r(6, 5)));
    assert_eq!(s1.grade().weight(), r(1, 10));
    assert_eq!(s2.grade().weight(), r(1, 20));
    assert_eq!(s1.energy_drop().expect("drop"), r(4, 5));
    s2.check(&h, &psi[2]).expect("exact recheck");
    let ledger = SweepLedger::of(s1)
        .then(SweepLedger::of(s2))
        .expect("chain");
    assert_eq!(
        (ledger.start(), ledger.end(), ledger.steps()),
        (r(2, 1), r(1, 1), 2)
    );
    assert_eq!(ledger.grade().weight(), r(3, 20));
    assert!(r(1, 1) <= s2.ground_energy_upper_bound());
}

#[test]
fn an_energy_rise_is_refused() {
    let err = SweepCertificate::admit(&h(), &[r(1, 1), r(-1, 1)], &[r(1, 1), r(1, 1)], r(0, 1));
    assert_eq!(
        err,
        Err(VariationalSweepRefusal::EnergyIncrease {
            before: r(1, 1),
            after: r(3, 1)
        })
    );
}

#[test]
fn a_certificate_checked_against_another_state_is_refused() {
    let h = h();
    let s = SweepCertificate::admit(&h, &[r(1, 1), r(0, 1)], &[r(1, 1), r(-1, 1)], r(0, 1))
        .expect("sweep");
    assert_eq!(
        s.check(&h, &[r(1, 1), r(-1, 2)]),
        Err(VariationalSweepRefusal::CertificateMismatch {
            stored: r(1, 1),
            recomputed: r(6, 5)
        })
    );
}

#[test]
fn truncation_grades_form_a_monoid_and_ledgers_compose_associatively() {
    let g = |n, d| TruncationGrade::of_step(r(n, d)).expect("grade");
    let (a, b, c) = (g(1, 3), g(1, 4), g(1, 5));
    assert_eq!(TruncationGrade::NONE.combine(a).expect("left unit"), a);
    assert_eq!(a.combine(TruncationGrade::NONE).expect("right unit"), a);
    assert_eq!(
        a.combine(b).expect("ab").combine(c).expect("(ab)c"),
        a.combine(b.combine(c).expect("bc")).expect("a(bc)")
    );
    let h = h();
    let path = [
        [r(1, 1), r(0, 1)],
        [r(1, 1), r(-1, 3)],
        [r(1, 1), r(-1, 2)],
        [r(1, 1), r(-1, 1)],
    ];
    let steps: Vec<SweepLedger> = path
        .windows(2)
        .zip([r(1, 3), r(1, 4), r(1, 5)])
        .map(|(w, wt)| {
            SweepLedger::of(SweepCertificate::admit(&h, &w[0], &w[1], wt).expect("sweep"))
        })
        .collect();
    let left = steps[0]
        .then(steps[1])
        .expect("01")
        .then(steps[2])
        .expect("(01)2");
    let right = steps[0]
        .then(steps[1].then(steps[2]).expect("12"))
        .expect("0(12)");
    assert_eq!(left, right);
    assert_eq!(
        steps[0].then(steps[2]),
        Err(VariationalSweepRefusal::ChainBroken {
            ledger: steps[0].end(),
            step: steps[2].start()
        })
    );
}

#[test]
fn a_float_state_is_lifted_exactly_and_bad_inputs_are_typed_refusals() {
    assert_eq!(
        lift_exact(&[0.5, -0.25]).expect("dyadic"),
        vec![r(1, 2), r(-1, 4)]
    );
    assert_eq!(
        lift_exact(&[f64::NAN]),
        Err(VariationalSweepRefusal::NotExact)
    );
    assert_eq!(
        TruncationGrade::of_step(r(3, 2)),
        Err(VariationalSweepRefusal::WeightOutOfRange(r(3, 2)))
    );
    assert_eq!(
        SymmetricOperator::new(2, vec![r(1, 1), r(2, 1), r(3, 1), r(1, 1)]),
        Err(VariationalSweepRefusal::NotSymmetric { row: 0, col: 1 })
    );
    assert_eq!(
        SymmetricOperator::new(2, vec![r(1, 1)]),
        Err(VariationalSweepRefusal::NotSquare {
            expected: 4,
            found: 1
        })
    );
    assert_eq!(
        h().rayleigh_quotient(&[r(1, 1)]),
        Err(VariationalSweepRefusal::LengthMismatch {
            expected: 2,
            found: 1
        })
    );
}

#[test]
fn a_step_certificate_carries_the_grade_of_its_own_discarded_weight() {
    let h = h();
    let (a, b, c) = ([r(1, 1), r(0, 1)], [r(1, 1), r(-1, 2)], [r(1, 1), r(-1, 1)]);
    let s1 = SweepCertificate::admit(&h, &a, &b, r(1, 10)).expect("first sweep");
    let s2 = SweepCertificate::admit(&h, &b, &c, r(1, 20)).expect("second sweep");
    let lossless = SweepCertificate::admit(&h, &a, &a, r(0, 1)).expect("a step that keeps the state");
    assert_eq!(s1.grade().weight(), r(1, 10));
    assert_eq!(s2.grade().weight(), r(1, 20));
    assert_eq!(lossless.grade().weight(), r(0, 1));
    assert_eq!(s1.grade(), TruncationGrade::of_step(r(1, 10)).expect("grade"));
    // The step grades are the summands of the run's grade.
    let run = SweepLedger::of(s1).then(SweepLedger::of(s2)).expect("chain");
    assert_eq!(run.grade(), s1.grade().combine(s2.grade()).expect("sum"));
}

#[test]
fn an_operator_reports_its_order_and_reads_vectors_of_that_length() {
    let one = SymmetricOperator::new(1, vec![r(5, 1)]).expect("1 × 1");
    let three = SymmetricOperator::new(
        3,
        vec![
            r(2, 1), r(1, 1), r(0, 1),
            r(1, 1), r(3, 1), r(1, 2),
            r(0, 1), r(1, 2), r(4, 1),
        ],
    )
    .expect("3 × 3 symmetric");
    assert_eq!((one.order(), h().order(), three.order()), (1, 2, 3));
    assert_eq!(one.rayleigh_quotient(&[r(7, 3)]).expect("R"), r(5, 1));
    // R(e₁) of the 3 × 3 operator is its (0, 0) entry.
    assert_eq!(three.rayleigh_quotient(&[r(1, 1), r(0, 1), r(0, 1)]).expect("R"), r(2, 1));
    assert_eq!(
        three.rayleigh_quotient(&[r(1, 1), r(0, 1)]),
        Err(VariationalSweepRefusal::LengthMismatch {
            expected: three.order(),
            found: 2
        })
    );
}
