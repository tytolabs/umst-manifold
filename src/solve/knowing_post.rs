// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Posting `Converged` [`Atlas`] outcomes' bits and Landauer floor to the Knowing fibre
//! (`UNFOLD-KNOWING-POST`, six-fibre blueprint §12.6).

use core::fmt;

use umst_math::solve_combinator::landauer_step_joules;

use crate::solve::atlas::Atlas;

/// One Knowing-fibre posting emitted by a converged [`Atlas`] solve.
#[derive(Debug, Clone, PartialEq)]
pub struct KnowingPostEntry {
    /// Number of cover cells in the converged atlas section.
    pub cell_count: usize,
    /// Total free energy of the converged atlas section.
    pub atlas_free_energy: f64,
    /// Information gained in bits (`>= 0`).
    pub bits: f64,
    /// Operating temperature in kelvin (`> 0`).
    pub temperature_k: f64,
    /// Landauer energy floor `bits * k_B * T * ln(2)` in joules.
    pub landauer_floor_joules: f64,
}

/// Append-only Knowing-fibre ledger collecting converged atlas postings.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KnowingLedger {
    entries: Vec<KnowingPostEntry>,
}

/// Typed refusals for Knowing-fibre posting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KnowingPostRefusal {
    /// Bits must be finite and non-negative.
    InvalidBits(f64),
    /// Temperature must be finite and strictly positive.
    InvalidTemperature(f64),
    /// Measured energy spend fell below the Landauer floor.
    BelowLandauerFloor {
        /// Measured spend in joules.
        measured_joules: f64,
        /// Required Landauer floor in joules.
        floor_joules: f64,
    },
}

impl fmt::Display for KnowingPostRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBits(b) => write!(f, "invalid bits {b} (must be finite and >= 0)"),
            Self::InvalidTemperature(t) => write!(f, "invalid temperature {t} K (must be > 0)"),
            Self::BelowLandauerFloor {
                measured_joules,
                floor_joules,
            } => write!(
                f,
                "measured energy {measured_joules} J below Landauer floor {floor_joules} J"
            ),
        }
    }
}

impl std::error::Error for KnowingPostRefusal {}

impl KnowingLedger {
    /// Create an empty Knowing-fibre ledger.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Post a converged [`Atlas`] outcome's bits and Landauer floor into the ledger.
    pub fn post_converged<S: Clone>(
        &mut self,
        atlas: &Atlas<S>,
        bits: f64,
        temperature_k: f64,
        measured_joules: f64,
    ) -> Result<KnowingPostEntry, KnowingPostRefusal> {
        if !bits.is_finite() || bits <= 0.0 {
            return Err(KnowingPostRefusal::InvalidBits(bits));
        }
        if !temperature_k.is_finite() || temperature_k <= 0.0 {
            return Err(KnowingPostRefusal::InvalidTemperature(temperature_k));
        }
        let t_nn = ordered_float::NotNan::new(temperature_k)
            .map_err(|_| KnowingPostRefusal::InvalidTemperature(temperature_k))?;
        let b_nn = ordered_float::NotNan::new(bits)
            .map_err(|_| KnowingPostRefusal::InvalidBits(bits))?;
        let floor_spent = landauer_step_joules(t_nn, b_nn)
            .map_err(|_| KnowingPostRefusal::InvalidTemperature(temperature_k))?;
        let floor = floor_spent
            .ucrs_ledger_joules()
            .map_err(|_| KnowingPostRefusal::InvalidTemperature(temperature_k))?
            .into_inner();
        if !measured_joules.is_finite() || measured_joules < floor {
            return Err(KnowingPostRefusal::BelowLandauerFloor {
                measured_joules,
                floor_joules: floor,
            });
        }
        let entry = KnowingPostEntry {
            cell_count: atlas.section().cells.len(),
            atlas_free_energy: atlas.section().total_free_energy(),
            bits,
            temperature_k,
            landauer_floor_joules: floor,
        };
        self.entries.push(entry.clone());
        Ok(entry)
    }

    /// Total bits posted across all converged atlas solves.
    #[must_use]
    pub fn total_bits(&self) -> f64 {
        self.entries.iter().map(|e| e.bits).sum()
    }

    /// Total Landauer floor joules posted across all converged atlas solves.
    #[must_use]
    pub fn total_landauer_floor_joules(&self) -> f64 {
        self.entries.iter().map(|e| e.landauer_floor_joules).sum()
    }

    /// Number of recorded postings.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no postings have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
