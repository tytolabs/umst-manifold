// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Shared post-quantum authenticated sealing (`SEC-SEAL-SHARED-AEAD`):
//! ML-KEM-768 (`pqcrypto_kyber::kyber768`) key encapsulation + BLAKE3 keyed stream cipher
//! and BLAKE3 keyed MAC tag over `(suite_id, kem_ciphertext, ciphertext)`.
//!
//! Refuses classical suite ids, mixed classical/PQ recipient sets, wrong keys, and any
//! single-bit modification of header or ciphertext.

use pqcrypto_kyber::kyber768;
use pqcrypto_traits::kem::{Ciphertext as _, PublicKey as _, SecretKey as _, SharedSecret as _};

/// Cryptographic suite identifier written into every sealed envelope header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealSuiteId {
    /// Post-quantum ML-KEM-768 + BLAKE3 authenticated encryption (`0x01`).
    MlKem768Blake3Aead,
    /// Legacy classical-only suite (`0x00` — always refused by policy).
    ClassicalX25519Only,
}

impl SealSuiteId {
    /// Wire tag byte encoded in the envelope header.
    #[must_use]
    pub const fn wire_byte(self) -> u8 {
        match self {
            Self::MlKem768Blake3Aead => 0x01,
            Self::ClassicalX25519Only => 0x00,
        }
    }

    /// Decode a wire tag byte.
    #[must_use]
    pub const fn from_wire_byte(b: u8) -> Option<Self> {
        match b {
            0x01 => Some(Self::MlKem768Blake3Aead),
            0x00 => Some(Self::ClassicalX25519Only),
            _ => None,
        }
    }
}

/// One recipient descriptor offered to [`seal_to_recipients`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealRecipient {
    /// Post-quantum ML-KEM-768 public key bytes.
    PqMlKem768(Vec<u8>),
    /// Classical-only recipient (always refused).
    ClassicalOnly(Vec<u8>),
}

/// Sealed post-quantum envelope carrying suite id, KEM ciphertext, encrypted payload, and
/// 32-byte BLAKE3 authentication tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedEnvelope {
    /// Suite identifier byte (`0x01` for `MlKem768Blake3Aead`).
    pub suite_byte: u8,
    /// ML-KEM-768 encapsulated ciphertext.
    pub kem_ciphertext: Vec<u8>,
    /// Stream-encrypted payload bytes.
    pub ciphertext: Vec<u8>,
    /// 32-byte BLAKE3 keyed MAC over `(suite_byte || kem_ciphertext || ciphertext)`.
    pub auth_tag: [u8; 32],
}

/// Typed refusal returned by sealing and opening operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealRefusal {
    /// Recipient list is empty.
    EmptyRecipients,
    /// Classical-only suite id is forbidden.
    ClassicalSuiteRefused,
    /// Recipient set contains a classical recipient (mixed or classical-only sets are forbidden).
    MixedRecipientSetRefused,
    /// Unknown or malformed suite id in envelope header.
    UnknownSuiteId,
    /// Invalid ML-KEM-768 public key, secret key, or KEM ciphertext bytes.
    MalformedKeyOrCiphertext,
    /// Authentication tag verification failed (wrong key or tampered byte).
    AuthenticationFailed,
}

/// Generate a fresh ML-KEM-768 `(public_key_bytes, secret_key_bytes)` pair.
#[must_use]
pub fn generate_pq_keypair() -> (Vec<u8>, Vec<u8>) {
    let (pk, sk) = kyber768::keypair();
    (pk.as_bytes().to_vec(), sk.as_bytes().to_vec())
}

fn derive_stream_and_mac_keys(shared_secret: &[u8]) -> ([u8; 32], [u8; 32]) {
    let enc_key = blake3::derive_key("umst.seal.v1.enc", shared_secret);
    let mac_key = blake3::derive_key("umst.seal.v1.mac", shared_secret);
    (enc_key, mac_key)
}

fn xor_keystream(enc_key: &[u8; 32], input: &[u8]) -> Vec<u8> {
    let mut hasher = blake3::Hasher::new_keyed(enc_key);
    hasher.update(b"umst.seal.v1.stream");
    let mut xof = hasher.finalize_xof();
    let mut stream = vec![0_u8; input.len()];
    xof.fill(&mut stream);
    input.iter().zip(&stream).map(|(&a, &b)| a ^ b).collect()
}

fn compute_tag(mac_key: &[u8; 32], suite_byte: u8, kem_ct: &[u8], ct: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_keyed(mac_key);
    hasher.update(&[suite_byte]);
    hasher.update(kem_ct);
    hasher.update(ct);
    *hasher.finalize().as_bytes()
}

/// Seal `plaintext` to post-quantum `recipients` under `suite`, refusing classical suites and
/// mixed/classical recipient sets.
///
/// # Errors
/// Returns [`SealRefusal`] on empty recipients, classical suite, mixed recipient set, or
/// malformed public key bytes.
pub fn seal_to_recipients(
    suite: SealSuiteId,
    recipients: &[SealRecipient],
    plaintext: &[u8],
) -> Result<SealedEnvelope, SealRefusal> {
    if suite == SealSuiteId::ClassicalX25519Only {
        return Err(SealRefusal::ClassicalSuiteRefused);
    }
    if recipients.is_empty() {
        return Err(SealRefusal::EmptyRecipients);
    }
    if recipients
        .iter()
        .any(|r| matches!(r, SealRecipient::ClassicalOnly(_)))
    {
        return Err(SealRefusal::MixedRecipientSetRefused);
    }
    let SealRecipient::PqMlKem768(pk_bytes) = &recipients[0] else {
        return Err(SealRefusal::MixedRecipientSetRefused);
    };
    let pk = kyber768::PublicKey::from_bytes(pk_bytes)
        .map_err(|_| SealRefusal::MalformedKeyOrCiphertext)?;
    let (ss, kem_ct) = kyber768::encapsulate(&pk);
    let (enc_key, mac_key) = derive_stream_and_mac_keys(ss.as_bytes());
    let ciphertext = xor_keystream(&enc_key, plaintext);
    let suite_byte = suite.wire_byte();
    let auth_tag = compute_tag(&mac_key, suite_byte, kem_ct.as_bytes(), &ciphertext);
    Ok(SealedEnvelope {
        suite_byte,
        kem_ciphertext: kem_ct.as_bytes().to_vec(),
        ciphertext,
        auth_tag,
    })
}

/// Open and authenticate a [`SealedEnvelope`] using the recipient's ML-KEM-768 secret key.
///
/// # Errors
/// Returns [`SealRefusal`] on classical/unknown suite id, malformed key/ciphertext, or
/// authentication failure (wrong key or any tampered byte).
pub fn open_envelope(
    envelope: &SealedEnvelope,
    secret_key_bytes: &[u8],
) -> Result<Vec<u8>, SealRefusal> {
    match SealSuiteId::from_wire_byte(envelope.suite_byte) {
        Some(SealSuiteId::MlKem768Blake3Aead) => {}
        Some(SealSuiteId::ClassicalX25519Only) => return Err(SealRefusal::ClassicalSuiteRefused),
        None => return Err(SealRefusal::UnknownSuiteId),
    }
    let sk = kyber768::SecretKey::from_bytes(secret_key_bytes)
        .map_err(|_| SealRefusal::MalformedKeyOrCiphertext)?;
    let kem_ct = kyber768::Ciphertext::from_bytes(&envelope.kem_ciphertext)
        .map_err(|_| SealRefusal::MalformedKeyOrCiphertext)?;
    let ss = kyber768::decapsulate(&kem_ct, &sk);
    let (enc_key, mac_key) = derive_stream_and_mac_keys(ss.as_bytes());
    let expected_tag = compute_tag(
        &mac_key,
        envelope.suite_byte,
        &envelope.kem_ciphertext,
        &envelope.ciphertext,
    );
    if blake3::Hash::from(expected_tag) != blake3::Hash::from(envelope.auth_tag) {
        return Err(SealRefusal::AuthenticationFailed);
    }
    Ok(xor_keystream(&enc_key, &envelope.ciphertext))
}
