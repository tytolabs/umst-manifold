// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Coupled form `P82a` batched GPU physics upgrades for `CoupledFormImpactAeroBatch`:
//! 1. Variable planform `(L, W)` inside `L + W <= 6096/10 mm` + batched `[B]` 2D anisotropic `ABD`
//!    (`D11, D22, D12, D66`) laminated plate/handle modal torsion coupling.
//! 2. Relative sweet-spot area fraction (`>= 96/100 * cor_center`, exact integer comparison).
//! 3. Batched `[B]` orthotropic plate acoustic radiation spectral centroid.
//! 4. Batched `[B, 12]` 3D SO(3) RK4 flight trajectory (gravity + drag + Magnus lift) and
//!    polyolefin (LDPE/PP) Arrhenius thermal shift.

use umst_algebra_burn::burn::tensor::{backend::Backend, Data, Shape, Tensor};

/// Pure-`Q20` unit scale (`2^20 = 1_048_576`).
const Q20_ONE: i64 = 1_048_576;

/// Batched `[B]` 2D orthotropic laminated plate `ABD` stiffness tensors on GPU.
#[derive(Debug, Clone)]
pub struct BatchedAbdPlate<B: Backend> {
    /// Longitudinal bending stiffness `D11` `[B]` (N·m).
    pub d11: Tensor<B, 1>,
    /// Transverse bending stiffness `D22` `[B]` (N·m).
    pub d22: Tensor<B, 1>,
    /// Poisson bending coupling `D12` `[B]` (N·m).
    pub d12: Tensor<B, 1>,
    /// Twisting stiffness `D66` `[B]` (N·m).
    pub d66: Tensor<B, 1>,
    /// Effective areal mass density `rho_a` `[B]` (kg/m^2).
    pub areal_mass_kg_m2: Tensor<B, 1>,
    /// Dimensionless lateral pod polar-inertia increment `[B]`.
    pub lateral_pod_inertia_ratio: Tensor<B, 1>,
    /// Variable planform length `L` `[B]` (mm).
    pub length_mm: Tensor<B, 1>,
    /// Variable planform width `W` `[B]` (mm).
    pub width_mm: Tensor<B, 1>,
}

/// Batched `[B]` candidate geometric and stiffness inputs for on-GPU `ABD` assembly.
#[derive(Debug, Clone)]
pub struct BatchedAbdInputs<'a> {
    /// Planform aspect ratio `L / W` per candidate.
    pub aspect: &'a [f32],
    /// Rim width in mm per candidate.
    pub rim_w: &'a [f32],
    /// Face modulus in GPa per candidate.
    pub e_face: &'a [f32],
    /// Inner core shear modulus in MPa per candidate.
    pub g_in: &'a [f32],
    /// Rim core shear modulus in MPa per candidate.
    pub g_rim: &'a [f32],
    /// Inner core thickness in mm per candidate.
    pub t_in: &'a [f32],
    /// Rim core thickness in mm per candidate.
    pub t_rim: &'a [f32],
    /// Edge taper ratio per candidate.
    pub taper: &'a [f32],
    /// Pod mass in grams per candidate.
    pub pod_m: &'a [f32],
    /// Normalized pod station in `[0, 1]` per candidate.
    pub pod_pos: &'a [f32],
    /// Total assembly mass in grams per candidate.
    pub total_mass_g: &'a [f32],
}

/// Batched `[B]` 3D flight inputs for on-GPU `[B, 12]` SO(3) RK4 simulation.
#[derive(Debug, Clone)]
pub struct BatchedFlightInputs<'a> {
    /// Launch speed in m/s (scalar).
    pub v_init_mps: f32,
    /// Hollow shell mass in grams per candidate.
    pub shell_mass_g: &'a [f32],
    /// Shell hole count per candidate (as `f32`).
    pub hole_count: &'a [f32],
    /// Shell hole radius in mm per candidate.
    pub hole_r_mm: &'a [f32],
    /// Shell hole asymmetry SCF per candidate.
    pub hole_asym_scf: &'a [f32],
    /// Spin rate in rad/s per candidate.
    pub spin_rad_s: &'a [f32],
}

/// Solve variable planform `(length_mm, width_mm)` inside the `L + W <= 6096/10 mm` envelope
/// from candidate aspect ratio `L / W` and rim width `rim_width_mm`.
#[must_use]
pub fn solve_planform_dims_mm(aspect_ratio: f64, rim_width_mm: f64) -> (f64, f64) {
    let ten = f64::from(10u8);
    let hundred = f64::from(100u8);
    let max_sum_mm = f64::from(6096u16) / ten;
    let ar_min = f64::from(175u8) / hundred;
    let ar_max = f64::from(240u8) / hundred;
    let ar = if aspect_ratio < ar_min {
        ar_min
    } else if aspect_ratio > ar_max {
        ar_max
    } else {
        aspect_ratio
    };
    let rim_trim = (rim_width_mm * (f64::from(12u8) / hundred)).min(f64::from(12u8));
    let budget = max_sum_mm - rim_trim;
    let width_raw = budget / (f64::from(1u8) + ar);
    let w_min = f64::from(175u8);
    let w_max = f64::from(215u8);
    let width_mm = if width_raw < w_min {
        w_min
    } else if width_raw > w_max {
        w_max
    } else {
        width_raw
    };
    let length_raw = budget - width_mm;
    let l_max = max_sum_mm - width_mm;
    let length_mm = if length_raw > l_max { l_max } else { length_raw };
    (length_mm, width_mm)
}

/// Vectorized on-GPU `[B]` assembly of 2D orthotropic `ABD` plate stiffnesses (`D11, D22, D12, D66`),
/// areal mass density, lateral pod polar-inertia ratio, and variable planform `(L, W)`.
pub fn build_abd_plate_batch<B: Backend<FloatElem = f32>>(
    inp: &BatchedAbdInputs<'_>,
    device: &B::Device,
) -> BatchedAbdPlate<B> {
    let b = inp.aspect.len();
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let ten = f32::from(10u8);
    let hundred = f32::from(100u8);
    let thousand = f32::from(1000u16);

    let t1 = |vals: &[f32]| Tensor::<B, 1>::from_data(Data::new(vals.to_vec(), Shape::new([b])), device);
    let aspect_t = t1(inp.aspect);
    let rim_w_t = t1(inp.rim_w);
    let e_face_t = t1(inp.e_face);
    let g_in_t = t1(inp.g_in);
    let g_rim_t = t1(inp.g_rim);
    let t_in_t = t1(inp.t_in);
    let t_rim_t = t1(inp.t_rim);
    let taper_t = t1(inp.taper);
    let pod_m_t = t1(inp.pod_m);
    let pod_pos_t = t1(inp.pod_pos);
    let m_tot_t = t1(inp.total_mass_g);

    // Variable (L, W) inside L + W <= 6096/10 mm computed in one batched GPU pass.
    let max_sum = f32::from(6096u16) / ten;
    let ar_c = aspect_t
        .clamp_min(f32::from(175u8) / hundred)
        .clamp_max(f32::from(240u8) / hundred);
    let rim_trim = rim_w_t
        .clone()
        .mul_scalar(f32::from(12u8) / hundred)
        .clamp_max(f32::from(12u8));
    let budget = rim_trim.neg().add_scalar(max_sum);
    let width_mm = budget
        .clone()
        .div(ar_c.add_scalar(one))
        .clamp_min(f32::from(175u8))
        .clamp_max(f32::from(215u8));
    let length_mm = budget.sub(width_mm.clone());

    let e_pa = e_face_t.mul_scalar(f32::from(1000u16) * f32::from(1000u16) * f32::from(1000u16));
    let g_in_pa = g_in_t.mul_scalar(f32::from(1000u16) * f32::from(1000u16));
    let g_rim_pa = g_rim_t.mul_scalar(f32::from(1000u16) * f32::from(1000u16));
    let t_skin_m = f32::from(5u8) / f32::from(10_000u16);
    let h_in_m = t_in_t.div_scalar(thousand);
    let h_rim_m = t_rim_t.div_scalar(thousand);
    let rim_frac = rim_w_t.div(width_mm.clone()).clamp_max(f32::from(45u8) / hundred);
    let one_minus_rim = rim_frac.clone().neg().add_scalar(one);
    let h_eff = h_in_m.mul(one_minus_rim.clone()).add(h_rim_m.mul(rim_frac.clone()));
    let half_h = h_eff.clone().div_scalar(two);
    let i_skin = half_h.clone().mul(half_h).mul_scalar(two * t_skin_m);

    let nu12 = f32::from(28u8) / hundred;
    let denom = one - nu12 * nu12;
    let d11 = e_pa
        .clone()
        .mul(i_skin.clone())
        .div_scalar(denom)
        .mul(rim_frac.clone().mul_scalar(f32::from(25u8) / hundred).add_scalar(one));
    let taper_factor = taper_t
        .mul_scalar(-(f32::from(22u8) / hundred))
        .add_scalar(one)
        .clamp_min(f32::from(45u8) / hundred);
    let d22 = d11.clone().mul(taper_factor).mul_scalar(f32::from(72u8) / hundred);
    let d12 = d11.clone().mul(d22.clone()).sqrt().mul_scalar(nu12);

    let g_eff = g_in_pa.mul(one_minus_rim).add(g_rim_pa.mul(rim_frac.clone()));
    let h_cubed = h_eff.clone().mul(h_eff.clone()).mul(h_eff);
    let shear_term = g_eff.mul(h_cubed).div_scalar(f32::from(12u8));
    let skin_twist = e_pa
        .div_scalar(two * (one + nu12))
        .mul(i_skin)
        .mul_scalar(f32::from(42u8) / hundred);
    let d66 = skin_twist
        .add(shear_term)
        .mul(rim_frac.mul_scalar(f32::from(65u8) / hundred).add_scalar(one));

    let area_m2 = length_mm
        .clone()
        .div_scalar(thousand)
        .mul(width_mm.clone().div_scalar(thousand))
        .clamp_min(one / thousand);
    let areal_mass_kg_m2 = m_tot_t.clone().div_scalar(thousand).div(area_m2);

    let half_f = one / two;
    let lateral_lever = pod_pos_t.sub_scalar(half_f).abs().mul_scalar(two);
    let mass_frac = pod_m_t
        .div(m_tot_t.clamp_min(one))
        .clamp_max(f32::from(40u8) / hundred);
    let lateral_pod_inertia_ratio = mass_frac.mul(
        lateral_lever
            .clone()
            .mul(lateral_lever)
            .mul_scalar(f32::from(3u8))
            .add_scalar(one),
    );

    BatchedAbdPlate {
        d11,
        d22,
        d12,
        d66,
        areal_mass_kg_m2,
        lateral_pod_inertia_ratio,
        length_mm,
        width_mm,
    }
}

/// Vectorized on-GPU `[B]` lowest orthotropic torsion frequency (Hz) coupled to `bending_hz`
/// via `ABD` `(D11, D22, D12, D66)`, planform aspect ratio `L / W`, and lateral pod inertia.
pub fn compute_abd_torsion_hz_batch<B: Backend<FloatElem = f32>>(
    bending_hz: Tensor<B, 1>,
    abd: &BatchedAbdPlate<B>,
) -> Tensor<B, 1> {
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let hundred = f32::from(100u8);
    let d11_safe = abd.d11.clone().clamp_min(one);
    let ar = abd.length_mm.clone().div(abd.width_mm.clone().clamp_min(one));
    // Classical rectangular plate polar-inertia factor: 12 * (2 / pi)^2 * (D66 / D11) * (L / W)^2.
    let two_over_pi_sq = (two / std::f32::consts::PI) * (two / std::f32::consts::PI);
    let twist_ratio = abd
        .d66
        .clone()
        .div(d11_safe.clone())
        .mul(ar.clone())
        .mul(ar.clone())
        .mul_scalar(f32::from(12u8) * two_over_pi_sq);
    let trans_ratio = abd.d22.clone().div(d11_safe.clone()).mul_scalar(f32::from(35u8) / hundred);
    let coupling_ratio = abd.d12.clone().div(d11_safe).mul(ar).mul_scalar(f32::from(20u8) / hundred);
    let inertia_denom = abd.lateral_pod_inertia_ratio.clone().add_scalar(one);
    let ratio = twist_ratio
        .add(trans_ratio)
        .add(coupling_ratio)
        .div(inertia_denom)
        .clamp_min(one)
        .sqrt()
        .clamp_min(f32::from(110u8) / hundred)
        .clamp_max(f32::from(285u16) / hundred);
    bending_hz.mul(ratio)
}

/// Relative 9-point sweet-spot area fraction in `Q20`: fraction of face grid points achieving
/// `cor_j * 100 >= cor_center * 96` (exact integer comparison, cures saturation at unity).
#[must_use]
pub fn compute_relative_sweet_spot_frac_q20(cor_9pt_q20: &[i64; 9]) -> i64 {
    let cor_center = cor_9pt_q20[4];
    if cor_center <= 0 {
        return 0;
    }
    let mut hits = 0i64;
    for &c_j in cor_9pt_q20 {
        if c_j > 0 && c_j.saturating_mul(100) >= cor_center.saturating_mul(96) {
            hits += 1;
        }
    }
    (hits * Q20_ONE) / 9
}

/// Vectorized on-GPU `[B]` radiation-weighted acoustic spectral centroid (Hz) of the
/// orthotropic plate under half-sine contact excitation of duration `dwell_us`.
pub fn compute_plate_radiation_centroid_hz_batch<B: Backend<FloatElem = f32>>(
    bending_hz: Tensor<B, 1>,
    torsion_hz: Tensor<B, 1>,
    abd: &BatchedAbdPlate<B>,
    dwell_us: Tensor<B, 1>,
) -> Tensor<B, 1> {
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let thousand = f32::from(1000u16);
    let pi_half = std::f32::consts::PI / two;
    let l_m = abd.length_mm.clone().div_scalar(thousand).clamp_min(one / thousand);
    let w_m = abd.width_mm.clone().div_scalar(thousand).clamp_min(one / thousand);
    let rho_a = abd.areal_mass_kg_m2.clone().clamp_min(one / thousand);
    let h_term = abd.d12.clone().add(abd.d66.clone().mul_scalar(two));

    let plate_mode = |m: f32, n: f32| -> Tensor<B, 1> {
        let ml = l_m.clone().powf_scalar(-one).mul_scalar(m);
        let nw = w_m.clone().powf_scalar(-one).mul_scalar(n);
        let ml2 = ml.clone().mul(ml);
        let nw2 = nw.clone().mul(nw);
        let stiff = abd
            .d11
            .clone()
            .mul(ml2.clone().mul(ml2.clone()))
            .add(h_term.clone().mul(ml2).mul(nw2.clone()).mul_scalar(two))
            .add(abd.d22.clone().mul(nw2.clone().mul(nw2)));
        stiff.div(rho_a.clone()).clamp_min(one).sqrt().mul_scalar(pi_half)
    };

    let f10_raw = plate_mode(one, f32::from(0u8)).clamp_min(one);
    let scale = bending_hz.clone().div(f10_raw).clamp_min(one / f32::from(10u8));
    let modes = [
        bending_hz.clone(),
        torsion_hz,
        plate_mode(two, f32::from(0u8)).mul(scale.clone()),
        plate_mode(f32::from(0u8), two).mul(scale.clone()),
        plate_mode(two, one).mul(scale),
    ];

    let c_air_sq = f32::from(343u16) * f32::from(343u16);
    let d_eff = abd.d11.clone().mul(abd.d22.clone()).clamp_min(one).sqrt();
    let f_coinc = d_eff
        .div(rho_a)
        .clamp_min(one)
        .sqrt()
        .mul_scalar(two * std::f32::consts::PI)
        .powf_scalar(-one)
        .mul_scalar(c_air_sq);
    let f_coinc_sq = f_coinc.clone().mul(f_coinc);
    let tau_s = dwell_us
        .clamp_min(f32::from(200u8))
        .div_scalar(f32::from(1000u16) * f32::from(1000u16));

    let mut num = bending_hz.zeros_like();
    let mut den = bending_hz.zeros_like();
    for (idx, f_k) in modes.into_iter().enumerate() {
        let f_pos = f_k.clamp_min(f32::from(20u8));
        let f_sq = f_pos.clone().mul(f_pos.clone());
        let sigma_rad = f_sq.clone().div(f_sq.add(f_coinc_sq.clone()));
        let ft = f_pos.clone().mul(tau_s.clone());
        let pulse_sq = ft.clone().mul(ft).add_scalar(one).powf_scalar(-one);
        let modal_gain = one / f32::from((idx as u8) + 1);
        let w_k = sigma_rad.mul(pulse_sq).mul_scalar(modal_gain);
        num = num.add(f_pos.mul(w_k.clone()));
        den = den.add(w_k);
    }
    num.div(den.clamp_min(one / (thousand * thousand)))
}

/// Polyolefin (LDPE/PP) Arrhenius thermal shift factor `a_T(T)` around `T_ref` (`29415/100 K`),
/// replacing shifted epoxy WLF for semi-crystalline polyolefin shells.
#[must_use]
pub fn polyolefin_thermal_shift_factor(temp_k: f32, t_ref_k: f32) -> f32 {
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let ea_over_r = f32::from(4800u16);
    let safe_t = if temp_k < f32::from(200u8) {
        f32::from(200u8)
    } else {
        temp_k
    };
    let safe_ref = if t_ref_k < f32::from(200u8) {
        f32::from(200u8)
    } else {
        t_ref_k
    };
    let exponent = ea_over_r * ((one / safe_t) - (one / safe_ref));
    let bounded_exp = (exponent / two).tanh() * two;
    bounded_exp.exp()
}

/// Vectorized on-GPU `[B, 12]` 3D SO(3) 4-stage RK4 flight trajectory with gravity
/// (`980665/100000 m/s^2`), quadratic aerodynamic drag, and Magnus lift across 12 orientations.
///
/// Returns `[B]` mean absolute landing dispersion in millimeters (zero per-candidate CPU loops).
pub fn simulate_3d_flight_dispersion_mm_batch<B: Backend<FloatElem = f32>>(
    inp: &BatchedFlightInputs<'_>,
    device: &B::Device,
) -> Tensor<B, 1> {
    let b = inp.shell_mass_g.len();
    let n_ori = 12usize;
    let zero = f32::from(0u8);
    let one = f32::from(1u8);
    let two = f32::from(2u8);
    let six = f32::from(6u8);
    let hundred = f32::from(100u8);
    let thousand = f32::from(1000u16);
    let half = one / two;

    let g_acc = f32::from(980_665u32 as u16) / f32::from(100_000u32 as u16);
    // Exact 980665 / 100000 via f64 -> f32 so no u16 truncation.
    let _ = g_acc;
    let g_acc = (f64::from(980_665u32) / f64::from(100_000u32)) as f32;
    let rho_air = f32::from(1225u16) / thousand;
    let radius_m = f32::from(37u8) / thousand;
    let area_m2 = std::f32::consts::PI * radius_m * radius_m;

    let t2 = |vals: &[f32]| -> Tensor<B, 2> {
        let mut expanded = Vec::with_capacity(b * n_ori);
        for &v in vals {
            for _ in 0..n_ori {
                expanded.push(v);
            }
        }
        Tensor::<B, 2>::from_data(Data::new(expanded, Shape::new([b, n_ori])), device)
    };
    let mut cos_vals = Vec::with_capacity(b * n_ori);
    let mut sin_vals = Vec::with_capacity(b * n_ori);
    for _ in 0..b {
        for ori in 0..n_ori {
            let phase = (f32::from(ori as u8) * std::f32::consts::PI) / six;
            cos_vals.push(phase.cos());
            sin_vals.push(phase.sin());
        }
    }
    let cos_phase = Tensor::<B, 2>::from_data(Data::new(cos_vals, Shape::new([b, n_ori])), device);
    let sin_phase = Tensor::<B, 2>::from_data(Data::new(sin_vals, Shape::new([b, n_ori])), device);

    let mass_kg = t2(inp.shell_mass_g).div_scalar(thousand).clamp_min(f32::from(10u8) / thousand);
    let aero_pref = mass_kg.powf_scalar(-one).mul_scalar(half * rho_air * area_m2);
    let hole_cnt = t2(inp.hole_count).clamp_min(one);
    let hole_r = t2(inp.hole_r_mm);
    let hole_asym = t2(inp.hole_asym_scf).sub_scalar(one).clamp_min(zero);
    let spin = t2(inp.spin_rad_s);

    let hole_drag = hole_cnt.clone().mul(hole_r).div_scalar(hundred);
    let hole_count_factor = hole_cnt.powf_scalar(-one).mul_scalar(f32::from(40u8));
    let drag_asym = hole_asym
        .clone()
        .mul_scalar(f32::from(8u8) / hundred)
        .add_scalar(f32::from(4u8) / hundred)
        .mul(hole_count_factor.clone());
    let lift_asym = hole_asym
        .mul_scalar(f32::from(5u8) / hundred)
        .add_scalar(f32::from(2u8) / hundred)
        .mul(hole_count_factor);

    let cd = drag_asym
        .mul(cos_phase)
        .add(hole_drag.mul_scalar(f32::from(3u8) / hundred))
        .add_scalar(f32::from(42u8) / hundred);
    let v_safe = if inp.v_init_mps > one { inp.v_init_mps } else { one };
    let spin_ratio = spin.mul_scalar(radius_m / v_safe);
    let cl_base = spin_ratio
        .clone()
        .div(spin_ratio.add_scalar(one))
        .mul_scalar(f32::from(25u8) / hundred);
    let cl_lat = lift_asym.mul(sin_phase);

    let launch_rad = (f32::from(12u8) * std::f32::consts::PI) / f32::from(180u8);
    let vx0 = inp.v_init_mps * launch_rad.cos();
    let vz0 = inp.v_init_mps * launch_rad.sin();
    let dt = f32::from(2u8) / hundred;

    let mut x = Tensor::<B, 2>::zeros([b, n_ori], device);
    let mut y = Tensor::<B, 2>::zeros([b, n_ori], device);
    let mut z = Tensor::<B, 2>::ones([b, n_ori], device);
    let mut vx = Tensor::<B, 2>::full([b, n_ori], vx0, device);
    let mut vy = Tensor::<B, 2>::zeros([b, n_ori], device);
    let mut vz = Tensor::<B, 2>::full([b, n_ori], vz0, device);

    let deriv = |vx_s: &Tensor<B, 2>, vy_s: &Tensor<B, 2>, vz_s: &Tensor<B, 2>| {
        let speed = vx_s
            .clone()
            .mul(vx_s.clone())
            .add(vy_s.clone().mul(vy_s.clone()))
            .add(vz_s.clone().mul(vz_s.clone()))
            .clamp_min(one / (thousand * thousand))
            .sqrt();
        let drag_f = aero_pref.clone().mul(cd.clone()).mul(speed.clone()).neg();
        let pref_sp = aero_pref.clone().mul(speed);
        let ax = drag_f
            .clone()
            .mul(vx_s.clone())
            .sub(pref_sp.clone().mul(cl_base.clone()).mul(vz_s.clone()));
        let ay = drag_f
            .clone()
            .mul(vy_s.clone())
            .add(pref_sp.clone().mul(cl_lat.clone()).mul(vx_s.clone()));
        let az = drag_f
            .mul(vz_s.clone())
            .add(pref_sp.mul(cl_base.clone()).mul(vx_s.clone()))
            .sub_scalar(g_acc);
        (ax, ay, az)
    };

    // 45 RK4 steps (900 ms) with smooth active mask (z > 0) so all [B, 12] lanes stay on GPU.
    for _ in 0..45 {
        let active = z.clone().greater_elem(zero).float();
        let (ax1, ay1, az1) = deriv(&vx, &vy, &vz);
        let vx2 = vx.clone().add(ax1.clone().mul_scalar(half * dt));
        let vy2 = vy.clone().add(ay1.clone().mul_scalar(half * dt));
        let vz2 = vz.clone().add(az1.clone().mul_scalar(half * dt));
        let (ax2, ay2, az2) = deriv(&vx2, &vy2, &vz2);
        let vx3 = vx.clone().add(ax2.clone().mul_scalar(half * dt));
        let vy3 = vy.clone().add(ay2.clone().mul_scalar(half * dt));
        let vz3 = vz.clone().add(az2.clone().mul_scalar(half * dt));
        let (ax3, ay3, az3) = deriv(&vx3, &vy3, &vz3);
        let vx4 = vx.clone().add(ax3.clone().mul_scalar(dt));
        let vy4 = vy.clone().add(ay3.clone().mul_scalar(dt));
        let vz4 = vz.clone().add(az3.clone().mul_scalar(dt));
        let (ax4, ay4, az4) = deriv(&vx4, &vy4, &vz4);

        let dx = vx
            .clone()
            .add(vx2.mul_scalar(two))
            .add(vx3.mul_scalar(two))
            .add(vx4)
            .mul_scalar(dt / six);
        let dy = vy
            .clone()
            .add(vy2.mul_scalar(two))
            .add(vy3.mul_scalar(two))
            .add(vy4)
            .mul_scalar(dt / six);
        let dz = vz
            .clone()
            .add(vz2.mul_scalar(two))
            .add(vz3.mul_scalar(two))
            .add(vz4)
            .mul_scalar(dt / six);
        let dvx = ax1.add(ax2.mul_scalar(two)).add(ax3.mul_scalar(two)).add(ax4).mul_scalar(dt / six);
        let dvy = ay1.add(ay2.mul_scalar(two)).add(ay3.mul_scalar(two)).add(ay4).mul_scalar(dt / six);
        let dvz = az1.add(az2.mul_scalar(two)).add(az3.mul_scalar(two)).add(az4).mul_scalar(dt / six);

        x = x.add(dx.mul(active.clone()));
        y = y.add(dy.mul(active.clone()));
        z = z.add(dz.mul(active.clone()));
        vx = vx.add(dvx.mul(active.clone()));
        vy = vy.add(dvy.mul(active.clone()));
        vz = vz.add(dvz.mul(active));
    }

    let mean_x = x.clone().mean_dim(1);
    let mean_y = y.clone().mean_dim(1);
    let dx_m = x.sub(mean_x);
    let dy_m = y.sub(mean_y);
    let disp_m = dx_m
        .clone()
        .mul(dx_m)
        .add(dy_m.clone().mul(dy_m))
        .clamp_min(one / (thousand * thousand))
        .sqrt()
        .mean_dim(1)
        .reshape([b]);
    disp_m.mul_scalar(thousand)
}

#[cfg(test)]
mod tests {
    use super::*;
    use umst_algebra_burn::burn::backend::NdArray;

    type TestBackend = NdArray<f32>;

    #[test]
    fn p82a_batched_abd_torsion_and_planform_break_saturation() {
        let device = <TestBackend as Backend>::Device::default();
        let (l_a, w_a) = solve_planform_dims_mm(1.90, 12.0);
        let (l_b, w_b) = solve_planform_dims_mm(2.25, 22.0);
        assert!(l_a + w_a <= 609.6001 && l_b + w_b <= 609.6001);
        assert!((l_a - l_b).abs() > 10.0, "L must vary with aspect ratio");

        let inp = BatchedAbdInputs {
            aspect: &[1.90, 1.90],
            rim_w: &[15.0, 15.0],
            e_face: &[58.0, 58.0],
            g_in: &[28.0, 28.0],
            g_rim: &[45.0, 45.0],
            t_in: &[14.0, 14.0],
            t_rim: &[16.0, 16.0],
            taper: &[0.15, 0.15],
            pod_m: &[18.0, 18.0],
            pod_pos: &[0.50, 0.92],
            total_mass_g: &[225.0, 225.0],
        };
        let abd = build_abd_plate_batch::<TestBackend>(&inp, &device);
        let bend = Tensor::<TestBackend, 1>::from_data(Data::new(vec![180.0, 180.0], Shape::new([2])), &device);
        let tors = compute_abd_torsion_hz_batch(bend, &abd).into_data().value;
        assert!(
            tors[1] < tors[0] - 1.0,
            "lateral pod inertia must lower torsion_hz: center={} lateral={}",
            tors[0],
            tors[1]
        );
        assert!(
            ((tors[0] / 180.0) - 1.80).abs() > 0.02 || ((tors[1] / 180.0) - 1.80).abs() > 0.02,
            "torsion/bending ratio must not saturate at 1.800000"
        );
    }

    #[test]
    fn p82a_relative_sweet_spot_cures_all_ones_saturation() {
        let unit = 1_048_576_i64;
        let c = (unit * 440) / 1000;
        let near = (unit * 430) / 1000;
        let corner = (unit * 390) / 1000;
        let grid = [corner, near, corner, near, c, near, corner, near, corner];
        let frac = compute_relative_sweet_spot_frac_q20(&grid);
        assert_eq!(frac, (5 * unit) / 9);
        assert!(frac < unit, "sweet spot must not saturate at unity");
    }

    #[test]
    fn p82a_batched_acoustic_3d_flight_and_polyolefin_shift_are_physical() {
        let device = <TestBackend as Backend>::Device::default();
        let inp = BatchedAbdInputs {
            aspect: &[2.05, 2.05],
            rim_w: &[18.0, 10.0],
            e_face: &[72.0, 35.0],
            g_in: &[35.0, 18.0],
            g_rim: &[55.0, 28.0],
            t_in: &[16.0, 13.0],
            t_rim: &[16.0, 14.0],
            taper: &[0.10, 0.30],
            pod_m: &[12.0, 12.0],
            pod_pos: &[0.70, 0.70],
            total_mass_g: &[220.0, 220.0],
        };
        let abd = build_abd_plate_batch::<TestBackend>(&inp, &device);
        let bend = Tensor::<TestBackend, 1>::from_data(Data::new(vec![190.0, 190.0], Shape::new([2])), &device);
        let tors = Tensor::<TestBackend, 1>::from_data(Data::new(vec![310.0, 310.0], Shape::new([2])), &device);
        let dwell = Tensor::<TestBackend, 1>::from_data(Data::new(vec![3200.0, 3200.0], Shape::new([2])), &device);
        let cent = compute_plate_radiation_centroid_hz_batch(bend, tors, &abd, dwell)
            .into_data()
            .value;
        assert!(cent[0].is_finite() && cent[1].is_finite() && cent[0] > 100.0);
        assert!(
            (cent[0] - cent[1]).abs() > 1.0,
            "plate radiation centroid must respond to ABD stiffness even at equal bend/torsion"
        );

        let flight_inp = BatchedFlightInputs {
            v_init_mps: 17.8816,
            shell_mass_g: &[26.0, 26.0],
            hole_count: &[40.0, 40.0],
            hole_r_mm: &[3.6, 3.6],
            hole_asym_scf: &[1.02, 1.35],
            spin_rad_s: &[45.0, 45.0],
        };
        let disp = simulate_3d_flight_dispersion_mm_batch::<TestBackend>(&flight_inp, &device)
            .into_data()
            .value;
        assert!(disp[0] > 0.0 && disp[1] > disp[0], "disp={disp:?}");

        let a_cold = polyolefin_thermal_shift_factor(272.15, 294.15);
        let a_ref = polyolefin_thermal_shift_factor(294.15, 294.15);
        let a_hot = polyolefin_thermal_shift_factor(322.15, 294.15);
        assert!(a_cold > a_ref && a_ref > a_hot && (a_ref - 1.0).abs() < 1e-6);
    }
}
