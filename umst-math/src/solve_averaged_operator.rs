// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Solve averaged operator: Krasnoselskii-Mann and forward-backward splitting steps with verified
//! contraction modulus (`UNFOLD-AVERAGED-OPERATOR`, Laws L5, L8).

use core::fmt;

/// Certified outcome of one averaged-operator or splitting step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AveragedStepReport {
    /// Updated iterate `x_{k+1}`.
    pub next_x: f64,
    /// Step residual `|x_{k+1} - x_k|`.
    pub step_norm: f64,
    /// Verified contraction modulus `q in [0, 1)`.
    pub contraction_modulus: f64,
    /// Certified a-posteriori distance upper bound `q / (1 - q) * |x_{k+1} - x_k|`.
    pub error_upper_bound: f64,
}

/// Typed refusals for averaged-operator and splitting steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AveragedOperatorRefusal {
    /// Non-finite scalar input.
    NonFiniteInput,
    /// Relaxation parameter `alpha` must lie in `(0, 1]`.
    InvalidRelaxation(f64),
    /// Contraction modulus `q` must lie in `[0, 1)`.
    NonContractiveModulus(f64),
    /// Step size `gamma` must be strictly positive and below `2 / lipschitz`.
    InvalidStepSize {
        /// Supplied step size `gamma`.
        gamma: f64,
        /// Supplied Lipschitz constant `L`.
        lipschitz: f64,
    },
}

impl fmt::Display for AveragedOperatorRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput => write!(f, "non-finite input to averaged operator step"),
            Self::InvalidRelaxation(a) => write!(f, "relaxation alpha={a} outside (0, 1]"),
            Self::NonContractiveModulus(q) => write!(f, "contraction modulus q={q} outside [0, 1)"),
            Self::InvalidStepSize { gamma, lipschitz } => {
                write!(f, "step size gamma={gamma} invalid for Lipschitz L={lipschitz}")
            }
        }
    }
}

impl std::error::Error for AveragedOperatorRefusal {}

/// One Krasnoselskii-Mann step `x_{k+1} = (1 - alpha) x_k + alpha T(x_k)` with verified
/// contraction modulus `q_eff = (1 - alpha) + alpha * q_t < 1`.
pub fn krasnoselskii_mann_step(
    x: f64,
    tx: f64,
    alpha: f64,
    operator_modulus: f64,
) -> Result<AveragedStepReport, AveragedOperatorRefusal> {
    if !x.is_finite() || !tx.is_finite() || !alpha.is_finite() || !operator_modulus.is_finite() {
        return Err(AveragedOperatorRefusal::NonFiniteInput);
    }
    if alpha <= 0.0 || alpha > 1.0 {
        return Err(AveragedOperatorRefusal::InvalidRelaxation(alpha));
    }
    if operator_modulus < 0.0 || operator_modulus >= 1.0 {
        return Err(AveragedOperatorRefusal::NonContractiveModulus(operator_modulus));
    }
    let next_x = (1.0 - alpha) * x + alpha * tx;
    let step_norm = (next_x - x).abs();
    let q_eff = (1.0 - alpha) + alpha * operator_modulus;
    let error_upper_bound = (q_eff / (1.0 - q_eff)) * step_norm;
    Ok(AveragedStepReport {
        next_x,
        step_norm,
        contraction_modulus: q_eff,
        error_upper_bound,
    })
}

/// One forward-backward splitting step `x_{k+1} = prox_{gamma g}(x_k - gamma grad_f(x_k))`
/// for a `mu`-strongly convex, `L`-smooth `f` (`0 < mu <= L`, `0 < gamma < 2 / L`) with verified
/// contraction modulus `q = max(|1 - gamma * mu|, |1 - gamma * L|) < 1`.
pub fn forward_backward_splitting_step(
    x: f64,
    grad_f: f64,
    prox_fn: impl FnOnce(f64) -> f64,
    gamma: f64,
    strong_convexity_mu: f64,
    lipschitz_l: f64,
) -> Result<AveragedStepReport, AveragedOperatorRefusal> {
    if !x.is_finite()
        || !grad_f.is_finite()
        || !gamma.is_finite()
        || !strong_convexity_mu.is_finite()
        || !lipschitz_l.is_finite()
    {
        return Err(AveragedOperatorRefusal::NonFiniteInput);
    }
    let two = f64::from(2_i32);
    if lipschitz_l <= 0.0
        || strong_convexity_mu <= 0.0
        || strong_convexity_mu > lipschitz_l
        || gamma <= 0.0
        || gamma >= two / lipschitz_l
    {
        return Err(AveragedOperatorRefusal::InvalidStepSize {
            gamma,
            lipschitz: lipschitz_l,
        });
    }
    let forward = x - gamma * grad_f;
    let next_x = prox_fn(forward);
    if !next_x.is_finite() {
        return Err(AveragedOperatorRefusal::NonFiniteInput);
    }
    let q1 = (1.0 - gamma * strong_convexity_mu).abs();
    let q2 = (1.0 - gamma * lipschitz_l).abs();
    let q = if q1 >= q2 { q1 } else { q2 };
    if q >= 1.0 {
        return Err(AveragedOperatorRefusal::NonContractiveModulus(q));
    }
    let step_norm = (next_x - x).abs();
    let error_upper_bound = (q / (1.0 - q)) * step_norm;
    Ok(AveragedStepReport {
        next_x,
        step_norm,
        contraction_modulus: q,
        error_upper_bound,
    })
}
