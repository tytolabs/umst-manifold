// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Geometric multi-channel SDF (`SDF-MULTICHANNEL-GEOMETRIC`).
//!
//! Each channel carries a named material identifier and signed distance at a query point.
//! `argmin` identifies the active material, and the layer boundary clearance is the exact
//! gap between the closest and second-closest channel distances. Named apart from the
//! chemistry density-rung mSDF.

use core::fmt;

use crate::exact::{RatRefusal, Rational};

/// Identifier of one geometric material channel in a multi-channel SDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaterialChannelId(pub u32);

/// Refusal returned when evaluating a multi-channel SDF over empty or non-finite channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiChannelRefusal {
    /// No channels were provided.
    EmptyChannels,
    /// A channel evaluated to `NaN` or `±∞`.
    NonFiniteDistance {
        /// Channel whose distance was non-finite.
        channel: MaterialChannelId,
    },
    /// Two channels shared the same [`MaterialChannelId`].
    DuplicateChannel {
        /// Duplicated channel identifier.
        channel: MaterialChannelId,
    },
}

/// Evaluation result of a geometric multi-channel SDF at a query point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiChannelSdfSample {
    /// Material channel achieving the minimum signed distance (`argmin`).
    pub active_material: MaterialChannelId,
    /// Minimum signed distance across all channels.
    pub min_distance: f64,
    /// Distance to the nearest layer boundary (`second_min - min_distance`), or `None`
    /// when only a single channel is present.
    pub layer_boundary_gap: Option<f64>,
}

/// Pure geometric multi-channel signed-distance evaluator over `(MaterialChannelId, distance)` pairs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometricMultiChannelSdf<'a> {
    channels: &'a [(MaterialChannelId, f64)],
}

impl<'a> GeometricMultiChannelSdf<'a> {
    /// Construct a multi-channel SDF view over evaluated `(channel, signed_distance)` pairs.
    #[must_use]
    pub const fn new(channels: &'a [(MaterialChannelId, f64)]) -> Self {
        Self { channels }
    }

    /// Evaluate the active material (`argmin`) and exact layer-boundary clearance.
    ///
    /// # Errors
    /// Returns [`MultiChannelRefusal::EmptyChannels`], [`MultiChannelRefusal::NonFiniteDistance`],
    /// or [`MultiChannelRefusal::DuplicateChannel`].
    pub fn evaluate(&self) -> Result<MultiChannelSdfSample, MultiChannelRefusal> {
        if self.channels.is_empty() {
            return Err(MultiChannelRefusal::EmptyChannels);
        }
        for i in 0..self.channels.len() {
            let (id_i, d_i) = self.channels[i];
            if !d_i.is_finite() {
                return Err(MultiChannelRefusal::NonFiniteDistance { channel: id_i });
            }
            for &(id_j, _) in &self.channels[(i + 1)..] {
                if id_i == id_j {
                    return Err(MultiChannelRefusal::DuplicateChannel { channel: id_i });
                }
            }
        }
        let mut best: Option<(MaterialChannelId, f64)> = None;
        let mut second: Option<f64> = None;
        for &(id, d) in self.channels {
            match best {
                None => best = Some((id, d)),
                Some((best_id, best_d)) => {
                    if d < best_d || (d == best_d && id < best_id) {
                        second = Some(match second {
                            Some(s) if s < best_d => s,
                            _ => best_d,
                        });
                        best = Some((id, d));
                    } else {
                        second = Some(match second {
                            Some(s) if s <= d => s,
                            _ => d,
                        });
                    }
                }
            }
        }
        let (active_material, min_distance) = best.ok_or(MultiChannelRefusal::EmptyChannels)?;
        let layer_boundary_gap = second.map(|s| s - min_distance);
        Ok(MultiChannelSdfSample {
            active_material,
            min_distance,
            layer_boundary_gap,
        })
    }

    /// Evaluates this multi-channel SDF and certifies the Law F1 zero-set neighbourhood bound
    /// $\varepsilon / m$ against an explicit $G_m$ witness on the band $|f| \le \delta$
    /// (`FORMAL-SDF-EXPORT-ZERO-SET-BOUND-AND-FORGETFUL-FUNCTOR`).
    ///
    /// # Errors
    ///
    /// Returns [`MultiChannelF1Refusal::NoGmWitness`] if `witness` is `None`,
    /// [`MultiChannelF1Refusal::InvalidGmWitness`] if $m \le 0$ or $\delta \le 0$,
    /// [`MultiChannelF1Refusal::ErrorExceedsBand`] if $\varepsilon < 0$ or
    /// $\varepsilon \ge m \delta$, or [`MultiChannelF1Refusal::Channel`] if channel evaluation
    /// fails.
    pub fn verify_zero_set_level_bound(
        &self,
        witness: Option<MultiChannelGmWitness>,
        eps: Rational,
    ) -> Result<(MultiChannelSdfSample, Rational), MultiChannelF1Refusal> {
        let Some(w) = witness else {
            return Err(MultiChannelF1Refusal::NoGmWitness);
        };
        if w.m <= Rational::ZERO || w.delta <= Rational::ZERO {
            return Err(MultiChannelF1Refusal::InvalidGmWitness {
                m: w.m,
                delta: w.delta,
            });
        }
        let band_limit = w.m.checked_mul(w.delta)?;
        if eps < Rational::ZERO || eps >= band_limit {
            return Err(MultiChannelF1Refusal::ErrorExceedsBand { eps, band_limit });
        }
        let sample = self.evaluate().map_err(MultiChannelF1Refusal::Channel)?;
        let radius_bound = eps.checked_div(w.m)?;
        Ok((sample, radius_bound))
    }
}

/// Exact-$\mathbb{Q}$ $G_m$ distance-bound witness for a multi-channel SDF level:
/// $m \cdot d(x, Z_f) \le |f(x)|$ on $|f(x)| \le \delta$, with no gradient and no Lipschitz
/// constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiChannelGmWitness {
    /// Positive lower slope bound $m > 0$.
    pub m: Rational,
    /// Positive band half-width $\delta > 0$.
    pub delta: Rational,
}

/// Typed refusal from Law F1 zero-set level verification on a multi-channel SDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiChannelF1Refusal {
    /// No $G_m$ witness was supplied (e.g. unwitnessed multi-channel `min` seam).
    NoGmWitness,
    /// Supplied $G_m$ witness has non-positive $m$ or $\delta$.
    InvalidGmWitness {
        /// Supplied slope bound.
        m: Rational,
        /// Supplied band half-width.
        delta: Rational,
    },
    /// Level approximation error $\varepsilon$ is negative or $\varepsilon \ge m \delta$.
    ErrorExceedsBand {
        /// Level approximation error.
        eps: Rational,
        /// Band limit $m \delta$.
        band_limit: Rational,
    },
    /// Underlying channel evaluation failed.
    Channel(MultiChannelRefusal),
    /// Exact rational arithmetic overflow or zero division.
    Arithmetic(RatRefusal),
}

impl fmt::Display for MultiChannelF1Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoGmWitness => write!(f, "no G_m witness supplied for multi-channel SDF seam"),
            Self::InvalidGmWitness { m, delta } => {
                write!(
                    f,
                    "invalid G_m witness: m={m:?}, delta={delta:?} (both must be > 0)"
                )
            }
            Self::ErrorExceedsBand { eps, band_limit } => {
                write!(
                    f,
                    "MSDF error eps={eps:?} must satisfy 0 <= eps < m*delta={band_limit:?}"
                )
            }
            Self::Channel(err) => write!(f, "multi-channel SDF refusal: {err:?}"),
            Self::Arithmetic(err) => write!(f, "exact rational arithmetic refusal: {err:?}"),
        }
    }
}

impl From<RatRefusal> for MultiChannelF1Refusal {
    fn from(err: RatRefusal) -> Self {
        Self::Arithmetic(err)
    }
}
