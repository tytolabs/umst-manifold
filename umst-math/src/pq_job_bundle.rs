// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P53` — Zero-New-Crate Post-Quantum Level-5 Job & Result Cryptographic Envelope.
//!
//! Provides authenticated, anti-replay confidentiality and authenticity for remote compute jobs:
//! - **Confidentiality:** NIST Level-5 `ML-KEM-1024` (`pqcrypto_kyber::kyber1024`) key
//!   encapsulation + `BLAKE3` domain-separated `enc_key` / `mac_key` derivation + `BLAKE3`
//!   keyed XOF stream cipher + constant-time-verified 32-byte `BLAKE3` keyed MAC
//!   (Encrypt-then-MAC; refuses any 1-bit tamper before decryption).
//! - **Authenticity & Anti-Replay:** `ML-DSA-65` (`pqcrypto_dilithium::dilithium3`) detached
//!   signatures bound to `UCRS` logical sequence numbers and exact `SHA-256` payload/bundle
//!   commitments. Result envelopes generate a fresh **ephemeral per-job `ML-DSA-65` keypair**
//!   (never a long-lived root key) and scrub temporary secret key material in safe Rust
//!   (`for b in buf` zeroing + `std::hint::black_box` + `compiler_fence(SeqCst)`).

#![forbid(unsafe_code)]

use std::fmt;
use std::hint::black_box;
use std::sync::atomic::{compiler_fence, Ordering};

use pqcrypto_dilithium::dilithium3;
use pqcrypto_kyber::kyber1024;
use pqcrypto_traits::kem::{
    Ciphertext as KemCiphertextTrait, PublicKey as KemPublicKeyTrait,
    SecretKey as KemSecretKeyTrait, SharedSecret as KemSharedSecretTrait,
};
use pqcrypto_traits::sign::{
    DetachedSignature as DetachedSigTrait, PublicKey as SignPublicKeyTrait,
    SecretKey as SignSecretKeyTrait,
};
use sha2::{Digest, Sha256};

/// Schema identifier for serialized PQ job envelopes.
pub const PQ_JOB_ENVELOPE_SCHEMA: &str = "umst_pq_job_envelope_v1";

/// Schema identifier for serialized PQ result envelopes.
pub const PQ_RESULT_ENVELOPE_SCHEMA: &str = "umst_pq_result_envelope_v1";

/// `ML-KEM-1024` (`kyber1024`) public key byte length.
pub const ML_KEM_1024_PUBLIC_KEY_BYTES: usize = kyber1024::public_key_bytes();

/// `ML-KEM-1024` (`kyber1024`) secret key byte length.
pub const ML_KEM_1024_SECRET_KEY_BYTES: usize = kyber1024::secret_key_bytes();

/// `ML-KEM-1024` (`kyber1024`) ciphertext byte length.
pub const ML_KEM_1024_CIPHERTEXT_BYTES: usize = kyber1024::ciphertext_bytes();

/// `ML-KEM-1024` (`kyber1024`) shared secret byte length.
pub const ML_KEM_1024_SHARED_SECRET_BYTES: usize = kyber1024::shared_secret_bytes();

/// `ML-DSA-65` (`dilithium3`) public key byte length.
pub const ML_DSA_65_PUBLIC_KEY_BYTES: usize = dilithium3::public_key_bytes();

/// `ML-DSA-65` (`dilithium3`) secret key byte length.
pub const ML_DSA_65_SECRET_KEY_BYTES: usize = dilithium3::secret_key_bytes();

/// `ML-DSA-65` (`dilithium3`) detached signature byte length.
pub const ML_DSA_65_SIGNATURE_BYTES: usize = dilithium3::signature_bytes();

const ENC_KEY_CONTEXT: &str = "umst-m-colab-p53-ml-kem-1024-blake3-xof-enc-v1";
const MAC_KEY_CONTEXT: &str = "umst-m-colab-p53-ml-kem-1024-blake3-keyed-mac-v1";
const JOB_SIG_DOMAIN: &[u8] = b"UMST-P53-JOB-ENVELOPE-SIG-V1";
const RESULT_SIG_DOMAIN: &[u8] = b"UMST-P53-RESULT-ENVELOPE-SIG-V1";
const BUNDLE_HASH_DOMAIN: &[u8] = b"UMST-P53-JOB-BUNDLE-SHA256-V1";

/// Typed fail-closed error for PQ Level-5 job and result envelopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PqJobBundleError {
    /// Required metadata (`ucrs_seq == 0`, empty `job_id`, or unknown schema) was invalid.
    InvalidMetadata(&'static str),
    /// Public key, secret key, ciphertext, or signature had malformed length or encoding.
    MalformedCryptoMaterial(&'static str),
    /// `ML-DSA-65` detached signature verification failed.
    InvalidSignature,
    /// Constant-time `BLAKE3` keyed MAC verification failed (detected prior to decryption).
    MacMismatch,
    /// Decrypted payload `SHA-256` did not match the signed envelope commitment.
    PayloadDigestMismatch,
    /// Result envelope `input_bundle_sha256` did not match the expected job bundle digest.
    InputBundleMismatch,
    /// JSON or hex serialization/deserialization failed.
    WireEncoding(String),
}

impl fmt::Display for PqJobBundleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMetadata(msg) => write!(f, "invalid PQ bundle metadata: {msg}"),
            Self::MalformedCryptoMaterial(msg) => write!(f, "malformed PQ crypto material: {msg}"),
            Self::InvalidSignature => write!(f, "ML-DSA-65 detached signature verification failed"),
            Self::MacMismatch => write!(f, "BLAKE3 keyed MAC verification failed"),
            Self::PayloadDigestMismatch => {
                write!(f, "decrypted payload SHA-256 mismatched signed commitment")
            }
            Self::InputBundleMismatch => {
                write!(f, "result input_bundle_sha256 mismatched expected job bundle")
            }
            Self::WireEncoding(msg) => write!(f, "PQ bundle wire encoding error: {msg}"),
        }
    }
}

impl std::error::Error for PqJobBundleError {}

/// Scrub sensitive key material in safe Rust with dead-store-elimination barrier.
fn scrub_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        *b = 0;
    }
    let _ = black_box(&*buf);
    compiler_fence(Ordering::SeqCst);
}

/// Constant-time equality over 32-byte digests/MACs (zero early-exit branches).
fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff: u8 = 0;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    black_box(diff) == 0
}

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(data);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn encode_hex(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex_nibble(b: u8) -> Result<u8, PqJobBundleError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(PqJobBundleError::WireEncoding(
            "invalid hex character".to_string(),
        )),
    }
}

fn decode_hex(s: &str) -> Result<Vec<u8>, PqJobBundleError> {
    let bytes = s.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err(PqJobBundleError::WireEncoding(
            "odd-length hex string".to_string(),
        ));
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0usize;
    while i < bytes.len() {
        let hi = decode_hex_nibble(bytes[i])?;
        let lo = decode_hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Ok(out)
}

fn decode_hex_32(s: &str) -> Result<[u8; 32], PqJobBundleError> {
    let vec = decode_hex(s)?;
    if vec.len() != 32 {
        return Err(PqJobBundleError::WireEncoding(format!(
            "expected 32-byte hex digest, got {} bytes",
            vec.len()
        )));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&vec);
    Ok(out)
}

fn push_len_prefixed(dst: &mut Vec<u8>, slice: &[u8]) {
    dst.extend_from_slice(&(slice.len() as u64).to_le_bytes());
    dst.extend_from_slice(slice);
}

fn compute_keyed_mac(
    mac_key: &[u8; 32],
    associated_data: &[u8],
    kem_ct: &[u8],
    ciphertext: &[u8],
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_keyed(mac_key);
    hasher.update(&(associated_data.len() as u64).to_le_bytes());
    hasher.update(associated_data);
    hasher.update(&(kem_ct.len() as u64).to_le_bytes());
    hasher.update(kem_ct);
    hasher.update(&(ciphertext.len() as u64).to_le_bytes());
    hasher.update(ciphertext);
    *hasher.finalize().as_bytes()
}

type KemEncryptedParts = (Vec<u8>, Vec<u8>, [u8; 32]);

fn encrypt_with_kem(
    recipient_kem_pk: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Result<KemEncryptedParts, PqJobBundleError> {
    let pk = kyber1024::PublicKey::from_bytes(recipient_kem_pk)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-KEM-1024 public key"))?;
    let (ss, ct) = kyber1024::encapsulate(&pk);
    let kem_ct = ct.as_bytes().to_vec();

    let mut ss_buf = [0u8; ML_KEM_1024_SHARED_SECRET_BYTES];
    let ss_bytes = ss.as_bytes();
    if ss_bytes.len() != ML_KEM_1024_SHARED_SECRET_BYTES {
        scrub_bytes(&mut ss_buf);
        return Err(PqJobBundleError::MalformedCryptoMaterial(
            "ML-KEM-1024 shared secret length",
        ));
    }
    ss_buf.copy_from_slice(ss_bytes);

    let mut enc_key = blake3::derive_key(ENC_KEY_CONTEXT, &ss_buf);
    let mut mac_key = blake3::derive_key(MAC_KEY_CONTEXT, &ss_buf);

    let mut xof_hasher = blake3::Hasher::new_keyed(&enc_key);
    xof_hasher.update(&(kem_ct.len() as u64).to_le_bytes());
    xof_hasher.update(&kem_ct);
    xof_hasher.update(&(associated_data.len() as u64).to_le_bytes());
    xof_hasher.update(associated_data);

    let mut keystream = vec![0u8; plaintext.len()];
    xof_hasher.finalize_xof().fill(&mut keystream);

    let mut ciphertext = Vec::with_capacity(plaintext.len());
    for (&p, &k) in plaintext.iter().zip(keystream.iter()) {
        ciphertext.push(p ^ k);
    }

    let mac = compute_keyed_mac(&mac_key, associated_data, &kem_ct, &ciphertext);

    scrub_bytes(&mut keystream);
    scrub_bytes(&mut enc_key);
    scrub_bytes(&mut mac_key);
    scrub_bytes(&mut ss_buf);

    Ok((kem_ct, ciphertext, mac))
}

fn decrypt_with_kem(
    recipient_kem_sk: &[u8],
    associated_data: &[u8],
    kem_ct: &[u8],
    ciphertext: &[u8],
    expected_mac: &[u8; 32],
) -> Result<Vec<u8>, PqJobBundleError> {
    let sk = kyber1024::SecretKey::from_bytes(recipient_kem_sk)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-KEM-1024 secret key"))?;
    let ct = kyber1024::Ciphertext::from_bytes(kem_ct)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-KEM-1024 ciphertext"))?;
    let ss = kyber1024::decapsulate(&ct, &sk);

    let mut ss_buf = [0u8; ML_KEM_1024_SHARED_SECRET_BYTES];
    let ss_bytes = ss.as_bytes();
    if ss_bytes.len() != ML_KEM_1024_SHARED_SECRET_BYTES {
        scrub_bytes(&mut ss_buf);
        return Err(PqJobBundleError::MalformedCryptoMaterial(
            "ML-KEM-1024 shared secret length",
        ));
    }
    ss_buf.copy_from_slice(ss_bytes);

    let mut enc_key = blake3::derive_key(ENC_KEY_CONTEXT, &ss_buf);
    let mut mac_key = blake3::derive_key(MAC_KEY_CONTEXT, &ss_buf);

    // Encrypt-then-MAC: verify constant-time MAC strictly BEFORE decrypting.
    let actual_mac = compute_keyed_mac(&mac_key, associated_data, kem_ct, ciphertext);
    if !ct_eq_32(&actual_mac, expected_mac) {
        scrub_bytes(&mut enc_key);
        scrub_bytes(&mut mac_key);
        scrub_bytes(&mut ss_buf);
        return Err(PqJobBundleError::MacMismatch);
    }

    let mut xof_hasher = blake3::Hasher::new_keyed(&enc_key);
    xof_hasher.update(&(kem_ct.len() as u64).to_le_bytes());
    xof_hasher.update(kem_ct);
    xof_hasher.update(&(associated_data.len() as u64).to_le_bytes());
    xof_hasher.update(associated_data);

    let mut keystream = vec![0u8; ciphertext.len()];
    xof_hasher.finalize_xof().fill(&mut keystream);

    let mut plaintext = Vec::with_capacity(ciphertext.len());
    for (&c, &k) in ciphertext.iter().zip(keystream.iter()) {
        plaintext.push(c ^ k);
    }

    scrub_bytes(&mut keystream);
    scrub_bytes(&mut enc_key);
    scrub_bytes(&mut mac_key);
    scrub_bytes(&mut ss_buf);

    Ok(plaintext)
}

/// `ML-KEM-1024` (`kyber1024`) keypair that scrubs its secret key bytes on [`Drop`].
#[derive(Clone)]
pub struct PqKemKeypair {
    public_key: Vec<u8>,
    secret_key: Vec<u8>,
}

impl PqKemKeypair {
    /// Generate a fresh NIST Level-5 `ML-KEM-1024` keypair.
    #[must_use]
    pub fn generate() -> Self {
        let (pk, sk) = kyber1024::keypair();
        Self {
            public_key: pk.as_bytes().to_vec(),
            secret_key: sk.as_bytes().to_vec(),
        }
    }

    /// Borrow the serialized `ML-KEM-1024` public key bytes.
    #[must_use]
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }

    /// Borrow the serialized `ML-KEM-1024` secret key bytes.
    #[must_use]
    pub fn secret_key(&self) -> &[u8] {
        &self.secret_key
    }
}

impl Drop for PqKemKeypair {
    fn drop(&mut self) {
        scrub_bytes(&mut self.secret_key);
    }
}

/// `ML-DSA-65` (`dilithium3`) signing keypair that scrubs its secret key bytes on [`Drop`].
#[derive(Clone)]
pub struct PqSignKeypair {
    public_key: Vec<u8>,
    secret_key: Vec<u8>,
}

impl PqSignKeypair {
    /// Generate a fresh `ML-DSA-65` signing keypair.
    #[must_use]
    pub fn generate() -> Self {
        let (pk, sk) = dilithium3::keypair();
        Self {
            public_key: pk.as_bytes().to_vec(),
            secret_key: sk.as_bytes().to_vec(),
        }
    }

    /// Borrow the serialized `ML-DSA-65` public key bytes.
    #[must_use]
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }

    /// Borrow the serialized `ML-DSA-65` secret key bytes.
    #[must_use]
    pub fn secret_key(&self) -> &[u8] {
        &self.secret_key
    }
}

impl Drop for PqSignKeypair {
    fn drop(&mut self) {
        scrub_bytes(&mut self.secret_key);
    }
}

/// Authenticated, encrypted PQ Level-5 remote job envelope (`ML-KEM-1024` + `BLAKE3` + `ML-DSA-65`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqJobEnvelope {
    /// Envelope schema identifier (`umst_pq_job_envelope_v1`).
    pub schema: String,
    /// Monotone UCRS logical sequence number binding anti-replay ordering.
    pub ucrs_seq: u64,
    /// Unique job identifier string.
    pub job_id: String,
    /// `SHA-256` commitment of the plaintext job payload.
    pub input_sha256: [u8; 32],
    /// `ML-KEM-1024` encapsulated ciphertext.
    pub kem_ciphertext: Vec<u8>,
    /// `BLAKE3` keyed XOF encrypted job payload.
    pub ciphertext: Vec<u8>,
    /// 32-byte `BLAKE3` keyed MAC over `(associated_data || kem_ciphertext || ciphertext)`.
    pub mac: [u8; 32],
    /// Dispatcher `ML-DSA-65` detached signature over the canonical envelope transcript.
    pub signature: Vec<u8>,
}

impl PqJobEnvelope {
    /// Compute the canonical `SHA-256` digest of this signed job envelope (used to bind results).
    #[must_use]
    pub fn bundle_sha256(&self) -> [u8; 32] {
        let mut buf = Vec::new();
        push_len_prefixed(&mut buf, BUNDLE_HASH_DOMAIN);
        push_len_prefixed(&mut buf, self.schema.as_bytes());
        buf.extend_from_slice(&self.ucrs_seq.to_le_bytes());
        push_len_prefixed(&mut buf, self.job_id.as_bytes());
        buf.extend_from_slice(&self.input_sha256);
        push_len_prefixed(&mut buf, &self.kem_ciphertext);
        push_len_prefixed(&mut buf, &self.ciphertext);
        buf.extend_from_slice(&self.mac);
        push_len_prefixed(&mut buf, &self.signature);
        sha256_bytes(&buf)
    }

    /// Serialize this envelope to canonical JSON bytes (hex-encoded binary fields; zero plaintext).
    ///
    /// # Errors
    ///
    /// Returns [`PqJobBundleError::WireEncoding`] if JSON serialization fails.
    pub fn to_json_bytes(&self) -> Result<Vec<u8>, PqJobBundleError> {
        let obj = serde_json::json!({
            "schema": self.schema,
            "ucrs_seq": self.ucrs_seq,
            "job_id": self.job_id,
            "input_sha256": encode_hex(&self.input_sha256),
            "kem_ciphertext": encode_hex(&self.kem_ciphertext),
            "ciphertext": encode_hex(&self.ciphertext),
            "mac": encode_hex(&self.mac),
            "signature": encode_hex(&self.signature),
        });
        serde_json::to_vec(&obj)
            .map_err(|e| PqJobBundleError::WireEncoding(format!("serialize job envelope: {e}")))
    }

    /// Deserialize a [`PqJobEnvelope`] from canonical JSON bytes.
    ///
    /// # Errors
    ///
    /// Returns [`PqJobBundleError::WireEncoding`] if JSON or hex fields are malformed.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, PqJobBundleError> {
        let v: serde_json::Value = serde_json::from_slice(bytes)
            .map_err(|e| PqJobBundleError::WireEncoding(format!("parse job envelope: {e}")))?;
        let get_str = |k: &str| -> Result<&str, PqJobBundleError> {
            v.get(k)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| PqJobBundleError::WireEncoding(format!("missing string field {k}")))
        };
        let ucrs_seq = v
            .get("ucrs_seq")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| {
                PqJobBundleError::WireEncoding("missing u64 field ucrs_seq".to_string())
            })?;
        Ok(Self {
            schema: get_str("schema")?.to_string(),
            ucrs_seq,
            job_id: get_str("job_id")?.to_string(),
            input_sha256: decode_hex_32(get_str("input_sha256")?)?,
            kem_ciphertext: decode_hex(get_str("kem_ciphertext")?)?,
            ciphertext: decode_hex(get_str("ciphertext")?)?,
            mac: decode_hex_32(get_str("mac")?)?,
            signature: decode_hex(get_str("signature")?)?,
        })
    }
}

/// Verified plaintext job unpacked from a [`PqJobEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackedJob {
    /// UCRS logical sequence number of the job.
    pub ucrs_seq: u64,
    /// Job identifier string.
    pub job_id: String,
    /// Verified `SHA-256` digest of `plaintext`.
    pub input_sha256: [u8; 32],
    /// Canonical `SHA-256` digest of the signed job envelope (to bind the result envelope).
    pub input_bundle_sha256: [u8; 32],
    /// Verified plaintext job payload bytes.
    pub plaintext: Vec<u8>,
}

/// Authenticated, encrypted PQ Level-5 remote result envelope signed by an ephemeral per-job key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqResultEnvelope {
    /// Envelope schema identifier (`umst_pq_result_envelope_v1`).
    pub schema: String,
    /// Monotone UCRS logical sequence number for the result.
    pub ucrs_seq: u64,
    /// Job identifier string.
    pub job_id: String,
    /// Canonical `SHA-256` of the triggering [`PqJobEnvelope`] (anti-replay binding).
    pub input_bundle_sha256: [u8; 32],
    /// `SHA-256` commitment of the plaintext result payload.
    pub output_sha256: [u8; 32],
    /// Fresh ephemeral per-job `ML-DSA-65` public key (never a long-lived root key).
    pub ephemeral_sign_pk: Vec<u8>,
    /// `ML-KEM-1024` encapsulated ciphertext encrypted to `node-0`'s KEM public key.
    pub kem_ciphertext: Vec<u8>,
    /// `BLAKE3` keyed XOF encrypted result payload.
    pub ciphertext: Vec<u8>,
    /// 32-byte `BLAKE3` keyed MAC over `(associated_data || kem_ciphertext || ciphertext)`.
    pub mac: [u8; 32],
    /// Ephemeral `ML-DSA-65` detached signature over the canonical result transcript.
    pub signature: Vec<u8>,
}

impl PqResultEnvelope {
    /// Serialize this result envelope to canonical JSON bytes (zero plaintext leakage).
    ///
    /// # Errors
    ///
    /// Returns [`PqJobBundleError::WireEncoding`] if JSON serialization fails.
    pub fn to_json_bytes(&self) -> Result<Vec<u8>, PqJobBundleError> {
        let obj = serde_json::json!({
            "schema": self.schema,
            "ucrs_seq": self.ucrs_seq,
            "job_id": self.job_id,
            "input_bundle_sha256": encode_hex(&self.input_bundle_sha256),
            "output_sha256": encode_hex(&self.output_sha256),
            "ephemeral_sign_pk": encode_hex(&self.ephemeral_sign_pk),
            "kem_ciphertext": encode_hex(&self.kem_ciphertext),
            "ciphertext": encode_hex(&self.ciphertext),
            "mac": encode_hex(&self.mac),
            "signature": encode_hex(&self.signature),
        });
        serde_json::to_vec(&obj)
            .map_err(|e| PqJobBundleError::WireEncoding(format!("serialize result envelope: {e}")))
    }

    /// Deserialize a [`PqResultEnvelope`] from canonical JSON bytes.
    ///
    /// # Errors
    ///
    /// Returns [`PqJobBundleError::WireEncoding`] if JSON or hex fields are malformed.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, PqJobBundleError> {
        let v: serde_json::Value = serde_json::from_slice(bytes)
            .map_err(|e| PqJobBundleError::WireEncoding(format!("parse result envelope: {e}")))?;
        let get_str = |k: &str| -> Result<&str, PqJobBundleError> {
            v.get(k)
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| PqJobBundleError::WireEncoding(format!("missing string field {k}")))
        };
        let ucrs_seq = v
            .get("ucrs_seq")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| {
                PqJobBundleError::WireEncoding("missing u64 field ucrs_seq".to_string())
            })?;
        Ok(Self {
            schema: get_str("schema")?.to_string(),
            ucrs_seq,
            job_id: get_str("job_id")?.to_string(),
            input_bundle_sha256: decode_hex_32(get_str("input_bundle_sha256")?)?,
            output_sha256: decode_hex_32(get_str("output_sha256")?)?,
            ephemeral_sign_pk: decode_hex(get_str("ephemeral_sign_pk")?)?,
            kem_ciphertext: decode_hex(get_str("kem_ciphertext")?)?,
            ciphertext: decode_hex(get_str("ciphertext")?)?,
            mac: decode_hex_32(get_str("mac")?)?,
            signature: decode_hex(get_str("signature")?)?,
        })
    }
}

/// Verified plaintext result unpacked from a [`PqResultEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackedResult {
    /// UCRS logical sequence number of the result.
    pub ucrs_seq: u64,
    /// Job identifier string.
    pub job_id: String,
    /// Verified `input_bundle_sha256` matching the originating job envelope.
    pub input_bundle_sha256: [u8; 32],
    /// Verified `SHA-256` digest of `plaintext`.
    pub output_sha256: [u8; 32],
    /// Verified plaintext result payload bytes.
    pub plaintext: Vec<u8>,
}

fn job_associated_data(
    schema: &str,
    ucrs_seq: u64,
    job_id: &str,
    input_sha256: &[u8; 32],
) -> Vec<u8> {
    let mut ad = Vec::new();
    push_len_prefixed(&mut ad, schema.as_bytes());
    ad.extend_from_slice(&ucrs_seq.to_le_bytes());
    push_len_prefixed(&mut ad, job_id.as_bytes());
    ad.extend_from_slice(input_sha256);
    ad
}

fn job_signing_transcript(
    schema: &str,
    ucrs_seq: u64,
    job_id: &str,
    input_sha256: &[u8; 32],
    kem_ct: &[u8],
    ciphertext: &[u8],
    mac: &[u8; 32],
) -> Vec<u8> {
    let mut msg = Vec::new();
    push_len_prefixed(&mut msg, JOB_SIG_DOMAIN);
    push_len_prefixed(&mut msg, schema.as_bytes());
    msg.extend_from_slice(&ucrs_seq.to_le_bytes());
    push_len_prefixed(&mut msg, job_id.as_bytes());
    msg.extend_from_slice(input_sha256);
    push_len_prefixed(&mut msg, kem_ct);
    push_len_prefixed(&mut msg, ciphertext);
    msg.extend_from_slice(mac);
    msg
}

fn result_associated_data(
    schema: &str,
    ucrs_seq: u64,
    job_id: &str,
    input_bundle_sha256: &[u8; 32],
    output_sha256: &[u8; 32],
    ephemeral_sign_pk: &[u8],
) -> Vec<u8> {
    let mut ad = Vec::new();
    push_len_prefixed(&mut ad, schema.as_bytes());
    ad.extend_from_slice(&ucrs_seq.to_le_bytes());
    push_len_prefixed(&mut ad, job_id.as_bytes());
    ad.extend_from_slice(input_bundle_sha256);
    ad.extend_from_slice(output_sha256);
    push_len_prefixed(&mut ad, ephemeral_sign_pk);
    ad
}

struct ResultSigningTranscriptInput<'a> {
    schema: &'a str,
    ucrs_seq: u64,
    job_id: &'a str,
    input_bundle_sha256: &'a [u8; 32],
    output_sha256: &'a [u8; 32],
    ephemeral_sign_pk: &'a [u8],
    kem_ct: &'a [u8],
    ciphertext: &'a [u8],
    mac: &'a [u8; 32],
}

fn result_signing_transcript(input: &ResultSigningTranscriptInput<'_>) -> Vec<u8> {
    let mut msg = Vec::new();
    push_len_prefixed(&mut msg, RESULT_SIG_DOMAIN);
    push_len_prefixed(&mut msg, input.schema.as_bytes());
    msg.extend_from_slice(&input.ucrs_seq.to_le_bytes());
    push_len_prefixed(&mut msg, input.job_id.as_bytes());
    msg.extend_from_slice(input.input_bundle_sha256);
    msg.extend_from_slice(input.output_sha256);
    push_len_prefixed(&mut msg, input.ephemeral_sign_pk);
    push_len_prefixed(&mut msg, input.kem_ct);
    push_len_prefixed(&mut msg, input.ciphertext);
    msg.extend_from_slice(input.mac);
    msg
}

/// Encrypt and sign a remote compute job payload into a [`PqJobEnvelope`].
///
/// Uses `ML-KEM-1024` + `BLAKE3` keyed XOF Encrypt-then-MAC for confidentiality and signs
/// `(ucrs_seq, job_id, input_sha256, kem_ct, ciphertext, mac)` with `dispatcher_sign_sk` (`ML-DSA-65`).
///
/// # Errors
///
/// Fails closed if `ucrs_seq == 0`, `job_id` is empty, or any key material is malformed.
pub fn pack_job_envelope(
    ucrs_seq: u64,
    job_id: &str,
    plaintext_job: &[u8],
    worker_kem_pk: &[u8],
    dispatcher_sign_sk: &[u8],
) -> Result<PqJobEnvelope, PqJobBundleError> {
    if ucrs_seq == 0 {
        return Err(PqJobBundleError::InvalidMetadata("ucrs_seq must be > 0"));
    }
    if job_id.trim().is_empty() {
        return Err(PqJobBundleError::InvalidMetadata("job_id must be non-empty"));
    }
    let sk = dilithium3::SecretKey::from_bytes(dispatcher_sign_sk)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-DSA-65 secret key"))?;

    let input_sha256 = sha256_bytes(plaintext_job);
    let ad = job_associated_data(PQ_JOB_ENVELOPE_SCHEMA, ucrs_seq, job_id, &input_sha256);
    let (kem_ciphertext, ciphertext, mac) = encrypt_with_kem(worker_kem_pk, &ad, plaintext_job)?;
    let transcript = job_signing_transcript(
        PQ_JOB_ENVELOPE_SCHEMA,
        ucrs_seq,
        job_id,
        &input_sha256,
        &kem_ciphertext,
        &ciphertext,
        &mac,
    );
    let sig = dilithium3::detached_sign(&transcript, &sk);

    Ok(PqJobEnvelope {
        schema: PQ_JOB_ENVELOPE_SCHEMA.to_string(),
        ucrs_seq,
        job_id: job_id.to_string(),
        input_sha256,
        kem_ciphertext,
        ciphertext,
        mac,
        signature: sig.as_bytes().to_vec(),
    })
}

/// Verify dispatcher `ML-DSA-65` signature, constant-time `BLAKE3` MAC, decrypt in RAM, and
/// verify `SHA-256` payload commitment of a [`PqJobEnvelope`].
///
/// # Errors
///
/// Fails closed on schema mismatch, invalid signature, MAC tamper, or payload digest mismatch.
pub fn unpack_job_envelope(
    envelope: &PqJobEnvelope,
    worker_kem_sk: &[u8],
    dispatcher_sign_pk: &[u8],
) -> Result<UnpackedJob, PqJobBundleError> {
    if envelope.schema != PQ_JOB_ENVELOPE_SCHEMA {
        return Err(PqJobBundleError::InvalidMetadata("unexpected job envelope schema"));
    }
    if envelope.ucrs_seq == 0 {
        return Err(PqJobBundleError::InvalidMetadata("ucrs_seq must be > 0"));
    }
    if envelope.job_id.trim().is_empty() {
        return Err(PqJobBundleError::InvalidMetadata("job_id must be non-empty"));
    }

    let pk = dilithium3::PublicKey::from_bytes(dispatcher_sign_pk)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-DSA-65 public key"))?;
    let sig = dilithium3::DetachedSignature::from_bytes(&envelope.signature)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-DSA-65 signature"))?;

    let transcript = job_signing_transcript(
        &envelope.schema,
        envelope.ucrs_seq,
        &envelope.job_id,
        &envelope.input_sha256,
        &envelope.kem_ciphertext,
        &envelope.ciphertext,
        &envelope.mac,
    );
    dilithium3::verify_detached_signature(&sig, &transcript, &pk)
        .map_err(|_| PqJobBundleError::InvalidSignature)?;

    let ad = job_associated_data(
        &envelope.schema,
        envelope.ucrs_seq,
        &envelope.job_id,
        &envelope.input_sha256,
    );
    let plaintext = decrypt_with_kem(
        worker_kem_sk,
        &ad,
        &envelope.kem_ciphertext,
        &envelope.ciphertext,
        &envelope.mac,
    )?;

    let actual_sha = sha256_bytes(&plaintext);
    if !ct_eq_32(&actual_sha, &envelope.input_sha256) {
        return Err(PqJobBundleError::PayloadDigestMismatch);
    }

    Ok(UnpackedJob {
        ucrs_seq: envelope.ucrs_seq,
        job_id: envelope.job_id.clone(),
        input_sha256: envelope.input_sha256,
        input_bundle_sha256: envelope.bundle_sha256(),
        plaintext,
    })
}

/// Encrypt a compute result back to `node-0`'s `ML-KEM-1024` public key and sign it with a
/// fresh **ephemeral per-job `ML-DSA-65` keypair** (immediately scrubbed on exit).
///
/// # Errors
///
/// Fails closed if `ucrs_seq == 0`, `job_id` is empty, or `node0_kem_pk` is malformed.
pub fn pack_result_envelope(
    ucrs_seq: u64,
    job_id: &str,
    input_bundle_sha256: [u8; 32],
    plaintext_result: &[u8],
    node0_kem_pk: &[u8],
) -> Result<PqResultEnvelope, PqJobBundleError> {
    if ucrs_seq == 0 {
        return Err(PqJobBundleError::InvalidMetadata("ucrs_seq must be > 0"));
    }
    if job_id.trim().is_empty() {
        return Err(PqJobBundleError::InvalidMetadata("job_id must be non-empty"));
    }

    // Generate ephemeral per-job ML-DSA-65 keypair; secret key bytes are scrubbed on Drop.
    let ephemeral = PqSignKeypair::generate();
    let ephemeral_pk = ephemeral.public_key().to_vec();
    let eph_sk = dilithium3::SecretKey::from_bytes(ephemeral.secret_key())
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ephemeral ML-DSA-65 sk"))?;

    let output_sha256 = sha256_bytes(plaintext_result);
    let ad = result_associated_data(
        PQ_RESULT_ENVELOPE_SCHEMA,
        ucrs_seq,
        job_id,
        &input_bundle_sha256,
        &output_sha256,
        &ephemeral_pk,
    );
    let (kem_ciphertext, ciphertext, mac) =
        encrypt_with_kem(node0_kem_pk, &ad, plaintext_result)?;

    let transcript = result_signing_transcript(&ResultSigningTranscriptInput {
        schema: PQ_RESULT_ENVELOPE_SCHEMA,
        ucrs_seq,
        job_id,
        input_bundle_sha256: &input_bundle_sha256,
        output_sha256: &output_sha256,
        ephemeral_sign_pk: &ephemeral_pk,
        kem_ct: &kem_ciphertext,
        ciphertext: &ciphertext,
        mac: &mac,
    });
    let sig = dilithium3::detached_sign(&transcript, &eph_sk);
    drop(ephemeral);

    Ok(PqResultEnvelope {
        schema: PQ_RESULT_ENVELOPE_SCHEMA.to_string(),
        ucrs_seq,
        job_id: job_id.to_string(),
        input_bundle_sha256,
        output_sha256,
        ephemeral_sign_pk: ephemeral_pk,
        kem_ciphertext,
        ciphertext,
        mac,
        signature: sig.as_bytes().to_vec(),
    })
}

/// Verify anti-replay `input_bundle_sha256`, ephemeral `ML-DSA-65` signature, constant-time
/// `BLAKE3` MAC, decrypt in RAM, and verify `output_sha256` of a [`PqResultEnvelope`].
///
/// # Errors
///
/// Fails closed on `input_bundle_sha256` replay mismatch, signature failure, MAC tamper, or
/// output digest mismatch.
pub fn verify_and_unpack_result(
    envelope: &PqResultEnvelope,
    expected_input_bundle_sha256: &[u8; 32],
    node0_kem_sk: &[u8],
) -> Result<UnpackedResult, PqJobBundleError> {
    if envelope.schema != PQ_RESULT_ENVELOPE_SCHEMA {
        return Err(PqJobBundleError::InvalidMetadata(
            "unexpected result envelope schema",
        ));
    }
    if envelope.ucrs_seq == 0 {
        return Err(PqJobBundleError::InvalidMetadata("ucrs_seq must be > 0"));
    }
    if envelope.job_id.trim().is_empty() {
        return Err(PqJobBundleError::InvalidMetadata("job_id must be non-empty"));
    }
    if !ct_eq_32(&envelope.input_bundle_sha256, expected_input_bundle_sha256) {
        return Err(PqJobBundleError::InputBundleMismatch);
    }

    let pk = dilithium3::PublicKey::from_bytes(&envelope.ephemeral_sign_pk)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ephemeral ML-DSA-65 pk"))?;
    let sig = dilithium3::DetachedSignature::from_bytes(&envelope.signature)
        .map_err(|_| PqJobBundleError::MalformedCryptoMaterial("ML-DSA-65 signature"))?;

    let transcript = result_signing_transcript(&ResultSigningTranscriptInput {
        schema: &envelope.schema,
        ucrs_seq: envelope.ucrs_seq,
        job_id: &envelope.job_id,
        input_bundle_sha256: &envelope.input_bundle_sha256,
        output_sha256: &envelope.output_sha256,
        ephemeral_sign_pk: &envelope.ephemeral_sign_pk,
        kem_ct: &envelope.kem_ciphertext,
        ciphertext: &envelope.ciphertext,
        mac: &envelope.mac,
    });
    dilithium3::verify_detached_signature(&sig, &transcript, &pk)
        .map_err(|_| PqJobBundleError::InvalidSignature)?;

    let ad = result_associated_data(
        &envelope.schema,
        envelope.ucrs_seq,
        &envelope.job_id,
        &envelope.input_bundle_sha256,
        &envelope.output_sha256,
        &envelope.ephemeral_sign_pk,
    );
    let plaintext = decrypt_with_kem(
        node0_kem_sk,
        &ad,
        &envelope.kem_ciphertext,
        &envelope.ciphertext,
        &envelope.mac,
    )?;

    let actual_sha = sha256_bytes(&plaintext);
    if !ct_eq_32(&actual_sha, &envelope.output_sha256) {
        return Err(PqJobBundleError::PayloadDigestMismatch);
    }

    Ok(UnpackedResult {
        ucrs_seq: envelope.ucrs_seq,
        job_id: envelope.job_id.clone(),
        input_bundle_sha256: envelope.input_bundle_sha256,
        output_sha256: envelope.output_sha256,
        plaintext,
    })
}
