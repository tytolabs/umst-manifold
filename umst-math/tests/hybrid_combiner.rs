// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FORMAL-PQ-HYBRID-COMBINER-AND-DOWNGRADE-REFUSAL, runtime side.
//!
//! - The encoding is injective: generated component tuples that differ in any one component, at any byte, give
//!   distinct combiner inputs; generated tuples that differ anywhere give distinct inputs; each field sits at the
//!   fixed offset the suite gives it, in the order K1, K2, c1, c2, ek1, ek2, dom the filing states for SP 800-227
//!   §4.6.3 (Cited-unopened until PQ-STANDARDS-CITATIONS-OPENED-AT-SOURCE).
//! - Downgrade is a typed refusal: a classical-only offer and a level-mismatched offer (a suite of another level, or
//!   an ML-KEM-1024 key under the level-3 suite) are each refused by value, and a refusal at any step refuses the
//!   composite.
//! - Edge cases: empty, short and long components, a boundary shift across c2, ek1 and ek2, an off-by-one c1, an
//!   unknown wire tag, a profile whose list is absent, a non-hybrid suite, a hybrid suite whose layout is absent, and
//!   concurrent calls.
//!
//! Only the encoding and the refusals are tested. The security of H (SHA3-256) is a hypothesis of the combiner's
//! argument and is not tested; the test checks only that K is H of the encoding.

use std::thread;

use umst_constants::pq_arith::codec::{reencode12, ENCODED12_BYTES};
use umst_math::crypto::hash::sha3_256;
use umst_math::crypto::kem::checked_key::{
    CheckedEncapsKey, MlKemSet, SharedKey, UncheckedEncapsKey, SYM_BYTES,
};
use umst_math::crypto::kem::hybrid::{
    admit_offer, combine, combiner_input, derive, layout, offer_from_tag, AgeComparison,
    ClassicalComponent, ClassicalScheme, ComponentFault, DomainAbsence, Field, HybridRefusal,
    PqComponent, AGE_RECIPIENT_COMPARISON, DOMAIN_LABEL, P384_LAYOUT_FOLLOW_UP, X25519_BYTES,
};
use umst_math::crypto::suite::{SuiteId, SuiteProfile, SuiteRefusal};

type TestResult = Result<(), String>;

fn err<E: std::fmt::Debug>(e: E) -> String {
    format!("{e:?}")
}

const SUITE: SuiteId = SuiteId::HybridX25519MlKem768;
const PROFILE: SuiteProfile = SuiteProfile::NistLevel3;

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

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next_u32() as u8).collect()
    }

    fn below(&mut self, n: usize) -> usize {
        self.next_u32() as usize % n
    }

    /// An encapsulation key for `set` that passes the FIPS 203 §7.2 checks: each polynomial re-encoded (every
    /// 12-bit segment below q), then a 32-byte ρ.
    fn checked_ek(&mut self, set: MlKemSet) -> Result<CheckedEncapsKey, String> {
        let mut ek = Vec::with_capacity(set.ek_len());
        for _ in 0..set.k() {
            let mut poly = [0u8; ENCODED12_BYTES];
            poly.copy_from_slice(&self.bytes(ENCODED12_BYTES));
            ek.extend_from_slice(&reencode12(&poly));
        }
        ek.extend_from_slice(&self.bytes(SYM_BYTES));
        UncheckedEncapsKey::new(set, ek).promote().map_err(err)
    }
}

/// One offer's components, owned.
#[derive(Clone)]
struct Tuple {
    k1: SharedKey,
    k2: Vec<u8>,
    c1: Vec<u8>,
    c2: Vec<u8>,
    ek1: CheckedEncapsKey,
    ek2: Vec<u8>,
}

impl Tuple {
    fn generate(g: &mut Lcg, set: MlKemSet) -> Result<Tuple, String> {
        let mut k1 = [0u8; SYM_BYTES];
        k1.copy_from_slice(&g.bytes(SYM_BYTES));
        Ok(Tuple {
            k1: SharedKey::new(k1),
            k2: g.bytes(X25519_BYTES),
            c1: g.bytes(set.ct_len()),
            c2: g.bytes(X25519_BYTES),
            ek1: g.checked_ek(set)?,
            ek2: g.bytes(X25519_BYTES),
        })
    }

    fn pq(&self) -> PqComponent<'_> {
        PqComponent {
            k: &self.k1,
            c: &self.c1,
            ek: &self.ek1,
        }
    }

    fn classical(&self) -> ClassicalComponent<'_> {
        ClassicalComponent {
            k: &self.k2,
            c: &self.c2,
            ek: &self.ek2,
        }
    }

    fn input(&self, required: SuiteProfile, offered: SuiteId) -> Result<Vec<u8>, HybridRefusal> {
        combiner_input(required, offered, &self.pq(), &self.classical())
            .map(|i| i.as_bytes().to_vec())
    }

    fn combine(
        &self,
        required: SuiteProfile,
        offered: SuiteId,
    ) -> Result<SharedKey, HybridRefusal> {
        combine(required, offered, &self.pq(), &self.classical())
    }

    /// The tuple with one byte of `field` changed at a generated position.
    fn mutate(&self, field: Field, g: &mut Lcg) -> Result<Tuple, String> {
        let flip = |v: &mut Vec<u8>, g: &mut Lcg| {
            let i = g.below(v.len());
            v[i] ^= 1 + (g.next_u32() % 255) as u8;
        };
        let mut t = self.clone();
        match field {
            Field::K1 => {
                let mut k = t.k1.as_bytes().to_vec();
                flip(&mut k, g);
                let mut a = [0u8; SYM_BYTES];
                a.copy_from_slice(&k);
                t.k1 = SharedKey::new(a);
            }
            Field::K2 => flip(&mut t.k2, g),
            Field::C1 => flip(&mut t.c1, g),
            Field::C2 => flip(&mut t.c2, g),
            Field::Ek1 => {
                // Change ρ (the last 32 bytes), so the key still passes the §7.2 checks.
                let mut ek = t.ek1.as_bytes().to_vec();
                let i = ek.len() - SYM_BYTES + g.below(SYM_BYTES);
                ek[i] ^= 1 + (g.next_u32() % 255) as u8;
                t.ek1 = UncheckedEncapsKey::new(t.ek1.set(), ek)
                    .promote()
                    .map_err(err)?;
            }
            Field::Ek2 => flip(&mut t.ek2, g),
            Field::Dom => return Err("dom is fixed by the suite, not a component".into()),
        }
        Ok(t)
    }
}

const COMPONENTS: [Field; 6] = [
    Field::K1,
    Field::K2,
    Field::C1,
    Field::C2,
    Field::Ek1,
    Field::Ek2,
];

#[test]
fn a_tuple_differing_in_any_one_component_gives_a_distinct_encoding() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0001);
    let mut compared = 0usize;
    for _ in 0..64 {
        let base = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
        let e0 = base.input(PROFILE, SUITE).map_err(err)?;
        for field in COMPONENTS {
            let other = base.mutate(field, &mut g)?;
            let e1 = other.input(PROFILE, SUITE).map_err(err)?;
            if e0 == e1 {
                return Err(format!("a change in {field:?} left the encoding unchanged"));
            }
            compared += 1;
        }
    }
    if compared != 64 * COMPONENTS.len() {
        return Err(format!("compared {compared} pairs"));
    }
    Ok(())
}

#[test]
fn generated_distinct_tuples_give_distinct_encodings() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0002);
    let mut seen = std::collections::HashMap::new();
    for n in 0..256 {
        let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
        let e = t.input(PROFILE, SUITE).map_err(err)?;
        let key = (
            t.k1,
            t.k2.clone(),
            t.c1.clone(),
            t.c2.clone(),
            t.ek1.as_bytes().to_vec(),
            t.ek2.clone(),
        );
        if let Some(prev) = seen.insert(e, (n, key.clone())) {
            if prev.1 != key {
                return Err(format!("tuples {} and {n} share an encoding", prev.0));
            }
        }
    }
    if seen.len() != 256 {
        return Err(format!("{} distinct encodings of 256 tuples", seen.len()));
    }
    Ok(())
}

#[test]
fn each_field_sits_at_its_fixed_offset_in_the_filing_order() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0003);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    let input = combiner_input(PROFILE, SUITE, &t.pq(), &t.classical()).map_err(err)?;
    let l = layout(SUITE).map_err(err)?;
    if input.layout() != l || l.suite() != SUITE {
        return Err(format!("layout {:?} for {SUITE:?}", input.layout()));
    }
    if l.pq_set() != MlKemSet::MlKem768 || l.classical() != ClassicalScheme::X25519 {
        return Err(format!("layout {l:?}"));
    }
    let e = input.as_bytes();
    if e.len() != l.input_len() {
        return Err(format!("length {} against {}", e.len(), l.input_len()));
    }
    let dom = l.domain();
    if &dom[..DOMAIN_LABEL.len()] != DOMAIN_LABEL
        || dom[DOMAIN_LABEL.len()..] != SUITE.tag().to_be_bytes()
        || dom.len() != DOM_LEN
    {
        return Err(format!("dom {dom:?}"));
    }
    let want: [(Field, &[u8]); 7] = [
        (Field::K1, t.k1.as_bytes()),
        (Field::K2, &t.k2),
        (Field::C1, &t.c1),
        (Field::C2, &t.c2),
        (Field::Ek1, t.ek1.as_bytes()),
        (Field::Ek2, &t.ek2),
        (Field::Dom, &dom),
    ];
    let mut end = 0;
    for ((field, off, len), (wf, wb)) in l.fields().into_iter().zip(want) {
        if field != wf || off != end || len != wb.len() || e[off..off + len] != *wb {
            return Err(format!("{field:?} at {off}+{len}, expected {wf:?}"));
        }
        end = off + len;
    }
    if end != e.len() || Field::ORDER != l.fields().map(|f| f.0) {
        return Err(format!("fields end at {end} of {}", e.len()));
    }
    // The suite is read back from the last two bytes.
    let tag = u16::from_be_bytes([e[e.len() - 2], e[e.len() - 1]]);
    if offer_from_tag(tag) != Ok(SUITE) {
        return Err(format!("tag {tag:#06x} read back"));
    }
    Ok(())
}

/// The X25519MLKEM768 field lengths, written by hand and not read from the module: K1 32 bytes (FIPS 203 §2.4.1, a
/// shared key in 𝔹^32), c1 1088 and ek1 1184 bytes (FIPS 203 §8, Table 3, ML-KEM-768), and K2, c2, ek2 32 bytes each
/// (X25519, RFC 7748 §5, Cited-unopened until PQ-STANDARDS-CITATIONS-OPENED-AT-SOURCE). dom is the 24 bytes of "UMST hybrid KEM combiner" and a
/// 2-byte tag.
const K1_LEN: usize = 32;
const C1_LEN: usize = 1088;
const EK1_LEN: usize = 1184;
const X25519_LEN: usize = 32;
const DOM_LEN: usize = 24 + 2;

#[test]
fn the_layout_lengths_are_the_fips_203_and_x25519_byte_counts() -> TestResult {
    let want: [(Field, usize); 7] = [
        (Field::K1, K1_LEN),
        (Field::K2, X25519_LEN),
        (Field::C1, C1_LEN),
        (Field::C2, X25519_LEN),
        (Field::Ek1, EK1_LEN),
        (Field::Ek2, X25519_LEN),
        (Field::Dom, DOM_LEN),
    ];
    let l = layout(SUITE).map_err(err)?;
    for ((field, _, len), (wf, wl)) in l.fields().into_iter().zip(want) {
        if field != wf || len != wl {
            return Err(format!(
                "{field:?} has {len} bytes, expected {wf:?} with {wl}"
            ));
        }
    }
    // 32 + 32 + 1088 + 32 + 1184 + 32 + 26 = 2426.
    let total = 2426;
    let mut g = Lcg(0x4859_4252_4944_000b);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    let e = t.input(PROFILE, SUITE).map_err(err)?;
    if l.input_len() != total || e.len() != total {
        return Err(format!(
            "input {} and layout {} bytes, expected {total}",
            e.len(),
            l.input_len()
        ));
    }
    Ok(())
}

#[test]
fn the_key_is_h_of_the_encoding_and_a_function_of_its_inputs() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0004);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    let input = combiner_input(PROFILE, SUITE, &t.pq(), &t.classical()).map_err(err)?;
    let h = sha3_256::digest(input.as_bytes()).map_err(err)?;
    let k = t.combine(PROFILE, SUITE).map_err(err)?;
    if *k.as_bytes() != h || derive(&input).map_err(err)? != k {
        return Err("K is not SHA3-256 of the combiner input".into());
    }
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let t = t.clone();
            thread::spawn(move || t.combine(PROFILE, SUITE))
        })
        .collect();
    for hdl in handles {
        let r = hdl
            .join()
            .map_err(|_| "a combiner thread panicked".to_string())?;
        if r != Ok(k) {
            return Err(format!("concurrent call gave {r:?}"));
        }
    }
    Ok(())
}

#[test]
fn a_classical_only_offer_is_refused_by_value() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0005);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    let want = HybridRefusal::Downgrade {
        offered: SuiteId::ClassicalX25519,
        required: PROFILE,
    };
    let got = t.combine(PROFILE, SuiteId::ClassicalX25519);
    if got != Err(want) || admit_offer(PROFILE, SuiteId::ClassicalX25519) != Err(want) {
        return Err(format!("classical-only offer gave {got:?}"));
    }
    if !want.to_string().contains("X25519") {
        return Err(format!("refusal reads {want}"));
    }
    Ok(())
}

#[test]
fn a_level_mismatched_offer_is_refused_by_value() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0006);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    for offered in [SuiteId::HybridSecP384r1MlKem1024, SuiteId::MlKem1024] {
        let got = t.combine(PROFILE, offered);
        if got
            != Err(HybridRefusal::Downgrade {
                offered,
                required: PROFILE,
            })
        {
            return Err(format!("{offered:?} under {PROFILE:?} gave {got:?}"));
        }
    }
    // An ML-KEM-1024 component under the level-3 suite.
    let t1024 = Tuple::generate(&mut g, MlKemSet::MlKem1024)?;
    let got = t1024.combine(PROFILE, SUITE);
    let want = HybridRefusal::ComponentUnchecked {
        component: Field::Ek1,
        fault: ComponentFault::SetMismatch {
            expected: MlKemSet::MlKem768,
            got: MlKemSet::MlKem1024,
        },
    };
    if got != Err(want) {
        return Err(format!("ML-KEM-1024 component gave {got:?}"));
    }
    Ok(())
}

#[test]
fn every_suite_outside_the_profile_is_refused_before_any_component_is_read() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0007);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    // Components that would fail their checks: the gate must refuse first.
    let empty: [u8; 0] = [];
    let bad = ClassicalComponent {
        k: &empty,
        c: &empty,
        ek: &empty,
    };
    let mut admitted = 0;
    for offered in SuiteId::ALL {
        let got = combine(PROFILE, offered, &t.pq(), &bad);
        match PROFILE.admit(offered) {
            Err(_) => {
                let want = HybridRefusal::Downgrade {
                    offered,
                    required: PROFILE,
                };
                if got != Err(want) {
                    return Err(format!("{offered:?} gave {got:?}"));
                }
            }
            Ok(_) => {
                admitted += 1;
                if matches!(got, Ok(_) | Err(HybridRefusal::Downgrade { .. })) {
                    return Err(format!(
                        "{offered:?}, admitted by the profile, gave {got:?}"
                    ));
                }
            }
        }
    }
    if admitted != 3 {
        return Err(format!("{admitted} suites admitted"));
    }
    Ok(())
}

#[test]
fn a_refusal_at_any_step_refuses_the_composite() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0008);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    // The profile cannot judge: the CNSA 2.0 list is absent.
    match t.combine(SuiteProfile::Cnsa2, SUITE) {
        Err(HybridRefusal::ProfileUnjudged(SuiteRefusal::ProfileAbsent { suite, .. }))
            if suite == SUITE => {}
        other => return Err(format!("CNSA 2.0 gave {other:?}")),
    }
    // Admitted, but no hybrid domain.
    for offered in [SuiteId::MlKem768, SuiteId::MlDsa65] {
        let want = HybridRefusal::DomainUnknown {
            suite: Some(offered),
            absence: DomainAbsence::NotHybrid,
        };
        if t.combine(PROFILE, offered) != Err(want) {
            return Err(format!(
                "{offered:?} gave {:?}",
                t.combine(PROFILE, offered)
            ));
        }
    }
    // A hybrid whose classical lengths are absent.
    let want = HybridRefusal::DomainUnknown {
        suite: Some(SuiteId::HybridSecP384r1MlKem1024),
        absence: DomainAbsence::LayoutAbsent {
            follow_up: P384_LAYOUT_FOLLOW_UP,
        },
    };
    if layout(SuiteId::HybridSecP384r1MlKem1024) != Err(want)
        || P384_LAYOUT_FOLLOW_UP != "FORMAL-PQ-HYBRID-COMBINER-P384-LAYOUT"
    {
        return Err("the P-384 layout is not a typed absence".into());
    }
    // A wire tag that names no suite.
    let unknown = 0x0000;
    let want = HybridRefusal::DomainUnknown {
        suite: None,
        absence: DomainAbsence::UnknownTag { tag: unknown },
    };
    if offer_from_tag(unknown) != Err(want) || offer_from_tag(SUITE.tag()) != Ok(SUITE) {
        return Err(format!(
            "tag {unknown:#06x} gave {:?}",
            offer_from_tag(unknown)
        ));
    }
    Ok(())
}

#[test]
fn malformed_components_are_refused_by_value() -> TestResult {
    let mut g = Lcg(0x4859_4252_4944_0009);
    let t = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    let ct = MlKemSet::MlKem768.ct_len();
    let cases: Vec<(&str, Tuple, Field, usize, usize)> = vec![
        (
            "empty K2",
            Tuple {
                k2: vec![],
                ..t.clone()
            },
            Field::K2,
            X25519_BYTES,
            0,
        ),
        (
            "long K2",
            Tuple {
                k2: vec![0; 33],
                ..t.clone()
            },
            Field::K2,
            X25519_BYTES,
            33,
        ),
        (
            "empty c1",
            Tuple {
                c1: vec![],
                ..t.clone()
            },
            Field::C1,
            ct,
            0,
        ),
        (
            "short c1",
            Tuple {
                c1: vec![0; ct - 1],
                ..t.clone()
            },
            Field::C1,
            ct,
            ct - 1,
        ),
        (
            "long c1",
            Tuple {
                c1: vec![0; ct + 1],
                ..t.clone()
            },
            Field::C1,
            ct,
            ct + 1,
        ),
        (
            "empty c2",
            Tuple {
                c2: vec![],
                ..t.clone()
            },
            Field::C2,
            X25519_BYTES,
            0,
        ),
        (
            "short ek2",
            Tuple {
                ek2: vec![0; 31],
                ..t.clone()
            },
            Field::Ek2,
            X25519_BYTES,
            31,
        ),
        (
            "large ek2",
            Tuple {
                ek2: vec![0xff; 1 << 16],
                ..t.clone()
            },
            Field::Ek2,
            X25519_BYTES,
            1 << 16,
        ),
    ];
    for (name, case, component, expected, got) in cases {
        let want = HybridRefusal::ComponentUnchecked {
            component,
            fault: ComponentFault::Length { expected, got },
        };
        let r = case.combine(PROFILE, SUITE);
        if r != Err(want) {
            return Err(format!("{name} gave {r:?}"));
        }
    }
    Ok(())
}

#[test]
fn a_boundary_shift_across_c2_ek1_ek2_is_refused() -> TestResult {
    // Two tuples whose c2 ‖ ek1 ‖ ek2 are the same bytes, split at different points: the shifted one has a 33-byte
    // c2, an ek1 moved by one byte (still a key that passes the FIPS 203 §7.2 checks) and a 31-byte ek2. With the
    // classical lengths unchecked their encodings would be equal; the shifted one is refused at c2.
    let mut g = Lcg(0x4859_4252_4944_000a);
    let base = Tuple::generate(&mut g, MlKemSet::MlKem768)?;
    let set = MlKemSet::MlKem768;
    // ek1 = 0^(384k) ‖ ρ with ρ[0] = 0x10: shifted left by one byte, the last 12-bit segment of ek1[0 : 384k] is
    // 0x10 << 4 = 256, below q.
    let mut ek = vec![0u8; set.vector_bytes()];
    let mut rho = g.bytes(SYM_BYTES);
    rho[0] = 0x10;
    ek.extend_from_slice(&rho);
    let mut ek2 = g.bytes(X25519_BYTES);
    ek2[0] = 0;
    let t = Tuple {
        ek1: UncheckedEncapsKey::new(set, ek.clone())
            .promote()
            .map_err(err)?,
        ek2: ek2.clone(),
        ..base.clone()
    };
    let mut c2s = t.c2.clone();
    c2s.push(ek[0]);
    let mut eks = ek[1..].to_vec();
    eks.push(ek2[0]);
    let shifted = Tuple {
        c2: c2s,
        ek1: UncheckedEncapsKey::new(set, eks).promote().map_err(err)?,
        ek2: ek2[1..].to_vec(),
        ..t.clone()
    };
    let join =
        |x: &Tuple| -> Vec<u8> { [x.c2.as_slice(), x.ek1.as_bytes(), x.ek2.as_slice()].concat() };
    if join(&t) != join(&shifted) {
        return Err("the two splits do not join to the same bytes".into());
    }
    let a = t.input(PROFILE, SUITE).map_err(err)?;
    match shifted.input(PROFILE, SUITE) {
        Err(HybridRefusal::ComponentUnchecked {
            component: Field::C2,
            fault:
                ComponentFault::Length {
                    expected: X25519_BYTES,
                    got,
                },
        }) if got == X25519_BYTES + 1 => Ok(()),
        Ok(b) if a == b => Err("two different splits share one encoding".into()),
        Ok(b) => Err(format!(
            "the shifted split was admitted ({} bytes)",
            b.len()
        )),
        Err(e) => Err(format!("the shifted split gave {e:?}")),
    }
}

#[test]
fn the_age_recipient_comparison_is_a_typed_absence() -> TestResult {
    match AGE_RECIPIENT_COMPARISON {
        AgeComparison::Absent { follow_up, sources }
            if follow_up == "SEC-SEAL-SHARED-AEAD" && !sources.is_empty() =>
        {
            Ok(())
        }
        other => Err(format!("age comparison recorded as {other:?}")),
    }
}
