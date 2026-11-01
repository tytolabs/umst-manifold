// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-STRATEGY-LATTICE-GENERIC.

use umst_math::solve_strategy::{ProblemClass, StrategyRungFor};

#[test]
fn ascent_is_finite_and_monotone_for_each_class() {
    for class in [
        ProblemClass::Newton,
        ProblemClass::GaussNewton,
        ProblemClass::Krylov,
    ] {
        let steps = StrategyRungFor::ascent_steps_from_bottom(class).expect("steps");
        assert_eq!(steps, 4, "five rungs → four escalations");
    }
}

#[test]
fn combinator_rung_maps_at_next_rung() {
    let rung = StrategyRungFor::bottom(ProblemClass::Krylov);
    assert_eq!(
        rung.escalate().expect("next").to_combinator_rung(),
        umst_math::solve_combinator::StrategyRung::BlockJacobi
    );
}
