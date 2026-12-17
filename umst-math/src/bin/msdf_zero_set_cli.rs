// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Caller-driven CLI verifying Law F1 zero-set level bounds on a geometric multi-channel SDF
//! (`FORMAL-SDF-EXPORT-ZERO-SET-BOUND-AND-FORGETFUL-FUNCTOR`).

use std::process::ExitCode;

use umst_math::exact::Rational;
use umst_math::manifold::multichannel::{
    GeometricMultiChannelSdf, MaterialChannelId, MultiChannelF1Refusal, MultiChannelGmWitness,
};

fn parse_rat(num: &str, den: &str, label: &str) -> Result<Rational, String> {
    let n: i128 = num
        .parse()
        .map_err(|e| format!("invalid {label} num `{num}`: {e}"))?;
    let d: i128 = den
        .parse()
        .map_err(|e| format!("invalid {label} den `{den}`: {e}"))?;
    Rational::new(n, d).map_err(|e| format!("{label}: {e:?}"))
}

fn parse_f64(arg: &str, label: &str) -> Result<f64, String> {
    arg.parse::<f64>()
        .map_err(|e| format!("invalid {label} `{arg}`: {e}"))
}

fn run(args: &[String]) -> Result<(), String> {
    if args.len() != 9 {
        return Err(
            "usage: msdf_zero_set_cli <witnessed|unwitnessed> <m_n> <m_d> <delta_n> <delta_d> <eps_n> <eps_d> <d1> <d2>"
                .to_owned(),
        );
    }
    let m = parse_rat(&args[1], &args[2], "m")?;
    let delta = parse_rat(&args[3], &args[4], "delta")?;
    let eps = parse_rat(&args[5], &args[6], "eps")?;
    let d1 = parse_f64(&args[7], "d1")?;
    let d2 = parse_f64(&args[8], "d2")?;

    let witness = if args[0] == "witnessed" {
        Some(MultiChannelGmWitness { m, delta })
    } else {
        None
    };
    let channels = [(MaterialChannelId(1), d1), (MaterialChannelId(2), d2)];
    let (sample, bound) = GeometricMultiChannelSdf::new(&channels)
        .verify_zero_set_level_bound(witness, eps)
        .map_err(|e: MultiChannelF1Refusal| e.to_string())?;
    println!(
        "active={} min_dist={} bound={bound:?}",
        sample.active_material.0, sample.min_distance
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::from(2)
        }
    }
}
