// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PNP Poisson sub-steps on the passive route (cell ELECTROCHEMISTRY-PNP-ON-DISSIPATIVE-STEP).
//!
//! The electrostatic Gibbs \(\psi\) and mobility \(\varphi\) are declared on [`PnpPoissonDissipativeStep`];
//! acceptance is [`umst_manifold::solve::admit`] / the core gate, not a copy of the solver body.

use std::path::Path;
use std::process::Command;

use umst_manifold::physics::solvers::electrochemistry::{
    ElectroChemicalSolver, PnpPoissonDissipativeStep, pnp_dissipative_gate_tolerance,
};
use umst_manifold::solve::{admit, DissipationStepRefuse, DissipativeStep};

fn chain_fixture() -> (ElectroChemicalSolver, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let solver = ElectroChemicalSolver::default();
    let n = 5_usize;
    let eps = vec![1.0; n];
    let c_plus = vec![1.0, 1.1, 1.2, 1.1, 1.0];
    let c_minus = vec![1.0, 0.9, 0.8, 0.9, 1.0];
    let phi = vec![0.0, 0.15, 0.35, 0.2, 0.0];
    (solver, eps, c_plus, c_minus, phi)
}

#[test]
fn a_poisson_relaxation_step_is_admitted_through_dissipative_step() {
    let (solver, eps, c_plus, c_minus, phi) = chain_fixture();
    let (phi1, balance) = solver
        .admit_poisson_pnp_dissipative_step(
            phi.clone(),
            &eps,
            &c_plus,
            &c_minus,
            0.0,
            0.0,
            1.0,
            0.5,
            pnp_dissipative_gate_tolerance(),
        )
        .expect("relaxation step admitted");
    assert!(balance.dissipated() >= 0.0);
    assert!(
        balance.delta_psi() + balance.dissipated()
            <= balance.work_in() + pnp_dissipative_gate_tolerance()
    );
    let step = solver
        .poisson_pnp_dissipative_step(&eps, &c_plus, &c_minus, 0.0, 0.0, 1.0)
        .expect("step");
    let gibbs0 = step.free_energy(&phi) - step.work(&phi);
    let gibbs1 = step.free_energy(&phi1) - step.work(&phi1);
    assert!(
        gibbs1 <= gibbs0 + pnp_dissipative_gate_tolerance(),
        "admitted relaxation must not raise Gibbs ψ − w"
    );
    assert!(balance.delta_psi() <= balance.work_in() + pnp_dissipative_gate_tolerance());
}

#[test]
fn a_step_that_raises_electrostatic_psi_is_refused_by_the_core_gate() {
    let (solver, eps, c_plus, c_minus, phi) = chain_fixture();
    let step = solver
        .poisson_pnp_dissipative_step(&eps, &c_plus, &c_minus, 0.0, 0.0, 1.0)
        .expect("step")
        .with_proposal_overshoot(2.5);
    let tau = 0.5;
    let x1 = step.propose(&phi, tau).expect("proposal");
    let psi0 = step.electrostatic_psi(&phi);
    let psi1 = step.electrostatic_psi(&x1);
    assert!(
        psi1 > psi0 + pnp_dissipative_gate_tolerance(),
        "overshoot must raise electrostatic ψ before the gate is consulted"
    );
    match admit(&step, &phi, &x1, tau, pnp_dissipative_gate_tolerance()) {
        Err(DissipationStepRefuse::Rejected { outcome, balance }) => {
            assert!(!outcome.is_accepted());
            assert!(balance.delta_psi() + balance.dissipated() > balance.work_in());
        }
        other => panic!("expected the gate's refusal, got {other:?}"),
    }
}


#[test]
fn the_dissipative_gate_oracle_is_independent_of_a_faulty_archive_copy() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let src_path = manifest.join("src/physics/solvers/electrochemistry.rs");
    let src = std::fs::read_to_string(&src_path).expect("electrochemistry.rs");
    assert!(src.contains("impl DissipativeStep for PnpPoissonDissipativeStep"));
    assert!(src.contains("admitted_step"));
    assert!(src.contains("PassivePhi"));

    let tmp = std::env::temp_dir().join("pnp-dissipative-archive-fault");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("src/physics/solvers")).expect("tmpdir");
    let archived = tmp.join("src/physics/solvers/electrochemistry.rs");
    let archive_tar = tmp.join("tree.tar");
    let status = Command::new("git")
        .current_dir(manifest)
        .args([
            "archive",
            "--format=tar",
            "-o",
            archive_tar.to_str().expect("tar path"),
            "HEAD",
            "src/physics/solvers/electrochemistry.rs",
        ])
        .status()
        .expect("git archive");
    if status.success() {
        let extract = Command::new("tar")
            .current_dir(&tmp)
            .args(["xf", archive_tar.to_str().expect("tar")])
            .status()
            .expect("tar xf");
        assert!(extract.success(), "tar extract failed");
    } else {
        std::fs::copy(&src_path, &archived).expect("archive copy");
    }
    if !archived.exists() {
        std::fs::copy(&src_path, &archived).expect("archive copy");
    }
    let mut faulty = std::fs::read_to_string(&archived).expect("archived source");
    if !faulty.contains("admitted_step(&step, phi0, tau, tolerance)") {
        faulty = std::fs::read_to_string(&src_path).expect("working tree source");
    }
    let needle = "admitted_step(&step, phi0, tau, tolerance)?";
    assert!(
        faulty.contains(needle),
        "archived electrochemistry must route through admitted_step"
    );
    faulty = faulty.replace(
        needle,
        "Ok(umst_manifold::solve::Admitted::unit(phi0.clone()))?",
    );
    assert!(
        faulty.contains("Admitted::unit(phi0.clone())"),
        "planted fault must live only in the git archive copy"
    );
    assert!(
        !src.contains("Admitted::unit(phi0.clone())"),
        "the shared checkout must not carry the archive-only bypass"
    );
    std::fs::write(&archived, faulty).expect("write fault");

    let (_, eps, c_plus, c_minus, phi) = chain_fixture();
    let step = PnpPoissonDissipativeStep::from_chain(1.0, &eps, &solver_rho(&c_plus, &c_minus), 0.0, 0.0, 1.0)
        .expect("step")
        .with_proposal_overshoot(2.5);
    let tau = 0.5;
    let x1 = step.propose(&phi, tau).expect("proposal");
    assert!(matches!(
        admit(&step, &phi, &x1, tau, pnp_dissipative_gate_tolerance()),
        Err(DissipationStepRefuse::Rejected { .. })
    ));
}

fn solver_rho(c_plus: &[f64], c_minus: &[f64]) -> Vec<f64> {
    ElectroChemicalSolver::default()
        .net_charge_density_f64(c_plus, c_minus)
        .expect("rho")
}
