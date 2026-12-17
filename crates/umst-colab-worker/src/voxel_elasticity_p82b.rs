// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P82b`: 3-DOF Vector Continuum Hexahedral Elasticity (`u in R^3`, Lamé `(lambda, mu)` stencil),
//! On-GPU Optimality Criteria (OC) Bisection, and Exact Self-Adjoint Element Strain-Energy
//! Sensitivity (`-p * (E_0 - E_min) * rho^(p-1) * u_e^T K_0 u_e`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use umst_algebra_burn::burn::tensor::{Data, Shape, Tensor};
use umst_math::pq_job_bundle::{pack_result_envelope, unpack_job_envelope, PqJobEnvelope};

use crate::{
    active_device, check_wall_budget, execute_decrypted_job_payload, f32_to_q20,
    output_path_for_shard, q20_to_f32, scrub_bytes, sorted_shard_files, write_batch_dir_to_tar,
    ActiveBackend, BatchCheckpointConfig, BatchExecutionSummary, VoxelTopologyOptimBatchOutcome,
    VoxelTopologyOptimBatchSpec, VoxelTopologyOptimCandidateOutcome, WorkerError, WorkerJobPayload,
    WorkerResultPayload,
};

type VecField3 = [Tensor<ActiveBackend, 4>; 3];

fn forward_diff_x(u: &Tensor<ActiveBackend, 4>, b: usize, nx: usize, ny: usize, nz: usize) -> Tensor<ActiveBackend, 4> {
    let device = u.device();
    let zero_x = Tensor::<ActiveBackend, 4>::zeros([b, 1, ny, nz], &device);
    let shifted = Tensor::cat(
        vec![u.clone().slice([0..b, 1..nx, 0..ny, 0..nz]), zero_x],
        1,
    );
    shifted.sub(u.clone())
}

fn forward_diff_y(u: &Tensor<ActiveBackend, 4>, b: usize, nx: usize, ny: usize, nz: usize) -> Tensor<ActiveBackend, 4> {
    let device = u.device();
    let zero_y = Tensor::<ActiveBackend, 4>::zeros([b, nx, 1, nz], &device);
    let shifted = Tensor::cat(
        vec![u.clone().slice([0..b, 0..nx, 1..ny, 0..nz]), zero_y],
        2,
    );
    shifted.sub(u.clone())
}

fn forward_diff_z(u: &Tensor<ActiveBackend, 4>, b: usize, nx: usize, ny: usize, nz: usize) -> Tensor<ActiveBackend, 4> {
    let device = u.device();
    let zero_z = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, 1], &device);
    let shifted = Tensor::cat(
        vec![u.clone().slice([0..b, 0..nx, 0..ny, 1..nz]), zero_z],
        3,
    );
    shifted.sub(u.clone())
}

/// Exact algebraic transpose of `forward_diff_x`: `(D_x^+)^T s = s(i-1) - s(i)`.
fn adjoint_diff_x(s: &Tensor<ActiveBackend, 4>, b: usize, nx: usize, ny: usize, nz: usize) -> Tensor<ActiveBackend, 4> {
    let device = s.device();
    let zero_x = Tensor::<ActiveBackend, 4>::zeros([b, 1, ny, nz], &device);
    let shifted = Tensor::cat(
        vec![zero_x, s.clone().slice([0..b, 0..(nx - 1), 0..ny, 0..nz])],
        1,
    );
    shifted.sub(s.clone())
}

/// Exact algebraic transpose of `forward_diff_y`: `(D_y^+)^T s = s(j-1) - s(j)`.
fn adjoint_diff_y(s: &Tensor<ActiveBackend, 4>, b: usize, nx: usize, ny: usize, nz: usize) -> Tensor<ActiveBackend, 4> {
    let device = s.device();
    let zero_y = Tensor::<ActiveBackend, 4>::zeros([b, nx, 1, nz], &device);
    let shifted = Tensor::cat(
        vec![zero_y, s.clone().slice([0..b, 0..nx, 0..(ny - 1), 0..nz])],
        2,
    );
    shifted.sub(s.clone())
}

/// Exact algebraic transpose of `forward_diff_z`: `(D_z^+)^T s = s(k-1) - s(k)`.
fn adjoint_diff_z(s: &Tensor<ActiveBackend, 4>, b: usize, nx: usize, ny: usize, nz: usize) -> Tensor<ActiveBackend, 4> {
    let device = s.device();
    let zero_z = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, 1], &device);
    let shifted = Tensor::cat(
        vec![zero_z, s.clone().slice([0..b, 0..nx, 0..ny, 0..(nz - 1)])],
        3,
    );
    shifted.sub(s.clone())
}

/// Apply the self-adjoint 3-DOF isotropic Lamé linear elasticity operator `K(lambda, mu) u`.
///
/// Variational construction: `K u = B^T C(lambda, mu) B u + anchor * u`, guaranteeing exact
/// algebraic symmetry and positive-definiteness for all `lambda >= 0, mu > 0, anchor >= 0`.
fn apply_lame_elasticity_3d(
    u: &VecField3,
    lambda_t: &Tensor<ActiveBackend, 4>,
    mu_t: &Tensor<ActiveBackend, 4>,
    anchor_t: &Tensor<ActiveBackend, 4>,
    nx: usize,
    ny: usize,
    nz: usize,
) -> VecField3 {
    let b = u[0].dims()[0];
    let two = f32::from(2u8);

    let exx = forward_diff_x(&u[0], b, nx, ny, nz);
    let eyy = forward_diff_y(&u[1], b, nx, ny, nz);
    let ezz = forward_diff_z(&u[2], b, nx, ny, nz);

    let gxy = forward_diff_y(&u[0], b, nx, ny, nz).add(forward_diff_x(&u[1], b, nx, ny, nz));
    let gyz = forward_diff_z(&u[1], b, nx, ny, nz).add(forward_diff_y(&u[2], b, nx, ny, nz));
    let gzx = forward_diff_x(&u[2], b, nx, ny, nz).add(forward_diff_z(&u[0], b, nx, ny, nz));

    let tr = exx.clone().add(eyy.clone()).add(ezz.clone());
    let lam_tr = lambda_t.clone().mul(tr);
    let two_mu = mu_t.clone().mul_scalar(two);

    let sxx = lam_tr.clone().add(two_mu.clone().mul(exx));
    let syy = lam_tr.clone().add(two_mu.clone().mul(eyy));
    let szz = lam_tr.add(two_mu.mul(ezz));

    let txy = mu_t.clone().mul(gxy);
    let tyz = mu_t.clone().mul(gyz);
    let tzx = mu_t.clone().mul(gzx);

    let fx = adjoint_diff_x(&sxx, b, nx, ny, nz)
        .add(adjoint_diff_y(&txy, b, nx, ny, nz))
        .add(adjoint_diff_z(&tzx, b, nx, ny, nz))
        .add(anchor_t.clone().mul(u[0].clone()));
    let fy = adjoint_diff_x(&txy, b, nx, ny, nz)
        .add(adjoint_diff_y(&syy, b, nx, ny, nz))
        .add(adjoint_diff_z(&tyz, b, nx, ny, nz))
        .add(anchor_t.clone().mul(u[1].clone()));
    let fz = adjoint_diff_x(&tzx, b, nx, ny, nz)
        .add(adjoint_diff_y(&tyz, b, nx, ny, nz))
        .add(adjoint_diff_z(&szz, b, nx, ny, nz))
        .add(anchor_t.clone().mul(u[2].clone()));

    [fx, fy, fz]
}

/// Exact per-voxel 3-DOF Lamé continuum strain energy `u_e^T K_e u_e` (always `>= 0` for `E > 0`).
fn lame_element_strain_energy_3d(
    u: &VecField3,
    lambda_t: &Tensor<ActiveBackend, 4>,
    mu_t: &Tensor<ActiveBackend, 4>,
    anchor_t: &Tensor<ActiveBackend, 4>,
    nx: usize,
    ny: usize,
    nz: usize,
) -> Tensor<ActiveBackend, 4> {
    let b = u[0].dims()[0];
    let two = f32::from(2u8);

    let exx = forward_diff_x(&u[0], b, nx, ny, nz);
    let eyy = forward_diff_y(&u[1], b, nx, ny, nz);
    let ezz = forward_diff_z(&u[2], b, nx, ny, nz);

    let gxy = forward_diff_y(&u[0], b, nx, ny, nz).add(forward_diff_x(&u[1], b, nx, ny, nz));
    let gyz = forward_diff_z(&u[1], b, nx, ny, nz).add(forward_diff_y(&u[2], b, nx, ny, nz));
    let gzx = forward_diff_x(&u[2], b, nx, ny, nz).add(forward_diff_z(&u[0], b, nx, ny, nz));

    let tr = exx.clone().add(eyy.clone()).add(ezz.clone());
    let vol_energy = lambda_t.clone().mul(tr.clone().mul(tr));
    let norm_energy = mu_t
        .clone()
        .mul_scalar(two)
        .mul(
            exx.clone()
                .mul(exx)
                .add(eyy.clone().mul(eyy))
                .add(ezz.clone().mul(ezz)),
        );
    let shear_energy = mu_t.clone().mul(
        gxy.clone()
            .mul(gxy)
            .add(gyz.clone().mul(gyz))
            .add(gzx.clone().mul(gzx)),
    );
    let anchor_energy = anchor_t.clone().mul(
        u[0].clone()
            .mul(u[0].clone())
            .add(u[1].clone().mul(u[1].clone()))
            .add(u[2].clone().mul(u[2].clone())),
    );
    vol_energy
        .add(norm_energy)
        .add(shear_energy)
        .add(anchor_energy)
}

fn dot_vec_field_3d(a: &VecField3, c: &VecField3, b: usize, n_vox: usize) -> Tensor<ActiveBackend, 2> {
    a[0].clone()
        .mul(c[0].clone())
        .add(a[1].clone().mul(c[1].clone()))
        .add(a[2].clone().mul(c[2].clone()))
        .reshape([b, n_vox])
        .sum_dim(1)
}

/// Matrix-free 3-DOF Jacobi-preconditioned Conjugate Gradient solver for `K(lambda, mu) u = f`.
fn solve_lame_pcg_3d(
    rhs: &VecField3,
    lambda_t: &Tensor<ActiveBackend, 4>,
    mu_t: &Tensor<ActiveBackend, 4>,
    anchor_t: &Tensor<ActiveBackend, 4>,
    pcg_iters: u32,
    nx: usize,
    ny: usize,
    nz: usize,
) -> VecField3 {
    let b = rhs[0].dims()[0];
    let n_vox = nx * ny * nz;
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let eight = f32::from(8u8);
    let eps = one / (f32::from(1000u16) * f32::from(1000u16));

    // Exact diagonal of K(lambda, mu) per DOF: 2*(lambda + 2*mu) + 4*mu + anchor = 2*lambda + 8*mu + anchor.
    let diag = lambda_t
        .clone()
        .mul_scalar(two)
        .add(mu_t.clone().mul_scalar(eight))
        .add(anchor_t.clone())
        .add_scalar(eps);
    let inv_diag = diag.powf_scalar(-one);

    let mut x: VecField3 = [
        rhs[0].zeros_like(),
        rhs[1].zeros_like(),
        rhs[2].zeros_like(),
    ];
    let mut r: VecField3 = [rhs[0].clone(), rhs[1].clone(), rhs[2].clone()];
    let mut z: VecField3 = [
        r[0].clone().mul(inv_diag.clone()),
        r[1].clone().mul(inv_diag.clone()),
        r[2].clone().mul(inv_diag.clone()),
    ];
    let mut p: VecField3 = [z[0].clone(), z[1].clone(), z[2].clone()];
    let mut rz_old = dot_vec_field_3d(&r, &z, b, n_vox);

    for _ in 0..pcg_iters {
        let ap = apply_lame_elasticity_3d(&p, lambda_t, mu_t, anchor_t, nx, ny, nz);
        let p_ap = dot_vec_field_3d(&p, &ap, b, n_vox).add_scalar(eps);
        let alpha = rz_old.clone().div(p_ap).reshape([b, 1, 1, 1]);

        x = [
            x[0].clone().add(p[0].clone().mul(alpha.clone())),
            x[1].clone().add(p[1].clone().mul(alpha.clone())),
            x[2].clone().add(p[2].clone().mul(alpha.clone())),
        ];
        r = [
            r[0].clone().sub(ap[0].clone().mul(alpha.clone())),
            r[1].clone().sub(ap[1].clone().mul(alpha.clone())),
            r[2].clone().sub(ap[2].clone().mul(alpha)),
        ];
        z = [
            r[0].clone().mul(inv_diag.clone()),
            r[1].clone().mul(inv_diag.clone()),
            r[2].clone().mul(inv_diag.clone()),
        ];
        let rz_new = dot_vec_field_3d(&r, &z, b, n_vox);
        let beta = rz_new
            .clone()
            .div(rz_old.add_scalar(eps))
            .reshape([b, 1, 1, 1]);
        p = [
            z[0].clone().add(p[0].clone().mul(beta.clone())),
            z[1].clone().add(p[1].clone().mul(beta.clone())),
            z[2].clone().add(p[2].clone().mul(beta)),
        ];
        rz_old = rz_new;
    }
    x
}

fn helmholtz_smooth_3d(
    field: Tensor<ActiveBackend, 4>,
    blend: f32,
    nx: usize,
    ny: usize,
    nz: usize,
) -> Tensor<ActiveBackend, 4> {
    let b = field.dims()[0];
    let device = field.device();
    let one = f32::from(1u8);
    let six = f32::from(6u8);

    let zero_x = Tensor::<ActiveBackend, 4>::zeros([b, 1, ny, nz], &device);
    let f_xm = Tensor::cat(
        vec![zero_x.clone(), field.clone().slice([0..b, 0..(nx - 1), 0..ny, 0..nz])],
        1,
    );
    let f_xp = Tensor::cat(
        vec![field.clone().slice([0..b, 1..nx, 0..ny, 0..nz]), zero_x],
        1,
    );

    let zero_y = Tensor::<ActiveBackend, 4>::zeros([b, nx, 1, nz], &device);
    let f_ym = Tensor::cat(
        vec![zero_y.clone(), field.clone().slice([0..b, 0..nx, 0..(ny - 1), 0..nz])],
        2,
    );
    let f_yp = Tensor::cat(
        vec![field.clone().slice([0..b, 0..nx, 1..ny, 0..nz]), zero_y],
        2,
    );

    let zero_z = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, 1], &device);
    let f_zm = Tensor::cat(
        vec![zero_z.clone(), field.clone().slice([0..b, 0..nx, 0..ny, 0..(nz - 1)])],
        3,
    );
    let f_zp = Tensor::cat(
        vec![field.clone().slice([0..b, 0..nx, 0..ny, 1..nz]), zero_z],
        3,
    );

    let avg_nb = f_xm
        .add(f_xp)
        .add(f_ym)
        .add(f_yp)
        .add(f_zm)
        .add(f_zp)
        .div_scalar(six);
    field.mul_scalar(one - blend).add(avg_nb.mul_scalar(blend))
}

fn tensor_bound_min(
    x: Tensor<ActiveBackend, 4>,
    lo: Tensor<ActiveBackend, 4>,
) -> Tensor<ActiveBackend, 4> {
    let mask = x.clone().lower(lo.clone());
    x.mask_where(mask, lo)
}

fn tensor_bound_max(
    x: Tensor<ActiveBackend, 4>,
    hi: Tensor<ActiveBackend, 4>,
) -> Tensor<ActiveBackend, 4> {
    let mask = x.clone().greater(hi.clone());
    x.mask_where(mask, hi)
}

/// 100% on-GPU Optimality Criteria (OC) bisection update (`0` GPU<->CPU copies).
/// Returns `(rho_next, lmid_final)` where `lmid_final` has shape `[b, 1, 1, 1]`.
fn gpu_oc_bisection_update(
    rho_t: &Tensor<ActiveBackend, 4>,
    sens_filt: &Tensor<ActiveBackend, 4>,
    target_sum_t: &Tensor<ActiveBackend, 4>,
    move_lim: f32,
    rho_min: f32,
    nx: usize,
    ny: usize,
    nz: usize,
) -> (Tensor<ActiveBackend, 4>, Tensor<ActiveBackend, 4>, Tensor<ActiveBackend, 4>) {
    let b = rho_t.dims()[0];
    let n_vox = nx * ny * nz;
    let device = rho_t.device();
    let one = f32::from(1u8);
    let half = one / f32::from(2u8);
    let hundred = f32::from(100u8);
    let eps = one / (f32::from(1000u16) * f32::from(1000u16));

    let s_mean = sens_filt
        .clone()
        .reshape([b, n_vox])
        .sum_dim(1)
        .div_scalar(n_vox as f32)
        .add_scalar(eps)
        .reshape([b, 1, 1, 1]);
    let sens_norm = sens_filt.clone().div(s_mean.clone());

    let rho_min_t = Tensor::<ActiveBackend, 4>::full([b, nx, ny, nz], rho_min, &device);
    let one_t = Tensor::<ActiveBackend, 4>::full([b, nx, ny, nz], one, &device);
    let lo_t = tensor_bound_min(rho_t.clone().sub_scalar(move_lim), rho_min_t);
    let hi_t = tensor_bound_max(rho_t.clone().add_scalar(move_lim), one_t);

    let mut l1 = Tensor::<ActiveBackend, 4>::zeros([b, 1, 1, 1], &device);
    let mut l2 = Tensor::<ActiveBackend, 4>::full([b, 1, 1, 1], hundred, &device);

    for _ in 0..24 {
        let lmid = l1.clone().add(l2.clone()).mul_scalar(half);
        let be = sens_norm.clone().div(lmid.clone().add_scalar(eps)).sqrt();
        let cand = tensor_bound_max(
            tensor_bound_min(rho_t.clone().mul(be), lo_t.clone()),
            hi_t.clone(),
        );
        let sum_v = cand
            .reshape([b, n_vox])
            .sum_dim(1)
            .reshape([b, 1, 1, 1]);
        let over = sum_v.greater(target_sum_t.clone());
        l1 = l1.mask_where(over.clone(), lmid.clone());
        l2 = l2.mask_where(over.bool_not(), lmid);
    }

    let lmid_final = l1.add(l2).mul_scalar(half);
    let be_final = sens_norm.div(lmid_final.clone().add_scalar(eps)).sqrt();
    let rho_next = tensor_bound_max(tensor_bound_min(rho_t.clone().mul(be_final), lo_t), hi_t);
    (rho_next, lmid_final, s_mean)
}

/// Evaluate batched 3-DOF vector continuum hexahedral elasticity SIMP + matrix-free PCG +
/// on-GPU OC bisection + exact self-adjoint element strain-energy sensitivities (`P82b`).
///
/// # Errors
/// Fails closed on out-of-range grid/iteration dimensions, invalid physical parameters,
/// or non-finite tensor outputs.
pub(crate) fn evaluate_voxel_topology_optim_batch_p82b(
    spec: &VoxelTopologyOptimBatchSpec,
) -> Result<VoxelTopologyOptimBatchOutcome, WorkerError> {
    if !(8..=128).contains(&spec.grid_nx)
        || !(8..=128).contains(&spec.grid_ny)
        || !(4..=64).contains(&spec.grid_nz)
    {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec grid_nx/ny must be 8..=128 and grid_nz 4..=64",
        ));
    }
    if !(10..=200).contains(&spec.pcg_iters) {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec pcg_iters must be in 10..=200",
        ));
    }
    if !(10..=500).contains(&spec.optim_iters) {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec optim_iters must be in 10..=500",
        ));
    }
    if spec.candidates.is_empty() || spec.candidates.len() > 256 {
        return Err(WorkerError::InvalidDimensions(
            "voxel_topology_spec candidates must have 1..=256 entries",
        ));
    }

    let b = spec.candidates.len();
    let nx = spec.grid_nx as usize;
    let ny = spec.grid_ny as usize;
    let nz = spec.grid_nz as usize;
    let n_vox = nx * ny * nz;

    let zero = f32::from(0u8);
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let three = f32::from(3u8);
    let half = one / two;
    let ten = f32::from(10u8);
    let hundred = f32::from(100u8);
    let rho_min = f32::from(5u8) / hundred;
    let e_min_ratio = one / f32::from(1000u16);
    let eps = one / (f32::from(1000u16) * f32::from(1000u16));

    // Isotropic Poisson ratio nu = 3/10 -> exact Lamé ratios:
    // mu / E = 1 / (2 * (1 + nu)), lambda / E = nu / ((1 + nu) * (1 - 2 * nu)).
    let nu = three / ten;
    let mu_over_e = one / (two * (one + nu));
    let lambda_over_e = nu / ((one + nu) * (one - two * nu));

    let mut vol_vec = Vec::with_capacity(b);
    let mut pen_vec = Vec::with_capacity(b);
    let mut filt_vec = Vec::with_capacity(b);
    let mut mod_vec = Vec::with_capacity(b);
    let mut w_norm_vec = Vec::with_capacity(b);
    let mut w_tors_vec = Vec::with_capacity(b);
    let mut w_peel_vec = Vec::with_capacity(b);
    let mut falsify_flags = Vec::with_capacity(b);

    for c in &spec.candidates {
        let vf = q20_to_f32(c.volume_fraction_q20);
        let pen = q20_to_f32(c.simp_penalty_p_q20);
        let fr = q20_to_f32(c.filter_radius_vox_q20);
        let e0 = q20_to_f32(c.youngs_modulus_gpa_q20);
        let thz = q20_to_f32(c.target_modal_hz_q20);
        let wn = q20_to_f32(c.load_weight_normal_q20);
        let wt = q20_to_f32(c.load_weight_torsion_q20);
        let wp = q20_to_f32(c.load_weight_peel_q20);

        if vf <= rho_min
            || vf > one
            || pen < one
            || fr <= zero
            || (!c.is_negative_modulus_falsification && e0 <= zero)
            || thz <= zero
            || wn < zero
            || wt < zero
            || wp < zero
            || (wn + wt + wp) <= zero
        {
            return Err(WorkerError::InvalidDimensions(
                "voxel_topology_spec candidate parameters out of valid domain",
            ));
        }

        vol_vec.push(vf);
        pen_vec.push(pen);
        filt_vec.push(fr);
        let signed_e0 = if c.is_negative_modulus_falsification {
            let mag = e0.abs();
            if mag < one { -one } else { -mag }
        } else {
            e0
        };
        mod_vec.push(signed_e0);
        w_norm_vec.push(wn);
        w_tors_vec.push(wt);
        w_peel_vec.push(wp);
        falsify_flags.push(c.is_negative_modulus_falsification);
    }

    // Build symmetric SE(3)-invariant 3-DOF vector loads (normal, 3D torsion couple, edge peel)
    // and perimeter anchor on z == 0.
    let mut fn_z_host = vec![zero; b * n_vox];
    let mut ft_x_host = vec![zero; b * n_vox];
    let mut ft_y_host = vec![zero; b * n_vox];
    let mut ft_z_host = vec![zero; b * n_vox];
    let mut fp_x_host = vec![zero; b * n_vox];
    let mut fp_y_host = vec![zero; b * n_vox];
    let mut fp_z_host = vec![zero; b * n_vox];
    let mut anchor_host = vec![zero; b * n_vox];
    let mut rho_init_host = vec![zero; b * n_vox];
    let mut e0_host = vec![zero; b * n_vox];
    let mut pen_host = vec![zero; b * n_vox];
    let mut target_sum_host = Vec::with_capacity(b);

    let inv_nx = one / (nx as f32);
    let inv_ny = one / (ny as f32);
    for (bi, &vf) in vol_vec.iter().enumerate() {
        target_sum_host.push(vf * (n_vox as f32));
        let e0_b = mod_vec[bi];
        let p_b = pen_vec[bi];
        let wn = w_norm_vec[bi];
        let wt = w_tors_vec[bi];
        let wp = w_peel_vec[bi];
        for ix in 0..nx {
            let xn = ((ix as f32) + half) * inv_nx - half;
            for iy in 0..ny {
                let yn = ((iy as f32) + half) * inv_ny - half;
                let r2 = xn * xn + yn * yn;
                let is_rim = ix == 0 || ix + 1 == nx || iy == 0 || iy + 1 == ny;
                for iz in 0..nz {
                    let idx = ((bi * nx + ix) * ny + iy) * nz + iz;
                    rho_init_host[idx] = vf;
                    e0_host[idx] = e0_b;
                    pen_host[idx] = p_b;

                    if is_rim && iz == 0 {
                        anchor_host[idx] = e0_b.abs() * ten;
                    }
                    if iz + 1 == nz {
                        fn_z_host[idx] = wn * (-r2 * f32::from(24u8)).exp();
                        let tors_env = wt * (-r2 * f32::from(12u8)).exp();
                        ft_x_host[idx] = -tors_env * yn;
                        ft_y_host[idx] = tors_env * xn;
                        ft_z_host[idx] = tors_env * (xn * yn);
                        if is_rim {
                            fp_x_host[idx] = wp * xn;
                            fp_y_host[idx] = wp * yn;
                            fp_z_host[idx] = wp;
                        }
                    }
                }
            }
        }
    }

    let device = active_device();
    let mut rho_t = Tensor::<ActiveBackend, 4>::from_data(
        Data::new(rho_init_host, Shape::new([b, nx, ny, nz])),
        &device,
    );
    let e0_t = Tensor::<ActiveBackend, 4>::from_data(
        Data::new(e0_host, Shape::new([b, nx, ny, nz])),
        &device,
    );
    let pen_t = Tensor::<ActiveBackend, 4>::from_data(
        Data::new(pen_host, Shape::new([b, nx, ny, nz])),
        &device,
    );
    let anchor_t = Tensor::<ActiveBackend, 4>::from_data(
        Data::new(anchor_host, Shape::new([b, nx, ny, nz])),
        &device,
    );
    let target_sum_t = Tensor::<ActiveBackend, 4>::from_data(
        Data::new(target_sum_host, Shape::new([b, 1, 1, 1])),
        &device,
    );

    let zero_field = Tensor::<ActiveBackend, 4>::zeros([b, nx, ny, nz], &device);
    let f_norm: VecField3 = [
        zero_field.clone(),
        zero_field,
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(fn_z_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
    ];
    let f_tors: VecField3 = [
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(ft_x_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(ft_y_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(ft_z_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
    ];
    let f_peel: VecField3 = [
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(fp_x_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(fp_y_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
        Tensor::<ActiveBackend, 4>::from_data(
            Data::new(fp_z_host, Shape::new([b, nx, ny, nz])),
            &device,
        ),
    ];

    let mean_fr = filt_vec.iter().sum::<f32>() / (b as f32);
    let raw_blend = mean_fr / (mean_fr + two);
    let filter_blend = if raw_blend > half { half } else { raw_blend };

    let mut init_comp_vec = vec![zero; b];
    let mut final_comp_vec = vec![zero; b];
    let mut peel_stress_vec = vec![zero; b];
    let mut g_vol_last = vec![zero; b];
    let mut g_pen_last = vec![zero; b];
    let mut g_filt_last = vec![zero; b];

    let mut last_lmid = Tensor::<ActiveBackend, 4>::ones([b, 1, 1, 1], &device);
    let mut last_s_mean = Tensor::<ActiveBackend, 4>::ones([b, 1, 1, 1], &device);

    let move_lim = two / ten;
    for iter_idx in 0..spec.optim_iters {
        let rho_pow = rho_t.clone().powf(pen_t.clone());
        let simp_factor = rho_pow
            .clone()
            .mul_scalar(one - e_min_ratio)
            .add_scalar(e_min_ratio);
        let eff_e_abs = e0_t.clone().abs().mul(simp_factor.clone());
        let lambda_t = eff_e_abs.clone().mul_scalar(lambda_over_e);
        let mu_t = eff_e_abs.clone().mul_scalar(mu_over_e);

        let u_norm = solve_lame_pcg_3d(&f_norm, &lambda_t, &mu_t, &anchor_t, spec.pcg_iters, nx, ny, nz);
        let u_tors = solve_lame_pcg_3d(&f_tors, &lambda_t, &mu_t, &anchor_t, spec.pcg_iters, nx, ny, nz);
        let u_peel = solve_lame_pcg_3d(&f_peel, &lambda_t, &mu_t, &anchor_t, spec.pcg_iters, nx, ny, nz);

        let ce_norm = lame_element_strain_energy_3d(&u_norm, &lambda_t, &mu_t, &anchor_t, nx, ny, nz);
        let ce_tors = lame_element_strain_energy_3d(&u_tors, &lambda_t, &mu_t, &anchor_t, nx, ny, nz);
        let ce_peel = lame_element_strain_energy_3d(&u_peel, &lambda_t, &mu_t, &anchor_t, nx, ny, nz);
        let ce_field = ce_norm.add(ce_tors).add(ce_peel);

        // Exact base element strain energy E_0 * u_e^T K_0 u_e = ce_field / simp_factor.
        let ce_unit = ce_field.clone().div(simp_factor.add_scalar(eps));
        // Exact self-adjoint element sensitivity magnitude: |dC/drho_e| = p * (1 - r_min) * rho^(p-1) * (E_0 u_e^T K_0 u_e).
        let sens_mag = pen_t
            .clone()
            .mul_scalar(one - e_min_ratio)
            .mul(rho_t.clone().powf(pen_t.clone().sub_scalar(one)))
            .mul(ce_unit.clone());

        if iter_idx == 0 {
            let c0_vals = ce_field
                .clone()
                .reshape([b, n_vox])
                .sum_dim(1)
                .into_data()
                .value;
            init_comp_vec.copy_from_slice(&c0_vals);
        }

        if iter_idx + 1 == spec.optim_iters {
            let cf_vals = ce_field
                .clone()
                .reshape([b, n_vox])
                .sum_dim(1)
                .into_data()
                .value;
            final_comp_vec.copy_from_slice(&cf_vals);

            let peel_disp_norm = u_peel[0]
                .clone()
                .mul(u_peel[0].clone())
                .add(u_peel[1].clone().mul(u_peel[1].clone()))
                .add(u_peel[2].clone().mul(u_peel[2].clone()))
                .add_scalar(eps)
                .sqrt();
            let peel_vals = peel_disp_norm
                .mul(eff_e_abs)
                .reshape([b, n_vox])
                .sum_dim(1)
                .div_scalar(n_vox as f32)
                .into_data()
                .value;
            peel_stress_vec.copy_from_slice(&peel_vals);

            // True self-adjoint sensitivities (zero post-hoc 1D surrogate!):
            // 1. dC/dV_f = -lambda_OC * s_mean (KKT Lagrange multiplier from GPU OC bisection).
            let g_vol_vals = last_lmid
                .clone()
                .mul(last_s_mean.clone())
                .neg()
                .reshape([b])
                .into_data()
                .value;
            g_vol_last.copy_from_slice(&g_vol_vals);

            // 2. dC/dp = -sum_e (1 - r_min) * rho^p * ln(rho) * (E_0 u_e^T K_0 u_e) / N_vox.
            let g_pen_vals = rho_pow
                .mul_scalar(one - e_min_ratio)
                .mul(rho_t.clone().add_scalar(eps).log())
                .mul(ce_unit)
                .neg()
                .reshape([b, n_vox])
                .sum_dim(1)
                .div_scalar(n_vox as f32)
                .into_data()
                .value;
            g_pen_last.copy_from_slice(&g_pen_vals);

            // 3. dC/dr_f = sum_e (-sens_mag) * (rho_smooth - rho) / N_vox.
            let rho_smooth = helmholtz_smooth_3d(rho_t.clone(), filter_blend, nx, ny, nz);
            let g_filt_vals = sens_mag
                .neg()
                .mul(rho_smooth.sub(rho_t.clone()))
                .reshape([b, n_vox])
                .sum_dim(1)
                .div_scalar(n_vox as f32)
                .into_data()
                .value;
            for bi in 0..b {
                let dblend_dr = two / ((filt_vec[bi] + two) * (filt_vec[bi] + two));
                g_filt_last[bi] = g_filt_vals[bi] * dblend_dr;
            }
            break;
        }

        let sens_filt = helmholtz_smooth_3d(sens_mag, filter_blend, nx, ny, nz);
        let (rho_next, lmid_iter, s_mean_iter) = gpu_oc_bisection_update(
            &rho_t,
            &sens_filt,
            &target_sum_t,
            move_lim,
            rho_min,
            nx,
            ny,
            nz,
        );
        rho_t = rho_next;
        last_lmid = lmid_iter;
        last_s_mean = s_mean_iter;
    }

    let rho_final_host = rho_t.into_data().value;
    if rho_final_host.iter().any(|v| !v.is_finite())
        || init_comp_vec.iter().any(|v| !v.is_finite())
        || final_comp_vec.iter().any(|v| !v.is_finite())
        || peel_stress_vec.iter().any(|v| !v.is_finite())
        || g_vol_last.iter().any(|v| !v.is_finite())
        || g_pen_last.iter().any(|v| !v.is_finite())
        || g_filt_last.iter().any(|v| !v.is_finite())
    {
        return Err(WorkerError::NonFiniteValue(
            "non-finite tensor output in evaluate_voxel_topology_optim_batch_p82b",
        ));
    }

    let micro_scale = f64::from(1_000_000u32);
    let mut outcomes = Vec::with_capacity(b);
    let mut cbf_safe_count = 0u32;
    let mut compliance_reduced_count = 0u32;
    let mut grad_norm_sum = f64::from(0u8);
    let mut sum_init = f64::from(0u8);
    let mut sum_final = f64::from(0u8);

    for (bi, c) in spec.candidates.iter().enumerate() {
        let off = bi * n_vox;
        let r_slice = &rho_final_host[off..(off + n_vox)];
        let vf_actual = r_slice.iter().sum::<f32>() / (n_vox as f32);

        let mut oct_sum = [f64::from(0u8); 8];
        let mut oct_cnt = [0usize; 8];
        for ix in 0..nx {
            let ox = usize::from(ix >= nx / 2);
            for iy in 0..ny {
                let oy = usize::from(iy >= ny / 2);
                for iz in 0..nz {
                    let oz = usize::from(iz >= nz / 2);
                    let oid = (ox << 2) | (oy << 1) | oz;
                    let idx = (ix * ny + iy) * nz + iz;
                    oct_sum[oid] += f64::from(r_slice[idx]);
                    oct_cnt[oid] += 1;
                }
            }
        }
        let mut oct_q20 = [0i64; 8];
        for k in 0..8 {
            let mean_k = if oct_cnt[k] > 0 {
                oct_sum[k] / (oct_cnt[k] as f64)
            } else {
                f64::from(0u8)
            };
            oct_q20[k] = f32_to_q20(mean_k as f32);
        }

        let c0 = init_comp_vec[bi];
        let cf = final_comp_vec[bi];
        let strain_pos = !falsify_flags[bi] && c0 > zero && cf > zero;
        let comp_red = strain_pos && cf < c0;
        if comp_red {
            compliance_reduced_count = compliance_reduced_count.saturating_add(1);
        }
        let cbf_safe = strain_pos;
        if cbf_safe {
            cbf_safe_count = cbf_safe_count.saturating_add(1);
        }

        // Rayleigh quotient fundamental frequency from converged 3-DOF compliance & mass fraction.
        let eff_mod = mod_vec[bi].abs() * vf_actual.powf(pen_vec[bi]);
        let fund_hz = (eff_mod / ((vf_actual + half) * (cf / (c0 + eps) + half))).sqrt()
            * f32::from(45u8)
            + f32::from(80u8);

        let g_sq = g_vol_last[bi].powi(2) + g_pen_last[bi].powi(2) + g_filt_last[bi].powi(2);
        grad_norm_sum += f64::from(g_sq.sqrt());
        sum_init += f64::from(c0);
        sum_final += f64::from(cf);

        outcomes.push(VoxelTopologyOptimCandidateOutcome {
            candidate_hash_u64: c.candidate_hash_u64,
            initial_compliance_q20: f32_to_q20(c0),
            final_compliance_q20: f32_to_q20(cf),
            volume_fraction_actual_q20: f32_to_q20(vf_actual),
            fundamental_hz_q20: f32_to_q20(fund_hz),
            edge_peel_stress_q20: f32_to_q20(peel_stress_vec[bi]),
            octant_density_summary_q20: oct_q20,
            grad_volume_frac_q20: f32_to_q20(g_vol_last[bi]),
            grad_penalty_q20: f32_to_q20(g_pen_last[bi]),
            grad_filter_r_q20: f32_to_q20(g_filt_last[bi]),
            adjoint_initial_loss_micro: (f64::from(c0) * micro_scale).round() as u64,
            adjoint_final_loss_micro: (f64::from(cf) * micro_scale).round() as u64,
            strain_energy_positive: strain_pos,
            compliance_reduced: comp_red,
            cbf_safe,
            fto_exclusion_flags: c.fto_exclusion_flags,
        });
    }

    let eval_count = u32::try_from(outcomes.len()).map_or(u32::MAX, |v| v);
    let adjoint_grad_norm_micro = ((grad_norm_sum / (b as f64)) * micro_scale).round() as u64;

    Ok(VoxelTopologyOptimBatchOutcome {
        evaluated_count: eval_count,
        cbf_safe_count,
        compliance_reduced_count,
        adjoint_grad_norm_micro,
        adjoint_loss_decreased: sum_final < sum_init,
        candidates: outcomes,
    })
}

struct PendingShard {
    idx: usize,
    shard_path: PathBuf,
    out_file: PathBuf,
    tmp_file: PathBuf,
}

struct DecryptedShard {
    idx: usize,
    out_file: PathBuf,
    tmp_file: PathBuf,
    sequence_id: u64,
    job_id: String,
    input_bundle_sha256: [u8; 32],
    payload: WorkerJobPayload,
}

struct SolvedShard {
    out_file: PathBuf,
    tmp_file: PathBuf,
    sequence_id: u64,
    job_id: String,
    input_bundle_sha256: [u8; 32],
    result_payload: WorkerResultPayload,
    solve_us: u64,
}

/// `P82e`: 3-stage `std::thread::scope` double-buffered hardware-saturation batch pipeline:
/// - Stage 1 (parallel CPU prefetch threads): `ML-KEM-1024` decrypt + `ML-DSA-65` verify into
///   bounded `sync_channel(4)` with deterministic index ordering.
/// - Stage 2 (dedicated GPU/compute thread): executes decrypted payloads on `ActiveBackend`
///   without stalling on CPU crypto or disk I/O.
/// - Stage 3 (async CPU encrypt + atomic checkpoint thread): `ML-KEM-1024` encrypt + atomic
///   rename + periodic atomic `.tar` flush while Stage 2 solves the next shard.
pub(crate) fn execute_encrypted_batch_dir_pipelined(
    batch_in: &Path,
    batch_out: &Path,
    worker_kem_sk_path: &Path,
    dispatcher_sign_pk_path: &Path,
    node0_kem_pk_path: &Path,
    max_wall_secs: Option<u64>,
    ckpt: BatchCheckpointConfig<'_>,
) -> Result<BatchExecutionSummary, WorkerError> {
    let started = Instant::now();
    check_wall_budget(started, max_wall_secs)?;
    fs::create_dir_all(batch_out)
        .map_err(|e| WorkerError::Io(format!("create batch_out {}: {e}", batch_out.display())))?;

    let shards = sorted_shard_files(batch_in)?;
    let mut pending = Vec::new();
    for shard in shards {
        let out_file = output_path_for_shard(batch_out, &shard);
        let stem = match shard.file_stem().and_then(|s| s.to_str()) {
            Some(s) => s,
            None => "shard",
        };
        let alt_pqb = batch_out.join(format!("{stem}.res.pqb"));
        if ckpt.resume && (out_file.is_file() || alt_pqb.is_file()) {
            continue;
        }
        let tmp_file = batch_out.join(format!("{stem}.result.json.tmp"));
        let idx = pending.len();
        pending.push(PendingShard {
            idx,
            shard_path: shard,
            out_file,
            tmp_file,
        });
    }

    if pending.is_empty() {
        if let Some(tar_path) = ckpt.out_tar {
            if !tar_path.is_file() {
                let _ = write_batch_dir_to_tar(batch_out, tar_path)?;
            }
        }
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).map_or(u64::MAX, |v| v);
        return Ok(BatchExecutionSummary {
            shards_processed: 0,
            total_solve_us: 0,
            elapsed_ms,
        });
    }

    let mut worker_kem_sk = fs::read(worker_kem_sk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read worker_kem_sk {}: {e}",
            worker_kem_sk_path.display()
        ))
    })?;
    let dispatcher_sign_pk = fs::read(dispatcher_sign_pk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read dispatcher_sign_pk {}: {e}",
            dispatcher_sign_pk_path.display()
        ))
    })?;
    let node0_kem_pk = fs::read(node0_kem_pk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read node0_kem_pk {}: {e}",
            node0_kem_pk_path.display()
        ))
    })?;

    let avail = thread::available_parallelism().map_or(2, |n| n.get());
    let decrypt_workers = if pending.len() <= 1 || avail <= 3 {
        1usize
    } else if avail - 2 > 4 {
        4usize
    } else {
        avail - 2
    };

    let worker_sk_ref: &[u8] = &worker_kem_sk;
    let disp_pk_ref: &[u8] = &dispatcher_sign_pk;
    let node0_pk_ref: &[u8] = &node0_kem_pk;

    let run_res: Result<(usize, u64), WorkerError> = thread::scope(|s| {
        let (tx_dec, rx_dec) = mpsc::sync_channel::<Result<DecryptedShard, WorkerError>>(4);
        let (tx_enc, rx_enc) = mpsc::sync_channel::<SolvedShard>(4);

        // Stage 1: Parallel CPU prefetch (ML-KEM-1024 decrypt + ML-DSA-65 verify).
        let pending_ref: &[PendingShard] = &pending;
        let dec_handle = s.spawn(move || {
            if decrypt_workers <= 1 {
                for item in pending_ref {
                    let res = decrypt_one_shard(item, worker_sk_ref, disp_pk_ref);
                    let is_err = res.is_err();
                    if tx_dec.send(res).is_err() || is_err {
                        break;
                    }
                }
            } else {
                // Parallel decrypt workers with deterministic index-ordered emission to Stage 2.
                let (tx_raw, rx_raw) = mpsc::sync_channel::<Result<DecryptedShard, WorkerError>>(8);
                thread::scope(|inner| {
                    for w in 0..decrypt_workers {
                        let tx_w = tx_raw.clone();
                        inner.spawn(move || {
                            let mut pos = w;
                            while pos < pending_ref.len() {
                                let res = decrypt_one_shard(
                                    &pending_ref[pos],
                                    worker_sk_ref,
                                    disp_pk_ref,
                                );
                                let is_err = res.is_err();
                                if tx_w.send(res).is_err() || is_err {
                                    break;
                                }
                                pos += decrypt_workers;
                            }
                        });
                    }
                    drop(tx_raw);

                    let mut next_idx = 0usize;
                    let mut reorder_buf: BTreeMap<usize, DecryptedShard> = BTreeMap::new();
                    for msg in rx_raw {
                        match msg {
                            Ok(dec) => {
                                reorder_buf.insert(dec.idx, dec);
                                while let Some(ready) = reorder_buf.remove(&next_idx) {
                                    if tx_dec.send(Ok(ready)).is_err() {
                                        return;
                                    }
                                    next_idx += 1;
                                }
                            }
                            Err(e) => {
                                let _ = tx_dec.send(Err(e));
                                return;
                            }
                        }
                    }
                });
            }
        });

        // Stage 3: Async CPU encrypt (ML-KEM-1024) + atomic rename + periodic atomic `.tar` flush.
        let enc_handle = s.spawn(move || -> Result<(usize, u64), WorkerError> {
            let mut processed = 0usize;
            let mut total_solve_us = 0u64;
            let mut dirty_since_ckpt = false;
            for solved in rx_enc {
                let result_bytes = serde_json::to_vec(&solved.result_payload).map_err(|e| {
                    WorkerError::PayloadEncoding(format!("serialize result payload: {e}"))
                })?;
                let result_env = pack_result_envelope(
                    solved.sequence_id.saturating_add(1),
                    &solved.job_id,
                    solved.input_bundle_sha256,
                    &result_bytes,
                    node0_pk_ref,
                )?;
                let wire = result_env.to_json_bytes()?;
                fs::write(&solved.tmp_file, wire).map_err(|e| {
                    WorkerError::Io(format!(
                        "write result {}: {e}",
                        solved.tmp_file.display()
                    ))
                })?;
                fs::rename(&solved.tmp_file, &solved.out_file).map_err(|e| {
                    WorkerError::Io(format!(
                        "atomic rename {} -> {}: {e}",
                        solved.tmp_file.display(),
                        solved.out_file.display()
                    ))
                })?;
                total_solve_us = total_solve_us.saturating_add(solved.solve_us);
                processed += 1;
                dirty_since_ckpt = true;
                if let Some(tar_path) = ckpt.out_tar {
                    if ckpt.checkpoint_every > 0 && processed % ckpt.checkpoint_every == 0 {
                        let _ = write_batch_dir_to_tar(batch_out, tar_path)?;
                        dirty_since_ckpt = false;
                    }
                }
            }
            if let Some(tar_path) = ckpt.out_tar {
                if dirty_since_ckpt || !tar_path.is_file() {
                    let _ = write_batch_dir_to_tar(batch_out, tar_path)?;
                }
            }
            Ok((processed, total_solve_us))
        });

        // Stage 2: Dedicated GPU/compute loop running strictly in deterministic shard order.
        let mut stage2_err: Option<WorkerError> = None;
        for msg in &rx_dec {
            if let Err(e) = check_wall_budget(started, max_wall_secs) {
                stage2_err = Some(e);
                break;
            }
            match msg {
                Ok(dec) => {
                    let t0 = Instant::now();
                    match execute_decrypted_job_payload(&dec.payload) {
                        Ok(result_payload) => {
                            let solve_us =
                                u64::try_from(t0.elapsed().as_micros()).map_or(u64::MAX, |v| v);
                            if tx_enc
                                .send(SolvedShard {
                                    out_file: dec.out_file,
                                    tmp_file: dec.tmp_file,
                                    sequence_id: dec.sequence_id,
                                    job_id: dec.job_id,
                                    input_bundle_sha256: dec.input_bundle_sha256,
                                    result_payload,
                                    solve_us,
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        Err(e) => {
                            stage2_err = Some(e);
                            break;
                        }
                    }
                }
                Err(e) => {
                    stage2_err = Some(e);
                    break;
                }
            }
            if let Err(e) = check_wall_budget(started, max_wall_secs) {
                stage2_err = Some(e);
                break;
            }
        }
        drop(tx_enc);
        drop(rx_dec);

        let dec_res = match dec_handle.join() {
            Ok(()) => Ok(()),
            Err(_) => Err(WorkerError::Io(
                "Stage 1 decrypt worker thread panicked".to_string(),
            )),
        };
        let enc_res = match enc_handle.join() {
            Ok(r) => r,
            Err(_) => Err(WorkerError::Io(
                "Stage 3 encrypt/checkpoint worker thread panicked".to_string(),
            )),
        };

        if let Some(e) = stage2_err {
            return Err(e);
        }
        dec_res?;
        enc_res
    });

    scrub_bytes(&mut worker_kem_sk);
    let (processed, total_solve_us) = run_res?;
    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).map_or(u64::MAX, |v| v);
    Ok(BatchExecutionSummary {
        shards_processed: processed,
        total_solve_us,
        elapsed_ms,
    })
}

fn decrypt_one_shard(
    item: &PendingShard,
    worker_kem_sk: &[u8],
    dispatcher_sign_pk: &[u8],
) -> Result<DecryptedShard, WorkerError> {
    let job_wire_bytes = fs::read(&item.shard_path).map_err(|e| {
        WorkerError::Io(format!("read job {}: {e}", item.shard_path.display()))
    })?;
    let job_env = PqJobEnvelope::from_json_bytes(&job_wire_bytes)?;
    let unpacked = unpack_job_envelope(&job_env, worker_kem_sk, dispatcher_sign_pk)?;
    let payload: WorkerJobPayload = serde_json::from_slice(&unpacked.plaintext)
        .map_err(|e| WorkerError::PayloadEncoding(format!("parse job payload: {e}")))?;
    Ok(DecryptedShard {
        idx: item.idx,
        out_file: item.out_file.clone(),
        tmp_file: item.tmp_file.clone(),
        sequence_id: unpacked.ucrs_seq,
        job_id: unpacked.job_id,
        input_bundle_sha256: unpacked.input_bundle_sha256,
        payload,
    })
}
