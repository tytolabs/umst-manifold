// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Product resolution lattice `H × P × M × F × T × S` with exact joins and `StrategyRung` as the
//! `S` coordinate (`RESOLUTION-LATTICE-PRODUCT`).

use crate::solve_combinator::StrategyRung;

/// One point in the 6-factor resolution product lattice `H × P × M × F × T × S`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolutionPoint {
    /// Mesh refinement level `H` (higher = finer).
    pub h_level: u16,
    /// Polynomial order `P` (higher = richer basis).
    pub p_order: u16,
    /// Model fidelity tier `M` (higher = fuller physics).
    pub model_tier: u16,
    /// Field coupling tier `F` (higher = tighter coupling).
    pub field_tier: u16,
    /// Time-stepping order/refinement `T` (higher = finer/higher-order time step).
    pub time_tier: u16,
    /// Solver strategy coordinate `S` (`StrategyRung`).
    pub strategy: StrategyRung,
}

/// Ordinal rank of a [`StrategyRung`] in the `S` chain (`0..=4`).
#[must_use]
pub const fn strategy_rank(rung: StrategyRung) -> u8 {
    match rung {
        StrategyRung::Jacobi => 0,
        StrategyRung::BlockJacobi => 1,
        StrategyRung::AlgebraicMultigrid => 2,
        StrategyRung::GeometricMultigrid => 3,
        StrategyRung::SparseDirect => 4,
    }
}

/// Join (least upper bound) of two [`StrategyRung`] values in the `S` chain.
#[must_use]
pub const fn join_strategy(a: StrategyRung, b: StrategyRung) -> StrategyRung {
    if strategy_rank(a) >= strategy_rank(b) {
        a
    } else {
        b
    }
}

/// Meet (greatest lower bound) of two [`StrategyRung`] values in the `S` chain.
#[must_use]
pub const fn meet_strategy(a: StrategyRung, b: StrategyRung) -> StrategyRung {
    if strategy_rank(a) <= strategy_rank(b) {
        a
    } else {
        b
    }
}

impl ResolutionPoint {
    /// Bottom element of the product lattice.
    pub const BOTTOM: Self = Self {
        h_level: 0,
        p_order: 0,
        model_tier: 0,
        field_tier: 0,
        time_tier: 0,
        strategy: StrategyRung::Jacobi,
    };

    /// Coordinate-wise join (least upper bound) in `H × P × M × F × T × S`.
    #[must_use]
    pub const fn join(self, other: Self) -> Self {
        Self {
            h_level: if self.h_level >= other.h_level { self.h_level } else { other.h_level },
            p_order: if self.p_order >= other.p_order { self.p_order } else { other.p_order },
            model_tier: if self.model_tier >= other.model_tier { self.model_tier } else { other.model_tier },
            field_tier: if self.field_tier >= other.field_tier { self.field_tier } else { other.field_tier },
            time_tier: if self.time_tier >= other.time_tier { self.time_tier } else { other.time_tier },
            strategy: join_strategy(self.strategy, other.strategy),
        }
    }

    /// Coordinate-wise meet (greatest lower bound) in `H × P × M × F × T × S`.
    #[must_use]
    pub const fn meet(self, other: Self) -> Self {
        Self {
            h_level: if self.h_level <= other.h_level { self.h_level } else { other.h_level },
            p_order: if self.p_order <= other.p_order { self.p_order } else { other.p_order },
            model_tier: if self.model_tier <= other.model_tier { self.model_tier } else { other.model_tier },
            field_tier: if self.field_tier <= other.field_tier { self.field_tier } else { other.field_tier },
            time_tier: if self.time_tier <= other.time_tier { self.time_tier } else { other.time_tier },
            strategy: meet_strategy(self.strategy, other.strategy),
        }
    }

    /// Product partial order `self <= other`.
    #[must_use]
    pub const fn le(self, other: Self) -> bool {
        self.h_level <= other.h_level
            && self.p_order <= other.p_order
            && self.model_tier <= other.model_tier
            && self.field_tier <= other.field_tier
            && self.time_tier <= other.time_tier
            && strategy_rank(self.strategy) <= strategy_rank(other.strategy)
    }
}
