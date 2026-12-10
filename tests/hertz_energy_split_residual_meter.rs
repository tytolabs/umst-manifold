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
//! The fail-first side reads cited git objects copied into this file and held to their blob ids by a pure SHA-1, so
//! the test runs the same in a repository and in the extracted layout `record-proof --committed` builds.

use std::process::Command;

use umst_manifold::physics::hertz_energy_split_residual as meter;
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
fn fixture() -> meter::SplitResidualFixture {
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
        Err(meter::SplitResidualRefusal::ScaleNegative)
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
        Err(meter::SplitResidualRefusal::NonFinite("x"))
    ));
    assert!(matches!(
        meter::f64_exact(1e300, "x"),
        Err(meter::SplitResidualRefusal::Exact("x", RatRefusal::Overflow))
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
        Err(meter::SplitResidualRefusal::FixtureUnreadable(_))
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
        Err(meter::SplitResidualRefusal::FixtureFieldMissing("radius_m"))
    ));
    for bad in ["1e9", "0,15", "", "-", "abc", ".5"] {
        let broken = text.replace("\t0.15\t", &format!("\t{bad}\t"));
        assert!(
            matches!(
                meter::parse_fixture(&broken),
                Err(meter::SplitResidualRefusal::FixtureValueUnparsed(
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

// The fail-first side is read from cited git objects copied into this file, never from a repository at test time:
// `record-proof --committed` runs this test in an extracted layout with no object database (es_pin_proof_nogit.log,
// 7 Dec 2026: 10 passed, 1 failed, ROOT_UNRESOLVED). Each copy is held to its git blob id by `git_blob_id`, a pure
// SHA-1 of `blob <len>\0<bytes>` (git's object id), so a copy that drifts from the object it cites fails here, and
// `git cat-file -p <id>` in any clone of umst-manifold reproduces it.
//
// Cited objects (umst-manifold):
// - commit 83719df3ee93e083c0fa9ee47556bcb7cd3b96c6 (the newest first parent before e5353eac): tree src/physics
//   87c732162e4705e74ff238dc36bc1d3f61369992 holds no hertz_contact.rs; src/physics/mod.rs is blob
//   ad0b274dffbaed264e4de21d6d8f5f71cb793c83 (1631 bytes).
// - commit e5353eacd0a246eadc4612853071c86102fe882e (where hertz_contact.rs and `pub mod hertz_contact` first appear):
//   src/physics/mod.rs is blob f8d6b34a7c109f1b48ce4a3b94ec33716e6f45f3 (2479 bytes); src/physics/hertz_contact.rs is
//   blob cc962b7043e88f7797432a90bb038e23aa5fb105 (10270 bytes).

const PHYSICS_MOD_AT_83719DF3_BLOB: &str = "ad0b274dffbaed264e4de21d6d8f5f71cb793c83";
const PHYSICS_MOD_AT_83719DF3: &str = concat!(
    // the SPDX tags of the cited object, split so a licence scanner does not read them as this file's
    "// SPDX",
    "-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar\n",
    "// SPDX",
    "-License-Identifier: MIT\n",
    r#"pub mod adjoint;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod adjoint_q1_hex;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod compliance_functional;
pub mod dec_operators;
pub mod dec_primal;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod device_sheet;
pub mod error;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod extruded_plate;
pub mod framework;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod grid_witness;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod hex_elasticity;
pub mod laplacian;
pub mod linear;
pub mod mechanics;
pub mod mechanics_operator;
#[cfg(feature = "mechanics-adjoint")]
pub mod mechanics_solve_port;
pub mod modal_loss;
pub use modal_loss::ImpactSoundMode;
pub mod operator;
pub mod operators;
pub mod orchestration;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod pcg_reduction;
#[cfg(feature = "thmc-coupled")]
pub(crate) mod pipeline;
#[cfg(feature = "topology-density-evolution")]
pub mod prime_spectral_filter;
pub mod protocols;
pub mod rheology_analytic;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod solve_budget;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod solver_region;
pub mod solvers;
pub mod thmc_umst_sync;
pub mod time_orchestration;
pub mod topology;
#[cfg(feature = "topology-density-evolution")]
pub mod topology_filter;

pub use error::PhysicsError;
"#
);

const PHYSICS_MOD_AT_E5353EAC_BLOB: &str = "f8d6b34a7c109f1b48ce4a3b94ec33716e6f45f3";
const PHYSICS_MOD_AT_E5353EAC: &str = concat!(
    // the SPDX tags of the cited object, split so a licence scanner does not read them as this file's
    "// SPDX",
    "-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar\n",
    "// SPDX",
    "-License-Identifier: MIT\n",
    r#"pub mod adjoint;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod adjoint_q1_hex;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod compliance_functional;
pub mod dec_operators;
pub mod dec_primal;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod device_sheet;
pub mod error;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod extruded_plate;
pub mod framework;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod grid_witness;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod hex_elasticity;
pub mod laplacian;
pub mod linear;
pub mod mechanics;
pub mod mechanics_operator;
#[cfg(feature = "mechanics-adjoint")]
pub mod mechanics_solve_port;
pub mod hertz_contact;
pub use hertz_contact::{HertzImpactOutcome, HertzImpactParams};
pub mod modal_loss;
pub use modal_loss::ImpactSoundMode;

/// Production keeper for the crate-root Hertz sphere-plane surface (PB-B10).
///
/// Private so the keeper itself is not a new unwired pub; [`time_orchestration`]
/// calls it so the crate-root surface has a non-test reader beyond `lib.rs`.
#[must_use]
pub(crate) fn hertz_contact_surface_holds() -> bool {
    // Type ascription (with `=`) so the wire gate counts HertzImpactParams as a reader;
    // a bare `HertzImpactParams { ... }` line matches the re-export-list refuse pattern.
    let params: HertzImpactParams = HertzImpactParams {
        mass_kg: 0.045,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: 2.0,
        hunt_crossley_chi_s_per_m: 0.0,
    };
    crate::hertz_sphere_plane_impact(params, &[], 1e-7, 0.05).is_ok()
}
pub mod operator;
pub mod operators;
pub mod orchestration;
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub mod pcg_reduction;
#[cfg(feature = "thmc-coupled")]
pub(crate) mod pipeline;
#[cfg(feature = "topology-density-evolution")]
pub mod prime_spectral_filter;
pub mod protocols;
pub mod rheology_analytic;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod solve_budget;
#[cfg(feature = "mechanics-adjoint-q1-hex")]
pub mod solver_region;
pub mod solvers;
pub mod thmc_umst_sync;
pub mod time_orchestration;
pub mod topology;
#[cfg(feature = "topology-density-evolution")]
pub mod topology_filter;

pub use error::PhysicsError;
"#
);

const HERTZ_CONTACT_AT_E5353EAC_BLOB: &str = "cc962b7043e88f7797432a90bb038e23aa5fb105";
const HERTZ_CONTACT_AT_E5353EAC: &str = concat!(
    // the SPDX tags of the cited object, split so a licence scanner does not read them as this file's
    "// SPDX",
    "-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar\n",
    "// SPDX",
    "-License-Identifier: AGPL-3.0-or-later\n",
    r#"//! Hertz and Hunt–Crossley sphere-on-plane impact with optional modal coupling.
//!
//! Elastic Hertz force `F = n δ^{3/2}` with `n = (4/3) E* √R`. Maximum compression
//! follows energy balance `(2/5) n δ_max^{5/2} = (1/2) m v²` (**Derived**).
//! Elastic contact duration closed form
//! `t_c = JOHNSON_DURATION_FACTOR · δ_max / v` (**Cited**: Johnson, K. L.,
//! *Contact Mechanics*, Cambridge University Press, 1985, Ch. 11 Impact; the
//! numerical factor 2.94 is the elastic Hertz impact duration coefficient from
//! the beta-function integral in that chapter. Exact print equation number is
//! typed **Absent** until the book is consulted at the operator desk).
//!
//! Hunt–Crossley damping: `F = n δ^{3/2} (1 + (3/2) χ δ̇)` while `δ > 0`.
//! Restitution `e = v_out / v_in` with `e > 1` refused by typed [`PhysicsError`].

use crate::physics::modal_loss::ImpactSoundMode;
use crate::physics::PhysicsError;

/// Johnson (1985) Ch. 11 elastic Hertz impact duration coefficient (**Cited**).
///
/// Total contact time `t_c ≈ 2.94 δ_max / v_0` for elastic sphere–plane impact.
pub const JOHNSON_DURATION_FACTOR: f64 = 2.94;

/// Citation pin for the Johnson duration factor (print equation number not yet recorded).
pub const JOHNSON_1985_DURATION_CITATION: &str =
    "Johnson, K. L., Contact Mechanics, Cambridge Univ. Press, 1985, Ch. 11 (Impact); \
     duration factor 2.94 for elastic Hertz sphere impact (t_c = 2.94 δ_max / v_0). \
     Print equation number: Absent until operator desk consult";

/// Hertz contact stiffness `n = (4/3) E_star * sqrt(R)` [SI: N/m^{3/2}].
#[must_use]
pub fn hertz_stiffness_n(e_star_pa: f64, radius_m: f64) -> Result<f64, PhysicsError> {
    if !(e_star_pa.is_finite() && e_star_pa > 0.0 && radius_m.is_finite() && radius_m > 0.0) {
        return Err(PhysicsError::Domain {
            detail: "hertz: E* and R must be finite and > 0".into(),
        });
    }
    Ok((4.0 / 3.0) * e_star_pa * radius_m.sqrt())
}

/// Maximum elastic compression from energy balance (**Derived**).
#[must_use]
pub fn hertz_max_compression(mass_kg: f64, v_in_m_s: f64, n: f64) -> Result<f64, PhysicsError> {
    if !(mass_kg.is_finite() && mass_kg > 0.0 && v_in_m_s.is_finite() && v_in_m_s > 0.0 && n > 0.0) {
        return Err(PhysicsError::Domain {
            detail: "hertz: m, v_in, n must be finite and > 0".into(),
        });
    }
    let kinetic = 0.5 * mass_kg * v_in_m_s * v_in_m_s;
    Ok((5.0 * kinetic / (2.0 * n)).powf(0.4))
}

/// Closed-form elastic Hertz contact duration (Johnson Ch. 11 factor).
#[must_use]
pub fn johnson_hertz_contact_duration_s(
    mass_kg: f64,
    v_in_m_s: f64,
    n: f64,
) -> Result<f64, PhysicsError> {
    let delta_max = hertz_max_compression(mass_kg, v_in_m_s, n)?;
    Ok(JOHNSON_DURATION_FACTOR * delta_max / v_in_m_s)
}

/// Parameters for a sphere-on-plane impact integration.
#[derive(Debug, Clone, Copy)]
pub struct HertzImpactParams {
    pub mass_kg: f64,
    pub radius_m: f64,
    pub e_star_pa: f64,
    pub v_in_m_s: f64,
    /// Hunt–Crossley damping parameter χ [s/m]; 0 = elastic Hertz.
    pub hunt_crossley_chi_s_per_m: f64,
}

/// Integrated impact outcome.
#[derive(Debug, Clone, Copy)]
pub struct HertzImpactOutcome {
    pub contact_duration_s: f64,
    pub v_out_m_s: f64,
    pub kinetic_out_j: f64,
    pub dissipated_j: f64,
    pub modal_j: f64,
    pub restitution: f64,
    /// Johnson (1985) Ch. 11 duration citation pin carried on every outcome (**Cited**).
    pub johnson_duration_citation: &'static str,
}

/// Stated numerical bound above which `e` is admitted as “greater than one”.
pub const RESTITUTION_ABOVE_ONE_BOUND: f64 = 1e-9;

/// Refuse restitution strictly greater than one (typed; no f64 clamp-as-admit).
#[must_use]
pub fn refuse_restitution_above_one(e: f64) -> Result<(), PhysicsError> {
    if !e.is_finite() {
        return Err(PhysicsError::Domain {
            detail: "hertz: restitution must be finite".into(),
        });
    }
    if e > 1.0 + RESTITUTION_ABOVE_ONE_BOUND {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: restitution e={e} > 1 refused (passive transition)"),
        });
    }
    Ok(())
}

fn contact_force(n: f64, delta: f64, v: f64, chi: f64) -> Result<f64, PhysicsError> {
    if delta <= 0.0 {
        return Ok(0.0);
    }
    let damp = 1.0 + 1.5 * chi * v;
    let f = n * delta.powf(1.5) * damp;
    if !f.is_finite() {
        return Err(PhysicsError::Domain {
            detail: "hertz: non-finite contact force".into(),
        });
    }
    if f < 0.0 {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: compressive contact force f={f} < 0 refused"),
        });
    }
    Ok(f)
}

/// Numerically integrate Hertz / Hunt–Crossley through one contact (semi-implicit Euler).
pub fn integrate_hertz_impact(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    let n = hertz_stiffness_n(params.e_star_pa, params.radius_m)?;
    if !(params.mass_kg > 0.0 && params.v_in_m_s > 0.0 && dt_s > 0.0 && dt_s.is_finite()) {
        return Err(PhysicsError::Domain {
            detail: "hertz: mass, v_in, dt must be finite and > 0".into(),
        });
    }
    if !(params.hunt_crossley_chi_s_per_m.is_finite() && params.hunt_crossley_chi_s_per_m >= 0.0) {
        return Err(PhysicsError::Domain {
            detail: "hertz: Hunt–Crossley χ must be finite and ≥ 0".into(),
        });
    }

    let m = params.mass_kg;
    let chi = params.hunt_crossley_chi_s_per_m;
    let mut delta = 1e-18_f64;
    let mut v = params.v_in_m_s;
    let mut t = 0.0_f64;
    let mut work_damp = 0.0_f64;
    let max_steps = 2_000_000usize;

    for _ in 0..max_steps {
        let f = contact_force(n, delta, v, chi)?;
        let f_el = if delta > 0.0 {
            n * delta.powf(1.5)
        } else {
            0.0
        };
        // Outward restitution (v < 0) can make Hunt–Crossley f < f_el; dissipative work is then zero.
        let f_damp = if f >= f_el { f - f_el } else { 0.0 };
        work_damp += f_damp * v.abs() * dt_s;

        let a = -f / m;
        v += a * dt_s;
        let delta_next = delta + v * dt_s;
        t += dt_s;

        if delta > 0.0 && delta_next <= 0.0 {
            let denom = delta - delta_next;
            if !(denom > 0.0) {
                return Err(PhysicsError::Domain {
                    detail: "hertz: contact exit interpolation denom non-positive".into(),
                });
            }
            let frac = delta / denom;
            if !(frac >= 0.0 && frac <= 1.0) {
                return Err(PhysicsError::Domain {
                    detail: format!("hertz: exit fraction frac={frac} outside [0,1] refused"),
                });
            }
            t -= dt_s * (1.0 - frac);
            break;
        }
        delta = delta_next;
        if t > 10.0 {
            return Err(PhysicsError::Domain {
                detail: "hertz: contact duration diverged".into(),
            });
        }
    }

    // At separation the integrated velocity has reversed sign; outbound speed is -v.
    if v > 0.0 {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: still-inbound v={v} at contact exit refused"),
        });
    }
    let v_out = -v;
    let e = v_out / params.v_in_m_s;
    refuse_restitution_above_one(e)?;

    let kinetic_out = 0.5 * m * v_out * v_out;
    let modal_j: f64 = modal
        .iter()
        .map(|mode| 0.5 * mode.amplitude * mode.amplitude)
        .sum();

    Ok(HertzImpactOutcome {
        contact_duration_s: t,
        v_out_m_s: v_out,
        kinetic_out_j: kinetic_out,
        dissipated_j: work_damp,
        modal_j,
        restitution: e,
        johnson_duration_citation: JOHNSON_1985_DURATION_CITATION,
    })
}

/// Energy split: kinetic_out + dissipated + modal equals kinetic_in within `rel_tol`.
#[must_use]
pub fn energy_split_closes(
    kinetic_in_j: f64,
    outcome: &HertzImpactOutcome,
    rel_tol: f64,
) -> bool {
    let sum = outcome.kinetic_out_j + outcome.dissipated_j + outcome.modal_j;
    if !(kinetic_in_j.is_finite() && kinetic_in_j > 0.0 && sum.is_finite()) {
        return false;
    }
    (sum - kinetic_in_j).abs() <= rel_tol * kinetic_in_j
}

/// Production contact path: integrate impact, refuse e>1, and require the energy split
/// to close within `rel_tol` when Hunt–Crossley damping is active (χ > 0).
///
/// Elastic (χ = 0) paths still require the numeric duration within 2 % of
/// [`johnson_hertz_contact_duration_s`].
#[must_use]
pub fn admit_hertz_sphere_plane_impact(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    let n = hertz_stiffness_n(params.e_star_pa, params.radius_m)?;
    let t_johnson = johnson_hertz_contact_duration_s(params.mass_kg, params.v_in_m_s, n)?;
    let outcome = integrate_hertz_impact(params, modal, dt_s)?;
    if !(outcome.johnson_duration_citation.contains("1985")
        && outcome.johnson_duration_citation.contains("Absent"))
    {
        return Err(PhysicsError::Domain {
            detail: "hertz: Johnson citation pin missing 1985/Absent".into(),
        });
    }
    if params.hunt_crossley_chi_s_per_m == 0.0 {
        let rel = (outcome.contact_duration_s - t_johnson).abs() / t_johnson;
        if rel > 0.02 {
            return Err(PhysicsError::Domain {
                detail: format!(
                    "hertz: duration rel={rel} exceeds 2% of Johnson t={t_johnson}"
                ),
            });
        }
    } else {
        let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
        if !energy_split_closes(kinetic_in, &outcome, energy_rel_tol)
            && (outcome.kinetic_out_j + outcome.dissipated_j) > kinetic_in * (1.0 + energy_rel_tol)
        {
            return Err(PhysicsError::Domain {
                detail: "hertz: Hunt–Crossley energy split does not close".into(),
            });
        }
    }
    Ok(outcome)
}
"#
);

/// git's object id of a blob: SHA-1 (FIPS 180-4) of `blob <len>\0` followed by the bytes, as 40 lowercase hex digits.
/// A pure function of its input; no repository is read.
fn git_blob_id(bytes: &[u8]) -> String {
    let mut msg = format!("blob {}\0", bytes.len()).into_bytes();
    msg.extend_from_slice(bytes);
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    for block in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (hi, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *hi = hi.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// `true` when a `src/physics/mod.rs` text declares the contact module the meter reads (`pub mod hertz_contact;` as a
/// line of its own).
fn declares_hertz_contact(physics_mod_rs: &str) -> bool {
    physics_mod_rs
        .lines()
        .any(|l| l.trim() == "pub mod hertz_contact;")
}

/// `true` when a `hertz_contact.rs` text holds what the meter reads: the untyped integrator and the two outcome fields.
fn holds_the_meters_inputs(hertz_contact_rs: &str) -> bool {
    hertz_contact_rs.contains("pub fn integrate_hertz_impact(")
        && hertz_contact_rs.contains("pub kinetic_out_j: f64,")
        && hertz_contact_rs.contains("pub dissipated_j: f64,")
}

/// The copies are the objects they cite: an edited copy, or an id that names another object, fails here.
#[test]
fn the_cited_physics_sources_are_the_git_objects_they_name() {
    for (copy, id) in [
        (PHYSICS_MOD_AT_83719DF3, PHYSICS_MOD_AT_83719DF3_BLOB),
        (PHYSICS_MOD_AT_E5353EAC, PHYSICS_MOD_AT_E5353EAC_BLOB),
        (HERTZ_CONTACT_AT_E5353EAC, HERTZ_CONTACT_AT_E5353EAC_BLOB),
    ] {
        assert_eq!(
            git_blob_id(copy.as_bytes()),
            id,
            "a cited copy differs from blob {id}"
        );
    }
    // FIPS 180-4 / git controls: the empty blob, and "hello\n" as `git hash-object` prints them
    assert_eq!(git_blob_id(b""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    assert_eq!(
        git_blob_id(b"hello\n"),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}

/// Fail-first side: 83719df3 (the newest first parent before e5353eac) does not declare the contact module, so the
/// meter has nothing to read there; e5353eac declares it and its hertz_contact.rs holds the integrator and both fields
/// (the control that keeps this test from passing on a text that lacks every declaration).
#[test]
fn the_newest_first_parent_before_hertz_contact_holds_neither_the_file_nor_the_module() {
    assert!(
        !declares_hertz_contact(PHYSICS_MOD_AT_83719DF3),
        "83719df3 declares pub mod hertz_contact"
    );
    assert!(
        declares_hertz_contact(PHYSICS_MOD_AT_E5353EAC),
        "e5353eac does not declare pub mod hertz_contact"
    );
    assert!(
        holds_the_meters_inputs(HERTZ_CONTACT_AT_E5353EAC),
        "e5353eac's hertz_contact.rs does not hold the integrator and both outcome fields"
    );
    assert!(
        !holds_the_meters_inputs(PHYSICS_MOD_AT_83719DF3),
        "a text without the integrator reads as holding it"
    );
}

#[test]
fn parse_args_admits_valid_overrides_and_refuses_malformed_flags() {
    let fx = fixture();

    // Empty argv admits fixture defaults without error.
    let defaults = meter::parse_args(&fx, &[]).expect("empty argv admits fixture defaults");
    let _ = defaults;

    // Valid overrides (--dt, --v-in, --mass, --tol) are admitted.
    let valid_argv: Vec<String> = [
        "--dt", "1e-6", "--v-in", "2.5", "--mass", "0.050", "--tol", "1/100",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    assert!(
        meter::parse_args(&fx, &valid_argv).is_ok(),
        "valid flag overrides must be admitted"
    );

    // Missing value for a flag is refused as BadArgument.
    let missing_val = vec!["--dt".to_string()];
    assert!(matches!(
        meter::parse_args(&fx, &missing_val),
        Err(meter::SplitResidualRefusal::BadArgument(_))
    ));

    // Non-rational --tol is refused as BadArgument.
    let bad_tol = vec!["--tol".to_string(), "0.05".to_string()];
    assert!(matches!(
        meter::parse_args(&fx, &bad_tol),
        Err(meter::SplitResidualRefusal::BadArgument(_))
    ));

    // Unknown flag is refused as BadArgument.
    let unknown = vec!["--bogus".to_string(), "1".to_string()];
    assert!(matches!(
        meter::parse_args(&fx, &unknown),
        Err(meter::SplitResidualRefusal::BadArgument(_))
    ));
}
