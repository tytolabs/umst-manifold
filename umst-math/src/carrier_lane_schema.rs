// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Burn-free UMST carrier semantic-lane schema (`SEMANTIC-LANE-SCHEMA-ONCE-WITHOUT-BURN`).
//!
//! Single source of truth for the 64-lane carrier semantic band (`57..64`), row read/write,
//! migration, and layout invariant validation shared by `umst-manifold` and `umst-semantics`
//! without pulling Burn into the dependency closure.

/// Fixed-width UMST carrier lane count.
pub const UMST_CARRIER_LANE_COUNT: usize = 64;

/// Additive semantic lane schema revision v1.
pub const SEMANTIC_LANE_SCHEMA_V1: u32 = 1;

/// Number of semantic lanes introduced in schema v1.
pub const SEMANTIC_LANE_V1_COUNT: usize = 7;

/// First semantic lane index in the 64-lane carrier (`64 - 7 = 57`).
pub const SEMANTIC_LANE_BASE: usize = UMST_CARRIER_LANE_COUNT - SEMANTIC_LANE_V1_COUNT;

/// Typed identifier for each of the seven v1 semantic lanes on the 64-lane carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemanticLaneId {
    /// Stable concept / shape digest lane (`57`).
    ConceptId,
    /// Relation-graph incidence digest lane (`58`).
    RelationGraph,
    /// Shared-context embedding scalar projection (`59`).
    ContextVector,
    /// Communicative act monotonic timestamp (`60`).
    Timestamp,
    /// Speaker / agent identity lane (`61`).
    SpeakerId,
    /// Illocutionary act / intent tag lane (`62`).
    IntentTag,
    /// Mutual-information confidence lane (`63`).
    Confidence,
}

impl SemanticLaneId {
    /// All seven v1 semantic lanes in carrier-index order.
    pub const ALL: [Self; SEMANTIC_LANE_V1_COUNT] = [
        Self::ConceptId,
        Self::RelationGraph,
        Self::ContextVector,
        Self::Timestamp,
        Self::SpeakerId,
        Self::IntentTag,
        Self::Confidence,
    ];

    /// Carrier index in `57..64`.
    #[must_use]
    pub const fn carrier_index(self) -> usize {
        match self {
            Self::ConceptId => SEMANTIC_LANE_BASE,
            Self::RelationGraph => SEMANTIC_LANE_BASE + 1,
            Self::ContextVector => SEMANTIC_LANE_BASE + 2,
            Self::Timestamp => SEMANTIC_LANE_BASE + 3,
            Self::SpeakerId => SEMANTIC_LANE_BASE + 4,
            Self::IntentTag => SEMANTIC_LANE_BASE + 5,
            Self::Confidence => SEMANTIC_LANE_BASE + 6,
        }
    }

    /// Canonical machine-readable lane name.
    #[must_use]
    pub const fn lane_name(self) -> &'static str {
        match self {
            Self::ConceptId => "concept_id",
            Self::RelationGraph => "relation_graph",
            Self::ContextVector => "context_vector",
            Self::Timestamp => "timestamp",
            Self::SpeakerId => "speaker_id",
            Self::IntentTag => "intent_tag",
            Self::Confidence => "confidence",
        }
    }

    /// Resolve a carrier index in `57..64` to its [`SemanticLaneId`].
    #[must_use]
    pub const fn try_from_carrier_index(index: usize) -> Option<Self> {
        match index {
            57 => Some(Self::ConceptId),
            58 => Some(Self::RelationGraph),
            59 => Some(Self::ContextVector),
            60 => Some(Self::Timestamp),
            61 => Some(Self::SpeakerId),
            62 => Some(Self::IntentTag),
            63 => Some(Self::Confidence),
            _ => None,
        }
    }
}

/// Typed refusal returned by carrier-row read/write/migration helpers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierLaneRefusal {
    /// Carrier row length is smaller than [`UMST_CARRIER_LANE_COUNT`].
    ShortCarrierRow {
        /// Actual row length.
        actual: usize,
        /// Required length (`64`).
        required: usize,
    },
    /// Physical prefix exceeds [`SEMANTIC_LANE_BASE`] (`57`), colliding with semantic lanes.
    PhysicalPrefixOverflow {
        /// Prefix length offered.
        prefix_len: usize,
        /// Maximum permitted physical + reserved length (`57`).
        max_len: usize,
    },
    /// Non-finite scalar encountered in semantic band.
    NonFiniteLaneScalar,
}

/// Current semantic schema revision (`1`).
#[must_use]
pub const fn semantic_schema_revision() -> u32 {
    SEMANTIC_LANE_SCHEMA_V1
}

/// Number of semantic lanes in v1 (`7`).
#[must_use]
pub const fn lane_count() -> usize {
    SEMANTIC_LANE_V1_COUNT
}

/// Validate the v1 64-lane carrier layout invariants (band disjointness and bijective indices).
///
/// # Errors
/// Returns [`CarrierLaneRefusal::PhysicalPrefixOverflow`] if `physical_channel_count > SEMANTIC_LANE_BASE`.
pub fn validate_v1_layout_invariants(
    physical_channel_count: usize,
) -> Result<(), CarrierLaneRefusal> {
    if physical_channel_count > SEMANTIC_LANE_BASE {
        return Err(CarrierLaneRefusal::PhysicalPrefixOverflow {
            prefix_len: physical_channel_count,
            max_len: SEMANTIC_LANE_BASE,
        });
    }
    for (offset, lane) in SemanticLaneId::ALL.iter().enumerate() {
        let idx = lane.carrier_index();
        if idx != SEMANTIC_LANE_BASE + offset
            || SemanticLaneId::try_from_carrier_index(idx) != Some(*lane)
        {
            return Err(CarrierLaneRefusal::ShortCarrierRow {
                actual: idx,
                required: UMST_CARRIER_LANE_COUNT,
            });
        }
    }
    Ok(())
}

/// Read the seven v1 semantic lane scalars from a 64-lane carrier row.
///
/// # Errors
/// Returns [`CarrierLaneRefusal::ShortCarrierRow`] if `row.len() < 64` or
/// [`CarrierLaneRefusal::NonFiniteLaneScalar`] if any semantic lane is non-finite.
pub fn read_from_row(row: &[f64]) -> Result<[f64; SEMANTIC_LANE_V1_COUNT], CarrierLaneRefusal> {
    if row.len() < UMST_CARRIER_LANE_COUNT {
        return Err(CarrierLaneRefusal::ShortCarrierRow {
            actual: row.len(),
            required: UMST_CARRIER_LANE_COUNT,
        });
    }
    let mut out = [0.0_f64; SEMANTIC_LANE_V1_COUNT];
    for (dst, lane) in out.iter_mut().zip(SemanticLaneId::ALL) {
        let v = row[lane.carrier_index()];
        if !v.is_finite() {
            return Err(CarrierLaneRefusal::NonFiniteLaneScalar);
        }
        *dst = v;
    }
    Ok(out)
}

/// Write seven finite semantic lane scalars into a 64-lane carrier row.
///
/// # Errors
/// Returns [`CarrierLaneRefusal::ShortCarrierRow`] if `row.len() < 64` or
/// [`CarrierLaneRefusal::NonFiniteLaneScalar`] if any scalar is non-finite.
pub fn write_into_row(
    row: &mut [f64],
    lanes: &[f64; SEMANTIC_LANE_V1_COUNT],
) -> Result<(), CarrierLaneRefusal> {
    if row.len() < UMST_CARRIER_LANE_COUNT {
        return Err(CarrierLaneRefusal::ShortCarrierRow {
            actual: row.len(),
            required: UMST_CARRIER_LANE_COUNT,
        });
    }
    if !lanes.iter().all(|v| v.is_finite()) {
        return Err(CarrierLaneRefusal::NonFiniteLaneScalar);
    }
    for (src, lane) in lanes.iter().zip(SemanticLaneId::ALL) {
        row[lane.carrier_index()] = *src;
    }
    Ok(())
}

/// Migrate a legacy physical-only row into a full 64-lane v1 carrier row with zeroed semantic band.
///
/// # Errors
/// Returns [`CarrierLaneRefusal::PhysicalPrefixOverflow`] if `legacy_row.len() > 57`.
pub fn migrate_carrier_row(legacy_row: &[f64]) -> Result<Vec<f64>, CarrierLaneRefusal> {
    if legacy_row.len() > SEMANTIC_LANE_BASE {
        return Err(CarrierLaneRefusal::PhysicalPrefixOverflow {
            prefix_len: legacy_row.len(),
            max_len: SEMANTIC_LANE_BASE,
        });
    }
    let mut out = vec![0.0_f64; UMST_CARRIER_LANE_COUNT];
    out[..legacy_row.len()].copy_from_slice(legacy_row);
    Ok(out)
}

/// Migrate a batch of legacy physical-only rows into 64-lane v1 carrier rows.
///
/// # Errors
/// Returns the first [`CarrierLaneRefusal`] encountered.
pub fn migrate_carrier_batch(batch: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, CarrierLaneRefusal> {
    batch.iter().map(|row| migrate_carrier_row(row)).collect()
}
