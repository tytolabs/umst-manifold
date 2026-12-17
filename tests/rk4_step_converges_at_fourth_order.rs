// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Proof for `HARVEST-NUMERICS-RK4-OLS` (`umst-manifold` side):
//! On `y' = -y` over `[0, 1]`, the RK4 global error against `exp(-1)` falls by a factor in `[14, 18]`
//! when `dt` is halved (fourth-order convergence), driven through the shared
//! `control_flow_iterate_budget` solve combinator.

use umst_manifold::solve::control_flow_iterate_budget::ControlFlowIterateCertificate;
use umst_manifold::solve::rk4_step::{rk4_integrate, Rk4Refusal};

#[test]
fn rk4_step_on_decay_ode_converges_at_fourth_order() {
    let exact = (-1.0_f64).exp();
    let n_coarse = 16usize;
    let n_fine = n_coarse * 2;
    let dt_coarse = 1.0 / (n_coarse as f64);
    let dt_fine = 1.0 / (n_fine as f64);

    let coarse = rk4_integrate(0.0, &[1.0], dt_coarse, n_coarse, |_t, y| vec![-y[0]])
        .expect("coarse RK4 integration");
    let fine = rk4_integrate(0.0, &[1.0], dt_fine, n_fine, |_t, y| vec![-y[0]])
        .expect("fine RK4 integration");

    assert!(matches!(
        coarse.certificate,
        ControlFlowIterateCertificate::BudgetSpent { completed, .. } if completed == n_coarse
    ));
    assert!(matches!(
        fine.certificate,
        ControlFlowIterateCertificate::BudgetSpent { completed, .. } if completed == n_fine
    ));

    let err_coarse = (coarse.y_end[0] - exact).abs();
    let err_fine = (fine.y_end[0] - exact).abs();
    let ratio = err_coarse / err_fine;

    assert!(
        (14.0..=18.0).contains(&ratio),
        "expected fourth-order error ratio in [14, 18], got {ratio} (err_coarse={err_coarse}, err_fine={err_fine})"
    );
}

#[test]
fn rk4_refuses_zero_steps_invalid_dt_and_non_finite_state() {
    assert_eq!(
        rk4_integrate(0.0, &[1.0], 0.1, 0, |_t, y| vec![-y[0]]),
        Err(Rk4Refusal::ZeroSteps)
    );
    assert_eq!(
        rk4_integrate(0.0, &[1.0], -0.1, 4, |_t, y| vec![-y[0]]),
        Err(Rk4Refusal::InvalidStepSize)
    );
    assert_eq!(
        rk4_integrate(0.0, &[f64::NAN], 0.1, 4, |_t, y| vec![-y[0]]),
        Err(Rk4Refusal::InvalidState)
    );
}
