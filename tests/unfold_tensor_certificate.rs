// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-TENSOR-STATE-CERTIFICATE: a Jacobi solve on Burn tensors converges under `unfold`, its iterate is
//! lifted to ℚ and the exact residual confirms the tolerance; a float convergence the exact residual contradicts
//! is refused.

use burn::tensor::{ElementConversion, Tensor};
use burn_ndarray::NdArray;
use ordered_float::NotNan;
use umst_manifold::solve::tensor_state_certificate::{
    certificate_at_converged, ExactLinearProblem, TensorCertificateRefusal, TensorSolveState,
};
use umst_math::exact::Rational;
use umst_math::solve_combinator::{
    unfold, CombinatorRefuse, EnergyBudget, FixedJouleMeter, ProblemProgressWindow,
    ProblemTolerance, SolveOutcome, UnfoldStop,
};
use umst_math::solve_vector_residual::ResidualNorm;

type B = NdArray<f32>;

fn r(n: i128) -> Rational {
    Rational::int(n)
}

/// `[[4, 1], [2, 5]] x = [1, 2]`, solved by `x = [1/6, 1/3]`.
fn problem() -> ExactLinearProblem {
    ExactLinearProblem::new(2, vec![r(4), r(1), r(2), r(5)], vec![r(1), r(2)]).expect("problem")
}

fn stop(data_uncertainty: f64) -> UnfoldStop {
    UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, data_uncertainty).expect("tol"),
        EnergyBudget::from_joules_at(1.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(2).expect("window"),
        1.0,
    )
    .expect("stop")
}

fn float_residual(s: &TensorSolveState<B>) -> Result<NotNan<f64>, CombinatorRefuse> {
    let device = Default::default();
    let a = Tensor::<B, 2>::from_floats([[4.0, 1.0], [2.0, 5.0]], &device);
    let b = Tensor::<B, 1>::from_floats([1.0, 2.0], &device);
    let ax = a.matmul(s.tensor().clone().reshape([2, 1])).reshape([2]);
    let max = (b - ax).abs().max().into_scalar().elem::<f64>();
    NotNan::new(max).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
}

fn jacobi(s: &TensorSolveState<B>) -> TensorSolveState<B> {
    let device = Default::default();
    let off = Tensor::<B, 2>::from_floats([[0.0, 1.0], [2.0, 0.0]], &device);
    let d = Tensor::<B, 1>::from_floats([4.0, 5.0], &device);
    let b = Tensor::<B, 1>::from_floats([1.0, 2.0], &device);
    let rx = off.matmul(s.tensor().clone().reshape([2, 1])).reshape([2]);
    TensorSolveState::new((b - rx).div(d))
}

fn start() -> TensorSolveState<B> {
    TensorSolveState::new(Tensor::<B, 1>::from_floats([0.0, 0.0], &Default::default()))
}

#[test]
fn a_converged_tensor_solve_lifts_to_an_exact_certificate() {
    let meter = FixedJouleMeter::from_joules(1e-18).expect("meter");
    let outcome = unfold(
        start(),
        float_residual,
        |s: &_, _| Ok(jacobi(s)),
        stop(1e-5),
        &meter,
    )
    .expect("unfold");
    assert!(matches!(outcome, SolveOutcome::Converged { .. }));
    for norm in [ResidualNorm::Max, ResidualNorm::Euclidean] {
        let cert = certificate_at_converged(&outcome, &problem(), norm).expect("certificate");
        assert!(cert.residual_norm_hi() <= cert.tolerance());
        // The certificate's iterate is the tensor's, exactly: its residual recomputed here agrees.
        let res = problem().residual(cert.x()).expect("residual");
        assert!(res.iter().all(|ri| {
            let a = if ri.is_negative() {
                ri.checked_neg().expect("neg")
            } else {
                *ri
            };
            a <= cert.tolerance()
        }));
    }
}

#[test]
fn a_float_convergence_the_exact_residual_contradicts_is_refused() {
    // A residual that reports zero for every state: the unfold returns Converged at the start, x = 0.
    let meter = FixedJouleMeter::from_joules(1e-18).expect("meter");
    let lying =
        |_: &TensorSolveState<B>| NotNan::new(0.0).map_err(|_| CombinatorRefuse::NonFiniteQuantity);
    let outcome =
        unfold(start(), lying, |s: &_, _| Ok(jacobi(s)), stop(1e-5), &meter).expect("unfold");
    assert!(matches!(outcome, SolveOutcome::Converged { .. }));
    let err = certificate_at_converged(&outcome, &problem(), ResidualNorm::Max);
    assert!(
        matches!(err, Err(TensorCertificateRefusal::ExactResidualAboveTolerance { residual, .. }) if residual == r(2)),
        "{err:?}"
    );
}

#[test]
fn an_outcome_that_did_not_converge_has_no_certificate() {
    // A budget that pays for one step at most cannot reach the tolerance.
    let tight = UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, 1e-5).expect("tol"),
        EnergyBudget::from_joules_at(1e-18, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(2).expect("window"),
        1.0,
    )
    .expect("stop");
    let meter = FixedJouleMeter::from_joules(1e-18).expect("meter");
    let outcome = unfold(
        start(),
        float_residual,
        |s: &_, _| Ok(jacobi(s)),
        tight,
        &meter,
    )
    .expect("unfold");
    assert!(matches!(outcome, SolveOutcome::BudgetSpent { .. }));
    assert_eq!(
        certificate_at_converged(&outcome, &problem(), ResidualNorm::Max),
        Err(TensorCertificateRefusal::NotConverged)
    );
    assert!(matches!(
        ExactLinearProblem::new(2, vec![r(1)], vec![r(1), r(1)]),
        Err(TensorCertificateRefusal::ShapeMismatch { order: 2, found: 1 })
    ));
}
