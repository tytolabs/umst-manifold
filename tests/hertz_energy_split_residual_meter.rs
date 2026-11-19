// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER: the binary `hertz_energy_split_residual` prints the energy-split residual of
//! the third-verification fixture as an exact rational with an enclosure; this file runs that binary and holds the
//! library to it.
//!
//! The fixture is the one `src/bin/hertz_energy_split_residual.rs` states (m 0.045 kg, R 0.037 m, E* 1e9 Pa,
//! v_in 2 m/s, chi 0.15 s/m, a rigid plane with no modes). The binary reads only the untyped `integrate_hertz_impact`
//! and the outcome fields `kinetic_out_j` and `dissipated_j`, so it builds at dcfb5b21 (before the rework) as at the
//! commits after it; the tests here run at the tip. The typed coupled impact keeps its own no-regression test below.
//!
//! `instrument_buildable_at` reads the git object database of this repository (or the one `UMST_MANIFOLD_GIT_DIR`
//! names); a repository it cannot read is a failing test (typed), never a skip.

use std::process::Command;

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

fn params() -> HertzImpactParams {
    HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.15,
    }
}

const READING: &str = "rigid_untyped";

fn kinetic_in() -> f64 {
    0.5 * params().mass_kg * params().v_in_m_s * params().v_in_m_s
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
    assert_eq!(f(&r.stdout, READING, "dt"), 5e-8);
    let (lo, hi, value) = (
        f(&r.stdout, READING, "lo_f64"),
        f(&r.stdout, READING, "hi_f64"),
        f(&r.stdout, READING, "residual_f64"),
    );
    for dt in [5e-8, 2.5e-8] {
        let lib = -library_residual(dt);
        assert!(
            lo <= lib && lib <= hi,
            "library residual at dt {dt} = {lib} outside [{lo}, {hi}]"
        );
    }
    // the printed value is the library's residual at dt (1 - S/K against (S - K)/K), up to the library's own f64 rounding
    assert!(
        (value - (-library_residual(5e-8))).abs() <= 1e-12,
        "meter {value} against library {}",
        -library_residual(5e-8)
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
    let (r1, r2) = (residual(5e-8), residual(2.5e-8));
    let bound = (r1 - r2).abs() + 2.0_f64.powi(-48) * (2.0 - r1).floor().max(1.0);
    assert!(
        r1 - bound >= -0.05 && r1 + bound <= 0.05,
        "coupled residual {r1} with bound {bound} leaves [-1/20, 1/20]"
    );
}

/// `InstrumentUnbuildable{commit}`: the commit does not hold what the instrument reads (hertz_contact.rs with
/// `integrate_hertz_impact` and the outcome fields `kinetic_out_j` and `dissipated_j`).
#[derive(Debug, PartialEq, Eq)]
struct InstrumentUnbuildable {
    commit: String,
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

/// The instrument builds at `commit` exactly when that commit's hertz_contact.rs defines the integrator and both
/// fields. A commit that git cannot resolve is a failing test (`ROOT_UNRESOLVED`), never an unbuildable verdict.
fn instrument_buildable_at(commit: &str) -> Result<(), InstrumentUnbuildable> {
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
    let spec = format!("{commit}:src/physics/hertz_contact.rs");
    let out = Command::new("git")
        .args(["--git-dir", &git_dir, "show", &spec])
        .output()
        .expect("git runs");
    if !out.status.success() {
        return Err(InstrumentUnbuildable {
            commit: commit.to_string(),
        });
    }
    let src = String::from_utf8(out.stdout).expect("utf8");
    let has = |item: &str| src.contains(item);
    if has("pub fn integrate_hertz_impact(")
        && has("pub kinetic_out_j: f64")
        && has("pub dissipated_j: f64")
    {
        Ok(())
    } else {
        Err(InstrumentUnbuildable {
            commit: commit.to_string(),
        })
    }
}

/// dcfb5b21 is cb5855a0's first parent (before the rework); the others are the commits after it.
#[test]
fn the_instrument_builds_where_the_integrator_and_fields_exist() {
    for commit in ["dcfb5b21", "cb5855a0", "d4b78bea", "a5ba13e1"] {
        assert_eq!(instrument_buildable_at(commit), Ok(()), "{commit}");
    }
}

/// Fail-first: 4368fc76 is the parent of the commit that introduced hertz_contact.rs, so it holds none of it and
/// nobody reads that commit as the before side.
#[test]
fn the_instrument_refuses_unbuildable_where_the_integrator_is_absent() {
    assert_eq!(
        instrument_buildable_at("4368fc76"),
        Err(InstrumentUnbuildable {
            commit: "4368fc76".to_string()
        })
    );
}

const STANZA: &str = "[[bin]]\nname = \"hertz_energy_split_residual\"\npath = \"src/bin/hertz_energy_split_residual.rs\"\n";

fn git_show(commit: &str, path: &str) -> Option<String> {
    let out = Command::new("git")
        .args([
            "--git-dir",
            &manifold_git_dir(),
            "show",
            &format!("{commit}:{path}"),
        ])
        .output()
        .expect("git runs");
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).expect("utf8"))
}

/// The binary builds overlaid at c8f21166 with the stanza: c8f21166's manifest has `autobins = false` and carries
/// neither the binary file nor its stanza, so the overlay (this tip's one `[[bin]]` stanza plus the one binary file)
/// is what makes cargo see it; the stanza is the tip's only manifest change, it names a file the tip holds, and the
/// instrument's integrator and fields exist at c8f21166. The compile itself is the measure run's overlay build.
#[test]
fn the_binary_builds_overlaid_at_c8f21166_with_the_stanza() {
    let base = git_show("c8f21166", "Cargo.toml").expect("ROOT_UNRESOLVED: c8f21166 Cargo.toml");
    assert!(base.contains("autobins = false"), "c8f21166 autodiscovers");
    assert!(
        !base.contains("hertz_energy_split_residual"),
        "c8f21166 already names the binary"
    );
    assert!(
        git_show("c8f21166", "src/bin/hertz_energy_split_residual.rs").is_none(),
        "c8f21166 already holds the binary file"
    );
    let tip = include_str!("../Cargo.toml");
    assert_eq!(
        tip.matches(STANZA).count(),
        1,
        "the tip carries the stanza exactly once"
    );
    assert_eq!(
        tip.matches("hertz_energy_split_residual").count(),
        2,
        "the stanza is the tip's only mention of the binary (name and path)"
    );
    let overlaid = format!("{base}\n{STANZA}");
    assert_eq!(
        overlaid
            .matches("name = \"hertz_energy_split_residual\"")
            .count(),
        1
    );
    assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/bin/hertz_energy_split_residual.rs")
        .is_file());
    assert_eq!(instrument_buildable_at("c8f21166"), Ok(()));
}
