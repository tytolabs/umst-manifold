// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one enclosure of the ecosystem: a closed interval `[lo, hi]` of exact [`Rational`]s with `lo ≤ hi`, an
//! illegal reversed interval being unrepresentable (every constructor checks the order).
//!
//! Two families of operations, named apart: the exact ones (`checked_add`, `div_positive`, `glue`) return the exact
//! result, and the outward ones (`add`, `sub`, `mul`, `mul_scalar`, `square`, `div`) round each endpoint outward to
//! the grid `1 / SCALE` so that endpoints stay small; either way the result contains every value the operands admit
//! (enclosure soundness under + and ×, `unfold.error_chain`: `mem_add`, and the laws of
//! EXACT-ENCLOSURE-LAWS-IN-FOUR-LANGUAGES). A decision against a threshold ([`Enclosure::decide`]) is a total function
//! of the endpoints: when it is not [`Decision::Straddles`] it holds for every point of the enclosure, so two points
//! of one enclosure never decide differently, on any target.
//!
//! `umst_math::local_gravity::interval::RatInterval`, `umst_math::stats::RatInterval`,
//! `umst_algebra::interval_dominance::RatInterval` and `umst_model_core::Interval` are re-exports of this type.

use core::cmp::Ordering;
use core::fmt;

use super::rational::{RatRefusal, Rational};

/// Endpoints of the outward operations are rounded to multiples of `1 / SCALE` (Policy: a resolution choice that
/// keeps every product of two grid values inside `i128` for the magnitudes the gates use).
pub const SCALE: i128 = 1_000_000_000_000;

/// A refused enclosure operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnclosureRefusal {
    /// `lo > hi`: the pair is not an enclosure.
    Inverted {
        /// Lower end.
        lo: Rational,
        /// Upper end.
        hi: Rational,
    },
    /// A value that must be strictly positive is not: a divisor, a logarithm argument or a narrowing width.
    NonPositive(Rational),
    /// Exact arithmetic refused.
    Arithmetic(RatRefusal),
}

impl From<RatRefusal> for EnclosureRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Arithmetic(r)
    }
}

impl fmt::Display for EnclosureRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inverted { lo, hi } => write!(f, "interval [{lo}, {hi}] is inverted"),
            Self::NonPositive(x) => write!(f, "{x} is not positive"),
            Self::Arithmetic(r) => write!(f, "{r}"),
        }
    }
}

/// A closed interval `[lo, hi]` of exact rationals with `lo ≤ hi`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Enclosure {
    lo: Rational,
    hi: Rational,
}

/// Two estimates of one quantity with no common point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Disagreement {
    /// One estimate.
    pub left: Enclosure,
    /// The other estimate.
    pub right: Enclosure,
}

/// The decision of an enclosure against a threshold `θ`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Decision {
    /// `hi < θ`: every point of the enclosure lies below the threshold.
    Below,
    /// `θ ≤ lo`: every point of the enclosure lies at or above the threshold.
    AtOrAbove,
    /// `lo < θ ≤ hi`: points of the enclosure fall on both sides; the enclosure is too wide to decide.
    Straddles,
}

/// The hull of four candidates, each rounded outward before any comparison.
fn hull(values: [Rational; 4]) -> Result<Enclosure, EnclosureRefusal> {
    let mut lo = values[0].floor_to_scale(SCALE)?;
    let mut hi = values[0].ceil_to_scale(SCALE)?;
    for v in &values[1..] {
        let (f, c) = (v.floor_to_scale(SCALE)?, v.ceil_to_scale(SCALE)?);
        lo = lo.min(f);
        hi = hi.max(c);
    }
    Enclosure::new(lo, hi)
}

impl Enclosure {
    /// `[lo, hi]`.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Inverted`] when `lo > hi`.
    pub fn new(lo: Rational, hi: Rational) -> Result<Self, EnclosureRefusal> {
        if lo > hi {
            Err(EnclosureRefusal::Inverted { lo, hi })
        } else {
            Ok(Self { lo, hi })
        }
    }

    /// `[lo, hi]` from any two values that convert to [`Rational`] (the constructor name of
    /// `umst_algebra::interval_dominance`).
    ///
    /// # Errors
    /// [`EnclosureRefusal::Inverted`] when `lo > hi`.
    pub fn try_new<A: Into<Rational>>(lo: A, hi: A) -> Result<Self, EnclosureRefusal> {
        Self::new(lo.into(), hi.into())
    }

    /// `[lo, hi]` for endpoints fixed at compile time: `None` for a reversed pair, or one whose ends are too large
    /// to order by cross-multiplication in `i128`.
    #[must_use]
    pub(crate) const fn pinned(lo: Rational, hi: Rational) -> Option<Self> {
        // Exact order of two pinned endpoints: `lo.num · hi.den ≤ hi.num · lo.den`, checked without overflow.
        match (lo.num().checked_mul(hi.den()), hi.num().checked_mul(lo.den())) {
            (Some(a), Some(b)) if a <= b => Some(Self { lo, hi }),
            _ => None,
        }
    }

    /// The degenerate interval `[x, x]`.
    #[must_use]
    pub const fn point(x: Rational) -> Self {
        Self { lo: x, hi: x }
    }

    /// Lower end.
    #[must_use]
    pub const fn lo(self) -> Rational {
        self.lo
    }

    /// Upper end.
    #[must_use]
    pub const fn hi(self) -> Rational {
        self.hi
    }

    /// `hi − lo`.
    ///
    /// # Errors
    /// [`RatRefusal`] when the difference leaves the range.
    pub fn width(&self) -> Result<Rational, RatRefusal> {
        self.hi.checked_sub(self.lo)
    }

    /// `true` when `x` lies in the enclosure.
    #[must_use]
    pub fn contains(&self, x: Rational) -> bool {
        self.lo <= x && x <= self.hi
    }

    /// `true` when `other` lies inside `self` (monotone refinement: every point of `other` is a point of `self`).
    #[must_use]
    pub fn encloses(&self, other: &Self) -> bool {
        self.lo <= other.lo && other.hi <= self.hi
    }

    /// `true` when the two enclosures share a point.
    #[must_use]
    pub fn meets(&self, other: &Self) -> bool {
        self.lo.max(other.lo) <= self.hi.min(other.hi)
    }

    /// Gluing in the information order: the intersection, a refinement of both.
    ///
    /// # Errors
    /// [`Disagreement`] when the enclosures share no point.
    pub fn glue(&self, other: &Self) -> Result<Self, Box<Disagreement>> {
        if !self.meets(other) {
            return Err(Box::new(Disagreement {
                left: *self,
                right: *other,
            }));
        }
        // The two share a point, so the greater lower end lies at or below the lesser upper end.
        Ok(Self {
            lo: self.lo.max(other.lo),
            hi: self.hi.min(other.hi),
        })
    }

    /// The decision of every point of the enclosure against `threshold` (decision invariance: a decision that is
    /// not [`Decision::Straddles`] is the decision of each point).
    #[must_use]
    // pub(crate) until its first production reader, a gate cell (GATE-EXACT-ADMISSION), restores pub with it.
    #[cfg_attr(not(test), expect(dead_code, reason = "first production reader: GATE-EXACT-ADMISSION"))]
    pub(crate) fn decide(&self, threshold: Rational) -> Decision {
        if self.hi < threshold {
            Decision::Below
        } else if threshold <= self.lo {
            Decision::AtOrAbove
        } else {
            Decision::Straddles
        }
    }

    /// Exact sum `[a + c, b + d]`.
    ///
    /// # Errors
    /// [`RatRefusal`] when an end leaves the range.
    pub fn checked_add(&self, other: &Self) -> Result<Self, RatRefusal> {
        Ok(Self {
            lo: self.lo.checked_add(other.lo)?,
            hi: self.hi.checked_add(other.hi)?,
        })
    }

    /// Exact product of two non-negative enclosures, `[a · c, b · d]`.
    ///
    /// # Errors
    /// [`EnclosureRefusal::NonPositive`] when a lower end is negative; [`EnclosureRefusal::Arithmetic`] on overflow.
    // pub(crate) until its first production reader, LANDAUER-300K-ENCLOSED-ACROSS-TARGETS, restores pub with it.
    pub(crate) fn checked_mul_nonneg(&self, other: &Self) -> Result<Self, EnclosureRefusal> {
        for e in [self.lo, other.lo] {
            if e.is_negative() {
                return Err(EnclosureRefusal::NonPositive(e));
            }
        }
        Ok(Self {
            lo: self.lo.checked_mul(other.lo)?,
            hi: self.hi.checked_mul(other.hi)?,
        })
    }

    /// Exact quotient by a positive rational, `[lo / d, hi / d]`.
    ///
    /// # Errors
    /// [`EnclosureRefusal::NonPositive`] for `d ≤ 0`; [`EnclosureRefusal::Arithmetic`] on overflow.
    pub fn div_positive(&self, d: Rational) -> Result<Self, EnclosureRefusal> {
        if !d.is_positive() {
            return Err(EnclosureRefusal::NonPositive(d));
        }
        Ok(Self {
            lo: self.lo.checked_div(d)?,
            hi: self.hi.checked_div(d)?,
        })
    }

    /// The enclosure with each end rounded outward to the grid `1 / SCALE`.
    fn outward(lo: Rational, hi: Rational) -> Result<Self, EnclosureRefusal> {
        Self::new(lo.floor_to_scale(SCALE)?, hi.ceil_to_scale(SCALE)?)
    }

    /// An enclosure around the float `x` of half-width `radius`, read through [`super::Measured::enclose`] and
    /// rounded outward to the grid `1e-9`.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Arithmetic`] for a non-finite input, a negative radius or an endpoint out of range.
    pub fn around_f64(x: f64, radius: f64) -> Result<Self, EnclosureRefusal> {
        const GRID: i128 = 1_000_000_000;
        let e = super::Measured::new(x, radius)
            .enclose()
            .map_err(|_| EnclosureRefusal::Arithmetic(RatRefusal::Overflow))?;
        Self::new(e.lo.floor_to_scale(GRID)?, e.hi.ceil_to_scale(GRID)?)
    }

    /// `self + other`, rounded outward.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Arithmetic`] when an intermediate leaves `i128`.
    pub fn add(self, other: Self) -> Result<Self, EnclosureRefusal> {
        Self::outward(self.lo.checked_add(other.lo)?, self.hi.checked_add(other.hi)?)
    }

    /// `self - other`, rounded outward.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Arithmetic`] when an intermediate leaves `i128`.
    pub fn sub(self, other: Self) -> Result<Self, EnclosureRefusal> {
        Self::outward(self.lo.checked_sub(other.hi)?, self.hi.checked_sub(other.lo)?)
    }

    /// `self · other`, the hull of the four end products, rounded outward.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Arithmetic`] when an intermediate leaves `i128`.
    pub fn mul(self, other: Self) -> Result<Self, EnclosureRefusal> {
        hull([
            self.lo.checked_mul(other.lo)?,
            self.lo.checked_mul(other.hi)?,
            self.hi.checked_mul(other.lo)?,
            self.hi.checked_mul(other.hi)?,
        ])
    }

    /// `k · self` for an exact scalar, rounded outward.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Arithmetic`] when an intermediate leaves `i128`.
    pub fn mul_scalar(self, k: Rational) -> Result<Self, EnclosureRefusal> {
        self.mul(Self::point(k))
    }

    /// `{x² : x ∈ self}`, rounded outward (zero is the lower end when the enclosure straddles zero).
    ///
    /// # Errors
    /// [`EnclosureRefusal::Arithmetic`] when an intermediate leaves `i128`.
    pub fn square(self) -> Result<Self, EnclosureRefusal> {
        let (l2, h2) = (self.lo.checked_mul(self.lo)?, self.hi.checked_mul(self.hi)?);
        if self.lo.sign() != Ordering::Greater && self.hi.sign() != Ordering::Less {
            Self::outward(Rational::ZERO, l2.max(h2))
        } else {
            hull([l2, h2, l2, h2])
        }
    }

    /// `self / divisor` for a divisor enclosure strictly above zero, rounded outward.
    ///
    /// # Errors
    /// [`EnclosureRefusal::NonPositive`] unless `divisor.lo > 0`; [`EnclosureRefusal::Arithmetic`] otherwise.
    pub fn div(self, divisor: Self) -> Result<Self, EnclosureRefusal> {
        if !divisor.lo.is_positive() {
            return Err(EnclosureRefusal::NonPositive(divisor.lo));
        }
        hull([
            self.lo.checked_div(divisor.lo)?,
            self.lo.checked_div(divisor.hi)?,
            self.hi.checked_div(divisor.lo)?,
            self.hi.checked_div(divisor.hi)?,
        ])
    }

    /// Whether `self ⊆ other`.
    ///
    /// # Errors
    /// None: the order is total. The `Result` keeps the earlier signature.
    pub fn is_subset_of(self, other: Self) -> Result<bool, EnclosureRefusal> {
        Ok(other.encloses(&self))
    }

    /// Whether `self ∩ other = ∅`.
    ///
    /// # Errors
    /// None: the order is total. The `Result` keeps the earlier signature.
    pub fn is_disjoint_from(self, other: Self) -> Result<bool, EnclosureRefusal> {
        Ok(!self.meets(&other))
    }
}

impl fmt::Display for Enclosure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", self.lo, self.hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn a_decision_over_two_points_of_one_enclosure_agrees() {
        let e = Enclosure::new(q(1, 3), q(1, 2)).unwrap_or_else(|e| panic!("{e}"));
        for theta in [q(1, 4), q(1, 3), q(2, 5), q(1, 2), q(3, 5)] {
            let d = e.decide(theta);
            for x in [q(1, 3), q(5, 12), q(1, 2)] {
                assert!(e.contains(x));
                match d {
                    Decision::Below => assert!(x < theta),
                    Decision::AtOrAbove => assert!(theta <= x),
                    Decision::Straddles => {}
                }
            }
        }
        assert_eq!(e.decide(q(3, 5)), Decision::Below);
        assert_eq!(e.decide(q(1, 3)), Decision::AtOrAbove);
        assert_eq!(e.decide(q(2, 5)), Decision::Straddles);
        // A refinement keeps the decision of the coarser enclosure.
        let fine = Enclosure::new(q(2, 5), q(9, 20)).unwrap_or_else(|e| panic!("{e}"));
        assert!(e.encloses(&fine));
        assert_eq!(fine.decide(q(3, 5)), Decision::Below);
    }

    #[test]
    fn the_nonnegative_product_is_exact_and_refuses_a_negative_end() {
        let (a, b) = (
            Enclosure::new(q(1, 2), q(1, 1)).unwrap_or_else(|e| panic!("{e}")),
            Enclosure::new(q(2, 1), q(3, 1)).unwrap_or_else(|e| panic!("{e}")),
        );
        assert_eq!(a.checked_mul_nonneg(&b), Enclosure::new(q(1, 1), q(3, 1)));
        let neg = Enclosure::new(q(-1, 1), q(1, 1)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(neg.checked_mul_nonneg(&a), Err(EnclosureRefusal::NonPositive(q(-1, 1))));
    }
}
