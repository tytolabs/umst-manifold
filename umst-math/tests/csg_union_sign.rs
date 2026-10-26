// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pins gate conjunction (`max`) vs geometric union (`min`) on a fixed distance pair.

use umst_math::manifold::csg::{gate_conjunction, geometric_union};

/// Pinned fixture (MATH-CSG-UNION-SIGN-NAMES): `max` and `min` disagree here.
const FIXTURE_A: f64 = 0.3;
const FIXTURE_B: f64 = -0.1;

#[test]
fn gate_conjunction_is_max_on_fixture_pair() {
    let g = gate_conjunction(FIXTURE_A, FIXTURE_B);
    assert!((g - FIXTURE_A.max(FIXTURE_B)).abs() < 1e-15);
}

#[test]
fn geometric_union_is_min_on_fixture_pair() {
    let u = geometric_union(FIXTURE_A, FIXTURE_B);
    assert!((u - FIXTURE_A.min(FIXTURE_B)).abs() < 1e-15);
}

#[test]
fn gate_conjunction_and_geometric_union_differ_on_fixture_pair() {
    let g = gate_conjunction(FIXTURE_A, FIXTURE_B);
    let u = geometric_union(FIXTURE_A, FIXTURE_B);
    assert_ne!(g, u);
}
