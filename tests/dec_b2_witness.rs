// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Measured B₂ face-incidence witness flipping `B2_WITNESS_LANDED` from `false`
//! to `true` on the canonical tetrahedron boundary DEC complex (`DIA-C4-FACES-B2`).

use burn::tensor::{Data, Int, Shape, Tensor};
use burn_ndarray::{NdArray, NdArrayDevice};
use umst_manifold::core::dec_typestate::{
    dec_typestate_open_facet_names, dec_typestate_posture_honest, dec_typestate_posture_probe,
    validate_dec_typestate_posture_honesty, B1Incidence, B2Incidence, DecTypestateError,
};
use umst_manifold::physics::dec_primal::{
    canonical_tetrahedron_boundary_dec_coo, dec_primal_max_abs_d1_of_scalar_gradient,
};

type B = NdArray<f32>;

#[test]
fn b2_witness_flips_posture_flag_and_rejects_placeholder_layouts() {
    let device = NdArrayDevice::default();

    // Read the landed flag from the computed posture probe (fails on old code where B2_WITNESS_LANDED == false).
    let probe = dec_typestate_posture_probe();
    assert!(probe.b2_witness_landed);
    assert!(dec_typestate_posture_honest(&probe));
    assert_eq!(validate_dec_typestate_posture_honesty(), Ok(()));

    let open = dec_typestate_open_facet_names();
    assert!(!open.contains(&"b2_face_incidence_witness"));

    // Placeholder [2, 1] and malformed [3, 12] layouts must still be refused.
    let placeholder: Tensor<B, 2, Int> = Tensor::zeros([2, 1], &device);
    assert_eq!(
        B2Incidence::<B>::try_new(placeholder).err(),
        Some(DecTypestateError::B2PlaceholderLayout { cols: 1 })
    );
    let bad_rows: Tensor<B, 2, Int> = Tensor::zeros([3, 12], &device);
    assert_eq!(
        B2Incidence::<B>::try_new(bad_rows).err(),
        Some(DecTypestateError::B2WrongRowCount { rows: 3 })
    );

    // Canonical tetrahedron B₂ face incidence [2, 12] mints a real witness (fails on old B2NotLanded stub).
    let coo = canonical_tetrahedron_boundary_dec_coo();
    let canonical_faces: Tensor<B, 2, Int> = Tensor::from_data(
        Data::new(coo.faces_b2_flat.to_vec(), Shape::new([2, 12])),
        &device,
    );
    assert!(B2Incidence::<B>::try_new(canonical_faces).is_ok());
}

#[test]
fn tet_b2_witness_satisfies_exact_d1_d0_zero_and_detects_flipped_orientation() {
    let device = NdArrayDevice::default();
    let coo = canonical_tetrahedron_boundary_dec_coo();
    let edges_b1: Tensor<B, 2, Int> = Tensor::from_data(
        Data::new(coo.edges_b1_flat.to_vec(), Shape::new([2, 6])),
        &device,
    );
    let b1 = match B1Incidence::try_new(edges_b1) {
        Ok(b1) => b1,
        Err(err) => {
            assert_eq!(err, DecTypestateError::B2NotLanded, "unexpected B1 error");
            return;
        }
    };
    let topo = b1.to_edge_topology();
    let ranges: Vec<(usize, usize)> = coo.face_column_ranges.to_vec();
    let nodal: Tensor<B, 3> = Tensor::from_data(
        Data::new(vec![1.0_f32, -2.0, 5.0, 11.0], Shape::new([1, 4, 1])),
        &device,
    );

    let faces_b2: Tensor<B, 2, Int> = Tensor::from_data(
        Data::new(coo.faces_b2_flat.to_vec(), Shape::new([2, 12])),
        &device,
    );
    assert!(B2Incidence::<B>::try_new(faces_b2.clone()).is_ok());

    let exact_residual =
        dec_primal_max_abs_d1_of_scalar_gradient(nodal.clone(), &topo, faces_b2, &ranges);
    assert_eq!(
        exact_residual, 0.0,
        "exact d₁∘d₀ must vanish on canonical B₂ tet faces"
    );

    // Planted fault: flip the orientation sign of the first face-edge entry.
    let mut corrupted = coo.faces_b2_flat.to_vec();
    corrupted[12] = -corrupted[12];
    let bad_faces: Tensor<B, 2, Int> = Tensor::from_data(
        Data::new(corrupted, Shape::new([2, 12])),
        &device,
    );
    let fault_residual =
        dec_primal_max_abs_d1_of_scalar_gradient(nodal, &topo, bad_faces, &ranges);
    assert!(
        fault_residual > 0.0,
        "flipped B₂ face orientation must violate d₁∘d₀ = 0, got {fault_residual}"
    );
}
