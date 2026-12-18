// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! CLI entry point for classical fourth-order Runge-Kutta (`RK4`) ODE integration
//! (`HARVEST-NUMERICS-RK4-OLS`).
//!
//! Usage: `rk4_step_cli --y0 <VAL> --rate <K> --dt <DT> --steps <N>`

use std::process::ExitCode;

use umst_manifold::ai::forecast::conformal::{
    AdaptiveConformalState, AdaptiveStepOutcome, ConformalInterval, ConformalRefusal,
    SplitConformalCalibrator,
};
use umst_manifold::solve::rk4_step::{
    rk4_integrate, rk4_step, Rk4Integration, Rk4Refusal, Rk4State,
};

fn parse_args() -> Result<(f64, f64, f64, usize), String> {
    let mut args = std::env::args().skip(1);
    let mut y0 = None;
    let mut rate = None;
    let mut dt = None;
    let mut steps = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--y0" => {
                y0 = Some(
                    args.next()
                        .ok_or_else(|| "--y0 expects a float".to_owned())?
                        .parse::<f64>()
                        .map_err(|e| format!("invalid --y0: {e}"))?,
                );
            }
            "--rate" => {
                rate = Some(
                    args.next()
                        .ok_or_else(|| "--rate expects a float".to_owned())?
                        .parse::<f64>()
                        .map_err(|e| format!("invalid --rate: {e}"))?,
                );
            }
            "--dt" => {
                dt = Some(
                    args.next()
                        .ok_or_else(|| "--dt expects a float".to_owned())?
                        .parse::<f64>()
                        .map_err(|e| format!("invalid --dt: {e}"))?,
                );
            }
            "--steps" => {
                steps = Some(
                    args.next()
                        .ok_or_else(|| "--steps expects a usize".to_owned())?
                        .parse::<usize>()
                        .map_err(|e| format!("invalid --steps: {e}"))?,
                );
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    match (y0, rate, dt, steps) {
        (Some(y0), Some(rate), Some(dt), Some(steps)) => Ok((y0, rate, dt, steps)),
        _ => Err("usage: rk4_step_cli --y0 <VAL> --rate <K> --dt <DT> --steps <N>".to_owned()),
    }
}

fn run_conformal_smoke(args: &[String]) -> Result<String, String> {
    if args.len() != 4 {
        return Err("usage: rk4_step_cli --conformal-smoke <alpha> <gamma> <forecast> <realized>".to_owned());
    }
    let alpha: f64 = args[0]
        .parse()
        .map_err(|e| format!("invalid alpha: {e}"))?;
    let gamma: f64 = args[1]
        .parse()
        .map_err(|e| format!("invalid gamma: {e}"))?;
    let forecast: f64 = args[2]
        .parse()
        .map_err(|e| format!("invalid forecast: {e}"))?;
    let realized: f64 = args[3]
        .parse()
        .map_err(|e| format!("invalid realized: {e}"))?;
    let cal: Vec<f64> = (1_u8..=10).map(f64::from).collect();
    let split = SplitConformalCalibrator::try_new(&cal, alpha)
        .map_err(|e: ConformalRefusal| e.to_string())?;
    let iv: ConformalInterval = split.predict(forecast).map_err(|e| e.to_string())?;
    let mut aci = AdaptiveConformalState::try_new(alpha, gamma, &cal).map_err(|e| e.to_string())?;
    let step: AdaptiveStepOutcome = aci
        .predict_and_update(forecast, realized)
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "conformal=ok cal={} alpha={:.3} q={:.3} w={:.3} hit={} aci_alpha={:.3} cov={:?}",
        split.calibration_len(),
        split.alpha(),
        split.quantile(),
        iv.width(),
        iv.contains(realized),
        aci.current_alpha(),
        aci.empirical_coverage().map(|c| (c, step.covered))
    ))
}

fn run() -> Result<String, String> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.first().map(String::as_str) == Some("--conformal-smoke") {
        return run_conformal_smoke(&raw_args[1..]);
    }
    let (y0, rate, dt, steps) = parse_args()?;
    let t0 = f64::from(0u8);
    let first_step =
        rk4_step(t0, &[y0], dt, |_t, y| vec![rate * y[0]]).map_err(|e: Rk4Refusal| e.to_string())?;
    let initial_state = Rk4State {
        t: t0 + dt,
        y: first_step,
        last_delta_inf: f64::from(0u8),
        refusal: None,
    };
    let result: Rk4Integration = rk4_integrate(t0, &[y0], dt, steps, |_t, y| vec![rate * y[0]])
        .map_err(|e: Rk4Refusal| e.to_string())?;
    Ok(format!(
        "rk4=ok t_end={:.6} y_end={:.12} y1={:.12} completed={}",
        result.t_end,
        result.y_end[0],
        initial_state.y[0],
        result.certificate.completed()
    ))
}

fn main() -> ExitCode {
    match run() {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("rk4_step_cli refusal: {msg}");
            ExitCode::from(2)
        }
    }
}
