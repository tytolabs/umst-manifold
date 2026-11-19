// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER: the binary `hertz_energy_split_residual` prints the energy-split residual of
//! the third-verification fixture as an exact rational with an enclosure; this file runs that binary and holds the
//! library to it.
//!
//! The fixture is the same one `src/bin/hertz_energy_split_residual.rs` states (m 0.045 kg, R 0.037 m, E* 1e9 Pa,
//! v_in 2 m/s, chi 0.15 s/m, a contact mode of modal mass 0.05 kg, 800 rad/s, loss factor 0.02, shape 1).
//!
//! `instrument_buildable_at` reads the git object database of this repository (or the one `UMST_MANIFOLD_GIT_DIR`
//! names); a repository it cannot read is a failing test (typed), never a skip.

use std::process::Command;

use umst_manifold::physics::hertz_contact::{
    energy_split_residual_typed, integrate_hertz_modal_impact_typed, ContactMode, HertzImpactParams,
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

fn modes() -> [ContactMode; 1] {
    [ContactMode {
        modal_mass_kg: 0.05,
        omega_rad_s: 800.0,
        eta: 0.02,
        shape_at_contact: 1.0,
    }]
}

/// The library's residual `(sum - kinetic_in) / kinetic_in` at `dt`; the meter prints its negative, `1 - sum / kinetic_in`.
fn library_residual(dt: f64) -> f64 {
    let p = params();
    let kinetic_in = 0.5 * p.mass_kg * p.v_in_m_s * p.v_in_m_s;
    let outcome = integrate_hertz_modal_impact_typed(p, &modes(), dt).expect("library integrates");
    energy_split_residual_typed(kinetic_in, &outcome).expect("library split reads")
}

#[test]
fn the_enclosure_contains_the_librarys_residual() {
    let r = run(&[]);
    assert_eq!(r.code, 0, "{}", r.stdout);
    assert_eq!(field(&r.stdout, "coupled", "commit"), "test-commit");
    assert_eq!(f(&r.stdout, "coupled", "dt"), 5e-8);
    let (lo, hi, value) = (
        f(&r.stdout, "coupled", "lo_f64"),
        f(&r.stdout, "coupled", "hi_f64"),
        f(&r.stdout, "coupled", "residual_f64"),
    );
    for dt in [5e-8, 2.5e-8] {
        let lib = -library_residual(dt);
        assert!(
            lo <= lib && lib <= hi,
            "library residual at dt {dt} = {lib} outside [{lo}, {hi}]"
        );
    }
    // the printed value is the library's residual at dt (the sign is 1 - S/K against (S - K)/K), up to the library's own f64 rounding
    assert!(
        (value - (-library_residual(5e-8))).abs() <= 1e-12,
        "meter {value} against library {}",
        -library_residual(5e-8)
    );
    // one exact rational p/q on the line
    let q = field(&r.stdout, "coupled", "residual");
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
    let width = |r: &Run| f(&r.stdout, "coupled", "hi_f64") - f(&r.stdout, "coupled", "lo_f64");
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

#[test]
fn the_decision_follows_the_interval_and_a_straddle_reads_undecided() {
    let at = run(&[]);
    let (lo, hi) = (
        f(&at.stdout, "coupled", "lo_f64"),
        f(&at.stdout, "coupled", "hi_f64"),
    );
    let decision = field(&at.stdout, "coupled", "decision");
    if hi <= 0.05 {
        assert_eq!(decision, "AtMost");
    } else if lo > 0.05 {
        assert_eq!(decision, "Above");
    } else {
        assert!(decision.starts_with("Undecided"), "{decision}");
    }
    // a tolerance equal to the printed residual lies inside [lo, hi]: Undecided, never a rounded verdict
    let straddle = run(&["--tol", &field(&at.stdout, "coupled", "residual")]);
    assert_eq!(straddle.code, 0, "{}", straddle.stdout);
    assert!(
        field(&straddle.stdout, "coupled", "decision").starts_with("Undecided"),
        "{}",
        straddle.stdout
    );
    assert!(
        straddle.stdout.contains("Undecided{["),
        "{}",
        straddle.stdout
    );
    // a tolerance above the whole interval decides AtMost, one below decides Above
    assert_eq!(
        field(&run(&["--tol", "1/1"]).stdout, "coupled", "decision"),
        "AtMost"
    );
    assert_eq!(
        field(&run(&["--tol", "-1/1"]).stdout, "coupled", "decision"),
        "Above"
    );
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

/// `InstrumentUnbuildable{commit}`: the commit does not hold the two typed integrators the instrument calls.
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

/// The instrument builds at `commit` exactly when that commit's hertz_contact.rs defines both typed integrators.
fn instrument_buildable_at(commit: &str) -> Result<(), InstrumentUnbuildable> {
    let spec = format!("{commit}:src/physics/hertz_contact.rs");
    let out = Command::new("git")
        .args(["--git-dir", &manifold_git_dir(), "show", &spec])
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "ROOT_UNRESOLVED: {spec} unreadable: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let src = String::from_utf8(out.stdout).expect("utf8");
    let has = |name: &str| src.contains(&format!("pub fn {name}("));
    if has("integrate_hertz_impact_typed") && has("integrate_hertz_modal_impact_typed") {
        Ok(())
    } else {
        Err(InstrumentUnbuildable {
            commit: commit.to_string(),
        })
    }
}

#[test]
fn the_instrument_builds_where_both_typed_integrators_exist() {
    // c8f21166 is a5ba13e1's first parent (PB-B10-CONTACT without the rework); a5ba13e1 holds the rework
    for commit in ["c8f21166", "a5ba13e1"] {
        assert_eq!(instrument_buildable_at(commit), Ok(()), "{commit}");
    }
}

/// Fail-first: dcfb5b21 holds neither typed integrator, so nobody reads it as the before side.
#[test]
fn the_instrument_refuses_unbuildable_where_the_typed_integrators_are_absent() {
    assert_eq!(
        instrument_buildable_at("dcfb5b21"),
        Err(InstrumentUnbuildable {
            commit: "dcfb5b21".to_string()
        })
    );
}
