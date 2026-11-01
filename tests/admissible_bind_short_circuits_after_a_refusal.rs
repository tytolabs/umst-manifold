// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Proof of ADMISSIBLE-BIND-SHORT-CIRCUITS-AFTER-A-REFUSAL: the admissibility carrier is a sum, admitted or refused,
//! and bind returns a refusal without calling the next arrow, so a refused intermediate never drives a later
//! computation; the left- and right-identity and associativity laws hold on fixtures (FORMAL-UNFOLD-KLEISLI-LAWS).

use umst_manifold::gate::verdict::AdmissibilityVerdict;
use umst_manifold::gate::{Admissible, KleisliAdmissibilityResult};

/// The witness a refused carrier holds (read by pattern; the carrier exposes its variants).
fn witness_of<A: Clone>(m: &Admissible<A>) -> Option<&A> {
    match m {
        Admissible::Refused { witness, .. } => witness.as_ref(),
        Admissible::Admitted { .. } => None,
    }
}
fn refused(value: i32, why: &str) -> Admissible<i32> {
    Admissible::judged(
        value,
        KleisliAdmissibilityResult::from_verdict(
            AdmissibilityVerdict::Unknown,
            0.0,
            Some(why.into()),
        ),
    )
}

/// What a carrier states: admitted with its value, or refused with its reason; equal carriers state the same.
fn stated(m: &Admissible<i32>) -> (bool, Option<i32>, Option<String>) {
    (
        m.is_admissible(),
        m.value().copied(),
        m.result().violation.clone(),
    )
}

fn inc(x: i32) -> Admissible<i32> {
    Admissible::pure(x + 1)
}

fn refuse_odd(x: i32) -> Admissible<i32> {
    if x % 2 == 0 {
        Admissible::pure(x / 2)
    } else {
        refused(x, "odd")
    }
}

#[test]
fn binding_a_refused_carrier_to_a_panicking_arrow_returns_the_refusal_without_running_it() {
    let out: Admissible<i32> =
        refused(7, "blocked").bind(|_| panic!("a refused value reached the next arrow"));
    assert!(!out.is_admissible());
    assert_eq!(out.value(), None);
    assert_eq!(
        witness_of(&out),
        None,
        "a refusal crossing a bind carries no witness"
    );
    assert_eq!(out.result().violation.as_deref(), Some("blocked"));
}

#[test]
fn an_arrows_own_refusal_keeps_its_judged_value_as_a_witness_only() {
    let m = refused(5, "odd");
    assert_eq!(m.value(), None);
    assert_eq!(witness_of(&m), Some(&5));
}

#[test]
fn the_kleisli_laws_hold_on_fixtures() {
    let arrows: [fn(i32) -> Admissible<i32>; 2] = [inc, refuse_odd];
    let carriers = [
        Admissible::pure(4),
        Admissible::pure(3),
        refused(2, "start"),
    ];
    for a in [0, 1, 4, 7] {
        for f in arrows {
            // left identity: pure(a) >>= f == f(a)
            assert_eq!(
                stated(&Admissible::pure(a).bind(f)),
                stated(&f(a)),
                "left identity at {a}"
            );
        }
    }
    for m in &carriers {
        // right identity: m >>= pure == m
        assert_eq!(
            stated(&m.clone().bind(Admissible::pure)),
            stated(m),
            "right identity"
        );
        for f in arrows {
            for g in arrows {
                // associativity: (m >>= f) >>= g == m >>= (x -> f(x) >>= g)
                let left = m.clone().bind(f).bind(g);
                let right = m.clone().bind(|x| f(x).bind(g));
                assert_eq!(stated(&left), stated(&right), "associativity");
            }
        }
    }
}
