// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FORMAL-PQ-MLKEM-CHECKED-KEY-AND-IMPLICIT-REJECTION, runtime side.
//!
//! - The codec: ByteDecode12 ∘ ByteEncode12 = id on Z_q^256, and ByteEncode12 ∘ ByteDecode12 = id on bytes exactly
//!   when every 12-bit segment is below q (FIPS 203 §4.2.1, Algorithms 5 and 6).
//! - The checked keys: promotion only through the §7.2 checks (length, modulus) and the §7.3 checks (length, hash);
//!   a planted coefficient equal to q is refused at its index and a flipped hash byte is refused.
//! - Implicit rejection (Algorithm 18, lines 7 to 12): a key on every input, J(z ‖ c) on any differing byte.
//! - FIPS 204 §3.6.2 length checks for ML-DSA public keys and signatures.
//!
//! ML-KEM-768 keys come from umst-math's backend (`pqcrypto-kyber` 0.8.1, PQClean `kyber768/clean`), whose byte
//! layout is FIPS 203's: pk = polyvec_tobytes(t̂) ‖ ρ (= ByteEncode12 ‖ ρ) and sk = indcpa_sk ‖ pk ‖ H(pk) ‖ z with H =
//! SHA3-256 (PQClean `kem.c`, `indcpa.c`, `poly.c`); the test checks that layout on every generated key. No ML-KEM-1024
//! backend exists (SEC-FIPS-PRIMITIVES widening), so the 1024 checks run on synthetic bytes only. The NIST ACVP
//! key-check vectors are not on disk: a typed absence naming SEC-FIPS-PRIMITIVES, never a pass.

use std::thread;

use umst_constants::evidence::{Evidence, EvidenceRefusal, FollowUp, StampDigest};
use umst_constants::integers::PQ_MLKEM_Q;
use umst_constants::pq_arith::codec::{
    byte_decode12, byte_encode12, first_segment_not_below_q, reencode12, COEFFICIENTS,
    ENCODED12_BYTES,
};
use umst_constants::pq_arith::PqArithRefusal;
use umst_math::crypto::hash::sha3_256;
use umst_math::crypto::kem::checked_key::{
    decaps_select, implicit_rejection_key, promotes, CheckedCiphertext, KeyState, MlDsaPublicKey,
    MlDsaSet, MlDsaSignature, MlKemKeyRefusal, MlKemSet, Provenance, SharedKey, TrustedStore,
    UncheckedDecapsKey, UncheckedEncapsKey,
};
use umst_math::crypto::kem::ml_kem_768;
use umst_math::crypto::sig::ml_dsa_65;

type TestResult = Result<(), String>;

fn err<E: std::fmt::Debug>(e: E) -> String {
    format!("{e:?}")
}

/// A deterministic byte stream (a linear congruential generator): the tests are functions of their inputs.
struct Lcg(u64);

impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn reduced_poly(&mut self) -> [u16; COEFFICIENTS] {
        let mut f = [0u16; COEFFICIENTS];
        for c in f.iter_mut() {
            *c = (self.next_u32() % PQ_MLKEM_Q as u32) as u16;
        }
        f
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next_u32() as u8).collect()
    }
}

/// Writes the 12-bit segment `i` of `bytes` (FIPS 203 bit order: bit j of segment i is bit 12i + j of the stream).
fn set_segment(bytes: &mut [u8], i: usize, v: u16) {
    for j in 0..12 {
        let b = 12 * i + j;
        let bit = ((v >> j) & 1) as u8;
        bytes[b / 8] = (bytes[b / 8] & !(1 << (b % 8))) | (bit << (b % 8));
    }
}

fn encoded_vector(rng: &mut Lcg, k: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(ENCODED12_BYTES * k);
    for _ in 0..k {
        out.extend_from_slice(&byte_encode12(&rng.reduced_poly()).map_err(err)?);
    }
    Ok(out)
}

/// A synthetic encapsulation key for `set`: k reduced polynomials and a 32-byte seed.
fn synthetic_ek(rng: &mut Lcg, set: MlKemSet) -> Result<Vec<u8>, String> {
    let mut ek = encoded_vector(rng, set.k())?;
    ek.extend(rng.bytes(32));
    Ok(ek)
}

/// A synthetic decapsulation key dkPKE ‖ ek ‖ H(ek) ‖ z (FIPS 203 Algorithm 16, line 3), H from umst-math's SHA3-256.
fn synthetic_dk(rng: &mut Lcg, set: MlKemSet, ek: &[u8]) -> Result<Vec<u8>, String> {
    let mut dk = encoded_vector(rng, set.k())?;
    dk.extend_from_slice(ek);
    dk.extend_from_slice(&sha3_256::digest(ek).map_err(err)?);
    dk.extend(rng.bytes(32));
    Ok(dk)
}

fn real_768() -> Result<(Vec<u8>, Vec<u8>), String> {
    ml_kem_768::keypair_bytes().map_err(err)
}

// ---------------------------------------------------------------- codec

#[test]
fn decode_after_encode_is_the_identity_on_reduced_coefficients() -> TestResult {
    let mut rng = Lcg(1);
    for _ in 0..200 {
        let f = rng.reduced_poly();
        assert_eq!(byte_decode12(&byte_encode12(&f).map_err(err)?), f);
    }
    let max = [PQ_MLKEM_Q - 1; COEFFICIENTS];
    assert_eq!(byte_decode12(&byte_encode12(&max).map_err(err)?), max);
    let zero = [0u16; COEFFICIENTS];
    assert_eq!(byte_encode12(&zero).map_err(err)?, [0u8; ENCODED12_BYTES]);
    Ok(())
}

#[test]
fn encode_after_decode_is_the_identity_exactly_when_every_segment_is_below_q() -> TestResult {
    let mut rng = Lcg(2);
    let base = byte_encode12(&rng.reduced_poly()).map_err(err)?;
    // Both nibble alignments (an even and an odd segment) and the last segment, over every 12-bit value.
    for i in [0usize, 1, 128, COEFFICIENTS - 1] {
        for v in 0u16..4096 {
            let mut b = base;
            set_segment(&mut b, i, v);
            let identity = reencode12(&b) == b;
            assert_eq!(identity, v < PQ_MLKEM_Q, "segment {i} value {v}");
            assert_eq!(
                first_segment_not_below_q(&b),
                if v < PQ_MLKEM_Q { None } else { Some(i) }
            );
        }
    }
    // All ones: every segment is 4095, decode reduces each, and the re-encoding differs.
    let ones = [0xffu8; ENCODED12_BYTES];
    assert_ne!(reencode12(&ones), ones);
    assert_eq!(first_segment_not_below_q(&ones), Some(0));
    Ok(())
}

#[test]
fn encode_refuses_a_coefficient_outside_zq_by_value() {
    let mut f = [0u16; COEFFICIENTS];
    f[255] = PQ_MLKEM_Q;
    assert_eq!(
        byte_encode12(&f),
        Err(PqArithRefusal::CoefficientNotReduced {
            index: 255,
            value: PQ_MLKEM_Q as u32,
            modulus: PQ_MLKEM_Q as u32
        })
    );
}

// ---------------------------------------------------------------- the promotion relation

#[test]
fn the_promotion_relation_has_one_edge() {
    use KeyState::{Checked, Unchecked};
    assert!(promotes(Unchecked, Checked));
    assert!(!promotes(Checked, Unchecked), "no demotion edge");
    assert!(!promotes(Unchecked, Unchecked));
    assert!(!promotes(Checked, Checked));
}

// ---------------------------------------------------------------- real ML-KEM-768 keys

#[test]
fn backend_keys_have_the_fips_203_layout_and_promote() -> TestResult {
    let set = MlKemSet::MlKem768;
    for _ in 0..8 {
        let (ek, dk) = real_768()?;
        assert_eq!(
            &dk[384 * 3..768 * 3 + 32],
            &ek[..],
            "dk = dkPKE ‖ ek ‖ H(ek) ‖ z"
        );
        let stored: [u8; 32] = dk[768 * 3 + 32..768 * 3 + 64].try_into().map_err(err)?;
        assert_eq!(stored, sha3_256::digest(&ek).map_err(err)?);

        let cek = UncheckedEncapsKey::new(set, ek.clone())
            .promote()
            .map_err(err)?;
        let cdk = UncheckedDecapsKey::new(set, dk.clone())
            .promote()
            .map_err(err)?;
        assert_eq!(cek.state(), KeyState::Checked);
        assert_eq!(cek.provenance(), &Provenance::Checked);
        assert_eq!(cdk.provenance(), &Provenance::Checked);
        assert_eq!(cek.ek_hash(), cdk.ek_hash());
        assert_eq!(cdk.ek_hash(), StampDigest::new(stored));
        assert_eq!(cek.as_bytes(), &ek[..]);
        assert_eq!(cdk.as_bytes(), &dk[..]);

        // The backend encapsulates to the checked key and decapsulates with the checked key.
        let (ss, ct) = ml_kem_768::encapsulate(cek.as_bytes(), &[]).map_err(err)?;
        let cct = CheckedCiphertext::check_for(&cdk, ct).map_err(err)?;
        assert_eq!(
            ml_kem_768::decapsulate(cdk.as_bytes(), cct.as_bytes()).map_err(err)?,
            ss
        );
    }
    Ok(())
}

#[test]
fn a_planted_coefficient_equal_to_q_is_refused_at_its_index() -> TestResult {
    let (ek, _) = real_768()?;
    let k = MlKemSet::MlKem768.k();
    for i in [0usize, 1, 255, 256, 257, 511, 512, COEFFICIENTS * k - 1] {
        for v in [PQ_MLKEM_Q, PQ_MLKEM_Q + 1, 4095] {
            let mut planted = ek.clone();
            set_segment(&mut planted, i, v);
            assert_eq!(
                UncheckedEncapsKey::new(MlKemSet::MlKem768, planted).promote(),
                Err(MlKemKeyRefusal::ModulusCheckFailed {
                    coefficient_index: i
                }),
                "index {i} value {v}"
            );
        }
        // q − 1 is in range: the check is neither weaker nor stronger.
        let mut edge = ek.clone();
        set_segment(&mut edge, i, PQ_MLKEM_Q - 1);
        UncheckedEncapsKey::new(MlKemSet::MlKem768, edge)
            .promote()
            .map_err(err)?;
    }
    // Two planted coefficients: the first is named.
    let mut two = ek.clone();
    set_segment(&mut two, 700, PQ_MLKEM_Q);
    set_segment(&mut two, 300, PQ_MLKEM_Q);
    assert_eq!(
        UncheckedEncapsKey::new(MlKemSet::MlKem768, two).promote(),
        Err(MlKemKeyRefusal::ModulusCheckFailed {
            coefficient_index: 300
        })
    );
    // The seed ρ is not a coefficient: any value passes.
    let mut seed = ek;
    let last = seed.len() - 1;
    seed[last] = 0xff;
    seed[last - 31] ^= 0xff;
    UncheckedEncapsKey::new(MlKemSet::MlKem768, seed)
        .promote()
        .map_err(err)?;
    Ok(())
}

#[test]
fn a_flipped_hash_byte_is_refused_and_only_the_hash_is_checked() -> TestResult {
    let (_, dk) = real_768()?;
    let k = MlKemSet::MlKem768.k();
    for pos in [768 * k + 32, 768 * k + 47, 768 * k + 63] {
        for bit in [0x01u8, 0x80] {
            let mut flipped = dk.clone();
            flipped[pos] ^= bit;
            assert_eq!(
                UncheckedDecapsKey::new(MlKemSet::MlKem768, flipped).promote(),
                Err(MlKemKeyRefusal::HashCheckFailed),
                "byte {pos}"
            );
        }
    }
    // A flipped byte of the embedded ek (first and last) breaks H(ek) = h.
    for pos in [384 * k, 768 * k + 31] {
        let mut flipped = dk.clone();
        flipped[pos] ^= 1;
        assert_eq!(
            UncheckedDecapsKey::new(MlKemSet::MlKem768, flipped).promote(),
            Err(MlKemKeyRefusal::HashCheckFailed)
        );
    }
    // dkPKE and z are outside equation (7.2): flipping them passes the check, which is exactly the hash check.
    for pos in [0usize, 384 * k - 1, 768 * k + 64, 768 * k + 95] {
        let mut flipped = dk.clone();
        flipped[pos] ^= 1;
        UncheckedDecapsKey::new(MlKemSet::MlKem768, flipped)
            .promote()
            .map_err(err)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- lengths: empty, short, long, other set

#[test]
fn every_wrong_length_is_a_length_mismatch() -> TestResult {
    let (ek, dk) = real_768()?;
    for set in [MlKemSet::MlKem768, MlKemSet::MlKem1024] {
        for got in [
            0usize,
            1,
            set.ek_len() - 1,
            set.ek_len() + 1,
            2 * set.ek_len(),
        ] {
            assert_eq!(
                UncheckedEncapsKey::new(set, vec![0; got]).promote(),
                Err(MlKemKeyRefusal::LengthMismatch {
                    expected: set.ek_len(),
                    got
                })
            );
        }
        for got in [0usize, 1, set.dk_len() - 1, set.dk_len() + 1] {
            assert_eq!(
                UncheckedDecapsKey::new(set, vec![0; got]).promote(),
                Err(MlKemKeyRefusal::LengthMismatch {
                    expected: set.dk_len(),
                    got
                })
            );
        }
    }
    // A 768 key offered as a 1024 key is refused by its length.
    assert_eq!(
        UncheckedEncapsKey::new(MlKemSet::MlKem1024, ek).promote(),
        Err(MlKemKeyRefusal::LengthMismatch {
            expected: 1568,
            got: 1184
        })
    );
    let cdk = UncheckedDecapsKey::new(MlKemSet::MlKem768, dk)
        .promote()
        .map_err(err)?;
    for got in [0usize, 1087, 1089, 1568] {
        assert_eq!(
            CheckedCiphertext::check_for(&cdk, vec![0; got]),
            Err(MlKemKeyRefusal::LengthMismatch {
                expected: 1088,
                got
            })
        );
    }
    Ok(())
}

#[test]
fn the_lengths_are_fips_203_table_3() {
    assert_eq!(MlKemSet::MlKem768.k(), 3);
    assert_eq!(MlKemSet::MlKem1024.k(), 4);
    let t3 = [
        (MlKemSet::MlKem768, 1184, 2400, 1088),
        (MlKemSet::MlKem1024, 1568, 3168, 1568),
    ];
    for (set, ek, dk, ct) in t3 {
        assert_eq!((set.ek_len(), set.dk_len(), set.ct_len()), (ek, dk, ct));
    }
}

// ---------------------------------------------------------------- ML-KEM-1024, synthetic bytes only

#[test]
fn ml_kem_1024_checks_on_synthetic_bytes() -> TestResult {
    let set = MlKemSet::MlKem1024;
    let mut rng = Lcg(1024);
    let ek = synthetic_ek(&mut rng, set)?;
    let dk = synthetic_dk(&mut rng, set, &ek)?;
    assert_eq!((ek.len(), dk.len()), (1568, 3168));

    let cek = UncheckedEncapsKey::new(set, ek.clone())
        .promote()
        .map_err(err)?;
    let cdk = UncheckedDecapsKey::new(set, dk.clone())
        .promote()
        .map_err(err)?;
    assert_eq!(cek.ek_hash(), cdk.ek_hash());

    let last = COEFFICIENTS * set.k() - 1;
    let mut planted = ek;
    set_segment(&mut planted, last, PQ_MLKEM_Q);
    assert_eq!(
        UncheckedEncapsKey::new(set, planted).promote(),
        Err(MlKemKeyRefusal::ModulusCheckFailed {
            coefficient_index: last
        })
    );
    let mut flipped = dk;
    flipped[768 * 4 + 40] ^= 0x10;
    assert_eq!(
        UncheckedDecapsKey::new(set, flipped).promote(),
        Err(MlKemKeyRefusal::HashCheckFailed)
    );
    Ok(())
}

// ---------------------------------------------------------------- trusted storage

#[test]
fn trusted_storage_records_its_store_and_still_checks_the_length() -> TestResult {
    let set = MlKemSet::MlKem768;
    let (ek, dk) = real_768()?;
    let store = TrustedStore::new("node-local key vault").map_err(err)?;
    assert!(store.as_str().starts_with("node-local") && store.as_str().len() == 20);
    let empty = "";
    assert_eq!(
        TrustedStore::new(empty),
        Err(MlKemKeyRefusal::TrustedStoreUnnamed)
    );

    // A planted coefficient passes from trusted storage, and the skip is recorded, never silent.
    let mut planted = ek.clone();
    set_segment(&mut planted, 5, PQ_MLKEM_Q);
    let from_store = umst_math::crypto::kem::checked_key::CheckedEncapsKey::from_trusted_storage(
        UncheckedEncapsKey::new(set, planted.clone()),
        store.clone(),
    )
    .map_err(err)?;
    match from_store.provenance() {
        Provenance::TrustedStorage { store: got } => {
            assert!(got.as_str().ends_with("key vault") && got.as_str().len() == 20);
        }
        other => return Err(format!("expected TrustedStorage, got {other:?}")),
    }
    assert_ne!(from_store.provenance(), &Provenance::Checked);
    assert!(UncheckedEncapsKey::new(set, planted).promote().is_err());

    let mut flipped = dk.clone();
    flipped[768 * 3 + 40] ^= 1;
    let dk_store = umst_math::crypto::kem::checked_key::CheckedDecapsKey::from_trusted_storage(
        UncheckedDecapsKey::new(set, flipped),
        store.clone(),
    )
    .map_err(err)?;
    assert!(matches!(
        dk_store.provenance(),
        Provenance::TrustedStorage { .. }
    ));

    // The type check is never skipped.
    assert_eq!(
        umst_math::crypto::kem::checked_key::CheckedEncapsKey::from_trusted_storage(
            UncheckedEncapsKey::new(set, vec![]),
            store.clone(),
        ),
        Err(MlKemKeyRefusal::LengthMismatch {
            expected: 1184,
            got: 0
        })
    );
    assert_eq!(
        umst_math::crypto::kem::checked_key::CheckedDecapsKey::from_trusted_storage(
            UncheckedDecapsKey::new(set, dk[1..].to_vec()),
            store,
        ),
        Err(MlKemKeyRefusal::LengthMismatch {
            expected: 2400,
            got: 2399
        })
    );
    Ok(())
}

// ---------------------------------------------------------------- implicit rejection

#[test]
fn the_backend_rejection_key_is_j_of_z_and_c_on_a_last_byte_difference() -> TestResult {
    let set = MlKemSet::MlKem768;
    let (ek, dk) = real_768()?;
    let cdk = UncheckedDecapsKey::new(set, dk).promote().map_err(err)?;
    let (ss, ct) = ml_kem_768::encapsulate(&ek, &[]).map_err(err)?;
    for pos in [0usize, ct.len() / 2, ct.len() - 1] {
        let mut tampered = ct.clone();
        tampered[pos] ^= 1;
        let k = ml_kem_768::decapsulate(cdk.as_bytes(), &tampered).map_err(err)?;
        assert_ne!(k, ss, "byte {pos}");
        let c = CheckedCiphertext::check_for(&cdk, tampered).map_err(err)?;
        assert_eq!(k, implicit_rejection_key(&cdk, &c).as_bytes().to_vec());
    }
    Ok(())
}

#[test]
fn decaps_select_returns_k_prime_only_on_full_equality() -> TestResult {
    let set = MlKemSet::MlKem768;
    let (ek, dk) = real_768()?;
    let cdk = UncheckedDecapsKey::new(set, dk).promote().map_err(err)?;
    let (_, ct) = ml_kem_768::encapsulate(&ek, &[]).map_err(err)?;
    let c = CheckedCiphertext::check_for(&cdk, ct.clone()).map_err(err)?;
    let k_prime = SharedKey::new([0x5a; 32]);
    let k_bar = implicit_rejection_key(&cdk, &c);
    assert_ne!(k_bar, k_prime);

    assert_eq!(decaps_select(&cdk, &c, &c, k_prime), k_prime);
    for pos in [0usize, 1, ct.len() - 2, ct.len() - 1] {
        for bit in [0x01u8, 0x80] {
            let mut other = ct.clone();
            other[pos] ^= bit;
            let c_prime = CheckedCiphertext::check_for(&cdk, other).map_err(err)?;
            assert_eq!(
                decaps_select(&cdk, &c, &c_prime, k_prime),
                k_bar,
                "byte {pos} bit {bit}"
            );
        }
    }
    // J(z ‖ c) depends on z: the same c under another key's z gives another rejection key.
    let (_, dk2) = real_768()?;
    let cdk2 = UncheckedDecapsKey::new(set, dk2).promote().map_err(err)?;
    let c2 = CheckedCiphertext::check_for(&cdk2, ct).map_err(err)?;
    assert_ne!(implicit_rejection_key(&cdk2, &c2), k_bar);
    Ok(())
}

#[test]
fn decaps_select_rejects_a_re_encryption_of_another_length() -> TestResult {
    let mut rng = Lcg(7);
    let set = MlKemSet::MlKem1024;
    let ek = synthetic_ek(&mut rng, set)?;
    let cdk1024 = UncheckedDecapsKey::new(set, synthetic_dk(&mut rng, set, &ek)?)
        .promote()
        .map_err(err)?;
    let (_, dk) = real_768()?;
    let cdk768 = UncheckedDecapsKey::new(MlKemSet::MlKem768, dk)
        .promote()
        .map_err(err)?;
    let c = CheckedCiphertext::check_for(&cdk768, vec![3; 1088]).map_err(err)?;
    // A 1568-byte c' whose first 1088 bytes equal c.
    let c_prime = CheckedCiphertext::check_for(&cdk1024, vec![3; 1568]).map_err(err)?;
    let k_prime = SharedKey::new([1; 32]);
    assert_eq!(
        decaps_select(&cdk768, &c, &c_prime, k_prime),
        implicit_rejection_key(&cdk768, &c)
    );
    assert_eq!(c_prime.set(), MlKemSet::MlKem1024);
    Ok(())
}

// ---------------------------------------------------------------- ML-DSA (FIPS 204 §3.6.2)

#[test]
fn ml_dsa_public_key_and_signature_lengths_are_checked() -> TestResult {
    let (pk, sk) = ml_dsa_65::keypair_bytes();
    let sig = ml_dsa_65::sign(b"checked", &sk, &pk).map_err(err)?;
    let cpk = MlDsaPublicKey::new(MlDsaSet::MlDsa65, pk.clone())
        .promote()
        .map_err(err)?;
    let csig = MlDsaSignature::new(MlDsaSet::MlDsa65, sig.clone())
        .promote()
        .map_err(err)?;
    assert_eq!(cpk.state(), KeyState::Checked);
    assert_eq!(csig.set(), MlDsaSet::MlDsa65);
    ml_dsa_65::verify(csig.as_bytes(), b"checked", cpk.as_bytes()).map_err(err)?;

    // FIPS 204 Table 2.
    let t2 = [
        (MlDsaSet::MlDsa44, 1312, 2420),
        (MlDsaSet::MlDsa65, 1952, 3309),
        (MlDsaSet::MlDsa87, 2592, 4627),
    ];
    for (set, pk_len, sig_len) in t2 {
        assert_eq!((set.pk_len(), set.sig_len()), (pk_len, sig_len));
        for got in [0usize, pk_len - 1, pk_len + 1] {
            assert_eq!(
                MlDsaPublicKey::new(set, vec![0; got]).promote(),
                Err(MlKemKeyRefusal::LengthMismatch {
                    expected: pk_len,
                    got
                })
            );
        }
        for got in [0usize, sig_len - 1, sig_len + 1] {
            assert_eq!(
                MlDsaSignature::new(set, vec![0; got]).promote(),
                Err(MlKemKeyRefusal::LengthMismatch {
                    expected: sig_len,
                    got
                })
            );
        }
    }
    // A 65 key and signature are not 44 or 87 ones.
    assert!(MlDsaPublicKey::new(MlDsaSet::MlDsa87, pk)
        .promote()
        .is_err());
    assert!(MlDsaSignature::new(MlDsaSet::MlDsa44, sig)
        .promote()
        .is_err());
    Ok(())
}

// ---------------------------------------------------------------- concurrency, absence

#[test]
fn promotion_is_pure_under_concurrent_callers() -> TestResult {
    let (ek, dk) = real_768()?;
    let mut planted = ek.clone();
    set_segment(&mut planted, 77, PQ_MLKEM_Q);
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let (ek, dk, planted) = (ek.clone(), dk.clone(), planted.clone());
            thread::spawn(move || {
                let a = UncheckedEncapsKey::new(MlKemSet::MlKem768, ek)
                    .promote()
                    .map(|k| k.ek_hash());
                let b = UncheckedDecapsKey::new(MlKemSet::MlKem768, dk)
                    .promote()
                    .map(|k| k.ek_hash());
                let c = UncheckedEncapsKey::new(MlKemSet::MlKem768, planted)
                    .promote()
                    .map(|k| k.ek_hash());
                (a, b, c)
            })
        })
        .collect();
    let mut results = Vec::new();
    for h in handles {
        results.push(
            h.join()
                .map_err(|_| "a checking thread panicked".to_string())?,
        );
    }
    for (a, b, c) in &results {
        assert!(a.is_ok());
        assert_eq!(a, b);
        assert_eq!(
            c,
            &Err(MlKemKeyRefusal::ModulusCheckFailed {
                coefficient_index: 77
            })
        );
    }
    assert!(results.windows(2).all(|w| w[0] == w[1]));
    Ok(())
}

/// The NIST ACVP ML-KEM encapDecap key-check groups are not on disk; fetching them needs the operator's yes.
fn acvp_key_check_vectors() -> Result<Evidence, EvidenceRefusal> {
    Ok(Evidence::Absent {
        follow_up: FollowUp::new("SEC-FIPS-PRIMITIVES")?,
    })
}

#[test]
fn acvp_vectors_are_a_typed_absence_never_a_pass() -> TestResult {
    match acvp_key_check_vectors().map_err(err)? {
        Evidence::Absent { follow_up } => {
            assert_eq!(follow_up.as_str(), "SEC-FIPS-PRIMITIVES");
            Ok(())
        }
        other => Err(format!(
            "ACVP vectors claimed as {other:?} with no file on disk"
        )),
    }
}

#[test]
fn every_accessor_reads_back_what_was_checked() -> TestResult {
    let set = MlKemSet::MlKem768;
    let zero = [0u8; 32];
    let sk = SharedKey::new(zero);
    assert_eq!(sk.as_bytes().len(), 32);
    assert_eq!(set.vector_bytes(), 384 * set.k());
    let (ek, dk) = real_768()?;
    let uek = UncheckedEncapsKey::new(set, ek);
    let udk = UncheckedDecapsKey::new(set, dk);
    assert_eq!(
        (uek.state(), udk.state()),
        (KeyState::Unchecked, KeyState::Unchecked)
    );
    let cek = uek.promote().map_err(err)?;
    let cdk = udk.promote().map_err(err)?;
    assert_eq!(
        (cek.set(), cdk.set()),
        (MlKemSet::MlKem768, MlKemSet::MlKem768)
    );
    assert_eq!(
        (cek.state(), cdk.state()),
        (KeyState::Checked, KeyState::Checked)
    );
    let c = CheckedCiphertext::check_for(&cdk, vec![0; set.ct_len()]).map_err(err)?;
    assert_eq!(c.as_bytes().len(), 1088);

    let pk = MlDsaPublicKey::new(MlDsaSet::MlDsa44, vec![0; 1312]);
    let sig = MlDsaSignature::new(MlDsaSet::MlDsa87, vec![0; 4627]);
    assert_eq!(
        (pk.state(), sig.state()),
        (KeyState::Unchecked, KeyState::Unchecked)
    );
    let (cpk, csig) = (pk.promote().map_err(err)?, sig.promote().map_err(err)?);
    assert!(matches!(cpk.set(), MlDsaSet::MlDsa44));
    assert!(matches!(csig.set(), MlDsaSet::MlDsa87));
    assert_eq!(
        (cpk.state(), csig.state()),
        (KeyState::Checked, KeyState::Checked)
    );
    assert!(!cpk.as_bytes().is_empty() && !csig.as_bytes().is_empty());
    Ok(())
}
