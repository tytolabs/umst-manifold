// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! CLI entry point exercising `umst_math::solve_lax_discretisation` (`UNFOLD-LAX-DISCRETISATION`).
//!
//! Usage: `lax_discretisation_check <h_coarse> <h_fine> <approx_err> <measured_j> <landauer_j> <defect> <tol>`.

use std::process::ExitCode;

use umst_math::solve_combinator::EnergySpendProvenance;
use umst_math::solve_lax_discretisation::{
    check_refinement, compose_lax, discretised_selection_descends, DiscretisationGrade,
    DiscretisationRefusal, EventLedger, LaxDiscretised, RefinementWitness, StampedCellEvent,
    LAX_DISCRETISATION_FORMAL_KEYS,
};

fn parse_f64(arg: Option<String>, name: &str) -> Result<f64, String> {
    let raw = arg.ok_or_else(|| format!("missing argument <{name}>"))?;
    raw.parse::<f64>()
        .map_err(|_| format!("invalid float for <{name}>: {raw}"))
}

fn format_refusal(r: &DiscretisationRefusal) -> String {
    match r {
        DiscretisationRefusal::NonPositiveResolution => "non-positive resolution".to_owned(),
        DiscretisationRefusal::InvalidNonNegativeQuantity => {
            "invalid non-negative quantity".to_owned()
        }
        DiscretisationRefusal::MeasuredBelowLandauerFloor => {
            "measured energy below Landauer floor".to_owned()
        }
        DiscretisationRefusal::DefectExceedsTolerance { defect, tolerance } => {
            format!("defect {defect} exceeds tolerance {tolerance}")
        }
        DiscretisationRefusal::NotARefinement => "fine h must be strictly less than coarse h".to_owned(),
        DiscretisationRefusal::RefinementToleranceExceeded {
            discrepancy,
            tolerance_sum,
        } => format!("refinement discrepancy {discrepancy} exceeds {tolerance_sum}"),
        DiscretisationRefusal::Combinator(c) => format!("combinator refusal: {c:?}"),
    }
}

struct CheckArgs {
    h_coarse: f64,
    h_fine: f64,
    approx_err: f64,
    measured_j: f64,
    landauer_j: f64,
    defect: f64,
    tol: f64,
}

fn run_check(
    args: &CheckArgs,
) -> Result<(RefinementWitness, DiscretisationGrade, bool), DiscretisationRefusal> {
    let grade = DiscretisationGrade::new(
        args.approx_err,
        args.measured_j,
        args.landauer_j,
        1.0,
        EnergySpendProvenance::Measured,
    )?;
    let coarse = LaxDiscretised::new(args.h_coarse, 1.0_f64, grade)?;
    let fine = LaxDiscretised::new(args.h_fine, 1.0_f64, grade)?;
    let composed = compose_lax(&coarse, &fine, |a, b| a + b, args.defect, args.tol)?;
    let witness = check_refinement(&coarse, &fine)?;

    let mut ledger = EventLedger::new();
    ledger.record(StampedCellEvent {
        cell_id: 1,
        time_level: 0,
        grade: coarse.grade,
    });
    ledger.record(StampedCellEvent {
        cell_id: 2,
        time_level: 1,
        grade: fine.grade,
    });
    let total = ledger.total_grade()?;
    let f_src = composed.grade.spend.joules.hi() + composed.grade.approx_error.hi() + 1.0;
    let descends = discretised_selection_descends(f_src, 0.0, &composed.grade);
    Ok((witness, total, descends))
}

fn parse_args() -> Result<CheckArgs, String> {
    let mut args = std::env::args().skip(1);
    Ok(CheckArgs {
        h_coarse: parse_f64(args.next(), "h_coarse")?,
        h_fine: parse_f64(args.next(), "h_fine")?,
        approx_err: parse_f64(args.next(), "approx_err")?,
        measured_j: parse_f64(args.next(), "measured_j")?,
        landauer_j: parse_f64(args.next(), "landauer_j")?,
        defect: parse_f64(args.next(), "defect")?,
        tol: parse_f64(args.next(), "tol")?,
    })
}

fn main() -> ExitCode {
    let check_args = match parse_args() {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("usage: lax_discretisation_check <h_coarse> <h_fine> <approx_err> <measured_j> <landauer_j> <defect> <tol>");
            eprintln!("error: {msg}");
            return ExitCode::from(2);
        }
    };
    match run_check(&check_args) {
        Ok((witness, total, descends)) => {
            println!(
                "ok coarse_h={} fine_h={} discrepancy={} tol_sum={} total_defect_hi={} descends={} formal_keys={}",
                witness.coarse_h,
                witness.fine_h,
                witness.discrepancy,
                witness.tolerance_sum,
                total.composition_defect.hi(),
                descends,
                LAX_DISCRETISATION_FORMAL_KEYS.len()
            );
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            eprintln!("lax_discretisation_check refused: {}", format_refusal(&refusal));
            ExitCode::from(1)
        }
    }
}
