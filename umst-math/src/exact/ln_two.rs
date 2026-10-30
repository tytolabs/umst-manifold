// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! ln 2 and k_B on the exact carrier, pinned from the umst-constants rows.
//!
//! [`LnTwoEnclosure::PINNED`] is `[ln2_lo, ln2_hi]` of the rows `logTwoEnclosureLower` and `logTwoEnclosureUpper`
//! (`[6931471803 / 10^10, 108304247 / 156250000]`, proved in Lean by `log_two_mem_enclosure`, formal row
//! `culture.meanLive_le_of_enclosure`), read from `umst_constants::ROWS` at compile time: a change of the proved
//! endpoints changes the binary. [`LnTwoEnclosure::series`] is the tighter enclosure of the series
//! `ln 2 = Σ_{k≥1} 1 / (k · 2^k)` (48 terms over 10^15 with floor and ceiling sums and the tail bound
//! `1 / ((n + 1) 2^n)`), an integer computation; it lies inside the pinned enclosure (a unit test of this module), so
//! every point of it inherits the proof. [`BOLTZMANN`] is `k_B` of the row `boltzmann` (exact by the 2019 SI).
//!
//! The enclosure is generic in its endpoint carrier ([`RationalEndpoint`]) so that `umst_algebra::ln_two::LnTwoEnclosure`
//! is this type at the algebra's `i64` rational (`LnTwoEnclosure<Rat>`), one definition, until that rational retires
//! into [`Rational`] (ALGEBRA-CONSUMES-UMST-MATH-EXACT-RAT).

use super::enclosure::{Enclosure, EnclosureRefusal};
use super::rational::{RatRefusal, Rational};

/// Denominator of the series sums.
pub const LN_TWO_SCALE: i64 = 1_000_000_000_000_000;
/// Series terms summed before the tail bound.
pub const LN_TWO_TERMS: u32 = 48;
/// The width bound of the series enclosure (Policy): `upper − lower ≤ 1 / LN_TWO_MAX_WIDTH_DEN`.
pub const LN_TWO_MAX_WIDTH_DEN: i64 = 1_000_000_000_000;
/// Evidence of the series enclosure (constant form **Derived**).
pub const LN_TWO_DERIVATION: &str =
    "Derived: ln 2 = sum_{k>=1} 1/(k 2^k), 48 terms over 10^15 with floor/ceiling sums and tail bound 1/((n+1) 2^n)";

/// The `umst_constants::ROWS` row `id`, found at compile time; `None` when the table has no such row.
const fn row(id: &str) -> Option<umst_constants::Row> {
    let rows = umst_constants::ROWS;
    let mut i = 0;
    while i < rows.len() {
        if str_eq(rows[i].id, id) {
            return Some(rows[i]);
        }
        i += 1;
    }
    None
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The exact rational of a constants row, `None` when the row is absent or its decimal pair is not a rational.
const fn row_rational(id: &str) -> Option<Rational> {
    match row(id) {
        Some(r) => Rational::from_decimal_strs(r.exact_num, r.exact_den),
        None => None,
    }
}

/// The compile-time pins, read from umst-constants. Each `const _: () = assert!(…)` below is evaluated by the
/// compiler: a row that is absent or does not read as a rational fails the build, so the `None` arms of the public
/// constants are never taken and no pinned value is a default.
const BOLTZMANN_PIN: Option<Rational> = row_rational("boltzmann");
const TEN_30: i128 = 1_000_000_000_000_000_000_000_000_000_000;
const BOLTZMANN_QJ_PIN: Option<Rational> = match BOLTZMANN_PIN {
    Some(k) if k.num() <= i128::MAX / TEN_30 => Rational::pinned_ratio(k.num() * TEN_30, k.den()),
    _ => None,
};
const LN_TWO_PIN: Option<Enclosure> = match (row_rational("logTwoEnclosureLower"), row_rational("logTwoEnclosureUpper")) {
    (Some(lo), Some(hi)) => Enclosure::pinned(lo, hi),
    _ => None,
};
const _: () = assert!(BOLTZMANN_PIN.is_some(), "umst_constants::ROWS has no exact boltzmann row");
const _: () = assert!(BOLTZMANN_QJ_PIN.is_some(), "k_B in quectojoules per kelvin leaves i128");
const _: () = assert!(LN_TWO_PIN.is_some(), "the ln 2 enclosure rows are absent, unreadable or reversed");

/// `k_B` in J/K, exact by the 2019 SI: the `boltzmann` row of umst-constants.
pub const BOLTZMANN: Rational = match BOLTZMANN_PIN {
    Some(k) => k,
    None => Rational::ZERO,
};

/// `k_B` in quectojoules (10^-30 J) per kelvin, `BOLTZMANN · 10^30`: an integer, so products with a temperature and
/// the ln 2 enclosure stay inside `i128`.
// pub(crate) until its first production reader, LANDAUER-300K-ENCLOSED-ACROSS-TARGETS, restores pub with it.
pub(crate) const BOLTZMANN_QUECTOJOULES_PER_KELVIN: Rational = match BOLTZMANN_QJ_PIN {
    Some(k) => k,
    None => Rational::ZERO,
};

/// Why a pair of rationals is not an acceptable ln 2 enclosure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LnTwoRefuse {
    /// `lower > upper`.
    Empty,
    /// The `f64` edge value `LN_2` (within 2^-53 of ln 2) lies outside `(lower, upper)`.
    ExcludesEdgeValue,
    /// `upper − lower` exceeds `1 / LN_TWO_MAX_WIDTH_DEN`.
    TooWide,
    /// The width or its scaling left the `i128` range, so the width bound was not decided.
    Arithmetic(RatRefusal),
}

/// An exact rational endpoint carrier: its reduced parts in `i128` and the inverse, refused when out of its range.
pub trait RationalEndpoint: Copy + PartialOrd {
    /// The carrier's refusal; an `i128` overflow of the kernel converts into it.
    type Refusal: From<RatRefusal>;
    /// `(num, den)` in lowest terms with `den > 0`.
    fn parts(self) -> (i128, i128);
    /// The carrier value `num / den`.
    ///
    /// # Errors
    /// The carrier's refusal when `num / den` is out of its range or `den = 0`.
    fn from_parts(num: i128, den: i128) -> Result<Self, Self::Refusal>;
}

impl RationalEndpoint for Rational {
    type Refusal = RatRefusal;
    fn parts(self) -> (i128, i128) {
        (self.num(), self.den())
    }
    fn from_parts(num: i128, den: i128) -> Result<Self, RatRefusal> {
        Rational::new(num, den)
    }
}

fn exact<R: RationalEndpoint>(r: R) -> Result<Rational, RatRefusal> {
    let (n, d) = r.parts();
    Rational::new(n, d)
}

/// A claimed rational enclosure `[lower, upper]` of ln 2, judged by [`LnTwoEnclosure::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LnTwoEnclosure<R = Rational> {
    /// Lower end, at most ln 2.
    pub lower: R,
    /// Upper end, at least ln 2.
    pub upper: R,
}

/// Exact order of a positive finite `f64` against a non-negative rational; `None` when undecided.
fn cmp_positive_f64(x: f64, r: Rational) -> Option<core::cmp::Ordering> {
    if !(x.is_finite() && x > 0.0) || r.is_negative() {
        return None;
    }
    let e = match super::Measured::new(x, 0.0).enclose() {
        Ok(e) => e,
        Err(_) => return None,
    };
    // A float finer than the grid 2^-126 is enclosed by two grid points; the order is decided only when both agree.
    let (a, b) = (e.lo().cmp(&r), e.hi().cmp(&r));
    (a == b).then_some(a)
}

impl LnTwoEnclosure<Rational> {
    /// The proved enclosure of the umst-constants rows `logTwoEnclosureLower` and `logTwoEnclosureUpper`.
    // pub(crate) until its first production reader, LANDAUER-300K-ENCLOSED-ACROSS-TARGETS, restores pub with it.
    #[cfg_attr(not(test), expect(dead_code, reason = "first production reader: LANDAUER-300K-ENCLOSED-ACROSS-TARGETS"))]
    pub(crate) const PINNED: Self = match LN_TWO_PIN {
        Some(e) => Self {
            lower: e.lo(),
            upper: e.hi(),
        },
        None => Self {
            lower: Rational::ZERO,
            upper: Rational::ZERO,
        },
    };

    /// The enclosure of the series (see the module documentation) at [`LN_TWO_TERMS`] over [`LN_TWO_SCALE`],
    /// accepted by [`LnTwoEnclosure::check`] before it is returned.
    ///
    /// # Errors
    /// As [`LnTwoEnclosure::series_with`] (none for the constants above).
    pub fn series() -> Result<Self, LnTwoRefuse> {
        Self::series_with(LN_TWO_TERMS, LN_TWO_SCALE)
    }

    /// The series enclosure of `terms` terms over the denominator `scale`, computed in integers (floor sums below,
    /// ceiling sums and the tail bound `1 / ((terms + 1) 2^terms)` above), then judged by [`LnTwoEnclosure::check`]:
    /// an enclosure the check refuses never leaves this function.
    ///
    /// # Errors
    /// [`LnTwoRefuse::Arithmetic`] when a term denominator or a sum leaves `i128` or `scale` is zero; otherwise the
    /// refusal of [`LnTwoEnclosure::check`] (`TooWide` for too few terms or too coarse a scale, `Empty` or
    /// `ExcludesEdgeValue` for a negative scale).
    pub fn series_with(terms: u32, scale: i64) -> Result<Self, LnTwoRefuse> {
        let overflow = LnTwoRefuse::Arithmetic(RatRefusal::Overflow);
        let d = i128::from(scale);
        // floor(d / t) and ceil(d / t) for t > 0, without forming d + t − 1.
        let floor_ceil = |t: i128| -> Result<(i128, i128), LnTwoRefuse> {
            let q = d.checked_div_euclid(t).ok_or(overflow)?;
            let r = d.checked_rem_euclid(t).ok_or(overflow)?;
            Ok((q, if r == 0 { q } else { q.checked_add(1).ok_or(overflow)? }))
        };
        let pow2 = |n: u32| 2_i128.checked_pow(n).ok_or(overflow);
        let (mut lower, mut upper) = (0_i128, 0_i128);
        for k in 1..=terms {
            let term_den = i128::from(k).checked_mul(pow2(k)?).ok_or(overflow)?;
            let (lo, hi) = floor_ceil(term_den)?;
            lower = lower.checked_add(lo).ok_or(overflow)?;
            upper = upper.checked_add(hi).ok_or(overflow)?;
        }
        let tail_den = i128::from(terms).checked_add(1).ok_or(overflow)?.checked_mul(pow2(terms)?).ok_or(overflow)?;
        upper = upper.checked_add(floor_ceil(tail_den)?.1).ok_or(overflow)?;
        let e = Self {
            lower: Rational::new(lower, d).map_err(LnTwoRefuse::Arithmetic)?,
            upper: Rational::new(upper, d).map_err(LnTwoRefuse::Arithmetic)?,
        };
        e.check()?;
        Ok(e)
    }
}

impl<R: RationalEndpoint> LnTwoEnclosure<R> {
    /// The same enclosure over another endpoint carrier.
    ///
    /// # Errors
    /// The target carrier's refusal when an end is out of its range.
    pub fn convert<S: RationalEndpoint>(self) -> Result<LnTwoEnclosure<S>, S::Refusal> {
        let (ln, ld) = self.lower.parts();
        let (un, ud) = self.upper.parts();
        Ok(LnTwoEnclosure {
            lower: S::from_parts(ln, ld)?,
            upper: S::from_parts(un, ud)?,
        })
    }

    /// The exact enclosure of the kernel.
    ///
    /// # Errors
    /// [`EnclosureRefusal::Inverted`] for a claim with `lower > upper`; [`EnclosureRefusal::Arithmetic`] when an
    /// end does not form.
    fn enclosure(self) -> Result<Enclosure, EnclosureRefusal> {
        Enclosure::new(exact(self.lower)?, exact(self.upper)?)
    }

    /// True when `lower < x < upper` exactly, for a positive finite `x`.
    #[must_use]
    pub fn contains_f64(self, x: f64) -> bool {
        match (exact(self.lower), exact(self.upper)) {
            (Ok(lo), Ok(hi)) => {
                cmp_positive_f64(x, lo) == Some(core::cmp::Ordering::Greater)
                    && cmp_positive_f64(x, hi) == Some(core::cmp::Ordering::Less)
            }
            _ => false,
        }
    }

    /// Accept the claim as the series enclosure: non-empty, containing the edge value `LN_2`, and at most
    /// `1 / LN_TWO_MAX_WIDTH_DEN` wide (exact).
    ///
    /// # Errors
    /// The first failed condition as an [`LnTwoRefuse`].
    pub fn check(self) -> Result<(), LnTwoRefuse> {
        let (lo, hi) = (
            exact(self.lower).map_err(LnTwoRefuse::Arithmetic)?,
            exact(self.upper).map_err(LnTwoRefuse::Arithmetic)?,
        );
        if lo > hi {
            return Err(LnTwoRefuse::Empty);
        }
        if !self.contains_f64(std::f64::consts::LN_2) {
            return Err(LnTwoRefuse::ExcludesEdgeValue);
        }
        let scaled = hi
            .checked_sub(lo)
            .and_then(|w| w.checked_mul(Rational::integer(LN_TWO_MAX_WIDTH_DEN)))
            .map_err(LnTwoRefuse::Arithmetic)?;
        if scaled > Rational::ONE {
            return Err(LnTwoRefuse::TooWide);
        }
        Ok(())
    }

    /// `[n · lower, n · upper]` — the entropy of `n` erased bits in nats, over the endpoint carrier.
    ///
    /// # Errors
    /// The carrier's refusal when a product leaves its range.
    pub fn times(self, n: u64) -> Result<(R, R), R::Refusal> {
        let n = Rational::int(i128::from(n));
        let scale = |r: R| -> Result<R, R::Refusal> {
            let p = exact(r)?.checked_mul(n)?;
            R::from_parts(p.num(), p.den())
        };
        Ok((scale(self.lower)?, scale(self.upper)?))
    }

    /// The Landauer floor `k_B · T · ln 2` per bit, in quectojoules, for a temperature enclosure `t` in kelvin:
    /// an exact product of non-negative enclosures (`k_B` a point, ln 2 this enclosure).
    ///
    /// # Errors
    /// [`EnclosureRefusal::NonPositive`] for a temperature enclosure below zero; [`EnclosureRefusal::Inverted`] for
    /// an inverted claim; [`EnclosureRefusal::Arithmetic`] on overflow.
    // pub(crate) until its first production reader, LANDAUER-300K-ENCLOSED-ACROSS-TARGETS, restores pub with it.
    #[cfg_attr(not(test), expect(dead_code, reason = "first production reader: LANDAUER-300K-ENCLOSED-ACROSS-TARGETS"))]
    pub(crate) fn landauer_floor_quectojoules(self, t: Enclosure) -> Result<Enclosure, EnclosureRefusal> {
        Enclosure::point(BOLTZMANN_QUECTOJOULES_PER_KELVIN)
            .checked_mul_nonneg(&t)?
            .checked_mul_nonneg(&self.enclosure()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The exact rational of a row, read independently of the compile-time pin (a runtime parse of the strings).
    fn row_q(id: &str) -> Rational {
        let r = umst_constants::ROWS.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("row {id}"));
        let part = |s: &str| s.parse::<i128>().unwrap_or_else(|e| panic!("{id}: {e}"));
        q(part(r.exact_num), part(r.exact_den))
    }

    #[test]
    fn the_pinned_enclosure_is_the_constants_rows_and_the_series_lies_inside_it() {
        let pinned = LnTwoEnclosure::PINNED;
        assert_eq!((pinned.lower, pinned.upper), (row_q("logTwoEnclosureLower"), row_q("logTwoEnclosureUpper")));
        let series = LnTwoEnclosure::series().unwrap_or_else(|e| panic!("{e:?}"));
        let (inner, outer) = (series.enclosure(), pinned.enclosure());
        match (inner, outer) {
            (Ok(i), Ok(o)) => assert!(o.encloses(&i) && !i.encloses(&o)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_landauer_floor_at_300_kelvin_is_enclosed() {
        // k_B · 300 K · ln 2 lies in [2.870978884, 2.870978887] · 10^-21 J, in quectojoules (10^-30 J).
        let floor = LnTwoEnclosure::PINNED
            .landauer_floor_quectojoules(Enclosure::point(Rational::int(300)))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(floor.lo() > Rational::int(2_870_978_884) && floor.hi() < Rational::int(2_870_978_887));
        // A temperature enclosure below zero is refused.
        let below = Enclosure::new(Rational::int(-1), Rational::int(1)).unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(
            LnTwoEnclosure::PINNED.landauer_floor_quectojoules(below),
            Err(EnclosureRefusal::NonPositive(_))
        ));
    }
}
