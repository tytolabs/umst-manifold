// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `MATERIAL-STATE-LATTICE-SHEAF`: two-material heat & mass exchange gated by
//! `umst_algebra::discrete_cbf`, DEC `ScalarChannelIdx`, UCRS `UcrsObservedAt`, scale-functor
//! refinement preserving dissipation, planted energy-creating face refused by barrier, and gluing.

use umst_algebra::discrete_cbf::{BarrierRate, ExactRat};
use umst_manifold::core::dec_typestate::ScalarChannelIdx;
use umst_manifold::core::material_state_lattice::{
    FaceExchange, LatticeCell, LatticeSheafRefusal, MaterialStateLattice,
};
use umst_math::exact::Rational;
use umst_ucrs::observation::{StampTier, UcrsObservedAt};

fn rat(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("exact rational")
}

fn rate() -> BarrierRate {
    BarrierRate::try_new(ExactRat::new(1, 2).expect("half")).expect("valid barrier rate")
}

fn stamp(seq: u64) -> UcrsObservedAt {
    UcrsObservedAt {
        stamp_tier: StampTier::UcrsTier2,
        ucrs_seq: Some(seq),
        phase_entropy_bits_q: None,
        phase_entropy_bits_scale: None,
        credit_head_bits_q: None,
        credit_head_bits_scale: None,
        wall_ms: None,
    }
}

#[test]
fn two_material_exchange_gluing_and_scale_refinement_preserve_cbf_admissibility() {
    let ch = ScalarChannelIdx::try_new(1).expect("valid DEC scalar channel");
    let cell_a = LatticeCell {
        id: 1,
        material_tag: "matrix_a".to_owned(),
        dec_channel: ch,
        temperature_k: rat(310, 1),
        chemical_potential_j_mol: rat(500, 1),
    };
    let cell_b = LatticeCell {
        id: 2,
        material_tag: "inclusion_b".to_owned(),
        dec_channel: ch,
        temperature_k: rat(300, 1),
        chemical_potential_j_mol: rat(450, 1),
    };
    let cell_c = LatticeCell {
        id: 3,
        material_tag: "coating_c".to_owned(),
        dec_channel: ch,
        temperature_k: rat(295, 1),
        chemical_potential_j_mol: rat(420, 1),
    };

    let lat_ab = MaterialStateLattice {
        cells: vec![cell_a, cell_b.clone()],
        faces: vec![FaceExchange {
            face_id: 10,
            left_cell: 1,
            right_cell: 2,
            heat_flux_w: Some(rat(5, 2)),
            mass_flux_mol_s: Some(rat(1, 10)),
            thermal_force_inv_k: rat(1, 1000),
            chemical_force_j_mol_k: rat(1, 20),
        }],
        stamp: stamp(807_700),
    };
    let d_ab = lat_ab.verify_admissible(rate()).expect("passive exchange admitted");
    assert!(d_ab > Rational::int(0));

    // Scale-functor refinement preserves total exact dissipation.
    let refined = lat_ab.refine_scale().expect("refine scale");
    assert_eq!(refined.faces.len(), 2);
    assert_eq!(refined.verify_admissible(rate()).expect("refined admitted"), d_ab);

    let lat_bc = MaterialStateLattice {
        cells: vec![cell_b, cell_c],
        faces: vec![FaceExchange {
            face_id: 11,
            left_cell: 2,
            right_cell: 3,
            heat_flux_w: Some(rat(3, 2)),
            mass_flux_mol_s: None,
            thermal_force_inv_k: rat(1, 1000),
            chemical_force_j_mol_k: Rational::int(0),
        }],
        stamp: stamp(807_701),
    };
    let d_bc = lat_bc.verify_admissible(rate()).expect("second lattice admitted");
    let glued = lat_ab.glue(&lat_bc, rate()).expect("gluing preserves admissibility");
    let d_glued = glued.verify_admissible(rate()).expect("glued admissible");
    assert_eq!(d_glued, d_ab.checked_add(d_bc).expect("exact sum"));
}

#[test]
fn planted_energy_creating_face_and_missing_exchange_are_refused_by_cbf() {
    let ch = ScalarChannelIdx::try_new(1).expect("valid DEC scalar channel");
    let cells = vec![
        LatticeCell {
            id: 1,
            material_tag: "a".to_owned(),
            dec_channel: ch,
            temperature_k: rat(300, 1),
            chemical_potential_j_mol: rat(100, 1),
        },
        LatticeCell {
            id: 2,
            material_tag: "b".to_owned(),
            dec_channel: ch,
            temperature_k: rat(300, 1),
            chemical_potential_j_mol: rat(100, 1),
        },
    ];

    let bad = MaterialStateLattice {
        cells: cells.clone(),
        faces: vec![FaceExchange {
            face_id: 99,
            left_cell: 1,
            right_cell: 2,
            heat_flux_w: Some(rat(-4, 1)),
            mass_flux_mol_s: None,
            thermal_force_inv_k: rat(1, 100),
            chemical_force_j_mol_k: Rational::int(0),
        }],
        stamp: stamp(807_702),
    };
    assert!(matches!(
        bad.verify_admissible(rate()),
        Err(LatticeSheafRefusal::EnergyCreationBarrier { face_id: 99, .. })
    ));

    let absent_face = MaterialStateLattice {
        cells,
        faces: vec![FaceExchange {
            face_id: 100,
            left_cell: 1,
            right_cell: 2,
            heat_flux_w: None,
            mass_flux_mol_s: None,
            thermal_force_inv_k: rat(1, 100),
            chemical_force_j_mol_k: Rational::int(0),
        }],
        stamp: stamp(807_703),
    };
    assert_eq!(
        absent_face.verify_admissible(rate()),
        Err(LatticeSheafRefusal::MissingFaceExchange { face_id: 100 })
    );
}
