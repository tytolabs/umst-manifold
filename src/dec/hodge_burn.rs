// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Metric Hodge star and B₂ witness on Burn tensors (tetrahedron boundary COO).

use burn::tensor::backend::Backend;
use burn::tensor::{Int, Tensor};
use crate::physics::dec_primal::{
    canonical_tetrahedron_boundary_dec_coo, dec_primal_max_abs_d1_of_scalar_gradient,
    primal_d1_edge_flux_to_faces, primal_scalar_edge_increment,
};
use crate::physics::topology::EdgeTopology;

/// Burn-side B₂ witness: maximum `|d₁(d₀ ω)|` on faces (≈ 0 when `d₁∘d₀ = 0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DdZeroWitnessBurn {
    pub max_abs_d1_of_gradient: f32,
}

impl DdZeroWitnessBurn {
    pub fn landed(self, epsilon: f32) -> bool {
        self.max_abs_d1_of_gradient <= epsilon
    }
}

/// Metric diagonal Hodge star on 1-cochains: `(*ω)_e = w_e · ω_e`.
pub fn metric_hodge_star_one<B: Backend<FloatElem = f32>>(
    omega: Tensor<B, 3>,
    edge_weights_sq: Tensor<B, 1>,
) -> Tensor<B, 3> {
    let dims = omega.dims();
    let w = edge_weights_sq
        .reshape([1, dims[1], 1])
        .expand(dims);
    omega.mul(w)
}

/// B₂ witness on the canonical tetrahedron boundary using Burn DEC maps.
pub fn witness_dd_zero_burn<B: Backend<FloatElem = f32>>(
    nodal_omega: Tensor<B, 3>,
    _edges_b1: Tensor<B, 2, Int>,
    faces_b2: Tensor<B, 2, Int>,
    face_column_ranges: &[(usize, usize)],
    topo: &EdgeTopology<B>,
) -> DdZeroWitnessBurn {
    let max_abs = dec_primal_max_abs_d1_of_scalar_gradient(
        nodal_omega,
        topo,
        faces_b2,
        face_column_ranges,
    );
    DdZeroWitnessBurn {
        max_abs_d1_of_gradient: max_abs,
    }
}

/// Build tetrahedron boundary tensors from the shared COO literals.
pub fn tetrahedron_boundary_tensors<B: Backend<FloatElem = f32, IntElem = i64>>(
    device: &B::Device,
) -> (
    Tensor<B, 2, Int>,
    Tensor<B, 2, Int>,
    EdgeTopology<B>,
    [(usize, usize); 4],
) {
    let coo = canonical_tetrahedron_boundary_dec_coo();
    use burn::tensor::{Data, Shape};
    let edges_b1 = Tensor::<B, 2, Int>::from_data(
        Data::new(coo.edges_b1_flat.to_vec(), Shape::new([2, 6])),
        device,
    );
    let faces_b2 = Tensor::<B, 2, Int>::from_data(
        Data::new(coo.faces_b2_flat.to_vec(), Shape::new([2, 12])),
        device,
    );
    let topo = EdgeTopology::new(edges_b1.clone());
    (edges_b1, faces_b2, topo, coo.face_column_ranges)
}

/// Scalar gradient on edges then face flux (exposed for twin checks in tests).
pub fn scalar_gradient_face_flux<B: Backend<FloatElem = f32>>(
    nodal: Tensor<B, 3>,
    topo: &EdgeTopology<B>,
    faces_b2: Tensor<B, 2, Int>,
    ranges: &[(usize, usize)],
) -> Tensor<B, 3> {
    let grad = primal_scalar_edge_increment(nodal, topo);
    primal_d1_edge_flux_to_faces(grad, faces_b2, ranges)
}
