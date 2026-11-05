// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The record of how this manifold kernel differs from the copy umst-algebra held before it re-exported this one.
//!
//! umst-math `manifold` is the one SDF kernel (MATH-SDF-KERNEL-CANONICAL). The bodies umst-algebra kept before
//! UMST-MATH-CANONICAL-ALGEBRA-REEXPORTS are frozen as the oracle `old` of tests/sdf_kernel_canonical.rs, verbatim from commit 2342b38^ of
//! umst-foundations, and [`RECORDED_DIFFERENCES`] names each body that changed since, with the bound in units in the
//! last place within which the two values agree. A body that is not in the record agrees to 0 units in the last
//! place, and any difference there is a [`KernelRefusal`] naming the body.

/// How a body of this kernel differs from the recorded umst-algebra body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordedChange {
    /// The text changed and the value on every finite input stays within the bound.
    Reformulated,
    /// The body or constant exists here and had no umst-algebra counterpart.
    Added,
}

/// One body that differs from the recorded umst-algebra copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordedDifference {
    /// The function or constant that changed.
    pub body: &'static str,
    /// The kind of change.
    pub change: RecordedChange,
    /// Units in the last place within which this kernel and the recorded body agree on finite inputs.
    pub bound_ulps: u128,
    /// What changed.
    pub reason: &'static str,
}

impl RecordedDifference {
    /// Whether a distance of `ulps` units in the last place lies within this difference's bound.
    #[must_use]
    pub const fn admits(&self, ulps: u128) -> bool {
        ulps <= self.bound_ulps
    }
}

/// Every body that differs from the recorded umst-algebra copy. A reformulated body keeps the value of the
/// recorded one (the same IEEE operations in the same order), so its bound is 0 units in the last place.
pub const RECORDED_DIFFERENCES: [RecordedDifference; 6] = [
    RecordedDifference {
        body: "box_sdf",
        change: RecordedChange::Reformulated,
        bound_ulps: 0,
        reason: "the inner maximum is written by geometric_intersection in place of f64::max",
    },
    RecordedDifference {
        body: "capsule_sdf",
        change: RecordedChange::Reformulated,
        bound_ulps: 0,
        reason: "a segment of zero length returns sphere_union_sdf of one sphere with itself, which is geometric_union of equal values",
    },
    RecordedDifference {
        body: "sphere_union_sdf",
        change: RecordedChange::Added,
        bound_ulps: 0,
        reason: "geometric union of two sphere SDFs; umst-algebra re-exports it",
    },
    RecordedDifference {
        body: "canonicalize_emax_sample",
        change: RecordedChange::Added,
        bound_ulps: 0,
        reason: "far-band truncated sample on the voxel lattice beside canonicalize_voxelize",
    },
    RecordedDifference {
        body: "sdf_shape_canonicalize",
        change: RecordedChange::Added,
        bound_ulps: 0,
        reason: "blake3 digest over the voxel preimage",
    },
    RecordedDifference {
        body: "MANIFOLD_CSG_SMOOTH_K_DEFAULT",
        change: RecordedChange::Added,
        bound_ulps: 0,
        reason: "the smoothing default is a named public constant where umst-algebra held a private literal of the same value",
    },
];

/// Why two kernel values are not accepted as agreeing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelRefusal {
    /// One of the values is NaN or infinite, so no distance in units in the last place exists.
    NonFinite {
        /// The compared body.
        body: &'static str,
    },
    /// The body was added to this kernel, so umst-algebra recorded no value to compare it with.
    NoRecordedCounterpart {
        /// The compared body.
        body: &'static str,
    },
    /// The values differ by more units in the last place than the record allows for the body.
    Disagree {
        /// The compared body.
        body: &'static str,
        /// The distance between the values in units in the last place.
        ulps: u128,
        /// The bound the record states for the body (0 when the body is not recorded).
        bound_ulps: u128,
    },
}

/// The record of `body`, or none when the body agrees with the recorded copy exactly.
#[must_use]
pub fn recorded_difference_of(body: &str) -> Option<&'static RecordedDifference> {
    RECORDED_DIFFERENCES.iter().find(|d| d.body == body)
}

/// The bound in units in the last place within which `body` agrees with the recorded copy: the record's bound, or 0.
#[must_use]
pub fn bound_ulps_of(body: &str) -> u128 {
    recorded_difference_of(body).map_or(0, |d| d.bound_ulps)
}

fn ordered_key(x: f64) -> i64 {
    // IEEE-754 binary64 bits (a bit reinterpretation) reordered so that integer order is numeric order
    let bits = i64::from_ne_bytes(x.to_bits().to_ne_bytes());
    if bits < 0 {
        i64::MIN - bits
    } else {
        bits
    }
}

/// The distance between two finite values in units in the last place.
///
/// # Errors
///
/// [`KernelRefusal::NonFinite`] when either value is NaN or infinite.
pub fn ulp_distance(body: &'static str, a: f64, b: f64) -> Result<u128, KernelRefusal> {
    if !(a.is_finite() && b.is_finite()) {
        return Err(KernelRefusal::NonFinite { body });
    }
    Ok(i128::from(ordered_key(a)).abs_diff(i128::from(ordered_key(b))))
}

/// The distance in units in the last place when this kernel's value `math` agrees with the recorded value
/// `recorded` of `body` within the record's bound.
///
/// # Errors
///
/// [`KernelRefusal`] naming `body` when it was added to this kernel, a value is not finite, or the distance exceeds
/// the bound.
pub fn agree(body: &'static str, math: f64, recorded: f64) -> Result<u128, KernelRefusal> {
    let difference_of_body: Option<&RecordedDifference> = recorded_difference_of(body);
    if difference_of_body.is_some_and(|d| d.change == RecordedChange::Added) {
        return Err(KernelRefusal::NoRecordedCounterpart { body });
    }
    let ulps = ulp_distance(body, math, recorded)?;
    let bound_ulps = bound_ulps_of(body);
    if difference_of_body.map_or(ulps == 0, |difference| difference.admits(ulps)) {
        Ok(ulps)
    } else {
        Err(KernelRefusal::Disagree {
            body,
            ulps,
            bound_ulps,
        })
    }
}
