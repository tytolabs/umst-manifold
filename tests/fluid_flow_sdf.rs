// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `FLUIDS-CFD-ON-SDF-FREP-MULTIRESOLUTION`: discrete DEC tridiagonal PDE solve on
//! `umst_math::manifold` immersed SDF walls and octree carrier verified against closed-form
//! Poiseuille & Couette analytic solutions, incompressible vs compressible Mach regimes,
//! non-negative DEC discrete dissipation, and typed refusals.

use umst_manifold::physics::solvers::fluid_flow::{
    classify_fluid_regime, solve_couette_sdf, solve_poiseuille_sdf, FluidFlowRefusal, FluidRegime,
};

#[test]
fn discrete_dec_poiseuille_and_couette_converge_to_closed_form_with_sdf_and_octree() {
    let h = 0.02_f64;
    let dp_dx = 12.0_f64;
    let mu = 0.001_f64;
    let n = 32_usize;

    let pois = solve_poiseuille_sdf(h, dp_dx, mu, 0.05, n).expect("poiseuille DEC solve");
    assert_eq!(pois.regime, FluidRegime::Incompressible);
    assert!(pois.octree_nodes > 1, "octree carrier must be populated");
    assert_eq!(pois.velocities_m_s.len(), n + 1);
    assert!((pois.velocities_m_s[0]).abs() < 1e-14);
    assert!((pois.velocities_m_s[n]).abs() < 1e-14);
    assert!((pois.wall_sdf_m[0]).abs() < 1e-14);
    assert!((pois.wall_sdf_m[n / 2] + 0.5 * h).abs() < 1e-14);

    // Closed-form Poiseuille centreline u_max = (dp_dx / (8 * mu)) * H^2 vs discrete DEC solve.
    let closed_form_mid = (dp_dx / (8.0 * mu)) * h * h;
    assert!((pois.velocities_m_s[n / 2] - closed_form_mid).abs() < 1e-10);
    assert!(pois.discrete_dissipation_w_m2 > 0.0);

    // Closed-form Couette linear profile & exact dissipation mu * U^2 / H vs discrete DEC solve.
    let u_top = 0.5_f64;
    let couette = solve_couette_sdf(h, u_top, mu, 0.45, n).expect("couette compressible solve");
    assert_eq!(couette.regime, FluidRegime::Compressible);
    assert!((couette.velocities_m_s[n / 2] - 0.5 * u_top).abs() < 1e-12);
    let closed_form_diss = mu * (u_top / h) * (u_top / h) * h;
    assert!((couette.discrete_dissipation_w_m2 - closed_form_diss).abs() < 1e-10);
    assert_eq!(classify_fluid_regime(0.1), Ok(FluidRegime::Incompressible));
    assert_eq!(classify_fluid_regime(0.5), Ok(FluidRegime::Compressible));
}

#[test]
fn non_positive_viscosity_height_mach_or_resolution_is_refused() {
    assert_eq!(
        solve_poiseuille_sdf(0.02, 10.0, 0.0, 0.05, 16),
        Err(FluidFlowRefusal::NonPositiveViscosity)
    );
    assert_eq!(
        solve_poiseuille_sdf(-0.01, 10.0, 0.001, 0.05, 16),
        Err(FluidFlowRefusal::NonPositiveChannelHeight)
    );
    assert_eq!(
        solve_couette_sdf(0.02, 1.0, 0.001, 0.05, 1),
        Err(FluidFlowRefusal::ZeroResolution)
    );
    assert_eq!(
        classify_fluid_regime(-0.1),
        Err(FluidFlowRefusal::NonFiniteInput)
    );
}
