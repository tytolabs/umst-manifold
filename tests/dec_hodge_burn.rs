// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! DEC on the Burn path: B₂ witness and metric Hodge star vs the integer twin (DEC-HODGE-BURN-PATH).

use approx::assert_abs_diff_eq;
use burn::tensor::{Data, Shape, Tensor};
use burn_ndarray::{NdArray, NdArrayDevice};
use umst_manifold::dec::backend_free_integer_dec::{
    canonical_tetrahedron_complex, flip_edge_orientation, witness_dd_zero, DdZeroWitness,
};
use umst_manifold::dec::hodge_burn::{
    metric_hodge_star_one, tetrahedron_boundary_tensors, witness_dd_zero_burn,
};

type B = NdArray<f32>;

const EPS: f32 = 1.0e-4;

#[test]
fn canonical_tet_b2_witness_matches_exact_twin() {
    let exact = witness_dd_zero(&canonical_tetrahedron_complex().expect("complex")).expect("w");
    assert!(exact.landed());
    assert_eq!(exact.max_entry, 0);

    let dev = NdArrayDevice::default();
    let (_edges, faces_b2, topo, ranges) = tetrahedron_boundary_tensors::<B>(&dev);
    let nodal = Tensor::from_data(
        Data::new(vec![0.4_f32, -1.2, 0.85, 0.05], Shape::new([1, 4, 1])),
        &dev,
    );
    let burn = witness_dd_zero_burn(nodal, _edges, faces_b2, &ranges, &topo);
    assert!(burn.landed(EPS));
    assert_eq!(DdZeroWitness::formal_anchor(), "boundary_squared_zero");
    assert!(exact.landed() == burn.landed(EPS));
}

#[test]
fn flipped_orientation_breaks_exact_b2_witness() {
    let bad = flip_edge_orientation(canonical_tetrahedron_complex().expect("tet"), 0).expect("flip");
    let exact = witness_dd_zero(&bad).expect("w");
    assert!(!exact.landed());
}

#[test]
fn metric_hodge_star_matches_unit_weights() {
    let complex = canonical_tetrahedron_complex().expect("tet");
    let one = vec![1i64; complex.d0.rows()];
    let star_exact = complex.hodge_star_one(&one).expect("star");
    assert_eq!(star_exact, one);

    let dev = NdArrayDevice::default();
    let omega: Tensor<B, 3> = Tensor::from_data(Data::new(vec![1.0_f32; 6], Shape::new([1, 6, 1])), &dev);
    let weights = Tensor::from_data(Data::new(vec![1.0_f32; 6], Shape::new([6])), &dev);
    let star_burn = metric_hodge_star_one(omega, weights);
    for x in star_burn.into_data().value {
        assert_abs_diff_eq!(x, 1.0_f32, epsilon = EPS);
    }
}

#[test]
fn metric_hodge_star_scales_with_edge_weights() {
    let dev = NdArrayDevice::default();
    let omega: Tensor<B, 3> = Tensor::from_data(Data::new(vec![2.0_f32, 3.0], Shape::new([1, 2, 1])), &dev);
    let weights = Tensor::from_data(Data::new(vec![4.0_f32, 5.0], Shape::new([2])), &dev);
    let star = metric_hodge_star_one(omega, weights);
    let v = star.into_data().value;
    assert_abs_diff_eq!(v[0], 8.0_f32, epsilon = EPS);
    assert_abs_diff_eq!(v[1], 15.0_f32, epsilon = EPS);
}
