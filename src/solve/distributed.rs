// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Asynchronous and consensus unfold with merged certificates (`UNFOLD-DISTRIBUTED`, Laws L7, L10).

use core::fmt;

use crate::solve::surrogate_certified::{CertificateKind, CertificateRefusal, CheckedCertificate};

/// One participant's local state and independently checkable certificate in a distributed unfold.
#[derive(Debug, Clone, PartialEq)]
pub struct DistributedParticipant {
    /// Node identifier.
    pub node_id: String,
    /// Local iterate value.
    pub local_state: f64,
    /// Local residual certificate.
    pub certificate: CertificateKind,
    /// Local energy expended (joules).
    pub energy_joules: f64,
}

/// Merged consensus result carrying verified participant certificates and total energy.
#[derive(Debug, Clone, PartialEq)]
pub struct MergedCertificate {
    /// Consensus state (arithmetic mean across participants).
    pub consensus_state: f64,
    /// Maximum pairwise disagreement `max_i |x_i - consensus|`.
    pub max_disagreement: f64,
    /// Summed energy across all participants (joules).
    pub total_energy_joules: f64,
    /// Sealed checked certificates of every participant.
    pub checked_certificates: Vec<CheckedCertificate>,
}

/// Typed refusals for distributed consensus unfold.
#[derive(Debug, Clone, PartialEq)]
pub enum DistributedRefusal {
    /// No participants were supplied.
    EmptyParticipants,
    /// Non-finite state or negative energy on a participant.
    InvalidParticipantState(String),
    /// Disagreement exceeds the consensus tolerance.
    ConsensusNotReached {
        /// Observed maximum disagreement.
        disagreement: f64,
        /// Required tolerance.
        tolerance: f64,
    },
    /// One participant's certificate failed independent exact verification.
    CertificateFailed(CertificateRefusal),
}

impl fmt::Display for DistributedRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyParticipants => write!(f, "distributed unfold requires at least one participant"),
            Self::InvalidParticipantState(id) => write!(f, "invalid participant state on {id}"),
            Self::ConsensusNotReached {
                disagreement,
                tolerance,
            } => write!(f, "consensus disagreement {disagreement} exceeds tolerance {tolerance}"),
            Self::CertificateFailed(r) => write!(f, "participant certificate failed: {r:?}"),
        }
    }
}

impl std::error::Error for DistributedRefusal {}

/// Run synchronous or asynchronous consensus merge across participants, verifying every
/// participant's [`CertificateKind`] and checking consensus agreement within `tolerance`.
pub fn merge_consensus_unfold(
    participants: &[DistributedParticipant],
    tolerance: f64,
) -> Result<MergedCertificate, DistributedRefusal> {
    if participants.is_empty() {
        return Err(DistributedRefusal::EmptyParticipants);
    }
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(DistributedRefusal::InvalidParticipantState("tolerance".to_owned()));
    }
    let mut sum_state = 0.0;
    let mut total_energy = 0.0;
    let mut checked = Vec::with_capacity(participants.len());

    for p in participants {
        if !p.local_state.is_finite() || !p.energy_joules.is_finite() || p.energy_joules < 0.0 {
            return Err(DistributedRefusal::InvalidParticipantState(p.node_id.clone()));
        }
        let cert = p
            .certificate
            .check()
            .map_err(DistributedRefusal::CertificateFailed)?;
        checked.push(cert);
        sum_state += p.local_state;
        total_energy += p.energy_joules;
    }

    let consensus_state = sum_state / (participants.len() as f64);
    let mut max_disagreement = 0.0_f64;
    for p in participants {
        let d = (p.local_state - consensus_state).abs();
        if d > max_disagreement {
            max_disagreement = d;
        }
    }
    if max_disagreement > tolerance {
        return Err(DistributedRefusal::ConsensusNotReached {
            disagreement: max_disagreement,
            tolerance,
        });
    }

    Ok(MergedCertificate {
        consensus_state,
        max_disagreement,
        total_energy_joules: total_energy,
        checked_certificates: checked,
    })
}
