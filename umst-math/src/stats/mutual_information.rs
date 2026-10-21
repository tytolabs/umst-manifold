// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mutual information of a contingency table with its bias bound and its G-test p-value, all as enclosures.
//!
//! The plug-in estimate is `I = sum_ij (n_ij/N) ln(n_ij N / (r_i c_j))` nats; every logarithm is an enclosure
//! ([`super::interval::ln_enclosure`]). The estimate is biased upward by `(R - 1)(C - 1) / (2N)` nats to first order
//! (the Miller-Madow correction: G. A. Miller, "Note on the bias of information estimates", in H. Quastler (ed.),
//! Information Theory in Psychology, Free Press, 1955, pp. 95-100; for mutual information M. S. Roulston, Physica D
//! 125(3-4):285-294, 1999). The G statistic `2 N I` is chi-square with `(R - 1)(C - 1)` degrees of freedom under
//! independence (S. S. Wilks, Ann. Math. Statist. 9(1):60-62, 1938); only one degree of freedom, the `2 x 2` table,
//! has its survival function here ([`super::chi2::chi2_sf_enclosure`]).

use core::cmp::Ordering;

use super::chi2::chi2_sf_enclosure;
use super::interval::{
    add, div, ln2_enclosure, ln_enclosure, point, rat, scale, ExactRat, RatInterval, StatsRefusal,
};

/// The mutual information of a table with its bias and its G-test p-value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MiWithBias {
    /// The plug-in mutual information in bits, clamped below at zero.
    pub value_bits: RatInterval,
    /// The Miller-Madow first-order bias `(R - 1)(C - 1) / (2N ln 2)` in bits.
    pub miller_madow_bias_bits: RatInterval,
    /// The G statistic `2 N I` in nats.
    pub g_statistic: RatInterval,
    /// The p-value of the G test, `P(chi2_1 >= G)`.
    pub p: RatInterval,
    /// The degrees of freedom `(R - 1)(C - 1)`.
    pub df: u64,
}

/// The mutual information of the table `counts[row][column]`, its Miller-Madow bias bound and its G-test p-value.
///
/// # Errors
/// [`StatsRefusal::DegenerateTable`] for fewer than two rows or columns, ragged rows, or a zero margin;
/// [`StatsRefusal::UnsupportedDegreesOfFreedom`] unless the table is `2 x 2`; [`StatsRefusal::Overflow`].
pub fn mi_with_bias(counts: &[Vec<u64>]) -> Result<MiWithBias, StatsRefusal> {
    let rows = counts.len();
    let cols = counts.first().map_or(0, Vec::len);
    if rows < 2 || cols < 2 || counts.iter().any(|r| r.len() != cols) {
        return Err(StatsRefusal::DegenerateTable);
    }
    let row_sums: Vec<i128> = counts
        .iter()
        .map(|r| r.iter().map(|&c| i128::from(c)).sum())
        .collect();
    let col_sums: Vec<i128> = (0..cols)
        .map(|j| counts.iter().map(|r| i128::from(r[j])).sum())
        .collect();
    if row_sums.iter().chain(col_sums.iter()).any(|&s| s == 0) {
        return Err(StatsRefusal::DegenerateTable);
    }
    let n_total: i128 = row_sums.iter().sum();
    let df = u64::try_from((rows - 1) * (cols - 1)).map_err(|_| StatsRefusal::Overflow)?;
    if df != 1 {
        return Err(StatsRefusal::UnsupportedDegreesOfFreedom { df });
    }
    let mut nats = point(ExactRat::ZERO);
    for (i, row) in counts.iter().enumerate() {
        for (j, &c) in row.iter().enumerate() {
            if c == 0 {
                continue;
            }
            let cij = i128::from(c);
            let ratio = rat(
                cij.checked_mul(n_total).ok_or(StatsRefusal::Overflow)?,
                row_sums[i]
                    .checked_mul(col_sums[j])
                    .ok_or(StatsRefusal::Overflow)?,
            )?;
            let w = rat(cij, n_total)?;
            nats = add(nats, scale(ln_enclosure(point(ratio))?, w)?)?;
        }
    }
    let nats = RatInterval::new(
        if nats.lo().sign() == Ordering::Less {
            ExactRat::ZERO
        } else {
            nats.lo()
        },
        if nats.hi().sign() == Ordering::Less {
            ExactRat::ZERO
        } else {
            nats.hi()
        },
    )?;
    let ln2 = ln2_enclosure()?;
    let g = scale(nats, ExactRat::int(2 * n_total))?;
    let bias_nats = rat(
        i128::try_from((rows - 1) * (cols - 1)).map_err(|_| StatsRefusal::Overflow)?,
        2 * n_total,
    )?;
    Ok(MiWithBias {
        value_bits: div(nats, ln2)?,
        miller_madow_bias_bits: div(point(bias_nats), ln2)?,
        g_statistic: g,
        p: chi2_sf_enclosure(g)?,
        df,
    })
}

/// The bits of information in a table beyond what its bias explains: `max(0, value - bias)` as an enclosure.
///
/// # Errors
/// As [`mi_with_bias`].
pub fn bias_corrected_bits(counts: &[Vec<u64>]) -> Result<RatInterval, StatsRefusal> {
    let m = mi_with_bias(counts)?;
    let d = super::interval::sub(m.value_bits, m.miller_madow_bias_bits)?;
    let lo = if d.lo().sign() == Ordering::Less {
        ExactRat::ZERO
    } else {
        d.lo()
    };
    let hi = if d.hi().sign() == Ordering::Less {
        ExactRat::ZERO
    } else {
        d.hi()
    };
    Ok(RatInterval::new(lo, hi)?)
}
