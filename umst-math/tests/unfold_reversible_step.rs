// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-REVERSIBLE-STEP: the corrected floor rule admits zero erased bits, a reversible step runs to
//! convergence under its own stop, and a step whose inverse loses the state is refused (law L11).

use ordered_float::NotNan;
use umst_math::solve_combinator::{
    CombinatorRefuse, EnergyBudget, FixedJouleMeter, ProblemProgressWindow, ProblemTolerance,
    SolveOutcome, StrategyRung, UnfoldStop,
};
use umst_math::solve_reversible_step::{
    landauer_floor, round_trip, unfold_reversible, ErasedBits, ReversibleOutcome,
    ReversibleRefusal, ReversibleStep, ReversibleStop, StepFuel,
};

fn nn(x: f64) -> NotNan<f64> {
    NotNan::new(x).expect("finite")
}

fn stop(fuel: u64) -> ReversibleStop {
    ReversibleStop::new(
        ProblemTolerance::from_problem(1.0, 1e-9).expect("tol"),
        EnergyBudget::from_joules_at(1.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(1).expect("window"),
        StepFuel::policy(fuel).expect("fuel"),
    )
}

/// Halving on the dyadic floats: exact, so its inverse (doubling) restores the state bit for bit.
struct Halve;

impl ReversibleStep for Halve {
    type State = f64;
    fn forward(&self, s: &f64, _: StrategyRung) -> Result<f64, CombinatorRefuse> {
        Ok(s / 2.0)
    }
    fn inverse(&self, s: &f64, _: StrategyRung) -> Result<f64, CombinatorRefuse> {
        Ok(s * 2.0)
    }
}

/// Rounding to a coarse grid: its "inverse" cannot recover the discarded digits.
struct Truncate;

impl ReversibleStep for Truncate {
    type State = f64;
    fn forward(&self, s: &f64, _: StrategyRung) -> Result<f64, CombinatorRefuse> {
        Ok((s * 0.5 * 8.0).floor() / 8.0)
    }
    fn inverse(&self, s: &f64, _: StrategyRung) -> Result<f64, CombinatorRefuse> {
        Ok(s * 2.0)
    }
}

#[test]
fn the_floor_rule_is_zero_at_zero_bits_and_landauer_above() {
    let t = nn(293.15);
    let zero = landauer_floor(t, ErasedBits::new(0.0).expect("zero")).expect("floor");
    assert_eq!(zero.ucrs_ledger_joules().expect("joules"), nn(0.0));
    // Above zero bits the floor is the Landauer floor of the bits erased.
    let joules = |bits: f64| {
        landauer_floor(t, ErasedBits::new(bits).expect("bits"))
            .expect("floor")
            .ucrs_ledger_joules()
            .expect("joules")
            .into_inner()
    };
    // Bracketed by k_B·T·ln 2 above and the enclosed lower end of ln 2 below (four roundings).
    let kt = umst_math::landauer::K_B * t.into_inner();
    let one = joules(1.0);
    assert!(one > 0.0 && one <= kt * std::f64::consts::LN_2);
    assert!(one >= kt * umst_constants::LOG_TWO_ENCLOSURE_LOWER * (1.0 - 8.0 * f64::EPSILON));
    // The constructor over a sweep either side of zero and off the reals, each input beside the verdict the floor
    // rule states for it: a negative count would credit energy, a non-finite one has no floor.
    let sweep = [
        (f64::NEG_INFINITY, Err(CombinatorRefuse::NonFiniteQuantity)),
        (-2.0, Err(CombinatorRefuse::NonPositiveBits)),
        (-f64::MIN_POSITIVE, Err(CombinatorRefuse::NonPositiveBits)),
        (0.0, Ok(ErasedBits::Zero)),
        (
            f64::MIN_POSITIVE,
            Ok(ErasedBits::Positive(nn(f64::MIN_POSITIVE))),
        ),
        (f64::INFINITY, Err(CombinatorRefuse::NonFiniteQuantity)),
        (f64::NAN, Err(CombinatorRefuse::NonFiniteQuantity)),
    ];
    for (bits, verdict) in sweep {
        assert_eq!(ErasedBits::new(bits), verdict, "bits {bits}");
    }
    // A temperature at or below zero has no floor, whatever the bits.
    for temperature in [0.0, -t.into_inner()] {
        for bits in [ErasedBits::Zero, ErasedBits::new(1.0).expect("bits")] {
            assert_eq!(
                landauer_floor(nn(temperature), bits).map(|_| ()),
                Err(CombinatorRefuse::NonPositiveTemperature)
            );
        }
    }
}

#[test]
fn the_combinator_stop_still_refuses_zero_bits_so_reversible_steps_take_their_own_stop() {
    let err = UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, 1e-9).expect("tol"),
        EnergyBudget::from_joules_at(1.0, 293.15).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(1).expect("window"),
        0.0,
    );
    assert_eq!(err, Err(CombinatorRefuse::NonPositiveBits));
    assert_eq!(
        stop(1)
            .landauer_floor()
            .expect("floor")
            .ucrs_ledger_joules()
            .expect("joules"),
        nn(0.0)
    );
}

#[test]
fn a_reversible_step_converges_with_every_round_trip_exact() {
    for x in [1.0_f64, 3.0, 0.75, 1e6] {
        assert_eq!(
            round_trip(&Halve, &x, StrategyRung::Jacobi).expect("trip"),
            x
        );
    }
    let meter = FixedJouleMeter::from_joules(0.0).expect("meter");
    let out =
        unfold_reversible(1.0_f64, |s: &f64| Ok(nn(*s)), &Halve, stop(64), &meter).expect("unfold");
    match out {
        ReversibleOutcome::Solved(SolveOutcome::Converged { x, certificate }) => {
            assert!(certificate.meets());
            assert_eq!(x, 2.0_f64.powi(-30));
        }
        other => panic!("expected convergence, got {other:?}"),
    }
}

#[test]
fn the_policy_fuel_bounds_a_zero_floor_run() {
    let meter = FixedJouleMeter::from_joules(0.0).expect("meter");
    let out =
        unfold_reversible(1.0_f64, |s: &f64| Ok(nn(*s)), &Halve, stop(5), &meter).expect("unfold");
    assert!(
        matches!(out, ReversibleOutcome::FuelSpent { steps: 5, best, .. } if best == 1.0 / 32.0),
        "{out:?}"
    );
}

#[test]
fn the_budget_still_pays_for_measured_steps() {
    let meter = FixedJouleMeter::from_joules(0.3).expect("meter");
    let out =
        unfold_reversible(1.0_f64, |s: &f64| Ok(nn(*s)), &Halve, stop(64), &meter).expect("unfold");
    assert!(
        matches!(out, ReversibleOutcome::Solved(SolveOutcome::BudgetSpent { best, .. }) if best == 1.0 / 8.0),
        "{out:?}"
    );
}

#[test]
fn a_step_whose_inverse_loses_the_state_is_refused() {
    let meter = FixedJouleMeter::from_joules(0.0).expect("meter");
    let out = unfold_reversible(0.3_f64, |s: &f64| Ok(nn(*s)), &Truncate, stop(8), &meter);
    assert_eq!(
        out,
        Err(ReversibleRefusal::NotReversible {
            step: 0,
            rung: StrategyRung::Jacobi
        })
    );
    assert_eq!(
        StepFuel::policy(0),
        Err(CombinatorRefuse::NonPositiveWindow)
    );
}
