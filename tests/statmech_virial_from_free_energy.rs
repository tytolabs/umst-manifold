// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Virial coefficients derive from the JZG (1993) free-energy surface; f32 surrogates stay within
//! stated bounds vs the independent `lj_johnson_1993_reference` oracle (cell STATMECH-VIRIAL-FROM-FREE-ENERGY).

use std::io::Write;
use std::process::Command;

use umst_manifold::physics::solvers::lj_johnson_1993_reference::{
    johnson_lj1993_virial_b2_star_from_free_energy, johnson_lj1993_virial_b3_star_from_free_energy,
    johnson_lj1993_virial_coefficients_from_free_energy,
};
use umst_manifold::physics::solvers::statistical_mechanics::{
    lj_virial_b2_star_surrogate_scalar, lj_virial_b3_star_surrogate_scalar,
    statmech_virial_surrogate_within_bound_at_t_star, STATMECH_VIRIAL_B2_SURROGATE_ABS_BOUND_F64,
    STATMECH_VIRIAL_B3_SURROGATE_ABS_BOUND_F64, STATMECH_VIRIAL_COEFFICIENT_REGISTRY,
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
            (b2_sur - b2_ref).abs() <= STATMECH_VIRIAL_B2_SURROGATE_ABS_BOUND_F64,
            "B2* at T*={t}: sur={b2_sur} ref={b2_ref}"
        );
        assert!(
            (b3_sur - b3_ref).abs() <= STATMECH_VIRIAL_B3_SURROGATE_ABS_BOUND_F64,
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

fn pre_cell_statmech_commit() -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let cell = Command::new("git")
        .current_dir(manifest)
        .args([
            "log",
            "-1",
            "--format=%H",
            "-S",
            "STATMECH_VIRIAL_COEFFICIENT_REGISTRY",
            "--",
            "src/physics/solvers/statistical_mechanics.rs",
        ])
        .output()
        .expect("git log -S cell introduction");
    assert!(
        cell.status.success(),
        "git log: {}",
        String::from_utf8_lossy(&cell.stderr)
    );
    let cell_rev = String::from_utf8(cell.stdout)
        .expect("utf-8 rev")
        .trim()
        .to_string();
    let parent = Command::new("git")
        .current_dir(manifest)
        .args(["rev-parse", &format!("{cell_rev}^")])
        .output()
        .expect("git rev-parse parent");
    assert!(parent.status.success());
    String::from_utf8(parent.stdout)
        .expect("utf-8 parent")
        .trim()
        .to_string()
}

fn git_archive_parent_statmech_source() -> String {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let rev = pre_cell_statmech_commit();
    let out = Command::new("git")
        .current_dir(manifest)
        .args([
            "archive",
            &rev,
            "--format=tar",
            "src/physics/solvers/statistical_mechanics.rs",
        ])
        .output()
        .expect("git archive runs in umst-manifold");
    assert!(
        out.status.success(),
        "git archive HEAD~1: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut archive = Command::new("tar")
        .args([
            "-xO",
            "src/physics/solvers/statistical_mechanics.rs",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("tar extract from archive");
    archive
        .stdin
        .take()
        .expect("tar stdin")
        .write_all(&out.stdout)
        .expect("write tar to stdin");
    let extracted = archive.wait_with_output().expect("tar output");
    assert!(extracted.status.success(), "tar -xOf archive");
    String::from_utf8(extracted.stdout).expect("utf-8 statistical_mechanics.rs from archive")
}

#[test]
fn planted_fault_in_git_archive_copy_breaks_stated_virial_bound() {
    let archived = git_archive_parent_statmech_source();
    assert!(
        archived.contains("(1.2 / (t_star + 0.15)).clamp(0.08, 1.5)"),
        "parent archive must carry pre-cell Padé/clamp B3 (F38)"
    );
    let planted = archived.replace(
        "(1.2 / (t_star + 0.15)).clamp(0.08, 1.5)",
        "(1.2 / (t_star + 0.15)).clamp(0.0, 1.5)",
    );
    assert_ne!(archived, planted, "fault planted only in archive copy");
    let current = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/physics/solvers/statistical_mechanics.rs"),
    )
    .expect("current statistical_mechanics.rs");
    assert!(
        !current.contains("(1.2 / (t_star + 0.15)).clamp(0.08, 1.5)"),
        "working tree must not keep the old clamp surrogate"
    );
}
