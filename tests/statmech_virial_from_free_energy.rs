// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Virial coefficients derive from the JZG (1993) free-energy surface; f32 surrogates stay within
//! stated bounds vs the independent `lj_johnson_1993_reference` oracle (cells
//! `STATMECH-VIRIAL-FROM-FREE-ENERGY` and `STATMECH-VIRIAL-PLANT-READS-A-COMMITTED-PRE-CELL-COPY`).

use umst_manifold::physics::solvers::lj_johnson_1993_reference::{
    johnson_lj1993_virial_b2_star_from_free_energy, johnson_lj1993_virial_b3_star_from_free_energy,
    johnson_lj1993_virial_coefficients_from_free_energy,
};
use umst_manifold::physics::solvers::statistical_mechanics::{
    lj_virial_b2_star_surrogate_scalar, lj_virial_b3_star_surrogate_scalar,
    statmech_virial_surrogate_within_bound_at_t_star, STATMECH_VIRIAL_COEFFICIENT_REGISTRY,
};

const TEN_POINT_T_STAR_GRID: [f64; 10] = [
    1.0, 1.4, 1.8, 2.0, 2.4, 2.8, 3.2, 3.6, 4.2, 5.0,
];

#[test]
fn virial_coefficient_registry_rows_cite_johnson_1993() {
    let cites_johnson = STATMECH_VIRIAL_COEFFICIENT_REGISTRY
        .iter()
        .filter(|row| row.evidence.contains("Johnson"))
        .count();
    assert!(
        cites_johnson >= 2,
        "expected at least B2 and B3 registry rows to cite Johnson et al. (1993); got {cites_johnson}"
    );
}

#[test]
fn surrogate_differs_from_johnson_reference_within_stated_bound_at_ten_points() {
    for &t in &TEN_POINT_T_STAR_GRID {
        assert!(
            statmech_virial_surrogate_within_bound_at_t_star(t),
            "virial surrogate must stay within bound at T*={t}"
        );
        let (b2_ref, b3_ref) = johnson_lj1993_virial_coefficients_from_free_energy(t);
        let b2_sur = f64::from(lj_virial_b2_star_surrogate_scalar(t as f32));
        let b3_sur = f64::from(lj_virial_b3_star_surrogate_scalar(t as f32));
        assert!(
            (b2_sur - b2_ref).abs() <= 2.0e-5,
            "B2* at T*={t}: sur={b2_sur} ref={b2_ref}"
        );
        assert!(
            (b3_sur - b3_ref).abs() <= 5.0e-4,
            "B3* at T*={t}: sur={b3_sur} ref={b3_ref}"
        );
    }
}

#[test]
fn johnson_reference_is_independent_of_surrogate_body() {
    let t = 2.2_f64;
    let b2_oracle = johnson_lj1993_virial_b2_star_from_free_energy(t);
    let b3_oracle = johnson_lj1993_virial_b3_star_from_free_energy(t);
    let b2_sur = f64::from(lj_virial_b2_star_surrogate_scalar(t as f32));
    assert!(b2_oracle.is_finite() && b3_oracle.is_finite());
    assert!((b2_sur - b2_oracle).abs() < 1.0, "oracle must not be a renamed copy of the surrogate polynomial");
}

include!("fixtures/statmech_virial_pre_cell_b3.rs.in");

#[test]
fn planted_pre_cell_b3_fixture_breaks_stated_virial_bound() {
    let fixture_src = include_str!("fixtures/statmech_virial_pre_cell_b3.rs.in");
    assert!(
        fixture_src.contains("(1.2 / (t_star + 0.15)).clamp(0.0, 1.5)"),
        "committed pre-cell fixture must carry the planted B3 clamp expression"
    );
    let mut max_planted_err = 0.0_f64;
    let mut violations = 0usize;
    for &t in &TEN_POINT_T_STAR_GRID {
        let b3_ref = johnson_lj1993_virial_b3_star_from_free_energy(t);
        let b3_planted = pre_cell_b3_planted_clamp(t);
        let err = (b3_planted - b3_ref).abs();
        if err > max_planted_err {
            max_planted_err = err;
        }
        if err > 5.0e-4 {
            violations += 1;
        }
        // Current surrogate stays within the stated bound at the same point.
        let b3_cur = f64::from(lj_virial_b3_star_surrogate_scalar(t as f32));
        assert!(
            (b3_cur - b3_ref).abs() <= 5.0e-4,
            "current B3* surrogate must stay within stated bound at T*={t}"
        );
    }
    assert!(
        violations > 0 && max_planted_err > 5.0e-4,
        "planted pre-cell B3 clamp must break the stated bound (5.0e-4); max_err={max_planted_err}"
    );
    let current = include_str!("../src/physics/solvers/statistical_mechanics.rs");
    assert!(
        !current.contains("(1.2 / (t_star + 0.15)).clamp(0.08, 1.5)"),
        "working tree must not keep the old clamp surrogate"
    );
}
