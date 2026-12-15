// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Production binary wiring `umst_math::pq_job_bundle` (`P53`) for end-to-end PQ Level-5
//! job & result envelope round-trip self-check.

#![forbid(unsafe_code)]

use umst_math::pq_job_bundle::{
    pack_job_envelope, pack_result_envelope, unpack_job_envelope, verify_and_unpack_result,
    PqJobEnvelope, PqKemKeypair, PqResultEnvelope, PqSignKeypair,
};

fn main() -> std::process::ExitCode {
    let node0_kem = PqKemKeypair::generate();
    let worker_kem = PqKemKeypair::generate();
    let dispatcher_sign = PqSignKeypair::generate();

    let job_payload = b"umst-m-colab-p53-smoke-job";
    let job_env = match pack_job_envelope(
        1,
        "p53-smoke-job",
        job_payload,
        worker_kem.public_key(),
        dispatcher_sign.secret_key(),
    ) {
        Ok(env) => env,
        Err(e) => {
            eprintln!("pq_job_envelope_check: pack job failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };

    let job_wire = match job_env.to_json_bytes() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("pq_job_envelope_check: serialize job failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let parsed_job = match PqJobEnvelope::from_json_bytes(&job_wire) {
        Ok(env) => env,
        Err(e) => {
            eprintln!("pq_job_envelope_check: parse job failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };

    let unpacked_job = match unpack_job_envelope(
        &parsed_job,
        worker_kem.secret_key(),
        dispatcher_sign.public_key(),
    ) {
        Ok(u) => u,
        Err(e) => {
            eprintln!("pq_job_envelope_check: unpack job failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };

    let res_env = match pack_result_envelope(
        2,
        &unpacked_job.job_id,
        unpacked_job.input_bundle_sha256,
        b"umst-m-colab-p53-smoke-result",
        node0_kem.public_key(),
    ) {
        Ok(env) => env,
        Err(e) => {
            eprintln!("pq_job_envelope_check: pack result failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };

    let res_wire = match res_env.to_json_bytes() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("pq_job_envelope_check: serialize result failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let parsed_res = match PqResultEnvelope::from_json_bytes(&res_wire) {
        Ok(env) => env,
        Err(e) => {
            eprintln!("pq_job_envelope_check: parse result failed: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };

    match verify_and_unpack_result(
        &parsed_res,
        &unpacked_job.input_bundle_sha256,
        node0_kem.secret_key(),
    ) {
        Ok(res) => {
            println!(
                "PQ-JOB-ENVELOPE-OK\tjob_id={}\tucrs_seq={}\tresult_bytes={}",
                res.job_id,
                res.ucrs_seq,
                res.plaintext.len()
            );
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("pq_job_envelope_check: verify result failed: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
