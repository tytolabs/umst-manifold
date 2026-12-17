// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Certified surrogate acceptance (`SURROGATE-CERTIFIED-ACCEPTANCE`, Law L-J).
//!
//! A [`Proposer`] produces a candidate proposal paired with an exact [`CertificateKind`] checked
//! over [`umst_math::exact::ExactRat`]. Only [`certify_proposal`] can construct the sealed
//! [`Certified`] wrapper after running [`CertificateKind::check`].
//!
//! ```compile_fail
//! use umst_manifold::solve::surrogate_certified::{Certified, CheckedCertificate};
//! // Forging Certified without passing CertificateKind::check() must not compile.
//! fn forge(cert: CheckedCertificate) -> Certified<f64> {
//!     Certified { proposal: 1.0_f64, certificate: cert }
//! }
//! ```

use core::fmt;

use umst_algebra::ExactRat;

/// Exact residual upper bound vs tolerance certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResidualCert {
    /// Exact rational upper bound on the residual norm.
    pub residual_hi: ExactRat,
    /// Exact rational convergence tolerance (`> 0`).
    pub tolerance: ExactRat,
}

/// Exact discrete Lyapunov / storage-function inequality certificate (Law L3):
/// `storage_after - storage_before <= supply - dissipation`, with `dissipation >= 0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LyapunovCert {
    /// Storage energy before the step.
    pub storage_before: ExactRat,
    /// Storage energy after the step.
    pub storage_after: ExactRat,
    /// External energy supply during the step.
    pub supply: ExactRat,
    /// Non-negative internal dissipation during the step.
    pub dissipation: ExactRat,
}

/// Independently checkable certificate kinds for surrogate and unfold acceptance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CertificateKind {
    /// Exact residual bound vs tolerance.
    Residual(ResidualCert),
    /// Discrete Lyapunov storage-dissipation inequality (Law L3).
    Lyapunov(LyapunovCert),
}

/// Typed refusals returned when exact certificate checking fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertificateRefusal {
    /// Tolerance must be strictly positive.
    NonPositiveTolerance,
    /// Residual upper bound exceeds tolerance.
    ResidualExceedsTolerance {
        /// Observed residual upper bound.
        residual_hi: ExactRat,
        /// Required tolerance.
        tolerance: ExactRat,
    },
    /// Dissipation is negative (violates Second Law).
    NegativeDissipation,
    /// Storage increase exceeds `supply - dissipation`.
    LyapunovViolated,
    /// Exact rational arithmetic overflow.
    ArithmeticOverflow,
}

impl fmt::Display for CertificateRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonPositiveTolerance => write!(f, "certificate tolerance must be strictly positive"),
            Self::ResidualExceedsTolerance {
                residual_hi,
                tolerance,
            } => write!(f, "residual {residual_hi:?} exceeds tolerance {tolerance:?}"),
            Self::NegativeDissipation => write!(f, "negative dissipation violates Second Law"),
            Self::LyapunovViolated => write!(f, "discrete Lyapunov inequality violated"),
            Self::ArithmeticOverflow => write!(f, "exact rational arithmetic overflow"),
        }
    }
}

impl std::error::Error for CertificateRefusal {}

/// Sealed witness that a [`CertificateKind`] passed its independent exact checker.
///
/// The inner field is private: [`CertificateKind::check`] is the sole constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CheckedCertificate {
    kind: CertificateKind,
}

impl CheckedCertificate {
    /// Read-only view of the checked certificate kind.
    #[must_use]
    pub const fn kind(&self) -> &CertificateKind {
        &self.kind
    }
}

impl CertificateKind {
    /// Run the independent exact checker and return a sealed [`CheckedCertificate`] on success.
    pub fn check(self) -> Result<CheckedCertificate, CertificateRefusal> {
        let zero = ExactRat::int(0);
        match self {
            Self::Residual(c) => {
                if c.tolerance <= zero {
                    return Err(CertificateRefusal::NonPositiveTolerance);
                }
                if c.residual_hi < zero || c.residual_hi > c.tolerance {
                    return Err(CertificateRefusal::ResidualExceedsTolerance {
                        residual_hi: c.residual_hi,
                        tolerance: c.tolerance,
                    });
                }
            }
            Self::Lyapunov(c) => {
                if c.dissipation < zero {
                    return Err(CertificateRefusal::NegativeDissipation);
                }
                let lhs = c
                    .storage_after
                    .checked_sub(c.storage_before)
                    .map_err(|_| CertificateRefusal::ArithmeticOverflow)?;
                let rhs = c
                    .supply
                    .checked_sub(c.dissipation)
                    .map_err(|_| CertificateRefusal::ArithmeticOverflow)?;
                if lhs > rhs {
                    return Err(CertificateRefusal::LyapunovViolated);
                }
            }
        }
        Ok(CheckedCertificate { kind: self })
    }
}

/// A surrogate proposer that outputs a candidate state together with an independently checkable
/// [`CertificateKind`].
pub trait Proposer {
    /// Input query type.
    type Query;
    /// Proposed output type.
    type Proposal;

    /// Produce a candidate proposal and its unverified certificate claim.
    fn propose(&self, query: &Self::Query) -> (Self::Proposal, CertificateKind);
}

/// Sealed wrapper witnessing that `proposal` passed independent exact verification via
/// [`CertificateKind::check`] (Law L-J).
///
/// Both fields are private; [`certify_proposal`] is the sole constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certified<T> {
    proposal: T,
    certificate: CheckedCertificate,
}

impl<T> Certified<T> {
    /// Read-only view of the certified proposal.
    #[must_use]
    pub const fn proposal(&self) -> &T {
        &self.proposal
    }

    /// Read-only view of the sealed [`CheckedCertificate`].
    #[must_use]
    pub const fn certificate(&self) -> &CheckedCertificate {
        &self.certificate
    }
}

/// Run `proposer.propose(query)` and certify the returned [`CertificateKind`] through its
/// independent exact checker. Refuses with [`CertificateRefusal`] if the certificate fails.
pub fn certify_proposal<P: Proposer>(
    proposer: &P,
    query: &P::Query,
) -> Result<Certified<P::Proposal>, CertificateRefusal> {
    let (proposal, claim) = proposer.propose(query);
    let certificate = claim.check()?;
    Ok(Certified {
        proposal,
        certificate,
    })
}
