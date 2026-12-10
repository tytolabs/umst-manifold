// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The hybrid KEM combiner and downgrade as a typed refusal (FORMAL-PQ-HYBRID-COMBINER-AND-DOWNGRADE-REFUSAL,
//! runtime side).
//!
//! [`combine`] computes K = H(K1, K2, c1, c2, ek1, ek2, dom). The field order is the one the cell's filing states for
//! NIST SP 800-227 §4.6.3 (family 2 v7, as the king read the source on 7 December 2026, xmail 5533). This builder
//! has NOT opened SP 800-227: it is not on disk and fetching it is forbidden to the lane (SUBAGENT_BRIEF Addendum 5),
//! so the order is Cited-unopened, from the filing only, until PQ-STANDARDS-CITATIONS-OPENED-AT-SOURCE opens it.
//!
//! - Component 1 is the ML-KEM component, component 2 the classical one: a naming choice (Policy). K1 is the
//!   ML-KEM shared key, c1 its ciphertext and ek1 a [`CheckedEncapsKey`] of FORMAL-PQ-MLKEM-CHECKED-KEY-AND-IMPLICIT-
//!   REJECTION, so an unchecked encapsulation key does not type-check as an input.
//! - H is SHA3-256 from umst-math's hash module, [`crate::crypto::hash::sha3_256::digest`] (FIPS 202). That H
//!   behaves as the combiner's security argument needs (a random oracle or a dual PRF) is a hypothesis of that
//!   argument (FORMAL-CRYPTO-NO-VACUOUS-STATEMENT); nothing here asserts it, and no test checks it.
//! - The input encoding is injective. The suite fixes every field's length ([`HybridLayout`]), so each field sits at
//!   a fixed offset; dom is [`DOMAIN_LABEL`] followed by the suite's wire tag ([`SuiteId::tag`], big-endian), a fixed
//!   [`DOMAIN_BYTES`] at the end of the input, so the suite and with it every offset is read back from the last two
//!   bytes. Two inputs with equal encodings therefore have equal suites and equal fields.
//! - Session admission is a Kleisli chain over `Result<_, HybridRefusal>`: admit the offer into the required profile
//!   ([`admit_offer`]), take the suite's layout ([`layout`]), check each component against it, encode, hash. Each step
//!   either passes its value on or returns a refusal, and a refusal at any step is the composite's result. An offer
//!   the profile does not admit, a classical-only suite or one of another security level among them, is
//!   [`HybridRefusal::Downgrade`]; no step after the gate runs on it (fail-closed).
//!
//! The age `mlkem768x25519` recipient of SEC-SEAL-SHARED-AEAD has the combiner the age format fixes; its comparison
//! with §4.6.3 is [`AGE_RECIPIENT_COMPARISON`], a typed absence: neither source has been opened by this builder.

use std::fmt;

use crate::crypto::hash::sha3_256::{self, HashError};
use crate::crypto::kem::checked_key::{
    CheckedCiphertext, CheckedEncapsKey, MlKemKeyRefusal, MlKemSet, SharedKey, SYM_BYTES,
};
use crate::crypto::suite::{
    QuantumClass, SuiteId, SuiteProfile, SuiteRefusal, UcrsYear, YearStanding,
};

/// The fixed prefix of dom (Policy: a UMST naming choice, not taken from any standard).
pub const DOMAIN_LABEL: &[u8] = b"UMST hybrid KEM combiner";

/// The length of dom: the label and the two-byte wire tag of the suite.
pub const DOMAIN_BYTES: usize = DOMAIN_LABEL.len() + 2;

/// The length of an X25519 public key, ephemeral share and shared secret, 32 bytes. Cited, source NOT opened by this
/// builder: IETF RFC 7748 (Langley, Hamburg, Turner, 2016), section 5, where X25519 takes and returns 32-byte strings.
/// No copy is on disk and the fetch is forbidden (Addendum 5); Cited-unopened until PQ-STANDARDS-CITATIONS-OPENED-AT-SOURCE.
pub const X25519_BYTES: usize = 32;

/// The filed cell that supplies the SecP384r1MLKEM1024 share lengths (RFC 10024), whose absence the layout names.
pub const P384_LAYOUT_FOLLOW_UP: &str = "FORMAL-PQ-HYBRID-COMBINER-P384-LAYOUT";

/// The classical scheme of a hybrid suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClassicalScheme {
    /// X25519 key agreement used as a KEM: ek2 the recipient's public key, c2 the ephemeral share.
    X25519,
}

impl ClassicalScheme {
    /// The length of the classical shared secret K2.
    #[must_use]
    pub const fn k_len(self) -> usize {
        match self {
            ClassicalScheme::X25519 => X25519_BYTES,
        }
    }

    /// The length of the classical ciphertext c2.
    #[must_use]
    pub const fn c_len(self) -> usize {
        match self {
            ClassicalScheme::X25519 => X25519_BYTES,
        }
    }

    /// The length of the classical encapsulation key ek2.
    #[must_use]
    pub const fn ek_len(self) -> usize {
        match self {
            ClassicalScheme::X25519 => X25519_BYTES,
        }
    }
}

/// The fixed lengths a hybrid suite gives the combiner's fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HybridLayout {
    suite: SuiteId,
    pq: MlKemSet,
    classical: ClassicalScheme,
}

impl HybridLayout {
    /// The suite.
    #[must_use]
    pub const fn suite(self) -> SuiteId {
        self.suite
    }

    /// The ML-KEM parameter set of component 1.
    #[must_use]
    pub const fn pq_set(self) -> MlKemSet {
        self.pq
    }

    /// The classical scheme of component 2.
    #[must_use]
    pub const fn classical(self) -> ClassicalScheme {
        self.classical
    }

    /// The offset and length of each field, in the order K1, K2, c1, c2, ek1, ek2, dom.
    #[must_use]
    pub const fn fields(self) -> [(Field, usize, usize); 7] {
        let lens = [
            SYM_BYTES,
            self.classical.k_len(),
            self.pq.ct_len(),
            self.classical.c_len(),
            self.pq.ek_len(),
            self.classical.ek_len(),
            DOMAIN_BYTES,
        ];
        let mut out = [(Field::K1, 0, 0); 7];
        let mut off = 0;
        let mut i = 0;
        while i < 7 {
            out[i] = (Field::ORDER[i], off, lens[i]);
            off += lens[i];
            i += 1;
        }
        out
    }

    /// The length of the combiner input: the sum of the fixed field lengths.
    #[must_use]
    pub const fn input_len(self) -> usize {
        let f = self.fields();
        f[6].1 + f[6].2
    }

    /// dom: [`DOMAIN_LABEL`] and the suite's wire tag, big-endian.
    #[must_use]
    pub fn domain(self) -> [u8; DOMAIN_BYTES] {
        let mut dom = [0u8; DOMAIN_BYTES];
        dom[..DOMAIN_LABEL.len()].copy_from_slice(DOMAIN_LABEL);
        dom[DOMAIN_LABEL.len()..].copy_from_slice(&self.suite.tag().to_be_bytes());
        dom
    }
}

/// One field of the combiner input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// The ML-KEM shared key.
    K1,
    /// The classical shared secret.
    K2,
    /// The ML-KEM ciphertext.
    C1,
    /// The classical ciphertext.
    C2,
    /// The ML-KEM encapsulation key.
    Ek1,
    /// The classical encapsulation key.
    Ek2,
    /// The domain tag.
    Dom,
}

impl Field {
    /// The order of the fields in the combiner input, as the filing states SP 800-227 §4.6.3.
    pub const ORDER: [Field; 7] = [
        Field::K1,
        Field::K2,
        Field::C1,
        Field::C2,
        Field::Ek1,
        Field::Ek2,
        Field::Dom,
    ];
}

/// Why a suite has no combiner domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DomainAbsence {
    /// The wire tag names no suite.
    UnknownTag {
        /// The tag read.
        tag: u16,
    },
    /// The suite is not a hybrid KEM.
    NotHybrid,
    /// The suite is a hybrid KEM whose classical lengths come from no opened source.
    LayoutAbsent {
        /// The cell that will supply the lengths.
        follow_up: &'static str,
    },
}

/// How a component fails its check against the suite's layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentFault {
    /// The component is not of the length the suite fixes.
    Length {
        /// The length the suite fixes.
        expected: usize,
        /// The length offered.
        got: usize,
    },
    /// The checked ML-KEM key is of another parameter set than the suite's.
    SetMismatch {
        /// The suite's set.
        expected: MlKemSet,
        /// The key's set.
        got: MlKemSet,
    },
}

/// Why the combiner refuses. Each case is a value; nothing is defaulted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HybridRefusal {
    /// The offered suite is not admitted by the required profile: a classical-only suite, or a suite of another
    /// security level than the profile's.
    Downgrade {
        /// The suite offered.
        offered: SuiteId,
        /// The profile required.
        required: SuiteProfile,
    },
    /// The suite carries no combiner domain.
    DomainUnknown {
        /// The suite, when the tag named one.
        suite: Option<SuiteId>,
        /// Why there is no domain.
        absence: DomainAbsence,
    },
    /// A component has not passed its check against the suite's layout.
    ComponentUnchecked {
        /// The field.
        component: Field,
        /// The check it fails.
        fault: ComponentFault,
    },
    /// The profile could not judge the offer at all (the CNSA 2.0 list is a typed absence): the suite module's
    /// refusal, passed on unchanged.
    ProfileUnjudged(SuiteRefusal),
    /// The hash module refused (its `digest` is typed fallible).
    Hash(HashError),
}

impl fmt::Display for HybridRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Downgrade { offered, required } => write!(
                f,
                "downgrade: {} is not admitted by the {} profile",
                offered.name(),
                required.name()
            ),
            Self::DomainUnknown { suite, absence } => {
                let name = suite.map_or("no suite", SuiteId::name);
                write!(f, "no combiner domain for {name}: {absence:?}")
            }
            Self::ComponentUnchecked { component, fault } => {
                write!(f, "combiner component {component:?} unchecked: {fault:?}")
            }
            Self::ProfileUnjudged(r) => write!(f, "offer not judged: {r}"),
            Self::Hash(e) => write!(f, "combiner hash refused: {e}"),
        }
    }
}

impl std::error::Error for HybridRefusal {}

/// How the age `mlkem768x25519` recipient's combiner stands against SP 800-227 §4.6.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgeComparison {
    /// The age combiner is §4.6.3's.
    Matches,
    /// The age combiner differs from §4.6.3 in this respect.
    Differs {
        /// What differs.
        respect: &'static str,
    },
    /// Neither text has been opened, so no comparison is recorded.
    Absent {
        /// The sources not opened.
        sources: &'static str,
        /// The cell that will record the comparison.
        follow_up: &'static str,
    },
}

/// The comparison of the age recipient's combiner with §4.6.3, never assumed.
pub const AGE_RECIPIENT_COMPARISON: AgeComparison = AgeComparison::Absent {
    sources:
        "the age format specification and NIST SP 800-227 §4.6.3: neither on disk, fetch forbidden \
              (Addendum 5)",
    follow_up: "SEC-SEAL-SHARED-AEAD",
};

/// Component 1 of an offer: the ML-KEM shared key, its ciphertext and the checked encapsulation key.
#[derive(Clone, Copy, Debug)]
pub struct PqComponent<'a> {
    /// K1.
    pub k: &'a SharedKey,
    /// c1, length-checked here against ek1's set.
    pub c: &'a [u8],
    /// ek1, already through the FIPS 203 §7.2 check.
    pub ek: &'a CheckedEncapsKey,
}

/// Component 2 of an offer: the classical shared secret, ciphertext and encapsulation key, as bytes.
#[derive(Clone, Copy, Debug)]
pub struct ClassicalComponent<'a> {
    /// K2.
    pub k: &'a [u8],
    /// c2.
    pub c: &'a [u8],
    /// ek2.
    pub ek: &'a [u8],
}

/// The combiner input: the fields at their fixed offsets. Built only by [`combiner_input`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombinerInput {
    layout: HybridLayout,
    bytes: Vec<u8>,
}

impl CombinerInput {
    /// The encoding.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The layout it was encoded under.
    #[must_use]
    pub fn layout(&self) -> HybridLayout {
        self.layout
    }
}

/// The suite a wire tag names, as the combiner's refusal.
///
/// # Errors
/// [`HybridRefusal::DomainUnknown`] with [`DomainAbsence::UnknownTag`] when the tag names no suite.
pub fn offer_from_tag(tag: u16) -> Result<SuiteId, HybridRefusal> {
    SuiteId::decode(tag).map_err(|r| match r {
        SuiteRefusal::UnknownTag { tag } => HybridRefusal::DomainUnknown {
            suite: None,
            absence: DomainAbsence::UnknownTag { tag },
        },
        other => HybridRefusal::ProfileUnjudged(other),
    })
}

/// The downgrade gate: the offer, when the required profile admits it.
///
/// # Errors
/// [`HybridRefusal::Downgrade`] when the offer lies outside the profile; [`HybridRefusal::ProfileUnjudged`] when the
/// profile cannot judge it.
pub fn admit_offer(required: SuiteProfile, offered: SuiteId) -> Result<SuiteId, HybridRefusal> {
    let admitted = required.admit(offered).map_err(|r| match r {
        SuiteRefusal::OutsideProfile { .. } => HybridRefusal::Downgrade { offered, required },
        other => HybridRefusal::ProfileUnjudged(other),
    })?;
    if matches!(admitted.class(), QuantumClass::ClassicalOnly) {
        if let Ok(YearStanding::ClassicalDeprecated { .. }) =
            admitted.judge_at(UcrsYear::new(2031))
        {
            return Err(HybridRefusal::Downgrade { offered, required });
        }
    }
    Ok(admitted)
}

/// The fixed lengths a suite gives the combiner.
///
/// # Errors
/// [`HybridRefusal::DomainUnknown`] when the suite is not a hybrid KEM, or its classical lengths are absent.
pub const fn layout(suite: SuiteId) -> Result<HybridLayout, HybridRefusal> {
    match suite {
        SuiteId::HybridX25519MlKem768 => Ok(HybridLayout {
            suite,
            pq: MlKemSet::MlKem768,
            classical: ClassicalScheme::X25519,
        }),
        SuiteId::HybridSecP384r1MlKem1024 => Err(HybridRefusal::DomainUnknown {
            suite: Some(suite),
            absence: DomainAbsence::LayoutAbsent {
                follow_up: P384_LAYOUT_FOLLOW_UP,
            },
        }),
        SuiteId::MlKem768
        | SuiteId::MlKem1024
        | SuiteId::MlDsa65
        | SuiteId::MlDsa87
        | SuiteId::Sha384
        | SuiteId::Sha512
        | SuiteId::Aes256
        | SuiteId::Lms
        | SuiteId::PreStandardDilithium3
        | SuiteId::ClassicalX25519 => Err(HybridRefusal::DomainUnknown {
            suite: Some(suite),
            absence: DomainAbsence::NotHybrid,
        }),
    }
}

const fn length(component: Field, expected: usize, got: usize) -> Result<(), HybridRefusal> {
    if expected == got {
        Ok(())
    } else {
        Err(HybridRefusal::ComponentUnchecked {
            component,
            fault: ComponentFault::Length { expected, got },
        })
    }
}

/// Every component against the layout: ek1's set, then each length, in the field order.
fn check_components(
    layout: HybridLayout,
    pq: &PqComponent<'_>,
    classical: &ClassicalComponent<'_>,
) -> Result<HybridLayout, HybridRefusal> {
    if pq.ek.set() != layout.pq {
        return Err(HybridRefusal::ComponentUnchecked {
            component: Field::Ek1,
            fault: ComponentFault::SetMismatch {
                expected: layout.pq,
                got: pq.ek.set(),
            },
        });
    }
    length(Field::K2, layout.classical.k_len(), classical.k.len())?;
    if let Err(MlKemKeyRefusal::LengthMismatch { expected, got }) =
        CheckedCiphertext::check_len_for_set(layout.pq, pq.c.len())
    {
        return Err(HybridRefusal::ComponentUnchecked {
            component: Field::C1,
            fault: ComponentFault::Length { expected, got },
        });
    }
    length(Field::C2, layout.classical.c_len(), classical.c.len())?;
    length(Field::Ek1, layout.pq.ek_len(), pq.ek.as_bytes().len())?;
    length(Field::Ek2, layout.classical.ek_len(), classical.ek.len())?;
    Ok(layout)
}

/// K1 ‖ K2 ‖ c1 ‖ c2 ‖ ek1 ‖ ek2 ‖ dom, each field of the length the layout fixes (checked before).
fn encode(
    layout: HybridLayout,
    pq: &PqComponent<'_>,
    classical: &ClassicalComponent<'_>,
) -> CombinerInput {
    let mut bytes = Vec::with_capacity(layout.input_len());
    bytes.extend_from_slice(pq.k.as_bytes());
    bytes.extend_from_slice(classical.k);
    bytes.extend_from_slice(pq.c);
    bytes.extend_from_slice(classical.c);
    bytes.extend_from_slice(pq.ek.as_bytes());
    bytes.extend_from_slice(classical.ek);
    bytes.extend_from_slice(&layout.domain());
    CombinerInput { layout, bytes }
}

/// The combiner input of an offer: the downgrade gate, the layout, the component checks and the encoding, composed.
///
/// # Errors
/// The first refusal of the chain: [`HybridRefusal::Downgrade`] or [`HybridRefusal::ProfileUnjudged`] from the gate,
/// [`HybridRefusal::DomainUnknown`] from the layout, [`HybridRefusal::ComponentUnchecked`] from the checks.
pub fn combiner_input(
    required: SuiteProfile,
    offered: SuiteId,
    pq: &PqComponent<'_>,
    classical: &ClassicalComponent<'_>,
) -> Result<CombinerInput, HybridRefusal> {
    admit_offer(required, offered)
        .and_then(layout)
        .and_then(|l| check_components(l, pq, classical))
        .map(|l| encode(l, pq, classical))
}

/// K = H(input), with H = SHA3-256 from [`crate::crypto::hash::sha3_256`].
///
/// # Errors
/// [`HybridRefusal::Hash`] when the hash module refuses.
pub fn derive(input: &CombinerInput) -> Result<SharedKey, HybridRefusal> {
    sha3_256::digest(&input.bytes)
        .map(SharedKey::new)
        .map_err(HybridRefusal::Hash)
}

/// K = H(K1, K2, c1, c2, ek1, ek2, dom) for an offer the required profile admits: [`combiner_input`] then
/// [`derive`], a refusal at any step being the result.
///
/// # Errors
/// Every refusal of [`combiner_input`] and [`derive`].
pub fn combine(
    required: SuiteProfile,
    offered: SuiteId,
    pq: &PqComponent<'_>,
    classical: &ClassicalComponent<'_>,
) -> Result<SharedKey, HybridRefusal> {
    combiner_input(required, offered, pq, classical).and_then(|i| derive(&i))
}
