// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Solve lens and Bayesian lens built directly over [`Atlas`] (`UNFOLD-LENS-BAYES`, Laws L6, L13).

use core::fmt;

use crate::solve::atlas::{Atlas, AtlasRefusal, Move};

/// Outcome of a forward + adjoint solve lens evaluation over an [`Atlas`].
#[derive(Debug, Clone, PartialEq)]
pub struct AtlasSolveView {
    /// Total free energy of the forward atlas section.
    pub forward_free_energy: f64,
    /// Total face flux of the forward atlas section.
    pub forward_face_flux: f64,
    /// Sensitivity `d(free_energy) / d(retention)` for a uniform passive relaxation.
    pub retention_sensitivity: f64,
}

/// Exact Gaussian-conjugate Bayesian posterior update carried by [`AtlasBayesLens`].
#[derive(Debug, Clone, PartialEq)]
pub struct BayesianPosterior {
    /// Posterior mean.
    pub mean: f64,
    /// Posterior variance (strictly positive).
    pub variance: f64,
    /// KL divergence `KL(posterior || prior) >= 0` in nats.
    pub kl_nats: f64,
}

/// Typed refusals for [`AtlasSolveLens`] and [`AtlasBayesLens`].
#[derive(Debug, Clone, PartialEq)]
pub enum LensBayesRefusal {
    /// Underlying atlas operation failed.
    Atlas(AtlasRefusal),
    /// Prior or likelihood variance must be strictly positive and finite.
    NonPositiveVariance(f64),
    /// Non-finite observation or mean.
    NonFiniteObservation,
}

impl fmt::Display for LensBayesRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Atlas(e) => write!(f, "atlas lens error: {e}"),
            Self::NonPositiveVariance(v) => write!(f, "variance must be strictly positive: {v}"),
            Self::NonFiniteObservation => write!(f, "non-finite mean or observation in Bayesian lens"),
        }
    }
}

impl std::error::Error for LensBayesRefusal {}

/// Solve lens over an [`Atlas`], exposing forward evaluation and passive retention sensitivity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasSolveLens {
    /// Passive retention factor in `(0, 1]`.
    pub retention: f64,
}

impl AtlasSolveLens {
    /// Evaluate forward state and exact sensitivity on `atlas` for a target `cell_id`.
    pub fn evaluate<S: Clone>(
        &self,
        atlas: &Atlas<S>,
        cell_id: u64,
    ) -> Result<(Atlas<S>, AtlasSolveView), LensBayesRefusal> {
        let before = atlas
            .section()
            .cells
            .iter()
            .find(|c| c.cell_id == cell_id)
            .ok_or(LensBayesRefusal::Atlas(AtlasRefusal::CellNotFound(cell_id)))?
            .free_energy;
        let next = atlas
            .then(&Move::Relax {
                cell_id,
                retention: self.retention,
            })
            .map_err(LensBayesRefusal::Atlas)?;
        let view = AtlasSolveView {
            forward_free_energy: next.section().total_free_energy(),
            forward_face_flux: next.section().total_face_flux(),
            retention_sensitivity: before,
        };
        Ok((next, view))
    }
}

/// Conjugate Bayesian lens conditioning a Gaussian prior over an [`Atlas`] observable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtlasBayesLens {
    /// Prior mean.
    pub prior_mean: f64,
    /// Prior variance (`> 0`).
    pub prior_variance: f64,
    /// Observation noise variance (`> 0`).
    pub noise_variance: f64,
}

impl AtlasBayesLens {
    /// Condition the prior on a scalar observation `obs`, returning posterior mean, variance,
    /// and non-negative information gain `KL(posterior || prior)`.
    pub fn condition(&self, obs: f64) -> Result<BayesianPosterior, LensBayesRefusal> {
        if !self.prior_variance.is_finite() || self.prior_variance <= 0.0 {
            return Err(LensBayesRefusal::NonPositiveVariance(self.prior_variance));
        }
        if !self.noise_variance.is_finite() || self.noise_variance <= 0.0 {
            return Err(LensBayesRefusal::NonPositiveVariance(self.noise_variance));
        }
        if !self.prior_mean.is_finite() || !obs.is_finite() {
            return Err(LensBayesRefusal::NonFiniteObservation);
        }
        let prec_prior = 1.0 / self.prior_variance;
        let prec_obs = 1.0 / self.noise_variance;
        let post_var = 1.0 / (prec_prior + prec_obs);
        let post_mean = post_var * (prec_prior * self.prior_mean + prec_obs * obs);
        let diff = post_mean - self.prior_mean;
        let half = f64::from(1_i32) / f64::from(2_i32);
        let raw_kl = half
            * ((post_var + diff * diff) / self.prior_variance - 1.0
                + (self.prior_variance / post_var).ln());
        let kl_nats = if raw_kl < 0.0 { 0.0 } else { raw_kl };
        Ok(BayesianPosterior {
            mean: post_mean,
            variance: post_var,
            kl_nats,
        })
    }
}

/// Exercise `Atlas` refinement, coarsening, vertical `then`, and atomic `adapt` from the lens layer.
pub fn atlas_lens_roundtrip(
    section: crate::solve::atlas::Section<u32>,
) -> Result<(f64, f64), AtlasRefusal> {
    let mut atlas = Atlas::new(section)?;
    let refined = Atlas::refine(&atlas, 1, 2, 3, 99)?;
    let coarsened = Atlas::coarsen(&refined, 2, 3, 1)?;
    let moved = Atlas::then(&coarsened, &Move::Relax { cell_id: 1, retention: 1.0 })?;
    Atlas::adapt(&mut atlas, &[Move::Relax { cell_id: 1, retention: 1.0 }])?;
    let sec = Atlas::section(&moved);
    let _ = crate::solve::atlas::compose_unfold_hierarchy_step;
    Ok((
        crate::solve::atlas::Section::total_face_flux(sec),
        crate::solve::atlas::Section::total_free_energy(sec),
    ))
}
