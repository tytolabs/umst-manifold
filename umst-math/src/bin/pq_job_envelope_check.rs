// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Production binary wiring `umst_math::pq_job_bundle` (`P53`) for end-to-end PQ Level-5
//! job & result envelope round-trip self-check.

#![forbid(unsafe_code)]

use umst_math::crypto::suite::SuiteId;
use umst_math::exact::Rational;
use umst_math::manifold::msdf::{
    check_two_to_one_balance, coarsen_by_mix, HangingFaceMortar, MsdfNode, MsdfRefusal,
    RefinementCriterion,
};
use umst_math::manifold::multichannel::MaterialChannelId;
use umst_math::manifold::ResolutionLevel;
use umst_math::pq_job_bundle::{
    pack_job_envelope, pack_result_envelope, unpack_job_envelope, verify_and_unpack_result,
    PqJobEnvelope, PqKemKeypair, PqResultEnvelope, PqSignKeypair,
};
use umst_math::{
    verify_chain, FrameChainRefusal, FrameChainWriter, FrameDigest, SignedFrame, VerifiedChain,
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
            let mut chain_writer = FrameChainWriter::generate(SuiteId::MlDsa65);
            let frame: SignedFrame<Vec<u8>> = match chain_writer.append(res.plaintext.clone(), Clone::clone) {
                Ok(f) => f,
                Err(e @ FrameChainRefusal::SigningFailed(_)) => {
                    eprintln!("pq_job_envelope_check: signed frame failed: {e}");
                    return std::process::ExitCode::FAILURE;
                }
                Err(e) => {
                    eprintln!("pq_job_envelope_check: signed frame failed: {e}");
                    return std::process::ExitCode::FAILURE;
                }
            };
            let verified: VerifiedChain<Vec<u8>> =
                match verify_chain(vec![frame], chain_writer.public_key(), Clone::clone) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("pq_job_envelope_check: chain verify failed: {e}");
                        return std::process::ExitCode::FAILURE;
                    }
                };
            let _head: FrameDigest = verified.head_digest;

            let node = MsdfNode {
                level: ResolutionLevel { bits: 2 },
                distance: Rational::int(1),
                half_extent: Rational::int(2),
                material: MaterialChannelId(1),
                volume_fraction: Rational::int(1),
                residual_marked: false,
            };
            let crit = node
                .needs_refinement(Rational::int(1), Rational::int(1))
                .ok()
                .flatten();
            let _is_iface = crit == Some(RefinementCriterion::InterfaceBox);
            let parent = coarsen_by_mix(&vec![node; 8]).map_err(|e: MsdfRefusal| e.to_string());
            let bal_ok = check_two_to_one_balance(&[(
                ResolutionLevel { bits: 1 },
                ResolutionLevel { bits: 2 },
            )])
            .is_ok();
            let mortar = HangingFaceMortar {
                parent_flux: Rational::int(4),
                child_fluxes: [
                    Rational::int(1),
                    Rational::int(1),
                    Rational::int(1),
                    Rational::int(1),
                ],
            };
            let flux_ok = mortar.verify_conservation().is_ok();

            println!(
                "PQ-JOB-ENVELOPE-OK\tjob_id={}\tucrs_seq={}\tresult_bytes={}\tchain_frames={}\tmsdf_parent_ok={}\tbal={bal_ok}\tflux={flux_ok}",
                res.job_id,
                res.ucrs_seq,
                res.plaintext.len(),
                verified.frames.len(),
                parent.is_ok(),
            );
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("pq_job_envelope_check: verify result failed: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
