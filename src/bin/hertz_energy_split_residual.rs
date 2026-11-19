// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER: the energy-split residual of the Hunt–Crossley impact as a measured
//! quantity at a commit, never a test count.
//!
//! For the third-verification fixture (m 0.045 kg, R 0.037 m, E* 1e9 Pa, v_in 2 m/s, χ 0.15 s/m, modal amplitude
//! 0.05) the binary integrates the impact at the step `dt` and at `dt/2` and prints the residual
//! `1 − (kinetic_out + contact dissipated + modal stored + modal dissipated) / kinetic_in` as an exact rational
//! `p/q` of the f64 values it reads (each f64 converted exactly) with the enclosure `[lo, hi]` around it:
//! `bound = |r(dt) − r(dt/2)| + rounding`, the difference covering the integration error and the rounding term the
//! f64 sum (`8·2⁻⁵³·(⌊S/K⌋+1)·2` ≥ 8u·S/K, a power of two, stated beside it). The decision against the tolerance
//! (default 5/100) is `AtMost` only when `hi ≤ tol`, `Above` only when `lo > tol`, else `Undecided{[lo, hi]}`.
//!
//! The binary calls ONLY [`integrate_hertz_impact_typed`] and [`integrate_hertz_modal_impact_typed`], which exist at
//! umst-manifold c8f21166 and at a5ba13e1 and at no earlier first parent of PB-B10-CONTACT-REWORK's cited commits,
//! so one instrument reads both sides of the rework. A refusal of hertz_contact (a negative term, a non-finite
//! input) is printed as its typed refusal and the exit status is 2, never a residual.
//!
//! Fixture assumption (the cell names "modal amplitude 0.05"): the sound mode `{amplitude 0.05, ω 800 rad/s,
//! η 0.02}` of the damped-ball test, driven as the contact mode `{M 0.05 kg, ω 800, η 0.02, φ 1}` of the coupled
//! reading; the rigid-plane reading (no modal degree of freedom) is printed on a second line.
//!
//! Usage: `hertz_energy_split_residual [--dt S] [--v-in V] [--mass M] [--tol N/D]`; the commit it ran at is read
//! from the environment variable `UMST_METER_COMMIT` (stated by the operator who built it).

use std::process::ExitCode;

use umst_manifold::physics::hertz_contact::{
    integrate_hertz_impact_typed, integrate_hertz_modal_impact_typed, ContactMode,
    HertzImpactOutcome, HertzImpactParams, ModalEnergy,
};
use umst_manifold::physics::modal_loss::ImpactSoundMode;

/// An exact rational `num/den` with `den > 0`, reduced; every operation is checked, an overflow is a typed refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rat {
    num: i128,
    den: i128,
}

#[derive(Debug)]
enum MeterRefusal {
    /// A value that is not finite where the meter needs an exact rational.
    NonFinite(&'static str),
    /// The exact arithmetic left the 128-bit range: no reading is printed.
    RationalOverflow(&'static str),
    BadArgument(String),
    /// A typed refusal of hertz_contact (its Debug form).
    Hertz(String),
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Rat {
    const ZERO: Rat = Rat { num: 0, den: 1 };
    const ONE: Rat = Rat { num: 1, den: 1 };

    fn new(num: i128, den: i128) -> Option<Rat> {
        if den == 0 {
            return None;
        }
        let g = gcd(num, den).max(1);
        let (num, den) = (num / g, den / g);
        Some(if den < 0 {
            Rat {
                num: num.checked_neg()?,
                den: den.checked_neg()?,
            }
        } else {
            Rat { num, den }
        })
    }

    /// The exact value of a finite f64 as a rational, `None` when it needs more than 126 bits.
    fn from_f64(x: f64) -> Option<Rat> {
        if !x.is_finite() {
            return None;
        }
        if x == 0.0 {
            return Some(Rat::ZERO);
        }
        let bits = x.to_bits();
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
                return None;
            }
            Rat::new(sign * (mant << exp), 1)
        } else if -exp > 120 {
            None
        } else {
            Rat::new(sign * mant, 1i128 << (-exp))
        }
    }

    fn add(self, o: Rat) -> Option<Rat> {
        let g = gcd(self.den, o.den).max(1);
        let l = (self.den / g).checked_mul(o.den)?;
        let a = self.num.checked_mul(l / self.den)?;
        let b = o.num.checked_mul(l / o.den)?;
        Rat::new(a.checked_add(b)?, l)
    }

    fn neg(self) -> Rat {
        Rat {
            num: -self.num,
            den: self.den,
        }
    }

    fn sub(self, o: Rat) -> Option<Rat> {
        self.add(o.neg())
    }

    fn mul(self, o: Rat) -> Option<Rat> {
        let g1 = gcd(self.num, o.den).max(1);
        let g2 = gcd(o.num, self.den).max(1);
        Rat::new(
            (self.num / g1).checked_mul(o.num / g2)?,
            (self.den / g2).checked_mul(o.den / g1)?,
        )
    }

    fn div(self, o: Rat) -> Option<Rat> {
        if o.num == 0 {
            return None;
        }
        self.mul(Rat::new(o.den, o.num)?)
    }

    fn abs(self) -> Rat {
        Rat {
            num: self.num.abs(),
            den: self.den,
        }
    }

    /// `self <= o` by the continued-fraction comparison of the two fractions: no product of the two denominators is
    /// formed, so no operand pair leaves the 128-bit range.
    fn le(self, o: Rat) -> Option<bool> {
        let (mut a, mut b, mut c, mut d) = (self.num, self.den, o.num, o.den);
        let ord = loop {
            let (qa, qc) = (a.div_euclid(b), c.div_euclid(d));
            if qa != qc {
                break qa.cmp(&qc);
            }
            let (ra, rc) = (a.rem_euclid(b), c.rem_euclid(d));
            if ra == 0 && rc == 0 {
                break core::cmp::Ordering::Equal;
            }
            if ra == 0 {
                break core::cmp::Ordering::Less;
            }
            if rc == 0 {
                break core::cmp::Ordering::Greater;
            }
            // ra/b <=> rc/d is the same order as d/rc <=> b/ra (both sides inverted, both sides positive)
            (a, b, c, d) = (d, rc, b, ra);
        };
        Some(ord != core::cmp::Ordering::Greater)
    }

    fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

impl core::fmt::Display for Rat {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

fn rat(x: f64, what: &'static str) -> Result<Rat, MeterRefusal> {
    if !x.is_finite() {
        return Err(MeterRefusal::NonFinite(what));
    }
    Rat::from_f64(x).ok_or(MeterRefusal::RationalOverflow(what))
}

fn ov(r: Option<Rat>, what: &'static str) -> Result<Rat, MeterRefusal> {
    r.ok_or(MeterRefusal::RationalOverflow(what))
}

/// `1 − (kinetic_out + dissipated + modal stored + modal dissipated) / kinetic_in`, exact over the f64 values read,
/// with the sum `S` it used (for the rounding bound).
fn residual(kinetic_in_j: f64, o: &HertzImpactOutcome) -> Result<(Rat, Rat), MeterRefusal> {
    let k = rat(kinetic_in_j, "kinetic_in")?;
    if k.num <= 0 {
        return Err(MeterRefusal::NonFinite("kinetic_in must be positive"));
    }
    let mut s = ov(
        rat(o.kinetic_out_j, "kinetic_out")?.add(rat(o.dissipated_j, "contact dissipated")?),
        "sum",
    )?;
    if let ModalEnergy::Coupled {
        stored_j,
        dissipated_j,
        ..
    } = o.modal
    {
        s = ov(s.add(rat(stored_j, "modal stored")?), "sum")?;
        s = ov(s.add(rat(dissipated_j, "modal dissipated")?), "sum")?;
    }
    let r = ov(Rat::ONE.sub(ov(s.div(k), "S/K")?), "1 - S/K")?;
    Ok((r, ov(s.div(k), "S/K")?))
}

fn hertz<T>(r: Result<T, impl core::fmt::Debug>) -> Result<T, MeterRefusal> {
    r.map_err(|e| MeterRefusal::Hertz(format!("{e:?}")))
}

struct Args {
    dt: f64,
    v_in: f64,
    mass: f64,
    tol: Rat,
}

fn parse_args() -> Result<Args, MeterRefusal> {
    let mut a = Args {
        dt: 5e-8,
        v_in: 2.0,
        mass: 0.045,
        tol: Rat { num: 5, den: 100 },
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let val = it
            .next()
            .ok_or_else(|| MeterRefusal::BadArgument(format!("{flag} needs a value")))?;
        let f = |s: &str| {
            s.parse::<f64>()
                .map_err(|_| MeterRefusal::BadArgument(format!("{flag} {s}")))
        };
        match flag.as_str() {
            "--dt" => a.dt = f(&val)?,
            "--v-in" => a.v_in = f(&val)?,
            "--mass" => a.mass = f(&val)?,
            "--tol" => {
                let (n, d) = val
                    .split_once('/')
                    .ok_or_else(|| MeterRefusal::BadArgument(format!("--tol {val}")))?;
                let (n, d) = (n.parse::<i128>(), d.parse::<i128>());
                a.tol = match (n, d) {
                    (Ok(n), Ok(d)) if d > 0 => Rat::new(n, d)
                        .ok_or_else(|| MeterRefusal::BadArgument(format!("--tol {val}")))?,
                    _ => return Err(MeterRefusal::BadArgument(format!("--tol {val}"))),
                }
            }
            _ => return Err(MeterRefusal::BadArgument(flag)),
        }
    }
    Ok(a)
}

/// One reading: the residual at `dt` and at `dt/2`, the enclosure and the decision against `tol`.
fn reading(
    label: &str,
    a: &Args,
    run: &dyn Fn(f64) -> Result<HertzImpactOutcome, MeterRefusal>,
    params: HertzImpactParams,
    commit: &str,
) -> Result<String, MeterRefusal> {
    let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
    let (r1, s_over_k) = residual(kinetic_in, &run(a.dt)?)?;
    let (r2, _) = residual(kinetic_in, &run(a.dt / 2.0)?)?;
    // rounding of the f64 sum: 8·2^-53·(S/K) ≤ 2^-48·(⌊S/K⌋+1) with a 4x margin for the f64 floor
    let scale = i128::from((s_over_k.to_f64().floor() as i64).max(0) + 1);
    let rounding = ov(Rat::new(scale, 1i128 << 48), "rounding bound")?;
    let bound = ov(
        ov(r1.sub(r2), "r(dt)-r(dt/2)")?.abs().add(rounding),
        "bound",
    )?;
    let lo = ov(r1.sub(bound), "lo")?;
    let hi = ov(r1.add(bound), "hi")?;
    let decision = if ov_le(hi, a.tol)? {
        "AtMost".to_string()
    } else if !ov_le(lo, a.tol)? {
        "Above".to_string()
    } else {
        format!("Undecided{{[{lo},{hi}]}}")
    };
    Ok(format!(
        "meter=PB-B10-ENERGY-SPLIT-RESIDUAL reading={label} commit={commit} dt={:e} inputs=m:{:e},R:{:e},Estar:{:e},v_in:{:e},chi:{:e},sound_mode:amp0.05/w800/eta0.02,contact_mode:M0.05/w800/eta0.02/phi1 residual={r1} bound={bound} rounding={rounding} lo={lo} hi={hi} residual_f64={:e} lo_f64={:e} hi_f64={:e} tolerance={} decision={decision}",
        a.dt,
        params.mass_kg,
        params.radius_m,
        params.e_star_pa,
        params.v_in_m_s,
        params.hunt_crossley_chi_s_per_m,
        r1.to_f64(),
        lo.to_f64(),
        hi.to_f64(),
        a.tol,
    ))
}

fn ov_le(a: Rat, b: Rat) -> Result<bool, MeterRefusal> {
    a.le(b).ok_or(MeterRefusal::RationalOverflow("comparison"))
}

fn run() -> Result<(), MeterRefusal> {
    let a = parse_args()?;
    let commit = std::env::var("UMST_METER_COMMIT").unwrap_or_else(|_| "unstated".to_string());
    let params = HertzImpactParams {
        mass_kg: a.mass,
        radius_m: 0.037,
        e_star_pa: 1.0e9,
        v_in_m_s: a.v_in,
        hunt_crossley_chi_s_per_m: 0.15,
    };
    let sound = [ImpactSoundMode {
        amplitude: 0.05,
        omega_rad_s: 800.0,
        eta: 0.02,
    }];
    let modes = [ContactMode {
        modal_mass_kg: 0.05,
        omega_rad_s: 800.0,
        eta: 0.02,
        shape_at_contact: 1.0,
    }];
    let coupled = |dt: f64| hertz(integrate_hertz_modal_impact_typed(params, &modes, dt));
    let rigid = |dt: f64| hertz(integrate_hertz_impact_typed(params, &sound, dt));
    println!("{}", reading("coupled", &a, &coupled, params, &commit)?);
    println!("{}", reading("rigid_plane", &a, &rigid, params, &commit)?);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(refusal) => {
            println!("meter=PB-B10-ENERGY-SPLIT-RESIDUAL refusal={refusal:?} exit=2");
            ExitCode::from(2)
        }
    }
}
