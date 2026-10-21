// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hoeffding's inequality as an enclosure.
//!
//! For `n` independent variables in `[0, 1]`, `P(|mean - E mean| >= t) <= 2 exp(-2 n t^2)`. Cited: W. Hoeffding,
//! "Probability inequalities for sums of bounded random variables", J. Amer. Statist. Assoc. 58(301):13-30, 1963,
//! Theorem 1 (the bound on each tail, `exp(-2 n t^2)`, doubled for the two-sided event). The exponential is an
//! enclosure, so the bound is an enclosure of the exact right-hand side.

use core::cmp::Ordering;

use super::interval::{
    certified_root, exp_enclosure, mul, point, scale, ExactRat, RatInterval, StatsRefusal,
};

/// An enclosure of the two-sided Hoeffding bound `min(1, 2 exp(-2 n t^2))` for `t >= 0`.
///
/// # Errors
/// [`StatsRefusal::InvalidCounts`] for `n = 0`; [`StatsRefusal::NegativeRadicand`] for `t < 0`;
/// [`StatsRefusal::Overflow`].
pub fn hoeffding_tail(n: u64, t: ExactRat) -> Result<RatInterval, StatsRefusal> {
    if n == 0 {
        return Err(StatsRefusal::InvalidCounts { k: 0, n });
    }
    if t.sign() == Ordering::Less {
        return Err(StatsRefusal::NegativeRadicand);
    }
    let x = scale(mul(point(t), point(t))?, ExactRat::int(-2 * i128::from(n)))?;
    let e = scale(exp_enclosure(x)?, ExactRat::int(2))?;
    let hi = if e.hi().try_cmp(ExactRat::ONE)? == Ordering::Greater {
        ExactRat::ONE
    } else {
        e.hi()
    };
    let lo = if e.lo().try_cmp(hi)? == Ordering::Greater {
        hi
    } else {
        e.lo()
    };
    Ok(RatInterval::new(lo, hi)?)
}

/// An enclosure of the half-width `t` at which the two-sided bound equals `alpha`, by certified bisection.
///
/// # Errors
/// [`StatsRefusal::AlphaOutsideUnitInterval`] unless `0 < alpha < 1`; [`StatsRefusal::Vacuous`] when the bound at
/// `t = 1` still exceeds `alpha` (the half-width would exceed the range of a mean of variables in `[0, 1]`).
pub fn hoeffding_halfwidth(n: u64, alpha: ExactRat) -> Result<RatInterval, StatsRefusal> {
    if alpha.sign() != Ordering::Greater || alpha.try_cmp(ExactRat::ONE)? != Ordering::Less {
        return Err(StatsRefusal::AlphaOutsideUnitInterval);
    }
    if hoeffding_tail(n, ExactRat::ONE)?.lo().try_cmp(alpha)? != Ordering::Less {
        return Err(StatsRefusal::Vacuous);
    }
    certified_root(
        &|t| hoeffding_tail(n, t),
        alpha,
        ExactRat::ZERO,
        ExactRat::ONE,
        false,
    )
}
