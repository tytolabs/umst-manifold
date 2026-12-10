// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `IMPACT-CONTACT-AND-MODAL-LOSS-ON-DISSIPATIVE-STEP`.

use umst_cartridge_api::convex_phi::PassivePhi;
use umst_manifold::physics::hertz_contact::{
    integrate_hertz_modal_impact_on_dissipative_step, ContactMode, HertzImpactParams,
};
use umst_manifold::physics::hertz_energy_split_residual::gate_slack_residual_from_step;
use umst_manifold::physics::modal_loss::{modal_dissipation_power_on_dissipative_step, ModalLossRefusal};
use umst_manifold::solve::dissipation_step::{admit, DissipationStepRefuse, DissipativeStep, StepKind};
use umst_math::solve_combinator::{BoundedPackageMeter, CombinatorRefuse, EnergyBudget};

#[test]
fn impact_conserves_split_within_gate_slack_at_every_step() {
    let params = HertzImpactParams {
        mass_kg: 0.026,
        radius_m: 0.037,
        e_star_pa: 3.0e8,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.0,
    };
    let modes = vec![ContactMode {
        modal_mass_kg: 0.05,
        omega_rad_s: 2_000.0,
        eta: 0.04,
        shape_at_contact: 1.0,
    }];
    let dt_s = 5.0e-7;
    let tolerance = 1.0e-3;
    let budget = EnergyBudget::from_joules_at(10.0, 293.15).expect("energy budget");
    let meter = BoundedPackageMeter::from_operator_ceiling_watts(100.0).expect("meter");

    let (outcome, balances, gate_outcome) =
        integrate_hertz_modal_impact_on_dissipative_step(params, &modes, dt_s, tolerance, budget, &meter)
            .expect("dissipative step integration succeeds");

    assert!(!balances.is_empty(), "expected at least one admitted step");
    assert!(outcome.restitution <= 1.0 + 1.0e-6, "restitution must not exceed 1");
    assert!(gate_outcome.is_accepted(), "cumulative core_gate must admit passive impact");

    let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
    let (residual, residual_gate) =
        gate_slack_residual_from_step(&balances, kinetic_in, tolerance, budget).expect("slack residual");
    assert!(residual_gate.is_accepted(), "split residual gate must admit");
    assert!(residual.abs() <= tolerance, "residual {residual} exceeded tolerance {tolerance}");
}

#[test]
fn modal_loss_power_is_non_negative_and_negative_loss_factor_refuses() {
    let budget = EnergyBudget::from_joules_at(10.0, 293.15).expect("energy budget");
    let (power, balance, gate_outcome) =
        modal_dissipation_power_on_dissipative_step(0.04, 1_500.0, 0.01, 1.0e-6, 1.0e-2, budget)
            .expect("positive loss factor admitted");
    assert!(power >= 0.0, "modal dissipation power must be non-negative");
    assert!(balance.dissipated() >= 0.0);
    assert!(gate_outcome.is_accepted());

    let refused = modal_dissipation_power_on_dissipative_step(-0.04, 1_500.0, 0.01, 1.0e-6, 1.0e-2, budget);
    assert_eq!(refused, Err(ModalLossRefusal::NegativeLossFactor { index: 0, value: -0.04 }));
}

struct ReversedModalLossStep {
    omega: f64,
    eta: f64,
    phi: PassivePhi,
}

impl DissipativeStep for ReversedModalLossStep {
    fn free_energy(&self, x: &[f64]) -> f64 {
        0.5 * x[1] * x[1] + 0.5 * self.omega * self.omega * x[0] * x[0]
    }
    fn dissipation(&self) -> &PassivePhi {
        &self.phi
    }
    fn work(&self, x: &[f64]) -> f64 {
        let external_force = 0.0_f64;
        x.first().copied().map_or(0.0, |q| external_force * q)
    }
    fn kind(&self) -> StepKind {
        StepKind::Explicit
    }
    fn propose(&self, x0: &[f64], tau: f64) -> Result<Vec<f64>, CombinatorRefuse> {
        // Planted fault: reversed modal loss sign injects energy (+eta * omega * v)
        let v_next = x0[1] + (self.eta * self.omega * x0[1] - self.omega * self.omega * x0[0]) * tau;
        let q_next = x0[0] + v_next * tau;
        Ok(vec![q_next, v_next])
    }
}

#[test]
fn planted_fault_reversing_modal_loss_sign_creates_energy_and_is_refused() {
    let phi = PassivePhi::quad(2, &[0.1 * 1_000.0, 0.0, 0.0, 0.0]).expect("passive phi");
    let faulty = ReversedModalLossStep {
        omega: 1_000.0,
        eta: 0.1,
        phi,
    };
    let x0 = vec![0.0_f64, 1.0_f64];
    let tau = 1.0e-4;
    let x1 = faulty.propose(&x0, tau).expect("propose succeeds");
    let verdict = admit(&faulty, &x0, &x1, tau, 1.0e-9);
    assert!(
        matches!(verdict, Err(DissipationStepRefuse::Rejected { .. })),
        "energy-creating step must be refused by core_gate, got: {verdict:?}"
    );
}

#[test]
fn modal_step_cli_mode_executes_and_enforces_core_gate() {
    use umst_manifold::physics::hertz_energy_split_residual::{
        parse_args, read_fixture, reading, SplitResidualRefusal, FIXTURE_PATH,
    };

    let fx = read_fixture(FIXTURE_PATH).expect("fixture");
    let argv = vec![
        "--dt".to_owned(),
        "5e-7".to_owned(),
        "--modal-step".to_owned(),
        "0.25,2000.0,0.04,1.0,293.15,100.0".to_owned(),
    ];
    let args = parse_args(&fx, &argv).expect("parse --modal-step");
    let line = reading(&args, "test-commit").expect("modal dissipative step reading");
    assert!(
        line.contains("reading=modal_dissipative_step"),
        "expected modal_dissipative_step line, got: {line}"
    );
    assert!(
        line.contains("gate=Admitted"),
        "expected gate=Admitted, got: {line}"
    );

    let bad_argv = vec!["--modal-step".to_owned(), "0.05,2000.0".to_owned()];
    assert!(matches!(
        parse_args(&fx, &bad_argv),
        Err(SplitResidualRefusal::BadArgument(_))
    ));
}
