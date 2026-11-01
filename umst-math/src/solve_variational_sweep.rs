// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Monotone variational energy sweep (cell UNFOLD-VARIATIONAL-SWEEP).

use crate::exact::{Enclosure, Rational};

/// Why a sweep step is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariationalSweepRefusal {
    /// Truncation weight is outside `[0, 1]`.
    WeightOutOfRange,
    /// Energy increased under a monotone sweep.
    EnergyNotMonotone {
        /// Previous energy upper bound.
        before_hi: Rational,
        /// Next energy lower bound.
        after_lo: Rational,
    },
}

/// Rayleigh quotient enclosure for one sweep candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RayleighEnclosure {
    /// Enclosed Rayleigh quotient.
    pub quotient: Enclosure,
}

/// One monotone sweep step with truncation grade in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VariationalSweepStep {
    energy_before: Enclosure,
    energy_after: Enclosure,
    rayleigh: RayleighEnclosure,
    truncation_grade: Rational,
}

impl VariationalSweepStep {
    /// Admit a sweep when energy is monotone (upper before ≥ lower after) and grade ∈ [0, 1].
    pub fn admit(
        energy_before: Enclosure,
        energy_after: Enclosure,
        rayleigh: RayleighEnclosure,
        truncation_grade: Rational,
    ) -> Result<Self, VariationalSweepRefusal> {
        if truncation_grade < Rational::int(0) || Rational::int(1) < truncation_grade {
            return Err(VariationalSweepRefusal::WeightOutOfRange);
        }
        if energy_before.hi() < energy_after.lo() {
            return Err(VariationalSweepRefusal::EnergyNotMonotone {
                before_hi: energy_before.hi(),
                after_lo: energy_after.lo(),
            });
        }
        Ok(Self {
            energy_before,
            energy_after,
            rayleigh,
            truncation_grade,
        })
    }

    /// Energy decrease lower bound: `before.lo − after.hi`.
    pub fn energy_drop(&self) -> Result<Enclosure, crate::exact::RatRefusal> {
        let drop = self.energy_before.lo().checked_sub(self.energy_after.hi())?;
        Ok(Enclosure::point(drop))
    }

    /// Truncation weight grade.
    pub fn truncation_grade(&self) -> Rational {
        self.truncation_grade
    }

    /// Rayleigh enclosure carried by the step.
    pub fn rayleigh(&self) -> RayleighEnclosure {
        self.rayleigh
    }
}
