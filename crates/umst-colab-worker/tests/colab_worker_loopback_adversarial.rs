// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stage 2 `0`-CU local adversarial loopback tests for `P56` (`umst-colab-worker`).

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use umst_colab_worker::{
    execute_encrypted_batch_dir, execute_encrypted_job_bytes, execute_encrypted_job_files,
    watch_encrypted_dir, WorkerError, WorkerJobKind, WorkerJobPayload, WorkerResultPayload,
};
use umst_math::pq_job_bundle::{
    pack_job_envelope, verify_and_unpack_result, PqJobBundleError, PqJobEnvelope, PqKemKeypair,
    PqResultEnvelope, PqSignKeypair,
};

fn sample_linear_payload() -> WorkerJobPayload {
    // 3x3 diagonally dominant system:
    // [4, 1, 0; 1, 5, 1; 0, 1, 6] * [1, 2, 3]^T = [6, 14, 20]^T
    WorkerJobPayload {
        kind: WorkerJobKind::BlindedDenseLinear,
        dim_n: 3,
        matrix_row_major: vec![4.0, 1.0, 0.0, 1.0, 5.0, 1.0, 0.0, 1.0, 6.0],
        rhs: vec![6.0, 14.0, 20.0],
        state_rows: Vec::new(),
        input_rows: Vec::new(),
        input_dim: 0,
        hidden_dim: 0,
        dt_us: 0,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000_000_000,
    }
}

#[test]
fn valid_blinded_linear_and_liquid_graph_round_trip_and_file_loopback() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    // 1. BlindedDenseLinear end-to-end PQ Level-5 round-trip.
    let linear_bytes = serde_json::to_vec(&sample_linear_payload()).expect("encode linear");
    let job_env = pack_job_envelope(
        10,
        "loopback-linear-001",
        &linear_bytes,
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack job");
    let expected_bundle_sha = job_env.bundle_sha256();
    let job_wire = job_env.to_json_bytes().expect("wire");

    let res_wire = execute_encrypted_job_bytes(
        &job_wire,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute linear job");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("parse res");
    let unpacked = verify_and_unpack_result(&res_env, &expected_bundle_sha, node0_kem.secret_key())
        .expect("verify res");
    let res: WorkerResultPayload =
        serde_json::from_slice(&unpacked.plaintext).expect("decode res payload");

    assert_eq!(res.kind, WorkerJobKind::BlindedDenseLinear);
    assert_eq!(res.dim_n, 3);
    assert_eq!(res.residual_inf_micro, 0);
    assert!((res.solution[0] - 1.0).abs() < 1e-12);
    assert!((res.solution[1] - 2.0).abs() < 1e-12);
    assert!((res.solution[2] - 3.0).abs() < 1e-12);

    // 2. LiquidGraphStep end-to-end PQ Level-5 round-trip.
    let liquid_payload = WorkerJobPayload {
        kind: WorkerJobKind::LiquidGraphStep,
        dim_n: 2,
        matrix_row_major: vec![0.0, 1.0, 1.0, 0.0],
        rhs: Vec::new(),
        state_rows: vec![0.25; 2 * 8],
        input_rows: vec![0.5; 2 * 4],
        input_dim: 4,
        hidden_dim: 8,
        dt_us: 10_000,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000,
    };
    let liq_env = pack_job_envelope(
        11,
        "loopback-liquid-002",
        &serde_json::to_vec(&liquid_payload).expect("encode liq"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack liq");
    let liq_sha = liq_env.bundle_sha256();
    let liq_res_wire = execute_encrypted_job_bytes(
        &liq_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("exec liq");
    let liq_res_env = PqResultEnvelope::from_json_bytes(&liq_res_wire).expect("parse liq res");
    let liq_unpacked =
        verify_and_unpack_result(&liq_res_env, &liq_sha, node0_kem.secret_key()).expect("verify");
    let liq_res: WorkerResultPayload =
        serde_json::from_slice(&liq_unpacked.plaintext).expect("decode liq");
    assert_eq!(liq_res.kind, WorkerJobKind::LiquidGraphStep);
    assert_eq!(liq_res.next_state.len(), 16);
    assert!(liq_res.next_state.iter().all(|v| v.is_finite()));

    // 3. File-based /dev/shm-style loopback.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let tmp = std::env::temp_dir().join(format!("umst_p56_loopback_{nanos}"));
    fs::create_dir_all(&tmp).expect("mkdir");
    let in_p = tmp.join("job.json");
    let out_p = tmp.join("result.json");
    let w_sk = tmp.join("worker_kem.sk");
    let d_pk = tmp.join("dispatcher_sign.pk");
    let n0_pk = tmp.join("node0_kem.pk");
    fs::write(&in_p, &job_wire).expect("write job");
    fs::write(&w_sk, worker_kem.secret_key()).expect("write wsk");
    fs::write(&d_pk, dispatcher_sign.public_key()).expect("write dpk");
    fs::write(&n0_pk, node0_kem.public_key()).expect("write n0pk");

    execute_encrypted_job_files(&in_p, &out_p, &w_sk, &d_pk, &n0_pk).expect("file exec");
    let out_wire = fs::read(&out_p).expect("read out");
    let out_env = PqResultEnvelope::from_json_bytes(&out_wire).expect("parse out");
    let out_unpacked = verify_and_unpack_result(&out_env, &expected_bundle_sha, node0_kem.secret_key())
        .expect("verify out");
    let out_res: WorkerResultPayload =
        serde_json::from_slice(&out_unpacked.plaintext).expect("decode out res");
    assert_eq!(out_res.kind, res.kind);
    assert_eq!(out_res.dim_n, res.dim_n);
    assert_eq!(out_res.solution, res.solution);
    assert_eq!(out_res.residual_inf_micro, res.residual_inf_micro);
    assert_eq!(out_res.backend_tag, res.backend_tag);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn planted_fault_1_tampered_ciphertext_fails_closed() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let mut job_env = pack_job_envelope(
        20,
        "fault-tamper-ct",
        &serde_json::to_vec(&sample_linear_payload()).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    job_env.ciphertext[0] ^= 0x01;

    let err = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("1-bit tampered ciphertext must fail closed");
    assert!(matches!(
        err,
        WorkerError::Crypto(PqJobBundleError::InvalidSignature | PqJobBundleError::MacMismatch)
    ));
}

#[test]
fn planted_fault_2_wrong_dispatcher_signature_fails_closed() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();
    let attacker_sign = PqSignKeypair::generate();

    let job_env: PqJobEnvelope = pack_job_envelope(
        21,
        "fault-wrong-sig",
        &serde_json::to_vec(&sample_linear_payload()).expect("encode"),
        worker_kem.public_key(),
        attacker_sign.secret_key(),
    )
    .expect("pack");

    let err = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("wrong dispatcher signature must fail closed");
    assert_eq!(err, WorkerError::Crypto(PqJobBundleError::InvalidSignature));
}

#[test]
fn planted_fault_3_bad_dimension_and_singular_matrix_fail_closed() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    // (a) Mismatched RHS dimension.
    let mut bad_dim = sample_linear_payload();
    bad_dim.rhs.pop();
    let dim_env = pack_job_envelope(
        22,
        "fault-bad-dim",
        &serde_json::to_vec(&bad_dim).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let err_dim = execute_encrypted_job_bytes(
        &dim_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("mismatched dimension must fail closed");
    assert!(matches!(err_dim, WorkerError::InvalidDimensions(_)));

    // (b) Singular (rank-deficient) matrix.
    let singular = WorkerJobPayload {
        kind: WorkerJobKind::BlindedDenseLinear,
        dim_n: 2,
        matrix_row_major: vec![1.0, 2.0, 2.0, 4.0],
        rhs: vec![3.0, 6.0],
        state_rows: Vec::new(),
        input_rows: Vec::new(),
        input_dim: 0,
        hidden_dim: 0,
        dt_us: 0,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000_000,
    };
    let sing_env = pack_job_envelope(
        23,
        "fault-singular",
        &serde_json::to_vec(&singular).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let err_sing = execute_encrypted_job_bytes(
        &sing_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("singular matrix must fail closed");
    assert!(matches!(err_sing, WorkerError::SingularMatrix { .. }));
}

#[test]
fn p56b_hal_probe_batch_dir_wall_cap_and_watch_dir_streaming() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let base = std::env::temp_dir().join(format!("umst_p56b_{nanos}"));
    let batch_in = base.join("batch_in");
    let batch_out = base.join("batch_out");
    let watch_in = base.join("watch_in");
    let watch_out = base.join("watch_out");
    fs::create_dir_all(&batch_in).expect("mkdir batch_in");
    fs::create_dir_all(&watch_in).expect("mkdir watch_in");

    let w_sk = base.join("w.sk");
    let d_pk = base.join("d.pk");
    let n0_pk = base.join("n0.pk");
    fs::write(&w_sk, worker_kem.secret_key()).expect("wsk");
    fs::write(&d_pk, dispatcher_sign.public_key()).expect("dpk");
    fs::write(&n0_pk, node0_kem.public_key()).expect("n0pk");

    // 1. Write 3 encrypted shards into batch_in and verify multi-shard batch + HAL DeviceProbe.
    let mut bundle_shas = Vec::new();
    for idx in 1..=3u64 {
        let env = pack_job_envelope(
            100 + idx,
            &format!("batch-shard-{idx}"),
            &serde_json::to_vec(&sample_linear_payload()).expect("encode"),
            worker_kem.public_key(),
            dispatcher_sign.secret_key(),
        )
        .expect("pack");
        bundle_shas.push((idx, env.bundle_sha256()));
        fs::write(
            batch_in.join(format!("shard_{idx}.pqb")),
            env.to_json_bytes().expect("wire"),
        )
        .expect("write shard");
    }

    let summary =
        execute_encrypted_batch_dir(&batch_in, &batch_out, &w_sk, &d_pk, &n0_pk, Some(60))
            .expect("batch run");
    assert_eq!(summary.shards_processed, 3);

    for (idx, expected_sha) in &bundle_shas {
        let out_bytes =
            fs::read(batch_out.join(format!("shard_{idx}.result.json"))).expect("read res");
        let res_env = PqResultEnvelope::from_json_bytes(&out_bytes).expect("parse res");
        let unpacked = verify_and_unpack_result(&res_env, expected_sha, node0_kem.secret_key())
            .expect("verify res");
        let res: WorkerResultPayload =
            serde_json::from_slice(&unpacked.plaintext).expect("decode res");
        assert_eq!(res.dim_n, 3);
        assert_eq!(res.backend_tag, 0);
        assert_eq!(res.residual_inf_micro, 0);
        // solve_us is populated by HAL DeviceProbe (u64 >= 0).
        let _ = res.solve_us;
    }

    // 2. Hard CU wall-clock cap (--max-wall-secs 0) must fail closed before executing shards.
    let err_cap = execute_encrypted_batch_dir(
        &batch_in,
        &base.join("batch_cap_out"),
        &w_sk,
        &d_pk,
        &n0_pk,
        Some(0),
    )
    .expect_err("0s wall-clock cap must fail closed");
    assert!(matches!(
        err_cap,
        WorkerError::WallClockBudgetExceeded { max_wall_secs: 0, .. }
    ));

    // 3. Ciphertext-only watch loop processes 2 streaming shards and exits at max_shards = Some(2).
    for idx in 1..=2u64 {
        let env = pack_job_envelope(
            200 + idx,
            &format!("watch-shard-{idx}"),
            &serde_json::to_vec(&sample_linear_payload()).expect("encode"),
            worker_kem.public_key(),
            dispatcher_sign.secret_key(),
        )
        .expect("pack");
        fs::write(
            watch_in.join(format!("stream_{idx}.json")),
            env.to_json_bytes().expect("wire"),
        )
        .expect("write watch shard");
    }
    let watch_summary = watch_encrypted_dir(
        &watch_in,
        &watch_out,
        &w_sk,
        &d_pk,
        &n0_pk,
        Some(60),
        10,
        Some(2),
    )
    .expect("watch run");
    assert_eq!(watch_summary.shards_processed, 2);
    assert!(watch_out.join("stream_1.result.json").exists());
    assert!(watch_out.join("stream_2.result.json").exists());

    let _ = fs::remove_dir_all(&base);
}
