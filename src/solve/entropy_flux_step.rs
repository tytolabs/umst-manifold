// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Conservation-law entropy-flux step and Chorin split-step energy balance
//! (`UNFOLD-ENTROPY-FLUX-STEP`, Laws L3, L5).
//!
//! Composes an energy-conserving skew-symmetric `L`-step with an excitement-selected dissipative
//! `M`-step, checking the discrete entropy inequality `S(u^{n+1}) - S(u^n) + flux_div <= 0` and
//! stating the exact energy balance for the split Chorin step.

use core::fmt;

/// Discrete entropy-flux step state and balance report.
#[derive(Debug, Clone, PartialEq)]
pub struct EntropyFluxStepReport {
    /// Entropy before the step.
    pub entropy_before: f64,
    /// Entropy after the `L` (conservative) + `M` (dissipative) composition.
    pub entropy_after: f64,
    /// Net entropy flux leaving the domain across boundaries.
    pub boundary_entropy_flux: f64,
    /// Non-negative discrete dissipation `D >= 0` produced by the `M`-step.
    pub dissipation: f64,
    /// Residual of the discrete entropy balance `entropy_after - entropy_before + boundary_flux + dissipation`.
    pub balance_residual: f64,
}

/// Split Chorin projection energy balance (`L` advection + `M` viscous/pressure projection).
#[derive(Debug, Clone, PartialEq)]
pub struct ChorinSplitBalance {
    /// Kinetic energy before the split step.
    pub kinetic_before: f64,
    /// Kinetic energy after the conservative `L`-step (must equal `kinetic_before` within `tol`).
    pub kinetic_after_l: f64,
    /// Kinetic energy after the dissipative `M` + divergence-free projection step.
    pub kinetic_after_m: f64,
    /// Viscous + projection dissipation `kinetic_after_l - kinetic_after_m >= 0`.
    pub split_dissipation: f64,
}

/// Typed refusals for entropy-flux and Chorin split steps.
#[derive(Debug, Clone, PartialEq)]
pub enum EntropyFluxRefusal {
    /// Non-finite scalar input.
    NonFiniteInput,
    /// Negative dissipation violates the discrete Second Law.
    NegativeDissipation(f64),
    /// Discrete entropy increased beyond tolerance.
    DiscreteEntropyIncreased {
        /// Net entropy change plus boundary flux.
        delta_plus_flux: f64,
    },
    /// Conservative `L`-step created or destroyed energy beyond tolerance.
    LStepNotConservative {
        /// Energy drift `|E_L - E_0|`.
        drift: f64,
        /// Allowed tolerance.
        tol: f64,
    },
    /// Split `M`-step created kinetic energy (`E_M > E_L`).
    MStepCreatedEnergy {
        /// Energy before `M`-step.
        before: f64,
        /// Energy after `M`-step.
        after: f64,
    },
}

impl fmt::Display for EntropyFluxRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput => write!(f, "non-finite input to entropy flux step"),
            Self::NegativeDissipation(d) => write!(f, "negative dissipation {d} violates Second Law"),
            Self::DiscreteEntropyIncreased { delta_plus_flux } => {
                write!(f, "discrete entropy increased: delta + flux = {delta_plus_flux}")
            }
            Self::LStepNotConservative { drift, tol } => {
                write!(f, "conservative L-step energy drift {drift} exceeds tol {tol}")
            }
            Self::MStepCreatedEnergy { before, after } => {
                write!(f, "dissipative M-step created energy: {after} > {before}")
            }
        }
    }
}

impl std::error::Error for EntropyFluxRefusal {}

/// Evaluate an entropy-conservative flux step composed with a dissipative `M`-step.
pub fn check_entropy_flux_step(
    entropy_before: f64,
    entropy_after: f64,
    boundary_entropy_flux: f64,
    dissipation: f64,
    tol: f64,
) -> Result<EntropyFluxStepReport, EntropyFluxRefusal> {
    if !entropy_before.is_finite()
        || !entropy_after.is_finite()
        || !boundary_entropy_flux.is_finite()
        || !dissipation.is_finite()
        || !tol.is_finite()
        || tol < 0.0
    {
        return Err(EntropyFluxRefusal::NonFiniteInput);
    }
    if dissipation < 0.0 {
        return Err(EntropyFluxRefusal::NegativeDissipation(dissipation));
    }
    let delta_plus_flux = (entropy_after - entropy_before) + boundary_entropy_flux;
    if delta_plus_flux > tol {
        return Err(EntropyFluxRefusal::DiscreteEntropyIncreased { delta_plus_flux });
    }
    let balance_residual = delta_plus_flux + dissipation;
    Ok(EntropyFluxStepReport {
        entropy_before,
        entropy_after,
        boundary_entropy_flux,
        dissipation,
        balance_residual,
    })
}

/// Evaluate and certify the Chorin split-step energy balance (`L` conservative + `M` dissipative).
pub fn chorin_split_energy_balance(
    kinetic_before: f64,
    kinetic_after_l: f64,
    kinetic_after_m: f64,
    l_tol: f64,
) -> Result<ChorinSplitBalance, EntropyFluxRefusal> {
    if !kinetic_before.is_finite()
        || !kinetic_after_l.is_finite()
        || !kinetic_after_m.is_finite()
        || !l_tol.is_finite()
        || l_tol < 0.0
    {
        return Err(EntropyFluxRefusal::NonFiniteInput);
    }
    let drift = (kinetic_after_l - kinetic_before).abs();
    if drift > l_tol {
        return Err(EntropyFluxRefusal::LStepNotConservative { drift, tol: l_tol });
    }
    if kinetic_after_m > kinetic_after_l + l_tol {
        return Err(EntropyFluxRefusal::MStepCreatedEnergy {
            before: kinetic_after_l,
            after: kinetic_after_m,
        });
    }
    let raw_diss = kinetic_after_l - kinetic_after_m;
    let split_dissipation = if raw_diss < 0.0 { 0.0 } else { raw_diss };
    Ok(ChorinSplitBalance {
        kinetic_before,
        kinetic_after_l,
        kinetic_after_m,
        split_dissipation,
    })
}
