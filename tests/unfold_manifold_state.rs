// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-MANIFOLD-STATE: Cayley retractions stay on SO(2) and SO(3) exactly, transport is an isometry that
//! round-trips, and one step against two half steps meets the stated L5 refinement bound.
//!
//! The tests that read the crate-private accessors `So2::cos`, `So2::sin`, `So3::matrix` and `So3::transport`
//! run in the module `umst_manifold::solve::manifold_state::tests`.

use umst_manifold::solve::manifold_state::{refinement_defect, ManifoldState, So2, So3};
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
