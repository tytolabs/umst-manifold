// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one statistics home: exact rational enclosures of the binomial and contingency statistics the board, the
//! overlap alert and the culture ledger read.
//!
//! Every value is a [`RatInterval`] that contains the exact real value: no transcendental number is claimed as a
//! rational. A decision on an enclosure is taken only when it lies on one side of its threshold ([`Decision`]); a
//! straddle is `Undecided`. The coverage of an interval at level `1 - alpha` is Cited at each function and is not a
//! theorem of this crate.

pub mod chi2;
pub mod clopper_pearson;
pub mod hoeffding;
pub mod interval;
pub mod mutual_information;
pub mod wilson;

pub use chi2::{
    chi2_sf_enclosure, decide, erfc_enclosure, normal_two_sided_quantile_enclosure, Decision,
};
pub use clopper_pearson::{clopper_pearson, ClopperPearson};
pub use hoeffding::{hoeffding_halfwidth, hoeffding_tail};
pub use interval::{
    certified_root, exp_enclosure, ln2_enclosure, ln_enclosure, pi_enclosure, round_outward,
    sqrt_enclosure, ExactRat, RatInterval, StatsRefusal, GRID,
};
pub use mutual_information::{bias_corrected_bits, mi_with_bias, MiWithBias};
pub use wilson::{wilson, Wilson};
