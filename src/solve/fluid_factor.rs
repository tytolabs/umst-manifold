// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Fluid unfold factor composition (`FLUIDS-IN-UNFOLD-COMPOSITION`).
//!
//! Composes fluid viscous dissipation with fluid-structure, thermal, and chemical
//! field-atom couplings on one unified field, certifying non-negative composite
//! dissipation and refusing any coupling that creates energy.

use umst_math::exact::{RatRefusal, Rational};

/// Typed refusal for fluid unfold factor composition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FluidFactorRefusal {
    /// Fluid viscous dissipation was negative.
    NegativeFluidDissipation(Rational),
    /// A field-atom coupling produced negative dissipation (created energy).
    EnergyCreatingCoupling {
        /// Name of the offending coupling.
        label: String,
        /// Exact negative dissipation value.
        dissipation: Rational,
    },
    /// At least one field-atom coupling must be supplied.
    EmptyCouplings,
    /// Exact rational arithmetic overflow.
    Arithmetic(RatRefusal),
}

impl From<RatRefusal> for FluidFactorRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Arithmetic(r)
    }
}

/// One field-atom coupling (e.g. elastic wall FSI, thermal exchange, chemical transport).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldAtomCoupling {
    /// Coupling identifier.
    pub label: String,
    /// Exact dissipation contributed by this coupling (`>= 0` required).
    pub dissipation: Rational,
    /// Exact energy-balance residual magnitude for this coupling.
    pub energy_balance_residual: Rational,
}

/// Certified composite fluid unfold factor over fluid + coupled field atoms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FluidUnfoldFactor {
    /// Fluid viscous dissipation (`>= 0`).
    pub fluid_dissipation: Rational,
    /// Admitted field-atom couplings.
    pub couplings: Vec<FieldAtomCoupling>,
    /// Total composite dissipation (`fluid + sum(couplings)`), guaranteed `>= 0`.
    pub total_dissipation: Rational,
    /// Maximum energy-balance residual across all couplings.
    pub max_residual: Rational,
}

/// Compose a fluid kernel step with field-atom couplings into one admissible unfold factor.
///
/// # Errors
/// Returns [`FluidFactorRefusal::NegativeFluidDissipation`], [`FluidFactorRefusal::EmptyCouplings`],
/// [`FluidFactorRefusal::EnergyCreatingCoupling`], or [`FluidFactorRefusal::Arithmetic`].
pub fn compose_fluid_unfold_factor(
    fluid_dissipation: Rational,
    couplings: &[FieldAtomCoupling],
) -> Result<FluidUnfoldFactor, FluidFactorRefusal> {
    let zero = Rational::int(0);
    if fluid_dissipation < zero {
        return Err(FluidFactorRefusal::NegativeFluidDissipation(
            fluid_dissipation,
        ));
    }
    if couplings.is_empty() {
        return Err(FluidFactorRefusal::EmptyCouplings);
    }
    let mut total = fluid_dissipation;
    let mut max_res = zero;
    for c in couplings {
        if c.dissipation < zero {
            return Err(FluidFactorRefusal::EnergyCreatingCoupling {
                label: c.label.clone(),
                dissipation: c.dissipation,
            });
        }
        total = total.checked_add(c.dissipation)?;
        if c.energy_balance_residual > max_res {
            max_res = c.energy_balance_residual;
        }
    }
    Ok(FluidUnfoldFactor {
        fluid_dissipation,
        couplings: couplings.to_vec(),
        total_dissipation: total,
        max_residual: max_res,
    })
}
