// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lie-group style state with retraction (cell UNFOLD-MANIFOLD-STATE, law L5).

use umst_math::exact::Rational;

/// Why retraction fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifoldStateRefusal {
    /// Tangent vector is too large to retract in one step.
    StepTooLarge,
}

/// SO(2) rotation as `(cos θ, sin θ)` with exact rational angle on the dyadic grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RotationState {
    /// Angle on the grid.
    pub theta: Rational,
}

impl RotationState {
    /// Retract a tangent increment `dθ` (same as group multiply for SO(2)).
    pub fn retract(self, delta: Rational) -> Result<Self, ManifoldStateRefusal> {
        let pi = Rational::new(314_159_265, 100_000_000)
            .map_err(|_| ManifoldStateRefusal::StepTooLarge)?;
        let neg_pi = pi.checked_neg().map_err(|_| ManifoldStateRefusal::StepTooLarge)?;
        if delta < neg_pi || pi < delta {
            return Err(ManifoldStateRefusal::StepTooLarge);
        }
        Ok(Self {
            theta: self
                .theta
                .checked_add(delta)
                .map_err(|_| ManifoldStateRefusal::StepTooLarge)?,
        })
    }

    /// Parallel transport on SO(2) is identity on the angle chart.
    pub fn transport_tangent(self, delta: Rational) -> Result<(Self, Rational), ManifoldStateRefusal> {
        let next = self.retract(delta)?;
        Ok((next, delta))
    }
}
