// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Geometric multi-channel SDF (`SDF-MULTICHANNEL-GEOMETRIC`).
//!
//! Each channel carries a named material identifier and signed distance at a query point.
//! `argmin` identifies the active material, and the layer boundary clearance is the exact
//! gap between the closest and second-closest channel distances. Named apart from the
//! chemistry density-rung mSDF.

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
        let (active_material, min_distance) =
            best.ok_or(MultiChannelRefusal::EmptyChannels)?;
        let layer_boundary_gap = second.map(|s| s - min_distance);
        Ok(MultiChannelSdfSample {
            active_material,
            min_distance,
            layer_boundary_gap,
        })
    }
}
