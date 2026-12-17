// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `UNFOLD-DISTRIBUTED` (Laws L7, L10).

use umst_manifold::solve::distributed::{
    merge_consensus_unfold, DistributedParticipant, DistributedRefusal,
};
use umst_manifold::solve::surrogate_certified::{CertificateKind, ResidualCert};
use umst_algebra::ExactRat;

fn ok_cert() -> CertificateKind {
    CertificateKind::Residual(ResidualCert {
        residual_hi: ExactRat::new(1, 1000).expect("rat"),
        tolerance: ExactRat::new(1, 100).expect("rat"),
    })
}

#[test]
fn consensus_unfold_merges_verified_certificates_and_sums_energy() {
    let participants = vec![
        DistributedParticipant {
            node_id: "node-a".to_owned(),
            local_state: 1.001,
            certificate: ok_cert(),
            energy_joules: 2.5,
        },
        DistributedParticipant {
            node_id: "node-b".to_owned(),
            local_state: 0.999,
            certificate: ok_cert(),
            energy_joules: 3.0,
        },
    ];
    let merged = merge_consensus_unfold(&participants, 0.01).expect("consensus");
    assert!((merged.consensus_state - 1.0).abs() < 1e-12);
    assert!(merged.max_disagreement <= 0.01);
    assert!((merged.total_energy_joules - 5.5).abs() < 1e-12);
    assert_eq!(merged.checked_certificates.len(), 2);
}

#[test]
fn disagreement_above_tolerance_and_empty_participants_refused() {
    assert_eq!(
        merge_consensus_unfold(&[], 0.01),
        Err(DistributedRefusal::EmptyParticipants)
    );
    let diverging = vec![
        DistributedParticipant {
            node_id: "node-a".to_owned(),
            local_state: 0.0,
            certificate: ok_cert(),
            energy_joules: 1.0,
        },
        DistributedParticipant {
            node_id: "node-b".to_owned(),
            local_state: 2.0,
            certificate: ok_cert(),
            energy_joules: 1.0,
        },
    ];
    assert!(matches!(
        merge_consensus_unfold(&diverging, 0.05),
        Err(DistributedRefusal::ConsensusNotReached { .. })
    ));
}
