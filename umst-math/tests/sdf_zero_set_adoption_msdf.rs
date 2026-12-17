// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Cell `FORMAL-SDF-EXPORT-ZERO-SET-BOUND-AND-FORGETFUL-FUNCTOR` (`sdf_zero_set_adoption_msdf`):
//! Law F1 adoption calling production `GeometricMultiChannelSdf::verify_zero_set_level_bound`:
//! - A refined level with $\sup |f - g| \le \varepsilon < m \delta$ has its zero set within
//!   $\varepsilon / m$ of the exact term;
//! - A coarse level with $\varepsilon \ge m \delta$ is refused;
//! - An unwitnessed multi-channel `min` seam is refused.

use umst_math::exact::Rational;
use umst_math::manifold::multichannel::{
    GeometricMultiChannelSdf, MaterialChannelId, MultiChannelF1Refusal, MultiChannelGmWitness,
};
use umst_math::manifold::sdf::{Sdf, SphereSdf};

#[test]
fn refined_msdf_level_lies_within_eps_over_m_of_exact_term() {
    let inner = SphereSdf {
        c: [0.0, 0.0, 0.0],
        r: 1.0,
    };
    let outer = SphereSdf {
        c: [0.0, 0.0, 0.0],
        r: 2.0,
    };
    let query = [1.04, 0.0, 0.0];
    let channels = [
        (MaterialChannelId(1), inner.dist(query)),
        (MaterialChannelId(2), outer.dist(query)),
    ];

    let witness = MultiChannelGmWitness {
        m: Rational::ONE,
        delta: Rational::new(1, 4).expect("1/4"),
    };
    let eps = Rational::new(1, 20).expect("1/20");
    let (sample, radius_bound) = GeometricMultiChannelSdf::new(&channels)
        .verify_zero_set_level_bound(Some(witness), eps)
        .expect("refined level admitted");

    assert_eq!(radius_bound, Rational::new(1, 20).expect("1/20"));
    assert_eq!(sample.active_material, MaterialChannelId(2));
    assert!(inner.dist(query).abs() <= 0.05);
    assert!(sample.layer_boundary_gap.expect("two channels") > 0.0);
}

#[test]
fn msdf_level_with_eps_at_or_above_m_delta_and_unwitnessed_seam_are_refused() {
    let channels = [(MaterialChannelId(1), 0.04), (MaterialChannelId(2), -0.96)];
    let msdf = GeometricMultiChannelSdf::new(&channels);
    let witness = MultiChannelGmWitness {
        m: Rational::new(3, 4).expect("3/4"),
        delta: Rational::new(1, 2).expect("1/2"),
    };

    let at_boundary = Rational::new(3, 8).expect("3/8");
    let at_boundary_res = msdf.verify_zero_set_level_bound(Some(witness), at_boundary);
    assert_eq!(
        at_boundary_res,
        Err(MultiChannelF1Refusal::ErrorExceedsBand {
            eps: at_boundary,
            band_limit: Rational::new(3, 8).expect("3/8"),
        })
    );

    let above_boundary = Rational::new(1, 2).expect("1/2");
    let above_res = msdf.verify_zero_set_level_bound(Some(witness), above_boundary);
    assert!(matches!(
        above_res,
        Err(MultiChannelF1Refusal::ErrorExceedsBand { .. })
    ));

    let no_witness_res =
        msdf.verify_zero_set_level_bound(None, Rational::new(1, 20).expect("1/20"));
    assert_eq!(no_witness_res, Err(MultiChannelF1Refusal::NoGmWitness));
}
