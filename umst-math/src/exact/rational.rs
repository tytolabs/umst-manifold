// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one exact rational of the ecosystem: `num / den` over `i128`, in lowest terms with `den > 0`, so structural
//! equality is numerical equality and every target computes the same value bit for bit.
//!
//! Every operation that can leave the `i128` range returns [`RatRefusal`] as a value; nothing panics, wraps or
//! rounds silently. The order is total and never overflows (the Euclidean expansion of the two fractions), so a
//! comparison is never a refusal. Outward rounding to a grid is explicit ([`Rational::floor_to_scale`],
//! [`Rational::ceil_to_scale`], [`Rational::floor_dyadic`], [`Rational::ceil_dyadic`]) and is used only where an
//! enclosure is built.
//!
//! `umst_math::local_gravity::ExactRat` and `umst_model_core::Rational` are re-exports of this type.

use core::cmp::Ordering;
use core::fmt;

/// Why a pair of integers or an operation gives no rational.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RatRefusal {
    /// A denominator or divisor is zero.
    ZeroDenominator,
    /// A numerator or denominator left the `i128` range.
    Overflow,
}

#[allow(non_upper_case_globals)]
impl RatRefusal {
    /// The name `umst_model_core::ArithmeticRefusal` gives [`RatRefusal::ZeroDenominator`]; usable in patterns.
    pub const DivisionByZero: Self = Self::ZeroDenominator;
}

impl fmt::Display for RatRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => f.write_str("exact arithmetic left the i128 range"),
            Self::ZeroDenominator => f.write_str("division by zero"),
        }
    }
}

/// An exact rational `num / den` in lowest terms with `den > 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rational {
    num: i128,
    den: i128,
}

const fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// `gcd` of two `i128` magnitudes as an `i128`; `None` only when the gcd is `2^127` (`gcd(MIN, 0)`, `gcd(MIN, MIN)`).
const fn gcd_i128(a: i128, b: i128) -> Option<i128> {
    let g = gcd(a.unsigned_abs(), b.unsigned_abs());
    if g > i128::MAX as u128 {
        None
    } else {
        Some(g as i128)
    }
}

impl Rational {
    /// Zero.
    pub const ZERO: Self = Self { num: 0, den: 1 };
    /// One.
    pub const ONE: Self = Self { num: 1, den: 1 };

    /// The rational `num / den` in lowest terms.
    ///
    /// # Errors
    /// [`RatRefusal::ZeroDenominator`] for `den = 0`; [`RatRefusal::Overflow`] when the sign cannot be normalised in
    /// range.
    pub const fn new(num: i128, den: i128) -> Result<Self, RatRefusal> {
        if den == 0 {
            return Err(RatRefusal::ZeroDenominator);
        }
        if num == 0 {
            return Ok(Self::ZERO);
        }
        let g = match gcd_i128(num, den) {
            Some(g) => g,
            None => return Err(RatRefusal::Overflow),
        };
        let (n, d) = (num / g, den / g);
        if d < 0 {
            match (n.checked_neg(), d.checked_neg()) {
                (Some(n), Some(d)) => Ok(Self { num: n, den: d }),
                _ => Err(RatRefusal::Overflow),
            }
        } else {
            Ok(Self { num: n, den: d })
        }
    }

    /// The integer `n`.
    #[must_use]
    pub const fn int(n: i128) -> Self {
        Self { num: n, den: 1 }
    }

    /// The integer `n` (every `i64` fits).
    #[must_use]
    pub const fn integer(n: i64) -> Self {
        Self {
            num: n as i128,
            den: 1,
        }
    }

    /// Numerator in lowest terms.
    #[must_use]
    pub const fn num(self) -> i128 {
        self.num
    }

    /// Denominator in lowest terms, always positive.
    #[must_use]
    pub const fn den(self) -> i128 {
        self.den
    }

    /// Numerator in lowest terms (the `umst_model_core` name of [`Rational::num`]).
    #[must_use]
    pub const fn numer(&self) -> i128 {
        self.num
    }

    /// Denominator in lowest terms (the `umst_model_core` name of [`Rational::den`]).
    #[must_use]
    pub const fn denom(&self) -> i128 {
        self.den
    }

    /// The sign: `Less` below zero, `Equal` at zero, `Greater` above.
    #[must_use]
    pub const fn sign(self) -> Ordering {
        if self.num < 0 {
            Ordering::Less
        } else if self.num == 0 {
            Ordering::Equal
        } else {
            Ordering::Greater
        }
    }

    /// `true` when the value is zero.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.num == 0
    }

    /// `true` when the value is strictly positive.
    #[must_use]
    pub const fn is_positive(&self) -> bool {
        self.num > 0
    }

    /// `true` when the value is strictly negative.
    #[must_use]
    pub const fn is_negative(&self) -> bool {
        self.num < 0
    }

    /// `2^k` for `|k| ≤ 126`.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] for `|k| > 126`.
    pub const fn pow2(k: i32) -> Result<Self, RatRefusal> {
        if k.unsigned_abs() > 126 {
            return Err(RatRefusal::Overflow);
        }
        let p = 1_i128 << k.unsigned_abs();
        if k >= 0 {
            Ok(Self { num: p, den: 1 })
        } else {
            Ok(Self { num: 1, den: p })
        }
    }

    /// `-self`.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] for a numerator of `i128::MIN`.
    pub const fn checked_neg(self) -> Result<Self, RatRefusal> {
        match self.num.checked_neg() {
            Some(num) => Ok(Self { num, den: self.den }),
            None => Err(RatRefusal::Overflow),
        }
    }

    /// `self + other`, over the least common denominator.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] when the exact sum leaves the range.
    pub fn checked_add(self, other: Self) -> Result<Self, RatRefusal> {
        let g = gcd_i128(self.den, other.den).ok_or(RatRefusal::Overflow)?;
        let (bd, dd) = (self.den / g, other.den / g);
        let left = self.num.checked_mul(dd).ok_or(RatRefusal::Overflow)?;
        let right = other.num.checked_mul(bd).ok_or(RatRefusal::Overflow)?;
        let num = left.checked_add(right).ok_or(RatRefusal::Overflow)?;
        let den = bd.checked_mul(other.den).ok_or(RatRefusal::Overflow)?;
        Self::new(num, den)
    }

    /// `self - other`.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] when the exact difference leaves the range.
    pub fn checked_sub(self, other: Self) -> Result<Self, RatRefusal> {
        self.checked_add(other.checked_neg()?)
    }

    /// `self · other`, cross-reduced before the products are formed.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] when the exact product leaves the range.
    pub fn checked_mul(self, other: Self) -> Result<Self, RatRefusal> {
        if self.num == 0 || other.num == 0 {
            return Ok(Self::ZERO);
        }
        let g1 = gcd_i128(self.num, other.den).ok_or(RatRefusal::Overflow)?;
        let g2 = gcd_i128(other.num, self.den).ok_or(RatRefusal::Overflow)?;
        let num = (self.num / g1)
            .checked_mul(other.num / g2)
            .ok_or(RatRefusal::Overflow)?;
        let den = (self.den / g2)
            .checked_mul(other.den / g1)
            .ok_or(RatRefusal::Overflow)?;
        Self::new(num, den)
    }

    /// `1 / self`.
    ///
    /// # Errors
    /// [`RatRefusal::ZeroDenominator`] for zero.
    pub const fn checked_recip(self) -> Result<Self, RatRefusal> {
        Self::new(self.den, self.num)
    }

    /// `self / other`.
    ///
    /// # Errors
    /// [`RatRefusal::ZeroDenominator`] for a zero divisor; [`RatRefusal::Overflow`] when the quotient leaves the range.
    pub fn checked_div(self, other: Self) -> Result<Self, RatRefusal> {
        self.checked_mul(other.checked_recip()?)
    }

    /// The exact order. Total: the comparison never overflows, so the result is always `Ok`; the `Result` keeps the
    /// signature of the earlier cross-multiplying comparison.
    ///
    /// # Errors
    /// None.
    pub fn try_cmp(self, other: Self) -> Result<Ordering, RatRefusal> {
        Ok(self.cmp(&other))
    }

    /// The largest `k / scale` not above `self` (`scale > 0`): an enclosure endpoint rounded down.
    ///
    /// # Errors
    /// [`RatRefusal::ZeroDenominator`] for `scale ≤ 0`; [`RatRefusal::Overflow`] when a product leaves `i128`.
    pub fn floor_to_scale(self, scale: i128) -> Result<Self, RatRefusal> {
        if scale <= 0 {
            return Err(RatRefusal::ZeroDenominator);
        }
        let (q, _) = self.floor_parts(scale)?;
        Self::new(q, scale)
    }

    /// `(floor(num · scale / den), (num · scale) mod den)`, the whole part of `num / den` taken first so that only
    /// `(num mod den) · scale` must fit.
    fn floor_parts(self, scale: i128) -> Result<(i128, i128), RatRefusal> {
        let whole = self.num.div_euclid(self.den);
        let rem = self.num.rem_euclid(self.den);
        let frac = rem.checked_mul(scale).ok_or(RatRefusal::Overflow)?;
        let q = whole
            .checked_mul(scale)
            .and_then(|w| w.checked_add(frac.div_euclid(self.den)))
            .ok_or(RatRefusal::Overflow)?;
        Ok((q, frac.rem_euclid(self.den)))
    }

    /// The smallest `k / scale` not below `self` (`scale > 0`): an enclosure endpoint rounded up.
    ///
    /// # Errors
    /// [`RatRefusal::ZeroDenominator`] for `scale ≤ 0`; [`RatRefusal::Overflow`] when a product leaves `i128`.
    pub fn ceil_to_scale(self, scale: i128) -> Result<Self, RatRefusal> {
        if scale <= 0 {
            return Err(RatRefusal::ZeroDenominator);
        }
        let (q, rem) = self.floor_parts(scale)?;
        let up = if rem == 0 {
            q
        } else {
            q.checked_add(1).ok_or(RatRefusal::Overflow)?
        };
        Self::new(up, scale)
    }

    /// The largest `k / 2^bits` that is `≤ self`, for `bits ≤ 120`, by binary long division so that no
    /// intermediate exceeds `2 · den < 2^128`.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] for `bits > 120` or when the scaled numerator leaves the range.
    pub fn floor_dyadic(self, bits: u32) -> Result<Self, RatRefusal> {
        if bits > 120 {
            return Err(RatRefusal::Overflow);
        }
        let scale = 1_i128 << bits;
        let whole = self.num.div_euclid(self.den);
        let den = self.den.unsigned_abs();
        let mut rem = self.num.rem_euclid(self.den).unsigned_abs();
        let mut frac: u128 = 0;
        for _ in 0..bits {
            rem <<= 1;
            frac <<= 1;
            if rem >= den {
                rem -= den;
                frac |= 1;
            }
        }
        let frac = i128::try_from(frac).map_err(|_| RatRefusal::Overflow)?;
        let num = whole
            .checked_mul(scale)
            .and_then(|w| w.checked_add(frac))
            .ok_or(RatRefusal::Overflow)?;
        Self::new(num, scale)
    }

    /// The smallest `k / 2^bits` that is `≥ self`, for `bits ≤ 120`.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] for `bits > 120` or when the scaled numerator leaves the range.
    pub fn ceil_dyadic(self, bits: u32) -> Result<Self, RatRefusal> {
        self.checked_neg()?.floor_dyadic(bits)?.checked_neg()
    }

    /// The lesser of two values.
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        if self <= other {
            self
        } else {
            other
        }
    }

    /// The greater of two values.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        if self >= other {
            self
        } else {
            other
        }
    }

    /// The rational a decimal integer pair names, read at compile time: the `exact_num` and `exact_den` strings of a
    /// `umst_constants::ROWS` row. A string that is not a decimal integer in range fails the build (the evaluation
    /// of a `const` that names it panics), so a pinned endpoint is never a defaulted value.
    #[must_use]
    pub const fn from_decimal_strs(num: &str, den: &str) -> Self {
        Self::pinned_ratio(parse_decimal(num), parse_decimal(den))
    }

    /// `num / den` in lowest terms for operands fixed at compile time; a zero denominator or an operand of
    /// `i128::MIN` fails the build. Total over the remaining operands: `|num|, |den| ≤ i128::MAX`, so the gcd and
    /// the sign move stay in range.
    pub(crate) const fn pinned_ratio(num: i128, den: i128) -> Self {
        assert!(den != 0, "a pinned rational has a zero denominator");
        assert!(num != i128::MIN && den != i128::MIN, "a pinned rational has an operand of i128::MIN");
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()) as i128;
        let (n, d) = (num / g, den / g);
        if d < 0 {
            Self { num: -n, den: -d }
        } else {
            Self { num: n, den: d }
        }
    }
}

/// A decimal integer (an optional leading `-` and the digits `0`–`9`) as an `i128`, at compile time.
const fn parse_decimal(s: &str) -> i128 {
    let b = s.as_bytes();
    assert!(!b.is_empty(), "an empty decimal string");
    let (neg, mut i) = if b[0] == b'-' { (true, 1) } else { (false, 0) };
    assert!(i < b.len(), "a sign with no digits");
    let mut v: i128 = 0;
    while i < b.len() {
        let d = b[i];
        assert!(d >= b'0' && d <= b'9', "a non-digit in a decimal string");
        // v · 10 + 9 stays in range exactly when v ≤ (i128::MAX − 9) / 10.
        assert!(v <= (i128::MAX - 9) / 10, "a decimal string beyond i128");
        v = v * 10 + (d - b'0') as i128;
        i += 1;
    }
    if neg {
        -v
    } else {
        v
    }
}

/// Compares `a/b` with `c/d` for `b, d > 0` without overflow, by the Euclidean expansion of the two fractions.
fn cmp_fractions(mut a: i128, mut b: i128, mut c: i128, mut d: i128) -> Ordering {
    loop {
        let (qa, ra) = (a.div_euclid(b), a.rem_euclid(b));
        let (qc, rc) = (c.div_euclid(d), c.rem_euclid(d));
        if qa != qc {
            return qa.cmp(&qc);
        }
        match (ra == 0, rc == 0) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            // ra/b < rc/d  ⇔  d/rc < b/ra.
            (false, false) => {
                let (nb, nd) = (rc, ra);
                (a, b, c, d) = (d, nb, b, nd);
            }
        }
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Self) -> Ordering {
        cmp_fractions(self.num, self.den, other.num, other.den)
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl From<i64> for Rational {
    fn from(n: i64) -> Self {
        Self::integer(n)
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}
