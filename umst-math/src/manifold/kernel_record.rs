// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The record of how this manifold kernel differs from the copy umst-algebra held before it re-exported this one.
//!
//! umst-math `manifold` is the one SDF kernel (MATH-SDF-KERNEL-CANONICAL). The bodies umst-algebra kept before
//! UMST-MATH-CANONICAL-ALGEBRA-REEXPORTS are frozen here as [`algebra_record`], verbatim from commit 2342b38^ of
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

/// The bound in units in the last place within which `body` agrees with the recorded copy: the record's bound, or 0.
#[must_use]
pub fn bound_ulps_of(body: &str) -> u128 {
    RECORDED_DIFFERENCES.iter().find(|d| d.body == body).map_or(0, |d| d.bound_ulps)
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
/// [`KernelRefusal`] naming `body` when a value is not finite or the distance exceeds the bound.
pub fn agree(body: &'static str, math: f64, recorded: f64) -> Result<u128, KernelRefusal> {
    let ulps = ulp_distance(body, math, recorded)?;
    let bound_ulps = bound_ulps_of(body);
    if ulps <= bound_ulps {
        Ok(ulps)
    } else {
        Err(KernelRefusal::Disagree { body, ulps, bound_ulps })
    }
}

/// The bodies umst-algebra held before it re-exported this kernel, verbatim.
pub mod algebra_record {
    use super::inverse_power_of_ten;

    /// Sphere SDF.
    #[must_use]
    pub fn sphere_sdf(p: [f64; 3], center: [f64; 3], r: f64) -> f64 {
        let dx = p[0] - center[0];
        let dy = p[1] - center[1];
        let dz = p[2] - center[2];
        (dx * dx + dy * dy + dz * dz).sqrt() - r
    }

    /// Axis-aligned box SDF.
    #[must_use]
    pub fn box_sdf(p: [f64; 3], c: [f64; 3], half: [f64; 3]) -> f64 {
        let o = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        let q = [o[0].abs() - half[0], o[1].abs() - half[1], o[2].abs() - half[2]];
        let ax = q[0].max(0.0);
        let ay = q[1].max(0.0);
        let az = q[2].max(0.0);
        let term = (ax * ax + ay * ay + az * az).sqrt();
        term + q[0].max(q[1].max(q[2])).min(0.0)
    }

    /// Distance to a point.
    #[must_use]
    pub fn point_sdf(p: [f64; 3], c: [f64; 3]) -> f64 {
        let d = (p[0] - c[0]).powi(2) + (p[1] - c[1]).powi(2) + (p[2] - c[2]).powi(2);
        d.sqrt()
    }

    /// Capsule SDF.
    #[must_use]
    pub fn capsule_sdf(p: [f64; 3], a: [f64; 3], b: [f64; 3], r: f64) -> f64 {
        let pa = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len2 = ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2];
        if len2 < inverse_power_of_ten(30) {
            return (pa[0] * pa[0] + pa[1] * pa[1] + pa[2] * pa[2]).sqrt() - r;
        }
        let t = (pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2]) / len2;
        // the projection parameter on the segment: the interval [0, 1], NaN passing through
        let t = if t < 0.0 {
            0.0
        } else if t > 1.0 {
            1.0
        } else {
            t
        };
        let h = [pa[0] - t * ba[0], pa[1] - t * ba[1], pa[2] - t * ba[2]];
        (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt() - r
    }

    /// Distance to an infinite line.
    #[must_use]
    pub fn line_sdf(p: [f64; 3], a: [f64; 3], d: [f64; 3]) -> f64 {
        let dlen = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if dlen < inverse_power_of_ten(20) {
            return point_sdf(p, a);
        }
        let u = [d[0] / dlen, d[1] / dlen, d[2] / dlen];
        let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let t = ap[0] * u[0] + ap[1] * u[1] + ap[2] * u[2];
        let q = [a[0] + t * u[0] - p[0], a[1] + t * u[1] - p[1], a[2] + t * u[2] - p[2]];
        (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt()
    }

    /// Gate conjunction.
    #[must_use]
    pub fn gate_conjunction(a: f64, b: f64) -> f64 {
        a.max(b)
    }

    /// Geometric intersection.
    #[must_use]
    pub fn geometric_intersection(a: f64, b: f64) -> f64 {
        a.max(b)
    }

    /// Geometric union.
    #[must_use]
    pub fn geometric_union(a: f64, b: f64) -> f64 {
        a.min(b)
    }

    /// Quilez polynomial smooth union.
    #[must_use]
    pub fn smooth_union_sdf(a: f64, b: f64, k: f64) -> f64 {
        let k = k.max(inverse_power_of_ten(12));
        let h = (k - (a - b).abs()).max(0.0) / k;
        a.min(b) - h * h * h * k / f64::from(6u8)
    }

    /// 1D Helmholtz SDF.
    #[must_use]
    pub fn helmholtz_sdf_1d(alpha: f64, q_hyd: f64) -> f64 {
        -(q_hyd * alpha)
    }
}

/// 10^-`n`, the thresholds the recorded bodies compare against: written as the quotient of 1 by ten to the `n`
/// (exact up to 10^22, so 10^-12 and 10^-20 equal the decimal literals; 10^-30 is within a few units in the last place
/// of its literal, and it only decides a branch on a segment shorter than 10^-15).
fn inverse_power_of_ten(n: i32) -> f64 {
    1.0 / f64::from(10u8).powi(n)
}
