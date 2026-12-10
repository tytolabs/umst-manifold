// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The FIPS 203 input checks as a key state, and implicit rejection
//! (FORMAL-PQ-MLKEM-CHECKED-KEY-AND-IMPLICIT-REJECTION, runtime side).
//!
//! A key carries its state at the type level, on the pattern of `Memory.TierDisjoint`: [`KeyState`] is
//! `Unchecked | Checked`, and the one edge of the closed relation [`promotes`] is Unchecked to Checked. The only
//! constructors of a `Checked` key run the checks:
//!
//! - encapsulation key, FIPS 203 §7.2: the type check (length 384k + 32) and the modulus check of equation (7.1),
//!   `ByteEncode12(ByteDecode12(ek[0 : 384k])) = ek[0 : 384k]`, computed by `umst_constants::pq_arith::codec`;
//! - decapsulation key, FIPS 203 §7.3: the type check (length 768k + 96) and the hash check of equation (7.2),
//!   `H(dk[384k : 768k + 32]) = dk[768k + 32 : 768k + 64]`, with H = SHA3-256 (FIPS 203 equation 4.4);
//! - ciphertext, FIPS 203 §7.3 step 1: the type check (length 32(d_u·k + d_v)), against the checked key's set;
//! - ML-DSA public key and signature, FIPS 204 §3.6.2: the length checks of Table 2.
//!
//! The second constructor, `from_trusted_storage`, is the route FIPS 203 §7.2 and §7.3 leave open ("assurance that
//! these checks have been performed can be acquired through other means", citing SP 800-227): it still runs the type
//! check, skips the modulus or hash check, and records the store it trusted in the key's [`Provenance`], so the
//! skip is a value a reader sees, never a silent one.
//!
//! There is no demotion edge: no function takes a `Checked` key to an `Unchecked` one. A `Checked` key cannot be
//! built around its check:
//!
//! ```compile_fail,E0451
//! use umst_math::crypto::kem::checked_key::{Checked, EncapsKey, MlKemSet, Provenance};
//! let _ = EncapsKey::<Checked> {
//!     set: MlKemSet::MlKem768,
//!     bytes: vec![0; MlKemSet::MlKem768.ek_len()],
//!     witness: Provenance::Checked,
//!     state: core::marker::PhantomData,
//! };
//! ```
//!
//! and has no route back to the unchecked state:
//!
//! ```compile_fail,E0599
//! use umst_math::crypto::kem::checked_key::{CheckedEncapsKey, UncheckedEncapsKey};
//! fn demote(k: CheckedEncapsKey) -> UncheckedEncapsKey { k.demote() }
//! ```
//!
//! Implicit rejection (FIPS 203 Algorithm 18, lines 7 to 12) is [`decaps_select`]: it returns a 32-byte key on every
//! input, the key K' when the re-encryption c' equals c and J(z ‖ c) otherwise, with J = SHAKE256(·, 256) (FIPS 203
//! equation 4.4). The comparison reads every byte of both ciphertexts, so a difference in the last byte rejects as
//! a difference in the first does (a partial compare is the failure class of the wolfSSL report the filing cites),
//! and no success flag leaves the function.

use core::marker::PhantomData;

use sha3::digest::{ExtendableOutput, Update, XofReader};
use sha3::{Digest, Sha3_256, Shake256};
use umst_constants::evidence::StampDigest;
use umst_constants::integers::{PQ_MLKEM1024K, PQ_MLKEM768K};
use umst_constants::pq_arith::codec::{first_segment_not_below_q, COEFFICIENTS, ENCODED12_BYTES};

/// The length of a seed, a hash and a shared key in ML-KEM, 32 bytes (FIPS 203 §2.4.1, 𝔹^32 throughout).
pub const SYM_BYTES: usize = 32;

/// The ML-KEM parameter sets this module checks (FIPS 203 §8, Table 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MlKemSet {
    MlKem768,
    MlKem1024,
}

impl MlKemSet {
    /// The module rank k, from the definition rows `pqMlkem768K` and `pqMlkem1024K` (FIPS 203 Table 2).
    pub const fn k(self) -> usize {
        match self {
            MlKemSet::MlKem768 => PQ_MLKEM768K as usize,
            MlKemSet::MlKem1024 => PQ_MLKEM1024K as usize,
        }
    }

    /// d_u, cited from FIPS 203 Table 2 (no constants row carries it yet).
    const fn du(self) -> usize {
        match self {
            MlKemSet::MlKem768 => 10,
            MlKemSet::MlKem1024 => 11,
        }
    }

    /// d_v, cited from FIPS 203 Table 2 (no constants row carries it yet).
    const fn dv(self) -> usize {
        match self {
            MlKemSet::MlKem768 => 4,
            MlKemSet::MlKem1024 => 5,
        }
    }

    /// The length of the encoded vector t̂, 384k (FIPS 203 §7.2, ek[0 : 384k]).
    pub const fn vector_bytes(self) -> usize {
        ENCODED12_BYTES * self.k()
    }

    /// The encapsulation key length, 384k + 32 (FIPS 203 §7.2, type check).
    pub const fn ek_len(self) -> usize {
        self.vector_bytes() + SYM_BYTES
    }

    /// The decapsulation key length, 768k + 96 (FIPS 203 §7.3, decapsulation key type check).
    pub const fn dk_len(self) -> usize {
        2 * self.vector_bytes() + 3 * SYM_BYTES
    }

    /// The ciphertext length, 32(d_u·k + d_v) (FIPS 203 §7.3, ciphertext type check).
    pub const fn ct_len(self) -> usize {
        32 * (self.du() * self.k() + self.dv())
    }

    /// dk[384k : 768k + 32], the encapsulation key inside a decapsulation key (Algorithm 18, line 2).
    const fn dk_ek_range(self) -> core::ops::Range<usize> {
        self.vector_bytes()..2 * self.vector_bytes() + SYM_BYTES
    }

    /// dk[768k + 32 : 768k + 64], the stored hash of the encapsulation key (Algorithm 18, line 3).
    const fn dk_hash_range(self) -> core::ops::Range<usize> {
        2 * self.vector_bytes() + SYM_BYTES..2 * self.vector_bytes() + 2 * SYM_BYTES
    }

    /// dk[768k + 64 : 768k + 96], the implicit rejection value z (Algorithm 18, line 4).
    const fn dk_z_range(self) -> core::ops::Range<usize> {
        2 * self.vector_bytes() + 2 * SYM_BYTES..2 * self.vector_bytes() + 3 * SYM_BYTES
    }
}

// The lengths the formulas give equal FIPS 203 Table 3 (encapsulation key, decapsulation key, ciphertext).
const _: () = assert!(MlKemSet::MlKem768.ek_len() == 1184);
const _: () = assert!(MlKemSet::MlKem768.dk_len() == 2400);
const _: () = assert!(MlKemSet::MlKem768.ct_len() == 1088);
const _: () = assert!(MlKemSet::MlKem1024.ek_len() == 1568);
const _: () = assert!(MlKemSet::MlKem1024.dk_len() == 3168);
const _: () = assert!(MlKemSet::MlKem1024.ct_len() == 1568);
// The ML-KEM-768 backend's object sizes are the FIPS 203 lengths.
const _: () = assert!(
    MlKemSet::MlKem768.ek_len() == super::ml_kem_768::ML_KEM_768_PUBLIC_KEY_BYTES
        && MlKemSet::MlKem768.dk_len() == super::ml_kem_768::ML_KEM_768_SECRET_KEY_BYTES
        && MlKemSet::MlKem768.ct_len() == super::ml_kem_768::ML_KEM_768_CIPHERTEXT_BYTES
        && SYM_BYTES == super::ml_kem_768::ML_KEM_768_SHARED_SECRET_BYTES
);

/// The ML-DSA parameter sets whose lengths this module checks (FIPS 204 §4, Table 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MlDsaSet {
    MlDsa44,
    MlDsa65,
    MlDsa87,
}

impl MlDsaSet {
    /// The public key length, cited from FIPS 204 Table 2.
    pub const fn pk_len(self) -> usize {
        match self {
            MlDsaSet::MlDsa44 => 1312,
            MlDsaSet::MlDsa65 => 1952,
            MlDsaSet::MlDsa87 => 2592,
        }
    }

    /// The signature length, cited from FIPS 204 Table 2.
    pub const fn sig_len(self) -> usize {
        match self {
            MlDsaSet::MlDsa44 => 2420,
            MlDsaSet::MlDsa65 => 3309,
            MlDsaSet::MlDsa87 => 4627,
        }
    }
}

/// Why a key, a ciphertext, a public key or a signature is not promoted to the checked state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MlKemKeyRefusal {
    /// The type check: the input is not of the length its parameter set fixes.
    LengthMismatch { expected: usize, got: usize },
    /// The §7.2 modulus check: the 12-bit segment at this index of ek[0 : 384k] is not below q.
    ModulusCheckFailed { coefficient_index: usize },
    /// The §7.3 hash check: H(dk[384k : 768k + 32]) differs from dk[768k + 32 : 768k + 64].
    HashCheckFailed,
    /// A trusted store named by no characters: the provenance of a skipped check must name its store.
    TrustedStoreUnnamed,
}

/// The state of a key: the two objects of the promotion relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyState {
    Unchecked,
    Checked,
}

/// The promotion relation, closed: its one edge is Unchecked to Checked. No state promotes to itself, and Checked
/// has no edge back (the twin of `Promotes` in the `Memory.TierDisjoint` template).
pub const fn promotes(from: KeyState, to: KeyState) -> bool {
    matches!((from, to), (KeyState::Unchecked, KeyState::Checked))
}

/// The store a key was read from when its value check was skipped; never empty.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TrustedStore(String);

impl TrustedStore {
    /// The store `name`, or the refusal when it is empty.
    pub fn new(name: impl Into<String>) -> Result<TrustedStore, MlKemKeyRefusal> {
        let name = name.into();
        if name.is_empty() {
            Err(MlKemKeyRefusal::TrustedStoreUnnamed)
        } else {
            Ok(TrustedStore(name))
        }
    }

    /// The store's name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How a key reached the checked state.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Provenance {
    /// Every check of its section ran and passed (FIPS 203 §7.2 or §7.3, FIPS 204 §3.6.2).
    Checked,
    /// The type check ran and passed; the modulus or hash check was skipped because the key was read from this
    /// store, which the caller trusts (FIPS 203 §7.2 and §7.3, "through other means").
    TrustedStorage { store: TrustedStore },
}

mod sealed {
    pub trait Sealed {}
}

/// A key state at the type level. Sealed: [`Unchecked`] and [`Checked`] are its only inhabitants.
pub trait State: sealed::Sealed {
    /// The value-level state.
    const STATE: KeyState;
    /// What the state carries: nothing when unchecked, the [`Provenance`] when checked.
    type Witness: Clone + core::fmt::Debug + PartialEq + Eq;
}

/// The unchecked state: any byte string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unchecked {}

/// The checked state: reached only through a check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checked {}

impl sealed::Sealed for Unchecked {}
impl sealed::Sealed for Checked {}

impl State for Unchecked {
    const STATE: KeyState = KeyState::Unchecked;
    type Witness = ();
}

impl State for Checked {
    const STATE: KeyState = KeyState::Checked;
    type Witness = Provenance;
}

fn length_check(expected: usize, got: usize) -> Result<(), MlKemKeyRefusal> {
    if expected == got {
        Ok(())
    } else {
        Err(MlKemKeyRefusal::LengthMismatch { expected, got })
    }
}

/// H = SHA3-256 (FIPS 203 equation 4.4).
fn h(bytes: &[u8]) -> StampDigest {
    StampDigest::new(Sha3_256::digest(bytes).into())
}

/// The §7.2 modulus check over ek[0 : 384k], one 384-byte polynomial at a time; the refusal carries the index of the
/// first coefficient not below q, counted over the whole vector. `vector` has length 384k.
fn modulus_check(vector: &[u8]) -> Result<(), MlKemKeyRefusal> {
    for (p, chunk) in vector.chunks_exact(ENCODED12_BYTES).enumerate() {
        let mut poly = [0u8; ENCODED12_BYTES];
        poly.copy_from_slice(chunk);
        if let Some(i) = first_segment_not_below_q(&poly) {
            return Err(MlKemKeyRefusal::ModulusCheckFailed {
                coefficient_index: p * COEFFICIENTS + i,
            });
        }
    }
    Ok(())
}

/// An ML-KEM encapsulation key in state `S`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncapsKey<S: State> {
    set: MlKemSet,
    bytes: Vec<u8>,
    witness: S::Witness,
    state: PhantomData<S>,
}

/// An encapsulation key no check has run on.
pub type UncheckedEncapsKey = EncapsKey<Unchecked>;
/// An encapsulation key that passed FIPS 203 §7.2, or its type check from a trusted store.
pub type CheckedEncapsKey = EncapsKey<Checked>;

impl<S: State> EncapsKey<S> {
    /// The parameter set the key is claimed for.
    pub fn set(&self) -> MlKemSet {
        self.set
    }

    /// The key's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The key's state.
    pub fn state(&self) -> KeyState {
        S::STATE
    }
}

impl UncheckedEncapsKey {
    /// Candidate bytes for `set`; nothing is checked yet.
    pub fn new(set: MlKemSet, bytes: Vec<u8>) -> UncheckedEncapsKey {
        EncapsKey {
            set,
            bytes,
            witness: (),
            state: PhantomData,
        }
    }

    /// The FIPS 203 §7.2 encapsulation key check: the type check, then the modulus check.
    pub fn promote(self) -> Result<CheckedEncapsKey, MlKemKeyRefusal> {
        length_check(self.set.ek_len(), self.bytes.len())?;
        modulus_check(&self.bytes[..self.set.vector_bytes()])?;
        Ok(EncapsKey {
            set: self.set,
            bytes: self.bytes,
            witness: Provenance::Checked,
            state: PhantomData,
        })
    }
}

impl CheckedEncapsKey {
    /// A key read from `store`: the type check runs, the modulus check is skipped and the skip is recorded.
    pub fn from_trusted_storage(
        key: UncheckedEncapsKey,
        store: TrustedStore,
    ) -> Result<CheckedEncapsKey, MlKemKeyRefusal> {
        length_check(key.set.ek_len(), key.bytes.len())?;
        Ok(EncapsKey {
            set: key.set,
            bytes: key.bytes,
            witness: Provenance::TrustedStorage { store },
            state: PhantomData,
        })
    }

    /// How the key was checked.
    pub fn provenance(&self) -> &Provenance {
        &self.witness
    }

    /// H(ek), the 32-byte digest a decapsulation key stores beside this key (FIPS 203 Algorithm 16, line 3).
    pub fn ek_hash(&self) -> StampDigest {
        h(&self.bytes)
    }
}

/// An ML-KEM decapsulation key in state `S`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecapsKey<S: State> {
    set: MlKemSet,
    bytes: Vec<u8>,
    witness: S::Witness,
    state: PhantomData<S>,
}

/// A decapsulation key no check has run on.
pub type UncheckedDecapsKey = DecapsKey<Unchecked>;
/// A decapsulation key that passed FIPS 203 §7.3, or its type check from a trusted store.
pub type CheckedDecapsKey = DecapsKey<Checked>;

impl<S: State> DecapsKey<S> {
    /// The parameter set the key is claimed for.
    pub fn set(&self) -> MlKemSet {
        self.set
    }

    /// The key's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The key's state.
    pub fn state(&self) -> KeyState {
        S::STATE
    }
}

impl UncheckedDecapsKey {
    /// Candidate bytes for `set`; nothing is checked yet.
    pub fn new(set: MlKemSet, bytes: Vec<u8>) -> UncheckedDecapsKey {
        DecapsKey {
            set,
            bytes,
            witness: (),
            state: PhantomData,
        }
    }

    /// The FIPS 203 §7.3 decapsulation key check: the type check, then the hash check of equation (7.2).
    pub fn promote(self) -> Result<CheckedDecapsKey, MlKemKeyRefusal> {
        length_check(self.set.dk_len(), self.bytes.len())?;
        let mut stored = [0u8; SYM_BYTES];
        stored.copy_from_slice(&self.bytes[self.set.dk_hash_range()]);
        if h(&self.bytes[self.set.dk_ek_range()]) != StampDigest::new(stored) {
            return Err(MlKemKeyRefusal::HashCheckFailed);
        }
        Ok(DecapsKey {
            set: self.set,
            bytes: self.bytes,
            witness: Provenance::Checked,
            state: PhantomData,
        })
    }
}

impl CheckedDecapsKey {
    /// A key read from `store`: the type check runs, the hash check is skipped and the skip is recorded.
    pub fn from_trusted_storage(
        key: UncheckedDecapsKey,
        store: TrustedStore,
    ) -> Result<CheckedDecapsKey, MlKemKeyRefusal> {
        length_check(key.set.dk_len(), key.bytes.len())?;
        Ok(DecapsKey {
            set: key.set,
            bytes: key.bytes,
            witness: Provenance::TrustedStorage { store },
            state: PhantomData,
        })
    }

    /// How the key was checked.
    pub fn provenance(&self) -> &Provenance {
        &self.witness
    }

    /// H(dk[384k : 768k + 32]), the hash of the encapsulation key inside this key. For a key promoted by the §7.3
    /// check it equals the stored dk[768k + 32 : 768k + 64].
    pub fn ek_hash(&self) -> StampDigest {
        h(&self.bytes[self.set.dk_ek_range()])
    }
}

/// An ML-KEM ciphertext that passed the FIPS 203 §7.3 ciphertext type check for a checked decapsulation key's set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedCiphertext {
    set: MlKemSet,
    bytes: Vec<u8>,
}

impl CheckedCiphertext {
    /// Length check for a raw ML-KEM ciphertext slice against its parameter set (FIPS 203 §7.3).
    ///
    /// # Errors
    /// [`MlKemKeyRefusal::LengthMismatch`] when `got != set.ct_len()`.
    pub const fn check_len_for_set(set: MlKemSet, got: usize) -> Result<(), MlKemKeyRefusal> {
        let expected = set.ct_len();
        if got == expected {
            Ok(())
        } else {
            Err(MlKemKeyRefusal::LengthMismatch { expected, got })
        }
    }
    /// The ciphertext type check against the set of `dk` (FIPS 203 §7.3, step 1; done on every decapsulation).
    pub fn check_for(
        dk: &CheckedDecapsKey,
        bytes: Vec<u8>,
    ) -> Result<CheckedCiphertext, MlKemKeyRefusal> {
        length_check(dk.set.ct_len(), bytes.len())?;
        Ok(CheckedCiphertext { set: dk.set, bytes })
    }

    /// The ciphertext's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The parameter set the ciphertext was checked for.
    pub fn set(&self) -> MlKemSet {
        self.set
    }
}

/// A 32-byte shared secret key (FIPS 203 Algorithm 18, output K ∈ 𝔹^32).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedKey([u8; SYM_BYTES]);

impl SharedKey {
    /// The key `bytes`.
    pub const fn new(bytes: [u8; SYM_BYTES]) -> SharedKey {
        SharedKey(bytes)
    }

    /// The key's bytes.
    pub fn as_bytes(&self) -> &[u8; SYM_BYTES] {
        &self.0
    }
}

/// J(z ‖ c) = SHAKE256(z ‖ c, 8·32), the implicit rejection key (FIPS 203 Algorithm 18 line 7, equation 4.4), with
/// z = dk[768k + 64 : 768k + 96].
pub fn implicit_rejection_key(dk: &CheckedDecapsKey, c: &CheckedCiphertext) -> SharedKey {
    let mut xof = Shake256::default();
    xof.update(&dk.bytes[dk.set.dk_z_range()]);
    xof.update(&c.bytes);
    let mut out = [0u8; SYM_BYTES];
    xof.finalize_xof().read(&mut out);
    SharedKey(out)
}

/// 0xff when `a` and `b` are equal, 0x00 otherwise. Two ciphertexts checked for one set have one length; the
/// loop reads every byte of that length with no early exit, and a length difference is folded into the difference.
fn equal_mask_full_length(a: &[u8], b: &[u8]) -> u8 {
    let mut diff = u8::from(a.len() != b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    // diff = 0 gives 0xff; any non-zero diff gives 0x00.
    (((diff as u16).wrapping_sub(1) >> 8) & 0xff) as u8
}

/// FIPS 203 Algorithm 18, lines 7 to 12: K' when the re-encryption `c_prime` equals `c`, J(z ‖ c) otherwise. The
/// result is a key on every input, chosen by a mask over every byte, and no flag of which branch ran is returned.
pub fn decaps_select(
    dk: &CheckedDecapsKey,
    c: &CheckedCiphertext,
    c_prime: &CheckedCiphertext,
    k_prime: SharedKey,
) -> SharedKey {
    let k_bar = implicit_rejection_key(dk, c);
    let mask = equal_mask_full_length(&c.bytes, &c_prime.bytes);
    let mut out = [0u8; SYM_BYTES];
    for (o, (kp, kb)) in out.iter_mut().zip(k_prime.0.iter().zip(k_bar.0.iter())) {
        *o = (kp & mask) | (kb & !mask);
    }
    SharedKey(out)
}

/// An ML-DSA public key in state `S`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlDsaPublicKey<S: State> {
    set: MlDsaSet,
    bytes: Vec<u8>,
    witness: S::Witness,
    state: PhantomData<S>,
}

/// An ML-DSA public key that passed the FIPS 204 §3.6.2 length check.
pub type CheckedMlDsaPublicKey = MlDsaPublicKey<Checked>;

impl<S: State> MlDsaPublicKey<S> {
    /// The key's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The parameter set the key is claimed for.
    pub fn set(&self) -> MlDsaSet {
        self.set
    }

    /// The key's state.
    pub fn state(&self) -> KeyState {
        S::STATE
    }
}

impl MlDsaPublicKey<Unchecked> {
    /// Candidate bytes for `set`; nothing is checked yet.
    pub fn new(set: MlDsaSet, bytes: Vec<u8>) -> MlDsaPublicKey<Unchecked> {
        MlDsaPublicKey {
            set,
            bytes,
            witness: (),
            state: PhantomData,
        }
    }

    /// The FIPS 204 §3.6.2 public key length check.
    pub fn promote(self) -> Result<CheckedMlDsaPublicKey, MlKemKeyRefusal> {
        length_check(self.set.pk_len(), self.bytes.len())?;
        Ok(MlDsaPublicKey {
            set: self.set,
            bytes: self.bytes,
            witness: Provenance::Checked,
            state: PhantomData,
        })
    }
}

/// An ML-DSA signature in state `S`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlDsaSignature<S: State> {
    set: MlDsaSet,
    bytes: Vec<u8>,
    witness: S::Witness,
    state: PhantomData<S>,
}

/// An ML-DSA signature that passed the FIPS 204 §3.6.2 length check.
pub type CheckedMlDsaSignature = MlDsaSignature<Checked>;

impl<S: State> MlDsaSignature<S> {
    /// The signature's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The parameter set the signature is claimed for.
    pub fn set(&self) -> MlDsaSet {
        self.set
    }

    /// The signature's state.
    pub fn state(&self) -> KeyState {
        S::STATE
    }
}

impl MlDsaSignature<Unchecked> {
    /// Candidate bytes for `set`; nothing is checked yet.
    pub fn new(set: MlDsaSet, bytes: Vec<u8>) -> MlDsaSignature<Unchecked> {
        MlDsaSignature {
            set,
            bytes,
            witness: (),
            state: PhantomData,
        }
    }

    /// The FIPS 204 §3.6.2 signature length check.
    pub fn promote(self) -> Result<CheckedMlDsaSignature, MlKemKeyRefusal> {
        length_check(self.set.sig_len(), self.bytes.len())?;
        Ok(MlDsaSignature {
            set: self.set,
            bytes: self.bytes,
            witness: Provenance::Checked,
            state: PhantomData,
        })
    }
}
