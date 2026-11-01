// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nested-unfold trajectories feed the umst-math Jarzynski estimator (cell JARZYNSKI-ESTIMATE-FROM-NESTED-UNFOLD-WORK).

use ordered_float::NotNan;
use umst_math::jarzynski::{
    estimate, hoeffding_interval, FreeEnergyInterval, JarzynskiEstimate, JarzynskiRefusal,
    TwoLevelQuench,
};
use umst_math::solve_combinator::{CombinatorRefuse, StrategyRung, UnfoldStop};
use umst_math::solve_kleisli::{nested_unfold, Nested, NestedRefuse};

/// Reduced works collected from converged nested-unfold trajectories of a two-level quench.
#[derive(Clone, Debug, PartialEq)]
pub struct NestedWorkLedger {
    /// One reduced work `w = βW` per trajectory.
    pub works: Vec<f64>,
    /// Kleisli spend ledger entry count (one per trajectory).
    pub trajectory_count: usize,
}

/// Jarzynski report from a work ledger and known quench parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct JarzynskiFromNestedReport {
    /// Finite-sample estimate.
    pub estimate: JarzynskiEstimate,
    /// Hoeffding interval at the stated level.
    pub interval: FreeEnergyInterval,
    /// Exact ΔF from the quench model.
    pub exact_delta_f: f64,
}

/// Refusal of a nested Jarzynski run.
#[derive(Clone, Debug, PartialEq)]
pub enum NestedJarzynskiRefusal {
    /// A trajectory did not converge under `nested_unfold`.
    Trajectory(NestedRefuse),
    /// The Jarzynski layer refused the works.
    Estimator(JarzynskiRefusal),
}

impl From<JarzynskiRefusal> for NestedJarzynskiRefusal {
    fn from(r: JarzynskiRefusal) -> Self {
        Self::Estimator(r)
    }
}

fn quench_trajectory<M: umst_math::solve_combinator::StepEnergyMeter>(
    work: f64,
    meter: &M,
    stop: UnfoldStop,
) -> Nested<f64> {
    nested_unfold(
        work,
        |x: &f64| {
            NotNan::new((*x - work).abs()).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
        },
        |x: &f64, _rung: StrategyRung| Ok(*x),
        stop,
        meter,
    )
}

/// Draw `n` trajectories; each posts one ledger entry and appends its reduced work.
pub fn collect_nested_work_ledger<M: umst_math::solve_combinator::StepEnergyMeter>(
    quench: TwoLevelQuench,
    n: usize,
    mut sample_u: impl FnMut() -> f64,
    meter: &M,
    stop: UnfoldStop,
) -> Result<NestedWorkLedger, NestedJarzynskiRefusal> {
    let mut works = Vec::with_capacity(n);
    for _ in 0..n {
        let w = quench.sample_work(sample_u());
        let state = quench_trajectory(w, meter, stop);
        let converged = state.map_err(NestedJarzynskiRefusal::Trajectory)?;
        works.push(*converged.value());
    }
    Ok(NestedWorkLedger {
        works,
        trajectory_count: n,
    })
}

/// Estimate ΔF and a confidence interval from a nested work ledger.
pub fn jarzynski_from_ledger(
    ledger: &NestedWorkLedger,
    quench: TwoLevelQuench,
    support: (f64, f64),
    delta: f64,
) -> Result<JarzynskiFromNestedReport, NestedJarzynskiRefusal> {
    let estimate = estimate(&ledger.works)?;
    let interval = hoeffding_interval(&ledger.works, support, delta)?;
    Ok(JarzynskiFromNestedReport {
        estimate,
        interval,
        exact_delta_f: quench.delta_f(),
    })
}

/// Run trajectories and report Jarzynski statistics in one call.
pub fn estimate_from_nested_quench<M: umst_math::solve_combinator::StepEnergyMeter>(
    quench: TwoLevelQuench,
    n: usize,
    sample_u: impl FnMut() -> f64,
    meter: &M,
    stop: UnfoldStop,
    support: (f64, f64),
    delta: f64,
) -> Result<JarzynskiFromNestedReport, NestedJarzynskiRefusal> {
    let ledger = collect_nested_work_ledger(quench, n, sample_u, meter, stop)?;
    jarzynski_from_ledger(&ledger, quench, support, delta)
}
