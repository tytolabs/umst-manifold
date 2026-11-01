// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Proof of THMC-SHRINKAGE-FROM-CEMENT-ROWS: the THMC shrinkage law reads every number from the registry rows of
//! `constants_registry::thmc_shrinkage` and refuses an input outside the range it is stated on, never clamping it into
//! the range. The law compiles under the thmc-coupled feature, which the proof enables.

use burn::tensor::{Data, Shape, Tensor};
use burn_ndarray::NdArray;
use umst_manifold::constants_registry::thmc_shrinkage as row;
use umst_manifold::constants_registry::Derivation;
use umst_manifold::physics::solvers::thmc::{
    mc2010_style_notional_shrink_strain, shrink_strain_from_saturation_loss,
    shrink_strain_from_saturation_loss_tensor, ShrinkageInputRefused,
};

type B = NdArray<f32>;

/// The input point at which the law's normalisations are one: the reference ratio and the reference age.
fn reference() -> (f32, f32) {
    (
        row::REFERENCE_BINDER_LIQUID_RATIO.value,
        row::REFERENCE_AGE_DAYS.value,
    )
}

#[test]
fn an_in_range_exposure_follows_the_law_in_each_input() {
    let (ratio, age) = reference();
    let dry = mc2010_style_notional_shrink_strain(ratio, 1.0, 0.0, age).expect("in range");
    assert!(dry > 0.0 && dry.is_finite());
    // the law is linear in the humidity deficit: half the humidity, half the strain
    let half =
        mc2010_style_notional_shrink_strain(ratio, 1.0, row::PERCENT_PER_UNIT.value / 2.0, age)
            .expect("in range");
    assert_eq!(half * 2.0, dry);
    // it grows with the root of the reaction extent: a quarter of the extent, half the strain
    let quarter = mc2010_style_notional_shrink_strain(ratio, 0.25, 0.0, age).expect("in range");
    assert_eq!(quarter * 2.0, dry);
    // and with the root of the age: a quarter of the reference age, half the strain
    let early = mc2010_style_notional_shrink_strain(ratio, 1.0, 0.0, age / 4.0).expect("in range");
    assert_eq!(early * 2.0, dry);
    // the saturation-loss law is linear in the loss
    let full = shrink_strain_from_saturation_loss(1.0, ratio, 1.0).expect("in range");
    let half_loss = shrink_strain_from_saturation_loss(0.5, ratio, 1.0).expect("in range");
    assert!(full > 0.0 && full.is_finite());
    assert_eq!(half_loss * 2.0, full);
}

#[test]
fn an_out_of_range_humidity_is_refused_by_its_row() {
    let (ratio, age) = reference();
    let above = row::PERCENT_PER_UNIT.value * 1.2;
    match mc2010_style_notional_shrink_strain(ratio, 1.0, above, age) {
        Err(ShrinkageInputRefused::OutsideRange { range, .. }) => {
            assert_eq!(range, row::UNIT_FRACTION_RANGE.name);
        }
        other => panic!("a humidity above saturation is refused, not clamped: {other:?}"),
    }
    assert!(matches!(
        mc2010_style_notional_shrink_strain(ratio, 1.0, f32::NAN, age),
        Err(ShrinkageInputRefused::NonFinite { .. })
    ));
}

#[test]
fn each_range_refuses_on_both_sides_instead_of_clamping() {
    let (ratio, age) = reference();
    let [ratio_low, ratio_high] = row::NORMALISED_RATIO_RANGE.value;
    for outside in [ratio_low / 2.0, ratio_high * 2.0] {
        assert!(
            mc2010_style_notional_shrink_strain(ratio * outside, 1.0, 0.0, age).is_err(),
            "normalised ratio {outside}"
        );
        assert!(shrink_strain_from_saturation_loss(0.5, ratio * outside, 1.0).is_err());
    }
    let [extent_low, _] = row::NOTIONAL_REACTION_EXTENT_RANGE.value;
    assert!(mc2010_style_notional_shrink_strain(ratio, extent_low / 2.0, 0.0, age).is_err());
    let [root_low, _] = row::SATURATION_REACTION_ROOT_RANGE.value;
    let below_root = (root_low / 2.0) * (root_low / 2.0);
    assert!(shrink_strain_from_saturation_loss(0.5, ratio, below_root).is_err());
    let [_, age_root_high] = row::AGE_ROOT_RANGE.value;
    let past = age * (age_root_high * 2.0) * (age_root_high * 2.0);
    assert!(mc2010_style_notional_shrink_strain(ratio, 1.0, 0.0, past).is_err());
    assert!(shrink_strain_from_saturation_loss(-0.1, ratio, 1.0).is_err());
}

#[test]
fn the_tensor_law_refuses_any_element_outside_its_range() {
    let d = Default::default();
    let (ratio, _) = reference();
    let alpha = Tensor::<B, 3>::full([1, 3, 1], 1.0_f32, &d);
    let inside = Tensor::<B, 3>::from_data(
        Data::new(vec![0.0_f32, 0.5, 1.0], Shape::new([1, 3, 1])),
        &d,
    );
    let got =
        shrink_strain_from_saturation_loss_tensor(inside, ratio, alpha.clone()).expect("in range");
    let scalar = shrink_strain_from_saturation_loss(1.0, ratio, 1.0).expect("in range");
    assert_eq!(got.into_data().value[2], scalar);
    let outside = Tensor::<B, 3>::from_data(
        Data::new(vec![0.0_f32, 0.5, 1.5], Shape::new([1, 3, 1])),
        &d,
    );
    assert!(matches!(
        shrink_strain_from_saturation_loss_tensor(outside, ratio, alpha),
        Err(ShrinkageInputRefused::OutsideRange {
            input: "saturation loss",
            ..
        })
    ));
}

#[test]
fn the_coefficients_are_typed_absences_naming_their_follow_up() {
    for coeff in [row::NOTIONAL_SHRINK_COEFF, row::SATURATION_SHRINK_COEFF] {
        match coeff.derivation {
            Some(Derivation::Absent { reason }) => {
                assert!(
                    reason.contains("THMC-SHRINKAGE-COEFFICIENTS-SOURCED"),
                    "{}",
                    coeff.name
                );
            }
            other => panic!(
                "{} is a typed absence until a source lands: {other:?}",
                coeff.name
            ),
        }
    }
}
