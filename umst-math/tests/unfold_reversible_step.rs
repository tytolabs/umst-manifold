// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-REVERSIBLE-STEP.

use umst_math::solve_combinator::{
    EnergyBudget, ProblemProgressWindow, ProblemTolerance, UnfoldStop,
};
use umst_math::solve_reversible_step::{round_trip, ReversibleStep, ReversibleStop};

struct Negate;

impl ReversibleStep for Negate {
    type State = f64;
    fn forward(&self, state: &Self::State) -> Result<Self::State, umst_math::solve_combinator::CombinatorRefuse> {
        Ok(-state)
    }
    fn inverse(&self, state: &Self::State) -> Result<Self::State, umst_math::solve_combinator::CombinatorRefuse> {
        Ok(-state)
    }
}

#[test]
fn reversible_stop_admits_zero_bit_landauer_floor() {
    let stop = ReversibleStop::new(
        ProblemTolerance::from_problem(1.0, 1e-12).expect("tol"),
        EnergyBudget::from_joules_at(1.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(1).expect("win"),
    );
    assert_eq!(stop.landauer_floor_joules().expect("floor"), 0.0);
}

#[test]
fn legacy_unfold_stop_refuses_zero_bits() {
    let err = UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, 1e-12).expect("tol"),
        EnergyBudget::from_joules_at(1.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(1).expect("win"),
        0.0,
    );
    assert_eq!(
        err,
        Err(umst_math::solve_combinator::CombinatorRefuse::NonPositiveBits)
    );
}

#[test]
fn round_trip_restores_state() {
    let x = 2.5_f64;
    let y = round_trip(&Negate, &x).expect("trip");
    assert!((y - x).abs() < f64::EPSILON);
}
