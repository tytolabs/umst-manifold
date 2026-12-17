// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `MSDF-ATLAS-COVER-BRIDGE`:
//! - Supplies `H` from an `umst_math::manifold` octree/SDF hierarchy node.
//! - Refines an Atlas cell and its coupled MSDF node simultaneously (`h -> h / 2`).
//! - Commutes lowering with exact zero defect when flux & field evaluation match, and nonzero
//!   defect when fine evaluation diverges from coarse evaluation.
//! - Preserves K16 seam contact flag across refined child nodes.

use umst_manifold::solve::atlas::{AtlasRefusal, FaceLaw, MaterialState, Section};
use umst_manifold::solve::msdf_cover::{BoxCellBounds, MsdfAtlasCoverBridge, MsdfNode};
use umst_math::exact::Rational;

#[test]
fn msdf_atlas_cover_bridge_refines_seam_contact_node_with_octree_and_defect() {
    let section = Section {
        cells: vec![MaterialState {
            cell_id: 1,
            level: 0,
            free_energy: 4.0,
            conserved_mass: 1.0,
        }],
        seams: vec![FaceLaw {
            seam: 10u32,
            left_cell: 1,
            right_cell: 1,
            flux: 0.25,
        }],
    };
    let h0 = Rational::new(1, 1).expect("unit h0");
    let node = MsdfNode::from_box_cell(
        0,
        1,
        0,
        h0,
        BoxCellBounds {
            center: [0.0, 0.0, 0.0],
            half_extents: [1.0, 1.0, 1.0],
        },
        2.5,
        true,
    );
    assert!(node.center_sdf < 0.0);

    let bridge = MsdfAtlasCoverBridge::new(section, vec![node]).expect("bridge");
    assert_eq!(bridge.seam_contact_count(), 1);

    let commuting = bridge
        .refine_coupled(1, 2, 3, 20u32, 2.5)
        .expect("commuting refine");
    assert_eq!(commuting.dyadic_ratio, Rational::new(1, 2).expect("1/2"));
    assert_eq!(commuting.bridge.seam_contact_count(), 2);
    assert!(commuting.lowering_defect.abs() < 1e-12);

    let non_commuting = bridge
        .refine_coupled(1, 2, 3, 20u32, 3.25)
        .expect("non-commuting refine");
    assert!((non_commuting.lowering_defect - 0.75).abs() < 1e-12);

    let missing = bridge.refine_coupled(99, 2, 3, 20u32, 2.5);
    assert!(matches!(missing, Err(AtlasRefusal::CellNotFound(99))));
}
