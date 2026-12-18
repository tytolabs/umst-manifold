// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! PQ-signed, hash-chained bench frames and deliverables (`PQ-SIGNED-HASH-CHAINED-BENCH-FRAMES`).
//!
//! Defines [`SignedFrame<T>`], [`FrameChainWriter`], [`VerifiedChain<T>`], and [`verify_chain`]
//! in the canonical `umst-math::crypto` home using BLAKE3-256 content-addressing digests,
//! [`SuiteId`] wire tags, and FIPS 204 ML-DSA-65 signatures.

use thiserror::Error;

use crate::crypto::sig::ml_dsa_65;
use crate::crypto::suite::SuiteId;

const GENESIS_DOMAIN: &[u8] = b"umst-math/signed-frame/v1/genesis";
const PAYLOAD_DOMAIN: &[u8] = b"umst-math/signed-frame/v1/payload";
const FRAME_DOMAIN: &[u8] = b"umst-math/signed-frame/v1/frame";

/// Fixed-size 32-byte content-addressing digest (BLAKE3-256).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FrameDigest(pub [u8; 32]);

impl FrameDigest {
    /// Genesis predecessor digest for frame `ucrs_seq == 1`.
    #[must_use]
    pub fn genesis() -> Self {
        Self(*blake3::hash(GENESIS_DOMAIN).as_bytes())
    }

    /// Domain-separated payload digest.
    #[must_use]
    pub fn of_payload(bytes: &[u8]) -> Self {
        let mut h = blake3::Hasher::new();
        h.update(PAYLOAD_DOMAIN);
        h.update(&(bytes.len() as u64).to_be_bytes());
        h.update(bytes);
        Self(*h.finalize().as_bytes())
    }

    /// Canonical frame link digest over `(prev_digest, ucrs_seq, suite_id, payload_digest)`.
    #[must_use]
    pub fn of_frame_link(
        prev_digest: Self,
        ucrs_seq: u64,
        suite_id: SuiteId,
        payload_digest: Self,
    ) -> Self {
        let mut h = blake3::Hasher::new();
        h.update(FRAME_DOMAIN);
        h.update(&prev_digest.0);
        h.update(&ucrs_seq.to_be_bytes());
        h.update(&(suite_id as u16).to_be_bytes());
        h.update(&payload_digest.0);
        Self(*h.finalize().as_bytes())
    }
}

/// One signed, hash-chained frame carrying payload `T`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedFrame<T> {
    /// Typed frame payload (bench frame or client deliverable).
    pub payload: T,
    /// Fixed-size 32-byte digest of `payload`.
    pub payload_digest: FrameDigest,
    /// Link digest of the previous frame (or [`FrameDigest::genesis`] for frame 0).
    pub prev_digest: FrameDigest,
    /// Strictly consecutive UCRS sequence number (`1, 2, 3, ...`, `coordination.wireNext_iterate`).
    pub ucrs_seq: u64,
    /// Wire PQ suite tag (`FORMAL-PQ-SUITE-ID-TYPED-ON-EVERY-WIRE-ROW`).
    pub suite_id: SuiteId,
    /// PQ signature bytes over the canonical frame link digest.
    pub signature: Vec<u8>,
}

impl<T> SignedFrame<T> {
    /// Canonical link digest of this frame (used as `prev_digest` by the next frame and signed).
    #[must_use]
    pub fn link_digest(&self) -> FrameDigest {
        FrameDigest::of_frame_link(
            self.prev_digest,
            self.ucrs_seq,
            self.suite_id,
            self.payload_digest,
        )
    }
}

/// Typed refusals returned by [`FrameChainWriter`] and [`verify_chain`].
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FrameChainRefusal {
    /// Chain contained zero frames.
    #[error("signed frame chain is empty")]
    EmptyChain,
    /// Frame `index` did not chain to the previous frame's link digest.
    #[error("chain link broken at frame {index}")]
    ChainBroken {
        /// Zero-based index of the broken frame.
        index: usize,
    },
    /// Frame sequence number violated `next = prev + 1` (`coordination.wireNext_iterate`).
    #[error("sequence gap: expected {expected}, got {got}")]
    SeqGap {
        /// Expected consecutive sequence number.
        expected: u64,
        /// Observed sequence number.
        got: u64,
    },
    /// Frame payload bytes did not match `payload_digest`.
    #[error("payload digest mismatch at frame {index}")]
    DigestMismatch {
        /// Zero-based index of the tampered frame.
        index: usize,
    },
    /// Signature was missing, corrupt, or created by a foreign key.
    #[error("bad PQ signature at frame {index}")]
    BadSignature {
        /// Zero-based index of the frame with an invalid signature.
        index: usize,
    },
    /// Underlying PQ signer failed.
    #[error("PQ signing failed: {0}")]
    SigningFailed(String),
}

/// Stateful writer appending PQ-signed, hash-chained frames.
#[derive(Debug, Clone)]
pub struct FrameChainWriter {
    pk: Vec<u8>,
    sk: Vec<u8>,
    suite_id: SuiteId,
    prev_digest: FrameDigest,
    next_seq: u64,
}

impl FrameChainWriter {
    /// Construct a writer with a freshly generated ML-DSA-65 keypair at genesis (`next_seq = 1`).
    #[must_use]
    pub fn generate(suite_id: SuiteId) -> Self {
        let (pk, sk) = ml_dsa_65::keypair_bytes();
        Self {
            pk,
            sk,
            suite_id,
            prev_digest: FrameDigest::genesis(),
            next_seq: 1,
        }
    }

    /// Public verification key bytes for this chain writer.
    #[must_use]
    pub fn public_key(&self) -> &[u8] {
        &self.pk
    }

    /// Append and sign `payload`, advancing `prev_digest` and `next_seq` by one.
    ///
    /// # Errors
    /// Returns [`FrameChainRefusal::SigningFailed`] if ML-DSA signing fails.
    pub fn append<T, F>(
        &mut self,
        payload: T,
        encode: F,
    ) -> Result<SignedFrame<T>, FrameChainRefusal>
    where
        F: Fn(&T) -> Vec<u8>,
    {
        let payload_bytes = encode(&payload);
        let payload_digest = FrameDigest::of_payload(&payload_bytes);
        let ucrs_seq = self.next_seq;
        let prev_digest = self.prev_digest;
        let link = FrameDigest::of_frame_link(prev_digest, ucrs_seq, self.suite_id, payload_digest);
        let signature = ml_dsa_65::sign(&link.0, &self.sk, &self.pk)
            .map_err(|e| FrameChainRefusal::SigningFailed(format!("{e:?}")))?;

        self.prev_digest = link;
        self.next_seq = self.next_seq.saturating_add(1);

        Ok(SignedFrame {
            payload,
            payload_digest,
            prev_digest,
            ucrs_seq,
            suite_id: self.suite_id,
            signature,
        })
    }
}

/// A verified sequence of [`SignedFrame<T>`] together with its head link digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedChain<T> {
    /// Verified frames in sequence order.
    pub frames: Vec<SignedFrame<T>>,
    /// Link digest of the final verified frame.
    pub head_digest: FrameDigest,
}

/// Verify an entire chain of [`SignedFrame<T>`] against `pk` starting from genesis (`seq = 1`).
///
/// # Errors
/// Returns [`FrameChainRefusal::EmptyChain`], [`FrameChainRefusal::ChainBroken`],
/// [`FrameChainRefusal::SeqGap`], [`FrameChainRefusal::DigestMismatch`], or
/// [`FrameChainRefusal::BadSignature`].
pub fn verify_chain<T, F>(
    frames: Vec<SignedFrame<T>>,
    pk: &[u8],
    encode: F,
) -> Result<VerifiedChain<T>, FrameChainRefusal>
where
    F: Fn(&T) -> Vec<u8>,
{
    if frames.is_empty() {
        return Err(FrameChainRefusal::EmptyChain);
    }

    let mut expected_prev = FrameDigest::genesis();
    let mut expected_seq = 1_u64;

    for (index, frame) in frames.iter().enumerate() {
        if frame.prev_digest != expected_prev {
            return Err(FrameChainRefusal::ChainBroken { index });
        }
        if frame.ucrs_seq != expected_seq {
            return Err(FrameChainRefusal::SeqGap {
                expected: expected_seq,
                got: frame.ucrs_seq,
            });
        }
        let recomputed_payload = FrameDigest::of_payload(&encode(&frame.payload));
        if recomputed_payload != frame.payload_digest {
            return Err(FrameChainRefusal::DigestMismatch { index });
        }
        let link = frame.link_digest();
        if frame.signature.is_empty() || ml_dsa_65::verify(&frame.signature, &link.0, pk).is_err() {
            return Err(FrameChainRefusal::BadSignature { index });
        }
        expected_prev = link;
        expected_seq = expected_seq.saturating_add(1);
    }

    Ok(VerifiedChain {
        frames,
        head_digest: expected_prev,
    })
}
