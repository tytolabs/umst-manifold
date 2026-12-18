// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Manifold calibration solve (`MANIFOLD-CALIBRATION-SOLVE`): inverse parameter fitting
//! composed over the forward solver kernels, core admissibility gate, exact discrete CBF,
//! Prager–Synge guaranteed equilibrated bound, Bayesian expected information gain, and
//! expected-improvement experiment acquisition.
//!
//! Emits a `Measured` `fit.json` receipt ([`CalibrationFitReceipt`]) carrying `n`,
//! residual spread, 95% posterior interval, guaranteed estimator bound, exact CBF
//! certificate, certified EIG bounds, next-experiment proposal, and UCRS stamp.

use burn::tensor::backend::AutodiffBackend;
use serde::{Deserialize, Serialize};
use umst_algebra::acquisition::{
    propose_by_expected_improvement, AcquisitionCandidate, AcquisitionRefuse, FormalBound,
};
use umst_algebra::select_excitement::Rat;
use umst_algebra::discrete_cbf::{
    discrete_cbf, BarrierRate, BarrierRateRefuse, CbfVerdict, ExactRat,
};
use umst_algebra::eig::{
    expected_information_gain_bits, EigRefuse, GaussianPrior, LinearReading,
};
use umst_math::solve_combinator::{StepEnergyMeter, UnfoldStop};

use super::adaptive_guaranteed_estimator_equilibrated::{
    certify_prager_synge, EquilibratedRefusal, PragerSyngeCertificate,
};
use super::calibration_fit::{calibrate, CalibrationFit, CalibrationModel, CalibrationRefuse};

/// Exact rational scale (`10⁶`) for projecting finite barrier margins into `ExactRat`.
const BARRIER_RAT_SCALE: i128 = 1_000_000;

/// Inputs for Prager–Synge equilibrated error certification attached to the calibration solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalibrationEquilibratedInput {
    /// Divergence residual `|div(σ_eq) + f|` (exact rational, `>= 0`).
    pub div_residual_abs: ExactRat,
    /// Equilibrium tolerance ceiling (`>= 0`).
    pub equilibrium_tol: ExactRat,
    /// Flux discrepancy squared `||σ_eq − C ε(u_h)||_{C⁻¹}²` (`>= 0`).
    pub flux_discrepancy_sq: ExactRat,
    /// Data oscillation remainder squared (`>= 0`).
    pub oscillation_sq: ExactRat,
}

/// Optional expected-improvement acquisition pool for proposing the next experiment.
#[derive(Clone, Debug)]
pub struct NextExperimentPool<'a> {
    /// Formal admissibility bound for acquisition witnesses.
    pub formal_bound: &'a FormalBound,
    /// Best objective value observed so far.
    pub f_star: Rat,
    /// Candidate experiments to rank by expected improvement.
    pub candidates: &'a [AcquisitionCandidate],
}

/// Configuration for [`calibration_solve`].
#[derive(Clone, Debug)]
pub struct CalibrationSolveConfig<'a> {
    /// Outer Gauss–Newton unfold stop criterion (tolerance, energy budget, progress window).
    pub stop: UnfoldStop,
    /// Discrete CBF decay rate `α ∈ (0, 1]` applied to the fitted constitutive margin.
    pub barrier_rate: BarrierRate,
    /// Equilibrated Prager–Synge bound inputs for the fitted state.
    pub equilibrated: CalibrationEquilibratedInput,
    /// Prior covariance over `θ` for Bayesian EIG and posterior covariance update.
    pub prior: &'a GaussianPrior,
    /// Candidate next linear reading evaluated by `expected_information_gain_bits`.
    pub next_reading: &'a LinearReading,
    /// Optional acquisition pool ranked by `propose_by_expected_improvement`.
    pub acquisition_pool: Option<NextExperimentPool<'a>>,
    /// UCRS provenance stamp written into the `Measured` `fit.json` receipt.
    pub ucrs_stamp: String,
}

/// Serializable `Measured` `fit.json` receipt emitted by [`calibration_solve`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CalibrationFitReceipt {
    /// Evidence kind (`"Measured"`).
    pub receipt_kind: String,
    /// Number of experiments `n` fitted.
    pub n: usize,
    /// Converged parameter vector `θ`.
    pub theta: Vec<f64>,
    /// Per-experiment residual vector `r_e = J_e(u_e(θ)) − y_e`.
    pub residuals: Vec<f64>,
    /// L2 residual norm `√(∑ r_e²)`.
    pub residual_l2: f64,
    /// Maximum absolute residual `max_e |r_e|`.
    pub residual_max_abs: f64,
    /// 95% posterior confidence intervals `[θ_i − hw_i, θ_i + hw_i]`.
    pub posterior_intervals: Vec<[f64; 2]>,
    /// Constitutive dissipation at the fitted state (certified `>= 0`).
    pub dissipation_at_fit: f64,
    /// Exact discrete CBF verdict on the fitted state (`"Admissible"`).
    pub cbf_verdict: String,
    /// Exact Prager–Synge guaranteed squared error upper bound (`num / den`).
    pub guaranteed_estimator_bound_sq: f64,
    /// Certified lower bound on expected information gain `I(θ; y)` [bits].
    pub eig_bits_lo: f64,
    /// Certified upper bound on expected information gain `I(θ; y)` [bits].
    pub eig_bits_hi: f64,
    /// Next experiment id proposed by expected improvement, if a pool was provided.
    pub proposed_next_experiment: Option<String>,
    /// UCRS provenance stamp.
    pub ucrs_stamp: String,
}

impl CalibrationFitReceipt {
    /// Serialise the receipt as canonical pretty-printed `fit.json`.
    pub fn to_fit_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Complete certified outcome of [`calibration_solve`].
#[derive(Clone, Debug)]
pub struct CalibrationSolveOutcome {
    /// Converged Gauss–Newton fit (`θ`, residuals, covariance, Jacobian).
    pub fit: CalibrationFit,
    /// Exact discrete CBF verdict on the fitted constitutive barrier margin.
    pub cbf_verdict: CbfVerdict,
    /// Exact Prager–Synge guaranteed equilibrated error certificate.
    pub equilibrated_cert: PragerSyngeCertificate,
    /// Updated Gaussian posterior covariance after `next_reading`.
    pub posterior_after_reading: GaussianPrior,
    /// Serializable `Measured` `fit.json` receipt.
    pub receipt: CalibrationFitReceipt,
}

/// Typed refusals returned by [`calibration_solve`].
#[derive(Clone, Debug, PartialEq)]
pub enum CalibrationSolveRefuse {
    /// Underlying Gauss–Newton calibration refused (including `UnidentifiedQuotient` or `Inadmissible`).
    Fit(Box<CalibrationRefuse>),
    /// Dissipation at the fitted state is negative or non-finite.
    NegativeDissipation {
        /// Observed dissipation scalar.
        dissipation: f64,
    },
    /// Discrete CBF barrier check failed or refused.
    CbfRefused(String),
    /// Prager–Synge equilibrated error certificate refused.
    Equilibrated(EquilibratedRefusal),
    /// Expected information gain or posterior update refused.
    Eig(EigRefuse),
    /// Expected-improvement acquisition refused.
    Acquisition(AcquisitionRefuse),
    /// Barrier rate construction or rational conversion failed.
    BarrierRate(BarrierRateRefuse),
    /// UCRS stamp is empty.
    EmptyUcrsStamp,
}

/// Convert a finite `f64` scalar to an `ExactRat` at `10⁻⁶` resolution.
fn f64_to_exact_rat(x: f64) -> Result<ExactRat, CalibrationSolveRefuse> {
    if !x.is_finite() {
        return Err(CalibrationSolveRefuse::NegativeDissipation { dissipation: x });
    }
    let scaled = (x * (BARRIER_RAT_SCALE as f64)).round();
    if !scaled.is_finite() || scaled.abs() > (i64::MAX as f64) {
        return Err(CalibrationSolveRefuse::CbfRefused(
            "barrier margin out of exact rational range".to_owned(),
        ));
    }
    ExactRat::new(scaled as i128, BARRIER_RAT_SCALE)
        .map_err(|_| CalibrationSolveRefuse::CbfRefused("exact rational overflow".to_owned()))
}

/// Solve the inverse calibration problem and certify the fitted state through the core gate,
/// exact discrete CBF, Prager–Synge equilibrated bound, Bayesian EIG, and expected-improvement
/// experiment acquisition.
pub fn calibration_solve<B, M, Meter>(
    model: &M,
    theta0: Vec<f64>,
    config: &CalibrationSolveConfig<'_>,
    meter: &Meter,
    device: &B::Device,
) -> Result<CalibrationSolveOutcome, CalibrationSolveRefuse>
where
    B: AutodiffBackend,
    M: CalibrationModel<B>,
    Meter: StepEnergyMeter,
{
    if config.ucrs_stamp.trim().is_empty() {
        return Err(CalibrationSolveRefuse::EmptyUcrsStamp);
    }
    let h_init = f64_to_exact_rat(model.response(&theta0).dissipation)?;

    let fit = calibrate::<B, M, Meter>(model, theta0, config.stop, meter, device)
        .map_err(|e| CalibrationSolveRefuse::Fit(Box::new(e)))?;

    let dissipation = model.response(fit.theta()).dissipation;
    if !dissipation.is_finite() || dissipation < 0.0 {
        return Err(CalibrationSolveRefuse::NegativeDissipation { dissipation });
    }

    let h_fit = f64_to_exact_rat(dissipation)?;
    let cbf_verdict = discrete_cbf(Some(h_init), h_fit, config.barrier_rate)
        .map_err(|e| CalibrationSolveRefuse::CbfRefused(format!("{e:?}")))?;
    if !cbf_verdict.admits() {
        return Err(CalibrationSolveRefuse::CbfRefused(format!(
            "fitted state CBF verdict not admissible: {cbf_verdict:?}"
        )));
    }

    let equilibrated_cert = certify_prager_synge(
        config.equilibrated.div_residual_abs,
        config.equilibrated.equilibrium_tol,
        config.equilibrated.flux_discrepancy_sq,
        config.equilibrated.oscillation_sq,
    )
    .map_err(CalibrationSolveRefuse::Equilibrated)?;

    let eig_interval = expected_information_gain_bits(config.prior, config.next_reading)
        .map_err(CalibrationSolveRefuse::Eig)?;
    let posterior_after_reading = config
        .prior
        .updated(config.next_reading)
        .map_err(CalibrationSolveRefuse::Eig)?;

    let proposed_next_experiment = match &config.acquisition_pool {
        Some(pool) => {
            let winner =
                propose_by_expected_improvement(pool.formal_bound, pool.f_star, pool.candidates)
                    .map_err(CalibrationSolveRefuse::Acquisition)?;
            Some(winner.id.clone())
        }
        None => None,
    };

    let residual_max_abs = fit
        .residuals
        .iter()
        .map(|&r| r.abs())
        .fold(0.0_f64, f64::max);
    let bound_rat = equilibrated_cert.guaranteed_upper_sq;
    let guaranteed_estimator_bound_sq = (bound_rat.num() as f64) / (bound_rat.den() as f64);
    let eig_bits_lo = (eig_interval.lo().num() as f64) / (eig_interval.lo().den() as f64);
    let eig_bits_hi = (eig_interval.hi().num() as f64) / (eig_interval.hi().den() as f64);

    let receipt = CalibrationFitReceipt {
        receipt_kind: "Measured".to_owned(),
        n: model.experiments(),
        theta: fit.theta().to_vec(),
        residuals: fit.residuals.clone(),
        residual_l2: fit.residual_l2(),
        residual_max_abs,
        posterior_intervals: fit.confidence_box_95(),
        dissipation_at_fit: dissipation,
        cbf_verdict: "Admissible".to_owned(),
        guaranteed_estimator_bound_sq,
        eig_bits_lo,
        eig_bits_hi,
        proposed_next_experiment,
        ucrs_stamp: config.ucrs_stamp.clone(),
    };

    Ok(CalibrationSolveOutcome {
        fit,
        cbf_verdict,
        equilibrated_cert,
        posterior_after_reading,
        receipt,
    })
}
