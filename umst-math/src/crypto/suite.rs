// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The typed suite id every wire row carries (FORMAL-PQ-SUITE-ID-TYPED-ON-EVERY-WIRE-ROW).
//!
//! [`SuiteId`] is `repr(u16)`, and each discriminant is the generated constant of its integer row in
//! umst-formal's `constants/constants.json` (`umst_constants::integers::PQ_SUITE_*`), so the tag on the wire and
//! the row in the table are one value. Two tags are cited TLS Supported Groups codepoints (RFC 10024 section 7.1
//! X25519MLKEM768 = 0x11EC, section 7.3 SecP384r1MLKEM1024 = 0x11ED); the others are internal policy tags.
//!
//! Decoding a tag that names no suite is the typed refusal [`SuiteRefusal::UnknownTag`].
//! [`SuiteProfile::NistLevel3`] admits exactly ML-KEM-768, ML-DSA-65 and X25519MLKEM768. The membership of
//! [`SuiteProfile::Cnsa2`] would come from CNSA 2.0, a source no builder has opened, so it is a typed absence
//! ([`ProfileList::Absent`]) and every admission into it is refused as [`SuiteRefusal::ProfileAbsent`] (tp-pb
//! ruling, 7 December 2026). A classical-only suite is judged by the year of a ucrs instant, passed in as a value:
//! acceptable through the NIST IR 8547 deprecation year, deprecated after it and refused after the disallowance
//! year (NIST IR 8547, October 2026, section 4, Tables 2 and 4).

use std::fmt;

use umst_constants::integers as rows;

/// One suite a wire row names. The discriminant is the wire tag.
#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SuiteId {
    /// ML-KEM-768 (FIPS 203).
    MlKem768 = rows::PQ_SUITE_MLKEM768,
    /// ML-KEM-1024 (FIPS 203).
    MlKem1024 = rows::PQ_SUITE_MLKEM1024,
    /// ML-DSA-65 (FIPS 204).
    MlDsa65 = rows::PQ_SUITE_MLDSA65,
    /// ML-DSA-87 (FIPS 204).
    MlDsa87 = rows::PQ_SUITE_MLDSA87,
    /// SHA-384.
    Sha384 = rows::PQ_SUITE_SHA384,
    /// SHA-512.
    Sha512 = rows::PQ_SUITE_SHA512,
    /// AES-256.
    Aes256 = rows::PQ_SUITE_AES256,
    /// LMS (SP 800-208).
    Lms = rows::PQ_SUITE_LMS,
    /// Round-3 Dilithium3, the pre-standard binding the ucrs tick signs with today; not FIPS 204 ML-DSA-65.
    PreStandardDilithium3 = rows::PQ_SUITE_PRE_STANDARD_DILITHIUM3,
    /// Classical-only X25519 key agreement.
    ClassicalX25519 = rows::PQ_SUITE_CLASSICAL_X25519,
    /// The hybrid X25519MLKEM768, TLS codepoint 0x11EC (RFC 10024 section 7.1).
    HybridX25519MlKem768 = rows::PQ_SUITE_HYBRID_X25519MLKEM768,
    /// The hybrid SecP384r1MLKEM1024, TLS codepoint 0x11ED (RFC 10024 section 7.3).
    HybridSecP384r1MlKem1024 = rows::PQ_SUITE_HYBRID_SECP384R1MLKEM1024,
}

/// How a suite stands against a quantum adversary; only [`QuantumClass::ClassicalOnly`] is judged by year.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuantumClass {
    /// A post-quantum public-key scheme.
    PostQuantum,
    /// A post-quantum scheme combined with a classical one.
    Hybrid,
    /// A symmetric cipher or hash function.
    Symmetric,
    /// A quantum-vulnerable public-key scheme alone.
    ClassicalOnly,
    /// A scheme from before its standard, admitted by no profile.
    PreStandard,
}

/// A profile of admitted suites.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SuiteProfile {
    /// CNSA 2.0; its list is a typed absence until a builder opens an official CNSA 2.0 source.
    Cnsa2,
    /// NIST security category 3, for interoperability: ML-DSA-65 and ML-KEM-768 are category 3 in NIST IR 8547
    /// (October 2026) Table 3 (p. 16) and Table 5 (p. 17); the hybrid X25519MLKEM768 is on the list by the
    /// cell's title, the operator's direction (Policy, xmail 5549).
    NistLevel3,
}

/// The list a profile admits, or the typed absence of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProfileList {
    /// The exact list, from a source opened at its section.
    Stated(&'static [SuiteId]),
    /// No opened source states the list.
    Absent {
        /// The source the list would come from, and why it is not read.
        source: &'static str,
        /// The cell that will supply the list.
        follow_up: &'static str,
    },
}

/// The source the CNSA-v2 list would come from, and why it is not read.
pub const CNSA2_SOURCE_ABSENT: &str =
    "NSA, Commercial National Security Algorithm Suite v2: not opened \
     (media.defense.gov returned 404 and 403 on 2026-12-07)";
/// The follow-up the CNSA-v2 absence names; the cell is not filed yet.
pub const CNSA2_FOLLOW_UP: &str = "pending: tp-pb asks the king (IR 8547 final, CNSA-v2)";

const NIST_LEVEL3_LIST: [SuiteId; 3] = [
    SuiteId::MlKem768,
    SuiteId::MlDsa65,
    SuiteId::HybridX25519MlKem768,
];

/// The UTC civil year of a ucrs instant, the time a suite is judged at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UcrsYear(u16);

/// How a suite stands in a given year when it is not refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum YearStanding {
    /// No NIST IR 8547 transition year applies to the suite's class.
    NotTimeLimited,
    /// A classical-only suite in or before the deprecation year.
    ClassicalAcceptable {
        /// The last acceptable year.
        deprecated_after: u16,
    },
    /// A classical-only suite after the deprecation year and in or before the disallowance year.
    ClassicalDeprecated {
        /// The last year the suite is admitted.
        disallowed_after: u16,
    },
}

/// Why a tag or suite is refused. Each case is a value; nothing is defaulted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SuiteRefusal {
    /// The tag names no suite.
    UnknownTag {
        /// The tag read.
        tag: u16,
    },
    /// The profile's list is a typed absence, so no suite is admitted into it.
    ProfileAbsent {
        /// The profile asked.
        profile: SuiteProfile,
        /// The suite asked about.
        suite: SuiteId,
        /// The cell that will supply the list.
        follow_up: &'static str,
    },
    /// The suite lies outside the profile.
    OutsideProfile {
        /// The profile asked.
        profile: SuiteProfile,
        /// The suite refused.
        suite: SuiteId,
    },
    /// A classical-only suite after the NIST IR 8547 disallowance year.
    ClassicalDisallowed {
        /// The suite refused.
        suite: SuiteId,
        /// The year judged at.
        year: u16,
        /// The last year the suite was admitted.
        disallowed_after: u16,
    },
}

impl fmt::Display for SuiteRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTag { tag } => write!(f, "suite tag {tag:#06x} names no suite"),
            Self::ProfileAbsent {
                profile,
                suite,
                follow_up,
            } => write!(
                f,
                "{} is not judged: the {} list is absent ({follow_up})",
                suite.name(),
                profile.name()
            ),
            Self::OutsideProfile { profile, suite } => {
                write!(f, "{} lies outside the {} profile", suite.name(), profile.name())
            }
            Self::ClassicalDisallowed {
                suite,
                year,
                disallowed_after,
            } => write!(
                f,
                "{} is classical-only and disallowed after {disallowed_after} (NIST IR 8547); judged at {year}",
                suite.name()
            ),
        }
    }
}

impl std::error::Error for SuiteRefusal {}

impl SuiteId {
    /// Every suite, in tag order of the table.
    pub const ALL: [SuiteId; 12] = [
        SuiteId::MlKem768,
        SuiteId::MlKem1024,
        SuiteId::MlDsa65,
        SuiteId::MlDsa87,
        SuiteId::Sha384,
        SuiteId::Sha512,
        SuiteId::Aes256,
        SuiteId::Lms,
        SuiteId::PreStandardDilithium3,
        SuiteId::ClassicalX25519,
        SuiteId::HybridX25519MlKem768,
        SuiteId::HybridSecP384r1MlKem1024,
    ];

    /// The wire tag.
    #[must_use]
    pub const fn tag(self) -> u16 {
        self as u16
    }

    /// The suite a wire tag names.
    ///
    /// # Errors
    /// [`SuiteRefusal::UnknownTag`] when the tag names no suite.
    pub const fn decode(tag: u16) -> Result<SuiteId, SuiteRefusal> {
        match tag {
            rows::PQ_SUITE_MLKEM768 => Ok(SuiteId::MlKem768),
            rows::PQ_SUITE_MLKEM1024 => Ok(SuiteId::MlKem1024),
            rows::PQ_SUITE_MLDSA65 => Ok(SuiteId::MlDsa65),
            rows::PQ_SUITE_MLDSA87 => Ok(SuiteId::MlDsa87),
            rows::PQ_SUITE_SHA384 => Ok(SuiteId::Sha384),
            rows::PQ_SUITE_SHA512 => Ok(SuiteId::Sha512),
            rows::PQ_SUITE_AES256 => Ok(SuiteId::Aes256),
            rows::PQ_SUITE_LMS => Ok(SuiteId::Lms),
            rows::PQ_SUITE_PRE_STANDARD_DILITHIUM3 => Ok(SuiteId::PreStandardDilithium3),
            rows::PQ_SUITE_CLASSICAL_X25519 => Ok(SuiteId::ClassicalX25519),
            rows::PQ_SUITE_HYBRID_X25519MLKEM768 => Ok(SuiteId::HybridX25519MlKem768),
            rows::PQ_SUITE_HYBRID_SECP384R1MLKEM1024 => Ok(SuiteId::HybridSecP384r1MlKem1024),
            other => Err(SuiteRefusal::UnknownTag { tag: other }),
        }
    }

    /// The id of the constants-table row that fixes the tag.
    #[must_use]
    pub const fn row_id(self) -> &'static str {
        match self {
            SuiteId::MlKem768 => "pqSuiteMlkem768",
            SuiteId::MlKem1024 => "pqSuiteMlkem1024",
            SuiteId::MlDsa65 => "pqSuiteMldsa65",
            SuiteId::MlDsa87 => "pqSuiteMldsa87",
            SuiteId::Sha384 => "pqSuiteSha384",
            SuiteId::Sha512 => "pqSuiteSha512",
            SuiteId::Aes256 => "pqSuiteAes256",
            SuiteId::Lms => "pqSuiteLms",
            SuiteId::PreStandardDilithium3 => "pqSuitePreStandardDilithium3",
            SuiteId::ClassicalX25519 => "pqSuiteClassicalX25519",
            SuiteId::HybridX25519MlKem768 => "pqSuiteHybridX25519Mlkem768",
            SuiteId::HybridSecP384r1MlKem1024 => "pqSuiteHybridSecp384r1Mlkem1024",
        }
    }

    /// The suite's standard name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SuiteId::MlKem768 => "ML-KEM-768",
            SuiteId::MlKem1024 => "ML-KEM-1024",
            SuiteId::MlDsa65 => "ML-DSA-65",
            SuiteId::MlDsa87 => "ML-DSA-87",
            SuiteId::Sha384 => "SHA-384",
            SuiteId::Sha512 => "SHA-512",
            SuiteId::Aes256 => "AES-256",
            SuiteId::Lms => "LMS",
            SuiteId::PreStandardDilithium3 => "Dilithium3 (round 3)",
            SuiteId::ClassicalX25519 => "X25519",
            SuiteId::HybridX25519MlKem768 => "X25519MLKEM768",
            SuiteId::HybridSecP384r1MlKem1024 => "SecP384r1MLKEM1024",
        }
    }

    /// How the suite stands against a quantum adversary.
    #[must_use]
    pub const fn class(self) -> QuantumClass {
        match self {
            SuiteId::MlKem768
            | SuiteId::MlKem1024
            | SuiteId::MlDsa65
            | SuiteId::MlDsa87
            | SuiteId::Lms => QuantumClass::PostQuantum,
            SuiteId::Sha384 | SuiteId::Sha512 | SuiteId::Aes256 => QuantumClass::Symmetric,
            SuiteId::PreStandardDilithium3 => QuantumClass::PreStandard,
            SuiteId::ClassicalX25519 => QuantumClass::ClassicalOnly,
            SuiteId::HybridX25519MlKem768 | SuiteId::HybridSecP384r1MlKem1024 => {
                QuantumClass::Hybrid
            }
        }
    }

    /// The suite's standing in the year of a ucrs instant.
    ///
    /// # Errors
    /// [`SuiteRefusal::ClassicalDisallowed`] for a classical-only suite after the NIST IR 8547 disallowance year.
    pub const fn judge_at(self, year: UcrsYear) -> Result<YearStanding, SuiteRefusal> {
        let y = year.get();
        match self.class() {
            QuantumClass::ClassicalOnly => {
                if y > rows::PQ_CLASSICAL_DISALLOWED_AFTER_YEAR {
                    Err(SuiteRefusal::ClassicalDisallowed {
                        suite: self,
                        year: y,
                        disallowed_after: rows::PQ_CLASSICAL_DISALLOWED_AFTER_YEAR,
                    })
                } else if y > rows::PQ_CLASSICAL_DEPRECATED_AFTER_YEAR {
                    Ok(YearStanding::ClassicalDeprecated {
                        disallowed_after: rows::PQ_CLASSICAL_DISALLOWED_AFTER_YEAR,
                    })
                } else {
                    Ok(YearStanding::ClassicalAcceptable {
                        deprecated_after: rows::PQ_CLASSICAL_DEPRECATED_AFTER_YEAR,
                    })
                }
            }
            QuantumClass::PostQuantum
            | QuantumClass::Hybrid
            | QuantumClass::Symmetric
            | QuantumClass::PreStandard => Ok(YearStanding::NotTimeLimited),
        }
    }
}

impl SuiteProfile {
    /// Both profiles.
    pub const ALL: [SuiteProfile; 2] = [SuiteProfile::Cnsa2, SuiteProfile::NistLevel3];

    /// The profile's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            SuiteProfile::Cnsa2 => "CNSA-v2",
            SuiteProfile::NistLevel3 => "NIST level 3",
        }
    }

    /// The list the profile admits, or its typed absence.
    #[must_use]
    pub const fn list(self) -> ProfileList {
        match self {
            SuiteProfile::Cnsa2 => ProfileList::Absent {
                source: CNSA2_SOURCE_ABSENT,
                follow_up: CNSA2_FOLLOW_UP,
            },
            SuiteProfile::NistLevel3 => ProfileList::Stated(&NIST_LEVEL3_LIST),
        }
    }

    /// Admit a suite into the profile.
    ///
    /// # Errors
    /// [`SuiteRefusal::ProfileAbsent`] when the profile's list is absent, [`SuiteRefusal::OutsideProfile`] when
    /// the suite is not on it.
    pub fn admit(self, suite: SuiteId) -> Result<SuiteId, SuiteRefusal> {
        match self.list() {
            ProfileList::Absent { follow_up, .. } => Err(SuiteRefusal::ProfileAbsent {
                profile: self,
                suite,
                follow_up,
            }),
            ProfileList::Stated(list) if list.contains(&suite) => Ok(suite),
            ProfileList::Stated(_) => Err(SuiteRefusal::OutsideProfile {
                profile: self,
                suite,
            }),
        }
    }
}

impl UcrsYear {
    /// The year `year` of a ucrs instant.
    #[must_use]
    pub const fn new(year: u16) -> Self {
        Self(year)
    }

    /// The year.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}
