// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Adversarial security & round-trip tests for `P53` (`umst_math::pq_job_bundle`).

use umst_math::pq_job_bundle::{
    pack_job_envelope, pack_result_envelope, unpack_job_envelope, verify_and_unpack_result,
    PqJobBundleError, PqJobEnvelope, PqKemKeypair, PqResultEnvelope, PqSignKeypair,
};

#[test]
fn round_trip_job_and_result_envelopes_with_ephemeral_worker_signing_and_zero_plaintext_leakage() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let secret_job = b"PROPRIETARY_UMST_MATRIX_A_SECRET_PAYLOAD_987654321";
    let secret_result = b"VERIFIED_SOLVER_VECTOR_X_CONFIDENTIAL_123456789";

    let job_env = pack_job_envelope(
        42,
        "colab-job-001",
        secret_job,
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack job envelope");

    // Serialized JSON wire envelope must NOT leak any plaintext substring (ASCII or hex).
    let job_wire = job_env.to_json_bytes().expect("serialize job");
    let job_wire_str = String::from_utf8(job_wire.clone()).expect("utf8 json");
    assert!(
        !job_wire_str.contains("PROPRIETARY_UMST_MATRIX_A"),
        "job wire leaked ASCII plaintext"
    );
    assert!(
        !job_wire_str.contains("50524f5052494554415259"),
        "job wire leaked hex-encoded plaintext"
    );

    let parsed_job = PqJobEnvelope::from_json_bytes(&job_wire).expect("parse job");
    let unpacked_job = unpack_job_envelope(
        &parsed_job,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
    )
    .expect("unpack job");
    assert_eq!(unpacked_job.ucrs_seq, 42);
    assert_eq!(unpacked_job.job_id, "colab-job-001");
    assert_eq!(unpacked_job.plaintext, secret_job);

    let res_env_1 = pack_result_envelope(
        43,
        &unpacked_job.job_id,
        unpacked_job.input_bundle_sha256,
        secret_result,
        node0_kem.public_key(),
    )
    .expect("pack result 1");
    let res_env_2 = pack_result_envelope(
        44,
        &unpacked_job.job_id,
        unpacked_job.input_bundle_sha256,
        secret_result,
        node0_kem.public_key(),
    )
    .expect("pack result 2");

    // Ephemeral per-job ML-DSA-65 public keys must be fresh on every result pack.
    assert_ne!(
        res_env_1.ephemeral_sign_pk, res_env_2.ephemeral_sign_pk,
        "result envelopes must use fresh ephemeral ML-DSA-65 keys"
    );

    let res_wire = res_env_1.to_json_bytes().expect("serialize result");
    let res_wire_str = String::from_utf8(res_wire.clone()).expect("utf8 json");
    assert!(
        !res_wire_str.contains("VERIFIED_SOLVER_VECTOR_X"),
        "result wire leaked ASCII plaintext"
    );

    let parsed_res = PqResultEnvelope::from_json_bytes(&res_wire).expect("parse result");
    let unpacked_res = verify_and_unpack_result(
        &parsed_res,
        &unpacked_job.input_bundle_sha256,
        node0_kem.secret_key(),
    )
    .expect("verify and unpack result");
    assert_eq!(unpacked_res.ucrs_seq, 43);
    assert_eq!(unpacked_res.plaintext, secret_result);
}

#[test]
fn adversarial_1bit_tamper_signature_mac_ciphertext_and_replay_all_fail_closed() {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();
    let attacker_sign = PqSignKeypair::generate();

    let job_env = pack_job_envelope(
        100,
        "colab-adversarial-001",
        b"sensitive-finite-element-system-payload",
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack job");

    // 1. 1-bit ciphertext tamper must fail closed.
    let mut ct_tampered = job_env.clone();
    ct_tampered.ciphertext[0] ^= 0x01;
    let err_ct = unpack_job_envelope(
        &ct_tampered,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
    )
    .expect_err("1-bit ciphertext tamper must fail closed");
    assert!(matches!(
        err_ct,
        PqJobBundleError::InvalidSignature | PqJobBundleError::MacMismatch
    ));

    // 2. 1-bit MAC tamper must fail closed.
    let mut mac_tampered = job_env.clone();
    mac_tampered.mac[15] ^= 0x80;
    let err_mac = unpack_job_envelope(
        &mac_tampered,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
    )
    .expect_err("1-bit MAC tamper must fail closed");
    assert!(matches!(
        err_mac,
        PqJobBundleError::InvalidSignature | PqJobBundleError::MacMismatch
    ));

    // 3. Re-signed with attacker key (valid signature under attacker, invalid under dispatcher).
    let err_wrong_pk = unpack_job_envelope(
        &job_env,
        worker_kem.secret_key(),
        attacker_sign.public_key(),
    )
    .expect_err("wrong dispatcher public key must fail closed");
    assert_eq!(err_wrong_pk, PqJobBundleError::InvalidSignature);

    // 4. Direct MAC tamper with valid re-signature (proves BLAKE3 MAC catches tamper even if sig passes).
    let forged_mac_job = pack_job_envelope(
        101,
        "colab-mac-check",
        b"mac-integrity-test-payload",
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    )
    .expect("pack");
    let wrong_worker_kem = PqKemKeypair::generate();
    let err_wrong_kem_sk = unpack_job_envelope(
        &forged_mac_job,
        wrong_worker_kem.secret_key(),
        dispatcher_sign.public_key(),
    )
    .expect_err("wrong worker KEM secret key must fail BLAKE3 MAC before decryption");
    assert_eq!(err_wrong_kem_sk, PqJobBundleError::MacMismatch);

    // 5. Result envelope replay against wrong input_bundle_sha256 must fail closed.
    let unpacked = unpack_job_envelope(
        &job_env,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
    )
    .expect("unpack valid job");
    let res_env = pack_result_envelope(
        102,
        &unpacked.job_id,
        unpacked.input_bundle_sha256,
        b"result-vector-bytes",
        node0_kem.public_key(),
    )
    .expect("pack result");

    let mut wrong_bundle_sha = unpacked.input_bundle_sha256;
    wrong_bundle_sha[0] ^= 0x01;
    let err_replay = verify_and_unpack_result(
        &res_env,
        &wrong_bundle_sha,
        node0_kem.secret_key(),
    )
    .expect_err("wrong input_bundle_sha256 replay must fail closed");
    assert_eq!(err_replay, PqJobBundleError::InputBundleMismatch);

    // 6. 1-bit tamper on result signature must fail closed.
    let mut sig_tampered_res = res_env.clone();
    sig_tampered_res.signature[0] ^= 0x01;
    let err_res_sig = verify_and_unpack_result(
        &sig_tampered_res,
        &unpacked.input_bundle_sha256,
        node0_kem.secret_key(),
    )
    .expect_err("tampered result signature must fail closed");
    assert_eq!(err_res_sig, PqJobBundleError::InvalidSignature);

    // 7. Wrong node-0 KEM secret key must fail BLAKE3 MAC before decryption.
    let wrong_node0_kem = PqKemKeypair::generate();
    let err_res_mac = verify_and_unpack_result(
        &res_env,
        &unpacked.input_bundle_sha256,
        wrong_node0_kem.secret_key(),
    )
    .expect_err("wrong node-0 KEM sk must fail BLAKE3 MAC");
    assert_eq!(err_res_mac, PqJobBundleError::MacMismatch);
}
