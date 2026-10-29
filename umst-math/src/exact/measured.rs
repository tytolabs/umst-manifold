// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one way a float enters the exact carrier: a [`Measured`] value carries its stated absolute error bound, and
//! becomes an [`Enclosure`] only through [`Measured::enclose`], which reads both floats exactly (every finite `f64` is
//! a dyadic rational) and rounds outward only where `i128` cannot hold the exact dyadic. A decision, a gate or a
//! digest takes the enclosure, never the float: two targets whose float routes round differently still decide alike
//! whenever both routes lie in one enclosure.

use super::enclosure::Enclosure;
use super::rational::{RatRefusal, Rational};

/// The largest power of two a denominator of the exact carrier holds.
const MAX_DEN_BITS: i32 = 126;

/// Why a measured float gives no enclosure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeasuredRefusal {
    /// The value is NaN or infinite.
    ValueNotFinite,
    /// The bound is NaN, infinite or negative: a measured value states a finite non-negative bound.
    BoundNotFiniteNonNegative,
    /// An endpoint leaves the `i128` range of the exact carrier.
    Arithmetic(RatRefusal),
}

impl From<RatRefusal> for MeasuredRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Arithmetic(r)
    }
}

/// A value read at the edge (a float route, an instrument) with its stated absolute error bound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured<T> {
    value: T,
    bound: T,
}

impl<T: Copy> Measured<T> {
    /// The value `value` with stated absolute error bound `bound`.
    #[must_use]
    pub const fn new(value: T, bound: T) -> Self {
        Self { value, bound }
    }

    /// The value as read.
    #[must_use]
    pub const fn value(&self) -> T {
        self.value
    }
}

/// A finite `f64` as `(m, e)` with `x = m · 2^e` exactly and `m` an `i128`.
fn mantissa_exponent(x: f64) -> (i128, i32) {
    let bits = x.to_bits();
    let negative = bits >> 63 == 1;
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = (bits & ((1_u64 << 52) - 1)) as i128;
    let (m, e) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | (1_i128 << 52), biased - 1075)
    };
    (if negative { -m } else { m }, e)
}

/// The exact dyadic `x`, or the nearest dyadic on the grid `2^-126` below (`up = false`) or above (`up = true`) it
/// when `x` is finer than that grid.
fn dyadic(x: f64, up: bool) -> Result<Rational, RatRefusal> {
    let (m, e) = mantissa_exponent(x);
    if e >= 0 {
        if e > MAX_DEN_BITS {
            return Err(RatRefusal::Overflow);
        }
        return Rational::new(m.checked_mul(1_i128 << e).ok_or(RatRefusal::Overflow)?, 1);
    }
    if -e <= MAX_DEN_BITS {
        return Rational::new(m, 1_i128 << (-e));
    }
    // x = m / 2^(-e) with -e > 126: shift the numerator to the grid 2^-126, rounding towards the side asked for.
    let shift = (-e - MAX_DEN_BITS) as u32;
    let q = if shift >= 127 {
        if m < 0 {
            -1
        } else {
            0
        }
    } else {
        m >> shift
    }; // floor division by 2^shift
    // Exact when the shifted-out bits are zero (for a shift of 127 or more, only for m = 0).
    let exact = if shift >= 127 { m == 0 } else { (q << shift) == m };
    let n = if up && !exact { q + 1 } else { q };
    Rational::new(n, 1_i128 << MAX_DEN_BITS)
}

impl Measured<f64> {
    /// The enclosure `[value − bound, value + bound]`, read exactly from the two floats and rounded outward only
    /// below the grid `2^-126`.
    ///
    /// # Errors
    /// [`MeasuredRefusal::ValueNotFinite`], [`MeasuredRefusal::BoundNotFiniteNonNegative`], or
    /// [`MeasuredRefusal::Arithmetic`] when an endpoint leaves the `i128` range.
    pub fn enclose(self) -> Result<Enclosure, MeasuredRefusal> {
        if !self.value.is_finite() {
            return Err(MeasuredRefusal::ValueNotFinite);
        }
        if !self.bound.is_finite() || self.bound < 0.0 {
            return Err(MeasuredRefusal::BoundNotFiniteNonNegative);
        }
        let lo = dyadic(self.value, false)?.checked_sub(dyadic(self.bound, true)?)?;
        let hi = dyadic(self.value, true)?.checked_add(dyadic(self.bound, true)?)?;
        Enclosure::new(lo, hi).map_err(|_| MeasuredRefusal::Arithmetic(RatRefusal::Overflow))
    }

    /// The enclosure of a float route whose stated bound is relative: `[value (1 − rel), value (1 + rel)]` read
    /// exactly, with `rel` itself read exactly.
    ///
    /// # Errors
    /// As [`Measured::enclose`], the bound being `|value| · rel`.
    // pub(crate) until its first production reader, LANDAUER-300K-ENCLOSED-ACROSS-TARGETS, restores pub with it.
    #[cfg_attr(not(test), expect(dead_code, reason = "first production reader: LANDAUER-300K-ENCLOSED-ACROSS-TARGETS"))]
    pub(crate) fn enclose_relative(value: f64, rel: f64) -> Result<Enclosure, MeasuredRefusal> {
        if !value.is_finite() {
            return Err(MeasuredRefusal::ValueNotFinite);
        }
        if !rel.is_finite() || rel < 0.0 {
            return Err(MeasuredRefusal::BoundNotFiniteNonNegative);
        }
        let (v_lo, v_hi, r) = (dyadic(value, false)?, dyadic(value, true)?, dyadic(rel, true)?);
        // |value| ≤ m = max(|v_lo|, |v_hi|), so value · rel lies within m · r of zero.
        let abs = |x: Rational| if x.is_negative() { x.checked_neg() } else { Ok(x) };
        let span = abs(v_lo)?.max(abs(v_hi)?).checked_mul(r)?;
        let lo = v_lo.checked_sub(span)?;
        let hi = v_hi.checked_add(span)?;
        Enclosure::new(lo, hi).map_err(|_| MeasuredRefusal::Arithmetic(RatRefusal::Overflow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_float_routes_that_round_apart_decide_alike_inside_one_enclosure() {
        // Two f64 routes to the exact value 1/10 that differ in their last bit (the drift a target can show).
        let a = 0.1_f64;
        let b = f64::from_bits(a.to_bits() + 1);
        let enc = |x: f64| Measured::<f64>::enclose_relative(x, f64::EPSILON).unwrap_or_else(|e| panic!("{e:?}"));
        let (ea, eb) = (enc(a), enc(b));
        let tenth = Rational::new(1, 10).unwrap_or_else(|e| panic!("{e}"));
        assert!(ea.contains(tenth) && eb.contains(tenth));
        let threshold = Rational::new(1, 9).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(ea.decide(threshold), super::super::Decision::Below);
        assert_eq!(eb.decide(threshold), ea.decide(threshold));
        assert_eq!(Measured::<f64>::enclose_relative(f64::NAN, 0.0), Err(MeasuredRefusal::ValueNotFinite));
    }
}
