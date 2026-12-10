// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER (library module; the binary `hertz_energy_split_residual` is its thin edge):
//! the energy-split residual of the Hunt–Crossley impact as a measured
//! quantity at a commit, never a test count.
//!
//! For the third-verification fixture (m 0.045 kg, R 0.037 m, E* 1e9 Pa, v_in 2 m/s, χ 0.15 s/m, a rigid plane,
//! no modes) the binary integrates the impact at the step `dt` and at `dt/2` with [`integrate_hertz_impact`] and
//! prints the residual `1 − (kinetic_out + contact dissipated) / kinetic_in` as an exact rational `p/q` of the f64
//! values it reads (each f64 converted exactly), with the enclosure `[lo, hi]` around it:
//! `bound = |r(dt) − r(dt/2)| + rounding`, the difference covering the integration error and the rounding term
//! (`2⁻⁴⁸·(⌊S/K⌋+1)`, at least 8·2⁻⁵³·S/K, the f64 sum's rounding bound, a power of two) stated beside it.
//! The decision against the tolerance (default 5/100) is two-sided on `|r|`: `AtMost` only when
//! `−tol ≤ lo` and `hi ≤ tol`, `Above` only when the enclosure lies wholly outside `[−tol, tol]`, else
//! `Undecided{[lo, hi]}`.
//!
//! The binary reads only `integrate_hertz_impact`, `HertzImpactOutcome::kinetic_out_j` and
//! `HertzImpactOutcome::dissipated_j`, which exist at umst-manifold dcfb5b21 (cb5855a0's first parent, before the
//! rework) and at cb5855a0, d4b78bea and a5ba13e1 (after), so one instrument reads both sides. A no-mode impact
//! has no modal term at any of them. A refusal of hertz_contact (a non-finite input) is printed as its typed refusal
//! and the exit status is 2, never a residual.
//!
//! This module is pure but for `read_fixture`, the one file read; the binary reads the argument vector and the
//! environment variable and prints the line. The fixture's parameters (m, R, E*, v_in, χ, dt) are one data file, `data/meters/hertz_energy_split_residual_fixture.tsv`
//! beside this crate, read at runtime: each value is an exact decimal string parsed to a `Rational`, converted to f64
//! only at the integrator call, and an unreadable file, a missing field or an unparsed value is a typed refusal
//! (`FixtureUnreadable`, `FixtureFieldMissing`, `FixtureValueUnparsed`; exit 2). The test reads the same file.
//!
//! Usage: `hertz_energy_split_residual [--dt S] [--v-in V] [--mass M] [--tol N/D]`; the commit it ran at is read
//! from the environment variable `UMST_METER_COMMIT` (stated by the operator who built it); an unset or empty
//! variable is the typed refusal `CommitUnstated` (exit 2, no reading), never a default identity.
//!
//! The exact arithmetic is `umst_math::exact::Rational` (the one exact rational of the ecosystem, i128 in lowest
//! terms, every operation a typed `RatRefusal`) and the reading is an `umst_math::exact::Enclosure`; this file holds
//! no rational type of its own. Its only exact-arithmetic code is the dyadic conversion of an f64, built on
//! `Rational::new` from the mantissa and the exponent.

use super::hertz_contact::{integrate_hertz_impact, HertzImpactParams};
use umst_math::exact::{Enclosure, EnclosureRefusal, RatRefusal, Rational};

#[derive(Debug)]
pub enum SplitResidualRefusal {
    /// A value that is not finite where the meter needs an exact rational.
    NonFinite(&'static str),
    /// The exact arithmetic refused (the value it was computing, and `umst-math`'s typed reason): no reading is printed.
    Exact(&'static str, RatRefusal),
    /// The enclosure refused (its Debug form): no reading is printed.
    Enclosure(EnclosureRefusal),
    BadArgument(String),
    /// A typed refusal of hertz_contact (its Debug form).
    Hertz(String),
    /// `UMST_METER_COMMIT` is unset or empty: the line names the commit the reading ran at, so there is no default.
    CommitUnstated,
    /// The fixture file does not read (the path and the reason).
    FixtureUnreadable(String),
    /// The fixture file has no row of this name.
    FixtureFieldMissing(&'static str),
    /// The fixture row of this name holds no exact decimal.
    FixtureValueUnparsed(&'static str),
    /// S/K is negative where the rounding scale needs a non-negative sum.
    ScaleNegative,
}

/// The typed reason of an exact operation, named by the value it was computing.
fn ex(r: Result<Rational, RatRefusal>, what: &'static str) -> Result<Rational, SplitResidualRefusal> {
    r.map_err(|e| SplitResidualRefusal::Exact(what, e))
}

/// The exact value of a finite f64 as a rational: `mantissa · 2^exponent` through `Rational::new`. A non-finite
/// value is `NonFinite`; one that needs more than 126 bits (an exponent above 70 or below -120) is `Exact(.., Overflow)`.
pub fn f64_exact(x: f64, what: &'static str) -> Result<Rational, SplitResidualRefusal> {
    if !x.is_finite() {
        return Err(SplitResidualRefusal::NonFinite(what));
    }
    let bits = x.to_bits();
    if bits << 1 == 0 {
        return Ok(Rational::ZERO);
    }
    let sign: i128 = if bits >> 63 == 1 { -1 } else { 1 };
    let exp_field = ((bits >> 52) & 0x7ff) as i32;
    let frac = i128::from(bits & ((1u64 << 52) - 1));
    let (mant, exp) = if exp_field == 0 {
        (frac, -1074)
    } else {
        (frac | (1i128 << 52), exp_field - 1075)
    };
    let tz = mant.trailing_zeros() as i32;
    let (mant, exp) = (mant >> tz, exp + tz);
    if exp >= 0 {
        if exp > 70 {
            return Err(SplitResidualRefusal::Exact(what, RatRefusal::Overflow));
        }
        ex(Rational::new(sign * (mant << exp), 1), what)
    } else if -exp > 120 {
        Err(SplitResidualRefusal::Exact(what, RatRefusal::Overflow))
    } else {
        ex(Rational::new(sign * mant, 1i128 << (-exp)), what)
    }
}

/// The fixture's path: beside this crate, read at runtime.
pub const FIXTURE_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/data/meters/hertz_energy_split_residual_fixture.tsv"
);

/// The fixture's parameters as exact rationals.
#[derive(Clone, Copy, Debug)]
pub struct SplitResidualFixture {
    pub mass_kg: Rational,
    pub radius_m: Rational,
    pub e_star_pa: Rational,
    pub v_in_m_s: Rational,
    pub chi_s_per_m: Rational,
    pub dt_s: Rational,
}

/// An exact decimal string (`[-]digits[.digits]`, no exponent) as a rational: `None` for anything else or a value
/// beyond i128.
fn parse_decimal(s: &str) -> Option<Rational> {
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if int.is_empty() || !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = format!("{int}{frac}");
    let num: i128 = digits.parse().ok()?;
    let den = 10i128.checked_pow(u32::try_from(frac.len()).ok()?)?;
    Rational::new(if neg { num.checked_neg()? } else { num }, den).ok()
}

/// The rows of a fixture text: `#` lines and the header are skipped, the value of `name` is its second column.
fn fixture_value(text: &str, name: &'static str) -> Result<Rational, SplitResidualRefusal> {
    let row = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find(|l| l.split('\t').next() == Some(name))
        .ok_or(SplitResidualRefusal::FixtureFieldMissing(name))?;
    row.split('\t')
        .nth(1)
        .and_then(parse_decimal)
        .ok_or(SplitResidualRefusal::FixtureValueUnparsed(name))
}

/// The fixture of a text (the file's content).
pub fn parse_fixture(text: &str) -> Result<SplitResidualFixture, SplitResidualRefusal> {
    Ok(SplitResidualFixture {
        mass_kg: fixture_value(text, "mass_kg")?,
        radius_m: fixture_value(text, "radius_m")?,
        e_star_pa: fixture_value(text, "e_star_pa")?,
        v_in_m_s: fixture_value(text, "v_in_m_s")?,
        chi_s_per_m: fixture_value(text, "hunt_crossley_chi_s_per_m")?,
        dt_s: fixture_value(text, "dt_s")?,
    })
}

/// The fixture read from `path`.
pub fn read_fixture(path: &str) -> Result<SplitResidualFixture, SplitResidualRefusal> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| SplitResidualRefusal::FixtureUnreadable(format!("{path}: {e}")))?;
    parse_fixture(&text)
}

/// A rational as an f64, only where it is exactly `n/d` with both below 2^53, so the one division is the correctly
/// rounded value of the rational (the nearest f64, the value the decimal literal of the same digits would have been);
/// anything wider is `Exact(.., Overflow)`.
pub fn f64_edge(r: Rational, what: &'static str) -> Result<f64, SplitResidualRefusal> {
    let bound = 1i128 << 53;
    if r.num().unsigned_abs() > bound.unsigned_abs() || r.den() > bound {
        return Err(SplitResidualRefusal::Exact(what, RatRefusal::Overflow));
    }
    Ok(r.num() as f64 / r.den() as f64)
}

/// `p/q` always, even for an integer (`Rational`'s own Display prints an integer without its denominator).
fn pq(r: Rational) -> String {
    format!("{}/{}", r.num(), r.den())
}

/// The nearest f64 to `r`, for the human-readable `_f64` fields only; no decision reads it.
fn to_f64(r: Rational) -> f64 {
    r.num() as f64 / r.den() as f64
}

/// `1 - (kinetic_out + dissipated) / kinetic_in` from the two outcome fields that exist at every commit read
/// (kinetic_out_j, dissipated_j); the modal term of a no-mode impact is zero at every commit. Returns the residual
/// and `S/K`.
fn residual(kinetic_in_j: f64, ko: f64, dj: f64) -> Result<(Rational, Rational), SplitResidualRefusal> {
    let k = f64_exact(kinetic_in_j, "kinetic_in")?;
    if !k.is_positive() {
        return Err(SplitResidualRefusal::NonFinite("kinetic_in must be positive"));
    }
    let s = ex(
        f64_exact(ko, "kinetic_out")?.checked_add(f64_exact(dj, "contact dissipated")?),
        "sum",
    )?;
    let sk = ex(s.checked_div(k), "S/K")?;
    Ok((ex(Rational::ONE.checked_sub(sk), "1 - S/K")?, sk))
}

#[derive(Clone, Copy, Debug)]
struct ModalStepCli {
    modal_mass_kg: f64,
    omega_rad_s: f64,
    eta: f64,
    shape_at_contact: f64,
    temp_k: f64,
    power_ceiling_w: f64,
}

pub struct SplitResidualArgs {
    dt: f64,
    v_in: f64,
    mass: f64,
    radius: f64,
    e_star: f64,
    chi: f64,
    /// One half as an f64 (exactly representable): the kinetic energy and the half step.
    half: f64,
    tol: Rational,
    /// The tolerance as the operator wrote it (`5/100` by default), printed as given.
    tol_text: String,
    /// Optional coupled modal dissipative-step parameters (`--modal-step m,omega,eta,shape,T_K,P_W`).
    modal_step: Option<ModalStepCli>,
}

pub fn parse_args(fx: &SplitResidualFixture, argv: &[String]) -> Result<SplitResidualArgs, SplitResidualRefusal> {
    let mut a = SplitResidualArgs {
        dt: f64_edge(fx.dt_s, "fixture dt")?,
        v_in: f64_edge(fx.v_in_m_s, "fixture v_in")?,
        mass: f64_edge(fx.mass_kg, "fixture mass")?,
        radius: f64_edge(fx.radius_m, "fixture radius")?,
        e_star: f64_edge(fx.e_star_pa, "fixture E*")?,
        chi: f64_edge(fx.chi_s_per_m, "fixture chi")?,
        half: f64_edge(ex(Rational::new(1, 2), "one half")?, "one half")?,
        tol: ex(Rational::new(5, 100), "default tolerance")?,
        tol_text: "5/100".to_string(),
        modal_step: None,
    };
    let mut it = argv.iter().cloned();
    while let Some(flag) = it.next() {
        let val = it
            .next()
            .ok_or_else(|| SplitResidualRefusal::BadArgument(format!("{flag} needs a value")))?;
        let f = |s: &str| {
            s.parse::<f64>()
                .map_err(|_| SplitResidualRefusal::BadArgument(format!("{flag} {s}")))
        };
        match flag.as_str() {
            "--dt" => a.dt = f(&val)?,
            "--v-in" => a.v_in = f(&val)?,
            "--mass" => a.mass = f(&val)?,
            "--tol" => {
                let (n, d) = val
                    .split_once('/')
                    .ok_or_else(|| SplitResidualRefusal::BadArgument(format!("--tol {val}")))?;
                let (n, d) = (n.parse::<i128>(), d.parse::<i128>());
                a.tol = match (n, d) {
                    (Ok(n), Ok(d)) if n > 0 && d > 0 => Rational::new(n, d)
                        .map_err(|_| SplitResidualRefusal::BadArgument(format!("--tol {val}")))?,
                    _ => return Err(SplitResidualRefusal::BadArgument(format!("--tol {val}"))),
                };
                a.tol_text = val;
            }
            "--modal-step" => {
                let parts: Vec<&str> = val.split(',').collect();
                if parts.len() != 6 {
                    return Err(SplitResidualRefusal::BadArgument(format!(
                        "--modal-step expects 6 comma-separated SI values (m_kg,omega_rad_s,eta,shape,temp_k,power_w), got {val}"
                    )));
                }
                let modal_mass_kg = f(parts[0])?;
                let omega_rad_s = f(parts[1])?;
                let eta = f(parts[2])?;
                let shape_at_contact = f(parts[3])?;
                let temp_k = f(parts[4])?;
                let power_ceiling_w = f(parts[5])?;
                if !(modal_mass_kg > 0.0
                    && omega_rad_s > 0.0
                    && eta >= 0.0
                    && shape_at_contact.is_finite()
                    && temp_k > 0.0
                    && power_ceiling_w > 0.0)
                {
                    return Err(SplitResidualRefusal::BadArgument(format!(
                        "--modal-step values out of physical domain: {val}"
                    )));
                }
                a.modal_step = Some(ModalStepCli {
                    modal_mass_kg,
                    omega_rad_s,
                    eta,
                    shape_at_contact,
                    temp_k,
                    power_ceiling_w,
                });
            }
            _ => return Err(SplitResidualRefusal::BadArgument(flag)),
        }
    }
    Ok(a)
}

/// `⌊S/K⌋ + 1` computed exactly in i128 from the rational `S/K` (a non-negative sum over a positive energy): the
/// floor is the Euclidean quotient of numerator by denominator, so no float and no clamp is read. A negative `S/K`
/// is `ScaleNegative`, an overflow of the sum is `Exact(.., Overflow)`.
pub fn rounding_scale(s_over_k: Rational) -> Result<i128, SplitResidualRefusal> {
    if s_over_k.is_negative() {
        return Err(SplitResidualRefusal::ScaleNegative);
    }
    s_over_k
        .num()
        .div_euclid(s_over_k.den())
        .checked_add(1)
        .ok_or(SplitResidualRefusal::Exact("rounding scale", RatRefusal::Overflow))
}

/// The two-sided decision on `|r|` for the enclosure against `tol > 0`: `AtMost` iff `-tol <= lo` and `hi <= tol`;
/// `Above` iff the enclosure lies wholly outside `[-tol, tol]`; else `Undecided{[lo, hi]}`. `Rational`'s order is
/// exact and never overflows.
pub fn decide(e: &Enclosure, tol: Rational) -> Result<String, SplitResidualRefusal> {
    let neg_tol = ex(tol.checked_neg(), "-tol")?;
    let (lo, hi) = (e.lo(), e.hi());
    Ok(if neg_tol <= lo && hi <= tol {
        "AtMost".to_string()
    } else if lo > tol || neg_tol > hi {
        "Above".to_string()
    } else {
        format!("Undecided{{[{},{}]}}", pq(lo), pq(hi))
    })
}

pub fn reading(a: &SplitResidualArgs, commit: &str) -> Result<String, SplitResidualRefusal> {
    if let Some(cfg) = a.modal_step {
        return modal_dissipative_step_reading(a, cfg, commit);
    }
    let (mass, v_in) = (a.mass, a.v_in);
    let run = |dt: f64| -> Result<(f64, f64), SplitResidualRefusal> {
        let params = HertzImpactParams {
            mass_kg: mass,
            radius_m: a.radius,
            e_star_pa: a.e_star,
            v_in_m_s: v_in,
            hunt_crossley_chi_s_per_m: a.chi,
        };
        let o = integrate_hertz_impact(params, &[], dt)
            .map_err(|e| SplitResidualRefusal::Hertz(format!("{e:?}")))?;
        Ok((o.kinetic_out_j, o.dissipated_j))
    };
    let kinetic_in = a.half * mass * v_in * v_in;
    let (ko1, dj1) = run(a.dt)?;
    let (ko2, dj2) = run(a.dt * a.half)?;
    let (r1, s_over_k) = residual(kinetic_in, ko1, dj1)?;
    let (r2, _) = residual(kinetic_in, ko2, dj2)?;
    let scale = rounding_scale(s_over_k)?;
    let rounding = ex(Rational::new(scale, 1i128 << 48), "rounding bound")?;
    let diff = ex(r1.checked_sub(r2), "r(dt)-r(dt/2)")?;
    let diff = if diff.is_negative() {
        ex(diff.checked_neg(), "|r(dt)-r(dt/2)|")?
    } else {
        diff
    };
    let bound = ex(diff.checked_add(rounding), "bound")?;
    let lo = ex(r1.checked_sub(bound), "lo")?;
    let hi = ex(r1.checked_add(bound), "hi")?;
    let enclosure = Enclosure::new(lo, hi).map_err(SplitResidualRefusal::Enclosure)?;
    let decision = decide(&enclosure, a.tol)?;
    Ok(format!(
        "meter=PB-B10-ENERGY-SPLIT-RESIDUAL reading=rigid_untyped commit={commit} dt={:e} inputs=m:{:e},R:{:e},Estar:{:e},v_in:{:e},chi:{:e},no_modes residual={} bound={} rounding={} lo={} hi={} residual_f64={:e} lo_f64={:e} hi_f64={:e} tolerance={} decision={decision} kinetic_out_j={ko1:e} dissipated_j={dj1:e} kinetic_in={kinetic_in:e}",
        a.dt,
        mass,
        a.radius,
        a.e_star,
        v_in,
        a.chi,
        pq(r1),
        pq(bound),
        pq(rounding),
        pq(enclosure.lo()),
        pq(enclosure.hi()),
        to_f64(r1),
        to_f64(enclosure.lo()),
        to_f64(enclosure.hi()),
        a.tol_text,
    ))
}

use crate::physics::hertz_contact::{
    integrate_hertz_modal_impact_on_dissipative_step, ContactMode,
};
use crate::physics::modal_loss::modal_dissipation_power_on_dissipative_step;
use crate::solve::dissipation_step::StepBalance;
use umst_gate::core_gate::{core_gate, CoreGateOutcome, ScalarConstitutiveResponse};
use umst_math::solve_combinator::{BoundedPackageMeter, EnergyBudget};

fn modal_dissipative_step_reading(
    a: &SplitResidualArgs,
    cfg: ModalStepCli,
    commit: &str,
) -> Result<String, SplitResidualRefusal> {
    let kinetic_in = a.half * a.mass * a.v_in * a.v_in;
    if !(kinetic_in.is_finite() && kinetic_in > 0.0) {
        return Err(SplitResidualRefusal::NonFinite("kinetic_in"));
    }
    let tol_f64 = to_f64(a.tol);
    let params = HertzImpactParams {
        mass_kg: a.mass,
        radius_m: a.radius,
        e_star_pa: a.e_star,
        v_in_m_s: a.v_in,
        hunt_crossley_chi_s_per_m: 0.0,
    };
    let mode = ContactMode {
        modal_mass_kg: cfg.modal_mass_kg,
        omega_rad_s: cfg.omega_rad_s,
        eta: cfg.eta,
        shape_at_contact: cfg.shape_at_contact,
    };
    let budget = EnergyBudget::from_joules_at(kinetic_in + 1.0, cfg.temp_k)
        .map_err(|e| SplitResidualRefusal::Hertz(format!("{e:?}")))?;
    let meter = BoundedPackageMeter::from_operator_ceiling_watts(cfg.power_ceiling_w)
        .map_err(|e| SplitResidualRefusal::Hertz(format!("{e:?}")))?;
    let (outcome, balances, impact_gate) = integrate_hertz_modal_impact_on_dissipative_step(
        params,
        &[mode],
        a.dt,
        tol_f64,
        budget,
        &meter,
    )
    .map_err(|e| SplitResidualRefusal::Hertz(format!("{e:?}")))?;
    if !impact_gate.is_accepted() {
        return Err(SplitResidualRefusal::Hertz(format!(
            "core_gate rejected impact step: {impact_gate:?}"
        )));
    }
    let (slack, slack_gate) =
        gate_slack_residual_from_step(&balances, kinetic_in, tol_f64, budget)?;
    if !slack_gate.is_accepted() {
        return Err(SplitResidualRefusal::Hertz(format!(
            "core_gate rejected slack residual: {slack_gate:?}"
        )));
    }
    let (modal_power_w, _modal_balance, modal_gate) = modal_dissipation_power_on_dissipative_step(
        cfg.eta,
        cfg.omega_rad_s,
        kinetic_in,
        a.dt,
        tol_f64,
        budget,
    )
    .map_err(|e| SplitResidualRefusal::Hertz(format!("{e:?}")))?;
    if !modal_gate.is_accepted() {
        return Err(SplitResidualRefusal::Hertz(format!(
            "core_gate rejected modal dissipation step: {modal_gate:?}"
        )));
    }
    Ok(format!(
        "meter=PB-B10-ENERGY-SPLIT-RESIDUAL reading=modal_dissipative_step commit={commit} dt={:e} restitution={:e} slack_residual={slack:e} modal_power_w={modal_power_w:e} steps={} tolerance={} gate=Admitted",
        a.dt,
        outcome.restitution,
        balances.len(),
        a.tol_text,
    ))
}

/// Compute the cumulative energy split residual as the slack read by [`core_gate`] across explicit
/// [`DissipativeStep`] balances under an [`EnergyBudget`].
///
/// # Errors
/// [`SplitResidualRefusal::NonFinite`] when `kinetic_in_j <= 0` or any term is non-finite.
pub fn gate_slack_residual_from_step(
    balances: &[StepBalance],
    kinetic_in_j: f64,
    tolerance: f64,
    budget: EnergyBudget,
) -> Result<(f64, CoreGateOutcome), SplitResidualRefusal> {
    if !(kinetic_in_j.is_finite() && kinetic_in_j > 0.0) {
        return Err(SplitResidualRefusal::NonFinite("kinetic_in_j"));
    }
    let total_slack_j: f64 = balances
        .iter()
        .map(|b| b.work_in() + b.information() - b.delta_psi() - b.dissipated())
        .sum();
    if !total_slack_j.is_finite() || total_slack_j.abs() > budget.remaining_joules().into_inner() {
        return Err(SplitResidualRefusal::NonFinite("total_slack_j"));
    }
    let residual = total_slack_j / kinetic_in_j;
    let outcome = core_gate(
        &ScalarConstitutiveResponse {
            dissipation: total_slack_j,
            power_input: 0.0,
        },
        true,
        tolerance,
    );
    if !outcome.is_accepted() || residual.abs() > tolerance {
        return Err(SplitResidualRefusal::NonFinite("gate_rejected_residual"));
    }
    Ok((residual, outcome))
}
