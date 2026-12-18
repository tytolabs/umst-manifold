// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Split and adaptive conformal prediction intervals (`TFM-R2-CONFORMAL`).
//!
//! - [`SplitConformalCalibrator`]: distribution-free finite-sample split conformal quantile
//!   `k = ceil((n + 1) * (1 - alpha))` over non-negative calibration residuals `|y_i - y_hat_i|`.
//! - [`AdaptiveConformalState`]: online Adaptive Conformal Inference (Gibbs & Candes 2021)
//!   updating `alpha_{t+1} = alpha_t + gamma * (alpha_target - err_t)` so a miss (`err_t = 1`)
//!   lowers `alpha_t` and widens the subsequent prediction interval.

use std::fmt;

/// Closed prediction interval `[lo, hi]` emitted by a conformal forecaster.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConformalInterval {
    /// Lower interval endpoint.
    pub lo: f64,
    /// Upper interval endpoint.
    pub hi: f64,
}

impl ConformalInterval {
    /// Whether `value` falls inside `[self.lo, self.hi]`.
    #[must_use]
    pub fn contains(&self, value: f64) -> bool {
        value >= self.lo && value <= self.hi
    }

    /// Interval width `hi - lo`.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.hi - self.lo
    }
}

/// Typed refusals of split and adaptive conformal calibration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConformalRefusal {
    /// Calibration residual slice was empty.
    EmptyCalibration,
    /// Miscoverage level `alpha` fell outside `(0, 1)`.
    InvalidAlpha {
        /// Supplied alpha value.
        alpha: f64,
    },
    /// ACI learning rate `gamma` was not finite and strictly positive.
    InvalidStepSize {
        /// Supplied gamma value.
        gamma: f64,
    },
    /// A residual, forecast, or observation was non-finite (`NaN` or `inf`).
    NonFiniteInput,
}

impl fmt::Display for ConformalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCalibration => {
                write!(f, "conformal calibration requires at least one residual")
            }
            Self::InvalidAlpha { alpha } => {
                write!(f, "miscoverage level alpha={alpha} must lie strictly in (0, 1)")
            }
            Self::InvalidStepSize { gamma } => {
                write!(f, "adaptive step size gamma={gamma} must be finite and > 0")
            }
            Self::NonFiniteInput => {
                write!(f, "non-finite numeric input to conformal forecaster")
            }
        }
    }
}

impl std::error::Error for ConformalRefusal {}

fn validate_and_sort_abs_residuals(residuals: &[f64]) -> Result<Vec<f64>, ConformalRefusal> {
    if residuals.is_empty() {
        return Err(ConformalRefusal::EmptyCalibration);
    }
    let mut sorted = Vec::with_capacity(residuals.len());
    for &r in residuals {
        if !r.is_finite() {
            return Err(ConformalRefusal::NonFiniteInput);
        }
        sorted.push(r.abs());
    }
    sorted.sort_by(f64::total_cmp);
    Ok(sorted)
}

fn finite_sample_quantile(sorted_abs: &[f64], alpha: f64) -> f64 {
    let n = sorted_abs.len();
    let zero = f64::from(0_u8);
    let one = f64::from(1_u8);
    if alpha <= zero {
        return sorted_abs[n - 1];
    }
    if alpha >= one {
        return zero;
    }
    let n_plus_1 = (n + 1) as f64;
    let rank = (n_plus_1 * (one - alpha)).ceil() as usize;
    let idx = if rank == 0 {
        0
    } else if rank >= n {
        n - 1
    } else {
        rank - 1
    };
    sorted_abs[idx]
}

/// Split conformal predictor calibrated on a finite slice of held-out residuals.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitConformalCalibrator {
    alpha: f64,
    quantile: f64,
    calibration_len: usize,
}

impl SplitConformalCalibrator {
    /// Fit a split conformal calibrator at miscoverage level `alpha in (0, 1)`.
    ///
    /// # Errors
    /// Returns [`ConformalRefusal::InvalidAlpha`], [`ConformalRefusal::EmptyCalibration`], or
    /// [`ConformalRefusal::NonFiniteInput`].
    pub fn try_new(residuals: &[f64], alpha: f64) -> Result<Self, ConformalRefusal> {
        let zero = f64::from(0_u8);
        let one = f64::from(1_u8);
        if !alpha.is_finite() || alpha <= zero || alpha >= one {
            return Err(ConformalRefusal::InvalidAlpha { alpha });
        }
        let sorted = validate_and_sort_abs_residuals(residuals)?;
        let quantile = finite_sample_quantile(&sorted, alpha);
        Ok(Self {
            alpha,
            quantile,
            calibration_len: sorted.len(),
        })
    }

    /// Configured miscoverage level `alpha`.
    #[must_use]
    pub const fn alpha(&self) -> f64 {
        self.alpha
    }

    /// Calibrated conformal half-width quantile `q`.
    #[must_use]
    pub const fn quantile(&self) -> f64 {
        self.quantile
    }

    /// Number of calibration residuals used.
    #[must_use]
    pub const fn calibration_len(&self) -> usize {
        self.calibration_len
    }

    /// Emit the split conformal interval `[point_forecast - q, point_forecast + q]`.
    ///
    /// # Errors
    /// Returns [`ConformalRefusal::NonFiniteInput`] if `point_forecast` is non-finite.
    pub fn predict(&self, point_forecast: f64) -> Result<ConformalInterval, ConformalRefusal> {
        if !point_forecast.is_finite() {
            return Err(ConformalRefusal::NonFiniteInput);
        }
        Ok(ConformalInterval {
            lo: point_forecast - self.quantile,
            hi: point_forecast + self.quantile,
        })
    }
}

/// Outcome of one online step of [`AdaptiveConformalState`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveStepOutcome {
    /// Prediction interval issued prior to observing `realized`.
    pub interval: ConformalInterval,
    /// Whether `realized` fell inside `interval`.
    pub covered: bool,
    /// Effective miscoverage level before the update.
    pub alpha_before: f64,
    /// Updated miscoverage level `alpha_t + gamma * (alpha_target - err_t)`.
    pub alpha_after: f64,
}

/// Adaptive Conformal Inference (ACI) state updating `alpha_t` online on every observation.
#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveConformalState {
    alpha_target: f64,
    alpha_t: f64,
    gamma: f64,
    sorted_abs_residuals: Vec<f64>,
    steps: usize,
    hits: usize,
}

impl AdaptiveConformalState {
    /// Initialise an ACI forecaster at target miscoverage `alpha_target in (0, 1)` and step size
    /// `gamma > 0` over calibration residuals.
    ///
    /// # Errors
    /// Returns [`ConformalRefusal::InvalidAlpha`], [`ConformalRefusal::InvalidStepSize`],
    /// [`ConformalRefusal::EmptyCalibration`], or [`ConformalRefusal::NonFiniteInput`].
    pub fn try_new(
        alpha_target: f64,
        gamma: f64,
        calibration_residuals: &[f64],
    ) -> Result<Self, ConformalRefusal> {
        let zero = f64::from(0_u8);
        let one = f64::from(1_u8);
        if !alpha_target.is_finite() || alpha_target <= zero || alpha_target >= one {
            return Err(ConformalRefusal::InvalidAlpha {
                alpha: alpha_target,
            });
        }
        if !gamma.is_finite() || gamma <= zero {
            return Err(ConformalRefusal::InvalidStepSize { gamma });
        }
        let sorted_abs_residuals = validate_and_sort_abs_residuals(calibration_residuals)?;
        Ok(Self {
            alpha_target,
            alpha_t: alpha_target,
            gamma,
            sorted_abs_residuals,
            steps: 0,
            hits: 0,
        })
    }

    /// Current effective miscoverage level `alpha_t`.
    #[must_use]
    pub const fn current_alpha(&self) -> f64 {
        self.alpha_t
    }

    /// Current conformal half-width radius at `alpha_t`.
    #[must_use]
    pub fn current_radius(&self) -> f64 {
        finite_sample_quantile(&self.sorted_abs_residuals, self.alpha_t)
    }

    /// Empirical coverage fraction `hits / steps`, or `None` before the first step.
    #[must_use]
    pub fn empirical_coverage(&self) -> Option<f64> {
        if self.steps == 0 {
            None
        } else {
            Some(self.hits as f64 / self.steps as f64)
        }
    }

    /// Issue a prediction interval for `point_forecast`, check coverage against `realized`, and
    /// update `alpha_t` via ACI (`alpha_{t+1} = alpha_t + gamma * (alpha_target - err_t)`).
    ///
    /// # Errors
    /// Returns [`ConformalRefusal::NonFiniteInput`] if `point_forecast` or `realized` is non-finite.
    pub fn predict_and_update(
        &mut self,
        point_forecast: f64,
        realized: f64,
    ) -> Result<AdaptiveStepOutcome, ConformalRefusal> {
        if !point_forecast.is_finite() || !realized.is_finite() {
            return Err(ConformalRefusal::NonFiniteInput);
        }
        let radius = self.current_radius();
        let interval = ConformalInterval {
            lo: point_forecast - radius,
            hi: point_forecast + radius,
        };
        let covered = interval.contains(realized);
        self.steps += 1;
        if covered {
            self.hits += 1;
        }
        let err_t = if covered {
            f64::from(0_u8)
        } else {
            f64::from(1_u8)
        };
        let alpha_before = self.alpha_t;
        self.alpha_t = alpha_before + self.gamma * (self.alpha_target - err_t);
        Ok(AdaptiveStepOutcome {
            interval,
            covered,
            alpha_before,
            alpha_after: self.alpha_t,
        })
    }
}
