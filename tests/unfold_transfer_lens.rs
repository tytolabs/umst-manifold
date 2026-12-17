// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold transfer-lens admissible projection checks (`TRANSFER-LENS-ADMISSIBLE`, Law L-A).

use umst_manifold::solve::transfer_lens::TransferLens;
use umst_math::solve_combinator::EnergySpendProvenance;
use umst_math::solve_lax_discretisation::{
    DiscretisationGrade, DiscretisationRefusal, EventLedger, LaxDiscretised,
};

#[test]
fn transfer_lens_projects_onto_admissible_interval_and_records_refinement_witness() {
    let lens = TransferLens::new(0.0, 1.0).expect("valid lens");
    let coarse = LaxDiscretised::new(
        0.5,
        1.05,
        DiscretisationGrade::new(0.1, 1.0, 1e-18, 2.0, EnergySpendProvenance::Measured)
            .expect("grade"),
    )
    .expect("coarse");
    let fine = LaxDiscretised::new(
        0.25,
        1.10,
        DiscretisationGrade::new(0.1, 2.0, 1e-18, 4.0, EnergySpendProvenance::Measured)
            .expect("grade"),
    )
    .expect("fine");
    let mut ledger = EventLedger::new();

    let defect = lens
        .transfer(&coarse, &fine, 1, 101, &mut ledger)
        .expect("admissible transfer");
    assert_eq!(defect.projected_value, 1.0);
    assert!((defect.projection_defect - 0.10).abs() < 1e-12);
    assert_eq!(defect.witness.coarse_h, 0.5);
    assert_eq!(defect.witness.fine_h, 0.25);
    assert_eq!(ledger.len(), 1);
}

#[test]
fn non_refinement_is_refused_by_lax_discretisation() {
    let lens = TransferLens::new(0.0, 1.0).expect("lens");
    let coarse = LaxDiscretised::new(
        0.25,
        0.5,
        DiscretisationGrade::new(0.1, 1.0, 1e-18, 1.0, EnergySpendProvenance::Measured)
            .expect("grade"),
    )
    .expect("coarse");
    let not_finer = LaxDiscretised::new(
        0.5,
        0.5,
        DiscretisationGrade::new(0.1, 1.0, 1e-18, 1.0, EnergySpendProvenance::Measured)
            .expect("grade"),
    )
    .expect("not finer");
    let mut ledger = EventLedger::new();
    assert_eq!(
        lens.transfer(&coarse, &not_finer, 1, 1, &mut ledger),
        Err(DiscretisationRefusal::NotARefinement)
    );
}
