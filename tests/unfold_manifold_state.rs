// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-MANIFOLD-STATE: Cayley retractions stay on SO(2) and SO(3) exactly, transport is an isometry that
//! round-trips, and one step against two half steps meets the stated L5 refinement bound.

use umst_manifold::solve::manifold_state::{
    refinement_defect, ManifoldState, ManifoldStateRefusal, So2, So3,
};
use umst_math::exact::Rational;

fn r(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("rational")
}

fn omegas() -> Vec<Rational> {
    vec![
        r(-3, 1),
        r(-1, 1),
        r(-1, 3),
        r(0, 1),
        r(1, 7),
        r(1, 2),
        r(2, 1),
        r(5, 2),
    ]
}

#[test]
fn so2_retractions_stay_on_the_circle_exactly() {
    let mut x = So2::identity();
    for w in omegas() {
        x = x.retract(&w).expect("retract");
        So2::new(x.cos(), x.sin()).expect("on the circle");
    }
    // ω = 2: v = 1, cay = (0, 1), a quarter turn.
    assert_eq!(
        So2::cayley(r(2, 1)).expect("cay"),
        So2::new(r(0, 1), r(1, 1)).expect("i")
    );
    assert_eq!(
        So2::new(r(1, 1), r(1, 1)),
        Err(ManifoldStateRefusal::NotOnManifold)
    );
}

#[test]
fn so2_refinement_meets_the_l5_bound_over_a_grid_of_tangents() {
    for base in [So2::identity(), So2::cayley(r(3, 4)).expect("base")] {
        for w in omegas() {
            let defect = refinement_defect(&base, &w).expect("defect");
            let bound = So2::refinement_defect_bound(w).expect("bound");
            assert!(defect <= bound, "ω={w}: defect {defect} > bound {bound}");
        }
    }
    // The defect is not zero: one Cayley step and two half steps are different rotations.
    assert!(refinement_defect(&So2::identity(), &r(1, 1))
        .expect("defect")
        .is_positive());
}

#[test]
fn so3_retractions_are_exact_rotations() {
    let tangents = [
        [r(1, 1), r(0, 1), r(0, 1)],
        [r(1, 2), r(-1, 3), r(2, 1)],
        [r(0, 1), r(0, 1), r(0, 1)],
    ];
    let mut x = So3::identity();
    for w in &tangents {
        x = x.retract(w).expect("retract");
        So3::new(x.matrix()).expect("orthogonal with det 1");
    }
    let reflection = [
        [r(-1, 1), r(0, 1), r(0, 1)],
        [r(0, 1), r(1, 1), r(0, 1)],
        [r(0, 1), r(0, 1), r(1, 1)],
    ];
    assert_eq!(
        So3::new(reflection),
        Err(ManifoldStateRefusal::NotOnManifold)
    );
}

#[test]
fn so3_about_one_axis_agrees_with_so2() {
    for w in omegas() {
        let q = So3::cayley(&[r(0, 1), r(0, 1), w]).expect("so3").matrix();
        let p = So2::cayley(w).expect("so2");
        assert_eq!((q[0][0], q[1][0], q[2][2]), (p.cos(), p.sin(), r(1, 1)));
    }
}

#[test]
fn so3_refinement_defect_meets_the_axis_bound() {
    // About a fixed axis SO(3) is SO(2) on the plane and the identity on the axis, so the squared Frobenius chord
    // is twice the SO(2) chord and the bound doubles.
    for w in omegas() {
        let defect = refinement_defect(&So3::identity(), &[w, r(0, 1), r(0, 1)]).expect("defect");
        let bound = So2::refinement_defect_bound(w)
            .expect("bound")
            .checked_mul(r(2, 1))
            .expect("2×");
        assert!(defect <= bound, "ω={w}: {defect} > {bound}");
    }
}

#[test]
fn transport_is_an_isometry_and_round_trips() {
    let a = So3::cayley(&[r(1, 2), r(1, 1), r(-1, 3)]).expect("a");
    let b = So3::cayley(&[r(-2, 1), r(1, 5), r(0, 1)]).expect("b");
    let v = [r(3, 1), r(-1, 2), r(1, 4)];
    let moved = a.transport(&b, &v).expect("transport");
    let norm = |u: &[Rational; 3]| {
        u.iter()
            .try_fold(Rational::int(0), |acc, x| {
                acc.checked_add(x.checked_mul(*x)?)
            })
            .expect("norm")
    };
    assert_eq!(norm(&moved), norm(&v));
    assert_eq!(b.transport(&a, &moved).expect("back"), v);
}
