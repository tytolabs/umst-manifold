// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `ADAPTIVE-SEAM-PASSIVITY-CERTIFICATE`.

use umst_algebra::discrete_cbf::{BarrierRateRefuse, Decay, ExactRat};
use umst_manifold::solve::adaptive_seam_passivity_certificate::{
    certify_seam_passivity, MacroStepBarrierInput, SeamFacePayload, SeamPassivityRefusal,
};
use umst_manifold::solve::atlas::FaceLaw;

fn rat(num: i128, den: i128) -> ExactRat {
    ExactRat::new(num, den).expect("test rational denominator is non-zero")
}

fn passive_face(face_id: u64, flux: f64, diss_num: i128, diss_den: i128) -> SeamFacePayload<u32> {
    SeamFacePayload {
        face_id,
        face_law: FaceLaw {
            seam: face_id as u32,
            left_cell: face_id,
            right_cell: face_id + 1,
            flux,
        },
        dissipation: rat(diss_num, diss_den),
        l_ds: ExactRat::ZERO,
        m_de: ExactRat::ZERO,
    }
}

#[test]
fn passive_n_faces_certify_exact_sum_and_macro_step_cbf() {
    let seams = vec![
        passive_face(10, 0.25, 1, 4),
        passive_face(20, -0.10, 1, 2),
        passive_face(30, 0.05, 3, 4),
        passive_face(40, 0.40, 0, 1),
        passive_face(50, -0.15, 1, 2),
    ];
    let barrier = MacroStepBarrierInput {
        h_prev: Some(rat(4, 1)),
        h_next: rat(7, 2),
        gamma: rat(1, 4),
    };

    let cert = certify_seam_passivity(&seams, barrier).expect("passive seam set must certify");
    assert_eq!(cert.face_count, 5);
    assert_eq!(cert.face_ids, vec![10, 20, 30, 40, 50]);
    assert_eq!(cert.total_dissipation, rat(2, 1));
    assert!((cert.total_face_flux - 0.45).abs() < 1.0e-12);
    assert!(cert.cbf_verdict.admits());
    assert_eq!(cert.cbf_verdict.decay, Decay::Holds { floor: rat(3, 1) });
}

#[test]
fn injected_energy_source_on_one_of_n_faces_localises_to_exact_face_id() {
    let face_ids = [101_u64, 202, 303, 404, 505, 606];
    let barrier = MacroStepBarrierInput {
        h_prev: None,
        h_next: rat(5, 1),
        gamma: rat(1, 2),
    };

    for (bad_idx, &expected_face_id) in face_ids.iter().enumerate() {
        let mut seams: Vec<SeamFacePayload<u32>> = face_ids
            .iter()
            .map(|&id| passive_face(id, 0.1, 1, 5))
            .collect();
        let injected_source = rat(-3, 100);
        seams[bad_idx].dissipation = injected_source;

        let err = certify_seam_passivity(&seams, barrier)
            .expect_err("energy source on one seam face must be refused");
        assert_eq!(
            err,
            SeamPassivityRefusal::FaceEnergySource {
                face_id: expected_face_id,
                dissipation: rat(-3, 100),
            }
        );
    }
}

#[test]
fn generic_degeneracy_violation_localises_to_exact_face_id() {
    let barrier = MacroStepBarrierInput {
        h_prev: None,
        h_next: rat(2, 1),
        gamma: rat(1, 2),
    };

    let mut seams_l = vec![
        passive_face(7, 0.1, 1, 4),
        passive_face(8, 0.2, 1, 4),
        passive_face(9, 0.3, 1, 4),
    ];
    seams_l[1].l_ds = rat(1, 1000);
    let err_l =
        certify_seam_passivity(&seams_l, barrier).expect_err("non-zero L*dS must be refused");
    assert_eq!(
        err_l,
        SeamPassivityRefusal::GenericDegeneracyViolated {
            face_id: 8,
            l_ds: rat(1, 1000),
            m_de: ExactRat::ZERO,
        }
    );

    let mut seams_m = vec![
        passive_face(11, 0.1, 1, 4),
        passive_face(12, 0.2, 1, 4),
        passive_face(13, 0.3, 1, 4),
    ];
    seams_m[2].m_de = rat(-1, 500);
    let err_m =
        certify_seam_passivity(&seams_m, barrier).expect_err("non-zero M*dE must be refused");
    assert_eq!(
        err_m,
        SeamPassivityRefusal::GenericDegeneracyViolated {
            face_id: 13,
            l_ds: ExactRat::ZERO,
            m_de: rat(-1, 500),
        }
    );
}

#[test]
fn macro_step_discrete_cbf_and_structural_refusals_are_typed() {
    let seams = vec![passive_face(1, 0.5, 1, 2), passive_face(2, -0.2, 1, 2)];

    let decay_violated = certify_seam_passivity(
        &seams,
        MacroStepBarrierInput {
            h_prev: Some(rat(4, 1)),
            h_next: rat(5, 2),
            gamma: rat(1, 4),
        },
    )
    .expect_err("decay below (1 - gamma) * h_prev must refuse");
    assert!(matches!(
        decay_violated,
        SeamPassivityRefusal::MacroStepBarrierViolated { verdict }
            if !verdict.admits() && matches!(verdict.decay, Decay::Violated { .. })
    ));

    let negative_h = certify_seam_passivity(
        &seams,
        MacroStepBarrierInput {
            h_prev: None,
            h_next: rat(-1, 10),
            gamma: rat(1, 2),
        },
    )
    .expect_err("negative h_next must refuse");
    assert!(matches!(
        negative_h,
        SeamPassivityRefusal::MacroStepBarrierViolated { verdict }
            if !verdict.non_negative && !verdict.admits()
    ));

    let bad_rate = certify_seam_passivity(
        &seams,
        MacroStepBarrierInput {
            h_prev: None,
            h_next: rat(1, 1),
            gamma: rat(3, 2),
        },
    )
    .expect_err("gamma > 1 must refuse");
    assert_eq!(
        bad_rate,
        SeamPassivityRefusal::InvalidBarrierRate(BarrierRateRefuse::AboveOne)
    );

    let empty_err = certify_seam_passivity::<u32>(
        &[],
        MacroStepBarrierInput {
            h_prev: None,
            h_next: rat(1, 1),
            gamma: rat(1, 2),
        },
    )
    .expect_err("empty seam set must refuse");
    assert_eq!(empty_err, SeamPassivityRefusal::EmptySeamSet);

    let dup_seams = vec![passive_face(42, 0.1, 1, 2), passive_face(42, 0.2, 1, 2)];
    let dup_err = certify_seam_passivity(
        &dup_seams,
        MacroStepBarrierInput {
            h_prev: None,
            h_next: rat(1, 1),
            gamma: rat(1, 2),
        },
    )
    .expect_err("duplicate face_id must refuse");
    assert_eq!(
        dup_err,
        SeamPassivityRefusal::DuplicateFaceId { face_id: 42 }
    );

    let nan_seams = vec![passive_face(99, f64::NAN, 1, 2)];
    let nan_err = certify_seam_passivity(
        &nan_seams,
        MacroStepBarrierInput {
            h_prev: None,
            h_next: rat(1, 1),
            gamma: rat(1, 2),
        },
    )
    .expect_err("non-finite flux must refuse");
    assert_eq!(
        nan_err,
        SeamPassivityRefusal::NonFiniteFaceFlux { face_id: 99 }
    );
}
