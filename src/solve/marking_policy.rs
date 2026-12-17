// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Bits-per-joule adaptive marking policy (`MARKING-POLICY-BITS-PER-JOULE`, Laws L-F, L-G).
//!
//! Ranks candidate cells by measured `bits / joule`, selects marking sets via bulk (Dorfler) with
//! hysteresis delegating to [`umst_algebra::refine_or_coarsen::refine_or_coarsen`], quantile, or
//! z-score rules, and partitions selected cells into conflict-free independent-set rounds.

use core::fmt;

use umst_algebra::refine_or_coarsen::{refine_or_coarsen, Decision, RefineInput, RefineRefusal};

/// Candidate cell evaluated by [`MarkingPolicy`].
#[derive(Debug, Clone, PartialEq)]
pub struct MarkingCandidate {
    /// Cell identifier.
    pub cell_id: u64,
    /// Measured information gain in bits (non-negative).
    pub bits: f64,
    /// Measured energy cost in joules (strictly positive).
    pub joules: f64,
    /// Adjacency neighbor cell identifiers for independent-set coloring.
    pub neighbors: Vec<u64>,
}

impl MarkingCandidate {
    /// Bits per joule score (`bits / joules`).
    #[must_use]
    pub fn bits_per_joule(&self) -> f64 {
        self.bits / self.joules
    }
}

/// Marking selection rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkingPolicy {
    /// Dorfler bulk marking capturing `theta in (0, 1]` of total bits-per-joule score.
    Bulk {
        /// Bulk fraction in `(0, 1]`.
        theta: f64,
    },
    /// Top quantile fraction `q in (0, 1]` of ranked candidates.
    Quantile {
        /// Quantile fraction in `(0, 1]`.
        q: f64,
    },
    /// Candidates whose bits-per-joule exceeds `mean + z * std`.
    ZScore {
        /// Standard-deviation threshold `z >= 0`.
        z: f64,
    },
}

/// Recorded outcome row for a marked cell.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkingOutcomeRow {
    /// Cell identifier.
    pub cell_id: u64,
    /// Independent-set round index (`0, 1, ...`).
    pub round: usize,
    /// Measured bits-per-joule score.
    pub bits_per_joule: f64,
}

/// Typed refusals for [`MarkingPolicy`] evaluation.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkingRefusal {
    /// Candidate carried non-positive or non-finite energy cost.
    InvalidJoules(u64),
    /// Candidate carried negative or non-finite bits.
    InvalidBits(u64),
    /// Policy parameter outside valid domain.
    InvalidPolicyParameter(f64),
    /// Underlying `umst_algebra::refine_or_coarsen` refused the hysteresis input.
    HysteresisRefused(RefineRefusal),
}

impl fmt::Display for MarkingRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJoules(id) => write!(f, "cell {id} has non-positive or non-finite joules"),
            Self::InvalidBits(id) => write!(f, "cell {id} has negative or non-finite bits"),
            Self::InvalidPolicyParameter(v) => write!(f, "invalid marking policy parameter {v}"),
            Self::HysteresisRefused(r) => write!(f, "hysteresis refine_or_coarsen refused: {r:?}"),
        }
    }
}

impl std::error::Error for MarkingRefusal {}

/// Delegate bulk hysteresis decision to [`umst_algebra::refine_or_coarsen::refine_or_coarsen`].
pub fn hysteresis_decision(input: &RefineInput) -> Result<Decision, MarkingRefusal> {
    refine_or_coarsen(input).map_err(MarkingRefusal::HysteresisRefused)
}

/// Rank candidates by descending `bits_per_joule` and select according to `policy`.
pub fn select_by(
    candidates: &[MarkingCandidate],
    policy: MarkingPolicy,
) -> Result<Vec<MarkingCandidate>, MarkingRefusal> {
    for c in candidates {
        if !c.joules.is_finite() || c.joules <= 0.0 {
            return Err(MarkingRefusal::InvalidJoules(c.cell_id));
        }
        if !c.bits.is_finite() || c.bits < 0.0 {
            return Err(MarkingRefusal::InvalidBits(c.cell_id));
        }
    }
    let mut ranked = candidates.to_vec();
    ranked.sort_by(|a, b| {
        b.bits_per_joule()
            .total_cmp(&a.bits_per_joule())
            .then_with(|| a.cell_id.cmp(&b.cell_id))
    });
    if ranked.is_empty() {
        return Ok(Vec::new());
    }

    match policy {
        MarkingPolicy::Bulk { theta } => {
            if !theta.is_finite() || theta <= 0.0 || theta > 1.0 {
                return Err(MarkingRefusal::InvalidPolicyParameter(theta));
            }
            let total: f64 = ranked.iter().map(MarkingCandidate::bits_per_joule).sum();
            let target = theta * total;
            let mut acc = 0.0;
            let mut selected = Vec::new();
            for c in ranked {
                selected.push(c.clone());
                acc += c.bits_per_joule();
                if acc >= target {
                    break;
                }
            }
            Ok(selected)
        }
        MarkingPolicy::Quantile { q } => {
            if !q.is_finite() || q <= 0.0 || q > 1.0 {
                return Err(MarkingRefusal::InvalidPolicyParameter(q));
            }
            let keep = ((ranked.len() as f64) * q).ceil() as usize;
            let keep_nonempty = if keep == 0 { 1 } else { keep.min(ranked.len()) };
            ranked.truncate(keep_nonempty);
            Ok(ranked)
        }
        MarkingPolicy::ZScore { z } => {
            if !z.is_finite() || z < 0.0 {
                return Err(MarkingRefusal::InvalidPolicyParameter(z));
            }
            let n = ranked.len() as f64;
            let mean = ranked.iter().map(MarkingCandidate::bits_per_joule).sum::<f64>() / n;
            let var = ranked
                .iter()
                .map(|c| {
                    let d = c.bits_per_joule() - mean;
                    d * d
                })
                .sum::<f64>()
                / n;
            let threshold = mean + z * var.sqrt();
            Ok(ranked
                .into_iter()
                .filter(|c| c.bits_per_joule() >= threshold)
                .collect())
        }
    }
}

/// Partition selected candidates into greedy conflict-free independent-set rounds.
#[must_use]
pub fn independent_set_rounds(selected: &[MarkingCandidate]) -> Vec<MarkingOutcomeRow> {
    let mut remaining: Vec<MarkingCandidate> = selected.to_vec();
    let mut rows = Vec::with_capacity(selected.len());
    let mut round = 0_usize;

    while !remaining.is_empty() {
        let mut round_ids: Vec<u64> = Vec::new();
        let mut next_remaining = Vec::new();
        for c in remaining {
            let conflicts = c.neighbors.iter().any(|n| round_ids.contains(n));
            if conflicts {
                next_remaining.push(c);
            } else {
                round_ids.push(c.cell_id);
                rows.push(MarkingOutcomeRow {
                    cell_id: c.cell_id,
                    round,
                    bits_per_joule: c.bits_per_joule(),
                });
            }
        }
        remaining = next_remaining;
        round += 1;
    }
    rows
}
