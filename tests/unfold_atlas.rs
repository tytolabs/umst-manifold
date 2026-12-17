// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `ATLAS-STATE-DOUBLE-CATEGORY` (Law L-H).

use umst_manifold::solve::atlas::{Atlas, AtlasRefusal, FaceLaw, MaterialState, Move, Section};

fn two_cell_section() -> Section<&'static str> {
    Section {
        cells: vec![
            MaterialState {
                cell_id: 1,
                level: 0,
                free_energy: 10.0,
                conserved_mass: 4.0,
            },
            MaterialState {
                cell_id: 2,
                level: 0,
                free_energy: 6.0,
                conserved_mass: 2.0,
            },
        ],
        seams: vec![FaceLaw {
            seam: "interface_1_2",
            left_cell: 1,
            right_cell: 2,
            flux: 3.5,
        }],
    }
}

#[test]
fn refine_then_coarsen_preserves_summed_face_flux_and_energy() {
    let atlas = Atlas::new(two_cell_section()).expect("valid atlas");
    let flux_before = atlas.section().total_face_flux();
    let energy_before = atlas.section().total_free_energy();

    let refined = atlas
        .refine(1, 10, 11, "interior_10_11")
        .expect("refine cell 1");
    assert_eq!(refined.section().cells.len(), 3);
    assert!((refined.section().total_face_flux() - flux_before).abs() < 1e-12);
    assert!((refined.section().total_free_energy() - energy_before).abs() < 1e-12);

    let coarsened = refined.coarsen(10, 11, 1).expect("coarsen back to 1");
    assert_eq!(coarsened.section().cells.len(), 2);
    assert!((coarsened.section().total_face_flux() - flux_before).abs() < 1e-12);
    assert!((coarsened.section().total_free_energy() - energy_before).abs() < 1e-12);
}

#[test]
fn interchange_law_and_atomic_adapt_rollback() {
    let atlas = Atlas::new(two_cell_section()).expect("valid atlas");
    let relax_then_refine = atlas
        .then(&Move::Relax {
            cell_id: 1,
            retention: 0.8,
        })
        .expect("relax")
        .refine(1, 10, 11, "inner")
        .expect("refine");
    let refine_then_relax = atlas
        .refine(1, 10, 11, "inner")
        .expect("refine")
        .then(&Move::Relax {
            cell_id: 10,
            retention: 0.8,
        })
        .expect("relax 10")
        .then(&Move::Relax {
            cell_id: 11,
            retention: 0.8,
        })
        .expect("relax 11");

    assert!(
        (relax_then_refine.section().total_free_energy()
            - refine_then_relax.section().total_free_energy())
        .abs()
            < 1e-12
    );

    let mut atomic = atlas.clone();
    let res = atomic.adapt(&[
        Move::Relax {
            cell_id: 1,
            retention: 0.5,
        },
        Move::Relax {
            cell_id: 999,
            retention: 0.5,
        },
    ]);
    assert_eq!(res, Err(AtlasRefusal::CellNotFound(999)));
    assert_eq!(atomic, atlas, "failed adapt must leave atlas unchanged");
}
