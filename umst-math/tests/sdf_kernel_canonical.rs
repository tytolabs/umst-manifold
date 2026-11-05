// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! umst-math `manifold` is the one SDF kernel: on dyadic fixture points every primitive and operator agrees with the
//! body umst-algebra held before it re-exported this kernel, within the bound the record states, and each body that
//! differs is named in `RECORDED_DIFFERENCES`; a difference outside the record is refused naming its body.

use std::collections::BTreeSet;

use umst_math::manifold::csg;
use umst_math::manifold::kernel_record::{
    agree, algebra_record as old, bound_ulps_of, ulp_distance, KernelRefusal, RecordedChange, RECORDED_DIFFERENCES,
};
use umst_math::manifold::primitives;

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
fn the_record_names_each_body_once() {
    let names: BTreeSet<&str> = RECORDED_DIFFERENCES.iter().map(|d| d.body).collect();
    assert_eq!(names.len(), RECORDED_DIFFERENCES.len());
    assert!(RECORDED_DIFFERENCES.iter().all(|d| !d.reason.is_empty()));
}
