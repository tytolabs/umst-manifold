// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Generic strategy lattice for unfold (cell UNFOLD-STRATEGY-LATTICE-GENERIC).

use crate::solve_combinator::{CombinatorRefuse, StrategyRung};

/// Problem class for strategy escalation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemClass {
    /// Scalar Newton-type solves.
    Newton,
    /// Nonlinear least squares.
    GaussNewton,
    /// Krylov / iterative family.
    Krylov,
}

/// One rung of the strategy lattice for a problem class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyRungFor {
    /// Point Jacobi.
    Jacobi(ProblemClass),
    /// Block Jacobi.
    BlockJacobi(ProblemClass),
    /// Algebraic multigrid.
    AlgebraicMultigrid(ProblemClass),
    /// Geometric multigrid.
    GeometricMultigrid(ProblemClass),
    /// Sparse direct (top).
    SparseDirect(ProblemClass),
}

impl StrategyRungFor {
    /// Bottom rung for a class.
    pub fn bottom(class: ProblemClass) -> Self {
        Self::Jacobi(class)
    }

    /// Monotone escalation within the same class.
    pub fn escalate(self) -> Option<Self> {
        let class = self.class();
        match self {
            Self::Jacobi(_) => Some(Self::BlockJacobi(class)),
            Self::BlockJacobi(_) => Some(Self::AlgebraicMultigrid(class)),
            Self::AlgebraicMultigrid(_) => Some(Self::GeometricMultigrid(class)),
            Self::GeometricMultigrid(_) => Some(Self::SparseDirect(class)),
            Self::SparseDirect(_) => None,
        }
    }

    /// Problem class this rung belongs to.
    pub fn class(self) -> ProblemClass {
        match self {
            Self::Jacobi(c)
            | Self::BlockJacobi(c)
            | Self::AlgebraicMultigrid(c)
            | Self::GeometricMultigrid(c)
            | Self::SparseDirect(c) => c,
        }
    }

    /// Map to the legacy [`StrategyRung`] used by [`crate::solve_combinator::unfold`].
    pub fn to_combinator_rung(self) -> StrategyRung {
        match self {
            Self::Jacobi(_) => StrategyRung::Jacobi,
            Self::BlockJacobi(_) => StrategyRung::BlockJacobi,
            Self::AlgebraicMultigrid(_) => StrategyRung::AlgebraicMultigrid,
            Self::GeometricMultigrid(_) => StrategyRung::GeometricMultigrid,
            Self::SparseDirect(_) => StrategyRung::SparseDirect,
        }
    }

    /// Ascend until `escalate` returns `None`; the number of strict steps is finite.
    pub fn ascent_steps_from_bottom(class: ProblemClass) -> Result<usize, CombinatorRefuse> {
        let mut rung = Self::bottom(class);
        let mut steps = 0usize;
        while let Some(next) = rung.escalate() {
            rung = next;
            steps += 1;
        }
        Ok(steps)
    }
}
