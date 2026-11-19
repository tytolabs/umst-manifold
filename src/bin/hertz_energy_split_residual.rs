// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER: the thin edge of `umst_manifold::physics::hertz_energy_split_residual`.
//!
//! Usage: `hertz_energy_split_residual [--dt S] [--v-in V] [--mass M] [--tol N/D]`; the commit it ran at is read
//! from the environment variable `UMST_METER_COMMIT` (stated by the operator who built it); an unset or empty
//! variable is the typed refusal `CommitUnstated` (exit 2, no reading), never a default identity. A refusal prints
//! `meter=PB-B10-ENERGY-SPLIT-RESIDUAL refusal=... exit=2` and exits 2. The arithmetic, the fixture and the decision
//! live in the library module; this file reads the argument vector and the environment and prints the line.

use std::process::ExitCode;

use umst_manifold::physics::hertz_energy_split_residual::{
    parse_args, read_fixture, reading, SplitResidualRefusal, FIXTURE_PATH,
};

fn run() -> Result<(), SplitResidualRefusal> {
    let fixture = read_fixture(FIXTURE_PATH)?;
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let a = parse_args(&fixture, &argv)?;
    let commit = match std::env::var("UMST_METER_COMMIT") {
        Ok(c) if !c.trim().is_empty() => c,
        _ => return Err(SplitResidualRefusal::CommitUnstated),
    };
    println!("{}", reading(&a, &commit)?);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(refusal) => {
            println!("meter=PB-B10-ENERGY-SPLIT-RESIDUAL refusal={refusal:?} exit=2");
            ExitCode::from(2)
        }
    }
}
