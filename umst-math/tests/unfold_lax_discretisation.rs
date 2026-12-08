// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `solve_lax_discretisation` (`UNFOLD-LAX-DISCRETISATION`: laws L4, L5, F9,
//! and four-language `formal_parity.json` pins).

use std::path::PathBuf;
use umst_math::solve_combinator::EnergySpendProvenance;
use umst_math::solve_lax_discretisation::{
    check_refinement, compose_lax, discretised_selection_descends, DiscretisationGrade,
    DiscretisationRefusal, EventLedger, LaxDiscretised, StampedCellEvent,
    LAX_DISCRETISATION_FORMAL_KEYS,
};

#[test]
fn lax_composition_carries_defect_and_refuses_silent_drift() {
    let g1 = DiscretisationGrade::new(0.01, 2e-20, 1e-20, 4.0, EnergySpendProvenance::Measured)
        .expect("honest grade 1");
    let g2 = DiscretisationGrade::new(0.02, 3e-20, 1.5e-20, 6.0, EnergySpendProvenance::Measured)
        .expect("honest grade 2");
    let d1 = LaxDiscretised::new(0.1, 1.0_f64, g1).expect("d1");
    let d2 = LaxDiscretised::new(0.1, 2.0_f64, g2).expect("d2");

    // Admissible lax defect travels inside the grade.
    let comp = compose_lax(&d1, &d2, |a, b| a + b, 0.005, 0.01).expect("admissible composition");
    assert!((comp.value - 3.0).abs() < 1e-12);
    assert!(comp.grade.approx_error.hi() >= 0.035 - 1e-15);
    assert!(comp.grade.composition_defect.hi() >= 0.005 - 1e-15);
    assert!(comp.grade.spend.joules.lo() >= comp.grade.spend.floor.hi());

    // Excess lax defect is refused as a typed value (no silent projection drift).
    let refused = compose_lax(&d1, &d2, |a, b| a + b, 0.02, 0.01);
    assert_eq!(
        refused,
        Err(DiscretisationRefusal::DefectExceedsTolerance {
            defect: 0.02,
            tolerance: 0.01,
        })
    );
}

#[test]
fn measured_below_landauer_floor_is_refused() {
    let err = DiscretisationGrade::new(0.01, 0.5e-20, 1.0e-20, 2.0, EnergySpendProvenance::Measured);
    assert_eq!(err, Err(DiscretisationRefusal::MeasuredBelowLandauerFloor));
}

#[test]
fn refinement_h_to_half_commutes_within_tolerance_and_refuses_violation() {
    let g_coarse =
        DiscretisationGrade::new(0.05, 1e-20, 1e-20, 2.0, EnergySpendProvenance::Measured)
            .expect("coarse");
    let g_fine =
        DiscretisationGrade::new(0.0125, 4e-20, 4e-20, 8.0, EnergySpendProvenance::Measured)
            .expect("fine");
    let coarse = LaxDiscretised::new(0.2, 1.04, g_coarse).expect("coarse d");
    let fine = LaxDiscretised::new(0.1, 1.01, g_fine).expect("fine d");

    let witness = check_refinement(&coarse, &fine).expect("refinement commutes within 0.0625");
    assert!(witness.discrepancy <= witness.tolerance_sum);

    // Non-refinement (same or coarser h) is refused.
    assert_eq!(
        check_refinement(&fine, &coarse),
        Err(DiscretisationRefusal::NotARefinement)
    );

    // Violating the tolerance chain is refused.
    let bad_fine = LaxDiscretised::new(0.1, 1.25, g_fine).expect("bad fine");
    assert!(matches!(
        check_refinement(&coarse, &bad_fine),
        Err(DiscretisationRefusal::RefinementToleranceExceeded { .. })
    ));
}

#[test]
fn discretised_excitement_selection_descends_after_paying_grade() {
    let g = DiscretisationGrade::new(0.02, 0.03, 0.01, 2.0, EnergySpendProvenance::Measured)
        .expect("honest");
    assert!(discretised_selection_descends(1.0, 0.90, &g));
    // Paying measuredEnergy + approxErr = 0.05 means F_tgt = 0.96 does NOT descend.
    assert!(!discretised_selection_descends(1.0, 0.96, &g));

    // IEEE-754 outward-rounding soundness (#375):
    // 1.0 + 2e-16 + 2e-16 rounds down under naive f64 +, but exact R sum is 1.0 + 4e-16 > 1.0 + 3e-16.
    let tiny = DiscretisationGrade::new(2e-16, 2e-16, 1e-16, 1.0, EnergySpendProvenance::Measured)
        .expect("tiny honest");
    assert!(!discretised_selection_descends(1.0 + 3e-16, 1.0, &tiny));
}

#[test]
fn two_linear_extensions_of_causal_order_give_one_event_ledger_total() {
    // Three independent cell events at per-cell time levels (F9).
    let e_a = StampedCellEvent {
        cell_id: 1,
        time_level: 10,
        grade: DiscretisationGrade::new(0.01, 2e-20, 1e-20, 2.0, EnergySpendProvenance::Measured)
            .expect("a"),
    };
    let e_b = StampedCellEvent {
        cell_id: 2,
        time_level: 5,
        grade: DiscretisationGrade::new(0.02, 5e-20, 2e-20, 4.0, EnergySpendProvenance::Measured)
            .expect("b"),
    };
    let e_c = StampedCellEvent {
        cell_id: 1,
        time_level: 20,
        grade: DiscretisationGrade::new(0.005, 3e-20, 1.5e-20, 3.0, EnergySpendProvenance::Measured)
            .expect("c"),
    };

    // Linear extension 1: A, B, C
    let mut ext1 = EventLedger::new();
    ext1.record(e_a);
    ext1.record(e_b);
    ext1.record(e_c);

    // Linear extension 2: B, A, C (valid permutation respecting A < C on cell 1)
    let mut ext2 = EventLedger::new();
    ext2.record(e_b);
    ext2.record(e_a);
    ext2.record(e_c);

    assert_eq!(ext1.total_grade().expect("t1"), ext2.total_grade().expect("t2"));
}

#[test]
fn lax_discretisation_formal_keys_are_four_language_proved() {
    let path = std::env::var("UMST_FORMAL_PARITY_JSON")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../umst-formal/formal_parity.json")
        });
    let json = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    for key in LAX_DISCRETISATION_FORMAL_KEYS {
        let needle = format!("\"id\": \"{key}\"");
        let start = json
            .find(&needle)
            .unwrap_or_else(|| panic!("missing `{key}` in {}", path.display()));
        let tail = &json[start..];
        let end = tail[needle.len()..]
            .find("\"id\": \"")
            .map_or(tail.len(), |i| needle.len() + i);
        let block = &tail[..end];
        assert!(block.contains("\"lean\":") && block.contains("\"twin_kind\": \"Proved\""));
        assert!(block.contains("\"coq\":"));
        assert!(block.contains("\"agda\":"));
        assert!(block.contains("\"haskell\":") && block.contains("\"twin_kind\": \"LiquidChecked\""));
    }
}
