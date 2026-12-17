// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold step as a composite morphism of the thermodynamic landscape category
//! (`UNFOLD-AS-LANDSCAPE-COMPOSITE`).
//!
//! Composes GENERIC conserving bracket + dissipative solver factors typed by
//! [`umst_algebra::landscape_regime::LandscapeRegime`], verifies factor-level passivity
//! (`dissipation >= 0`), sums total dissipation, and attaches a monotone interval of
//! [`umst_ucrs::observation::UcrsObservedAt`] stamps.

use umst_algebra::landscape_regime::LandscapeRegime;
use umst_math::exact::{RatRefusal, Rational};
use umst_ucrs::observation::UcrsObservedAt;

/// Typed refusal for landscape composite unfold steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LandscapeCompositeRefusal {
    /// A composite step must contain at least one solver factor.
    EmptyFactors,
    /// A factor produced negative dissipation (created energy).
    EnergyCreatingFactor {
        /// Factor name.
        name: String,
        /// Exact negative dissipation.
        dissipation: Rational,
    },
    /// A factor declared a regime different from the composite step's regime.
    RegimeMismatch {
        /// Factor name.
        factor: String,
        /// Composite regime.
        expected: LandscapeRegime,
        /// Factor's declared regime.
        found: LandscapeRegime,
    },
    /// A regime is a typed absence naming its follow-up study cell.
    AbsentRegime {
        /// Absent regime.
        regime: LandscapeRegime,
        /// Follow-up worklist cell ID.
        follow_up_cell: &'static str,
    },
    /// The UCRS interval is missing sequence numbers or non-monotone (`end_seq < start_seq`).
    NonMonotoneUcrsInterval {
        /// Start sequence number.
        start_seq: Option<u64>,
        /// End sequence number.
        end_seq: Option<u64>,
    },
    /// Exact rational arithmetic overflow.
    Arithmetic(RatRefusal),
}

impl From<RatRefusal> for LandscapeCompositeRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Arithmetic(r)
    }
}

/// One solver kernel factor in a GENERIC landscape composite step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositeFactor {
    /// Solver factor identifier (e.g. `thermal`, `mechanical`).
    pub name: String,
    /// Thermodynamic regime required by this factor (`umst_algebra::landscape_regime`).
    pub regime: LandscapeRegime,
    /// Conserving GENERIC bracket work exchange.
    pub conserving_bracket_work: Rational,
    /// Dissipative half contribution (`>= 0` required).
    pub dissipation: Rational,
}

/// Admitted landscape composite unfold step stamped by UCRS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandscapeCompositeStep {
    /// Shared thermodynamic regime of all factors.
    pub regime: LandscapeRegime,
    /// Start UCRS observation stamp.
    pub start_stamp: UcrsObservedAt,
    /// End UCRS observation stamp (`end_stamp.ucrs_seq >= start_stamp.ucrs_seq`).
    pub end_stamp: UcrsObservedAt,
    /// Total conserving bracket work across factors.
    pub net_conserving_work: Rational,
    /// Total non-negative dissipation (`sum_i factor_i.dissipation`).
    pub total_dissipation: Rational,
    /// Number of composed factors.
    pub factor_count: usize,
}

/// Compose GENERIC solver factors into one admissible landscape step under `regime` and
/// monotone UCRS stamps `start_stamp..=end_stamp`.
///
/// # Errors
/// Returns [`LandscapeCompositeRefusal`] on empty factors, absent regime, non-monotone UCRS
/// stamps, regime mismatch, energy-creating factor (`dissipation < 0`), or rational overflow.
pub fn compose_landscape_step(
    regime: LandscapeRegime,
    start_stamp: UcrsObservedAt,
    end_stamp: UcrsObservedAt,
    factors: &[CompositeFactor],
) -> Result<LandscapeCompositeStep, LandscapeCompositeRefusal> {
    if factors.is_empty() {
        return Err(LandscapeCompositeRefusal::EmptyFactors);
    }
    if let Some(cell) = regime.absent_follow_up() {
        return Err(LandscapeCompositeRefusal::AbsentRegime {
            regime,
            follow_up_cell: cell,
        });
    }
    match (start_stamp.ucrs_seq, end_stamp.ucrs_seq) {
        (Some(s), Some(e)) if e >= s => {}
        (s, e) => {
            return Err(LandscapeCompositeRefusal::NonMonotoneUcrsInterval {
                start_seq: s,
                end_seq: e,
            });
        }
    }
    let zero = Rational::int(0);
    let mut total_diss = zero;
    let mut net_work = zero;
    for f in factors {
        if f.regime != regime {
            return Err(LandscapeCompositeRefusal::RegimeMismatch {
                factor: f.name.clone(),
                expected: regime,
                found: f.regime,
            });
        }
        if f.dissipation < zero {
            return Err(LandscapeCompositeRefusal::EnergyCreatingFactor {
                name: f.name.clone(),
                dissipation: f.dissipation,
            });
        }
        total_diss = total_diss.checked_add(f.dissipation)?;
        net_work = net_work.checked_add(f.conserving_bracket_work)?;
    }
    Ok(LandscapeCompositeStep {
        regime,
        start_stamp,
        end_stamp,
        net_conserving_work: net_work,
        total_dissipation: total_diss,
        factor_count: factors.len(),
    })
}
