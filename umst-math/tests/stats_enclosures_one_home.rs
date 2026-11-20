// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The statistics home: every function returns an enclosure that contains the exact value, checked against exact
//! rational characterisations of the roots and, at the float edge only, against `f64` oracles with a stated bound.

use core::cmp::Ordering;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use umst_math::stats::chi2::{
    chi2_sf_enclosure, decide, erfc_enclosure, normal_two_sided_quantile_enclosure, Decision,
};
use umst_math::stats::clopper_pearson::clopper_pearson;
use umst_math::stats::hoeffding::{hoeffding_halfwidth, hoeffding_tail};
use umst_math::stats::interval::{
    exp_enclosure, ln2_enclosure, ln_enclosure, pi_enclosure, rat, round_outward, sqrt_enclosure,
    ExactRat, RatInterval, StatsRefusal,
};
use umst_math::stats::mutual_information::mi_with_bias;
use umst_math::stats::wilson::{wilson, Sampling};

fn r(n: i128, d: i128) -> ExactRat {
    rat(n, d).expect("a nonzero denominator")
}

fn f(x: ExactRat) -> f64 {
    x.num() as f64 / x.den() as f64
}

fn width(iv: RatInterval) -> f64 {
    f(iv.hi().checked_sub(iv.lo()).expect("small endpoints"))
}

/// The interval contains the float `x` up to `tol` (the float is an oracle, so it carries its own rounding).
fn contains_f64(iv: RatInterval, x: f64, tol: f64) -> bool {
    f(iv.lo()) - tol <= x && x <= f(iv.hi()) + tol
}

fn le(a: ExactRat, b: ExactRat) -> bool {
    a.try_cmp(b).expect("small") != Ordering::Greater
}

fn sq(a: ExactRat) -> ExactRat {
    a.checked_mul(a).expect("small")
}

// ---------------------------------------------------------------------------------------------------------------
// Elementary enclosures
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn elementary_enclosures_contain_the_real_values() {
    assert!(contains_f64(
        ln2_enclosure().unwrap(),
        core::f64::consts::LN_2,
        1e-15
    ));
    assert!(contains_f64(
        pi_enclosure().unwrap(),
        core::f64::consts::PI,
        1e-15
    ));
    assert!(contains_f64(
        exp_enclosure(RatInterval::point(ExactRat::ONE)).unwrap(),
        core::f64::consts::E,
        1e-15
    ));
    assert!(contains_f64(
        exp_enclosure(RatInterval::point(r(-5, 1))).unwrap(),
        (-5.0f64).exp(),
        1e-15
    ));
    assert!(contains_f64(
        sqrt_enclosure(RatInterval::point(r(2, 1))).unwrap(),
        core::f64::consts::SQRT_2,
        1e-15
    ));
    assert!(contains_f64(
        ln_enclosure(RatInterval::point(r(10, 1))).unwrap(),
        10.0f64.ln(),
        1e-14
    ));
    assert!(contains_f64(
        ln_enclosure(RatInterval::point(r(1, 100))).unwrap(),
        0.01f64.ln(),
        1e-14
    ));
    for iv in [ln2_enclosure().unwrap(), pi_enclosure().unwrap()] {
        assert!(width(iv) < 1e-12, "width {}", width(iv));
    }
}

#[test]
fn the_ln2_enclosure_lies_inside_the_cited_enclosure_of_the_constants_table() {
    let ln2 = ln2_enclosure().unwrap();
    assert!(umst_math::umst_constants::LOG_TWO_ENCLOSURE_LOWER <= f(ln2.lo()));
    assert!(f(ln2.hi()) <= umst_math::umst_constants::LOG_TWO_ENCLOSURE_UPPER);
}

#[test]
fn rounding_outward_contains_the_interval_and_refuses_a_bad_grid() {
    let iv = RatInterval::new(r(1, 3), r(2, 3)).unwrap();
    let out = round_outward(iv, 1000).unwrap();
    assert!(le(out.lo(), iv.lo()) && le(iv.hi(), out.hi()));
    assert!(out.lo().den() <= 1000 && out.hi().den() <= 1000);
    assert_eq!(round_outward(out, 1000).unwrap(), out);
    assert_eq!(round_outward(iv, 0), Err(StatsRefusal::NonPositiveGrid));
}

#[test]
fn an_overflowing_radicand_and_a_negative_one_are_typed_refusals() {
    assert_eq!(
        sqrt_enclosure(RatInterval::point(r(-1, 1))),
        Err(StatsRefusal::NegativeRadicand)
    );
    assert_eq!(
        sqrt_enclosure(RatInterval::point(r(i128::MAX / 2, 1))),
        Err(StatsRefusal::Overflow)
    );
    assert_eq!(
        ln_enclosure(RatInterval::point(ExactRat::ZERO)),
        Err(StatsRefusal::LogArgumentNotPositive)
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Clopper-Pearson
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn clopper_pearson_at_n2_k1_encloses_the_exact_roots_within_1e12() {
    // P(X >= 1) = 1 - (1 - p)^2 = 0.025 gives lower = 1 - sqrt(0.975); P(X <= 1) = 1 - p^2 = 0.025 gives
    // upper = sqrt(0.975): the exact characterisation is checked on the enclosure ends in rational arithmetic.
    let cp = clopper_pearson(1, 2, r(1, 20)).unwrap();
    let target = r(39, 40);
    let (a, b) = (cp.lower.lo(), cp.lower.hi());
    let one = ExactRat::ONE;
    assert!(
        le(sq(one.checked_sub(b).unwrap()), target) && le(target, sq(one.checked_sub(a).unwrap())),
        "lower {a:?} {b:?}"
    );
    let (a, b) = (cp.upper.lo(), cp.upper.hi());
    assert!(le(sq(a), target) && le(target, sq(b)), "upper {a:?} {b:?}");
    assert!(
        width(cp.lower) <= 1e-12 && width(cp.upper) <= 1e-12,
        "{} {}",
        width(cp.lower),
        width(cp.upper)
    );
    // the value is 0.0125791..., not a rational: the enclosure is not a point
    assert!(width(cp.lower) > 0.0);
}

#[test]
fn clopper_pearson_edges_are_exact_and_the_share_lies_inside() {
    let zero = clopper_pearson(0, 1, r(1, 20)).unwrap();
    assert_eq!(zero.lower, RatInterval::point(ExactRat::ZERO));
    assert!(
        le(zero.upper.lo(), r(39, 40)) && le(r(39, 40), zero.upper.hi()),
        "k=0, n=1: upper = 1 - alpha/2"
    );
    let all = clopper_pearson(7, 7, r(1, 20)).unwrap();
    assert_eq!(all.upper, RatInterval::point(ExactRat::ONE));
    for n in 1..=12_u64 {
        for k in 0..=n {
            let cp = clopper_pearson(k, n, r(1, 20)).unwrap();
            let share = r(i128::from(k), i128::from(n));
            assert!(
                le(cp.lower.hi(), share) && le(share, cp.upper.lo()),
                "k={k} n={n}"
            );
        }
    }
}

fn tail_ge(n: u64, k: u64, p: f64) -> f64 {
    let c = |n: u64, j: u64| (1..=j).fold(1.0f64, |acc, i| acc * (n - j + i) as f64 / i as f64);
    (k..=n)
        .map(|j| c(n, j) * p.powi(j as i32) * (1.0 - p).powi((n - j) as i32))
        .sum()
}

#[test]
fn clopper_pearson_agrees_with_a_float_tail_at_the_float_edge() {
    for (k, n) in [(3_u64, 10_u64), (1, 5), (9, 12), (5, 8)] {
        let cp = clopper_pearson(k, n, r(1, 20)).unwrap();
        // lower: P(X >= k; p) = 0.025 at p in the enclosure; the float tail is within 1e-12 of 0.025 at its ends
        let (lo, hi) = (f(cp.lower.lo()), f(cp.lower.hi()));
        assert!(
            tail_ge(n, k, lo) <= 0.025 + 1e-12 && tail_ge(n, k, hi) >= 0.025 - 1e-12,
            "lower k={k} n={n}"
        );
        // upper: P(X <= k; p) = 1 - P(X >= k + 1; p) = 0.025
        let (lo, hi) = (f(cp.upper.lo()), f(cp.upper.hi()));
        assert!(
            1.0 - tail_ge(n, k + 1, lo) >= 0.025 - 1e-12
                && 1.0 - tail_ge(n, k + 1, hi) <= 0.025 + 1e-12,
            "upper k={k} n={n}"
        );
    }
}

#[test]
fn clopper_pearson_refusals_are_typed() {
    assert_eq!(
        clopper_pearson(1, 0, r(1, 20)),
        Err(StatsRefusal::InvalidCounts { k: 1, n: 0 })
    );
    assert_eq!(
        clopper_pearson(3, 2, r(1, 20)),
        Err(StatsRefusal::InvalidCounts { k: 3, n: 2 })
    );
    assert_eq!(
        clopper_pearson(1, 2, ExactRat::ZERO),
        Err(StatsRefusal::AlphaOutsideUnitInterval)
    );
    assert_eq!(
        clopper_pearson(1, 2, ExactRat::ONE),
        Err(StatsRefusal::AlphaOutsideUnitInterval)
    );
    assert_eq!(
        clopper_pearson(100, 200, r(1, 20)),
        Err(StatsRefusal::Overflow)
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Chi-square, erfc and the normal quantile
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn erfc_encloses_known_values_and_decreases() {
    let at0 = erfc_enclosure(RatInterval::point(ExactRat::ZERO)).unwrap();
    assert!(contains_f64(at0, 1.0, 1e-13));
    // erfc(1) = 0.157299207050285 (Abramowitz and Stegun, Handbook of Mathematical Functions, 1964, Table 7.1)
    let at1 = erfc_enclosure(RatInterval::point(ExactRat::ONE)).unwrap();
    assert!(contains_f64(at1, 0.157_299_207_050_285, 1e-12), "{at1:?}");
    let at2 = erfc_enclosure(RatInterval::point(r(2, 1))).unwrap();
    assert!(at2.hi().try_cmp(at1.lo()).unwrap() == Ordering::Less);
    // above the series limit only the sound bound 0 <= erfc(x) <= exp(-x^2) holds
    let far = erfc_enclosure(RatInterval::point(r(5, 1))).unwrap();
    assert_eq!(far.lo(), ExactRat::ZERO);
    assert!(f(far.hi()) <= (-25.0f64).exp() + 1e-14);
}

#[test]
fn the_critical_value_of_chi_square_one_gives_p_of_one_twentieth() {
    // the 0.05 critical value of chi-square with one degree of freedom is 3.841458820694124 (NIST/SEMATECH
    // e-Handbook of Statistical Methods, section 1.3.6.7.4)
    let g = RatInterval::point(r(3_841_458_820_694_124, 1_000_000_000_000_000));
    let p = chi2_sf_enclosure(g).unwrap();
    assert!(contains_f64(p, 0.05, 1e-11), "{p:?}");
    assert!(width(p) < 1e-11);
}

#[test]
fn a_p_value_that_straddles_the_level_is_undecided_and_a_point_is_decided() {
    let level = r(1, 20);
    // a measured G of 3.8415 with an enclosure of half-width 1e-4 (the width of its own logarithms) straddles 0.05
    let g = RatInterval::new(r(38_414, 10_000), r(38_416, 10_000)).unwrap();
    let p = chi2_sf_enclosure(g).unwrap();
    assert!(le(p.lo(), level) && le(level, p.hi()), "{p:?}");
    assert_eq!(decide(p, level).unwrap(), Decision::Undecided);
    // the exact value 3.8415 lies above the critical value, so its p-value is below 0.05
    let exact = chi2_sf_enclosure(RatInterval::point(r(38_415, 10_000))).unwrap();
    assert_eq!(decide(exact, level).unwrap(), Decision::Reject);
    let small = chi2_sf_enclosure(RatInterval::point(r(1, 10))).unwrap();
    assert_eq!(decide(small, level).unwrap(), Decision::Retain);
}

#[test]
fn the_chi_square_survival_function_decreases_and_far_values_are_bounded() {
    let mut last = r(2, 1);
    for g in [0_i128, 1, 2, 4, 8, 12, 18] {
        let p = chi2_sf_enclosure(RatInterval::point(r(g, 1))).unwrap();
        assert!(le(p.hi(), last) || g == 0, "g={g}");
        last = p.hi();
    }
    let far = chi2_sf_enclosure(RatInterval::point(r(200, 1))).unwrap();
    assert_eq!(far.lo(), ExactRat::ZERO);
    // the upper end is the exponential bound rounded outward to the grid 2^-50
    assert!(f(far.hi()) <= 2.0 / 1_125_899_906_842_624.0);
}

#[test]
fn the_normal_quantile_at_one_twentieth_is_1_959964_with_a_narrow_enclosure() {
    // the two-sided 95 % critical value of the standard normal is 1.959964 (Abramowitz and Stegun 1964, Table 26.1)
    let z = normal_two_sided_quantile_enclosure(r(1, 20)).unwrap();
    assert!(contains_f64(z, 1.959_964, 5e-7), "{z:?}");
    assert!(width(z) < 2e-12, "{}", width(z));
    assert_eq!(
        normal_two_sided_quantile_enclosure(ExactRat::ZERO),
        Err(StatsRefusal::AlphaOutsideUnitInterval)
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Wilson and Hoeffding
// ---------------------------------------------------------------------------------------------------------------

fn wilson_f64(k: f64, n: f64, z: f64) -> (f64, f64) {
    let p = k / n;
    let d = 1.0 + z * z / n;
    let c = (p + z * z / (2.0 * n)) / d;
    let m = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
    (c - m, c + m)
}

#[test]
fn wilson_encloses_the_float_bounds_and_contains_the_share_for_every_n() {
    let z = normal_two_sided_quantile_enclosure(r(1, 20)).unwrap();
    for n in 1..=40_u64 {
        for k in 0..=n {
            let w = wilson(k, n, r(1, 20)).unwrap();
            let share = r(i128::from(k), i128::from(n));
            assert!(
                le(w.lower.lo(), share) && le(share, w.upper.hi()),
                "share k={k} n={n}"
            );
            let (lo, hi) = wilson_f64(k as f64, n as f64, f(z.lo()));
            assert!(
                contains_f64(w.lower, lo, 1e-12) && contains_f64(w.upper, hi, 1e-12),
                "float edge k={k} n={n}"
            );
        }
    }
}

#[test]
fn wilson_refuses_bad_counts_and_a_level_outside_the_unit_interval() {
    assert_eq!(
        wilson(1, 0, r(1, 20)),
        Err(StatsRefusal::InvalidCounts { k: 1, n: 0 })
    );
    assert_eq!(
        wilson(5, 4, r(1, 20)),
        Err(StatsRefusal::InvalidCounts { k: 5, n: 4 })
    );
    assert_eq!(
        wilson(1, 4, ExactRat::ONE),
        Err(StatsRefusal::AlphaOutsideUnitInterval)
    );
}

#[test]
fn the_wilson_interval_carries_the_hoeffding_sampling_enclosure_or_says_it_is_vacuous() {
    // at n = 100 and level 1/20 the sampling half-width is sqrt(ln 40 / 200) = 0.1358...
    match wilson(30, 100, r(1, 20)).unwrap().sampling {
        Sampling::Halfwidth(h) => assert!(contains_f64(h, (40.0f64.ln() / 200.0).sqrt(), 1e-9)),
        Sampling::Vacuous => panic!("n = 100 gives a half-width below 1"),
    }
    // one sample cannot bound a mean to within the whole range at level 1/100
    assert_eq!(wilson(1, 1, r(1, 100)).unwrap().sampling, Sampling::Vacuous);
}

#[test]
fn hoeffding_encloses_the_float_bound_and_inverts_it() {
    for (n, t) in [(100_u64, r(1, 10)), (25, r(1, 5)), (400, r(1, 20))] {
        let b = hoeffding_tail(n, t).unwrap();
        let exact = (2.0 * (-2.0 * n as f64 * f(t) * f(t)).exp()).min(1.0);
        assert!(contains_f64(b, exact, 1e-12), "n={n} {b:?} {exact}");
    }
    let hw = hoeffding_halfwidth(100, r(1, 20)).unwrap();
    assert!(
        contains_f64(hw, (40.0f64.ln() / 200.0).sqrt(), 1e-9),
        "{hw:?}"
    );
    assert!(width(hw) < 1e-9);
    assert_eq!(
        hoeffding_halfwidth(1, r(1, 100)),
        Err(StatsRefusal::Vacuous)
    );
    assert_eq!(
        hoeffding_halfwidth(10, ExactRat::ONE),
        Err(StatsRefusal::AlphaOutsideUnitInterval)
    );
    assert_eq!(
        hoeffding_tail(0, r(1, 10)),
        Err(StatsRefusal::InvalidCounts { k: 0, n: 0 })
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Mutual information with its bias and p-value
// ---------------------------------------------------------------------------------------------------------------

fn mi_f64(t: &[Vec<u64>]) -> (f64, f64) {
    let n: f64 = t.iter().flatten().map(|&c| c as f64).sum();
    let rows: Vec<f64> = t
        .iter()
        .map(|r| r.iter().map(|&c| c as f64).sum())
        .collect();
    let cols: Vec<f64> = (0..t[0].len())
        .map(|j| t.iter().map(|r| r[j] as f64).sum())
        .collect();
    let mut nats = 0.0;
    for (i, row) in t.iter().enumerate() {
        for (j, &c) in row.iter().enumerate() {
            if c > 0 {
                let c = c as f64;
                nats += c / n * (c * n / (rows[i] * cols[j])).ln();
            }
        }
    }
    (nats / core::f64::consts::LN_2, 2.0 * n * nats)
}

#[test]
fn mutual_information_matches_the_float_oracle_on_deterministic_tables() {
    let mut s = 12_345_u64;
    let mut next = |m: u64| {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 33) % m
    };
    for _ in 0..40 {
        let t = vec![vec![next(30), next(30)], vec![next(30), next(30)]];
        let Ok(m) = mi_with_bias(&t) else {
            // a zero margin is a typed refusal, never a value
            assert_eq!(mi_with_bias(&t), Err(StatsRefusal::DegenerateTable));
            continue;
        };
        let (bits, g) = mi_f64(&t);
        assert!(
            contains_f64(m.value_bits, bits.max(0.0), 1e-12),
            "{t:?} {bits} {:?}",
            m.value_bits
        );
        assert!(contains_f64(m.g_statistic, g.max(0.0), 1e-11), "{t:?}");
        let n: u64 = t.iter().flatten().sum();
        assert!(contains_f64(
            m.miller_madow_bias_bits,
            1.0 / (2.0 * n as f64 * core::f64::consts::LN_2),
            1e-12
        ));
        assert_eq!(m.df, 1);
    }
}

#[test]
fn perfect_association_is_one_bit_and_independence_is_zero_bits() {
    let perfect = mi_with_bias(&[vec![10, 0], vec![0, 10]]).unwrap();
    assert!(
        contains_f64(perfect.value_bits, 1.0, 1e-12),
        "{:?}",
        perfect.value_bits
    );
    assert_eq!(decide(perfect.p, r(1, 20)).unwrap(), Decision::Reject);
    let indep = mi_with_bias(&[vec![5, 5], vec![5, 5]]).unwrap();
    assert_eq!(indep.value_bits.lo(), ExactRat::ZERO);
    assert!(f(indep.value_bits.hi()) < 1e-12);
    assert_eq!(decide(indep.p, r(1, 20)).unwrap(), Decision::Retain);
    // the plug-in value of independent data is positive-or-zero, below its bias bound, and the p-value decides
    assert!(f(indep.value_bits.hi()) <= f(indep.miller_madow_bias_bits.hi()));
    assert_eq!(indep.decision(r(1, 20)).unwrap(), Decision::Retain);
    assert_eq!(perfect.decision(r(1, 20)).unwrap(), Decision::Reject);
}

#[test]
fn a_moderately_associated_table_is_rejected_and_its_g_matches_the_float_oracle() {
    // 60/40 against 40/60 has G near 8, well above the 0.05 critical value 3.84
    let table = [vec![60, 40], vec![40, 60]];
    let m = mi_with_bias(&table).unwrap();
    assert!(contains_f64(m.g_statistic, mi_f64(&table).1, 1e-10));
    assert_eq!(m.decision(r(1, 20)).unwrap(), Decision::Reject);
    // the same data judged at a level below its p-value is retained
    assert_eq!(m.decision(r(1, 1000)).unwrap(), Decision::Retain);
}

#[test]
fn degenerate_and_unsupported_tables_are_typed_refusals() {
    assert_eq!(
        mi_with_bias(&[vec![1, 2]]),
        Err(StatsRefusal::DegenerateTable)
    );
    assert_eq!(
        mi_with_bias(&[vec![1, 2], vec![3]]),
        Err(StatsRefusal::DegenerateTable)
    );
    assert_eq!(
        mi_with_bias(&[vec![0, 0], vec![3, 4]]),
        Err(StatsRefusal::DegenerateTable)
    );
    assert_eq!(
        mi_with_bias(&[vec![1, 2, 3], vec![4, 5, 6], vec![7, 8, 9]]),
        Err(StatsRefusal::UnsupportedDegreesOfFreedom { df: 4 })
    );
}

// ---------------------------------------------------------------------------------------------------------------
// One home
// ---------------------------------------------------------------------------------------------------------------

/// Each Rust source file under `dir`, once by identity. A directory is entered once, by its canonical path, and a
/// file is kept by its canonical path, so a symlink back into the tree (a workspace root's `umst/umst -> .`) or a
/// second path to one repository adds no copy; a symlink cycle ends at the first revisit instead of at the
/// operating system's link limit (40 hops on Linux, which counted one definition 41 times, 20 November 2026).
/// A path that does not resolve (a dangling link) names no file and is passed over, as before.
fn rust_files(dir: &Path, seen_dirs: &mut BTreeSet<PathBuf>, out: &mut BTreeSet<PathBuf>) {
    let Ok(canonical) = std::fs::canonicalize(dir) else {
        return;
    };
    if !seen_dirs.insert(canonical.clone()) {
        return;
    }
    let Ok(rd) = std::fs::read_dir(&canonical) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        if p.is_dir() {
            if matches!(
                name.as_ref(),
                "target" | ".git" | "dist-newstyle" | "node_modules" | ".lake" | "scratch"
            ) {
                continue;
            }
            rust_files(&p, seen_dirs, out);
        } else if name.ends_with(".rs") {
            if let Ok(file) = std::fs::canonicalize(&p) {
                out.insert(file);
            }
        }
    }
}

/// The number of definitions `fn <name>(` across the Rust sources under `root`, each file counted once.
fn definitions_under(root: &Path, name: &str) -> usize {
    let mut files = BTreeSet::new();
    rust_files(root, &mut BTreeSet::new(), &mut files);
    let needle = format!("fn {name}(");
    files
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .map(|t| {
            t.lines()
                .filter(|l| {
                    l.trim_start().starts_with("pub fn ") || l.trim_start().starts_with("fn ")
                })
                .filter(|l| l.contains(&needle))
                .count()
        })
        .sum()
}

/// The number of definitions `fn <name>(` across the Rust sources of the checkout that holds this crate.
fn definitions(name: &str) -> usize {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // umst-math sits in umst-manifold, which sits in the umst/ directory of the workspace when the whole tree is
    // checked out; a lone checkout of umst-manifold is searched alone
    let root = crate_dir
        .parent()
        .and_then(Path::parent)
        .filter(|p| p.file_name().is_some_and(|n| n == "umst"))
        .unwrap_or(&crate_dir)
        .to_path_buf();
    definitions_under(&root, name)
}

/// A fixture tree with one definition reached by three paths: the file itself, a symlink cycle `umst/umst -> .`
/// (the alias a workspace root carries) and a second symlink to the same repository. Counting by identity finds one.
#[cfg(unix)]
#[test]
fn a_definition_reached_by_a_symlink_cycle_and_an_alias_counts_once() {
    use std::os::unix::fs::symlink;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .expect("the clock reads after 1970");
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("one_home_identity_{}_{stamp}", std::process::id()));
    let umst = base.join("umst");
    let src = umst.join("repo-a").join("src");
    std::fs::create_dir_all(&src).expect("fixture directories");
    std::fs::write(
        src.join("lib.rs"),
        "pub fn census_probe_target(x: u8) -> u8 {\n    x\n}\n",
    )
    .expect("fixture source");
    symlink(".", umst.join("umst")).expect("cycle link umst/umst -> .");
    symlink("repo-a", umst.join("repo-a-alias")).expect("alias link to the same repository");
    assert_eq!(definitions_under(&umst, "census_probe_target"), 1);
    // the census still sees a second, real definition: identity collapses paths, never files
    std::fs::create_dir_all(umst.join("repo-b")).expect("second repository");
    std::fs::write(
        umst.join("repo-b").join("lib.rs"),
        "fn census_probe_target() {}\n",
    )
    .expect("second source");
    assert_eq!(definitions_under(&umst, "census_probe_target"), 2);
}

#[test]
fn the_workspace_holds_one_clopper_pearson_and_one_mi_with_bias() {
    assert_eq!(definitions("clopper_pearson"), 1);
    assert_eq!(definitions("mi_with_bias"), 1);
    assert_eq!(definitions("chi2_sf_enclosure"), 1);
}

#[test]
fn a_product_of_two_grid_values_near_one_rounds_without_overflow() {
    use umst_math::stats::interval::mul;
    const GRID_2_50: i128 = 1_125_899_906_842_624;
    let near_one = RatInterval::point(r(GRID_2_50 - 1, GRID_2_50));
    let p = mul(near_one, near_one).unwrap();
    assert!(le(p.lo(), p.hi()) && le(p.hi(), ExactRat::ONE));
    // (1 - 2^-50)^2 = 1 - 2^-49 + 2^-100 lies between the grid points 1 - 2^-49 and 1 - 2^-50
    assert_eq!(p.lo(), r(GRID_2_50 - 2, GRID_2_50));
    assert_eq!(p.hi(), r(GRID_2_50 - 1, GRID_2_50));
}
