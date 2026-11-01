// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tensor solve certificate at Converged (cell UNFOLD-TENSOR-STATE-CERTIFICATE).

/// Grid denominator for dyadic lift (Policy: picoscale grid for float residuals).
pub const RESIDUAL_LIFT_DENOMINATOR: i128 = 1_000_000_000_000;

/// Why a certificate lift fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TensorCertificateRefusal {
    /// State is not converged.
    NotConverged,
    /// Lift to rationals failed.
    NonRationalComponent,
}

/// Converged marker for a tensor solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Converged;

/// Burn-side residual before lift, as fixed-point micro-units over [`RESIDUAL_LIFT_DENOMINATOR`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TensorResidual {
    /// Maximum absolute component in micro-units.
    pub max_abs_micro: i128,
}

/// Exact certificate after lift at Converged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorStateCertificate {
    /// Residual upper bound as exact rational num/den.
    pub residual_num: i128,
    /// Denominator (the lift grid).
    pub residual_den: i128,
}

/// Lift a converged residual to an exact certificate.
pub fn certificate_at_converged(
    status: Result<Converged, TensorCertificateRefusal>,
    residual: TensorResidual,
) -> Result<TensorStateCertificate, TensorCertificateRefusal> {
    status?;
    if residual.max_abs_micro < 0 {
        return Err(TensorCertificateRefusal::NonRationalComponent);
    }
    Ok(TensorStateCertificate {
        residual_num: residual.max_abs_micro,
        residual_den: RESIDUAL_LIFT_DENOMINATOR,
    })
}
