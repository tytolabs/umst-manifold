// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Production CLI probe exercising `umst_manifold::physics::hex_elasticity::mitc_slender_column_verify`
//! (`DIA-C5-MITC`).
//!
//! Usage:
//! `mitc_column_probe <length> <thickness_den> <elements>`

use std::env;
use std::process::ExitCode;

use umst_manifold::physics::hex_elasticity::{
    mitc_slender_column_verify, MitcColumnRefusal, MitcSlenderColumn, MitcSlenderColumnEnvelope,
    Q1_HEX_ELASTICITY_KIRCHHOFF_WIRED,
};
use umst_math::exact::Rational;

fn parse_i128(raw: &str, name: &str) -> Result<i128, String> {
    raw.parse::<i128>()
        .map_err(|e| format!("invalid `{name}` `{raw}`: {e}"))
}

fn parse_usize(raw: &str, name: &str) -> Result<usize, String> {
    raw.parse::<usize>()
        .map_err(|e| format!("invalid `{name}` `{raw}`: {e}"))
}

fn run(args: &[String]) -> Result<String, String> {
    if args.len() != 3 {
        return Err("usage: mitc_column_probe <length> <thickness_den> <elements>".into());
    }
    let length = Rational::int(parse_i128(&args[0], "length")?);
    let thickness = Rational::new(1, parse_i128(&args[1], "thickness_den")?)
        .map_err(|e| format!("{e:?}"))?;
    let elements = parse_usize(&args[2], "elements")?;

    let col = MitcSlenderColumn {
        length,
        width: Rational::int(1),
        thickness,
        young_modulus: Rational::int(1000),
        poisson_ratio: Rational::new(3, 10).map_err(|e| format!("{e:?}"))?,
        tip_load: Rational::int(1),
        elements,
    };
    let bound = Rational::new(1, 100).map_err(|e| format!("{e:?}"))?;
    let env: MitcSlenderColumnEnvelope =
        mitc_slender_column_verify(&col, bound).map_err(|e: MitcColumnRefusal| e.to_string())?;
    Ok(format!(
        "kirchhoff_wired={} stations={} max_rel_err={} bound={}",
        Q1_HEX_ELASTICITY_KIRCHHOFF_WIRED,
        env.stations.len(),
        env.max_pointwise_rel_err,
        env.envelope_bound
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match run(&args) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}
