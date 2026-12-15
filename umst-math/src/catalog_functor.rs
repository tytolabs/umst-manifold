// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Pure catalog → scalar-layout functor witness (Phase 1 §1B + dual-pin lock).
//!
//! Maps catalog **fiber ids** (repo slugs in `catalog.lock.json`) to expected nodal scalar
//! channel counts from the [`ScalarLayoutSidecar`] (`artifacts/scalar_layout.lock.json`).
//! Lean / preview catalog fibers carry **zero** nodal scalars; only the manifold runtime fiber
//! projects to the pinned `scalar_channel_count`.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use thiserror::Error;

/// Expected `schema` value for `artifacts/scalar_layout.lock.json`.
pub const SCALAR_LAYOUT_SCHEMA_V1: &str = "umst_scalar_layout_v1";

/// Parsed nodal scalar channel map from `artifacts/scalar_layout.lock.json`.
///
/// Self-contained in `umst-math` so Rung-1 public crates (`umst-math`, `umst-formal`)
/// require zero private Rung-2 dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutSpec {
    /// Schema version stamp (must equal [`SCALAR_LAYOUT_SCHEMA_V1`]).
    pub schema: String,
    /// Number of scalar columns in the nodal tensor (equals `channel_ids.len()`).
    pub scalar_channel_count: usize,
    /// Ordered channel identifiers matching `SCALAR_[A-Z0-9_]+`.
    pub channel_ids: Vec<String>,
}

/// Failure modes while parsing or validating a scalar layout lock file.
#[derive(Debug, Error)]
pub enum ScalarLayoutError {
    /// Input is not valid JSON or lacks required top-level fields.
    #[error("scalar layout lock is not valid JSON: {0}")]
    Json(String),
    /// Schema string does not match [`SCALAR_LAYOUT_SCHEMA_V1`].
    #[error("scalar layout lock has unsupported schema `{found}` (expected `{SCALAR_LAYOUT_SCHEMA_V1}`)")]
    UnsupportedSchema {
        /// Schema string found in the JSON input.
        found: String,
    },
    /// `scalar_channel_count` is missing, zero, or out of `usize` range.
    #[error("scalar layout lock missing or invalid scalar_channel_count")]
    InvalidChannelCount,
    /// `channel_ids` is missing or empty.
    #[error("scalar layout lock missing channel_ids array")]
    MissingChannelIds,
    /// `scalar_channel_count` disagrees with `channel_ids.len()`.
    #[error("scalar layout drift: scalar_channel_count={count} != channel_ids.len()={len}")]
    ChannelCountMismatch {
        /// Declared `scalar_channel_count`.
        count: usize,
        /// Observed `channel_ids.len()`.
        len: usize,
    },
    /// A channel identifier does not match `SCALAR_[A-Z0-9_]+`.
    #[error("channel_ids[{index}] `{id}` does not match SCALAR_[A-Z0-9_]+")]
    InvalidChannelId {
        /// Zero-based index in `channel_ids`.
        index: usize,
        /// Offending channel identifier.
        id: String,
    },
    /// A channel identifier appears more than once.
    #[error("channel_ids[{index}] `{id}` repeats channel_ids[{first}]")]
    DuplicateChannelId {
        /// Zero-based index of the duplicate occurrence.
        index: usize,
        /// Zero-based index of the first occurrence.
        first: usize,
        /// Repeated channel identifier.
        id: String,
    },
}

/// Parse pinned scalar layout JSON into a validated [`LayoutSpec`].
///
/// Uses `serde_json::Value` directly so `umst-math` keeps `serde` optional and requires
/// zero private workspace dependencies.
///
/// # Errors
/// Returns [`ScalarLayoutError`] for invalid JSON, an unsupported schema, a channel count
/// below one or beyond `usize`, an empty `channel_ids`, a count mismatch, or a malformed /
/// duplicate channel identifier.
pub fn parse_scalar_layout_lock(json: &str) -> Result<LayoutSpec, ScalarLayoutError> {
    let root: Value =
        serde_json::from_str(json).map_err(|e| ScalarLayoutError::Json(e.to_string()))?;
    let Some(obj) = root.as_object() else {
        return Err(ScalarLayoutError::Json(
            "expected top-level JSON object".to_string(),
        ));
    };

    let Some(schema) = obj.get("schema").and_then(Value::as_str) else {
        return Err(ScalarLayoutError::Json(
            "missing string field `schema`".to_string(),
        ));
    };
    if schema != SCALAR_LAYOUT_SCHEMA_V1 {
        return Err(ScalarLayoutError::UnsupportedSchema {
            found: schema.to_string(),
        });
    }

    let Some(raw_count) = obj.get("scalar_channel_count").and_then(Value::as_u64) else {
        return Err(ScalarLayoutError::InvalidChannelCount);
    };
    if raw_count < 1 {
        return Err(ScalarLayoutError::InvalidChannelCount);
    }

    let Some(raw_ids) = obj.get("channel_ids").and_then(Value::as_array) else {
        return Err(ScalarLayoutError::MissingChannelIds);
    };
    if raw_ids.is_empty() {
        return Err(ScalarLayoutError::MissingChannelIds);
    }

    let mut channel_ids = Vec::with_capacity(raw_ids.len());
    for (index, item) in raw_ids.iter().enumerate() {
        let Some(id) = item.as_str() else {
            return Err(ScalarLayoutError::Json(format!(
                "channel_ids[{index}] is not a string"
            )));
        };
        channel_ids.push(id.to_string());
    }

    let count = usize::try_from(raw_count).map_err(|_| ScalarLayoutError::InvalidChannelCount)?;
    let len = channel_ids.len();
    if count != len {
        return Err(ScalarLayoutError::ChannelCountMismatch { count, len });
    }

    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, id) in channel_ids.iter().enumerate() {
        if !is_valid_scalar_channel_id(id) {
            return Err(ScalarLayoutError::InvalidChannelId {
                index,
                id: id.clone(),
            });
        }
        if let Some(&first) = seen.get(id.as_str()) {
            return Err(ScalarLayoutError::DuplicateChannelId {
                index,
                first,
                id: id.clone(),
            });
        }
        seen.insert(id.as_str(), index);
    }

    Ok(LayoutSpec {
        schema: schema.to_string(),
        scalar_channel_count: count,
        channel_ids,
    })
}

fn is_valid_scalar_channel_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("SCALAR_") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Repo slug for the manifold runtime scalar-layout bearer (not a Lean `fiber_pins` entry).
pub const MANIFOLD_RUNTIME_FIBER_ID: &str = "umst-manifold";

/// Pinned nodal scalar layout sidecar (`artifacts/scalar_layout.lock.json`).
pub type ScalarLayoutSidecar = LayoutSpec;

/// Expected nodal scalar channel count for a catalog fiber id given the layout sidecar.
///
/// - [`MANIFOLD_RUNTIME_FIBER_ID`] → `sidecar.scalar_channel_count`
/// - Lean catalog pins (`lean_catalog_lock`) and preview / Track F pins → `0`
#[must_use]
pub fn expected_scalar_channel_count(
    fiber_id: &str,
    lock_role: Option<&str>,
    sidecar: &ScalarLayoutSidecar,
) -> usize {
    if fiber_id == MANIFOLD_RUNTIME_FIBER_ID {
        return sidecar.scalar_channel_count;
    }
    if is_preview_fiber_role(lock_role) {
        return 0;
    }
    if is_lean_catalog_fiber_role(lock_role) {
        return 0;
    }
    0
}

/// Runtime nodal tensor width from the scalar layout sidecar (functor image of manifold fiber).
#[must_use]
pub fn runtime_scalar_channel_count(sidecar: &ScalarLayoutSidecar) -> usize {
    expected_scalar_channel_count(MANIFOLD_RUNTIME_FIBER_ID, None, sidecar)
}

/// Preview / tertiary Track F pins are excluded from composed digest guards.
#[must_use]
pub fn is_preview_fiber_role(lock_role: Option<&str>) -> bool {
    let role = lock_role.unwrap_or("").to_ascii_lowercase();
    role.contains("preview") || role.contains("track_f")
}

/// Lean catalog lock pins (`lean_catalog_lock`) carry module digests only — no nodal scalars.
#[must_use]
pub fn is_lean_catalog_fiber_role(lock_role: Option<&str>) -> bool {
    lock_role
        .map(|r| r.eq_ignore_ascii_case("lean_catalog_lock"))
        .unwrap_or(false)
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// SHA-256 of sorted `repo:digest` pairs for non-preview [`fiber_pins`](Value::get).
#[must_use]
pub fn non_preview_fiber_fingerprint_hex(lock: &Value) -> String {
    let pins = lock
        .get("fiber_pins")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut digests: Vec<String> = pins
        .iter()
        .filter(|pin| !is_preview_fiber_pin_value(pin))
        .filter_map(|pin| {
            let repo = pin.get("repo")?.as_str()?;
            let digest = pin.get("catalog_digest_hex")?.as_str()?;
            Some(format!("{repo}:{digest}"))
        })
        .collect();

    if digests.is_empty() {
        return String::new();
    }

    digests.sort();
    let payload = digests.join("|");
    let hash = Sha256::digest(payload.as_bytes());
    format!("{hash:x}")
}

#[must_use]
fn is_preview_fiber_pin_value(pin: &Value) -> bool {
    is_preview_fiber_role(pin.get("lock_role").and_then(Value::as_str))
}

/// Composed digest guard invariants (mirrors `build.rs` / `catalog_lock_verify.py`).
///
/// For v2 locks with non-preview fibers:
/// - `composed_primary_fiber_fingerprint_hex` matches recomputed fingerprint
/// - `composed_catalog_digest_hex` is 64-char hex and equals `upstream_catalog_digest_hex`
#[must_use]
pub fn composed_digest_guard_holds(lock: &Value) -> bool {
    let version = lock.get("version").and_then(Value::as_u64).unwrap_or(1);
    if version < 2 {
        return true;
    }

    let pins = lock
        .get("fiber_pins")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let non_preview: Vec<&Value> = pins
        .iter()
        .filter(|pin| !is_preview_fiber_pin_value(pin))
        .collect();

    if non_preview.is_empty() {
        return true;
    }

    let fp = non_preview_fiber_fingerprint_hex(lock);
    let stored = lock
        .get("composed_primary_fiber_fingerprint_hex")
        .and_then(Value::as_str)
        .unwrap_or("");
    if stored.is_empty() || stored != fp {
        return false;
    }

    let composed = lock
        .get("composed_catalog_digest_hex")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !is_sha256_hex(composed) {
        return false;
    }

    if let Some(upstream) = lock
        .get("upstream_catalog_digest_hex")
        .and_then(Value::as_str)
        .filter(|u| !u.is_empty())
    {
        if composed != upstream {
            return false;
        }
    }

    true
}

/// Idempotency: recomputing the guard on an already-valid lock stays valid.
#[must_use]
pub fn composed_digest_guard_idempotent(lock: &Value) -> bool {
    if !composed_digest_guard_holds(lock) {
        return true;
    }
    composed_digest_guard_holds(lock)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SIDECAR: &str = r#"{
  "schema": "umst_scalar_layout_v1",
  "scalar_channel_count": 7,
  "channel_ids": [
    "SCALAR_CHANNEL0",
    "SCALAR_HUMIDITY",
    "SCALAR_INTERNAL_VARIABLE_0",
    "SCALAR_TEMPERATURE",
    "SCALAR_DAMAGE",
    "SCALAR_FRACTURE_ENERGY_GC",
    "SCALAR_EPISTEMIC_UNCERTAINTY"
  ]
}"#;

    #[test]
    fn catalog_functor_manifold_runtime_maps_sidecar_count() {
        let sidecar = parse_scalar_layout_lock(SAMPLE_SIDECAR)
            .expect("parse SAMPLE_SIDECAR for catalog_functor manifold-runtime witness (FP §6 Track G catalog harness)");
        assert_eq!(runtime_scalar_channel_count(&sidecar), 7);
    }

    #[test]
    fn catalog_functor_lean_fiber_maps_to_zero() {
        let sidecar = parse_scalar_layout_lock(SAMPLE_SIDECAR)
            .expect("parse SAMPLE_SIDECAR for catalog_functor manifold-runtime witness (FP §6 Track G catalog harness)");
        assert_eq!(
            expected_scalar_channel_count("umst-formal", Some("lean_catalog_lock"), &sidecar),
            0
        );
    }

    #[test]
    fn parse_scalar_layout_lock_rejects_malformed_inputs() {
        assert!(matches!(
            parse_scalar_layout_lock("not-json"),
            Err(ScalarLayoutError::Json(_))
        ));
        assert!(matches!(
            parse_scalar_layout_lock(
                r#"{"schema":"umst_scalar_layout_v0","scalar_channel_count":1,"channel_ids":["SCALAR_X"]}"#
            ),
            Err(ScalarLayoutError::UnsupportedSchema { found }) if found == "umst_scalar_layout_v0"
        ));
        assert!(matches!(
            parse_scalar_layout_lock(
                r#"{"schema":"umst_scalar_layout_v1","scalar_channel_count":0,"channel_ids":["SCALAR_X"]}"#
            ),
            Err(ScalarLayoutError::InvalidChannelCount)
        ));
        assert!(matches!(
            parse_scalar_layout_lock(
                r#"{"schema":"umst_scalar_layout_v1","scalar_channel_count":2,"channel_ids":[]}"#
            ),
            Err(ScalarLayoutError::MissingChannelIds)
        ));
        assert!(matches!(
            parse_scalar_layout_lock(
                r#"{"schema":"umst_scalar_layout_v1","scalar_channel_count":3,"channel_ids":["SCALAR_A","SCALAR_B"]}"#
            ),
            Err(ScalarLayoutError::ChannelCountMismatch { count: 3, len: 2 })
        ));
        assert!(matches!(
            parse_scalar_layout_lock(
                r#"{"schema":"umst_scalar_layout_v1","scalar_channel_count":1,"channel_ids":["scalar_bad"]}"#
            ),
            Err(ScalarLayoutError::InvalidChannelId { index: 0, id }) if id == "scalar_bad"
        ));
        assert!(matches!(
            parse_scalar_layout_lock(
                r#"{"schema":"umst_scalar_layout_v1","scalar_channel_count":2,"channel_ids":["SCALAR_A","SCALAR_A"]}"#
            ),
            Err(ScalarLayoutError::DuplicateChannelId { index: 1, first: 0, id }) if id == "SCALAR_A"
        ));
    }
}
