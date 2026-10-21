// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The complementary error function and the chi-square survival function as rational enclosures.
//!
//! `erfc(x)` is transcendental, so every value here is an enclosure: for `0 <= x <= 3` the alternating Maclaurin series
//! of `erf` with `2/sqrt(pi)` enclosed, and above that the sound bound `0 <= erfc(x) <= exp(-x^2)`. The chi-square
//! survival function with one degree of freedom is `erfc(sqrt(G/2))`; a decision on a p-value is taken only when its
//! enclosure lies on one side of the level ([`Decision`]).

use core::cmp::Ordering;

use super::interval::{
    add, certified_root, div, exp_enclosure, mul, pi_enclosure, point, rat, scale, sqrt_enclosure,
    sub, ExactRat, RatInterval, StatsRefusal,
};

/// Beyond this argument the series loses its digits to cancellation and the exponential bound takes over.
const SERIES_LIMIT: i128 = 3;

/// The series stops once its terms are below the rounding noise of the grid (`2^-50`) by a margin of four bits.
const SERIES_TOLERANCE_DEN: i128 = 1 << 46;

/// An enclosure of `erfc(x)` for a rational `x >= 0`.
fn erfc_point(x: ExactRat) -> Result<RatInterval, StatsRefusal> {
    if x.sign() == Ordering::Less {
        return Err(StatsRefusal::NegativeRadicand);
    }
    let x2 = mul(point(x), point(x))?;
    if x.try_cmp(ExactRat::int(SERIES_LIMIT))? == Ordering::Greater {
        let bound = exp_enclosure(scale(x2, ExactRat::int(-1))?)?;
        return Ok(RatInterval::new(ExactRat::ZERO, bound.hi())?);
    }
    // erf x = (2/sqrt pi) * x * sum_n (-x^2)^n / (n! (2n+1)); stop when the next term is below 2^-46 and decreasing.
    let neg_x2 = scale(x2, ExactRat::int(-1))?;
    let mut t = point(ExactRat::ONE);
    let mut sum = point(ExactRat::ONE);
    let tol = rat(1, SERIES_TOLERANCE_DEN)?;
    let mut n = 0_i128;
    loop {
        n += 1;
        if n > 200 {
            return Err(StatsRefusal::NotConverged);
        }
        t = scale(mul(t, neg_x2)?, rat(1, n)?)?;
        let contribution = scale(t, rat(1, 2 * n + 1)?)?;
        sum = add(sum, contribution)?;
        let mag = {
            let (l, h) = (contribution.lo(), contribution.hi());
            let (l, h) = (
                if l.sign() == Ordering::Less {
                    l.checked_neg()?
                } else {
                    l
                },
                if h.sign() == Ordering::Less {
                    h.checked_neg()?
                } else {
                    h
                },
            );
            if l.try_cmp(h)? == Ordering::Greater {
                l
            } else {
                h
            }
        };
        // terms decrease once n > x^2, so the alternating remainder is bounded by the last term added
        if mag.try_cmp(tol)? != Ordering::Greater
            && x2.hi().try_cmp(ExactRat::int(n))? == Ordering::Less
        {
            let slack = RatInterval::new(mag.checked_neg()?, mag)?;
            sum = add(sum, slack)?;
            break;
        }
    }
    let sqrt_pi = sqrt_enclosure(pi_enclosure()?)?;
    let two_over = div(point(ExactRat::int(2)), sqrt_pi)?;
    let erf = mul(mul(point(x), sum)?, two_over)?;
    let erfc = sub(point(ExactRat::ONE), erf)?;
    // erfc lies in [0, 1] whatever the rounding
    let lo = if erfc.lo().sign() == Ordering::Less {
        ExactRat::ZERO
    } else {
        erfc.lo()
    };
    let hi = if erfc.hi().try_cmp(ExactRat::ONE)? == Ordering::Greater {
        ExactRat::ONE
    } else {
        erfc.hi()
    };
    Ok(RatInterval::new(lo, hi)?)
}

/// An enclosure of `erfc(x)` over an interval with `x.lo >= 0` (erfc is decreasing).
///
/// # Errors
/// [`StatsRefusal::NegativeRadicand`] for a negative endpoint; [`StatsRefusal::NotConverged`]; [`StatsRefusal::Overflow`].
pub fn erfc_enclosure(x: RatInterval) -> Result<RatInterval, StatsRefusal> {
    Ok(RatInterval::new(
        erfc_point(x.hi())?.lo(),
        erfc_point(x.lo())?.hi(),
    )?)
}

/// An enclosure of the chi-square survival function `P(chi2 >= g)` with one degree of freedom, `erfc(sqrt(g/2))`.
///
/// # Errors
/// [`StatsRefusal::NegativeRadicand`] for `g.lo < 0`; [`StatsRefusal::Overflow`].
pub fn chi2_sf_enclosure(g: RatInterval) -> Result<RatInterval, StatsRefusal> {
    erfc_enclosure(sqrt_enclosure(scale(g, rat(1, 2)?)?)?)
}

/// What an enclosed p-value says about a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The whole enclosure lies below the level: reject.
    Reject,
    /// The whole enclosure lies above the level: retain.
    Retain,
    /// The level lies inside the enclosure: no decision at this precision.
    Undecided,
}

/// Decide an enclosed p-value against a level.
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn decide(p: RatInterval, level: ExactRat) -> Result<Decision, StatsRefusal> {
    if p.hi().try_cmp(level)? == Ordering::Less {
        Ok(Decision::Reject)
    } else if p.lo().try_cmp(level)? == Ordering::Greater {
        Ok(Decision::Retain)
    } else {
        Ok(Decision::Undecided)
    }
}

/// The two-sided standard-normal quantile `z` with `P(|Z| >= z) = alpha`, enclosed: certified bisection on
/// `erfc(z / sqrt 2) = alpha`, whose root `z / sqrt 2` the returned interval scales by `sqrt 2`.
///
/// # Errors
/// [`StatsRefusal::AlphaOutsideUnitInterval`] unless `0 < alpha < 1`; [`StatsRefusal::Overflow`].
pub fn normal_two_sided_quantile_enclosure(alpha: ExactRat) -> Result<RatInterval, StatsRefusal> {
    if alpha.sign() != Ordering::Greater || alpha.try_cmp(ExactRat::ONE)? != Ordering::Less {
        return Err(StatsRefusal::AlphaOutsideUnitInterval);
    }
    // erfc decreases from 1 at 0 to exp(-9) at 3: the root of any alpha above that lies in [0, 3]
    let b = ExactRat::int(SERIES_LIMIT);
    if erfc_point(b)?.hi().try_cmp(alpha)? != Ordering::Less {
        return Err(StatsRefusal::AlphaOutsideUnitInterval);
    }
    let root = certified_root(&erfc_point, alpha, ExactRat::ZERO, b, false)?;
    let sqrt2 = sqrt_enclosure(point(ExactRat::int(2)))?;
    mul(root, sqrt2)
}
