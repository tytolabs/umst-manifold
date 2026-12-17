// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Contract CLI for `WIRE-HAD-ORIGIN` (`umst-manifold::runtime::gate::cold_wire`).

use std::env;
use std::process;
use umst_manifold::runtime::gate::admissibility_margin::AdmissibilityMargin;
use umst_manifold::runtime::gate::cold_wire::{
    transition_evidence_to_wire_with_origin, OriginWireTag, SelfClaimHat, SelfClaimParseError,
    SpineEventCost,
};
use umst_manifold::runtime::gate::evidence::{AdmissibilityToken, TransitionEvidence};

fn parse_f64_arg(args: &[String], idx: usize, name: &str) -> Result<f64, String> {
    let raw = args
        .get(idx)
        .ok_or_else(|| format!("missing argument {name}"))?;
    raw.parse::<f64>()
        .map_err(|e| format!("invalid float for {name}: {e}"))
}

fn run() -> Result<i32, String> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 6 {
        return Err(
            "usage: cold_wire_origin_check <registered|unoriginated|absent> <ctx_tag> <margin> <device_j> <body_j>"
                .to_string(),
        );
    }
    let mode = args[1].as_str();
    let tag_str = args[2].as_str();
    let margin = parse_f64_arg(&args, 3, "margin")?;
    let device_j = parse_f64_arg(&args, 4, "device_j")?;
    let body_j = parse_f64_arg(&args, 5, "body_j")?;

    let evidence = TransitionEvidence {
        catalog_id: "umst.gate.cd_transition",
        admissibility: AdmissibilityToken::Admissible,
        margin: AdmissibilityMargin(margin as f32),
        observed_at: None,
    };
    let cost = SpineEventCost::new(device_j, body_j);
    let origin: Option<OriginWireTag> = match mode {
        "registered" => {
            let mut digest = [0_u8; 32];
            for (dst, src) in digest.iter_mut().zip(tag_str.as_bytes().iter()) {
                *dst = *src;
            }
            Some(OriginWireTag::registered(digest))
        }
        "unoriginated" => Some(OriginWireTag::unoriginated()),
        "absent" => None,
        other => return Err(format!("unknown mode `{other}`")),
    };

    let wire = transition_evidence_to_wire_with_origin(evidence, None, Some(cost), None, origin);
    let licensed = wire.is_dispatch_licensed();
    let claim_result: Result<SelfClaimHat, SelfClaimParseError> = wire.parse_self_claim();
    match claim_result {
        Ok(SelfClaimHat {
            had_origin,
            admissible,
            device_j: dj,
            body_j: bj,
        }) => {
            println!(
                "licensed={licensed} had_origin={had_origin} admissible={admissible} device_j={dj} body_j={bj}"
            );
            if licensed {
                Ok(0)
            } else {
                Ok(2)
            }
        }
        Err(err) => {
            eprintln!("refused: {err:?}");
            Ok(2)
        }
    }
}

fn main() {
    match run() {
        Ok(code) => process::exit(code),
        Err(msg) => {
            eprintln!("cold_wire_origin_check: {msg}");
            process::exit(2);
        }
    }
}
