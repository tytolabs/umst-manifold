// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Clopper-Pearson interval for a binomial share, by certified bisection with outward rounding.
//!
//! The exact bounds solve `P(X >= k; n, p) = alpha/2` (lower) and `P(X <= k; n, p) = alpha/2` (upper), polynomials in
//! `p`. Each bound is returned as a rational enclosure of the exact root: a midpoint moves a bracket end only when the
//! outward-rounded tail enclosure lies strictly on one side of the target, so the bracket always contains the root
//! and the result is never a rational claimed exact. Coverage of the share at level `1 - alpha` is Cited: C. J.
//! Clopper and E. S. Pearson, "The use of confidence or fiducial limits illustrated in the case of the binomial",
//! Biometrika 26(4):404-413, 1934; the code states no coverage theorem.

use core::cmp::Ordering;

use super::interval::{
    add, certified_root, mul, point, rat, scale, sub, ExactRat, RatInterval, StatsRefusal,
};

/// The two enclosures of a Clopper-Pearson interval: each contains the exact bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClopperPearson {
    /// The enclosure of the exact lower bound (`[0, 0]` for `k = 0`).
    pub lower: RatInterval,
    /// The enclosure of the exact upper bound (`[1, 1]` for `k = n`).
    pub upper: RatInterval,
}

fn binomial_coefficient(n: u64, j: u64) -> Result<i128, StatsRefusal> {
    let j = j.min(n - j);
    let mut c: i128 = 1;
    for i in 1..=j {
        let num = i128::from(n - j + i);
        c = c.checked_mul(num).ok_or(StatsRefusal::Overflow)? / i128::from(i);
    }
    Ok(c)
}

/// Enclosures of `p^0 .. p^n`.
fn powers(p: ExactRat, n: u64) -> Result<Vec<RatInterval>, StatsRefusal> {
    let mut out = Vec::with_capacity(usize::try_from(n).map_err(|_| StatsRefusal::Overflow)? + 1);
    out.push(point(ExactRat::ONE));
    let base = point(p);
    for _ in 0..n {
        let last = *out.last().ok_or(StatsRefusal::Overflow)?;
        out.push(mul(last, base)?);
    }
    Ok(out)
}

/// An enclosure of `sum_{j in lo..=hi} C(n, j) p^j (1 - p)^(n - j)` for a grid point `p` in `[0, 1]`.
fn binomial_mass(n: u64, lo: u64, hi: u64, p: ExactRat) -> Result<RatInterval, StatsRefusal> {
    let pp = powers(p, n)?;
    let qq = powers(ExactRat::ONE.checked_sub(p)?, n)?;
    let mut sum = point(ExactRat::ZERO);
    for j in lo..=hi {
        let (ju, nj) = (
            usize::try_from(j).map_err(|_| StatsRefusal::Overflow)?,
            usize::try_from(n - j).map_err(|_| StatsRefusal::Overflow)?,
        );
        let term = scale(
            mul(pp[ju], qq[nj])?,
            ExactRat::int(binomial_coefficient(n, j)?),
        )?;
        sum = add(sum, term)?;
    }
    Ok(sum)
}

/// The Clopper-Pearson interval of `k` successes in `n` trials at the two-sided level `alpha`.
///
/// # Errors
/// [`StatsRefusal::InvalidCounts`] for `n = 0` or `k > n`; [`StatsRefusal::AlphaOutsideUnitInterval`] unless
/// `0 < alpha < 1`; [`StatsRefusal::Overflow`] when a binomial coefficient or an intermediate leaves `i128`
/// (about `n > 60`).
pub fn clopper_pearson(k: u64, n: u64, alpha: ExactRat) -> Result<ClopperPearson, StatsRefusal> {
    if n == 0 || k > n {
        return Err(StatsRefusal::InvalidCounts { k, n });
    }
    if alpha.sign() != Ordering::Greater || alpha.try_cmp(ExactRat::ONE)? != Ordering::Less {
        return Err(StatsRefusal::AlphaOutsideUnitInterval);
    }
    let half = alpha.checked_mul(rat(1, 2)?)?;
    let lower = if k == 0 {
        point(ExactRat::ZERO)
    } else {
        certified_root(
            &|p| binomial_mass(n, k, n, p),
            half,
            ExactRat::ZERO,
            ExactRat::ONE,
            true,
        )?
    };
    let upper = if k == n {
        point(ExactRat::ONE)
    } else {
        certified_root(
            &|p| binomial_mass(n, 0, k, p),
            half,
            ExactRat::ZERO,
            ExactRat::ONE,
            false,
        )?
    };
    Ok(ClopperPearson { lower, upper })
}

/// An enclosure of `1 - x` for a share enclosure `x`.
///
/// # Errors
/// [`StatsRefusal::Overflow`].
pub fn complement(x: RatInterval) -> Result<RatInterval, StatsRefusal> {
    sub(point(ExactRat::ONE), x)
}
