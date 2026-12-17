// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! BARC-cert sidecar emission from a calibration fit (`REGISTRY-BARC-CERT-FROM-CALIBRATION-FIT`).
//!
//! Emits a Draft 2020-12 `barc-cert` sidecar (`calibration_tier`, `workloads`, `epsilon_bounds`,
//! `residual_summary`, `issued_at`, `cadence`, `host_scope`) using exact integer-scaled units
//! (zero floats) so the registry validator can admit a `calibrated` tier flip only when every
//! held-out residual lies within its declared `epsilon_bounds` ceiling.

use core::fmt;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Exact residual summary for one calibrated observable (integer-scaled units, zero floats).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalibrationResidualSummary {
    /// Maximum absolute held-out residual (predicted - measured) in exact integer units.
    pub max_abs_residual: u64,
    /// Mean absolute held-out residual in exact integer units.
    pub mean_abs_residual: u64,
    /// Number of held-out samples evaluated (must be >= 1).
    pub sample_count: u64,
    /// Physical unit label (e.g. `"kPa"`, `"milli_strain"`).
    pub unit: String,
    /// Workload identifier that produced this residual summary.
    pub workload_id: String,
}

/// Emitted BARC-cert sidecar structure matching `schema/barc-cert.schema.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalibrationBarcCert {
    /// Schema revision (`0` for v0 BARC-cert schema).
    pub schema_version: u64,
    /// Registry cartridge identifier (e.g. `"tytolabs/umst-cartridge-polymer"`).
    pub cartridge_id: String,
    /// Calibration tier (`"calibrated"` when emitted from a passing fit).
    pub calibration_tier: String,
    /// Named calibration fixture workloads covered by the fit.
    pub workloads: Vec<String>,
    /// Per-observable honest epsilon ceilings (positive integers in observable units).
    pub epsilon_bounds: BTreeMap<String, u64>,
    /// Per-observable held-out residual summaries.
    pub residual_summary: BTreeMap<String, CalibrationResidualSummary>,
    /// ISO-8601 issuance timestamp.
    pub issued_at: String,
    /// Re-issue cadence (`"T-Quick"`, `"T-Standard"`, `"T-Full"`, or `"T-Recursive"`).
    pub cadence: String,
    /// Path-level host namespace (no host bytes in cert payload).
    pub host_scope: String,
}

/// Typed refusal returned when a calibration fit cannot emit a valid BARC-cert sidecar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalibrationCertRefusal {
    /// Cartridge identifier is empty.
    EmptyCartridgeId,
    /// No workloads were supplied.
    EmptyWorkloads,
    /// No epsilon bounds were supplied.
    EmptyEpsilonBounds,
    /// No residual summaries were supplied.
    EmptyResidualSummary,
    /// An epsilon bound is zero (must be strictly positive).
    NonPositiveEpsilonBound {
        /// Observable key with a zero bound.
        observable: String,
    },
    /// A residual entry has zero samples or an empty unit/workload.
    InvalidResidualEntry {
        /// Observable key.
        observable: String,
        /// Reason the entry is invalid.
        reason: String,
    },
    /// A residual summary has no corresponding epsilon bound.
    MissingEpsilonBound {
        /// Observable key lacking an epsilon bound.
        observable: String,
    },
    /// A held-out residual exceeds the declared epsilon bound.
    ResidualExceedsBound {
        /// Observable key.
        observable: String,
        /// Observed maximum absolute residual.
        max_abs_residual: u64,
        /// Declared epsilon ceiling.
        epsilon_bound: u64,
    },
}

impl fmt::Display for CalibrationCertRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCartridgeId => write!(f, "cartridge_id is empty"),
            Self::EmptyWorkloads => write!(f, "workloads list is empty"),
            Self::EmptyEpsilonBounds => write!(f, "epsilon_bounds is empty"),
            Self::EmptyResidualSummary => write!(f, "residual_summary is empty"),
            Self::NonPositiveEpsilonBound { observable } => {
                write!(f, "epsilon_bound for {observable} must be > 0")
            }
            Self::InvalidResidualEntry { observable, reason } => {
                write!(f, "invalid residual_summary for {observable}: {reason}")
            }
            Self::MissingEpsilonBound { observable } => {
                write!(f, "residual_summary for {observable} lacks an epsilon_bound")
            }
            Self::ResidualExceedsBound {
                observable,
                max_abs_residual,
                epsilon_bound,
            } => write!(
                f,
                "observable {observable} max_abs_residual {max_abs_residual} exceeds epsilon_bound {epsilon_bound}"
            ),
        }
    }
}

impl std::error::Error for CalibrationCertRefusal {}

/// Issuance metadata for a [`CalibrationBarcCert`] sidecar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalibrationCertMetadata {
    /// ISO-8601 issuance timestamp.
    pub issued_at: String,
    /// Re-issue cadence (`"T-Quick"`, `"T-Standard"`, `"T-Full"`, or `"T-Recursive"`).
    pub cadence: String,
    /// Path-level host namespace (no host bytes in cert payload).
    pub host_scope: String,
}

/// Emit a validated [`CalibrationBarcCert`] sidecar from a calibration fit's workloads,
/// epsilon bounds, and held-out residual summaries.
///
/// # Errors
/// Returns a typed [`CalibrationCertRefusal`] if any required section is empty, any bound is
/// non-positive, or any held-out residual exceeds its declared epsilon bound.
pub fn emit_barc_cert_from_fit(
    cartridge_id: impl Into<String>,
    workloads: Vec<String>,
    epsilon_bounds: BTreeMap<String, u64>,
    residual_summary: BTreeMap<String, CalibrationResidualSummary>,
    metadata: CalibrationCertMetadata,
) -> Result<CalibrationBarcCert, CalibrationCertRefusal> {
    let cid = cartridge_id.into();
    if cid.trim().is_empty() {
        return Err(CalibrationCertRefusal::EmptyCartridgeId);
    }
    if workloads.is_empty() {
        return Err(CalibrationCertRefusal::EmptyWorkloads);
    }
    if epsilon_bounds.is_empty() {
        return Err(CalibrationCertRefusal::EmptyEpsilonBounds);
    }
    if residual_summary.is_empty() {
        return Err(CalibrationCertRefusal::EmptyResidualSummary);
    }
    for (obs, &bound) in &epsilon_bounds {
        if bound == 0 {
            return Err(CalibrationCertRefusal::NonPositiveEpsilonBound {
                observable: obs.clone(),
            });
        }
    }
    for (obs, entry) in &residual_summary {
        if entry.sample_count == 0 {
            return Err(CalibrationCertRefusal::InvalidResidualEntry {
                observable: obs.clone(),
                reason: "sample_count is zero".to_owned(),
            });
        }
        if entry.unit.trim().is_empty() {
            return Err(CalibrationCertRefusal::InvalidResidualEntry {
                observable: obs.clone(),
                reason: "unit is empty".to_owned(),
            });
        }
        let Some(&bound) = epsilon_bounds.get(obs) else {
            return Err(CalibrationCertRefusal::MissingEpsilonBound {
                observable: obs.clone(),
            });
        };
        if entry.max_abs_residual > bound {
            return Err(CalibrationCertRefusal::ResidualExceedsBound {
                observable: obs.clone(),
                max_abs_residual: entry.max_abs_residual,
                epsilon_bound: bound,
            });
        }
    }

    Ok(CalibrationBarcCert {
        schema_version: 0,
        cartridge_id: cid,
        calibration_tier: "calibrated".to_owned(),
        workloads,
        epsilon_bounds,
        residual_summary,
        issued_at: metadata.issued_at,
        cadence: metadata.cadence,
        host_scope: metadata.host_scope,
    })
}

/// Serialize a [`CalibrationBarcCert`] into a `serde_json::Value` conforming to
/// `schema/barc-cert.schema.json`.
#[must_use]
pub fn barc_cert_to_json(cert: &CalibrationBarcCert) -> Value {
    let mut eps_map = Map::new();
    for (k, &v) in &cert.epsilon_bounds {
        eps_map.insert(k.clone(), json!(v));
    }
    let mut res_map = Map::new();
    for (k, r) in &cert.residual_summary {
        res_map.insert(
            k.clone(),
            json!({
                "max_abs_residual": r.max_abs_residual,
                "mean_abs_residual": r.mean_abs_residual,
                "sample_count": r.sample_count,
                "unit": r.unit,
                "workload_id": r.workload_id,
            }),
        );
    }
    json!({
        "schema_version": cert.schema_version,
        "cartridge_id": cert.cartridge_id,
        "calibration_tier": cert.calibration_tier,
        "workloads": cert.workloads,
        "epsilon_bounds": Value::Object(eps_map),
        "residual_summary": Value::Object(res_map),
        "issued_at": cert.issued_at,
        "cadence": cert.cadence,
        "host_scope": cert.host_scope,
    })
}
