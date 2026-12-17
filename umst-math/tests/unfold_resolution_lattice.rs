// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold resolution product lattice tests (`RESOLUTION-LATTICE-PRODUCT`).

use umst_math::resolution_lattice::{
    join_strategy, meet_strategy, strategy_rank, ResolutionPoint,
};
use umst_math::solve_combinator::StrategyRung;

#[test]
fn product_lattice_joins_meets_and_partial_order_obey_lattice_laws() {
    let a = ResolutionPoint {
        h_level: 2,
        p_order: 1,
        model_tier: 3,
        field_tier: 0,
        time_tier: 2,
        strategy: StrategyRung::BlockJacobi,
    };
    let b = ResolutionPoint {
        h_level: 1,
        p_order: 3,
        model_tier: 2,
        field_tier: 2,
        time_tier: 1,
        strategy: StrategyRung::GeometricMultigrid,
    };

    let j = a.join(b);
    let m = a.meet(b);
    assert_eq!(j.h_level, 2);
    assert_eq!(j.p_order, 3);
    assert_eq!(j.model_tier, 3);
    assert_eq!(j.field_tier, 2);
    assert_eq!(j.time_tier, 2);
    assert_eq!(j.strategy, StrategyRung::GeometricMultigrid);

    assert_eq!(m.h_level, 1);
    assert_eq!(m.p_order, 1);
    assert_eq!(m.strategy, StrategyRung::BlockJacobi);

    // Commutativity, idempotence, and absorption laws
    assert_eq!(a.join(b), b.join(a));
    assert_eq!(a.meet(b), b.meet(a));
    assert_eq!(a.join(a), a);
    assert_eq!(a.join(a.meet(b)), a);
    let bottom = ResolutionPoint {
        h_level: 0,
        p_order: 0,
        model_tier: 0,
        field_tier: 0,
        time_tier: 0,
        strategy: StrategyRung::Jacobi,
    };
    assert!(bottom.le(m));
    assert!(m.le(a) && m.le(b));
    assert!(a.le(j) && b.le(j));
    assert_eq!(
        join_strategy(StrategyRung::Jacobi, StrategyRung::SparseDirect),
        StrategyRung::SparseDirect
    );
    assert_eq!(
        meet_strategy(StrategyRung::Jacobi, StrategyRung::SparseDirect),
        StrategyRung::Jacobi
    );
    assert!(strategy_rank(StrategyRung::Jacobi) < strategy_rank(StrategyRung::SparseDirect));
}
