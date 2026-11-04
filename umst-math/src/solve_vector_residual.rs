// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A vector residual with its norms and rational interval enclosures beside the scalar residual of
//! [`crate::solve_combinator::unfold`] (cell UNFOLD-VECTOR-RESIDUAL-INTERVAL, six-fibre blueprint §12.6).
//!
//! The components are enclosures of umst-math's own exact carrier ([`crate::exact`]): an exact rational is a point,
//! a float read at the edge is its [`Measured`] enclosure. From them the module encloses
//!
//! - the squared Euclidean norm `Σ rᵢ²` (interval squares, so a component straddling zero contributes from zero);
//! - the Euclidean norm `‖r‖₂`, by integer square roots on the grid `1 / SCALE`: the lower end is rounded down and
//!   the upper end up, so the enclosure holds `√(Σ rᵢ²)` for every point of the component enclosures;
//! - the max norm `‖r‖∞ = maxᵢ |rᵢ|`.
//!
//! The unfold decides convergence on one float. [`VectorResidual::beside`] admits that float as the scalar residual
//! of a named norm only when its exact value lies in that norm's enclosure; otherwise the float and the vector
//! disagree and the refusal says so.

use crate::exact::{
    Enclosure, EnclosureRefusal, Measured, MeasuredRefusal, RatRefusal, Rational, SCALE,
};
use ordered_float::NotNan;

/// Why a vector residual or its scalar pairing is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorResidualRefusal {
    /// The residual has no components, so it has no norm to stand beside a scalar.
    Empty,
    /// A float component or the scalar residual is not finite, or its bound is not finite and non-negative.
    NotFinite(MeasuredRefusal),
    /// The scalar residual lies outside the enclosure of the norm it claims to be.
    ScalarOutsideEnclosure {
        /// The scalar residual, read exactly.
        scalar: Rational,
        /// The norm it claims to be.
        norm: ResidualNorm,
        /// That norm's enclosure.
        enclosure: Enclosure,
    },
    /// Exact rational arithmetic left `i128`.
    Rational(RatRefusal),
    /// An enclosure operation refused.
    Enclosure(EnclosureRefusal),
}

impl From<RatRefusal> for VectorResidualRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Rational(r)
    }
}

impl From<EnclosureRefusal> for VectorResidualRefusal {
    fn from(e: EnclosureRefusal) -> Self {
        Self::Enclosure(e)
    }
}

/// The norm a scalar residual is taken in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ResidualNorm {
    /// `‖r‖₂ = √(Σ rᵢ²)`.
    Euclidean,
    /// `‖r‖∞ = maxᵢ |rᵢ|`.
    Max,
}

/// A vector residual with enclosures of its squared norm, Euclidean norm and max norm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorResidual {
    components: Vec<Enclosure>,
    norm_sq: Enclosure,
    norm: Enclosure,
    max_abs: Enclosure,
}

/// `|x|` over an enclosure: `[0, max(|lo|, |hi|)]` when it straddles zero, else the mirrored interval.
fn abs_enclosure(x: Enclosure) -> Result<Enclosure, VectorResidualRefusal> {
    let (lo, hi) = (x.lo(), x.hi());
    if !lo.is_negative() {
        return Ok(x);
    }
    if !hi.is_positive() {
        return Ok(Enclosure::new(hi.checked_neg()?, lo.checked_neg()?)?);
    }
    Ok(Enclosure::new(Rational::int(0), lo.checked_neg()?.max(hi))?)
}

/// `⌊√n⌋` of the integer part of a non-negative rational, read on the grid: `x · SCALE²` floored.
fn grid_sqrt_floor(x: Rational) -> Result<Rational, VectorResidualRefusal> {
    let scaled = x
        .checked_mul(Rational::int(SCALE))?
        .checked_mul(Rational::int(SCALE))?;
    let n = scaled.floor_to_scale(1)?.num();
    let root = u128::try_from(n).map_err(|_| RatRefusal::Overflow)?.isqrt();
    let root = i128::try_from(root).map_err(|_| RatRefusal::Overflow)?;
    Ok(Rational::new(root, SCALE)?)
}

/// `⌈√(x · SCALE²)⌉ / SCALE`.
fn grid_sqrt_ceil(x: Rational) -> Result<Rational, VectorResidualRefusal> {
    let scaled = x
        .checked_mul(Rational::int(SCALE))?
        .checked_mul(Rational::int(SCALE))?;
    let n = scaled.ceil_to_scale(1)?.num();
    let n_u = u128::try_from(n).map_err(|_| RatRefusal::Overflow)?;
    let root = n_u.isqrt();
    let root = if root.checked_mul(root).ok_or(RatRefusal::Overflow)? < n_u {
        root + 1
    } else {
        root
    };
    let root = i128::try_from(root).map_err(|_| RatRefusal::Overflow)?;
    Ok(Rational::new(root, SCALE)?)
}

impl VectorResidual {
    /// Enclose a residual whose components are given as enclosures.
    ///
    /// # Errors
    /// [`VectorResidualRefusal::Empty`] for no components, and the arithmetic refusals of the enclosures.
    pub fn from_enclosures(components: Vec<Enclosure>) -> Result<Self, VectorResidualRefusal> {
        if components.is_empty() {
            return Err(VectorResidualRefusal::Empty);
        }
        let zero = Enclosure::point(Rational::int(0));
        let mut norm_sq = zero;
        let mut max_lo = Rational::int(0);
        let mut max_hi = Rational::int(0);
        for c in &components {
            norm_sq = norm_sq.add(c.square()?)?;
            let a = abs_enclosure(*c)?;
            max_lo = max_lo.max(a.lo());
            max_hi = max_hi.max(a.hi());
        }
        let norm = Enclosure::new(
            grid_sqrt_floor(norm_sq.lo())?,
            grid_sqrt_ceil(norm_sq.hi())?,
        )?;
        Ok(Self {
            components,
            norm_sq,
            norm,
            max_abs: Enclosure::new(max_lo, max_hi)?,
        })
    }

    /// Enclose an exact residual: each component is a point.
    ///
    /// # Errors
    /// As [`Self::from_enclosures`].
    pub fn from_exact(components: &[Rational]) -> Result<Self, VectorResidualRefusal> {
        Self::from_enclosures(components.iter().copied().map(Enclosure::point).collect())
    }

    /// Enclose a residual computed in floats, each component read exactly with its stated absolute bound.
    ///
    /// # Errors
    /// [`VectorResidualRefusal::NotFinite`] for a non-finite component or bound, and as [`Self::from_enclosures`].
    pub fn from_measured(components: &[Measured<f64>]) -> Result<Self, VectorResidualRefusal> {
        let enclosed: Result<Vec<Enclosure>, MeasuredRefusal> =
            components.iter().map(|m| m.enclose()).collect();
        Self::from_enclosures(enclosed.map_err(VectorResidualRefusal::NotFinite)?)
    }

    /// The component enclosures.
    pub fn components(&self) -> &[Enclosure] {
        &self.components
    }

    /// Enclosure of `Σ rᵢ²`.
    pub fn norm_sq_enclosure(&self) -> Enclosure {
        self.norm_sq
    }

    /// Enclosure of `‖r‖₂`.
    pub fn norm_enclosure(&self) -> Enclosure {
        self.norm
    }

    /// Enclosure of `‖r‖∞`.
    pub fn max_abs_enclosure(&self) -> Enclosure {
        self.max_abs
    }

    /// Enclosure of the named norm.
    pub fn enclosure_of(&self, norm: ResidualNorm) -> Enclosure {
        match norm {
            ResidualNorm::Euclidean => self.norm,
            ResidualNorm::Max => self.max_abs,
        }
    }

    /// Admit the unfold's scalar residual as the `norm` of this vector: its exact value must lie in that norm's
    /// enclosure.
    ///
    /// # Errors
    /// [`VectorResidualRefusal::ScalarOutsideEnclosure`] when it does not, and [`VectorResidualRefusal::NotFinite`]
    /// when the float cannot be read exactly.
    pub fn beside(
        &self,
        scalar: NotNan<f64>,
        norm: ResidualNorm,
    ) -> Result<ScalarBesideVector, VectorResidualRefusal> {
        let read = Measured::new(scalar.into_inner(), 0.0)
            .enclose()
            .map_err(VectorResidualRefusal::NotFinite)?;
        let enclosure = self.enclosure_of(norm);
        if !(enclosure.contains(read.lo()) && enclosure.contains(read.hi())) {
            return Err(VectorResidualRefusal::ScalarOutsideEnclosure {
                scalar: read.lo(),
                norm,
                enclosure,
            });
        }
        Ok(ScalarBesideVector {
            scalar,
            norm,
            enclosure,
        })
    }
}

/// A scalar residual admitted beside its vector: the float lies in the enclosure of the norm it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScalarBesideVector {
    scalar: NotNan<f64>,
    norm: ResidualNorm,
    enclosure: Enclosure,
}

impl ScalarBesideVector {
    /// The scalar residual the unfold decides on.
    pub fn scalar(&self) -> NotNan<f64> {
        self.scalar
    }

    /// The norm it was admitted as.
    pub fn norm(&self) -> ResidualNorm {
        self.norm
    }

    /// The enclosure of that norm, which holds the scalar.
    pub fn enclosure(&self) -> Enclosure {
        self.enclosure
    }
}
