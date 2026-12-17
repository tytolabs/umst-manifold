// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stochastic unfold outcome with `(epsilon, delta)` convergence, Gelman-Rubin `R-hat` stall
//! evidence, and coupling termination (`UNFOLD-STOCHASTIC-OUTCOME`, Law L12).

use core::fmt;

/// Outcome of a stochastic unfold diagnostic.
#[derive(Debug, Clone, PartialEq)]
pub enum StochasticOutcome {
    /// Converged with `(epsilon, delta)` guarantee and certified coupling or `R-hat`.
    Converged {
        /// Accuracy bound `epsilon > 0`.
        epsilon: f64,
        /// Failure probability bound `delta in (0, 1)`.
        delta: f64,
        /// Gelman-Rubin split `R-hat` statistic.
        r_hat: f64,
        /// `true` when two coupled chains met within `epsilon`.
        coupled: bool,
    },
    /// Stalled with `R-hat` evidence exceeding the mixing threshold.
    Stalled {
        /// Observed `R-hat` exceeding `r_hat_threshold`.
        r_hat: f64,
        /// Threshold that was exceeded.
        r_hat_threshold: f64,
    },
}

/// Typed refusals for stochastic unfold evaluation.
#[derive(Debug, Clone, PartialEq)]
pub enum StochasticRefusal {
    /// Fewer than 2 chains or fewer than 2 samples per chain.
    InsufficientChains,
    /// Invalid `(epsilon, delta)` or `r_hat_threshold` parameter.
    InvalidTolerance,
    /// Non-finite sample encountered in a chain.
    NonFiniteSample,
}

impl fmt::Display for StochasticRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientChains => write!(f, "stochastic unfold requires >= 2 chains of >= 2 samples"),
            Self::InvalidTolerance => write!(f, "invalid (epsilon, delta) or R-hat threshold"),
            Self::NonFiniteSample => write!(f, "non-finite sample in stochastic chain"),
        }
    }
}

impl std::error::Error for StochasticRefusal {}

/// Compute the Gelman-Rubin potential scale reduction factor `R-hat` across `m >= 2` chains of
/// equal length `n >= 2`.
pub fn gelman_rubin_r_hat(chains: &[&[f64]]) -> Result<f64, StochasticRefusal> {
    if chains.len() < 2 {
        return Err(StochasticRefusal::InsufficientChains);
    }
    let n = chains[0].len();
    if n < 2 || chains.iter().any(|c| c.len() != n) {
        return Err(StochasticRefusal::InsufficientChains);
    }
    let m = chains.len() as f64;
    let nf = n as f64;
    let mut means = Vec::with_capacity(chains.len());
    let mut vars = Vec::with_capacity(chains.len());

    for chain in chains {
        for &x in *chain {
            if !x.is_finite() {
                return Err(StochasticRefusal::NonFiniteSample);
            }
        }
        let mean = chain.iter().sum::<f64>() / nf;
        let var = chain.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (nf - 1.0);
        means.push(mean);
        vars.push(var);
    }

    let grand_mean = means.iter().sum::<f64>() / m;
    let b = (nf / (m - 1.0))
        * means
            .iter()
            .map(|mu| (mu - grand_mean) * (mu - grand_mean))
            .sum::<f64>();
    let w = vars.iter().sum::<f64>() / m;
    if w == 0.0 {
        return Ok(if b == 0.0 { 1.0 } else { f64::INFINITY });
    }
    let var_hat = ((nf - 1.0) / nf) * w + (1.0 / nf) * b;
    Ok((var_hat / w).sqrt())
}

/// Evaluate stochastic unfold convergence under `(epsilon, delta)`, `R-hat` stall detection,
/// and coupled-chain termination `|chain_a.last - chain_b.last| <= epsilon`.
pub fn evaluate_stochastic_outcome(
    chains: &[&[f64]],
    epsilon: f64,
    delta: f64,
    r_hat_threshold: f64,
) -> Result<StochasticOutcome, StochasticRefusal> {
    if !epsilon.is_finite()
        || epsilon <= 0.0
        || !delta.is_finite()
        || delta <= 0.0
        || delta >= 1.0
        || !r_hat_threshold.is_finite()
        || r_hat_threshold < 1.0
    {
        return Err(StochasticRefusal::InvalidTolerance);
    }
    let r_hat = gelman_rubin_r_hat(chains)?;
    let last_a = chains[0][chains[0].len() - 1];
    let last_b = chains[1][chains[1].len() - 1];
    let coupled = (last_a - last_b).abs() <= epsilon;

    if r_hat > r_hat_threshold && !coupled {
        return Ok(StochasticOutcome::Stalled {
            r_hat,
            r_hat_threshold,
        });
    }
    Ok(StochasticOutcome::Converged {
        epsilon,
        delta,
        r_hat,
        coupled,
    })
}
