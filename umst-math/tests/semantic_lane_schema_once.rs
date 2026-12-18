// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Semantic lane schema once without Burn (`SEMANTIC-LANE-SCHEMA-ONCE-WITHOUT-BURN`).

use umst_math::carrier_lane_schema::{
    lane_count, migrate_carrier_batch, migrate_carrier_row, read_from_row,
    semantic_schema_revision, validate_v1_layout_invariants, write_into_row, CarrierLaneRefusal,
    SemanticLaneId,
};

#[test]
fn burn_free_carrier_lane_schema_validates_roundtrips_and_migrates() {
    assert_eq!(semantic_schema_revision(), 1);
    assert_eq!(lane_count(), 7);
    assert_eq!(validate_v1_layout_invariants(20), Ok(()));
    assert_eq!(
        validate_v1_layout_invariants(58),
        Err(CarrierLaneRefusal::PhysicalPrefixOverflow {
            prefix_len: 58,
            max_len: 57,
        })
    );

    let legacy = vec![1.0, 2.0, 3.0];
    let mut row = migrate_carrier_row(&legacy).expect("migrate row");
    assert_eq!(row.len(), 64);
    assert_eq!(&row[..3], &[1.0, 2.0, 3.0]);

    let lanes = [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0];
    write_into_row(&mut row, &lanes).expect("write semantic band");
    let got = read_from_row(&row).expect("read semantic band");
    assert_eq!(got, lanes);
    assert_eq!(SemanticLaneId::ConceptId.lane_name(), "concept_id");
    assert_eq!(
        SemanticLaneId::try_from_carrier_index(63),
        Some(SemanticLaneId::Confidence)
    );

    let batch = migrate_carrier_batch(&[legacy.clone(), vec![4.0, 5.0]]).expect("batch");
    assert_eq!(batch.len(), 2);
}
