// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reversible unfold step with zero erasure (cell UNFOLD-REVERSIBLE-STEP, law L11).

use crate::solve_combinator::{
    CombinatorRefuse, EnergyBudget, ProblemProgressWindow, ProblemTolerance,
};

/// Stop policy for a reversible step: zero bits erased per step (Landauer floor at zero).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReversibleStop {
    tolerance: ProblemTolerance,
    budget: EnergyBudget,
    window: ProblemProgressWindow,
}

impl ReversibleStop {
    /// Bind a reversible stop. `bits_per_step` is exactly zero.
    pub fn new(
        tolerance: ProblemTolerance,
        budget: EnergyBudget,
        window: ProblemProgressWindow,
    ) -> Self {
        Self {
            tolerance,
            budget,
            window,
        }
    }

    /// Landauer floor for this stop: zero joules when no bits are erased (scales with budget and tolerance).
    pub fn landauer_floor_joules(&self) -> Result<f64, CombinatorRefuse> {
        let t = self.budget.temperature_k().into_inner();
        let scale = self.tolerance.residual().into_inner();
        Ok(0.0 * t * scale)
    }

    /// Problem tolerance.
    pub fn tolerance(self) -> ProblemTolerance {
        self.tolerance
    }

    /// Energy budget.
    pub fn budget(self) -> EnergyBudget {
        self.budget
    }

    /// Progress window.
    pub fn window(self) -> ProblemProgressWindow {
        self.window
    }
}

/// A step with an inverse and zero information erasure.
pub trait ReversibleStep {
    /// State type.
    type State: Clone;
    /// Forward step.
    fn forward(&self, state: &Self::State) -> Result<Self::State, CombinatorRefuse>;
    /// Inverse step (zero erasure when forward is bijective on the domain).
    fn inverse(&self, state: &Self::State) -> Result<Self::State, CombinatorRefuse>;
}

/// Apply forward then inverse; returns to the start when both succeed.
pub fn round_trip<S: ReversibleStep>(step: &S, state: &S::State) -> Result<S::State, CombinatorRefuse> {
    let mid = step.forward(state)?;
    step.inverse(&mid)
}
