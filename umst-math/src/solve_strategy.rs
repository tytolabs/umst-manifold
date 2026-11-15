// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The strategy lattice of [`crate::solve_combinator::unfold`], generic over problem classes (cell
//! UNFOLD-STRATEGY-LATTICE-GENERIC, six-fibre blueprint §12.6).
//!
//! A [`StrategyLattice`] is a finite chain: a bottom rung, an escalation that raises the rank by exactly one, and a
//! height that bounds the rank. A solve that only escalates therefore escalates at most `HEIGHT` times, whatever the
//! problem class (finite monotone ascent). Three classes carry a chain:
//!
//! - [`StrategyRung`], the preconditioner ladder of a linear (Krylov) solve, is the chain the combinator already runs;
//! - [`NewtonRung`]: a full Newton step, then a backtracking line search, then a trust region, the globalisations of
//!   Nocedal and Wright, *Numerical Optimization*, 2nd ed., 2006, chapters 3 and 4, each rung converging from a wider set of starting points than the one below (Definition);
//! - [`GaussNewtonRung`]: Gauss–Newton, then Levenberg–Marquardt, then full Newton on the least-squares objective
//!   (second-order terms restored for large residuals), Nocedal and Wright 2006, chapter 10 (Definition).
//!
//! [`ClassRung`] is their disjoint union: escalation stays inside a class. [`rung_in`] is the monotone map from the
//! combinator's chain onto any lattice of height at most the combinator's, so [`lattice_step`] lets a step of any
//! class run under `unfold` today: the combinator's escalation becomes a non-decreasing walk in the class lattice
//! that reaches its top.

use crate::solve_combinator::{CombinatorRefuse, StrategyRung};

/// A finite chain of solve strategies with monotone escalation.
pub trait StrategyLattice: Copy + Eq + core::fmt::Debug {
    /// Strict escalations from the bottom rung to the top rung.
    const HEIGHT: u32;

    /// The bottom rung.
    fn bottom() -> Self;

    /// Position in the chain: 0 at the bottom, [`Self::HEIGHT`] at the top.
    fn rank(self) -> u32;

    /// The next rung, or `None` at the top.
    fn escalate(self) -> Option<Self>;
}

/// Why a strategy lattice breaks its laws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyLatticeRefusal {
    /// The bottom rung does not have rank 0.
    BottomNotRankZero {
        /// Rank found at the bottom.
        rank: u32,
    },
    /// An escalation did not raise the rank by exactly one.
    EscalationNotUnitStep {
        /// Rank before.
        from: u32,
        /// Rank after.
        to: u32,
    },
    /// The chain ended below [`StrategyLattice::HEIGHT`] or climbed past it.
    HeightMismatch {
        /// The declared height.
        declared: u32,
        /// The rank where escalation stopped, or the first rank past the declared height.
        reached: u32,
    },
}

/// The whole chain from the bottom, checked against the lattice laws: rank 0 at the bottom, each escalation one
/// rank up, and the top at exactly `HEIGHT`. The walk takes at most `HEIGHT + 1` escalations, so a defective
/// implementation is refused rather than looped on.
///
/// # Errors
/// The [`StrategyLatticeRefusal`] naming the first broken law.
pub fn ascent<L: StrategyLattice>() -> Result<Vec<L>, StrategyLatticeRefusal> {
    let bottom = L::bottom();
    if bottom.rank() != 0 {
        return Err(StrategyLatticeRefusal::BottomNotRankZero {
            rank: bottom.rank(),
        });
    }
    let mut chain = vec![bottom];
    let mut rung = bottom;
    while let Some(next) = rung.escalate() {
        let (from, to) = (rung.rank(), next.rank());
        if from.checked_add(1) != Some(to) {
            return Err(StrategyLatticeRefusal::EscalationNotUnitStep { from, to });
        }
        if to > L::HEIGHT {
            return Err(StrategyLatticeRefusal::HeightMismatch {
                declared: L::HEIGHT,
                reached: to,
            });
        }
        chain.push(next);
        rung = next;
    }
    if rung.rank() != L::HEIGHT {
        return Err(StrategyLatticeRefusal::HeightMismatch {
            declared: L::HEIGHT,
            reached: rung.rank(),
        });
    }
    Ok(chain)
}

impl StrategyLattice for StrategyRung {
    const HEIGHT: u32 = 4;

    fn bottom() -> Self {
        Self::Jacobi
    }

    fn rank(self) -> u32 {
        match self {
            Self::Jacobi => 0,
            Self::BlockJacobi => 1,
            Self::AlgebraicMultigrid => 2,
            Self::GeometricMultigrid => 3,
            Self::SparseDirect => 4,
        }
    }

    fn escalate(self) -> Option<Self> {
        StrategyRung::escalate(self)
    }
}

/// Globalisation ladder of a Newton solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NewtonRung {
    /// The full Newton step.
    FullStep,
    /// Newton direction with a backtracking (Armijo) line search.
    LineSearch,
    /// Trust-region step (dogleg or exact subproblem).
    TrustRegion,
}

impl StrategyLattice for NewtonRung {
    const HEIGHT: u32 = 2;

    fn bottom() -> Self {
        Self::FullStep
    }

    fn rank(self) -> u32 {
        match self {
            Self::FullStep => 0,
            Self::LineSearch => 1,
            Self::TrustRegion => 2,
        }
    }

    fn escalate(self) -> Option<Self> {
        match self {
            Self::FullStep => Some(Self::LineSearch),
            Self::LineSearch => Some(Self::TrustRegion),
            Self::TrustRegion => None,
        }
    }
}

/// Ladder of a nonlinear least-squares solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GaussNewtonRung {
    /// Gauss–Newton (first-order model of the residual).
    GaussNewton,
    /// Levenberg–Marquardt (damped Gauss–Newton).
    LevenbergMarquardt,
    /// Full Newton on the least-squares objective, second-order residual terms restored.
    FullNewton,
}

impl StrategyLattice for GaussNewtonRung {
    const HEIGHT: u32 = 2;

    fn bottom() -> Self {
        Self::GaussNewton
    }

    fn rank(self) -> u32 {
        match self {
            Self::GaussNewton => 0,
            Self::LevenbergMarquardt => 1,
            Self::FullNewton => 2,
        }
    }

    fn escalate(self) -> Option<Self> {
        match self {
            Self::GaussNewton => Some(Self::LevenbergMarquardt),
            Self::LevenbergMarquardt => Some(Self::FullNewton),
            Self::FullNewton => None,
        }
    }
}

/// The problem class a solve belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProblemClass {
    /// Nonlinear equations solved by Newton's method.
    Newton,
    /// Nonlinear least squares.
    GaussNewton,
    /// Linear systems solved by a preconditioned Krylov method.
    Krylov,
}

/// A rung of the disjoint union of the class chains; escalation stays inside its class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassRung {
    /// A Newton-class rung.
    Newton(NewtonRung),
    /// A least-squares-class rung.
    GaussNewton(GaussNewtonRung),
    /// A Krylov-class rung.
    Krylov(StrategyRung),
}

impl ClassRung {
    /// The bottom rung of `class`.
    pub fn bottom(class: ProblemClass) -> Self {
        match class {
            ProblemClass::Newton => Self::Newton(NewtonRung::bottom()),
            ProblemClass::GaussNewton => Self::GaussNewton(GaussNewtonRung::bottom()),
            ProblemClass::Krylov => Self::Krylov(<StrategyRung as StrategyLattice>::bottom()),
        }
    }

    /// The class of this rung.
    pub fn class(self) -> ProblemClass {
        match self {
            Self::Newton(_) => ProblemClass::Newton,
            Self::GaussNewton(_) => ProblemClass::GaussNewton,
            Self::Krylov(_) => ProblemClass::Krylov,
        }
    }

    /// Height of the class chain.
    #[cfg(test)]
    pub(crate) fn height(class: ProblemClass) -> u32 {
        match class {
            ProblemClass::Newton => NewtonRung::HEIGHT,
            ProblemClass::GaussNewton => GaussNewtonRung::HEIGHT,
            ProblemClass::Krylov => <StrategyRung as StrategyLattice>::HEIGHT,
        }
    }

    /// Rank inside the class chain.
    #[cfg(test)]
    pub(crate) fn rank(self) -> u32 {
        match self {
            Self::Newton(r) => r.rank(),
            Self::GaussNewton(r) => r.rank(),
            Self::Krylov(r) => StrategyLattice::rank(r),
        }
    }

    /// The next rung of the same class, or `None` at the class top.
    pub fn escalate(self) -> Option<Self> {
        match self {
            Self::Newton(r) => r.escalate().map(Self::Newton),
            Self::GaussNewton(r) => r.escalate().map(Self::GaussNewton),
            Self::Krylov(r) => StrategyLattice::escalate(r).map(Self::Krylov),
        }
    }
}

/// The rung of `L` at rank `min(rank(r), L::HEIGHT)`: a monotone map from the combinator chain onto `L`, onto
/// whenever `L::HEIGHT` is at most the combinator's height.
///
/// # Errors
/// The [`StrategyLatticeRefusal`] of [`ascent`] when `L` breaks its laws.
pub fn rung_in<L: StrategyLattice>(r: StrategyRung) -> Result<L, StrategyLatticeRefusal> {
    let chain = ascent::<L>()?;
    let at = StrategyLattice::rank(r).min(L::HEIGHT) as usize;
    chain
        .get(at)
        .copied()
        .ok_or(StrategyLatticeRefusal::HeightMismatch {
            declared: L::HEIGHT,
            reached: at as u32,
        })
}

/// Lift a step written against the lattice `L` to the step signature of [`crate::solve_combinator::unfold`]: the
/// combinator's rung is mapped by [`rung_in`], so the combinator's monotone escalation drives `L` monotonically.
/// The chain of `L` is checked once, here, so the lifted step itself cannot meet a broken lattice.
///
/// # Errors
/// The [`StrategyLatticeRefusal`] of [`ascent`] when `L` breaks its laws.
pub fn lattice_step<L, S, F>(
    mut step: F,
) -> Result<impl FnMut(&S, StrategyRung) -> Result<S, CombinatorRefuse>, StrategyLatticeRefusal>
where
    L: StrategyLattice,
    F: FnMut(&S, L) -> Result<S, CombinatorRefuse>,
{
    let chain = ascent::<L>()?;
    let top = chain.len() - 1;
    Ok(move |state: &S, rung: StrategyRung| {
        let at = (StrategyLattice::rank(rung) as usize).min(top);
        step(state, chain[at])
    })
}

#[cfg(test)]
mod tests {
    //! The cell's test that reads the crate-private `ClassRung::rank` and `ClassRung::height`; the other tests run
    //! in `tests/unfold_strategy_lattice.rs`.

    use super::{ClassRung, ProblemClass};

    #[test]
    fn class_escalation_stays_in_class_and_ends_at_the_class_height() {
        for class in [
            ProblemClass::Newton,
            ProblemClass::GaussNewton,
            ProblemClass::Krylov,
        ] {
            let mut rung = ClassRung::bottom(class);
            let mut steps = 0_u32;
            while let Some(next) = rung.escalate() {
                assert_eq!(next.class(), class);
                assert_eq!(next.rank(), rung.rank() + 1);
                rung = next;
                steps += 1;
            }
            assert_eq!(steps, ClassRung::height(class));
        }
    }
}
