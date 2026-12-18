// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Balanced MSDF hierarchy with material channels, Mix coarsening, and 2:1 mortar flux
//! conservation (`MSDF-HIERARCHY-MATERIAL-FIELD`).

use thiserror::Error;

use crate::exact::Rational;
use crate::manifold::multichannel::MaterialChannelId;
use crate::manifold::ResolutionLevel;

/// Criterion that triggers octree refinement of an MSDF node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefinementCriterion {
    /// Interface box test: `|distance| <= half_extent`.
    InterfaceBox,
    /// Material volume-fraction gradient exceeds threshold.
    FractionGradient,
    /// Explicit residual mark on the cell.
    ResidualMark,
}

/// One node of the balanced MSDF material-field octree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MsdfNode {
    /// Octree resolution level of this node.
    pub level: ResolutionLevel,
    /// Exact rational signed distance at cell centre.
    pub distance: Rational,
    /// Exact rational cell half-extent.
    pub half_extent: Rational,
    /// Active material channel identifier.
    pub material: MaterialChannelId,
    /// Exact rational volume fraction in `[0, 1]`.
    pub volume_fraction: Rational,
    /// Residual mark flag for adaptive refinement.
    pub residual_marked: bool,
}

impl MsdfNode {
    /// Check whether this node should refine under `InterfaceBox`, `FractionGradient` (against
    /// `neighbor_fraction` and `grad_threshold`), or `ResidualMark`.
    ///
    /// # Errors
    /// Returns [`MsdfRefusal::ArithmeticOverflow`] on exact rational overflow.
    pub fn needs_refinement(
        &self,
        neighbor_fraction: Rational,
        grad_threshold: Rational,
    ) -> Result<Option<RefinementCriterion>, MsdfRefusal> {
        let abs_d = if self.distance.num() < 0 {
            let neg = self
                .distance
                .num()
                .checked_neg()
                .ok_or(MsdfRefusal::ArithmeticOverflow)?;
            Rational::new(neg, self.distance.den())
                .map_err(|_| MsdfRefusal::ArithmeticOverflow)?
        } else {
            self.distance
        };
        if abs_d <= self.half_extent {
            return Ok(Some(RefinementCriterion::InterfaceBox));
        }
        let diff = self
            .volume_fraction
            .checked_sub(neighbor_fraction)
            .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;
        let abs_diff = if diff.num() < 0 {
            let neg = diff
                .num()
                .checked_neg()
                .ok_or(MsdfRefusal::ArithmeticOverflow)?;
            Rational::new(neg, diff.den()).map_err(|_| MsdfRefusal::ArithmeticOverflow)?
        } else {
            diff
        };
        if abs_diff > grad_threshold {
            return Ok(Some(RefinementCriterion::FractionGradient));
        }
        if self.residual_marked {
            return Ok(Some(RefinementCriterion::ResidualMark));
        }
        Ok(None)
    }
}

/// Coarsen `children` (8 octree siblings at `level + 1`) into a single parent node at `level`
/// via exact rational `Mix` averaging of distance and volume fraction.
///
/// # Errors
/// Returns [`MsdfRefusal::InvalidChildCount`] if `children.len() != 8`,
/// [`MsdfRefusal::ZeroLevelCoarsen`] if child level is `0`, or [`MsdfRefusal::ArithmeticOverflow`].
pub fn coarsen_by_mix(children: &[MsdfNode]) -> Result<MsdfNode, MsdfRefusal> {
    if children.len() != 8 {
        return Err(MsdfRefusal::InvalidChildCount {
            expected: 8,
            got: children.len(),
        });
    }
    let child_bits = children[0].level.bits;
    if child_bits == 0 {
        return Err(MsdfRefusal::ZeroLevelCoarsen);
    }
    let mut sum_dist = Rational::int(0);
    let mut sum_frac = Rational::int(0);
    for c in children {
        if c.level.bits != child_bits {
            return Err(MsdfRefusal::UnbalancedLevels {
                left: child_bits,
                right: c.level.bits,
            });
        }
        sum_dist = sum_dist
            .checked_add(c.distance)
            .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;
        sum_frac = sum_frac
            .checked_add(c.volume_fraction)
            .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;
    }
    let eight = Rational::int(8);
    let avg_dist = sum_dist
        .checked_div(eight)
        .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;
    let avg_frac = sum_frac
        .checked_div(eight)
        .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;
    let parent_half = children[0]
        .half_extent
        .checked_mul(Rational::int(2))
        .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;

    Ok(MsdfNode {
        level: ResolutionLevel {
            bits: child_bits - 1,
        },
        distance: avg_dist,
        half_extent: parent_half,
        material: children[0].material,
        volume_fraction: avg_frac,
        residual_marked: false,
    })
}

/// Check the 2:1 balance invariant across a list of adjacent `(left, right)` octree node levels.
///
/// # Errors
/// Returns [`MsdfRefusal::UnbalancedLevels`] if any adjacent pair differs by more than 1 level.
pub fn check_two_to_one_balance(adjacent_levels: &[(ResolutionLevel, ResolutionLevel)]) -> Result<(), MsdfRefusal> {
    for &(l, r) in adjacent_levels {
        if l.bits.abs_diff(r.bits) > 1 {
            return Err(MsdfRefusal::UnbalancedLevels {
                left: l.bits,
                right: r.bits,
            });
        }
    }
    Ok(())
}

/// 2:1 hanging-face mortar pairing one coarse parent face flux with its four fine child face fluxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HangingFaceMortar {
    /// Exact rational flux across the coarse parent face.
    pub parent_flux: Rational,
    /// Exact rational fluxes across the four fine child sub-faces.
    pub child_fluxes: [Rational; 4],
}

impl HangingFaceMortar {
    /// Verify exact rational flux conservation `sum(child_fluxes) == parent_flux`.
    ///
    /// # Errors
    /// Returns [`MsdfRefusal::FluxNotConserved`] when the child sum disagrees with `parent_flux`,
    /// or [`MsdfRefusal::ArithmeticOverflow`] on `i128` overflow.
    pub fn verify_conservation(&self) -> Result<(), MsdfRefusal> {
        let mut sum = Rational::int(0);
        for f in self.child_fluxes {
            sum = sum
                .checked_add(f)
                .map_err(|_| MsdfRefusal::ArithmeticOverflow)?;
        }
        if sum != self.parent_flux {
            return Err(MsdfRefusal::FluxNotConserved {
                parent_flux: self.parent_flux,
                child_sum: sum,
            });
        }
        Ok(())
    }
}

/// Typed refusals of the MSDF hierarchy and mortar conservation checks.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum MsdfRefusal {
    /// Coarsening requires exactly 8 sibling octree children.
    #[error("expected {expected} octree children for Mix coarsening, got {got}")]
    InvalidChildCount {
        /// Expected count (8).
        expected: usize,
        /// Provided count.
        got: usize,
    },
    /// Cannot coarsen a node already at level 0.
    #[error("cannot coarsen node at resolution level 0")]
    ZeroLevelCoarsen,
    /// Adjacent octree nodes violated the 2:1 level balance invariant.
    #[error("unbalanced adjacent octree levels: {left} vs {right}")]
    UnbalancedLevels {
        /// Left node resolution bits.
        left: u8,
        /// Right node resolution bits.
        right: u8,
    },
    /// Exact rational flux across a 2:1 hanging face was not conserved.
    #[error("2:1 hanging face flux not conserved: parent={parent_flux:?}, child_sum={child_sum:?}")]
    FluxNotConserved {
        /// Coarse parent face flux.
        parent_flux: Rational,
        /// Sum of the four fine child fluxes.
        child_sum: Rational,
    },
    /// Exact rational arithmetic overflowed `i128`.
    #[error("exact rational arithmetic overflowed i128")]
    ArithmeticOverflow,
}
