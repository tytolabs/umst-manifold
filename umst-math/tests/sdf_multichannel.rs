// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for geometric multi-channel SDF (`SDF-MULTICHANNEL-GEOMETRIC`).

use umst_math::manifold::multichannel::{
    GeometricMultiChannelSdf, MaterialChannelId, MultiChannelRefusal,
};

#[test]
fn sdf_multichannel_selects_argmin_material_and_exact_layer_boundary_gap() {
    let channels = [
        (MaterialChannelId(10), 0.75_f64),
        (MaterialChannelId(20), -0.25_f64),
        (MaterialChannelId(30), 0.15_f64),
    ];
    let sample = GeometricMultiChannelSdf::new(&channels)
        .evaluate()
        .expect("valid multichannel sdf");
    assert_eq!(sample.active_material, MaterialChannelId(20));
    assert!((sample.min_distance - (-0.25_f64)).abs() < 1e-15);
    assert!(
        (sample.layer_boundary_gap.expect("boundary gap") - 0.40_f64).abs() < 1e-15,
        "layer boundary gap must equal second_min - min_distance (0.15 - (-0.25) = 0.40)"
    );
}

#[test]
fn sdf_multichannel_refuses_empty_duplicate_and_non_finite_channels() {
    assert_eq!(
        GeometricMultiChannelSdf::new(&[]).evaluate(),
        Err(MultiChannelRefusal::EmptyChannels)
    );
    let dup = [
        (MaterialChannelId(5), 0.1_f64),
        (MaterialChannelId(5), 0.2_f64),
    ];
    assert_eq!(
        GeometricMultiChannelSdf::new(&dup).evaluate(),
        Err(MultiChannelRefusal::DuplicateChannel {
            channel: MaterialChannelId(5),
        })
    );
    let bad = [
        (MaterialChannelId(1), 0.1_f64),
        (MaterialChannelId(2), f64::NAN),
    ];
    assert_eq!(
        GeometricMultiChannelSdf::new(&bad).evaluate(),
        Err(MultiChannelRefusal::NonFiniteDistance {
            channel: MaterialChannelId(2),
        })
    );
}
