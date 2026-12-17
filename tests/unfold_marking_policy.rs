// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold marking-policy bits-per-joule checks (`MARKING-POLICY-BITS-PER-JOULE`, Laws L-F, L-G).

use core::num::NonZeroU32;

use umst_algebra::refine_or_coarsen::{Decision, DwellRule, DwellState, Enclosure, RefineInput};
use umst_algebra::ExactRat;
use umst_manifold::solve::marking_policy::{
    hysteresis_decision, independent_set_rounds, select_by, MarkingCandidate, MarkingPolicy,
    MarkingRefusal,
};

#[test]
fn select_by_ranks_bits_per_joule_and_splits_independent_rounds() {
    let candidates = vec![
        MarkingCandidate {
            cell_id: 1,
            bits: 10.0,
            joules: 2.0,
            neighbors: vec![2],
        },
        MarkingCandidate {
            cell_id: 2,
            bits: 12.0,
            joules: 3.0,
            neighbors: vec![1],
        },
        MarkingCandidate {
            cell_id: 3,
            bits: 3.0,
            joules: 3.0,
            neighbors: vec![],
        },
    ];
    let bulk = select_by(&candidates, MarkingPolicy::Bulk { theta: 0.8 }).expect("bulk");
    assert_eq!(bulk.len(), 2);
    assert_eq!(bulk[0].cell_id, 1);
    assert_eq!(bulk[1].cell_id, 2);

    let rounds = independent_set_rounds(&bulk);
    assert_eq!(rounds.len(), 2);
    assert_eq!(rounds[0].round, 0);
    assert_eq!(rounds[1].round, 1, "adjacent cells 1 and 2 must be in different rounds");

    let q = select_by(&candidates, MarkingPolicy::Quantile { q: 0.4 }).expect("quantile");
    assert_eq!(q.len(), 2);

    let z = select_by(&candidates, MarkingPolicy::ZScore { z: 0.5 }).expect("zscore");
    assert!(!z.is_empty() && z[0].cell_id == 1);
}

#[test]
fn hysteresis_delegates_to_umst_algebra_refine_or_coarsen_and_refuses_bad_joules() {
    let input = RefineInput {
        voi: Enclosure::new(ExactRat::int(10), ExactRat::int(12)).expect("enclosure"),
        price: ExactRat::int(2),
        cost_delta: ExactRat::int(3),
        distortion_hi: ExactRat::int(1),
        tolerance: ExactRat::int(5),
        band: ExactRat::new(1, 10).expect("band"),
        migration_cost: ExactRat::int(1),
        dwell_rule: DwellRule {
            evaluations: NonZeroU32::new(2).expect("nonzero"),
        },
        dwell: Some(DwellState::START),
    };
    let decision = hysteresis_decision(&input).expect("refine decision");
    assert!(matches!(decision, Decision::Refine(_, _)));

    let bad = vec![MarkingCandidate {
        cell_id: 7,
        bits: 1.0,
        joules: 0.0,
        neighbors: vec![],
    }];
    assert_eq!(
        select_by(&bad, MarkingPolicy::Bulk { theta: 0.5 }),
        Err(MarkingRefusal::InvalidJoules(7))
    );
}
