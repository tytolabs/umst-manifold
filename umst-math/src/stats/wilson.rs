// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Wilson score interval for a binomial share with an enclosed quantile.
//!
//! With `p = k/n` and the quantile `z` (an enclosure, from [`super::chi2::normal_two_sided_quantile_enclosure`]),
//! the bounds are `(p + z^2/2n -+ z sqrt(p(1-p)/n + z^2/4n^2)) / (1 + z^2/n)`. The square root is an enclosure, so each
//! bound is an enclosure of the exact Wilson bound. The interval contains the share for every `n >= 1` (the law
//! `learning_loop.binomial_enclosure_contains_bound` of umst-formal). Coverage at level `1 - alpha` is Cited
//! (Wilson, "Probable inference, the law of succession, and statistical inference", J. Amer. Statist. Assoc.
//! 22(158):209-212, 1927) and is not claimed here.

use core::cmp::Ordering;

use super::interval::{
    add, div, mul, point, rat, scale, sqrt_enclosure, sub, ExactRat, RatInterval, StatsRefusal,
};

/// The two enclosures of a Wilson interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wilson {
    /// The enclosure of the exact lower bound, clamped to `[0, 1]`.
    pub lower: RatInterval,
    /// The enclosure of the exact upper bound, clamped to `[0, 1]`.
    pub upper: RatInterval,
}

fn clamp_unit(x: RatInterval) -> Result<RatInterval, StatsRefusal> {
    let lo = if x.lo().sign() == Ordering::Less {
        ExactRat::ZERO
    } else {
        x.lo()
    };
    let hi = if x.hi().try_cmp(ExactRat::ONE)? == Ordering::Greater {
        ExactRat::ONE
    } else {
        x.hi()
    };
    let lo = if lo.try_cmp(hi)? == Ordering::Greater {
        hi
    } else {
        lo
    };
    Ok(RatInterval::new(lo, hi)?)
}

/// The Wilson interval of `k` successes in `n` trials with the quantile enclosure `z` (`z.lo >= 0`).
///
/// # Errors
/// [`StatsRefusal::InvalidCounts`] for `n = 0` or `k > n`; [`StatsRefusal::NegativeRadicand`] for a negative `z`;
/// [`StatsRefusal::Overflow`].
pub fn wilson(k: u64, n: u64, z: RatInterval) -> Result<Wilson, StatsRefusal> {
    if n == 0 || k > n {
        return Err(StatsRefusal::InvalidCounts { k, n });
    }
    if z.lo().sign() == Ordering::Less {
        return Err(StatsRefusal::NegativeRadicand);
    }
    let ni = i128::from(n);
    let p = rat(i128::from(k), ni)?;
    let q = ExactRat::ONE.checked_sub(p)?;
    let z2 = mul(z, z)?;
    let one = point(ExactRat::ONE);
    let denom = add(one, scale(z2, rat(1, ni)?)?)?;
    let centre = add(point(p), scale(z2, rat(1, 2 * ni)?)?)?;
    let var = add(
        scale(point(p.checked_mul(q)?), rat(1, ni)?)?,
        scale(
            z2,
            rat(1, 4 * ni.checked_mul(ni).ok_or(StatsRefusal::Overflow)?)?,
        )?,
    )?;
    let rad = mul(z, sqrt_enclosure(var)?)?;
    Ok(Wilson {
        lower: clamp_unit(div(sub(centre, rad)?, denom)?)?,
        upper: clamp_unit(div(add(centre, rad)?, denom)?)?,
    })
}
