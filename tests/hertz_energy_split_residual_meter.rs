// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER: the binary `hertz_energy_split_residual` prints the energy-split residual of
//! the third-verification fixture as an exact rational with an enclosure; this file runs that binary and holds the
//! library to it.
//!
//! The fixture is the one `src/bin/hertz_energy_split_residual.rs` states (m 0.045 kg, R 0.037 m, E* 1e9 Pa,
//! v_in 2 m/s, chi 0.15 s/m, a rigid plane with no modes). The binary reads only the untyped `integrate_hertz_impact`
//! and the outcome fields `kinetic_out_j` and `dissipated_j`, so it builds at dcfb5b21 (before the rework) as at the
//! commits after it (those readings are measure runs reported in the FROZEN row, not tests); the tests here run at the tip. The typed coupled impact keeps its own no-regression test below.
//!
//! `git_show` reads the git object database of this repository (or the one `UMST_MANIFOLD_GIT_DIR` names); a commit
//! it cannot resolve is a failing test (`ROOT_UNRESOLVED`), never a skip.

use std::process::Command;

use umst_math::exact::{Enclosure, RatRefusal, Rational};

use umst_manifold::physics::hertz_contact::{
    energy_split_residual_typed, integrate_hertz_impact, integrate_hertz_modal_impact_typed,
    ContactMode, HertzImpactParams,
};

const BIN: &str = env!("CARGO_BIN_EXE_hertz_energy_split_residual");

struct Run {
    code: i32,
    stdout: String,
}

fn run(args: &[&str]) -> Run {
    let out = Command::new(BIN)
        .args(args)
        .env("UMST_METER_COMMIT", "test-commit")
        .output()
        .expect("the binary runs");
    Run {
        code: out.status.code().expect("exit code"),
        stdout: String::from_utf8(out.stdout).expect("utf8"),
    }
}

/// The value of `key=` on the stdout line whose `reading=` is `label`.
fn field(stdout: &str, label: &str, key: &str) -> String {
    let line = stdout
        .lines()
        .find(|l| l.contains(&format!("reading={label} ")))
        .unwrap_or_else(|| panic!("no {label} line in {stdout:?}"));
    let pat = format!(" {key}=");
    let start = line
        .find(&pat)
        .unwrap_or_else(|| panic!("no {key} in {line}"))
        + pat.len();
    line[start..].split(' ').next().expect("value").to_string()
}

fn f(stdout: &str, label: &str, key: &str) -> f64 {
    field(stdout, label, key)
        .parse()
        .unwrap_or_else(|e| panic!("{key}: {e}"))
}

/// The fixture's one copy of the numbers: the file the binary reads.
fn fixture() -> meter::Fixture {
    meter::read_fixture(meter::FIXTURE_PATH).expect("the fixture file reads")
}

fn edge(r: Rational) -> f64 {
    meter::f64_edge(r, "test").expect("the value converts to f64")
}

/// The fixture step `dt` and half of it, as the binary computes them.
fn fixture_dt() -> (f64, f64) {
    let dt = edge(fixture().dt_s);
    (dt, dt * edge(rat(1, 2)))
}

fn params() -> HertzImpactParams {
    let fx = fixture();
    HertzImpactParams {
        mass_kg: edge(fx.mass_kg),
        radius_m: edge(fx.radius_m),
        e_star_pa: edge(fx.e_star_pa),
        v_in_m_s: edge(fx.v_in_m_s),
        hunt_crossley_chi_s_per_m: edge(fx.chi_s_per_m),
    }
}

const READING: &str = "rigid_untyped";

fn kinetic_in() -> f64 {
    edge(rat(1, 2)) * params().mass_kg * params().v_in_m_s * params().v_in_m_s
}

/// The library's residual `(sum - kinetic_in) / kinetic_in` of the no-mode impact at `dt`; the meter prints its
/// negative, `1 - sum / kinetic_in`.
fn library_residual(dt: f64) -> f64 {
    let outcome = integrate_hertz_impact(params(), &[], dt).expect("library integrates");
    energy_split_residual_typed(kinetic_in(), &outcome).expect("library split reads")
}

#[test]
fn the_enclosure_contains_the_librarys_residual() {
    let r = run(&[]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert_eq!(field(&r.stdout, READING, "commit"), "test-commit");
    assert_eq!(f(&r.stdout, READING, "dt"), fixture_dt().0);
    let (lo, hi, value) = (
        f(&r.stdout, READING, "lo_f64"),
        f(&r.stdout, READING, "hi_f64"),
        f(&r.stdout, READING, "residual_f64"),
    );
    for dt in [fixture_dt().0, fixture_dt().1] {
        let lib = -library_residual(dt);
        assert!(
            lo <= lib && lib <= hi,
            "library residual at dt {dt} = {lib} outside [{lo}, {hi}]"
        );
    }
    // the printed value is the library's residual at dt (1 - S/K against (S - K)/K), up to the library's own f64 rounding
    assert!(
        (value - (-library_residual(fixture_dt().0))).abs() <= 1e-12,
        "meter {value} against library {}",
        -library_residual(fixture_dt().0)
    );
    let q = field(&r.stdout, READING, "residual");
    let (p, d) = q.split_once('/').expect("p/q");
    assert!(
        p.parse::<i128>().is_ok() && d.parse::<i128>().map(|d| d > 0).unwrap_or(false),
        "{q}"
    );
}

#[test]
fn the_enclosure_narrows_when_the_step_halves() {
    let wide = run(&["--dt", "4e-8"]);
    let narrow = run(&["--dt", "2e-8"]);
    assert_eq!((wide.code, narrow.code), (0, 0));
    let width = |r: &Run| f(&r.stdout, READING, "hi_f64") - f(&r.stdout, READING, "lo_f64");
    assert!(
        width(&narrow) < width(&wide),
        "width at dt/2 {} not below width at dt {}",
        width(&narrow),
        width(&wide)
    );
    assert!(
        width(&narrow) > 0.0,
        "an enclosure of zero width claims an exact integration"
    );
}

/// The decision is two-sided on `|r|`: AtMost only when the enclosure lies inside `[-tol, tol]`, Above only when it
/// lies wholly outside, Undecided otherwise.
#[test]
fn the_decision_is_two_sided_on_the_residual() {
    let at = run(&[]);
    assert_eq!(
        field(&at.stdout, READING, "decision"),
        "AtMost",
        "{}",
        at.stdout
    );
    let residual = field(&at.stdout, READING, "residual");
    // a tolerance equal to the printed residual's magnitude: the enclosure straddles it. The residual is negative (a surplus), so its magnitude is the negated fraction
    let magnitude = residual.trim_start_matches('-');
    let straddle = run(&["--tol", magnitude]);
    assert_eq!(straddle.code, 0, "{}", straddle.stdout);
    assert!(
        field(&straddle.stdout, READING, "decision").starts_with("Undecided{["),
        "{}",
        straddle.stdout
    );
    // a tolerance above the whole interval decides AtMost
    assert_eq!(
        field(&run(&["--tol", "1/1"]).stdout, READING, "decision"),
        "AtMost"
    );
    // a surplus past the tolerance reads Above: the residual is about -2.2e-5, outside [-1e-6, 1e-6]; the one-sided rule `hi <= tol` would have read AtMost
    assert_eq!(
        field(&run(&["--tol", "1/1000000"]).stdout, READING, "decision"),
        "Above"
    );
    // a tolerance that is not positive is refused, never a verdict
    for bad in ["0/1", "-1/1", "1/0"] {
        assert_eq!(run(&["--tol", bad]).code, 2, "{bad}");
    }
}

#[test]
fn a_non_finite_input_prints_its_typed_refusal_and_exits_2() {
    for args in [["--v-in", "NaN"], ["--mass", "inf"], ["--dt", "NaN"]] {
        let r = run(&args);
        assert_eq!(r.code, 2, "{args:?}: {}", r.stdout);
        assert!(
            r.stdout.contains("refusal=Hertz("),
            "{args:?}: {}",
            r.stdout
        );
        assert!(
            r.stdout.contains("exit=2") && !r.stdout.contains(" residual="),
            "{args:?}: {}",
            r.stdout
        );
    }
    assert_eq!(run(&["--bogus", "1"]).code, 2);
}

/// The meter's own arithmetic and decision, compiled into this test from the binary's file so a synthetic enclosure
/// reaches the same `decide` the binary prints; nothing here re-implements them.
#[allow(dead_code, unused)]
#[path = "../src/bin/hertz_energy_split_residual.rs"]
mod meter;

fn rat(num: i128, den: i128) -> Rational {
    Rational::new(num, den).expect("a rational")
}

/// A large surplus reads Above under the `|r|` rule at the ordinary tolerance 5/100: the enclosure
/// `[-3/10, -2/10]` (energy created) and, if the decision takes either side, `[2/10, 3/10]` (energy lost) both lie
/// wholly outside `[-tol, tol]`; inside reads AtMost and a straddling end reads Undecided.
#[test]
fn a_large_surplus_reads_above_at_the_ordinary_tolerance() {
    let tol = rat(5, 100);
    let decide = |lo: Rational, hi: Rational| {
        let e = Enclosure::new(lo, hi).expect("lo <= hi");
        meter::decide(&e, tol).expect("a decision")
    };
    assert_eq!(decide(rat(-3, 10), rat(-2, 10)), "Above");
    assert_eq!(decide(rat(2, 10), rat(3, 10)), "Above");
    assert_eq!(decide(rat(-1, 100), rat(1, 100)), "AtMost");
    assert_eq!(decide(rat(-1, 10), rat(1, 100)), "Undecided{[-1/10,1/100]}");
    assert_eq!(decide(rat(1, 100), rat(1, 10)), "Undecided{[1/100,1/10]}");
}

/// The rounding scale is the exact `floor(S/K) + 1` of the rational, never a float floor or a clamp: S/K below 1
/// gives 1, S/K = 3 gives 4, 5/2 gives 3, and a negative S/K is the typed `ScaleNegative`.
#[test]
fn the_rounding_scale_is_exact_and_refuses_a_negative_sum() {
    assert_eq!(meter::rounding_scale(rat(47, 50)).expect("scale"), 1);
    assert_eq!(meter::rounding_scale(rat(0, 1)).expect("scale"), 1);
    assert_eq!(meter::rounding_scale(rat(3, 1)).expect("scale"), 4);
    assert_eq!(meter::rounding_scale(rat(5, 2)).expect("scale"), 3);
    assert!(matches!(
        meter::rounding_scale(rat(-1, 2)),
        Err(meter::MeterRefusal::ScaleNegative)
    ));
}

/// The dyadic conversion is exact and typed: 3/4 and 1/2 come back as themselves, a non-finite value is `NonFinite`
/// and one beyond i128 is `Exact(.., Overflow)`, never a clamp or a default.
#[test]
fn the_dyadic_conversion_is_exact_and_refuses_what_it_cannot_hold() {
    assert_eq!(meter::f64_exact(0.75, "x").expect("3/4"), rat(3, 4));
    assert_eq!(meter::f64_exact(-0.5, "x").expect("-1/2"), rat(-1, 2));
    assert_eq!(meter::f64_exact(0.0, "x").expect("0"), Rational::ZERO);
    let r = meter::f64_exact(0.045, "x").expect("0.045");
    assert_eq!(r.num() as f64 / r.den() as f64, 0.045);
    assert!(matches!(
        meter::f64_exact(f64::NAN, "x"),
        Err(meter::MeterRefusal::NonFinite("x"))
    ));
    assert!(matches!(
        meter::f64_exact(1e300, "x"),
        Err(meter::MeterRefusal::Exact("x", RatRefusal::Overflow))
    ));
}

/// The fixture file is read, never defaulted: the shipped file parses to the numbers the cell names (exactly, as
/// rationals), and an unreadable path, a missing row and a value that is no exact decimal are the typed refusals.
#[test]
fn the_fixture_file_reads_exactly_and_refuses_what_it_cannot_parse() {
    let fx = fixture();
    assert_eq!(fx.mass_kg, rat(45, 1000));
    assert_eq!(fx.radius_m, rat(37, 1000));
    assert_eq!(fx.e_star_pa, rat(1_000_000_000, 1));
    assert_eq!(fx.v_in_m_s, rat(2, 1));
    assert_eq!(fx.chi_s_per_m, rat(15, 100));
    assert_eq!(fx.dt_s, rat(5, 100_000_000));
    assert!(matches!(
        meter::read_fixture("/nonexistent/fixture.tsv"),
        Err(meter::MeterRefusal::FixtureUnreadable(_))
    ));
    let text = std::fs::read_to_string(meter::FIXTURE_PATH).expect("the fixture file reads");
    let without = |name: &str| {
        text.lines()
            .filter(|l| l.split('\t').next() != Some(name))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(matches!(
        meter::parse_fixture(&without("radius_m")),
        Err(meter::MeterRefusal::FixtureFieldMissing("radius_m"))
    ));
    for bad in ["1e9", "0,15", "", "-", "abc", ".5"] {
        let broken = text.replace("\t0.15\t", &format!("\t{bad}\t"));
        assert!(
            matches!(
                meter::parse_fixture(&broken),
                Err(meter::MeterRefusal::FixtureValueUnparsed(
                    "hunt_crossley_chi_s_per_m"
                ))
            ),
            "{bad:?}"
        );
    }
}

/// The commit the reading ran at is stated, never defaulted: an unset or empty `UMST_METER_COMMIT` prints the typed
/// `CommitUnstated` refusal, exits 2 and prints no reading.
#[test]
fn an_unstated_commit_is_refused_and_prints_no_reading() {
    for value in [None, Some(""), Some("  ")] {
        let mut cmd = Command::new(BIN);
        match value {
            Some(v) => cmd.env("UMST_METER_COMMIT", v),
            None => cmd.env_remove("UMST_METER_COMMIT"),
        };
        let out = cmd.output().expect("the binary runs");
        let stdout = String::from_utf8(out.stdout).expect("utf8");
        assert_eq!(out.status.code(), Some(2), "{value:?}: {stdout}");
        assert!(
            stdout.contains("refusal=CommitUnstated") && stdout.contains("exit=2"),
            "{value:?}: {stdout}"
        );
        assert!(
            !stdout.contains("reading=") && !stdout.contains("unstated"),
            "{value:?}: {stdout}"
        );
    }
}

/// No regression of the typed coupled impact (a contact mode of modal mass 0.05 kg, 800 rad/s, loss factor 0.02,
/// shape 1): its residual enclosure, with the same bound rule, lies inside `[-5/100, 5/100]` at the tip.
#[test]
fn the_typed_coupled_impact_stays_within_the_tolerance() {
    let modes = [ContactMode {
        modal_mass_kg: 0.05,
        omega_rad_s: 800.0,
        eta: 0.02,
        shape_at_contact: 1.0,
    }];
    let residual = |dt: f64| {
        let outcome =
            integrate_hertz_modal_impact_typed(params(), &modes, dt).expect("coupled integrates");
        -energy_split_residual_typed(kinetic_in(), &outcome).expect("coupled split reads")
    };
    let (r1, r2) = (residual(fixture_dt().0), residual(fixture_dt().1));
    let bound = (r1 - r2).abs() + 2.0_f64.powi(-48) * (2.0 - r1).floor().max(1.0);
    assert!(
        r1 - bound >= -0.05 && r1 + bound <= 0.05,
        "coupled residual {r1} with bound {bound} leaves [-1/20, 1/20]"
    );
}

fn manifold_git_dir() -> String {
    if let Ok(dir) = std::env::var("UMST_MANIFOLD_GIT_DIR") {
        return dir;
    }
    let out = Command::new("git")
        .args([
            "-C",
            env!("CARGO_MANIFEST_DIR"),
            "rev-parse",
            "--absolute-git-dir",
        ])
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "ROOT_UNRESOLVED: no git repository at the manifold root and UMST_MANIFOLD_GIT_DIR unset"
    );
    String::from_utf8(out.stdout)
        .expect("utf8")
        .trim()
        .to_string()
}

fn git_show(commit: &str, path: &str) -> Option<String> {
    let git_dir = manifold_git_dir();
    let resolved = Command::new("git")
        .args([
            "--git-dir",
            &git_dir,
            "cat-file",
            "-e",
            &format!("{commit}^{{commit}}"),
        ])
        .status()
        .expect("git runs");
    assert!(
        resolved.success(),
        "ROOT_UNRESOLVED: commit {commit} is not in {git_dir}"
    );
    let out = Command::new("git")
        .args(["--git-dir", &git_dir, "show", &format!("{commit}:{path}")])
        .output()
        .expect("git runs");
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).expect("utf8"))
}

/// Fail-first side, read by git objects: 83719df3 is the newest first parent before e5353eac, where hertz_contact.rs and
/// `pub mod hertz_contact` first appear, so it holds neither and the instrument has nothing to read there; e5353eac
/// holds both (the control that keeps this test from passing on a repository that lacks every commit's files).
#[test]
fn the_newest_first_parent_before_hertz_contact_holds_neither_the_file_nor_the_module() {
    assert!(
        git_show("83719df3", "src/physics/hertz_contact.rs").is_none(),
        "83719df3 holds hertz_contact.rs"
    );
    let module_at = |commit: &str| {
        git_show(commit, "src/physics/mod.rs")
            .unwrap_or_else(|| panic!("ROOT_UNRESOLVED: {commit} holds no src/physics/mod.rs"))
            .contains("pub mod hertz_contact")
    };
    assert!(
        !module_at("83719df3"),
        "83719df3 holds pub mod hertz_contact"
    );
    assert!(
        module_at("e5353eac"),
        "e5353eac does not hold pub mod hertz_contact"
    );
    assert!(
        git_show("e5353eac", "src/physics/hertz_contact.rs")
            .is_some_and(|src| src.contains("pub fn integrate_hertz_impact(")),
        "e5353eac does not hold the integrator"
    );
}
