// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! umst-math `manifold` is the canonical SDF kernel: on dyadic fixture points every primitive and operator agrees with the
//! body umst-algebra held before it re-exported this kernel, within the bound the record states, and each body that
//! differs is named in `RECORDED_DIFFERENCES`; a difference outside the record is refused naming its body.

use std::collections::BTreeSet;

use umst_math::manifold::csg;
use umst_math::manifold::kernel_record::{
    agree, bound_ulps_of, recorded_difference_of, ulp_distance, KernelRefusal, RecordedChange, RECORDED_DIFFERENCES,
};
use umst_math::manifold::primitives;

/// The bodies umst-algebra held before it re-exported this kernel, verbatim from commit 2342b38^ of umst-foundations.
mod old {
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
        if len2 < 1e-30 {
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
        if dlen < 1e-20 {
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
        let k = k.max(1e-12);
        let h = (k - (a - b).abs()).max(0.0) / k;
        a.min(b) - h * h * h * k / 6.0
    }

    /// 1D Helmholtz SDF.
    #[must_use]
    pub fn helmholtz_sdf_1d(alpha: f64, q_hyd: f64) -> f64 {
        -(q_hyd * alpha)
    }
}

/// Dyadic rationals, exact in binary64: the fixture coordinates.
const GRID: [f64; 7] = [-2.0, -1.5, -0.5, 0.0, 0.25, 1.0, 3.0];

fn points() -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for &x in &GRID {
        for &y in &GRID {
            for &z in &GRID {
                out.push([x, y, z]);
            }
        }
    }
    out
}

fn compare(seen: &mut BTreeSet<&'static str>, body: &'static str, math: f64, recorded: f64) {
    seen.insert(body);
    if let Err(refusal) = agree(body, math, recorded) {
        panic!("{refusal:?} at math {math} against recorded {recorded}");
    }
}

#[test]
fn every_primitive_agrees_with_the_recorded_body_within_its_bound() {
    let mut seen = BTreeSet::new();
    let c = [0.25, -0.5, 1.0];
    let half = [1.0, 0.5, 1.5];
    let a = [-1.5, 0.0, 0.25];
    let b = [1.0, 0.25, -0.5];
    for p in points() {
        compare(&mut seen, "sphere_sdf", primitives::sphere_sdf(p, c, 0.5), old::sphere_sdf(p, c, 0.5));
        compare(&mut seen, "box_sdf", primitives::box_sdf(p, c, half), old::box_sdf(p, c, half));
        compare(&mut seen, "point_sdf", primitives::point_sdf(p, c), old::point_sdf(p, c));
        compare(&mut seen, "capsule_sdf", primitives::capsule_sdf(p, a, b, 0.25), old::capsule_sdf(p, a, b, 0.25));
        // the segment of zero length is the branch the record names
        compare(&mut seen, "capsule_sdf", primitives::capsule_sdf(p, a, a, 0.25), old::capsule_sdf(p, a, a, 0.25));
        compare(&mut seen, "line_sdf", primitives::line_sdf(p, a, b), old::line_sdf(p, a, b));
        compare(&mut seen, "line_sdf", primitives::line_sdf(p, a, [0.0; 3]), old::line_sdf(p, a, [0.0; 3]));
    }
    for body in RECORDED_DIFFERENCES.iter().filter(|d| d.change == RecordedChange::Reformulated).map(|d| d.body) {
        assert!(seen.contains(body), "the reformulated body {body} is compared on the fixture points");
    }
}

#[test]
fn every_operator_agrees_with_the_recorded_body_within_its_bound() {
    let mut seen = BTreeSet::new();
    for &a in &GRID {
        for &b in &GRID {
            compare(&mut seen, "gate_conjunction", csg::gate_conjunction(a, b), old::gate_conjunction(a, b));
            compare(&mut seen, "geometric_intersection", csg::geometric_intersection(a, b), old::geometric_intersection(a, b));
            compare(&mut seen, "geometric_union", csg::geometric_union(a, b), old::geometric_union(a, b));
            compare(&mut seen, "helmholtz_sdf_1d", csg::helmholtz_sdf_1d(a, b), old::helmholtz_sdf_1d(a, b));
            for &k in &[0.05, 0.5, 2.0] {
                compare(&mut seen, "smooth_union_sdf", csg::smooth_union_sdf(a, b, k), old::smooth_union_sdf(a, b, k));
            }
        }
    }
}

#[test]
fn each_added_body_exists_under_the_name_the_record_gives() {
    let added: BTreeSet<&str> =
        RECORDED_DIFFERENCES.iter().filter(|d| d.change == RecordedChange::Added).map(|d| d.body).collect();
    let sphere = umst_math::manifold::sdf::SphereSdf { c: [0.0; 3], r: 0.5 };
    // each name is a path the compiler resolves
    let _: fn([f64; 3], [f64; 3], f64, [f64; 3], f64) -> f64 = primitives::sphere_union_sdf;
    assert!(umst_math::manifold::canonicalize::canonicalize_emax_sample(&sphere, 3).is_ok());
    assert!(umst_math::manifold::canonicalize::sdf_shape_canonicalize(&sphere, 3).is_ok());
    assert!((csg::MANIFOLD_CSG_SMOOTH_K_DEFAULT - csg::default_smooth_k()).abs() == 0.0);
    for name in ["sphere_union_sdf", "canonicalize_emax_sample", "sdf_shape_canonicalize", "MANIFOLD_CSG_SMOOTH_K_DEFAULT"] {
        assert!(added.contains(name), "{name} is recorded as added");
    }
    assert_eq!(added.len(), 4);
}

#[test]
fn a_difference_outside_the_record_is_refused_naming_its_body() {
    let v = old::sphere_sdf([1.0, 0.0, 0.0], [0.0; 3], 0.5);
    let next = f64::from_bits(v.to_bits() + 1);
    assert_eq!(bound_ulps_of("sphere_sdf"), 0, "sphere_sdf is not recorded: it agrees to 0 units in the last place");
    assert_eq!(ulp_distance("sphere_sdf", v, next), Ok(1));
    assert_eq!(
        agree("sphere_sdf", next, v),
        Err(KernelRefusal::Disagree { body: "sphere_sdf", ulps: 1, bound_ulps: 0 })
    );
    assert_eq!(agree("box_sdf", f64::NAN, 1.0), Err(KernelRefusal::NonFinite { body: "box_sdf" }));
    assert_eq!(agree("box_sdf", f64::INFINITY, 1.0), Err(KernelRefusal::NonFinite { body: "box_sdf" }));
    // the two zeros are one value, and a sign change is far apart
    assert_eq!(ulp_distance("box_sdf", 0.0, -0.0), Ok(0));
    assert!(ulp_distance("box_sdf", 1.0, -1.0).expect("finite") > 1);
}

#[test]
fn an_added_body_has_no_recorded_counterpart_to_compare() {
    let added = recorded_difference_of("sphere_union_sdf").expect("recorded");
    assert_eq!(added.change, RecordedChange::Added);
    assert_eq!(agree("sphere_union_sdf", 1.0, 1.0), Err(KernelRefusal::NoRecordedCounterpart { body: "sphere_union_sdf" }));
    assert!(recorded_difference_of("sphere_sdf").is_none());
}

#[test]
fn crate_root_reexports_canonical_sdf_trait() {
    let sphere = umst_math::manifold::sdf::SphereSdf { c: [0.25, -0.5, 1.0], r: 0.5 };
    let root_sdf: &dyn umst_math::Sdf = &sphere;
    for p in points() {
        let via_root = root_sdf.dist(p);
        let via_prim = primitives::sphere_sdf(p, sphere.c, sphere.r);
        assert_eq!(agree("sphere_sdf", via_root, via_prim), Ok(0));
    }
}
