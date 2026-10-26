// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! LOOP_EDGE EC-089: gate `hard_union` alias matches stated max convention before SEM composition.

use umst_math::manifold::csg::{gate_conjunction, geometric_union, hard_union};

const FIXTURE_A: f64 = 0.3;
const FIXTURE_B: f64 = -0.1;

#[test]
fn hard_union_sign_matches_the_stated_convention() {
    let via_alias = hard_union(FIXTURE_A, FIXTURE_B);
    let via_gate = gate_conjunction(FIXTURE_A, FIXTURE_B);
    let via_geom = geometric_union(FIXTURE_A, FIXTURE_B);
    assert!((via_alias - FIXTURE_A.max(FIXTURE_B)).abs() < 1e-15);
    assert_eq!(via_alias, via_gate);
    assert_ne!(via_alias, via_geom);
}
