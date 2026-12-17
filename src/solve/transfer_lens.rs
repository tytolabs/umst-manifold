// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Admissible transfer lens with graded transfer defect (`TRANSFER-LENS-ADMISSIBLE`, Law L-A).
//!
//! Consumes `umst_math::solve_lax_discretisation` (`DiscretisationRefusal`, `LaxDiscretised`,
//! `RefinementWitness`, `EventLedger`) to project coarse-to-fine transfers onto an admissible
//! set while certifying the graded transfer defect.

use umst_math::solve_lax_discretisation::{
    check_refinement, DiscretisationRefusal, EventLedger, LaxDiscretised, RefinementWitness,
    StampedCellEvent,
};

/// Graded transfer defect produced by [`TransferLens::transfer`].
#[derive(Debug, Clone, PartialEq)]
pub struct TransferDefect {
    /// Projected admissible value.
    pub projected_value: f64,
    /// Projection shift `|projected - raw|`.
    pub projection_defect: f64,
    /// Refinement witness comparing coarse and fine [`LaxDiscretised`] states.
    pub witness: RefinementWitness,
}

/// Admissibility-projecting transfer lens over a closed admissible interval `[min_val, max_val]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferLens {
    /// Lower admissible bound.
    pub min_val: f64,
    /// Upper admissible bound.
    pub max_val: f64,
}

impl TransferLens {
    /// Construct a validated [`TransferLens`].
    pub fn new(min_val: f64, max_val: f64) -> Result<Self, DiscretisationRefusal> {
        if !min_val.is_finite() || !max_val.is_finite() || min_val > max_val {
            return Err(DiscretisationRefusal::InvalidNonNegativeQuantity);
        }
        Ok(Self { min_val, max_val })
    }

    /// Project a scalar onto `[self.min_val, self.max_val]` and return `(projected, defect)`.
    pub fn project_admissible(&self, value: f64) -> Result<(f64, f64), DiscretisationRefusal> {
        if !value.is_finite() {
            return Err(DiscretisationRefusal::InvalidNonNegativeQuantity);
        }
        let projected = if value < self.min_val {
            self.min_val
        } else if value > self.max_val {
            self.max_val
        } else {
            value
        };
        Ok((projected, (projected - value).abs()))
    }

    /// Transfer from `coarse` to `fine`, verify refinement via [`check_refinement`], project onto
    /// the admissible domain, and append a stamped transfer event to `ledger`.
    pub fn transfer(
        &self,
        coarse: &LaxDiscretised<f64>,
        fine: &LaxDiscretised<f64>,
        cell_id: u64,
        time_level: u64,
        ledger: &mut EventLedger,
    ) -> Result<TransferDefect, DiscretisationRefusal> {
        let witness = check_refinement(coarse, fine)?;
        let (projected_value, projection_defect) = self.project_admissible(fine.value)?;
        let event = StampedCellEvent {
            cell_id,
            time_level,
            grade: fine.grade,
        };
        ledger.record(event);
        Ok(TransferDefect {
            projected_value,
            projection_defect,
            witness,
        })
    }
}
