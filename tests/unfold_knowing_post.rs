// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold knowing-fibre posting tests (`UNFOLD-KNOWING-POST`).

use umst_manifold::solve::atlas::{Atlas, MaterialState, Section};
use umst_manifold::solve::knowing_post::{KnowingLedger, KnowingPostRefusal};

#[test]
fn converged_atlas_posts_bits_and_landauer_floor_and_refuses_sub_landauer_spend() {
    let atlas = Atlas::new(Section::<u32> {
        cells: vec![MaterialState {
            cell_id: 1,
            level: 0,
            free_energy: 5.0,
            conserved_mass: 2.0,
        }],
        seams: Vec::new(),
    })
    .expect("atlas");

    let mut ledger = KnowingLedger::new();
    assert!(ledger.is_empty());

    let entry = ledger
        .post_converged(&atlas, 16.0, 300.0, 1.0e-12)
        .expect("valid knowing post");
    assert_eq!(entry.cell_count, 1);
    assert!(entry.landauer_floor_joules > 0.0);
    assert_eq!(ledger.len(), 1);
    assert!((ledger.total_bits() - 16.0).abs() < 1e-12);
    assert!(ledger.total_landauer_floor_joules() > 0.0);

    let sub_landauer = ledger.post_converged(&atlas, 16.0, 300.0, 1.0e-30);
    assert!(matches!(
        sub_landauer,
        Err(KnowingPostRefusal::BelowLandauerFloor { .. })
    ));
}
