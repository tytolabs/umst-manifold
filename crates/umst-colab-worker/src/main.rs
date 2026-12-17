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
    execute_encrypted_batch_dir_checkpointed, execute_encrypted_job_bytes,
    execute_encrypted_job_files, watch_encrypted_dir, BatchCheckpointConfig, WorkerJobKind,
    WorkerJobPayload, WorkerResultPayload,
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
        epochs: Some(1),
        lr_q20: 0,
        trajectory_quads: Vec::new(),
        metric_weights_q20: None,
        initial_metrics_q20: None,
        metric_trajectory_deltas_q20: None,
        scalarization_mode: None,
        tournament_spec: None,
        batch_size_b: None,
        unroll_steps_k: None,
        target_rows: Vec::new(),
        design_pareto_spec: None,
        train_epochs: None,
        learning_rate_micro: None,
        eikonal_weight_micro: None,
        tesdf_modal_spec: None,
        shell_impact_spec: None,
        coupled_form_spec: None,
        voxel_topology_spec: None,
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
        "WORKER-OK\tdim={}\tresidual_micro={}\tsolve_us={}\tbackend={}",
        res_payload.dim_n,
        res_payload.residual_inf_micro,
        res_payload.solve_us,
        res_payload.backend_tag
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
    let mut batch_in: Option<PathBuf> = None;
    let mut batch_out: Option<PathBuf> = None;
    let mut out_tar: Option<PathBuf> = None;
    let mut watch_in: Option<PathBuf> = None;
    let mut watch_out: Option<PathBuf> = None;
    let mut worker_sk_path: Option<PathBuf> = None;
    let mut dispatcher_pk_path: Option<PathBuf> = None;
    let mut node0_pk_path: Option<PathBuf> = None;
    let mut max_wall_secs: Option<u64> = None;
    let mut poll_ms: u64 = 100;
    let mut max_shards: Option<usize> = None;
    let mut checkpoint_every: usize = 4;
    let mut resume = true;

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
            "--batch-in" if i + 1 < args.len() => {
                batch_in = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--batch-out" if i + 1 < args.len() => {
                batch_out = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--out-tar" if i + 1 < args.len() => {
                out_tar = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--watch-in-dir" if i + 1 < args.len() => {
                watch_in = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--watch-out-dir" if i + 1 < args.len() => {
                watch_out = Some(PathBuf::from(&args[i + 1]));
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
            "--max-wall-secs" if i + 1 < args.len() => {
                match args[i + 1].parse::<u64>() {
                    Ok(v) => max_wall_secs = Some(v),
                    Err(_) => {
                        eprintln!("invalid --max-wall-secs value");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--poll-ms" if i + 1 < args.len() => {
                match args[i + 1].parse::<u64>() {
                    Ok(v) => poll_ms = v,
                    Err(_) => {
                        eprintln!("invalid --poll-ms value");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--max-shards" if i + 1 < args.len() => {
                match args[i + 1].parse::<usize>() {
                    Ok(v) => max_shards = Some(v),
                    Err(_) => {
                        eprintln!("invalid --max-shards value");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--checkpoint-every" if i + 1 < args.len() => {
                match args[i + 1].parse::<usize>() {
                    Ok(v) => checkpoint_every = v,
                    Err(_) => {
                        eprintln!("invalid --checkpoint-every value");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--resume" => {
                resume = true;
                i += 1;
            }
            other => {
                eprintln!("unknown argument: {other}");
                return ExitCode::FAILURE;
            }
        }
    }

    let (Some(w_sk), Some(d_pk), Some(n0_pk)) = (worker_sk_path, dispatcher_pk_path, node0_pk_path)
    else {
        eprintln!(
            "usage: umst-colab-worker (--in <job> --out <res> | --batch-in <dir> --batch-out <dir> | --watch-in-dir <dir> --watch-out-dir <dir>) --worker-kem-sk <sk> --dispatcher-sign-pk <pk> --node0-kem-pk <pk> [--max-wall-secs <N>] | --self-test"
        );
        return ExitCode::FAILURE;
    };

    if let (Some(b_in), Some(b_out)) = (batch_in, batch_out) {
        return match execute_encrypted_batch_dir_checkpointed(
            &b_in,
            &b_out,
            &w_sk,
            &d_pk,
            &n0_pk,
            max_wall_secs,
            BatchCheckpointConfig {
                out_tar: out_tar.as_deref(),
                checkpoint_every,
                resume,
            },
        ) {
            Ok(s) => {
                println!(
                    "BATCH-OK\tshards={}\tsolve_us={}\telapsed_ms={}",
                    s.shards_processed, s.total_solve_us, s.elapsed_ms
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("worker batch refused: {e}");
                ExitCode::FAILURE
            }
        };
    }

    if let (Some(w_in), Some(w_out)) = (watch_in, watch_out) {
        return match watch_encrypted_dir(
            &w_in,
            &w_out,
            &w_sk,
            &d_pk,
            &n0_pk,
            max_wall_secs,
            poll_ms,
            max_shards,
        ) {
            Ok(s) => {
                println!(
                    "WATCH-OK\tshards={}\tsolve_us={}\telapsed_ms={}",
                    s.shards_processed, s.total_solve_us, s.elapsed_ms
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("worker watch refused: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let (Some(in_p), Some(out_p)) = (in_path, out_path) else {
        eprintln!("missing --in/--out, --batch-in/--batch-out, or --watch-in-dir/--watch-out-dir");
        return ExitCode::FAILURE;
    };

    if let Some(limit) = max_wall_secs {
        if limit == 0 {
            eprintln!("worker refused job: wall-clock CU budget exceeded (0s >= 0s)");
            return ExitCode::FAILURE;
        }
    }

    match execute_encrypted_job_files(&in_p, &out_p, &w_sk, &d_pk, &n0_pk) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("worker refused job: {e}");
            ExitCode::FAILURE
        }
    }
}
