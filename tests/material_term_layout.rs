// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `MATERIAL-TERM-STATE-LAYOUT`: lowering recursive `MaterialTerm::Mix` of
//! `Process("hydration")` and `Process("cure")` gives distinct columns above
//! `UMST_SCALAR_CHANNEL_COUNT`, `Couple(Hygro)` claims `Humidity`, a two-cell complex
//! yields `modes * faces` 2-form flux columns over explicit `faces_b2`, and unitless channels
//! or governance scores in the physical bank are refused.

use umst_algebra::Rat;
use umst_cartridge_api::material_class::GradeId;
use umst_cartridge_api::material_term::{
    AtomKind, AtomSet, Constituent, ConstituentRole, CouplingTensor, FieldAtom, Fraction,
    Interface, MaterialTerm, Microstructure, NonEmptyConstituents, RefineWindow, StateOfMatter,
};
use umst_manifold::core::material_term_layout::{
    lower_material_term, DecDegree, EnergyFormGroup, TermLayoutRefusal,
};
use umst_manifold::core::umst_schema::UMST_SCALAR_CHANNEL_COUNT;

fn phase(id: &str) -> MaterialTerm {
    MaterialTerm::Phase {
        row: GradeId::new(id),
        atoms: AtomSet::try_new([AtomKind::Continuum]).expect("atom set"),
        state: StateOfMatter::Solid,
    }
}

fn process(label: &str, inner: MaterialTerm) -> MaterialTerm {
    MaterialTerm::Process {
        window: RefineWindow {
            label: label.to_owned(),
            delta_f: Rat::new(0, 1),
            work_in: Rat::new(1, 1),
            kbt_info: Rat::new(0, 1),
        },
        material: Box::new(inner),
    }
}

#[test]
fn lowering_recursive_material_term_assigns_distinct_columns_above_scalar_channel_count() {
    let hyd = process("hydration", phase("cement_opc"));
    let cure = process("cure", phase("epoxy_matrix"));
    let half = Fraction::try_new(1, 2).expect("half");
    let parts = NonEmptyConstituents::try_new(vec![
        Constituent {
            term: hyd,
            role: ConstituentRole::Matrix,
            fraction: half,
        },
        Constituent {
            term: cure,
            role: ConstituentRole::Reinforcement,
            fraction: half,
        },
    ])
    .expect("unit sum");
    let mix = MaterialTerm::Mix {
        micro: Microstructure::InclusionMatrix,
        parts,
        interface: Interface::PerfectlyBonded,
    };
    let hygro_coupled = MaterialTerm::Couple {
        material: Box::new(mix),
        field: FieldAtom::Hygro,
        coupling: CouplingTensor {
            schur_psd_verified: true,
            onsager_psd_verified: true,
        },
    };

    let face_modes = [
        ("heat_flux", "W/m^2", EnergyFormGroup::Thermal),
        ("moisture_flux", "kg/(m^2*s)", EnergyFormGroup::Hygro),
    ];
    let faces_b2 = [[0, 1], [1, 2]];
    let layout = lower_material_term(&hygro_coupled, &face_modes, &faces_b2).expect("lower");

    let hyd_col = layout.column_index("hydration").expect("hydration column");
    let cure_col = layout.column_index("cure").expect("cure column");
    let hum_col = layout.column_index("Humidity").expect("Humidity column");
    assert!(hyd_col >= UMST_SCALAR_CHANNEL_COUNT);
    assert!(cure_col >= UMST_SCALAR_CHANNEL_COUNT);
    assert!(hum_col >= UMST_SCALAR_CHANNEL_COUNT);
    assert_ne!(hyd_col, cure_col, "hydration and cure must occupy distinct columns");
    assert_ne!(hum_col, hyd_col);
    assert_ne!(hum_col, cure_col);

    assert_eq!(layout.faces_b2, faces_b2);
    assert_eq!(layout.face_flux_columns.len(), 4);
    assert!(layout
        .face_flux_columns
        .iter()
        .all(|c| c.dec_degree == DecDegree::TwoForm));
}

#[test]
fn unitless_flux_mode_and_governance_score_in_physical_bank_are_refused() {
    let term = phase("concrete_c30");
    assert_eq!(
        lower_material_term(
            &term,
            &[("heat_flux", "  ", EnergyFormGroup::Thermal)],
            &[[0, 1]]
        ),
        Err(TermLayoutRefusal::MissingUnit {
            column: "heat_flux_face_0".to_owned()
        })
    );

    let gov_term = process("governance_score", phase("concrete_c30"));
    assert_eq!(
        lower_material_term(
            &gov_term,
            &[("heat_flux", "W/m^2", EnergyFormGroup::Thermal)],
            &[[0, 1]]
        ),
        Err(TermLayoutRefusal::GovernanceScoreInPhysicalBank(
            "governance_score".to_owned()
        ))
    );
}
