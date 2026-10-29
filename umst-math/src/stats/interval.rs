// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Exact rational intervals for statistics, and the certified elementary enclosures they need.
//!
//! The interval type is the crate's [`RatInterval`] (`local_gravity::interval`); this module adds outward rounding to
//! a grid of any denominator ([`round_outward`]), interval arithmetic at the statistics grid ([`GRID`]), and
//! enclosures of the transcendental values statistics needs: `sqrt`, `exp`, `ln`, `ln 2` and `pi`. Each enclosure
//! contains the true real value; none is a rational claimed exact. Every function is pure and total: an intermediate
//! that leaves `i128` is a typed [`StatsRefusal::Overflow`], never a panic or a wrap.

use core::cmp::Ordering;

pub use crate::local_gravity::interval::{IntervalRefusal, RatInterval};
pub use crate::local_gravity::{ExactRat, RatRefusal};

/// The grid of statistics intervals: endpoints are multiples of `1 / GRID` (`2^-50`), so a product of two endpoints
/// has a denominator below `2^100` and fits `i128`.
pub const GRID: i128 = 1 << 50;

/// Why a statistics function gives no enclosure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatsRefusal {
    /// An exact intermediate left `i128`.
    Overflow,
    /// A lower endpoint exceeds the upper endpoint.
    Reversed,
    /// A divisor interval does not lie strictly above zero.
    DivisorNotPositive,
    /// A radicand interval has a negative endpoint.
    NegativeRadicand,
    /// The argument of a logarithm does not lie strictly above zero.
    LogArgumentNotPositive,
    /// A denominator is not positive.
    NonPositiveGrid,
    /// A count pair `(k, n)` with `k > n` or `n = 0`.
    InvalidCounts {
        /// The successes.
        k: u64,
        /// The trials.
        n: u64,
    },
    /// A level `alpha` outside the open unit interval.
    AlphaOutsideUnitInterval,
    /// A table with a zero row or column margin, or no cell.
    DegenerateTable,
    /// A table whose degrees of freedom this module has no survival function for.
    UnsupportedDegreesOfFreedom {
        /// The degrees of freedom `(rows - 1) * (columns - 1)`.
        df: u64,
    },
    /// A series did not reach its tolerance within its term limit.
    NotConverged,
    /// A bound that exceeds the whole range of the quantity it bounds says nothing.
    Vacuous,
}

impl From<RatRefusal> for StatsRefusal {
    fn from(_: RatRefusal) -> Self {
        Self::Overflow
    }
}

impl From<IntervalRefusal> for StatsRefusal {
    fn from(e: IntervalRefusal) -> Self {
        match e {
            IntervalRefusal::Inverted { .. } => Self::Reversed,
            IntervalRefusal::NonPositive(_) => Self::DivisorNotPositive,
            IntervalRefusal::Arithmetic(_) => Self::Overflow,
        }
    }
}

/// The exact rational `num / den`.
///
/// # Errors
/// [`StatsRefusal::Overflow`] for a zero denominator or an unrepresentable value.
pub fn rat(num: i128, den: i128) -> Result<ExactRat, StatsRefusal> {
    Ok(ExactRat::new(num, den)?)
}

/// `floor(a * b / d)` and whether the division was exact, with a 256-bit intermediate.
fn mul_div(a: u128, b: u128, d: u128) -> Result<(u128, bool), StatsRefusal> {
    const MASK: u128 = u64::MAX as u128;
    if d == 0 || d >> 127 != 0 {
        return Err(StatsRefusal::Overflow);
    }
    let (a1, a0, b1, b0) = (a >> 64, a & MASK, b >> 64, b & MASK);
    let (p00, p01, p10, p11) = (a0 * b0, a0 * b1, a1 * b0, a1 * b1);
    let mid = (p00 >> 64) + (p01 & MASK) + (p10 & MASK);
    let lo = (p00 & MASK) | (mid << 64);
    let hi = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
    if hi >= d {
        return Err(StatsRefusal::Overflow);
    }
    let (mut rem, mut q) = (hi, 0u128);
    for i in (0..128).rev() {
        rem = (rem << 1) | ((lo >> i) & 1);
        q <<= 1;
        if rem >= d {
            rem -= d;
            q |= 1;
        }
    }
    Ok((q, rem == 0))
}

/// The multiples of `1 / grid` just below and just above `x`, as numerators.
fn grid_neighbours(x: ExactRat, grid: i128) -> Result<(i128, i128), StatsRefusal> {
    let mag = x.num().unsigned_abs();
    let (g, d) = (
        u128::try_from(grid).map_err(|_| StatsRefusal::NonPositiveGrid)?,
        u128::try_from(x.den()).map_err(|_| StatsRefusal::Overflow)?,
    );
    let (q, exact) = mul_div(mag, g, d)?;
    let (below_mag, above_mag) = (
        q,
        if exact {
            q
        } else {
            q.checked_add(1).ok_or(StatsRefusal::Overflow)?
        },
    );
    let (below_mag, above_mag) = (
        i128::try_from(below_mag).map_err(|_| StatsRefusal::Overflow)?,
        i128::try_from(above_mag).map_err(|_| StatsRefusal::Overflow)?,
    );
    if x.num() >= 0 {
        Ok((below_mag, above_mag))
    } else {
        Ok((-above_mag, -below_mag))
    }
}

/// The interval `[lo, hi]` rounded outward to multiples of `1 / max_den`: the lower endpoint down, the upper up. The
/// intermediate product is 256 bits wide, so an endpoint with a denominator up to `2^126 / max_den` rounds without
/// overflow.
///
/// # Errors
/// [`StatsRefusal::NonPositiveGrid`] for `max_den <= 0`; [`StatsRefusal::Overflow`] when the rounded numerator leaves
/// `i128`.
pub fn round_outward(iv: RatInterval, max_den: i128) -> Result<RatInterval, StatsRefusal> {
    if max_den <= 0 {
        return Err(StatsRefusal::NonPositiveGrid);
    }
    let lo = grid_neighbours(iv.lo(), max_den)?.0;
    let hi = grid_neighbours(iv.hi(), max_den)?.1;
    Ok(RatInterval::new(rat(lo, max_den)?, rat(hi, max_den)?)?)
}

/// The grid interval just outside `[lo, hi]`; the bounds are compared only after rounding, because two unrounded
/// products would multiply large denominators.
fn outward(lo: ExactRat, hi: ExactRat) -> Result<RatInterval, StatsRefusal> {
    let (lo_n, hi_n) = (grid_neighbours(lo, GRID)?.0, grid_neighbours(hi, GRID)?.1);
    Ok(RatInterval::new(rat(lo_n, GRID)?, rat(hi_n, GRID)?)?)
}

fn hull(values: &[ExactRat]) -> Result<RatInterval, StatsRefusal> {
    let mut lo_n = i128::MAX;
    let mut hi_n = i128::MIN;
    for v in values {
        let (f, c) = grid_neighbours(*v, GRID)?;
        lo_n = lo_n.min(f);
        hi_n = hi_n.max(c);
    }
    Ok(RatInterval::new(rat(lo_n, GRID)?, rat(hi_n, GRID)?)?)
}

/// `a + b` rounded outward to [`GRID`].
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn add(a: RatInterval, b: RatInterval) -> Result<RatInterval, StatsRefusal> {
    outward(a.lo().checked_add(b.lo())?, a.hi().checked_add(b.hi())?)
}

/// `a - b` rounded outward to [`GRID`].
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn sub(a: RatInterval, b: RatInterval) -> Result<RatInterval, StatsRefusal> {
    outward(a.lo().checked_sub(b.hi())?, a.hi().checked_sub(b.lo())?)
}

/// `a * b` rounded outward to [`GRID`].
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn mul(a: RatInterval, b: RatInterval) -> Result<RatInterval, StatsRefusal> {
    hull(&[
        a.lo().checked_mul(b.lo())?,
        a.lo().checked_mul(b.hi())?,
        a.hi().checked_mul(b.lo())?,
        a.hi().checked_mul(b.hi())?,
    ])
}

/// `a * k` for an exact rational `k`, rounded outward to [`GRID`].
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn scale(a: RatInterval, k: ExactRat) -> Result<RatInterval, StatsRefusal> {
    hull(&[a.lo().checked_mul(k)?, a.hi().checked_mul(k)?])
}

/// `a / b` for a divisor strictly above zero, rounded outward to [`GRID`].
///
/// # Errors
/// [`StatsRefusal::DivisorNotPositive`] when `b.lo <= 0`; [`StatsRefusal::Overflow`].
pub fn div(a: RatInterval, b: RatInterval) -> Result<RatInterval, StatsRefusal> {
    if b.lo().sign() != Ordering::Greater {
        return Err(StatsRefusal::DivisorNotPositive);
    }
    hull(&[
        a.lo().checked_div(b.lo())?,
        a.lo().checked_div(b.hi())?,
        a.hi().checked_div(b.lo())?,
        a.hi().checked_div(b.hi())?,
    ])
}

/// The interval `[x, x]`.
#[must_use]
pub const fn point(x: ExactRat) -> RatInterval {
    RatInterval::point(x)
}

/// The interval `[-1, 1] / GRID`, the slack added for a truncation bound far below the grid.
///
/// # Errors
/// [`StatsRefusal::Overflow`] (never for this constant).
pub fn grid_slack() -> Result<RatInterval, StatsRefusal> {
    Ok(RatInterval::new(rat(-1, GRID)?, rat(1, GRID)?)?)
}

fn isqrt(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1u128 << ((128 - n.leading_zeros()).div_ceil(2));
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// `floor(sqrt(a/b) * GRID)` and whether `a * GRID^2 / b` was exact, for `a >= 0`, `b > 0`.
fn scaled_floor(x: ExactRat) -> Result<(u128, bool), StatsRefusal> {
    let a = u128::try_from(x.num()).map_err(|_| StatsRefusal::NegativeRadicand)?;
    let b = u128::try_from(x.den()).map_err(|_| StatsRefusal::Overflow)?;
    let g = u128::try_from(GRID).map_err(|_| StatsRefusal::Overflow)?;
    let ag = a.checked_mul(g).ok_or(StatsRefusal::Overflow)?;
    let (q1, r1) = (ag / b, ag % b);
    let rg = r1.checked_mul(g).ok_or(StatsRefusal::Overflow)?;
    let value = q1
        .checked_mul(g)
        .and_then(|v| v.checked_add(rg / b))
        .ok_or(StatsRefusal::Overflow)?;
    Ok((value, rg % b == 0))
}

/// An enclosure of `sqrt(x)` on [`GRID`]: the lower endpoint is `floor(sqrt(lo) * GRID) / GRID`, the upper
/// `ceil(sqrt(hi) * GRID) / GRID`.
///
/// # Errors
/// [`StatsRefusal::NegativeRadicand`] when `x.lo < 0`; [`StatsRefusal::Overflow`].
pub fn sqrt_enclosure(x: RatInterval) -> Result<RatInterval, StatsRefusal> {
    if x.lo().sign() == Ordering::Less {
        return Err(StatsRefusal::NegativeRadicand);
    }
    let (lo_scaled, _) = scaled_floor(x.lo())?;
    let (hi_scaled, exact) = scaled_floor(x.hi())?;
    let hi_n = if exact {
        hi_scaled
    } else {
        hi_scaled.checked_add(1).ok_or(StatsRefusal::Overflow)?
    };
    let lo_s = isqrt(lo_scaled);
    let mut hi_s = isqrt(hi_n);
    if hi_s.checked_mul(hi_s).ok_or(StatsRefusal::Overflow)? < hi_n {
        hi_s += 1;
    }
    let to_rat = |s: u128| -> Result<ExactRat, StatsRefusal> {
        rat(i128::try_from(s).map_err(|_| StatsRefusal::Overflow)?, GRID)
    };
    Ok(RatInterval::new(to_rat(lo_s)?, to_rat(hi_s)?)?)
}

/// An enclosure of `exp(x)` for a rational `x`: the argument is halved until `|y| <= 1/4`, the Taylor sum of `y` to
/// the fourteenth power is added to a remainder bound far below the grid, and the result is squared back.
fn exp_point(x: ExactRat) -> Result<RatInterval, StatsRefusal> {
    let mut y = x;
    let mut halvings = 0u32;
    let quarter = rat(1, 4)?;
    let half = rat(1, 2)?;
    loop {
        let mag = if y.sign() == Ordering::Less {
            y.checked_neg()?
        } else {
            y
        };
        if mag.try_cmp(quarter)? != Ordering::Greater {
            break;
        }
        y = y.checked_mul(half)?;
        halvings += 1;
        if halvings > 60 {
            return Err(StatsRefusal::Overflow);
        }
    }
    let yi = point(y);
    let mut term = point(ExactRat::ONE);
    let mut sum = point(ExactRat::ONE);
    for k in 1..=14_i128 {
        term = scale(mul(term, yi)?, rat(1, k)?)?;
        sum = add(sum, term)?;
    }
    let mut e = add(sum, grid_slack()?)?;
    for _ in 0..halvings {
        e = mul(e, e)?;
    }
    Ok(e)
}

/// An enclosure of `exp(x)` over an interval (exp is increasing).
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn exp_enclosure(x: RatInterval) -> Result<RatInterval, StatsRefusal> {
    Ok(RatInterval::new(
        exp_point(x.lo())?.lo(),
        exp_point(x.hi())?.hi(),
    )?)
}

/// `2 * atanh(z)` for a rational `|z| <= 1/3` by `terms` terms of the series, plus a remainder bound below the grid.
fn two_atanh(z: ExactRat, terms: i128) -> Result<RatInterval, StatsRefusal> {
    let zi = point(z);
    let z2 = mul(zi, zi)?;
    let mut power = zi;
    let mut sum = zi;
    for k in 1..=terms {
        power = mul(power, z2)?;
        sum = add(sum, scale(power, rat(1, 2 * k + 1)?)?)?;
    }
    scale(add(sum, grid_slack()?)?, ExactRat::int(2))
}

/// An enclosure of `ln 2 = 2 atanh(1/3)`, with a series remainder below `3^-61`.
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn ln2_enclosure() -> Result<RatInterval, StatsRefusal> {
    two_atanh(rat(1, 3)?, 30)
}

/// An enclosure of `ln x` for a rational `x > 0`: `x = m * 2^e` with `m` in `[3/4, 3/2)`, and
/// `ln m = 2 atanh((m - 1)/(m + 1))` with `|z| <= 1/5`.
fn ln_point(x: ExactRat) -> Result<RatInterval, StatsRefusal> {
    if x.sign() != Ordering::Greater {
        return Err(StatsRefusal::LogArgumentNotPositive);
    }
    let mut m = x;
    let mut e = 0_i128;
    let (hi, lo, two, half) = (rat(3, 2)?, rat(3, 4)?, ExactRat::int(2), rat(1, 2)?);
    while m.try_cmp(hi)? != Ordering::Less {
        m = m.checked_mul(half)?;
        e += 1;
    }
    while m.try_cmp(lo)? == Ordering::Less {
        m = m.checked_mul(two)?;
        e -= 1;
    }
    let z = m
        .checked_sub(ExactRat::ONE)?
        .checked_div(m.checked_add(ExactRat::ONE)?)?;
    let ln_m = two_atanh(z, 14)?;
    if e == 0 {
        return Ok(ln_m);
    }
    add(ln_m, scale(ln2_enclosure()?, ExactRat::int(e))?)
}

/// An enclosure of `ln x` over an interval with `x.lo > 0` (ln is increasing).
///
/// # Errors
/// [`StatsRefusal::LogArgumentNotPositive`]; [`StatsRefusal::Overflow`].
pub fn ln_enclosure(x: RatInterval) -> Result<RatInterval, StatsRefusal> {
    Ok(RatInterval::new(
        ln_point(x.lo())?.lo(),
        ln_point(x.hi())?.hi(),
    )?)
}

/// An enclosure of `atan(1/m)` for an integer `m >= 2` by the alternating series; the remainder is the next term.
fn atan_inverse(m: i128, terms: i128) -> Result<RatInterval, StatsRefusal> {
    let inv = rat(1, m)?;
    let inv2 = inv.checked_mul(inv)?;
    let mut power = point(inv);
    let mut sum = power;
    for k in 1..=terms {
        power = scale(power, inv2.checked_neg()?)?;
        sum = add(sum, scale(power, rat(1, 2 * k + 1)?)?)?;
    }
    add(sum, grid_slack()?)
}

/// An enclosure of `pi = 16 atan(1/5) - 4 atan(1/239)` (Machin).
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn pi_enclosure() -> Result<RatInterval, StatsRefusal> {
    let a = scale(atan_inverse(5, 22)?, ExactRat::int(16))?;
    let b = scale(atan_inverse(239, 7)?, ExactRat::int(4))?;
    sub(a, b)
}

/// Where the root of a monotone function lies relative to an evaluation point.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Right,
    Left,
    Unknown,
}

fn side(v: RatInterval, target: ExactRat, increasing: bool) -> Result<Side, StatsRefusal> {
    let below = v.hi().try_cmp(target)? == Ordering::Less;
    let above = v.lo().try_cmp(target)? == Ordering::Greater;
    Ok(match (increasing, below, above) {
        (true, true, _) | (false, _, true) => Side::Right,
        (true, _, true) | (false, true, _) => Side::Left,
        _ => Side::Unknown,
    })
}

fn grid_mid(a: ExactRat, b: ExactRat) -> Result<ExactRat, StatsRefusal> {
    let half = a.checked_add(b)?.checked_mul(rat(1, 2)?)?;
    rat(grid_neighbours(half, GRID)?.0, GRID)
}

/// A bracket of the root of `f(x) = target` for a monotone enclosure-valued `f` on `[a0, b0]`, by certified
/// bisection: an end moves only when the enclosure of `f` at the probe lies strictly on one side of the target, so
/// the returned bracket always contains the exact root, whatever the width of the enclosures. When the midpoint
/// enclosure straddles the target, the two quarter points are probed before the search gives up.
///
/// # Errors
/// [`StatsRefusal::Overflow`] when `f` or the arithmetic does.
pub fn certified_root(
    f: &dyn Fn(ExactRat) -> Result<RatInterval, StatsRefusal>,
    target: ExactRat,
    a0: ExactRat,
    b0: ExactRat,
    increasing: bool,
) -> Result<RatInterval, StatsRefusal> {
    let (mut a, mut b) = (a0, b0);
    for _ in 0..256 {
        let m = grid_mid(a, b)?;
        if m.try_cmp(a)? != Ordering::Greater || m.try_cmp(b)? != Ordering::Less {
            break;
        }
        match side(f(m)?, target, increasing)? {
            Side::Right => a = m,
            Side::Left => b = m,
            Side::Unknown => {
                let (l, r) = (grid_mid(a, m)?, grid_mid(m, b)?);
                let mut moved = false;
                if l.try_cmp(a)? == Ordering::Greater
                    && side(f(l)?, target, increasing)? == Side::Right
                {
                    a = l;
                    moved = true;
                }
                if r.try_cmp(b)? == Ordering::Less && side(f(r)?, target, increasing)? == Side::Left
                {
                    b = r;
                    moved = true;
                }
                if !moved {
                    break;
                }
            }
        }
    }
    Ok(RatInterval::new(a, b)?)
}
