// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `mitc_slender_column` (`DIA-C5-MITC`):
//! verifies that MITC thin-plate elements agree pointwise with the Kirchhoff reference on slender
//! columns within the reported exact rational envelope, and that `Q1_HEX_ELASTICITY_KIRCHHOFF_WIRED`
//! is flipped on that evidence.

use umst_manifold::physics::hex_elasticity::{
    mitc_slender_column_verify, q1_hex_elasticity_honest_posture_bundle,
    q1_hex_elasticity_posture_honest, q1_hex_elasticity_refuse_overclaim, MitcColumnRefusal,
    MitcSlenderColumn,
};
use umst_math::exact::Rational;

fn rat(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("valid rational")
}

#[test]
fn mitc_slender_column_agrees_pointwise_with_kirchhoff_within_envelope_and_flips_flag() {
    let probe = q1_hex_elasticity_honest_posture_bundle();
    assert!(
        probe.kirchhoff_wired,
        "Q1_HEX_ELASTICITY_KIRCHHOFF_WIRED must flip to true on DIA-C5-MITC evidence"
    );
    assert!(q1_hex_elasticity_posture_honest(&probe));
    q1_hex_elasticity_refuse_overclaim(&probe).expect("posture consistent");

    // Slender column h/L = 1/50 with N = 16 MITC elements:
    // Bending discretization error + Timoshenko transverse shear is well below 0.5% (1/200).
    let col = MitcSlenderColumn {
        length: rat(1, 1),
        width: rat(1, 1),
        thickness: rat(1, 50),
        young_modulus: rat(1000, 1),
        poisson_ratio: rat(3, 10),
        tip_load: rat(1, 1),
        elements: 16,
    };
    let bound = rat(1, 200);
    let env = mitc_slender_column_verify(&col, bound).expect("MITC slender column within 0.5%");

    assert_eq!(env.stations.len(), 17);
    assert_eq!(env.pointwise_mitc.len(), 17);
    assert_eq!(env.pointwise_kirchhoff.len(), 17);
    assert_eq!(env.pointwise_mitc[0], rat(0, 1));
    assert_eq!(env.pointwise_kirchhoff[0], rat(0, 1));
    assert!(env.max_pointwise_rel_err <= bound);
    assert!(env.pointwise_mitc[16] > rat(0, 1));
}

#[test]
fn mitc_refinement_and_slenderness_reduce_kirchhoff_envelope_monotonically() {
    let coarse = MitcSlenderColumn {
        length: rat(1, 1),
        width: rat(1, 1),
        thickness: rat(1, 20),
        young_modulus: rat(1000, 1),
        poisson_ratio: rat(3, 10),
        tip_load: rat(1, 1),
        elements: 4,
    };
    let slender_fine = MitcSlenderColumn {
        thickness: rat(1, 100),
        elements: 16,
        ..coarse
    };

    let e_coarse = mitc_slender_column_verify(&coarse, rat(1, 10)).expect("coarse admitted");
    let e_fine =
        mitc_slender_column_verify(&slender_fine, rat(1, 1000)).expect("slender fine < 0.1%");
    assert!(e_fine.max_pointwise_rel_err < e_coarse.max_pointwise_rel_err);
}

#[test]
fn tight_envelope_and_invalid_inputs_are_refused() {
    // Stocky beam (h/L = 1/2) has significant shear deformation -> refuses 0.1% Kirchhoff envelope.
    let stocky = MitcSlenderColumn {
        length: rat(1, 1),
        width: rat(1, 1),
        thickness: rat(1, 2),
        young_modulus: rat(1000, 1),
        poisson_ratio: rat(3, 10),
        tip_load: rat(1, 1),
        elements: 8,
    };
    let err = mitc_slender_column_verify(&stocky, rat(1, 1000))
        .expect_err("stocky beam exceeds 0.1% Kirchhoff envelope");
    assert!(matches!(err, MitcColumnRefusal::EnvelopeExceeded { .. }));

    // Zero elements refused.
    let zero_el = MitcSlenderColumn {
        elements: 0,
        ..stocky
    };
    assert_eq!(
        mitc_slender_column_verify(&zero_el, rat(1, 10)),
        Err(MitcColumnRefusal::ZeroElements)
    );

    // Invalid Poisson ratio nu = 1/2 refused.
    let bad_nu = MitcSlenderColumn {
        poisson_ratio: rat(1, 2),
        ..stocky
    };
    assert_eq!(
        mitc_slender_column_verify(&bad_nu, rat(1, 10)),
        Err(MitcColumnRefusal::InvalidPoisson(rat(1, 2)))
    );
}
