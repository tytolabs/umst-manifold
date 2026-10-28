// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pins gate conjunction (`max`) vs geometric union (`min`) on a fixed distance pair.

use umst_math::manifold::csg::{gate_conjunction, geometric_intersection, geometric_union, hard_union};

/// Pinned fixture (MATH-CSG-UNION-SIGN-NAMES): `max` and `min` disagree here.
const FIXTURE_A: f64 = 0.3;
const FIXTURE_B: f64 = -0.1;

#[test]
fn gate_conjunction_is_max_on_fixture_pair() {
    let g = gate_conjunction(FIXTURE_A, FIXTURE_B);
    assert_eq!(g.to_bits(), FIXTURE_A.to_bits(), "max selects an operand exactly");
}

#[test]
fn geometric_union_is_min_on_fixture_pair() {
    let u = geometric_union(FIXTURE_A, FIXTURE_B);
    assert_eq!(u.to_bits(), FIXTURE_B.to_bits(), "min selects an operand exactly");
}

#[test]
fn gate_conjunction_and_geometric_union_differ_on_fixture_pair() {
    let g = gate_conjunction(FIXTURE_A, FIXTURE_B);
    let u = geometric_union(FIXTURE_A, FIXTURE_B);
    assert_ne!(g, u);
}

/// EC-089 (workspace/ops/analysis/LOOP_EDGE_CASES_20261021.json): the manifold states inside-negative distances, so
/// the union of a point inside one body (negative) and outside the other (positive) is inside, and the intersection
/// is outside; the legacy name `hard_union` is the gate conjunction (max) and does not denote that union.
#[test]
fn hard_union_sign_matches_the_stated_convention() {
    let inside = FIXTURE_B;
    let outside = FIXTURE_A;
    assert!(inside < 0.0 && outside > 0.0, "fixture: one point inside, one outside");
    assert!(geometric_union(inside, outside) < 0.0, "inside-negative union of inside and outside is inside");
    assert!(geometric_intersection(inside, outside) > 0.0, "inside-negative intersection of inside and outside is outside");
    assert_eq!(hard_union(inside, outside).to_bits(), gate_conjunction(inside, outside).to_bits());
    assert_ne!(hard_union(inside, outside).to_bits(), geometric_union(inside, outside).to_bits());
}
