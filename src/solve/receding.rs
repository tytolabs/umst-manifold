// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Receding-horizon unfold with terminal Lyapunov certificate and barrier gate
//! (`UNFOLD-RECEDING`, Law L3).

use core::fmt;

use crate::solve::surrogate_certified::{
    CertificateKind, CertificateRefusal, CheckedCertificate, LyapunovCert,
};

/// Result of a certified receding-horizon step.
#[derive(Debug, Clone, PartialEq)]
pub struct RecedingStepOutcome {
    /// Number of horizon steps evaluated.
    pub horizon: usize,
    /// Minimum safety barrier value observed across the horizon (`>= 0`).
    pub min_barrier_margin: f64,
    /// Sealed terminal Lyapunov certificate verifying Law L3.
    pub terminal_certificate: CheckedCertificate,
}

/// Typed refusals for receding-horizon unfold.
#[derive(Debug, Clone, PartialEq)]
pub enum RecedingRefusal {
    /// Horizon must contain at least one step.
    EmptyHorizon,
    /// Barrier value violated safety (`h(x_k) < 0`) or was non-finite.
    BarrierViolated {
        /// Step index in the horizon.
        step: usize,
        /// Observed barrier margin.
        margin: f64,
    },
    /// Terminal Lyapunov certificate failed exact verification.
    TerminalLyapunovFailed(CertificateRefusal),
}

impl fmt::Display for RecedingRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyHorizon => write!(f, "receding-horizon unfold requires non-empty horizon"),
            Self::BarrierViolated { step, margin } => {
                write!(f, "barrier violated at horizon step {step}: margin={margin}")
            }
            Self::TerminalLyapunovFailed(r) => write!(f, "terminal Lyapunov certificate failed: {r:?}"),
        }
    }
}

impl std::error::Error for RecedingRefusal {}

/// Certify a receding-horizon rollout: every step must satisfy the barrier gate `margin >= 0`
/// and the terminal state must pass the exact [`LyapunovCert`] check.
pub fn certify_receding_horizon(
    barrier_margins: &[f64],
    terminal_lyapunov: LyapunovCert,
) -> Result<RecedingStepOutcome, RecedingRefusal> {
    if barrier_margins.is_empty() {
        return Err(RecedingRefusal::EmptyHorizon);
    }
    let mut min_margin = f64::INFINITY;
    for (step, &m) in barrier_margins.iter().enumerate() {
        if !m.is_finite() || m < 0.0 {
            return Err(RecedingRefusal::BarrierViolated { step, margin: m });
        }
        if m < min_margin {
            min_margin = m;
        }
    }
    let terminal_certificate = CertificateKind::Lyapunov(terminal_lyapunov)
        .check()
        .map_err(RecedingRefusal::TerminalLyapunovFailed)?;
    Ok(RecedingStepOutcome {
        horizon: barrier_margins.len(),
        min_barrier_margin: min_margin,
        terminal_certificate,
    })
}
