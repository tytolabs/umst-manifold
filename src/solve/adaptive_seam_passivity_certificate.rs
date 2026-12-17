// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Adaptive seam passivity certificate: typed seam-face dissipation sum, GENERIC degeneracy
//! verification (`L · dS = 0` and `M · dE = 0`, Laws L-D and L-I), and per-macro-step
//! discrete control-barrier certification through [`umst_algebra::discrete_cbf::discrete_cbf`].
//!
//! Every seam carries a [`FaceLaw`] payload tagged with its unique `face_id`. Any spurious
//! energy source (`dissipation < 0`) or GENERIC degeneracy violation on any face is refused
//! by name and localised to that exact `face_id`.

use core::cmp::Ordering;
use core::fmt;
use std::collections::BTreeSet;

use umst_algebra::discrete_cbf::{
    discrete_cbf, BarrierRate, BarrierRateRefuse, CbfVerdict, ExactRat,
};
use umst_math::local_gravity::RatRefusal;

use crate::solve::atlas::FaceLaw;

/// One seam face carrying its [`FaceLaw`] payload, exact dissipation, and GENERIC degeneracy
/// residuals (`L · dS` and `M · dE`).
#[derive(Debug, Clone, PartialEq)]
pub struct SeamFacePayload<S> {
    /// Unique identifier of this seam face, reported verbatim on refusal.
    pub face_id: u64,
    /// Seam flux law between the two adjacent cover cells.
    pub face_law: FaceLaw<S>,
    /// Exact non-negative dissipation across this face (`>= 0`; negative indicates an energy source).
    pub dissipation: ExactRat,
    /// GENERIC reversible degeneracy residual `L · dS` (must vanish identically).
    pub l_ds: ExactRat,
    /// GENERIC dissipative degeneracy residual `M · dE` (must vanish identically).
    pub m_de: ExactRat,
}

/// Per-macro-step barrier input forwarded to [`discrete_cbf`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroStepBarrierInput {
    /// Barrier value at the previous macro-step (`None` for the initial macro-step).
    pub h_prev: Option<ExactRat>,
    /// Barrier value at the current macro-step (`h_{k+1}`).
    pub h_next: ExactRat,
    /// Discrete CBF decay rate `gamma` in `(0, 1]`.
    pub gamma: ExactRat,
}

/// Certified seam passivity verdict across all seam faces and one macro-step.
#[derive(Debug, Clone, PartialEq)]
pub struct SeamPassivityCertificate {
    /// Number of seam faces certified.
    pub face_count: usize,
    /// Ordered list of certified `face_id`s matching the input seam slice.
    pub face_ids: Vec<u64>,
    /// Exact rational sum of dissipation over all seam faces (`>= 0`).
    pub total_dissipation: ExactRat,
    /// Finite sum of `FaceLaw::flux` across all seam faces.
    pub total_face_flux: f64,
    /// Exact discrete CBF verdict from [`discrete_cbf`].
    pub cbf_verdict: CbfVerdict,
}

/// Typed refusals for adaptive seam passivity certification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeamPassivityRefusal {
    /// At least one seam face is required to certify seam passivity.
    EmptySeamSet,
    /// Two seam entries shared the same `face_id`.
    DuplicateFaceId {
        /// Conflicting seam face identifier.
        face_id: u64,
    },
    /// A seam [`FaceLaw`] carried a non-finite flux.
    NonFiniteFaceFlux {
        /// Offending seam face identifier.
        face_id: u64,
    },
    /// A seam face injected energy (`dissipation < 0`), localised to its exact `face_id`.
    FaceEnergySource {
        /// Exact face where the energy source was injected.
        face_id: u64,
        /// Negative dissipation observed on `face_id`.
        dissipation: ExactRat,
    },
    /// GENERIC degeneracy (`L · dS = 0` and `M · dE = 0`) failed on a seam face.
    GenericDegeneracyViolated {
        /// Exact face where GENERIC degeneracy failed.
        face_id: u64,
        /// Observed `L · dS` residual.
        l_ds: ExactRat,
        /// Observed `M · dE` residual.
        m_de: ExactRat,
    },
    /// The discrete CBF decay rate `gamma` lay outside `(0, 1]`.
    InvalidBarrierRate(BarrierRateRefuse),
    /// The macro-step failed the discrete control-barrier condition.
    MacroStepBarrierViolated {
        /// Exact verdict returned by [`discrete_cbf`].
        verdict: CbfVerdict,
    },
    /// Exact rational arithmetic overflowed `i128`.
    ArithmeticOverflow(RatRefusal),
}

impl fmt::Display for SeamPassivityRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySeamSet => write!(f, "seam passivity refusal: empty seam set"),
            Self::DuplicateFaceId { face_id } => {
                write!(f, "seam passivity refusal: duplicate face_id {face_id}")
            }
            Self::NonFiniteFaceFlux { face_id } => {
                write!(f, "seam passivity refusal: non-finite flux on face_id {face_id}")
            }
            Self::FaceEnergySource {
                face_id,
                dissipation,
            } => write!(
                f,
                "seam passivity refusal: energy source on face_id {face_id} (dissipation={dissipation:?})"
            ),
            Self::GenericDegeneracyViolated {
                face_id,
                l_ds,
                m_de,
            } => write!(
                f,
                "seam passivity refusal: GENERIC degeneracy violated on face_id {face_id} (L*dS={l_ds:?}, M*dE={m_de:?})"
            ),
            Self::InvalidBarrierRate(e) => {
                write!(f, "seam passivity refusal: invalid barrier rate {e:?}")
            }
            Self::MacroStepBarrierViolated { verdict } => {
                write!(f, "seam passivity refusal: macro-step discrete CBF violated ({verdict:?})")
            }
            Self::ArithmeticOverflow(e) => {
                write!(f, "seam passivity refusal: exact rational overflow ({e:?})")
            }
        }
    }
}

impl std::error::Error for SeamPassivityRefusal {}

/// Certify seam passivity across a set of [`SeamFacePayload`] faces and one macro-step barrier.
///
/// Checks, in order:
/// 1. Non-empty seam set and unique `face_id`s.
/// 2. Finite [`FaceLaw::flux`] on every face.
/// 3. GENERIC degeneracy (`L · dS = 0` and `M · dE = 0`) on every face, localised to `face_id`.
/// 4. Non-negative dissipation (`dissipation >= 0`) on every face, refusing any energy source
///    with [`SeamPassivityRefusal::FaceEnergySource`] carrying the exact offending `face_id`.
/// 5. Exact rational sum of seam dissipation and finite sum of face fluxes.
/// 6. Per-macro-step barrier admissibility through [`discrete_cbf`].
///
/// # Errors
/// Returns a typed [`SeamPassivityRefusal`] naming the exact offending `face_id` or macro-step
/// barrier refusal.
pub fn certify_seam_passivity<S>(
    seams: &[SeamFacePayload<S>],
    barrier: MacroStepBarrierInput,
) -> Result<SeamPassivityCertificate, SeamPassivityRefusal> {
    if seams.is_empty() {
        return Err(SeamPassivityRefusal::EmptySeamSet);
    }

    let mut seen = BTreeSet::new();
    let mut face_ids = Vec::with_capacity(seams.len());
    let mut total_dissipation = ExactRat::ZERO;
    let mut total_face_flux = f64::from(0_i32);

    for seam in seams {
        if !seen.insert(seam.face_id) {
            return Err(SeamPassivityRefusal::DuplicateFaceId {
                face_id: seam.face_id,
            });
        }
        if !seam.face_law.flux.is_finite() {
            return Err(SeamPassivityRefusal::NonFiniteFaceFlux {
                face_id: seam.face_id,
            });
        }
        if seam.l_ds.sign() != Ordering::Equal || seam.m_de.sign() != Ordering::Equal {
            return Err(SeamPassivityRefusal::GenericDegeneracyViolated {
                face_id: seam.face_id,
                l_ds: seam.l_ds,
                m_de: seam.m_de,
            });
        }
        if seam.dissipation.sign() == Ordering::Less {
            return Err(SeamPassivityRefusal::FaceEnergySource {
                face_id: seam.face_id,
                dissipation: seam.dissipation,
            });
        }
        total_dissipation = total_dissipation
            .checked_add(seam.dissipation)
            .map_err(SeamPassivityRefusal::ArithmeticOverflow)?;
        total_face_flux += seam.face_law.flux;
        face_ids.push(seam.face_id);
    }

    let rate =
        BarrierRate::try_new(barrier.gamma).map_err(SeamPassivityRefusal::InvalidBarrierRate)?;
    let cbf_verdict = discrete_cbf(barrier.h_prev, barrier.h_next, rate)
        .map_err(SeamPassivityRefusal::ArithmeticOverflow)?;
    if !cbf_verdict.admits() {
        return Err(SeamPassivityRefusal::MacroStepBarrierViolated {
            verdict: cbf_verdict,
        });
    }

    Ok(SeamPassivityCertificate {
        face_count: seams.len(),
        face_ids,
        total_dissipation,
        total_face_flux,
        cbf_verdict,
    })
}
