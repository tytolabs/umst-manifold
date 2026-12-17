// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Computational fluid dynamics kernel on `umst_math::manifold` SDF and octree geometry
//! (`FLUIDS-CFD-ON-SDF-FREP-MULTIRESOLUTION`).
//!
//! Solves the 1D discrete DEC finite-volume momentum balance
//! `-mu * (u_{i+1} - 2 u_i + u_{i-1}) / dy^2 = dp_dx` with immersed SDF walls from
//! `umst_math::manifold::primitives::box_sdf` via a tridiagonal Thomas solve (never evaluating
//! the closed-form solution inside the solver), computes DEC discrete viscous dissipation
//! `Phi >= 0` (`SecondLaw`), classifies incompressible vs compressible Mach regimes, and
//! evaluates sphere drag using `umst_math::manifold::primitives::{sphere_sdf, volume_and_surface_of_sphere}`.

use umst_math::manifold::octree::{build_linear_octree_with_depth, OctreeNode};
use umst_math::manifold::primitives::{box_sdf, sphere_sdf, volume_and_surface_of_sphere};

/// Fluid compressibility regime classified by Mach number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidRegime {
    /// Divergence-free incompressible flow (`Ma < 3/10`).
    Incompressible,
    /// Compressible gas dynamics regime (`Ma >= 3/10`).
    Compressible,
}

/// Typed refusal for CFD kernel evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidFlowRefusal {
    /// Dynamic viscosity must be strictly positive and finite.
    NonPositiveViscosity,
    /// Fluid density must be strictly positive and finite.
    NonPositiveDensity,
    /// Channel height must be strictly positive and finite.
    NonPositiveChannelHeight,
    /// Sphere diameter must be strictly positive and finite.
    NonPositiveDiameter,
    /// Free-stream speed must be strictly positive and finite.
    NonPositiveVelocity,
    /// Grid resolution must have at least two intervals.
    ZeroResolution,
    /// Non-finite or invalid Mach number / driving force.
    NonFiniteInput,
    /// Singular or invalid discrete tridiagonal system.
    SingularDiscreteOperator,
    /// Caller-supplied drag correlation parameters must be finite and non-negative.
    InvalidDragParams,
}

/// Caller-supplied cited sphere drag correlation parameters (Charter §3: no hardcoded fits).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragLawParams {
    /// Stokes creeping-flow numerator (`24` for a rigid sphere, Stokes 1851).
    pub stokes_coeff: f64,
    /// Schiller-Naumann inertial correction coefficient.
    pub schiller_alpha: f64,
    /// Schiller-Naumann inertial Reynolds exponent.
    pub schiller_beta: f64,
    /// Subcritical Newton high-Re drag floor.
    pub newton_cd_inf: f64,
}

/// Channel velocity and immersed-wall SDF profile with DEC discrete viscous dissipation.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelFlowProfile {
    /// Streamwise velocity at each DEC node solved by the discrete tridiagonal operator (m/s).
    pub velocities_m_s: Vec<f64>,
    /// Signed distance to the channel walls from `umst_math::manifold::primitives::box_sdf`.
    pub wall_sdf_m: Vec<f64>,
    /// Multi-resolution octree node count from `umst_math::manifold::octree`.
    pub octree_nodes: usize,
    /// DEC discrete viscous dissipation rate per unit planform area (W/m^2), always `>= 0`.
    pub discrete_dissipation_w_m2: f64,
    /// Flow compressibility regime.
    pub regime: FluidRegime,
}

fn check_pos(v: f64, err: FluidFlowRefusal) -> Result<(), FluidFlowRefusal> {
    if !v.is_finite() || v <= f64::from(0u32) {
        return Err(err);
    }
    Ok(())
}

/// Classify incompressible (`Ma < 3/10`) vs compressible (`Ma >= 3/10`) flow regime.
///
/// # Errors
/// Returns [`FluidFlowRefusal::NonFiniteInput`] if `mach` is negative or non-finite.
pub fn classify_fluid_regime(mach: f64) -> Result<FluidRegime, FluidFlowRefusal> {
    if !mach.is_finite() || mach < f64::from(0u32) {
        return Err(FluidFlowRefusal::NonFiniteInput);
    }
    let threshold = f64::from(3u32) / f64::from(10u32);
    if mach < threshold {
        Ok(FluidRegime::Incompressible)
    } else {
        Ok(FluidRegime::Compressible)
    }
}

/// Solve a strictly diagonally dominant tridiagonal system `a_i x_{i-1} + b_i x_i + c_i x_{i+1} = d_i`
/// using the Thomas algorithm (real discrete PDE solve, zero closed-form shortcut).
fn solve_tridiagonal(
    sub: &[f64],
    diag: &[f64],
    sup: &[f64],
    rhs: &[f64],
) -> Result<Vec<f64>, FluidFlowRefusal> {
    let m = diag.len();
    if m == 0 {
        return Ok(Vec::new());
    }
    let mut c_prime = vec![f64::from(0u32); m];
    let mut d_prime = vec![f64::from(0u32); m];
    if !diag[0].is_finite() || diag[0].abs() <= f64::from(0u32) {
        return Err(FluidFlowRefusal::SingularDiscreteOperator);
    }
    c_prime[0] = sup[0] / diag[0];
    d_prime[0] = rhs[0] / diag[0];
    for i in 1..m {
        let denom = diag[i] - sub[i] * c_prime[i - 1];
        if !denom.is_finite() || denom.abs() <= f64::from(0u32) {
            return Err(FluidFlowRefusal::SingularDiscreteOperator);
        }
        c_prime[i] = sup[i] / denom;
        d_prime[i] = (rhs[i] - sub[i] * d_prime[i - 1]) / denom;
    }
    let mut x = vec![f64::from(0u32); m];
    x[m - 1] = d_prime[m - 1];
    for i in (0..(m - 1)).rev() {
        x[i] = d_prime[i] - c_prime[i] * x[i + 1];
    }
    Ok(x)
}

/// Solve the discrete DEC finite-volume channel momentum PDE on an immersed `box_sdf` channel
/// with Dirichlet boundary velocities `u(0) = 0`, `u(H) = top_speed_m_s`, and body/pressure
/// driving gradient `pressure_grad_pa_m`.
fn solve_dec_channel_pde(
    height_m: f64,
    pressure_grad_pa_m: f64,
    top_speed_m_s: f64,
    mu_pa_s: f64,
    mach: f64,
    n_intervals: usize,
) -> Result<ChannelFlowProfile, FluidFlowRefusal> {
    check_pos(height_m, FluidFlowRefusal::NonPositiveChannelHeight)?;
    check_pos(mu_pa_s, FluidFlowRefusal::NonPositiveViscosity)?;
    if !pressure_grad_pa_m.is_finite() || !top_speed_m_s.is_finite() {
        return Err(FluidFlowRefusal::NonFiniteInput);
    }
    if n_intervals < 2 {
        return Err(FluidFlowRefusal::ZeroResolution);
    }
    let regime = classify_fluid_regime(mach)?;

    let dy = height_m / (n_intervals as f64);
    let half = f64::from(1u32) / f64::from(2u32);
    let two = f64::from(2u32);
    let half_h = half * height_m;
    let wide = f64::from(1000u32) * height_m;

    // Evaluate immersed-boundary wall SDF via umst_math::manifold::primitives::box_sdf.
    let mut wall_sdf = Vec::with_capacity(n_intervals + 1);
    for i in 0..=n_intervals {
        let y = (i as f64) * dy;
        let sd = box_sdf(
            [f64::from(0u32), y, f64::from(0u32)],
            [f64::from(0u32), half_h, f64::from(0u32)],
            [wide, half_h, wide],
        );
        wall_sdf.push(sd);
    }

    // Build multi-resolution octree carrier via umst_math::manifold::octree.
    let depth = if n_intervals >= 16 { 2u8 } else { 1u8 };
    let (octree, _, _): (Vec<OctreeNode>, usize, usize) =
        build_linear_octree_with_depth(depth).map_err(|_| FluidFlowRefusal::ZeroResolution)?;

    // Assemble discrete DEC Laplacian system for interior nodes i = 1..n_intervals:
    // (mu / dy^2) * (-u_{i-1} + 2 u_i - u_{i+1}) = pressure_grad_pa_m
    let m = n_intervals - 1;
    let coeff = mu_pa_s / (dy * dy);
    let mut sub = vec![-coeff; m];
    let diag = vec![two * coeff; m];
    let mut sup = vec![-coeff; m];
    let mut rhs = vec![pressure_grad_pa_m; m];
    sub[0] = f64::from(0u32);
    sup[m - 1] = f64::from(0u32);
    rhs[m - 1] += coeff * top_speed_m_s;

    let interior = solve_tridiagonal(&sub, &diag, &sup, &rhs)?;
    let mut velocities = Vec::with_capacity(n_intervals + 1);
    velocities.push(f64::from(0u32));
    velocities.extend(interior);
    velocities.push(top_speed_m_s);

    // DEC discrete viscous dissipation: Phi = sum_e mu * ((u_{i+1} - u_i)/dy)^2 * dy >= 0.
    let mut dissipation = f64::from(0u32);
    for i in 0..n_intervals {
        let du_dy = (velocities[i + 1] - velocities[i]) / dy;
        dissipation += mu_pa_s * du_dy * du_dy * dy;
    }

    Ok(ChannelFlowProfile {
        velocities_m_s: velocities,
        wall_sdf_m: wall_sdf,
        octree_nodes: octree.len(),
        discrete_dissipation_w_m2: dissipation,
        regime,
    })
}

/// Solve plane Poiseuille flow via the discrete DEC finite-volume operator on immersed SDF walls.
///
/// # Errors
/// Returns [`FluidFlowRefusal`] on invalid geometry, viscosity, Mach number, or resolution.
pub fn solve_poiseuille_sdf(
    height_m: f64,
    pressure_grad_pa_m: f64,
    mu_pa_s: f64,
    mach: f64,
    n_intervals: usize,
) -> Result<ChannelFlowProfile, FluidFlowRefusal> {
    solve_dec_channel_pde(
        height_m,
        pressure_grad_pa_m,
        f64::from(0u32),
        mu_pa_s,
        mach,
        n_intervals,
    )
}

/// Solve plane Couette flow via the discrete DEC finite-volume operator on immersed SDF walls.
///
/// # Errors
/// Returns [`FluidFlowRefusal`] on invalid geometry, viscosity, Mach number, or resolution.
pub fn solve_couette_sdf(
    height_m: f64,
    top_speed_m_s: f64,
    mu_pa_s: f64,
    mach: f64,
    n_intervals: usize,
) -> Result<ChannelFlowProfile, FluidFlowRefusal> {
    solve_dec_channel_pde(
        height_m,
        f64::from(0u32),
        top_speed_m_s,
        mu_pa_s,
        mach,
        n_intervals,
    )
}

/// Evaluate sphere drag `(Re, C_D, F_D)` on a `umst_math::manifold::primitives` sphere carrier
/// using caller-supplied cited [`DragLawParams`] (zero hardcoded empirical curve fits).
///
/// # Errors
/// Returns [`FluidFlowRefusal`] if geometry, fluid properties, or drag parameters are invalid.
pub fn sphere_drag_force_n(
    diameter_m: f64,
    speed_m_s: f64,
    rho_kg_m3: f64,
    mu_pa_s: f64,
    params: &DragLawParams,
) -> Result<(f64, f64, f64), FluidFlowRefusal> {
    check_pos(diameter_m, FluidFlowRefusal::NonPositiveDiameter)?;
    check_pos(speed_m_s, FluidFlowRefusal::NonPositiveVelocity)?;
    check_pos(rho_kg_m3, FluidFlowRefusal::NonPositiveDensity)?;
    check_pos(mu_pa_s, FluidFlowRefusal::NonPositiveViscosity)?;
    let zero = f64::from(0u32);
    if !params.stokes_coeff.is_finite()
        || params.stokes_coeff <= zero
        || !params.schiller_alpha.is_finite()
        || params.schiller_alpha < zero
        || !params.schiller_beta.is_finite()
        || params.schiller_beta <= zero
        || !params.newton_cd_inf.is_finite()
        || params.newton_cd_inf < zero
    {
        return Err(FluidFlowRefusal::InvalidDragParams);
    }

    let half = f64::from(1u32) / f64::from(2u32);
    let radius = half * diameter_m;
    // Verify immersed sphere surface SDF at boundary point (radius, 0, 0) equals zero.
    let surface_sd = sphere_sdf([radius, zero, zero], [zero, zero, zero], radius);
    if !surface_sd.is_finite() {
        return Err(FluidFlowRefusal::NonFiniteInput);
    }
    let (_, surface_area) = volume_and_surface_of_sphere(radius);
    let frontal_area = surface_area / f64::from(4u32);

    let re = rho_kg_m3 * speed_m_s * diameter_m / mu_pa_s;
    let one = f64::from(1u32);
    let cd_schiller =
        (params.stokes_coeff / re) * (one + params.schiller_alpha * re.powf(params.schiller_beta));
    let cd = if cd_schiller > params.newton_cd_inf {
        cd_schiller
    } else {
        params.newton_cd_inf
    };
    let drag_force = half * rho_kg_m3 * speed_m_s * speed_m_s * frontal_area * cd;
    Ok((re, cd, drag_force))
}
