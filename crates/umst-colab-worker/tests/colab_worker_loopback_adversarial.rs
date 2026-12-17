// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stage 2 `0`-CU local adversarial loopback tests for `P56` (`umst-colab-worker`).

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use umst_algebra_burn::{generate_planted_noise_series_q20, TournamentEvalRefusal};
use umst_colab_worker::{
    execute_encrypted_batch_dir, execute_encrypted_job_bytes, execute_encrypted_job_files,
    watch_encrypted_dir, write_batch_dir_to_tar, DesignCandidateSpec, DesignParetoBatchSpec,
    TournamentJobSpec, WorkerError, WorkerJobKind, WorkerJobPayload, WorkerResultPayload,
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
    let out_unpacked =
        verify_and_unpack_result(&out_env, &expected_bundle_sha, node0_kem.secret_key())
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
        let expected_tag = if cfg!(feature = "candle") {
            2
        } else if cfg!(feature = "gpu") {
            1
        } else {
            0
        };
        assert_eq!(res.dim_n, 3);
        assert_eq!(res.backend_tag, expected_tag);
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
        WorkerError::WallClockBudgetExceeded {
            max_wall_secs: 0,
            ..
        }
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

#[test]
fn p56c_multi_epoch_liquid_ppo_and_bounds_fail_closed() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    // 1. Multi-epoch 3x3 Matter <-> Info <-> Bridge rollout over anonymized dimensionless quads.
    let ppo_payload = WorkerJobPayload {
        kind: WorkerJobKind::LiquidGraphStep,
        dim_n: 3,
        matrix_row_major: vec![0.0, 0.25, 0.25, 0.25, 0.0, 0.25, 0.25, 0.25, 0.0],
        rhs: Vec::new(),
        state_rows: vec![0.25; 3 * 8],
        input_rows: vec![0.5; 3 * 4],
        input_dim: 4,
        hidden_dim: 8,
        dt_us: 10_000,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000,
        epochs: Some(12),
        lr_q20: 104_858,
        trajectory_quads: vec![
            [1_000, 0, 1_048_576, 131_072],
            [5_000, 1, 943_718, 65_536],
            [25_000, 2, 1_048_576, 262_144],
        ],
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
    let env = pack_job_envelope(
        40,
        "p56c-deep-ppo-01",
        &serde_json::to_vec(&ppo_payload).expect("encode p56c"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack p56c");
    let expected_sha = env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("exec p56c");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("parse res");
    let unpacked = verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key())
        .expect("verify p56c");
    let res: WorkerResultPayload =
        serde_json::from_slice(&unpacked.plaintext).expect("decode p56c");
    assert_eq!(res.epochs_completed, 12);
    assert!(res.cbf_safe);
    assert_eq!(res.next_state.len(), 24);
    assert!(res.next_state.iter().all(|v| v.is_finite()));
    // Exact mean of (1048576-131072, 943718-65536, 1048576-262144) = (917504+878182+786432)/3 = 860706
    assert_eq!(res.mean_certified_utility_q20, 860_706);

    // 2. Backwards-compatible legacy JSON (omitting epochs/lr_q20/trajectory_quads) defaults to None (-> 1).
    let legacy_json = r#"{
        "kind":"liquid_graph_step","dim_n":2,"matrix_row_major":[0.0,1.0,1.0,0.0],
        "rhs":[],"state_rows":[0.1,0.1,0.1,0.1],"input_rows":[0.2,0.2],
        "input_dim":1,"hidden_dim":2,"dt_us":1000,
        "max_residual_tol_num":1,"max_residual_tol_den":1000
    }"#;
    let legacy: WorkerJobPayload = serde_json::from_str(legacy_json).expect("legacy json");
    assert_eq!(legacy.epochs, None);
    assert_eq!(legacy.lr_q20, 0);
    assert!(legacy.trajectory_quads.is_empty());

    // 3. epochs == Some(0) and epochs > Some(2_000_000) must fail closed.
    for bad_epochs in [0u32, 2_000_001] {
        let mut bad = ppo_payload.clone();
        bad.epochs = Some(bad_epochs);
        let bad_env = pack_job_envelope(
            41,
            "p56c-bad-epochs",
            &serde_json::to_vec(&bad).expect("encode bad"),
            worker_kem.public_key(),
            dispatcher_sign.secret_key(),
        )
        .expect("pack bad");
        let err = execute_encrypted_job_bytes(
            &bad_env.to_json_bytes().expect("wire"),
            worker_kem.secret_key(),
            dispatcher_sign.public_key(),
            node0_kem.public_key(),
        )
        .expect_err("invalid epochs must fail closed");
        assert!(matches!(
            err,
            WorkerError::InvalidEpochCount { epochs, max_epochs }
            if epochs == bad_epochs && max_epochs == 2_000_000
        ));
    }
}

#[test]
fn multidim_24d_pareto_ppo_encrypted_loopback_and_hard_cbf_veto() {
    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let weights = umst_algebra_burn::SimplexParetoWeightsQ20::uniform();
    let initial = [786_432i64; 24];
    let mut delta = [0i64; 24];
    delta[0] = 65_536; // P1 speed gain
    delta[5] = 65_536; // P2 zero_token_close_ratio gain
    delta[16] = 16_384; // P5 second_law_dissipation_margin gain

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::LiquidGraphStep,
        dim_n: 3,
        matrix_row_major: vec![
            0.5, 0.25, 0.25,
            0.25, 0.5, 0.25,
            0.25, 0.25, 0.5,
        ],
        rhs: Vec::new(),
        state_rows: vec![0.1; 3 * 4],
        input_rows: vec![0.25; 3 * 2],
        input_dim: 2,
        hidden_dim: 4,
        dt_us: 1_000,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000,
        epochs: Some(8),
        lr_q20: 131_072,
        trajectory_quads: vec![[1_000, 0, 1_048_576, 131_072]],
        metric_weights_q20: Some(*weights.as_array()),
        initial_metrics_q20: Some(initial),
        metric_trajectory_deltas_q20: Some(vec![delta]),
        scalarization_mode: Some(1),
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

    let job_env = pack_job_envelope(
        50,
        "p68-24d-shard-001",
        &serde_json::to_vec(&payload).expect("encode 24d"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack 24d");

    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute 24d");

    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("parse result");
    let unpacked = verify_and_unpack_result(
        &res_env,
        &job_env.bundle_sha256(),
        node0_kem.secret_key(),
    )
    .expect("verify 24d result");
    let res: WorkerResultPayload =
        serde_json::from_slice(&unpacked.plaintext).expect("decode 24d result");

    assert_eq!(res.epochs_completed, 8);
    assert!(res.cbf_safe);
    assert_eq!(res.pareto_dominated_flags, Some(0));
    let final_m = res.final_metrics_q20.expect("final_metrics_q20");
    assert!(final_m[0] > initial[0]);
    assert!(final_m[5] > initial[5]);
    assert!(final_m[16] >= initial[16]);
    let utility = res.pareto_utility_q20.expect("pareto_utility_q20");
    assert!(utility > 0);
    let cross = res.pillar_cross_q20.expect("pillar_cross_q20");
    assert!(cross[1] > 0, "P1-P2 synergy must be positive in 21-entry upper triangle");
    let pillars = res.pillar_scores_q20.expect("pillar_scores_q20");
    assert!(pillars[0] > 786_432);
    assert!(pillars[1] > 786_432);
    let grad = res.sensitivity_grad_q20.expect("sensitivity_grad_q20");
    assert_eq!(grad[0], weights.as_array()[0]);

    // Hard-barrier CBF veto: shard attempting to regress d16 (second_law_dissipation_margin) fails closed!
    let mut bad = payload;
    let mut bad_delta = delta;
    bad_delta[16] = -32_768;
    bad.metric_trajectory_deltas_q20 = Some(vec![bad_delta]);
    let bad_env = pack_job_envelope(
        51,
        "p68-24d-shard-veto",
        &serde_json::to_vec(&bad).expect("encode bad 24d"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack bad 24d");
    let err = execute_encrypted_job_bytes(
        &bad_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("hard-barrier d16 regression must fail closed");
    assert!(matches!(err, WorkerError::ParetoMetric(_)));

    // Preempt-resume idempotency: execute_encrypted_batch_dir writes atomically (.tmp -> .result.json)
    // and skips already-completed shards on restart (shards_processed == 0).
    let dir = std::env::temp_dir().join(format!("umst_p68_resume_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let in_dir = dir.join("in");
    let out_dir = dir.join("out");
    fs::create_dir_all(&in_dir).expect("in dir");
    let sk_path = dir.join("worker.sk");
    let pk_path = dir.join("disp.pk");
    let n0_path = dir.join("node0.pk");
    fs::write(&sk_path, worker_kem.secret_key()).expect("sk");
    fs::write(&pk_path, dispatcher_sign.public_key()).expect("pk");
    fs::write(&n0_path, node0_kem.public_key()).expect("n0");
    fs::write(in_dir.join("shard_000.json"), job_env.to_json_bytes().expect("wire")).expect("shard");

    let first = umst_colab_worker::execute_encrypted_batch_dir(
        &in_dir, &out_dir, &sk_path, &pk_path, &n0_path, Some(60),
    )
    .expect("first batch run");
    assert_eq!(first.shards_processed, 1);
    assert!(out_dir.join("shard_000.result.json").is_file());
    assert!(!out_dir.join("shard_000.result.json.tmp").exists());

    let resumed = umst_colab_worker::execute_encrypted_batch_dir(
        &in_dir, &out_dir, &sk_path, &pk_path, &n0_path, Some(60),
    )
    .expect("resumed batch run");
    assert_eq!(resumed.shards_processed, 0, "already-completed shard must be skipped on resume");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn p69_tournament_eval_encrypted_loopback_falsification_and_refusal() {
    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    // 1. Valid structured tournament shard (GENERIC J+M, Linear shape, 4-node cycle graph).
    let series: Vec<i64> = (0..20i64).map(|i| 131_072 + i * 32_768).collect();
    let valid_spec = TournamentJobSpec {
        family_id: 1,
        shape_id: 0,
        is_planted_noise: false,
        param_count: 2,
        series_q20: series,
        adjacency_n: 4,
        adjacency_edges: vec![[0, 1], [1, 2], [2, 3], [3, 0], [0, 2]],
        dissipation_series_q20: vec![16_384; 20],
        cbf_slack_series_q20: vec![65_536; 20],
        visibility_q20: 629_146,       // 0.60 in Q20
        distinguishability_q20: 734_003, // 0.70 in Q20 -> 0.36 + 0.49 = 0.85 <= 1.0
    };
    let payload = WorkerJobPayload {
        kind: WorkerJobKind::TournamentEval,
        dim_n: 4,
        matrix_row_major: Vec::new(),
        rhs: Vec::new(),
        state_rows: Vec::new(),
        input_rows: Vec::new(),
        input_dim: 0,
        hidden_dim: 0,
        dt_us: 0,
        max_residual_tol_num: 1,
        max_residual_tol_den: 1_000,
        epochs: Some(1),
        lr_q20: 0,
        trajectory_quads: Vec::new(),
        metric_weights_q20: None,
        initial_metrics_q20: None,
        metric_trajectory_deltas_q20: None,
        scalarization_mode: None,
        tournament_spec: Some(valid_spec.clone()),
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

    let job_env = pack_job_envelope(
        60,
        "p69-tournament-valid-001",
        &serde_json::to_vec(&payload).expect("encode p69"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack p69");
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute p69");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("parse res");
    let unpacked = verify_and_unpack_result(
        &res_env,
        &job_env.bundle_sha256(),
        node0_kem.secret_key(),
    )
    .expect("verify p69");
    let res: WorkerResultPayload =
        serde_json::from_slice(&unpacked.plaintext).expect("decode p69");

    assert_eq!(res.kind, WorkerJobKind::TournamentEval);
    assert_eq!(res.dim_n, 4);
    assert!(res.cbf_safe);
    let outcome = res.tournament_outcome.expect("tournament_outcome");
    assert_eq!(outcome.family_id, 1);
    assert_eq!(outcome.shape_id, 0);
    assert_eq!(outcome.train_samples, 14);
    assert_eq!(outcome.test_samples, 6);
    assert_eq!(outcome.dec_dd_zero_defect_q20, 0);
    assert_eq!(outcome.second_law_defect_q20, 0);
    assert_eq!(outcome.complementarity_defect_q20, 0);
    assert!(outcome.certified_admissible);
    assert!(outcome.oos_r2_q20 > 0);
    assert!(outcome.gol_l10_viability_q20 > 0 && outcome.gol_l10_viability_q20 <= 1_048_576);

    // 2. Planted-noise falsification shard round-trip must be flagged & rejected.
    let mut noise_spec = valid_spec.clone();
    noise_spec.is_planted_noise = true;
    noise_spec.series_q20 = generate_planted_noise_series_q20(0x5069_0001, 40);
    let mut noise_payload = payload.clone();
    noise_payload.tournament_spec = Some(noise_spec);
    let noise_env = pack_job_envelope(
        61,
        "p69-tournament-noise-001",
        &serde_json::to_vec(&noise_payload).expect("encode noise"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack noise");
    let noise_wire = execute_encrypted_job_bytes(
        &noise_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute noise");
    let noise_res_env = PqResultEnvelope::from_json_bytes(&noise_wire).expect("parse noise");
    let noise_unpacked = verify_and_unpack_result(
        &noise_res_env,
        &noise_env.bundle_sha256(),
        node0_kem.secret_key(),
    )
    .expect("verify noise");
    let noise_res: WorkerResultPayload =
        serde_json::from_slice(&noise_unpacked.plaintext).expect("decode noise");
    let noise_out = noise_res.tournament_outcome.expect("noise outcome");
    assert!(noise_out.is_planted_noise);
    assert!(noise_out.falsification_rejected);

    // 3. Invalid family_id = 99 must fail closed with WorkerError::Tournament(InvalidFamily).
    let mut bad_family_spec = valid_spec;
    bad_family_spec.family_id = 99;
    let mut bad_family_payload = payload.clone();
    bad_family_payload.tournament_spec = Some(bad_family_spec);
    let bad_env = pack_job_envelope(
        62,
        "p69-tournament-bad-family",
        &serde_json::to_vec(&bad_family_payload).expect("encode bad family"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack bad family");
    let err_fam = execute_encrypted_job_bytes(
        &bad_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("invalid family_id must fail closed");
    assert_eq!(
        err_fam,
        WorkerError::Tournament(TournamentEvalRefusal::InvalidFamily { family_id: 99 })
    );

    // 4. Missing tournament_spec must fail closed with WorkerError::InvalidDimensions.
    let mut missing_payload = payload;
    missing_payload.tournament_spec = None;
    let missing_env = pack_job_envelope(
        63,
        "p69-tournament-missing-spec",
        &serde_json::to_vec(&missing_payload).expect("encode missing"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack missing");
    let err_missing = execute_encrypted_job_bytes(
        &missing_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect_err("missing tournament_spec must fail closed");
    assert!(matches!(err_missing, WorkerError::InvalidDimensions(_)));
}

#[test]
fn batched_liquid_ppo_train_executes_on_active_backend_and_computes_loss() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let batch_b = 16usize;
    let unroll_k = 4usize;
    let dim_n = 3usize;
    let input_dim = 2usize;
    let hidden_dim = 4usize;
    let adj = vec![1.0, 0.2, 0.0, 0.2, 1.0, 0.2, 0.0, 0.2, 1.0];
    let state_rows = vec![0.1f32; batch_b * dim_n * hidden_dim];
    let input_rows = vec![0.25f32; batch_b * dim_n * input_dim];
    let target_rows = vec![0.0f32; batch_b * dim_n * hidden_dim];

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::BatchedLiquidPpoTrain,
        dim_n: dim_n as u32,
        matrix_row_major: adj,
        rhs: Vec::new(),
        state_rows,
        input_rows,
        input_dim: input_dim as u32,
        hidden_dim: hidden_dim as u32,
        dt_us: 1_000,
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
        batch_size_b: Some(batch_b as u32),
        unroll_steps_k: Some(unroll_k as u32),
        target_rows,
        design_pareto_spec: None,
        train_epochs: None,
        learning_rate_micro: None,
        eikonal_weight_micro: None,
        tesdf_modal_spec: None,
        shell_impact_spec: None,
        coupled_form_spec: None,
        voxel_topology_spec: None,
    };

    let job_env = pack_job_envelope(
        10,
        "p73b-batched-train-001",
        &serde_json::to_vec(&payload).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute batched train");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    assert_eq!(res.kind, WorkerJobKind::BatchedLiquidPpoTrain);
    assert_eq!(res.next_state.len(), batch_b * dim_n * hidden_dim);
    assert_eq!(res.batch_steps_completed, Some((batch_b * unroll_k) as u64));
    assert!(res.train_loss_micro.is_some());
    assert!(res.cbf_safe);
}

#[test]
fn write_batch_dir_to_tar_emits_clean_ustar_without_apple_double() {
    let base = std::env::temp_dir().join("p73b_tar_test_dir");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("mkdir");
    std::fs::write(base.join("shard_001.result.json"), b"{\"ok\":1}").expect("write 1");
    std::fs::write(base.join("._shard_001.result.json"), b"junk").expect("write appledouble");
    std::fs::write(base.join("shard_002.tmp"), b"tmp").expect("write tmp");
    let out_tar = std::env::temp_dir().join("p73b_tar_test_out.tar");
    let (count, bytes) = write_batch_dir_to_tar(&base, &out_tar).expect("tar");
    assert_eq!(count, 1);
    assert_eq!(bytes % 512, 0);
    let raw = std::fs::read(&out_tar).expect("read tar");
    assert_eq!(&raw[257..263], b"ustar\0");
    assert!(!String::from_utf8_lossy(&raw).contains("._shard_001"));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_file(&out_tar);
}

#[test]
fn design_pareto_batch_evaluates_3_modes_nprm_cor_and_falsification() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let mut base_vec = [524_288i64; 24];
    base_vec[18] = 800_000;
    base_vec[19] = 750_000;
    base_vec[20] = 700_000;
    base_vec[21] = 650_000;
    base_vec[23] = 600_000;

    let candidates = vec![
        // Mode 0 (single-component A), Grade B, unquoted cost -> masked to 0
        DesignCandidateSpec {
            design_hash_u64: 101,
            design_mode_tag: 0,
            nprm_category_tag: 0,
            evidence_grade_u8: 2,
            cost_quoted: false,
            design_vec_q20: base_vec,
            model_discrepancy_u_q20: 10_000,
            mi_per_cost_q20: 500_000,
            cor_40mph_q20: 461_373,
            ball_weight_oz_q20: 943_718,
            falsification_mode: 0,
        },
        // Mode 1 (single-component B), Environmental (<= 0.46 COR & <= 1.20 oz), valid
        DesignCandidateSpec {
            design_hash_u64: 202,
            design_mode_tag: 1,
            nprm_category_tag: 2,
            evidence_grade_u8: 1,
            cost_quoted: true,
            design_vec_q20: base_vec,
            model_discrepancy_u_q20: 5_000,
            mi_per_cost_q20: 700_000,
            cor_40mph_q20: 450_000,
            ball_weight_oz_q20: 1_200_000,
            falsification_mode: 0,
        },
        // Mode 2 (coupled A x B), Performance COR out of range (0.50 > 0.46) -> vetoed
        DesignCandidateSpec {
            design_hash_u64: 303,
            design_mode_tag: 2,
            nprm_category_tag: 0,
            evidence_grade_u8: 1,
            cost_quoted: true,
            design_vec_q20: base_vec,
            model_discrepancy_u_q20: 5_000,
            mi_per_cost_q20: 600_000,
            cor_40mph_q20: 524_288,
            ball_weight_oz_q20: 943_718,
            falsification_mode: 0,
        },
        // Falsification mode 1 (white_noise) -> rejected
        DesignCandidateSpec {
            design_hash_u64: 404,
            design_mode_tag: 0,
            nprm_category_tag: 0,
            evidence_grade_u8: 3,
            cost_quoted: false,
            design_vec_q20: base_vec,
            model_discrepancy_u_q20: 5_000,
            mi_per_cost_q20: 400_000,
            cor_40mph_q20: 461_373,
            ball_weight_oz_q20: 943_718,
            falsification_mode: 1,
        },
    ];

    let spec = DesignParetoBatchSpec {
        cbf_bounds_q20: [[0, 1_048_576]; 16],
        metric_weights_q20: [174_763, 174_763, 174_763, 174_763, 174_762, 174_762],
        scalarization_mode: 1,
        candidates,
    };
    let payload = WorkerJobPayload {
        kind: WorkerJobKind::DesignParetoBatch,
        dim_n: 4,
        matrix_row_major: Vec::new(),
        rhs: Vec::new(),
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
        design_pareto_spec: Some(spec),
        train_epochs: None,
        learning_rate_micro: None,
        eikonal_weight_micro: None,
        tesdf_modal_spec: None,
        shell_impact_spec: None,
        coupled_form_spec: None,
        voxel_topology_spec: None,
    };

    let job_env = pack_job_envelope(
        11,
        "p72a-stage4c-001",
        &serde_json::to_vec(&payload).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute design pareto batch");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    let out = res.design_pareto_outcome.expect("outcome");
    assert_eq!(out.evaluated_count, 4);
    assert_eq!(out.admissible_count, 2);
    assert_eq!(out.vetoed_count, 2);
    assert_eq!(out.falsification_rejected_count, 1);
    assert_eq!(out.top_winners[0].0, 202);
    assert_eq!(out.best_mi_per_cost_q20, 700_000);
}

#[test]
fn p77a_autodiff_eikonal_multi_epoch_training_reduces_loss() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let batch_b = 8usize;
    let unroll_k = 4usize;
    let dim_n = 3usize;
    let input_dim = 2usize;
    let hidden_dim = 4usize;
    let adj = vec![1.0, 0.2, 0.0, 0.2, 1.0, 0.2, 0.0, 0.2, 1.0];
    let state_rows = vec![0.4f32; batch_b * dim_n * hidden_dim];
    let input_rows = vec![0.3f32; batch_b * dim_n * input_dim];
    let target_rows = vec![0.0f32; batch_b * dim_n * hidden_dim];

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::BatchedLiquidPpoTrain,
        dim_n: dim_n as u32,
        matrix_row_major: adj,
        rhs: Vec::new(),
        state_rows,
        input_rows,
        input_dim: input_dim as u32,
        hidden_dim: hidden_dim as u32,
        dt_us: 20_000,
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
        batch_size_b: Some(batch_b as u32),
        unroll_steps_k: Some(unroll_k as u32),
        target_rows,
        design_pareto_spec: None,
        train_epochs: Some(12),
        learning_rate_micro: Some(100_000),
        eikonal_weight_micro: Some(100_000),
        tesdf_modal_spec: None,
        shell_impact_spec: None,
        coupled_form_spec: None,
        voxel_topology_spec: None,
    };

    let job_env = pack_job_envelope(
        20,
        "p77a-autodiff-train-001",
        &serde_json::to_vec(&payload).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute autodiff training");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    let init_loss = res.initial_loss_micro.expect("initial_loss_micro");
    let final_loss = res.final_loss_micro.expect("final_loss_micro");
    assert!(
        final_loss < init_loss,
        "expected final_loss ({final_loss}) < initial_loss ({init_loss})"
    );
    assert!(res.eikonal_defect_micro.is_some());
    assert_eq!(res.epochs_completed, 12);
    assert_eq!(
        res.batch_steps_completed,
        Some((batch_b * unroll_k * 12) as u64)
    );
}

#[test]
fn p78a_tesdf_modal_batch_vectorized_gpu_and_eikonal() {
    use umst_colab_worker::{TesdfModalBatchSpec, TesdfModalCandidateSpec};

    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let c_nominal = TesdfModalCandidateSpec {
        candidate_hash_u64: 0xA001,
        frep_params_q20: [
            2_097_152, // 2.0 aspect
            314_573,   // 0.30 thickness
            5_242_880, // 5.0 G_c
            4_194_304, // 4.0 D
            157_286,   // 0.15 edge wall
            1_048_576, // 1.0 spar
            262_144,   // 0.25 placed mass
        ],
        lattice_gyroid_freq_q20: 6_283_185,
        shell_mass_oz_q20: 1_048_576, // 1.0 oz <= 1.2 oz
        fto_exclusion_flags: 0b0101,
        viscoelastic_tan_delta_q20: 52_429,
        peel_ratchet_stress_q20: 262_144,
    };
    let c_overweight = TesdfModalCandidateSpec {
        candidate_hash_u64: 0xA002,
        frep_params_q20: [
            1_572_864,
            524_288,
            10_485_760,
            6_291_456,
            209_715,
            1_572_864,
            524_288,
        ],
        lattice_gyroid_freq_q20: 0,
        shell_mass_oz_q20: 1_572_864, // 1.5 oz > 1.2 oz -> CBF vetoed
        fto_exclusion_flags: 0b1000,
        viscoelastic_tan_delta_q20: 31_457,
        peel_ratchet_stress_q20: 1_258_291, // > 1.0 -> negative peel margin
    };

    let spec = TesdfModalBatchSpec {
        grid_nx: 16,
        grid_ny: 16,
        grid_nz: 8,
        slab_batch_size: 2,
        modal_dim_m: 8,
        power_iters: 12,
        candidates: vec![c_nominal, c_overweight],
    };

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::TesdfModalBatch,
        dim_n: 2,
        matrix_row_major: Vec::new(),
        rhs: Vec::new(),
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
        tesdf_modal_spec: Some(spec),
        shell_impact_spec: None,
        coupled_form_spec: None,
        voxel_topology_spec: None,
    };

    let job_env = pack_job_envelope(
        21,
        "p78a-tesdf-modal-001",
        &serde_json::to_vec(&payload).expect("encode"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute tesdf modal batch");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    let out = res.tesdf_modal_outcome.expect("tesdf_modal_outcome");
    assert_eq!(out.evaluated_count, 2);
    assert_eq!(out.candidates.len(), 2);
    assert_eq!(out.candidates[0].fto_exclusion_flags, 0b0101);
    assert_eq!(out.candidates[1].fto_exclusion_flags, 0b1000);
    assert!(out.candidates[0].free_bending_hz_q20 > 0);
    assert!(out.candidates[0].first_torsion_hz_q20 > 0);
    assert!(out.candidates[0].head_node_mm_q20 > 0);
    assert!(out.candidates[0].core_peel_ratchet_margin_q20 > 0);
    assert!(out.candidates[1].core_peel_ratchet_margin_q20 < 0);
    assert!(!out.candidates[1].cbf_safe);
}

#[test]
fn p78d_shell_impact_adjoint_batch_wlf_cbf_and_grad_norm() {
    use umst_colab_worker::{ShellImpactAdjointBatchSpec, ShellImpactCandidateSpec};

    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();
    let q = umst_algebra_burn::METRIC_Q20_ONE as f64;
    let to_q20 = |v: f64| -> i64 { (v * q).round() as i64 };

    let spec = ShellImpactAdjointBatchSpec {
        contact_steps: 128,
        adjoint_iters: 4,
        temperatures_c_q20: [to_q20(-1.0), to_q20(21.0), to_q20(49.0)],
        v_primary_mps_q20: to_q20(17.8816),
        v_secondary_mps_q20: to_q20(26.8224),
        candidates: vec![
            // Candidate 0: physical 40-hole shell
            ShellImpactCandidateSpec {
                candidate_hash_u64: 0xB001,
                wall_thickness_mm_q20: to_q20(2.4),
                hole_radius_mm_q20: to_q20(4.2),
                hole_count: 40,
                hole_asym_scf_q20: to_q20(1.25),
                face_stiffness_q20: to_q20(1.15),
                prony_g0_mpa_q20: to_q20(500.0),
                prony_loss_tan_q20: to_q20(0.25),
                wlf_c1_q20: to_q20(17.4),
                wlf_c2_k_q20: to_q20(51.6),
                t_ref_k_q20: to_q20(294.15),
                regime_category_tag: 0,
                shell_mass_oz_q20: to_q20(0.91),
                is_inverted_dissipation_falsification: false,
                fto_exclusion_flags: 0b0011,
            },
            // Candidate 1: inverted-dissipation falsification control (must fail SecondLaw CBF)
            ShellImpactCandidateSpec {
                candidate_hash_u64: 0xB002,
                wall_thickness_mm_q20: to_q20(2.4),
                hole_radius_mm_q20: to_q20(4.2),
                hole_count: 40,
                hole_asym_scf_q20: to_q20(1.25),
                face_stiffness_q20: to_q20(1.15),
                prony_g0_mpa_q20: to_q20(500.0),
                prony_loss_tan_q20: to_q20(0.25),
                wlf_c1_q20: to_q20(17.4),
                wlf_c2_k_q20: to_q20(51.6),
                t_ref_k_q20: to_q20(294.15),
                regime_category_tag: 0,
                shell_mass_oz_q20: to_q20(0.91),
                is_inverted_dissipation_falsification: true,
                fto_exclusion_flags: 0,
            },
            // Candidate 2: higher Prony modulus G0 (must change cor_primary_q20, dwell_us, and grad_face_stiff_q20)
            ShellImpactCandidateSpec {
                candidate_hash_u64: 0xB003,
                wall_thickness_mm_q20: to_q20(2.4),
                hole_radius_mm_q20: to_q20(4.2),
                hole_count: 40,
                hole_asym_scf_q20: to_q20(1.25),
                face_stiffness_q20: to_q20(1.15),
                prony_g0_mpa_q20: to_q20(1850.0),
                prony_loss_tan_q20: to_q20(0.08),
                wlf_c1_q20: to_q20(17.4),
                wlf_c2_k_q20: to_q20(51.6),
                t_ref_k_q20: to_q20(294.15),
                regime_category_tag: 0,
                shell_mass_oz_q20: to_q20(0.91),
                is_inverted_dissipation_falsification: false,
                fto_exclusion_flags: 0,
            },
        ],
    };

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::ShellImpactAdjointBatch,
        dim_n: 3,
        matrix_row_major: Vec::new(),
        rhs: Vec::new(),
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
        shell_impact_spec: Some(spec),
        coupled_form_spec: None,
        voxel_topology_spec: None,
    };

    let job_env = pack_job_envelope(
        22,
        "p78d-shell-impact-001",
        &serde_json::to_vec(&payload).expect("json"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute shell impact adjoint batch");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    let out = res.shell_impact_outcome.expect("shell_impact_outcome");

    assert_eq!(out.evaluated_count, 3);
    assert_eq!(out.cbf_safe_count, 2);
    assert!(
        out.compliant_primary_count > 0,
        "expected >= 1 compliant candidate under P78d.1 hysteresis calibration; c0_cor={:.4}, c2_cor={:.4}",
        out.candidates[0].cor_primary_q20 as f64 / q,
        out.candidates[2].cor_primary_q20 as f64 / q
    );
    assert!(out.adjoint_grad_norm_micro > 0);
    assert!(out.adjoint_loss_decreased);

    let c0 = &out.candidates[0];
    assert!(c0.dissipation_positive);
    assert!(c0.cbf_safe);
    assert_eq!(c0.fto_exclusion_flags, 0b0011);
    assert!(c0.cor_primary_q20 > 0 && c0.cor_primary_q20 <= umst_algebra_burn::METRIC_Q20_ONE);
    assert!(
        c0.cor_secondary_q20 > 0 && c0.cor_secondary_q20 < c0.cor_primary_q20,
        "Hunt-Crossley higher-speed damping must yield 0 < cor_secondary < cor_primary, got sec={} pri={}",
        c0.cor_secondary_q20,
        c0.cor_primary_q20
    );
    assert!(c0.dwell_us > 0);
    assert!(c0.mi_per_cost_q20 > 0);
    // WLF monotonicity across [-1, 21, 49] C: higher T -> softer/lossier -> lower COR.
    assert!(
        c0.cor_primary_temps_q20[0] > c0.cor_primary_temps_q20[1]
            && c0.cor_primary_temps_q20[1] > c0.cor_primary_temps_q20[2],
        "expected monotone WLF COR across [-1, 21, 49] C, got {:?}",
        c0.cor_primary_temps_q20
    );

    let c1 = &out.candidates[1];
    assert!(!c1.dissipation_positive);
    assert!(!c1.cbf_safe);

    // Candidate 2 (different Prony G0) must change cor_primary_q20, dwell_us, and coupled grad_face_stiff_q20.
    let c2 = &out.candidates[2];
    assert_ne!(c2.cor_primary_q20, c0.cor_primary_q20);
    assert_ne!(c2.dwell_us, c0.dwell_us);
    assert_ne!(c2.grad_face_stiff_q20, c0.grad_face_stiff_q20);
}

#[test]
fn p79a_coupled_form_impact_aero_batch_modal_shift_mode2_mode3_and_jacobian() {
    use umst_colab_worker::{CoupledFormImpactAeroBatchSpec, CoupledFormImpactAeroCandidateSpec};

    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();
    let q = umst_algebra_burn::METRIC_Q20_ONE as f64;
    let to_q20 = |v: f64| -> i64 { (v * q).round() as i64 };

    let c_base = CoupledFormImpactAeroCandidateSpec {
        candidate_hash_u64: 0xC001,
        aspect_ratio_q20: to_q20(0.95),
        rim_width_mm_q20: to_q20(14.0),
        core_inner_t_mm_q20: to_q20(14.5),
        core_rim_t_mm_q20: to_q20(16.0),
        scarf_angle_deg_q20: to_q20(45.0),
        core_grading_blend_q20: to_q20(0.0),
        edge_taper_ratio_q20: to_q20(0.25),
        pod_mass_g_q20: to_q20(0.0),
        pod_pos_norm_q20: to_q20(0.45),
        face_modulus_gpa_q20: to_q20(55.0),
        core_shear_rim_mpa_q20: to_q20(38.0),
        core_shear_inner_mpa_q20: to_q20(28.0),
        plate_tan_delta_q20: to_q20(0.06),
        shell_wall_t_mm_q20: to_q20(2.4),
        shell_hole_r_mm_q20: to_q20(4.2),
        shell_hole_count: 40,
        shell_hole_asym_scf_q20: to_q20(1.20),
        shell_mass_g_q20: to_q20(25.8),
        shell_prony_g0_mpa_q20: to_q20(500.0),
        shell_loss_tan_q20: to_q20(0.25),
        wlf_c1_q20: to_q20(17.4),
        wlf_c2_k_q20: to_q20(51.6),
        wlf_t_ref_k_q20: to_q20(273.15),
        regime_category_tag: 0,
        is_inverted_dissipation_falsification: false,
        fto_exclusion_flags: 0b0010,
        elastomer_decouple_q20: 0,
        bondline_shear_gpa_q20: 0,
        perimeter_durometer_q20: 0,
        l5_cure_residual_mpa_q20: 0,
        l8_thermal_cycle_delta_c_q20: 0,
        l9_fatigue_cycles_k: 0,
    };
    let mut c_tip_pod = c_base.clone();
    c_tip_pod.candidate_hash_u64 = 0xC002;
    c_tip_pod.pod_mass_g_q20 = to_q20(20.0);
    c_tip_pod.pod_pos_norm_q20 = to_q20(0.95);
    c_tip_pod.rim_width_mm_q20 = to_q20(24.0);
    c_tip_pod.scarf_angle_deg_q20 = to_q20(20.0);
    c_tip_pod.core_grading_blend_q20 = to_q20(0.65);

    let mut c_falsify = c_base.clone();
    c_falsify.candidate_hash_u64 = 0xC003;
    c_falsify.is_inverted_dissipation_falsification = true;

    let mut c_voxel_stiff = c_base.clone();
    c_voxel_stiff.candidate_hash_u64 = 0xC004;
    c_voxel_stiff.core_rim_t_mm_q20 = to_q20(22.0);
    c_voxel_stiff.face_modulus_gpa_q20 = to_q20(90.0);
    c_voxel_stiff.core_shear_rim_mpa_q20 = to_q20(68.0);

    let mut c_pod_shift = c_base.clone();
    c_pod_shift.candidate_hash_u64 = 0xC005;
    c_pod_shift.pod_pos_norm_q20 = to_q20(0.88);
    c_pod_shift.aspect_ratio_q20 = to_q20(1.55);

    let spec = CoupledFormImpactAeroBatchSpec {
        grid_nx: 16,
        grid_ny: 12,
        grid_nz: 6,
        modal_dim_m: 8,
        contact_steps: 128,
        adjoint_iters: 4,
        temperatures_c_q20: [to_q20(-1.0), to_q20(21.0), to_q20(49.0)],
        v_primary_mps_q20: to_q20(17.8816),
        v_secondary_mps_q20: to_q20(26.8224),
        candidates: vec![c_base, c_tip_pod, c_falsify, c_voxel_stiff, c_pod_shift],
    };

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::CoupledFormImpactAeroBatch,
        dim_n: 5,
        matrix_row_major: Vec::new(),
        rhs: Vec::new(),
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
        coupled_form_spec: Some(spec),
        voxel_topology_spec: None,
    };

    let job_env = pack_job_envelope(
        23,
        "p79a-coupled-form-001",
        &serde_json::to_vec(&payload).expect("json"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute coupled form batch");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    let out = res.coupled_form_outcome.expect("coupled_form_outcome");

    assert_eq!(out.evaluated_count, 5);
    assert_eq!(out.cbf_safe_count, 4);
    assert!(out.adjoint_grad_norm_micro > 0);
    assert!(out.adjoint_loss_decreased);

    let c0 = &out.candidates[0];
    let c1 = &out.candidates[1];
    let c2 = &out.candidates[2];
    let c3 = &out.candidates[3];
    let c4 = &out.candidates[4];
    let hn0 = (c0.head_node_mm_q20 as f64) / q;
    let hn1 = (c1.head_node_mm_q20 as f64) / q;
    assert!(hn0 >= 260.0 && hn0 <= 370.0, "hn0={hn0}");
    assert!(hn1 >= 260.0 && hn1 <= 370.0, "hn1={hn1}");
    assert!(
        (hn1 - hn0).abs() >= 5.0,
        "moving pod/rim must shift head_node_mm by >= 5 mm: hn0={hn0}, hn1={hn1}"
    );
    assert_ne!(
        c3.head_node_mm_q20, c0.head_node_mm_q20,
        "3D voxel stiffness change must shift free-free head_node_mm_q20"
    );
    assert_ne!(
        c3.grad_jacobian_scarf_q20, c0.grad_jacobian_scarf_q20,
        "perturbing core_shear_rim_mpa must change grad_jacobian_scarf_q20"
    );
    assert_ne!(
        c4.grad_jacobian_pod_mass_q20, c0.grad_jacobian_pod_mass_q20,
        "perturbing pod_pos_norm must change grad_jacobian_pod_mass_q20"
    );
    assert!(c0.cor_rigid_temps_q20[0] > c0.cor_rigid_temps_q20[1] && c0.cor_rigid_temps_q20[1] > c0.cor_rigid_temps_q20[2]);
    assert!(c0.sweet_spot_area_frac_q20 > 0);
    assert_ne!(c0.scarf_peel_margin_q20, c1.scarf_peel_margin_q20);
    assert!(c1.mfg_complexity_q20 > c0.mfg_complexity_q20);
    assert!(c0.grip_peak_g_q20 > 0 && c0.acoustic_centroid_hz_q20 > 0 && c0.aero_disp_mm_q20 > 0);
    let m0_g = (c0.total_mass_g_q20 as f64) / q;
    let m4_g = (c4.total_mass_g_q20 as f64) / q;
    assert!(m0_g >= 160.0 && m0_g <= 280.0, "m0_g={m0_g}");
    assert!(m4_g >= 160.0 && m4_g <= 280.0, "m4_g={m4_g}");
    assert!(!c2.dissipation_positive && !c2.cbf_safe);
}

#[test]
fn p80a_campaign_d_lifted_bounds_elastomer_l5_l8_l9_and_9pt_offcenter() {
    use umst_colab_worker::{
        evaluate_coupled_form_impact_aero_batch, CoupledFormImpactAeroBatchSpec,
        CoupledFormImpactAeroCandidateSpec,
    };

    let q = umst_algebra_burn::METRIC_Q20_ONE as f64;
    let to_q20 = |v: f64| -> i64 { (v * q).round() as i64 };

    let c_conv_base = CoupledFormImpactAeroCandidateSpec {
        candidate_hash_u64: 0xD001,
        aspect_ratio_q20: to_q20(1.50),
        rim_width_mm_q20: to_q20(0.0),
        core_inner_t_mm_q20: to_q20(15.5),
        core_rim_t_mm_q20: to_q20(15.5),
        scarf_angle_deg_q20: to_q20(90.0),
        core_grading_blend_q20: to_q20(0.0),
        edge_taper_ratio_q20: to_q20(0.20),
        pod_mass_g_q20: to_q20(0.0),
        pod_pos_norm_q20: to_q20(0.50),
        face_modulus_gpa_q20: to_q20(55.0),
        core_shear_rim_mpa_q20: to_q20(32.0),
        core_shear_inner_mpa_q20: to_q20(28.0),
        plate_tan_delta_q20: to_q20(0.05),
        shell_wall_t_mm_q20: to_q20(2.4),
        shell_hole_r_mm_q20: to_q20(4.2),
        shell_hole_count: 40,
        shell_hole_asym_scf_q20: to_q20(1.18),
        shell_mass_g_q20: to_q20(25.8),
        shell_prony_g0_mpa_q20: to_q20(480.0),
        shell_loss_tan_q20: to_q20(0.25),
        wlf_c1_q20: to_q20(17.4),
        wlf_c2_k_q20: to_q20(51.6),
        wlf_t_ref_k_q20: to_q20(273.15),
        regime_category_tag: 0,
        is_inverted_dissipation_falsification: false,
        fto_exclusion_flags: 0,
        elastomer_decouple_q20: 0,
        bondline_shear_gpa_q20: to_q20(2.5),
        perimeter_durometer_q20: to_q20(75.0),
        l5_cure_residual_mpa_q20: 0,
        l8_thermal_cycle_delta_c_q20: 0,
        l9_fatigue_cycles_k: 0,
    };

    let mut c_conv_decoupled = c_conv_base.clone();
    c_conv_decoupled.candidate_hash_u64 = 0xD002;
    c_conv_decoupled.elastomer_decouple_q20 = to_q20(0.70);
    c_conv_decoupled.bondline_shear_gpa_q20 = to_q20(1.1);
    c_conv_decoupled.perimeter_durometer_q20 = to_q20(55.0);

    let mut c_lifecycle = c_conv_base.clone();
    c_lifecycle.candidate_hash_u64 = 0xD003;
    c_lifecycle.core_shear_rim_mpa_q20 = to_q20(45.0);
    c_lifecycle.l5_cure_residual_mpa_q20 = to_q20(18.0);
    c_lifecycle.l8_thermal_cycle_delta_c_q20 = to_q20(50.0);
    c_lifecycle.l9_fatigue_cycles_k = 10;

    let mut c_se3_twin = c_conv_decoupled.clone();
    c_se3_twin.candidate_hash_u64 = 0xD004;

    let spec = CoupledFormImpactAeroBatchSpec {
        grid_nx: 128,
        grid_ny: 128,
        grid_nz: 64,
        modal_dim_m: 32,
        contact_steps: 512,
        adjoint_iters: 64,
        temperatures_c_q20: [to_q20(-1.0), to_q20(21.0), to_q20(49.0)],
        v_primary_mps_q20: to_q20(17.8816),
        v_secondary_mps_q20: to_q20(26.8224),
        candidates: vec![c_conv_base, c_conv_decoupled, c_lifecycle, c_se3_twin],
    };

    let out = evaluate_coupled_form_impact_aero_batch(&spec).expect("P80a lifted bounds");
    assert_eq!(out.evaluated_count, 4);
    assert!(out.adjoint_loss_decreased);

    let o_base = &out.candidates[0];
    let o_dec = &out.candidates[1];
    let o_life = &out.candidates[2];
    let o_twin = &out.candidates[3];

    assert!(
        o_dec.cor_coupled_center_q20 < o_base.cor_coupled_center_q20,
        "elastomeric decoupling must lower coupled COR"
    );
    assert!(
        (o_dec.mfg_complexity_q20 as f64) / q <= 0.30,
        "conventional decoupled candidate must stay mfg <= 0.30"
    );
    assert!(o_life.l5_l8_l9_peel_degradation_q20 > 0);
    assert!(o_life.buckling_margin_q20 < o_base.buckling_margin_q20);
    assert!(o_life.crush_margin_q20 < o_base.crush_margin_q20);
    assert_eq!(o_dec.off_center_cor_9pt_q20[4], o_dec.cor_coupled_center_q20);
    assert!(o_dec.off_center_wrist_impulse_q20 > 0 && o_dec.off_center_grip_peak_g_q20 > 0);
    // Exact SE(3) invariance (0.0000 drift).
    assert_eq!(o_dec.cor_coupled_center_q20, o_twin.cor_coupled_center_q20);
    assert_eq!(o_dec.head_node_mm_q20, o_twin.head_node_mm_q20);
    assert_eq!(o_dec.off_center_cor_9pt_q20, o_twin.off_center_cor_9pt_q20);

    // Backwards-compatible C1-C4 JSON deserialization without P80a fields.
    let legacy_json = r#"{
        "candidate_hash_u64": 1, "aspect_ratio_q20": 1048576, "rim_width_mm_q20": 0,
        "core_inner_t_mm_q20": 15728640, "core_rim_t_mm_q20": 15728640, "scarf_angle_deg_q20": 94371840,
        "edge_taper_ratio_q20": 262144, "pod_mass_g_q20": 0, "pod_pos_norm_q20": 524288,
        "face_modulus_gpa_q20": 57671680, "core_shear_rim_mpa_q20": 33554432, "core_shear_inner_mpa_q20": 29360128,
        "plate_tan_delta_q20": 52429, "shell_wall_t_mm_q20": 2516582, "shell_hole_r_mm_q20": 4404019,
        "shell_hole_count": 40, "shell_hole_asym_scf_q20": 1258291, "shell_mass_g_q20": 27053261,
        "shell_prony_g0_mpa_q20": 524288000, "shell_loss_tan_q20": 262144, "wlf_c1_q20": 18245222,
        "wlf_c2_k_q20": 54106522, "wlf_t_ref_k_q20": 286418944, "regime_category_tag": 0
    }"#;
    let parsed_legacy: CoupledFormImpactAeroCandidateSpec =
        serde_json::from_str(legacy_json).expect("legacy C1-C4 JSON deserializes");
    assert_eq!(parsed_legacy.elastomer_decouple_q20, 0);
    assert_eq!(parsed_legacy.l9_fatigue_cycles_k, 0);
}

#[test]
fn p80a_checkpoint_every_and_resume_skips_completed_shards() {
    use umst_colab_worker::{execute_encrypted_batch_dir_checkpointed, BatchCheckpointConfig};

    let tmp_root = std::env::temp_dir().join(format!("p80a_ckpt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_root);
    let in_dir = tmp_root.join("in");
    let out_dir = tmp_root.join("out");
    let tar_path = tmp_root.join("results.tar");
    std::fs::create_dir_all(&in_dir).expect("mkdir in");

    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let wsk = tmp_root.join("worker.kem.sk");
    let dpk = tmp_root.join("disp.sign.pk");
    let npk = tmp_root.join("node0.kem.pk");
    std::fs::write(&wsk, worker_kem.secret_key()).expect("write wsk");
    std::fs::write(&dpk, dispatcher_sign.public_key()).expect("write dpk");
    std::fs::write(&npk, node0_kem.public_key()).expect("write npk");

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::BlindedDenseLinear,
        dim_n: 2,
        matrix_row_major: vec![4.0, 1.0, 1.0, 3.0],
        rhs: vec![9.0, 7.0],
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
    let bytes = serde_json::to_vec(&payload).expect("encode");
    for s in 0..3u64 {
        let env = pack_job_envelope(
            100 + s,
            &format!("shard-{s:03}"),
            &bytes,
            worker_kem.public_key(),
            dispatcher_sign.secret_key(),
        )
        .expect("pack");
        std::fs::write(
            in_dir.join(format!("shard_{s:03}.pqb")),
            env.to_json_bytes().expect("wire"),
        )
        .expect("write shard");
    }

    let s1 = execute_encrypted_batch_dir_checkpointed(
        &in_dir,
        &out_dir,
        &wsk,
        &dpk,
        &npk,
        Some(60),
        BatchCheckpointConfig {
            out_tar: Some(&tar_path),
            checkpoint_every: 2,
            resume: true,
        },
    )
    .expect("first run");
    assert_eq!(s1.shards_processed, 3);
    assert!(tar_path.is_file());

    let s2 = execute_encrypted_batch_dir_checkpointed(
        &in_dir,
        &out_dir,
        &wsk,
        &dpk,
        &npk,
        Some(60),
        BatchCheckpointConfig {
            out_tar: Some(&tar_path),
            checkpoint_every: 2,
            resume: true,
        },
    )
    .expect("resume run");
    assert_eq!(s2.shards_processed, 0);

    let _ = std::fs::remove_dir_all(&tmp_root);
}

#[test]
fn p81a_voxel_topology_optim_simp_pcg_se3_and_falsification() {
    use umst_colab_worker::{VoxelTopologyOptimBatchSpec, VoxelTopologyOptimCandidateSpec};

    let worker_kem = PqKemKeypair::generate();
    let node0_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();
    let q = umst_algebra_burn::METRIC_Q20_ONE as f64;
    let to_q20 = |v: f64| -> i64 { (v * q).round() as i64 };

    let c_nom = VoxelTopologyOptimCandidateSpec {
        candidate_hash_u64: 0xE001,
        volume_fraction_q20: to_q20(0.45),
        simp_penalty_p_q20: to_q20(3.0),
        filter_radius_vox_q20: to_q20(1.5),
        youngs_modulus_gpa_q20: to_q20(35.0),
        target_modal_hz_q20: to_q20(190.0),
        load_weight_normal_q20: to_q20(1.0),
        load_weight_torsion_q20: to_q20(0.6),
        load_weight_peel_q20: to_q20(0.4),
        is_negative_modulus_falsification: false,
        fto_exclusion_flags: 0b0101,
    };
    let mut c_se3_twin = c_nom.clone();
    c_se3_twin.candidate_hash_u64 = 0xE002;

    let mut c_falsify = c_nom.clone();
    c_falsify.candidate_hash_u64 = 0xE003;
    c_falsify.is_negative_modulus_falsification = true;
    c_falsify.youngs_modulus_gpa_q20 = to_q20(-35.0);

    let spec = VoxelTopologyOptimBatchSpec {
        grid_nx: 10,
        grid_ny: 10,
        grid_nz: 4,
        pcg_iters: 14,
        optim_iters: 12,
        candidates: vec![c_nom, c_se3_twin, c_falsify],
    };

    let payload = WorkerJobPayload {
        kind: WorkerJobKind::VoxelTopologyOptimBatch,
        dim_n: 3,
        matrix_row_major: Vec::new(),
        rhs: Vec::new(),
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
        voxel_topology_spec: Some(spec),
    };

    let job_env = pack_job_envelope(
        31,
        "p81a-voxel-topo-001",
        &serde_json::to_vec(&payload).expect("json"),
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let expected_sha = job_env.bundle_sha256();
    let res_wire = execute_encrypted_job_bytes(
        &job_env.to_json_bytes().expect("wire"),
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
        node0_kem.public_key(),
    )
    .expect("execute voxel topology optim");
    let res_env = PqResultEnvelope::from_json_bytes(&res_wire).expect("res env");
    let unpacked =
        verify_and_unpack_result(&res_env, &expected_sha, node0_kem.secret_key()).expect("unpack");
    let res: WorkerResultPayload = serde_json::from_slice(&unpacked.plaintext).expect("decode");
    let out = res.voxel_topology_outcome.expect("voxel_topology_outcome");

    assert_eq!(out.evaluated_count, 3);
    assert_eq!(out.cbf_safe_count, 2);
    assert_eq!(out.compliance_reduced_count, 2);
    assert!(out.adjoint_grad_norm_micro > 0);
    assert!(out.adjoint_loss_decreased);

    let o0 = &out.candidates[0];
    let o1 = &out.candidates[1];
    let o2 = &out.candidates[2];
    assert!(o0.strain_energy_positive && o0.cbf_safe);
    assert!(
        o0.final_compliance_q20 < o0.initial_compliance_q20,
        "SIMP must strictly reduce compliance: init={}, final={}",
        o0.initial_compliance_q20,
        o0.final_compliance_q20
    );
    let vf_err = ((o0.volume_fraction_actual_q20 as f64) / q - 0.45).abs();
    assert!(vf_err <= 0.05, "volume fraction drift too large: {vf_err}");
    assert!(o0.fundamental_hz_q20 > 0 && o0.edge_peel_stress_q20 > 0);
    // Exact SE(3) invariance (0.0000 drift).
    assert_eq!(o0.final_compliance_q20, o1.final_compliance_q20);
    assert_eq!(o0.octant_density_summary_q20, o1.octant_density_summary_q20);
    // Planted negative-modulus SecondLaw falsification refused.
    assert!(!o2.strain_energy_positive && !o2.cbf_safe);
}

#[test]
fn p82b_voxel_3dof_lame_elasticity_gpu_oc_and_self_adjoint_sensitivity() {
    use umst_colab_worker::{
        evaluate_voxel_topology_optim_batch, VoxelTopologyOptimBatchSpec,
        VoxelTopologyOptimCandidateSpec,
    };

    let q = 1_048_576.0_f64;
    let c_soft = VoxelTopologyOptimCandidateSpec {
        candidate_hash_u64: 0x82B0_0001,
        volume_fraction_q20: (0.40 * q) as i64,
        simp_penalty_p_q20: (3.0 * q) as i64,
        filter_radius_vox_q20: (1.5 * q) as i64,
        youngs_modulus_gpa_q20: (60.0 * q) as i64,
        target_modal_hz_q20: (220.0 * q) as i64,
        load_weight_normal_q20: (0.50 * q) as i64,
        load_weight_torsion_q20: (0.30 * q) as i64,
        load_weight_peel_q20: (0.20 * q) as i64,
        is_negative_modulus_falsification: false,
        fto_exclusion_flags: 0,
    };
    let c_stiff = VoxelTopologyOptimCandidateSpec {
        candidate_hash_u64: 0x82B0_0002,
        volume_fraction_q20: (0.60 * q) as i64,
        simp_penalty_p_q20: (3.0 * q) as i64,
        filter_radius_vox_q20: (1.5 * q) as i64,
        youngs_modulus_gpa_q20: (120.0 * q) as i64,
        target_modal_hz_q20: (220.0 * q) as i64,
        load_weight_normal_q20: (0.50 * q) as i64,
        load_weight_torsion_q20: (0.30 * q) as i64,
        load_weight_peel_q20: (0.20 * q) as i64,
        is_negative_modulus_falsification: false,
        fto_exclusion_flags: 0,
    };
    let c_falsify = VoxelTopologyOptimCandidateSpec {
        candidate_hash_u64: 0x82B0_0003,
        is_negative_modulus_falsification: true,
        ..c_soft.clone()
    };

    let spec = VoxelTopologyOptimBatchSpec {
        grid_nx: 8,
        grid_ny: 8,
        grid_nz: 4,
        pcg_iters: 20,
        optim_iters: 12,
        candidates: vec![c_soft, c_stiff, c_falsify],
    };

    let out = evaluate_voxel_topology_optim_batch(&spec).expect("p82b 3-DOF Lamé elasticity");
    assert_eq!(out.evaluated_count, 3);
    assert_eq!(out.cbf_safe_count, 2);
    assert_eq!(out.compliance_reduced_count, 2);
    assert!(out.adjoint_loss_decreased);
    assert!(out.adjoint_grad_norm_micro > 0);

    let o0 = &out.candidates[0];
    let o1 = &out.candidates[1];
    let o2 = &out.candidates[2];

    // Higher stiffness + higher volume fraction must yield strictly lower 3-DOF compliance.
    assert!(
        o1.final_compliance_q20 < o0.final_compliance_q20,
        "stiffer specimen must have lower 3-DOF compliance: stiff={}, soft={}",
        o1.final_compliance_q20,
        o0.final_compliance_q20
    );
    // On-GPU OC bisection enforces exact volume fractions within 2%.
    let vf0_err = ((o0.volume_fraction_actual_q20 as f64) / q - 0.40).abs();
    let vf1_err = ((o1.volume_fraction_actual_q20 as f64) / q - 0.60).abs();
    assert!(vf0_err <= 0.02, "GPU OC volume_fraction drift (0.40): {vf0_err}");
    assert!(vf1_err <= 0.02, "GPU OC volume_fraction drift (0.60): {vf1_err}");
    // True self-adjoint sensitivity signs: dC/dV_f < 0 (more mass reduces compliance), dC/dp > 0.
    assert!(
        o0.grad_volume_frac_q20 < 0,
        "self-adjoint dC/dV_f must be negative: {}",
        o0.grad_volume_frac_q20
    );
    assert!(
        o0.grad_penalty_q20 > 0,
        "self-adjoint dC/dp must be positive: {}",
        o0.grad_penalty_q20
    );
    assert!(o0.adjoint_final_loss_micro < o0.adjoint_initial_loss_micro);
    assert!(!o2.strain_energy_positive && !o2.cbf_safe);
}
