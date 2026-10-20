// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The tensor update of the control barrier function refuses a negative dissipation and a reading
//! that does not convert to a finite number; neither is clamped or read as zero.

use burn::tensor::Tensor;
use burn_ndarray::{NdArray, NdArrayDevice};
use umst_manifold::ai::cbf::{
    dissipation_cell_verdicts, DissipationVerdict, ReadingChannel, TensorUpdateRefusal,
    ThermodynamicCBF,
};
use umst_manifold::core::error_boundary::CbfReject;

type B = NdArray<f32>;

const TEMPERATURE_K: f64 = 300.0;
const CREDIT_J: f64 = 1.0e-9;

fn cbf() -> ThermodynamicCBF {
    let mut cbf = ThermodynamicCBF::new(TEMPERATURE_K, CREDIT_J);
    cbf.k_phys_dint_to_joules = 1.0;
    cbf
}

fn vec1(values: &[f32]) -> Tensor<B, 1> {
    Tensor::<B, 1>::from_floats(values, &NdArrayDevice::default())
}

#[test]
fn batch_with_total_dissipation_minus_one_is_refused_and_debits_nothing() {
    let mut cbf = cbf();
    let err = cbf
        .verify_tensor_update_typed(vec1(&[-1.0]), vec1(&[0.0]))
        .expect_err("total dissipation -1 must be refused");
    assert_eq!(
        err,
        TensorUpdateRefusal::NegativeDissipation {
            cell: 0,
            joules_per_unit: -1.0
        }
    );
    assert_eq!(cbf.available_credit_joules, CREDIT_J);
    let projected = cbf
        .verify_tensor_update(vec1(&[-1.0]), vec1(&[0.0]))
        .expect_err("the CbfReject projection refuses too");
    assert!(
        matches!(projected, CbfReject::ClausiusDuhemViolation { generalized_entropy } if generalized_entropy == -1.0)
    );
}

#[test]
fn a_negative_cell_is_named_even_when_the_batch_total_is_positive() {
    let mut cbf = cbf();
    let err = cbf
        .verify_tensor_update_typed(vec1(&[5.0, -1.0, 7.0]), vec1(&[0.0]))
        .expect_err("a cell with negative dissipation is refused");
    assert_eq!(
        err,
        TensorUpdateRefusal::NegativeDissipation {
            cell: 1,
            joules_per_unit: -1.0
        }
    );
}

#[test]
fn nan_dissipation_conversion_is_refused_with_its_cell() {
    let mut cbf = cbf();
    let err = cbf
        .verify_tensor_update_typed(vec1(&[0.0, f32::NAN]), vec1(&[0.0]))
        .expect_err("NaN dissipation must be refused");
    assert_eq!(
        err,
        TensorUpdateRefusal::NonFiniteReading {
            channel: ReadingChannel::Dissipation,
            cell: 1
        }
    );
    assert_eq!(cbf.available_credit_joules, CREDIT_J);
}

#[test]
fn nan_and_infinite_information_gain_are_refused_not_zero_bits() {
    let mut cbf = cbf();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let err = cbf
            .verify_tensor_update_typed(vec1(&[0.0]), vec1(&[1.0, bad]))
            .expect_err("a non-finite information gain must be refused");
        assert_eq!(
            err,
            TensorUpdateRefusal::NonFiniteReading {
                channel: ReadingChannel::InformationGain,
                cell: 1
            }
        );
    }
    assert_eq!(cbf.available_credit_joules, CREDIT_J);
}

#[test]
fn scalar_barrier_refuses_non_finite_inputs_instead_of_admitting_them() {
    let mut cbf = cbf();
    assert!(cbf.verify_and_deduct_update(f64::NAN, 1.0).is_err());
    assert!(cbf.verify_and_deduct_update(1.0, f64::NAN).is_err());
    assert!(cbf.verify_and_deduct_update(f64::INFINITY, 1.0).is_err());
    assert_eq!(cbf.available_credit_joules, CREDIT_J);
}

#[test]
fn non_finite_bridge_factor_is_refused() {
    let mut cbf = cbf();
    cbf.k_phys_dint_to_joules = f64::NAN;
    assert!(cbf
        .verify_tensor_update(vec1(&[1.0]), vec1(&[0.0]))
        .is_err());
}

#[test]
fn non_negative_finite_batch_still_admits_and_debits_landauer_cost() {
    let mut cbf = cbf();
    let expected = cbf.calculate_landauer_cost(4.0);
    let cost = cbf
        .verify_tensor_update(vec1(&[0.0, 2.0]), vec1(&[1.0, 3.0]))
        .expect("finite non-negative batch admits");
    assert!((cost - expected).abs() <= expected * 1.0e-9);
}

#[test]
fn verdicts_are_per_cell() {
    assert_eq!(
        dissipation_cell_verdicts(&[0.0, -2.5, 3.0]),
        vec![
            DissipationVerdict::Admissible,
            DissipationVerdict::Negative { value: -2.5 },
            DissipationVerdict::Admissible
        ]
    );
}
