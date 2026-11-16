// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Landauer bit energy at the Policy ambient interval is an interval in joules.
//!
//! `Joule::interval` divided the scaled endpoints exactly and left `i128` at `policy_temperature_k()`, whose
//! endpoints carry the denominator 100 beside those of ln 2 and `k_B`. It now rounds the scaled endpoints outward
//! when the exact quotient overflows.

use umst_math::landauer::{
    kelvin, landauer_bit_energy_enclosed, policy_temperature_k, SCALED_JOULE_GRID,
};
use umst_math::stats::{ExactRat, RatInterval};

fn rat(n: i128, d: i128) -> ExactRat {
    ExactRat::new(n, d).expect("rational")
}

#[test]
fn the_bit_energy_at_the_policy_interval_is_enclosed_in_joules() {
    let joule = landauer_bit_energy_enclosed(policy_temperature_k().expect("policy")).expect("price");
    let iv = joule.interval().expect("the interval stays inside i128");
    let (lo, hi, scale) = joule.scaled_endpoints();
    // the interval contains both exact scaled endpoints: lo_j * scale <= lo and hi <= hi_j * scale
    let s = ExactRat::int(scale);
    assert!(iv.lo().checked_mul(s).expect("lo") <= lo);
    assert!(iv.hi().checked_mul(s).expect("hi") >= hi);
    // and is no wider than one grid step on each side
    let step = rat(1, SCALED_JOULE_GRID);
    assert!(lo.checked_sub(iv.lo().checked_mul(s).expect("lo")).expect("gap") < step);
    assert!(iv.hi().checked_mul(s).expect("hi").checked_sub(hi).expect("gap") < step);
    // k_B T ln 2 at 293.15 K to 303.15 K lies between 2.8e-21 J and 2.91e-21 J
    assert!(iv.lo() > rat(28, 10_000) .checked_div(rat(1_000_000_000_000_000_000, 1)).expect("lo bound"));
    assert!(iv.hi() < rat(291, 100_000).checked_div(rat(1_000_000_000_000_000_000, 1)).expect("hi bound"));
}

#[test]
fn an_exact_quotient_is_left_exact() {
    let at = kelvin(RatInterval::new(rat(300, 1), rat(300, 1)).expect("point")).expect("300 K");
    let joule = landauer_bit_energy_enclosed(at).expect("price");
    let iv = joule.interval().expect("interval");
    let (lo, hi, scale) = joule.scaled_endpoints();
    let s = ExactRat::int(scale);
    assert_eq!(iv.lo().checked_mul(s).expect("lo"), lo);
    assert_eq!(iv.hi().checked_mul(s).expect("hi"), hi);
}
