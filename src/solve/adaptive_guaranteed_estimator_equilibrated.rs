// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Adaptive guaranteed equilibrated estimator: Prager-Synge and frictional-contact exact rational
//! bounds (`GUARANTEED-ESTIMATOR-EQUILIBRATED`).

use core::fmt;

use umst_algebra::ExactRat;

/// Certified Prager-Synge equilibrated error bound:
/// `||u - u_h||_E^2 <= eta_flux_sq + eta_osc_sq` (exact rational upper bound).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PragerSyngeCertificate {
    /// Flux discrepancy squared `||sigma_eq - C eps(u_h)||_{C^{-1}}^2 >= 0`.
    pub flux_discrepancy_sq: ExactRat,
    /// Data oscillation remainder squared `>= 0`.
    pub oscillation_sq: ExactRat,
    /// Guaranteed total energy-error squared upper bound `flux_discrepancy_sq + oscillation_sq`.
    pub guaranteed_upper_sq: ExactRat,
}

/// Certified frictional-contact equilibrated error bound (Signorini + Coulomb friction):
/// `|tau_t| <= mu * p_n` and `total_bound_sq = flux_sq + contact_complementarity_sq`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrictionalContactCertificate {
    /// Normal contact pressure `p_n >= 0`.
    pub normal_pressure: ExactRat,
    /// Friction coefficient `mu >= 0`.
    pub friction_mu: ExactRat,
    /// Tangential traction magnitude `|tau_t| <= mu * p_n`.
    pub tangential_traction_abs: ExactRat,
    /// Guaranteed equilibrated error squared upper bound.
    pub guaranteed_upper_sq: ExactRat,
}

/// Typed refusals for equilibrated error estimators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquilibratedRefusal {
    /// Negative squared norm or negative contact parameter.
    NegativeQuantity,
    /// Flux field is not equilibrated (`|div(sigma_eq) + f| > equilibrium_tol`).
    EquilibriumResidualExceeded,
    /// Coulomb friction cone violated (`|tau_t| > mu * p_n`).
    FrictionConeViolated,
    /// Exact rational arithmetic overflow.
    ArithmeticOverflow,
}

impl fmt::Display for EquilibratedRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeQuantity => write!(f, "equilibrated estimator received negative quantity"),
            Self::EquilibriumResidualExceeded => {
                write!(f, "flux divergence residual exceeds equilibrium tolerance")
            }
            Self::FrictionConeViolated => write!(f, "tangential traction exceeds Coulomb friction cone"),
            Self::ArithmeticOverflow => write!(f, "exact rational arithmetic overflow"),
        }
    }
}

impl std::error::Error for EquilibratedRefusal {}

/// Certify a Prager-Synge equilibrated error bound in exact rationals.
pub fn certify_prager_synge(
    div_residual_abs: ExactRat,
    equilibrium_tol: ExactRat,
    flux_discrepancy_sq: ExactRat,
    oscillation_sq: ExactRat,
) -> Result<PragerSyngeCertificate, EquilibratedRefusal> {
    let zero = ExactRat::int(0);
    if div_residual_abs < zero
        || equilibrium_tol < zero
        || flux_discrepancy_sq < zero
        || oscillation_sq < zero
    {
        return Err(EquilibratedRefusal::NegativeQuantity);
    }
    if div_residual_abs > equilibrium_tol {
        return Err(EquilibratedRefusal::EquilibriumResidualExceeded);
    }
    let guaranteed_upper_sq = flux_discrepancy_sq
        .checked_add(oscillation_sq)
        .map_err(|_| EquilibratedRefusal::ArithmeticOverflow)?;
    Ok(PragerSyngeCertificate {
        flux_discrepancy_sq,
        oscillation_sq,
        guaranteed_upper_sq,
    })
}

/// Certify a frictional-contact equilibrated error bound in exact rationals.
pub fn certify_frictional_contact(
    normal_pressure: ExactRat,
    friction_mu: ExactRat,
    tangential_traction_abs: ExactRat,
    flux_discrepancy_sq: ExactRat,
    complementarity_gap_sq: ExactRat,
) -> Result<FrictionalContactCertificate, EquilibratedRefusal> {
    let zero = ExactRat::int(0);
    if normal_pressure < zero
        || friction_mu < zero
        || tangential_traction_abs < zero
        || flux_discrepancy_sq < zero
        || complementarity_gap_sq < zero
    {
        return Err(EquilibratedRefusal::NegativeQuantity);
    }
    let cone_limit = friction_mu
        .checked_mul(normal_pressure)
        .map_err(|_| EquilibratedRefusal::ArithmeticOverflow)?;
    if tangential_traction_abs > cone_limit {
        return Err(EquilibratedRefusal::FrictionConeViolated);
    }
    let guaranteed_upper_sq = flux_discrepancy_sq
        .checked_add(complementarity_gap_sq)
        .map_err(|_| EquilibratedRefusal::ArithmeticOverflow)?;
    Ok(FrictionalContactCertificate {
        normal_pressure,
        friction_mu,
        tangential_traction_abs,
        guaranteed_upper_sq,
    })
}
