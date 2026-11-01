// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Proof of SEMANTIC-CBF-CARRIES-THE-SIGNED-NET-DISSIPATION: the hot semantic gate judges the signed net dissipation
//! into a typed entropy debit. A net dissipation inside the tolerance band below zero is admitted as
//! `WithinTolerance` carrying its signed value and deducts no entropy; a non-negative one is deducted unchanged; one
//! below the band and a non-finite one are typed refusals, never clamped to zero.

use umst_manifold::gate::semantic_cbf::{
    gate_semantic_hot_debit, SemanticCBF, SemanticCbfReject, SemanticEntropyDebit,
};
use umst_manifold::runtime::catalog::CatalogLock;

/// The tolerance band of the fixture updates [J] (a test input, no material value).
const TOLERANCE_J: f64 = 1.0e-6;

fn gate(net_dissipation: f64) -> Result<SemanticEntropyDebit, SemanticCbfReject> {
    let lock = CatalogLock::from_bundled().expect("the bundled catalog lock parses");
    let mut cbf = SemanticCBF::chair_fixture();
    gate_semantic_hot_debit(&mut cbf, &lock, net_dissipation, 0.0, TOLERANCE_J, None)
        .map(|record| record.debit)
}

#[test]
fn a_net_dissipation_within_the_band_below_zero_is_recorded_signed_and_deducts_no_entropy() {
    let net = -TOLERANCE_J / 2.0;
    assert_eq!(
        gate(net),
        Ok(SemanticEntropyDebit::WithinTolerance {
            net,
            tolerance: TOLERANCE_J
        })
    );
}

#[test]
fn a_positive_net_dissipation_is_deducted_unchanged() {
    let net = 3.0 * TOLERANCE_J;
    assert_eq!(
        gate(net),
        Ok(SemanticEntropyDebit::Deducted {
            entropy_joules: net
        })
    );
    assert_eq!(
        gate(0.0),
        Ok(SemanticEntropyDebit::Deducted {
            entropy_joules: 0.0
        })
    );
}

#[test]
fn a_net_dissipation_below_the_band_and_a_non_finite_one_are_refused() {
    assert!(matches!(
        gate(-2.0 * TOLERANCE_J),
        Err(SemanticCbfReject::SemanticInadmissible { .. })
    ));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            matches!(gate(bad), Err(SemanticCbfReject::NonFiniteMargin { .. })),
            "{bad} is refused as non-finite"
        );
    }
}
