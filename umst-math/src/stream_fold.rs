// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stream fold stops at an RCC floor.
//!
//! A chunk stream contracts a surrogate residual coherence through the stream-D map and stops at
//! the first chunk whose surrogate falls below a floor in `[0, 1]`. [`crate::lindblad`] states the
//! stream-D limit (`streamD_limit_to_Lueders_states`) and carries no numeric rate; the map below is
//! that contraction as egoff already applied it, moved here so the fold has one home. The registry
//! row `rcc_floor_residual_coherence` is a separate policy floor and is not this function's argument.

/// Policy: one token unit closes `1/TOKEN_DECAY_DEN` of the gap to the attractor.
const TOKEN_DECAY_DEN: u32 = 10_000;
/// Policy: one chunk closes at most `1/DECAY_CAP_DEN` of that gap.
const DECAY_CAP_DEN: u32 = 20;
/// Policy: the attractor is `1/ATTRACTOR_DEN`.
const ATTRACTOR_DEN: u32 = 50;
/// Surrogate before any chunk, matching the egoff streaming fold's open prior.
const OPEN_PRIOR: f64 = 1.0;

/// The floor is not a finite value in `[0, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StreamFoldRefusal {
    /// `floor` is non-finite or lies outside `[0, 1]`.
    FloorOutsideUnit,
}

impl std::fmt::Display for StreamFoldRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FloorOutsideUnit => write!(f, "rcc floor is outside [0, 1]"),
        }
    }
}

/// One run of the fold: how many chunks were consumed, and the surrogate after the last of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FoldStop {
    /// Chunks consumed. Equals the caller's own counter when the caller stops on [`RccFold::push_token_units`].
    pub stop_index: usize,
    /// The surrogate after the last consumed chunk, or the open prior when nothing was consumed.
    pub residual: f64,
    /// The residual fell below the floor on the last consumed chunk.
    pub stopped_on_floor: bool,
}

/// Incremental fold. Egoff's stream consumer pushes one chunk's token units at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RccFold {
    residual: f64,
    consumed: usize,
    floor: f64,
}

impl RccFold {
    /// Admit `floor` and open the fold at the prior `1`.
    pub fn start(floor: f64) -> Result<Self, StreamFoldRefusal> {
        Ok(Self {
            residual: OPEN_PRIOR,
            consumed: 0,
            floor: admit_floor(floor)?,
        })
    }

    /// The surrogate after the chunks pushed so far.
    #[must_use]
    pub fn residual(&self) -> f64 {
        self.residual
    }

    /// Chunks pushed so far.
    #[must_use]
    pub fn consumed(&self) -> usize {
        self.consumed
    }

    /// Contract by `token_units` and report whether the surrogate has fallen below the floor.
    pub fn push_token_units(&mut self, token_units: u64) -> bool {
        self.residual = contract_surrogate(self.residual, token_units);
        self.consumed += 1;
        self.residual < self.floor
    }

    /// The stop record of the chunks pushed so far.
    #[must_use]
    pub fn stop(&self) -> FoldStop {
        FoldStop {
            stop_index: self.consumed,
            residual: self.residual,
            stopped_on_floor: self.consumed > 0 && self.residual < self.floor,
        }
    }
}

/// Admit a floor in the closed unit interval.
pub fn admit_floor(floor: f64) -> Result<f64, StreamFoldRefusal> {
    if floor.is_finite() && (0.0..=1.0).contains(&floor) {
        Ok(floor)
    } else {
        Err(StreamFoldRefusal::FloorOutsideUnit)
    }
}

/// One monotone step of the relocated stream-D contraction.
///
/// `next = prior * (1 - decay) + attractor * decay`, with `decay` the minimum of
/// `token_units / TOKEN_DECAY_DEN` and `1/DECAY_CAP_DEN`, and `attractor = 1/ATTRACTOR_DEN`.
/// From the open prior `1` the image stays at or below the prior, because the attractor is below it.
#[must_use]
pub fn contract_surrogate(prior: f64, token_units: u64) -> f64 {
    let x = prior.clamp(0.0, 1.0);
    let decay = ((token_units as f64) / f64::from(TOKEN_DECAY_DEN)).min(1.0 / f64::from(DECAY_CAP_DEN));
    (x * (1.0 - decay) + (1.0 / f64::from(ATTRACTOR_DEN)) * decay).clamp(0.0, 1.0)
}

/// Fold `token_units` until the surrogate falls below `floor`, or the slice ends.
pub fn fold_until_rcc_floor(token_units: &[u64], floor: f64) -> Result<FoldStop, StreamFoldRefusal> {
    let mut fold = RccFold::start(floor)?;
    for &units in token_units {
        if fold.push_token_units(units) {
            return Ok(fold.stop());
        }
    }
    Ok(fold.stop())
}
