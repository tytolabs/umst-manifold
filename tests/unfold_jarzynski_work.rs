// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Jarzynski estimate from nested-unfold work ledgers (JARZYNSKI-ESTIMATE-FROM-NESTED-UNFOLD-WORK).

use umst_manifold::solve::jarzynski_work::{
    collect_nested_work_ledger, estimate_from_nested_quench, jarzynski_from_ledger,
};
use umst_math::jarzynski::TwoLevelQuench;
use umst_math::solve_combinator::{
    EnergyBudget, FixedJouleMeter, ProblemProgressWindow, ProblemTolerance, UnfoldStop,
};

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

const STEP_J: f64 = 1.0 / (1u64 << 60) as f64;

fn meter() -> FixedJouleMeter {
    FixedJouleMeter::from_joules(STEP_J).expect("meter")
}

fn quench_unfold_stop() -> UnfoldStop {
    UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, 1e-15).expect("tolerance"),
        EnergyBudget::from_joules_at(STEP_J * 64.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(1).expect("window"),
        1.0,
    )
    .expect("stop")
}

fn quench() -> TwoLevelQuench {
    TwoLevelQuench {
        eps0: 0.5,
        eps1: 1.5,
    }
}

#[test]
fn nested_trajectories_feed_jarzynski_and_cover_exact_delta_f() {
    let q = quench();
    let mut rng = SplitMix64(0xDEC0_DE);
    let report = estimate_from_nested_quench(
        q,
        128,
        || rng.next_unit(),
        &meter(),
        quench_unfold_stop(),
        (0.0, q.upper_work()),
        0.05,
    )
    .expect("report");
    assert_eq!(report.estimate.samples, 128);
    assert!(report.estimate.delta_f <= report.estimate.mean_work + 1e-12);
    assert!(
        report.interval.lower <= q.delta_f() && q.delta_f() <= report.interval.upper,
        "ΔF={} not in [{}, {}]",
        q.delta_f(),
        report.interval.lower,
        report.interval.upper
    );
}

#[test]
fn work_ledger_records_quench_works() {
    let q = quench();
    let mut rng = SplitMix64(0xA11CE);
    let ledger = collect_nested_work_ledger(q, 32, || rng.next_unit(), &meter(), quench_unfold_stop())
        .expect("ledger");
    assert_eq!(ledger.trajectory_count, 32);
    for w in &ledger.works {
        assert!(*w == 0.0 || (*w - q.upper_work()).abs() < 1e-12);
    }
    let report = jarzynski_from_ledger(&ledger, q, (0.0, q.upper_work()), 0.05).expect("report");
    assert!(report.estimate.delta_f <= report.estimate.mean_work);
}
