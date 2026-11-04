// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Scalar residual descent via [`umst_math::solve_combinator::unfold`].
//!
//! Replaces `repeat_controlled(max_iters, …)` for scalar / host `Copy` state when the caller
//! supplies an [`UnfoldStop`] (problem tolerance, energy budget, progress window, bits per step)
//! and a step meter (not a compiled iteration cap).

use ordered_float::NotNan;
use umst_math::exact::Measured;
use umst_math::{
    unfold, CombinatorRefuse, ResidualNorm, SolveOutcome, StepEnergyMeter, StrategyRung,
    UnfoldStop, VectorResidual, VectorResidualRefusal,
};

/// Run a scalar fixed-point map until converge / stall / budget via the shared unfold combinator.
pub fn scalar_residual_unfold<M>(
    initial: f64,
    residual: impl Fn(f64) -> Result<f64, CombinatorRefuse>,
    mut step: impl FnMut(f64, StrategyRung) -> Result<f64, CombinatorRefuse>,
    stop: UnfoldStop,
    meter: &M,
) -> Result<SolveOutcome<f64>, CombinatorRefuse>
where
    M: StepEnergyMeter,
{
    // the unfold decides on the scalar only once it is admitted as the max norm of its one-component residual
    // vector, so a signed residual that would meet any tolerance from below is a typed refusal
    let residual_of = |x: &f64| {
        let r = NotNan::new(residual(*x)?).map_err(|_| CombinatorRefuse::NonFiniteQuantity)?;
        let admit = |r: NotNan<f64>| -> Result<NotNan<f64>, VectorResidualRefusal> {
            let vector = VectorResidual::from_measured(&[Measured::new(r.into_inner(), 0.0)])?;
            Ok(vector.beside(r, ResidualNorm::Max)?.scalar())
        };
        admit(r).map_err(CombinatorRefuse::ResidualNotItsNorm)
    };
    unfold(initial, residual_of, |x, rung| step(*x, rung), stop, meter)
}

#[cfg(test)]
mod tests {
    use super::*;
    use umst_math::{
        EnergyBudget, FixedJouleMeter, ProblemProgressWindow, ProblemTolerance, SolveOutcome,
    };

    #[test]
    fn scalar_residual_unfold_heron_sqrt2_without_iter_cap() {
        let tolerance = ProblemTolerance::from_problem(1.0, 1e-12).expect("tol");
        let budget = EnergyBudget::from_joules_at(1.0, 293.15).expect("budget");
        let meter = FixedJouleMeter::from_joules(1e-6).expect("meter");
        let window = ProblemProgressWindow::from_krylov_restart(2).expect("window");
        let stop = UnfoldStop::new(tolerance, budget, window, 1.0).expect("stop");
        let outcome = scalar_residual_unfold(
            1.0,
            |state| Ok((state - std::f64::consts::SQRT_2).abs()),
            |state, _rung| Ok(0.5 * (state + 2.0 / state)),
            stop,
            &meter,
        )
        .expect("unfold");
        let root = match outcome {
            SolveOutcome::Converged { x, .. } => x,
            other => panic!("expected converge, got {other:?}"),
        };
        assert!((root - std::f64::consts::SQRT_2).abs() < 1e-10);
    }

    #[test]
    fn a_signed_residual_is_refused_before_it_meets_the_tolerance() {
        let tolerance = ProblemTolerance::from_problem(1.0, 1e-12).expect("tol");
        let budget = EnergyBudget::from_joules_at(1.0, 293.15).expect("budget");
        let meter = FixedJouleMeter::from_joules(1e-6).expect("meter");
        let window = ProblemProgressWindow::from_krylov_restart(2).expect("window");
        let stop = UnfoldStop::new(tolerance, budget, window, 1.0).expect("stop");
        // x − √2 at x = 1 is negative: as a scalar it would meet the tolerance at once
        let outcome = scalar_residual_unfold(
            1.0,
            |state| Ok(state - std::f64::consts::SQRT_2),
            |state, _rung| Ok(0.5 * (state + 2.0 / state)),
            stop,
            &meter,
        );
        assert!(matches!(
            outcome,
            Err(CombinatorRefuse::ResidualNotItsNorm(
                umst_math::VectorResidualRefusal::ScalarOutsideEnclosure {
                    norm: ResidualNorm::Max,
                    ..
                }
            ))
        ));
    }
}
