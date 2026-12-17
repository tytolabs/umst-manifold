// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `FLUIDS-CFD-ON-SDF-FREP-MULTIRESOLUTION`: sphere drag evaluated with cited
//! Schiller-Naumann (1933) `DragLawParams` against committed Roos & Willmarth (1971) /
//! Schlichting (1979) observations in `tests/fixtures/sphere_drag_observations.tsv`.

use umst_manifold::physics::solvers::fluid_flow::{
    sphere_drag_force_n, DragLawParams, FluidFlowRefusal,
};

#[test]
fn sphere_drag_matches_published_observations_with_cited_schiller_naumann_params() {
    let fixture = include_str!("fixtures/sphere_drag_observations.tsv");
    let rho = 1.225_f64;
    let mu = 1.81e-5_f64;
    let d = 0.05_f64;
    // Schiller & Naumann (1933) Z. Ver. Dtsch. Ing. 77:318 + Newton subcritical floor 0.44.
    let params = DragLawParams {
        stokes_coeff: 24.0,
        schiller_alpha: 0.15,
        schiller_beta: 0.687,
        newton_cd_inf: 0.44,
    };

    let mut checked = 0_usize;
    for line in fixture.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("reynolds\t") {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('\t').collect();
        assert_eq!(cols.len(), 4);
        let re_target: f64 = cols[0].parse().expect("parse re");
        let cd_obs: f64 = cols[1].parse().expect("parse cd");
        let rel_tol: f64 = cols[2].parse().expect("parse tol");

        let speed = re_target * mu / (rho * d);
        let (re, cd, force) =
            sphere_drag_force_n(d, speed, rho, mu, &params).expect("sphere drag");
        assert!((re - re_target).abs() / re_target < 1e-12);
        let rel_err = (cd - cd_obs).abs() / cd_obs;
        assert!(
            rel_err <= rel_tol,
            "Re={re_target}: cd={cd:.4} vs obs={cd_obs:.4} (rel_err={rel_err:.4} > tol={rel_tol})"
        );
        assert!(force > 0.0);
        checked += 1;
    }
    assert!(checked >= 6, "expected >= 6 benchmark rows, checked {checked}");

    assert_eq!(
        sphere_drag_force_n(0.0, 1.0, rho, mu, &params),
        Err(FluidFlowRefusal::NonPositiveDiameter)
    );
}
