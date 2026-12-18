// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Caller-driven CLI for `carrier_lane_schema` and `crypto::seal`.

use std::process::ExitCode;

use umst_math::carrier_lane_schema::{
    lane_count, migrate_carrier_batch, migrate_carrier_row, read_from_row,
    semantic_schema_revision, validate_v1_layout_invariants, write_into_row, CarrierLaneRefusal,
    SemanticLaneId, SEMANTIC_LANE_V1_COUNT,
};
use umst_math::crypto::seal::{
    generate_pq_keypair, open_envelope, seal_to_recipients, SealRecipient, SealRefusal,
    SealSuiteId, SealedEnvelope,
};

fn run(args: &[String]) -> Result<String, String> {
    match args.first().map(String::as_str) {
        Some("lanes") if args.len() >= 2 => {
            let phys = args[1]
                .parse::<usize>()
                .map_err(|e| format!("bad phys: {e}"))?;
            validate_v1_layout_invariants(phys)
                .map_err(|e: CarrierLaneRefusal| format!("{e:?}"))?;
            let legacy = vec![1.0_f64; phys];
            let mut row = migrate_carrier_row(&legacy).map_err(|e| format!("{e:?}"))?;
            let batch = migrate_carrier_batch(&[legacy]).map_err(|e| format!("{e:?}"))?;
            let vals = [1.0_f64; SEMANTIC_LANE_V1_COUNT];
            write_into_row(&mut row, &vals).map_err(|e| format!("{e:?}"))?;
            let read_back = read_from_row(&row).map_err(|e| format!("{e:?}"))?;
            let first_name = SemanticLaneId::ConceptId.lane_name();
            let round = SemanticLaneId::try_from_carrier_index(
                SemanticLaneId::ConceptId.carrier_index(),
            );
            Ok(format!(
                "rev={} count={} batch={} first={first_name} round={round:?} lane0={}",
                semantic_schema_revision(),
                lane_count(),
                batch.len(),
                read_back[0]
            ))
        }
        Some("seal") if args.len() >= 2 => {
            let (pk, sk) = generate_pq_keypair();
            let env: SealedEnvelope = seal_to_recipients(
                SealSuiteId::MlKem768Blake3Aead,
                &[SealRecipient::PqMlKem768(pk)],
                args[1].as_bytes(),
            )
            .map_err(|e: SealRefusal| format!("{e:?}"))?;
            let opened = open_envelope(&env, &sk).map_err(|e| format!("{e:?}"))?;
            Ok(format!("sealed_len={} opened_len={}", env.ciphertext.len(), opened.len()))
        }
        _ => Err("usage: carrier_lane_and_seal_cli <lanes <phys> | seal <msg>>".to_owned()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("carrier_lane_and_seal_cli refusal: {msg}");
            ExitCode::FAILURE
        }
    }
}
