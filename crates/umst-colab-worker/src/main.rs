// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stateless PQ Level-5 ephemeral compute worker binary (`umst-colab-worker`).
//!
//! Zero Python, zero SSH, zero network sockets, zero client/project strings.

#![forbid(unsafe_code)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use umst_colab_worker::{
    execute_encrypted_job_bytes, execute_encrypted_job_files, WorkerJobKind, WorkerJobPayload,
    WorkerResultPayload,
};
use umst_math::pq_job_bundle::{
    pack_job_envelope, verify_and_unpack_result, PqKemKeypair, PqResultEnvelope, PqSignKeypair,
};

fn run_self_test() -> Result<(), String> {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::BlindedDenseLinear,
        dim_n: 2,
        matrix_row_major: vec![
            f64::from(4u8),
            f64::from(1u8),
            f64::from(1u8),
            f64::from(3u8),
        ],
        rhs: vec![f64::from(9u8), f64::from(7u8)],
        state_rows: Vec::new(),
        input_rows: Vec::new(),
        input_dim: 0,
        hidden_dim: 0,
        dt_us: 0,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000_000,
    };
    let payload_bytes = serde_json::to_vec(&payload).map_err(|e| format!("encode: {e}"))?;
    let job_env = pack_job_envelope(
        1,
        "self-test-001",
        &payload_bytes,
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .map_err(|e| format!("pack: {e}"))?;
    let expected_bundle_sha = job_env.bundle_sha256();
    let job_wire = job_env.to_json_bytes().map_err(|e| format!("wire: {e}"))?;

    let res_wire = execute_encrypted_job_bytes(
        &job_wire,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .map_err(|e| format!("exec: {e}"))?;

    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).map_err(|e| format!("res: {e}"))?;
    let unpacked = verify_and_unpack_result(&res_env, &expected_bundle_sha, node0_kem.secret_key())
        .map_err(|e| format!("verify: {e}"))?;
    let res_payload: WorkerResultPayload =
        serde_json::from_slice(&unpacked.plaintext).map_err(|e| format!("decode: {e}"))?;
    println!(
        "WORKER-OK\tdim={}\tresidual_micro={}\tbackend={}",
        res_payload.dim_n, res_payload.residual_inf_micro, res_payload.backend_tag
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--self-test") {
        return match run_self_test() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("worker self-test failed: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let mut in_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut worker_sk_path: Option<PathBuf> = None;
    let mut dispatcher_pk_path: Option<PathBuf> = None;
    let mut node0_pk_path: Option<PathBuf> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--in" if i + 1 < args.len() => {
                in_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--out" if i + 1 < args.len() => {
                out_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--worker-kem-sk" if i + 1 < args.len() => {
                worker_sk_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--dispatcher-sign-pk" if i + 1 < args.len() => {
                dispatcher_pk_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--node0-kem-pk" if i + 1 < args.len() => {
                node0_pk_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::FAILURE;
            }
        }
    }

    let (Some(in_p), Some(out_p), Some(w_sk), Some(d_pk), Some(n0_pk)) = (
        in_path,
        out_path,
        worker_sk_path,
        dispatcher_pk_path,
        node0_pk_path,
    ) else {
        eprintln!(
            "usage: umst-colab-worker --in <job.json> --out <result.json> --worker-kem-sk <sk> --dispatcher-sign-pk <pk> --node0-kem-pk <pk> | --self-test"
        );
        return ExitCode::FAILURE;
    };

    match execute_encrypted_job_files(&in_p, &out_p, &w_sk, &d_pk, &n0_pk) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("worker refused job: {e}");
            ExitCode::FAILURE
        }
    }
}
