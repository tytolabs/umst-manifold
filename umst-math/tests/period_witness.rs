// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for coalgebraic period witness detection (`COALG-2-PERIOD-WITNESS`).

use umst_math::solve_combinator::{detect_period_witness, PeriodWitness};

#[test]
fn period_witness_detects_periodic_unfold_with_stem_and_returns_none_for_aperiodic() {
    // Stem 0 -> 1 -> 2, then 3-cycle 2 -> 3 -> 4 -> 2.
    let w = detect_period_witness(
        0u32,
        |&x| match x {
            0 => 1,
            1 => 2,
            2 => 3,
            3 => 4,
            _ => 2,
        },
        16,
    );
    assert_eq!(w, Some(PeriodWitness { offset: 2, period: 3 }));

    // Strictly increasing unfold has no period within 16 steps.
    let none = detect_period_witness(0u32, |&x| x + 1, 16);
    assert_eq!(none, None);
}
