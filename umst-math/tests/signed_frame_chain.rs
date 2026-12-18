// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Signed frame chain tests.

use umst_math::crypto::suite::SuiteId;
use umst_math::{
    verify_chain, FrameChainRefusal, FrameChainWriter, FrameDigest, SignedFrame, VerifiedChain,
};

fn encode_str(s: &String) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn build_fixture_chain() -> (Vec<SignedFrame<String>>, Vec<u8>) {
    let mut writer = FrameChainWriter::generate(SuiteId::MlDsa65);
    let f1 = writer
        .append("drop-rig-frame-1".to_owned(), encode_str)
        .expect("f1");
    let f2 = writer
        .append("acoustic-frame-2".to_owned(), encode_str)
        .expect("f2");
    let f3 = writer
        .append("deliverable-3".to_owned(), encode_str)
        .expect("f3");
    (vec![f1, f2, f3], writer.public_key().to_vec())
}

#[test]
fn generated_chain_verifies_and_every_planted_fault_is_refused_typed() {
    let (chain, pk) = build_fixture_chain();
    let verified: VerifiedChain<String> =
        verify_chain(chain.clone(), &pk, encode_str).expect("valid chain verifies");
    assert_eq!(verified.frames.len(), 3);
    assert_eq!(verified.head_digest, chain[2].link_digest());

    // 1. Broken chain link.
    let mut broken = chain.clone();
    broken[1].prev_digest = FrameDigest([0xAA; 32]);
    assert_eq!(
        verify_chain(broken, &pk, encode_str),
        Err(FrameChainRefusal::ChainBroken { index: 1 })
    );

    // 2. Sequence gap (wireNext_iterate).
    let mut gapped = chain.clone();
    gapped[1].ucrs_seq = 5;
    assert_eq!(
        verify_chain(gapped, &pk, encode_str),
        Err(FrameChainRefusal::SeqGap {
            expected: 2,
            got: 5,
        })
    );

    // 3. Tampered payload digest mismatch.
    let mut tampered = chain.clone();
    tampered[2].payload = "tampered-deliverable".to_owned();
    assert_eq!(
        verify_chain(tampered, &pk, encode_str),
        Err(FrameChainRefusal::DigestMismatch { index: 2 })
    );

    // 4. Missing or foreign signature.
    let mut unsigned = chain.clone();
    unsigned[0].signature.clear();
    assert_eq!(
        verify_chain(unsigned, &pk, encode_str),
        Err(FrameChainRefusal::BadSignature { index: 0 })
    );

    let foreign_writer = FrameChainWriter::generate(SuiteId::MlDsa65);
    assert_eq!(
        verify_chain(chain, foreign_writer.public_key(), encode_str),
        Err(FrameChainRefusal::BadSignature { index: 0 })
    );
}
