// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Adaptive fold blackbox functor: black-boxing of linear passive sub-diagrams with the Baez-Fong
//! functor law (`FOLD-BLACKBOX-FUNCTOR`, Law L-C).

use core::fmt;

/// A linear passive 1-port conductance element `G >= 0` (`I = G * V`, power `G * V^2 >= 0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PassiveSubdiagram {
    /// Effective boundary conductance `G >= 0` (siemens / linear admittance).
    pub conductance: f64,
}

/// Black-boxed boundary relation `I = boundary_conductance * V` obtained by eliminating internal
/// nodes via Schur complement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlackboxRelation {
    /// Schur-complement boundary conductance `G_eff >= 0`.
    pub boundary_conductance: f64,
}

/// Typed refusals for passive sub-diagram construction and black-boxing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlackboxRefusal {
    /// Conductance must be finite and non-negative (passive).
    NonPassiveConductance(f64),
    /// Series composition of two open circuits (`G_a + G_b == 0`) has zero conductance; negative inputs refused.
    InvalidComposition,
}

impl fmt::Display for BlackboxRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonPassiveConductance(g) => write!(f, "conductance {g} is not passive (>= 0, finite)"),
            Self::InvalidComposition => write!(f, "invalid passive sub-diagram composition"),
        }
    }
}

impl std::error::Error for BlackboxRefusal {}

impl PassiveSubdiagram {
    /// Construct a validated passive sub-diagram with conductance `g >= 0`.
    pub fn new(conductance: f64) -> Result<Self, BlackboxRefusal> {
        if !conductance.is_finite() || conductance < 0.0 {
            return Err(BlackboxRefusal::NonPassiveConductance(conductance));
        }
        Ok(Self { conductance })
    }

    /// Parallel composition of two passive sub-diagrams: `G_par = G_a + G_b`.
    pub fn compose_parallel(self, other: Self) -> Result<Self, BlackboxRefusal> {
        Self::new(self.conductance + other.conductance)
    }

    /// Series composition of two passive sub-diagrams: `G_ser = (G_a * G_b) / (G_a + G_b)`
    /// (zero when both are open circuits).
    pub fn compose_series(self, other: Self) -> Result<Self, BlackboxRefusal> {
        let denom = self.conductance + other.conductance;
        if !denom.is_finite() || denom < 0.0 {
            return Err(BlackboxRefusal::InvalidComposition);
        }
        if denom == 0.0 {
            return Ok(Self { conductance: 0.0 });
        }
        Self::new((self.conductance * other.conductance) / denom)
    }

    /// Apply the black-box functor mapping a passive sub-diagram to its boundary relation.
    #[must_use]
    pub const fn blackbox(self) -> BlackboxRelation {
        BlackboxRelation {
            boundary_conductance: self.conductance,
        }
    }
}

impl BlackboxRelation {
    /// Parallel composition directly in the category of boundary relations.
    pub fn compose_parallel(self, other: Self) -> Result<Self, BlackboxRefusal> {
        let g = self.boundary_conductance + other.boundary_conductance;
        if !g.is_finite() || g < 0.0 {
            return Err(BlackboxRefusal::NonPassiveConductance(g));
        }
        Ok(Self {
            boundary_conductance: g,
        })
    }

    /// Series composition directly in the category of boundary relations.
    pub fn compose_series(self, other: Self) -> Result<Self, BlackboxRefusal> {
        let denom = self.boundary_conductance + other.boundary_conductance;
        if !denom.is_finite() || denom < 0.0 {
            return Err(BlackboxRefusal::InvalidComposition);
        }
        if denom == 0.0 {
            return Ok(Self {
                boundary_conductance: 0.0,
            });
        }
        let g = (self.boundary_conductance * other.boundary_conductance) / denom;
        if !g.is_finite() || g < 0.0 {
            return Err(BlackboxRefusal::NonPassiveConductance(g));
        }
        Ok(Self {
            boundary_conductance: g,
        })
    }
}
