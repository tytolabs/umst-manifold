// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FORMAL-PQ-SUITE-ID-TYPED-ON-EVERY-WIRE-ROW: every tag round-trips, an unknown tag is refused as a typed value,
//! each profile admits exactly its list (the CNSA 2.0 list is a typed absence), the tags equal the generated
//! integer rows, and a classical-only suite is refused after the NIST IR 8547 disallowance year.

use std::collections::BTreeSet;

use umst_constants::integers::{IntegerKind, Word, INTEGER_ROWS};
use umst_math::crypto::suite::{
    ProfileList, QuantumClass, SuiteId, SuiteProfile, SuiteRefusal, UcrsYear, YearStanding,
};

#[test]
fn every_tag_round_trips() {
    for s in SuiteId::ALL {
        assert_eq!(SuiteId::decode(s.tag()), Ok(s), "{}", s.name());
    }
}

#[test]
fn tags_are_injective() {
    let tags: BTreeSet<u16> = SuiteId::ALL.iter().map(|s| s.tag()).collect();
    assert_eq!(tags.len(), SuiteId::ALL.len());
    let names: BTreeSet<&str> = SuiteId::ALL.iter().map(|s| s.name()).collect();
    assert_eq!(names.len(), SuiteId::ALL.len());
}

#[test]
fn unknown_tags_are_refused_over_the_whole_word() {
    let known: BTreeSet<u16> = SuiteId::ALL.iter().map(|s| s.tag()).collect();
    let mut decoded = 0usize;
    for tag in 0..=u16::MAX {
        match SuiteId::decode(tag) {
            Ok(s) => {
                assert_eq!(s.tag(), tag);
                assert!(known.contains(&tag), "{tag:#06x} decodes but is not in ALL");
                decoded += 1;
            }
            Err(r) => {
                assert!(!known.contains(&tag), "{tag:#06x} is in ALL but refused");
                assert_eq!(r, SuiteRefusal::UnknownTag { tag });
            }
        }
    }
    assert_eq!(decoded, SuiteId::ALL.len());
    assert_eq!(SuiteId::decode(0), Err(SuiteRefusal::UnknownTag { tag: 0 }));
    assert_eq!(
        SuiteId::decode(u16::MAX),
        Err(SuiteRefusal::UnknownTag { tag: u16::MAX })
    );
    assert!(SuiteRefusal::UnknownTag { tag: 0xbeef }
        .to_string()
        .contains("0xbeef"));
}

#[test]
fn level3_profile_admits_exactly_its_list() {
    static EXPECTED: [SuiteId; 3] = [
        SuiteId::MlKem768,
        SuiteId::MlDsa65,
        SuiteId::HybridX25519MlKem768,
    ];
    let expected: &'static [SuiteId] = &EXPECTED;
    assert_eq!(
        SuiteProfile::NistLevel3.list(),
        ProfileList::Stated(expected)
    );
    for s in SuiteId::ALL {
        let got = SuiteProfile::NistLevel3.admit(s);
        if expected.contains(&s) {
            assert_eq!(got, Ok(s));
        } else {
            assert_eq!(
                got,
                Err(SuiteRefusal::OutsideProfile {
                    profile: SuiteProfile::NistLevel3,
                    suite: s
                })
            );
        }
    }
}

#[test]
fn cnsa2_profile_is_a_typed_absence() {
    match SuiteProfile::Cnsa2.list() {
        ProfileList::Absent { source, follow_up } => {
            assert!(!source.is_empty());
            assert!(follow_up.starts_with("pending: "));
        }
        other => panic!("expected ProfileList::Absent for Cnsa2, got {other:?}"),
    }
    for s in SuiteId::ALL {
        let refusal = SuiteProfile::Cnsa2.admit(s);
        match refusal {
            Err(SuiteRefusal::ProfileAbsent {
                profile,
                suite,
                follow_up,
            }) => {
                assert_eq!(profile, SuiteProfile::Cnsa2);
                assert_eq!(suite, s);
                assert!(follow_up.starts_with("pending: "));
            }
            other => panic!("expected ProfileAbsent for {s:?}, got {other:?}"),
        }
    }
    let names: BTreeSet<&str> = SuiteProfile::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(names.len(), SuiteProfile::ALL.len());
}

/// The generated row of a suite, read from the table by the id the suite names.
fn row_of(s: SuiteId) -> Option<&'static umst_constants::integers::IntegerRow> {
    INTEGER_ROWS.iter().find(|r| r.id == s.row_id())
}

#[test]
fn tags_equal_the_generated_rows() {
    for s in SuiteId::ALL {
        let Some(row) = row_of(s) else {
            panic!("no integer row {}", s.row_id());
        };
        assert_eq!(row.word, Word::U16, "{}", row.id);
        assert_eq!(row.value, i128::from(s.tag()), "{}", row.id);
    }
    // The two cited tags are the codepoints RFC 10024 section 7 states, read at the source.
    assert_eq!(SuiteId::HybridX25519MlKem768.tag(), 4588);
    assert_eq!(SuiteId::HybridX25519MlKem768.tag(), 0x11EC);
    assert_eq!(SuiteId::HybridSecP384r1MlKem1024.tag(), 4589);
    for s in [
        SuiteId::HybridX25519MlKem768,
        SuiteId::HybridSecP384r1MlKem1024,
    ] {
        let kind = row_of(s).map(|r| r.kind);
        assert_eq!(
            kind,
            Some(IntegerKind::Cited {
                authority: "RFC10024",
                checked_by: None
            })
        );
    }
    let internal = SuiteId::ALL
        .iter()
        .filter(|s| s.class() != QuantumClass::Hybrid);
    for s in internal {
        assert_eq!(row_of(*s).map(|r| r.kind), Some(IntegerKind::Policy));
    }
}

#[test]
fn classical_only_is_refused_after_the_disallowance_year() {
    let year_row = |id: &str| {
        INTEGER_ROWS
            .iter()
            .find(|r| r.id == id)
            .map(|r| (r.value, r.kind))
    };
    let cited = IntegerKind::Cited {
        authority: "NISTIR8547",
        checked_by: None,
    };
    assert_eq!(
        year_row("pqClassicalDeprecatedAfterYear"),
        Some((2030, cited))
    );
    assert_eq!(
        year_row("pqClassicalDisallowedAfterYear"),
        Some((2035, cited))
    );

    let x = SuiteId::ClassicalX25519;
    assert_eq!(x.class(), QuantumClass::ClassicalOnly);
    let at = |y: u16| x.judge_at(UcrsYear::new(y));
    for y in [0, 2026, 2030] {
        assert_eq!(
            at(y),
            Ok(YearStanding::ClassicalAcceptable {
                deprecated_after: 2030
            })
        );
    }
    for y in [2031, 2035] {
        assert_eq!(
            at(y),
            Ok(YearStanding::ClassicalDeprecated {
                disallowed_after: 2035
            })
        );
    }
    for y in [2036, u16::MAX] {
        assert_eq!(
            at(y),
            Err(SuiteRefusal::ClassicalDisallowed {
                suite: x,
                year: y,
                disallowed_after: 2035
            })
        );
    }
    assert_eq!(UcrsYear::new(2036).get(), 2036);
    for s in SuiteId::ALL
        .iter()
        .filter(|s| s.class() != QuantumClass::ClassicalOnly)
    {
        assert_eq!(
            s.judge_at(UcrsYear::new(u16::MAX)),
            Ok(YearStanding::NotTimeLimited)
        );
    }
}
