// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! PB-B10-ENERGY-SPLIT-RESIDUAL-METER: the energy-split residual of the Hunt–Crossley impact as a measured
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
//! Usage: `hertz_energy_split_residual [--dt S] [--v-in V] [--mass M] [--tol N/D]`; the commit it ran at is read
//! from the environment variable `UMST_METER_COMMIT` (stated by the operator who built it); an unset or empty
//! variable is the typed refusal `CommitUnstated` (exit 2, no reading), never a default identity.

use std::process::ExitCode;

use umst_manifold::physics::hertz_contact::integrate_hertz_impact;

/// An exact rational `num/den` with `den > 0`, reduced; every operation is checked, an overflow is a typed refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rat {
    pub num: i128,
    pub den: i128,
}

#[derive(Debug)]
pub enum MeterRefusal {
    /// A value that is not finite where the meter needs an exact rational.
    NonFinite(&'static str),
    /// The exact arithmetic left the 128-bit range: no reading is printed.
    RationalOverflow(&'static str),
    BadArgument(String),
    /// A typed refusal of hertz_contact (its Debug form).
    Hertz(String),
    /// `UMST_METER_COMMIT` is unset or empty: the line names the commit the reading ran at, so there is no default.
    CommitUnstated,
    /// S/K is negative where the rounding scale needs a non-negative sum.
    ScaleNegative,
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

    pub fn new(num: i128, den: i128) -> Option<Rat> {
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
    pub fn le(self, o: Rat) -> Option<bool> {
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

/// `1 - (kinetic_out + dissipated) / kinetic_in` from the two outcome fields that exist at every commit read
/// (kinetic_out_j, dissipated_j); the modal term of a no-mode impact is zero at every commit.
fn residual(kinetic_in_j: f64, ko: f64, dj: f64) -> Result<(Rat, Rat), MeterRefusal> {
    let k = rat(kinetic_in_j, "kinetic_in")?;
    if k.num <= 0 {
        return Err(MeterRefusal::NonFinite("kinetic_in must be positive"));
    }
    let s = ov(
        rat(ko, "kinetic_out")?.add(rat(dj, "contact dissipated")?),
        "sum",
    )?;
    let sk = ov(s.div(k), "S/K")?;
    Ok((ov(Rat::ONE.sub(sk), "1 - S/K")?, sk))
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
                    (Ok(n), Ok(d)) if n > 0 && d > 0 => Rat::new(n, d)
                        .ok_or_else(|| MeterRefusal::BadArgument(format!("--tol {val}")))?,
                    _ => return Err(MeterRefusal::BadArgument(format!("--tol {val}"))),
                }
            }
            _ => return Err(MeterRefusal::BadArgument(flag)),
        }
    }
    Ok(a)
}

fn ov_le(a: Rat, b: Rat) -> Result<bool, MeterRefusal> {
    a.le(b).ok_or(MeterRefusal::RationalOverflow("comparison"))
}

/// `⌊S/K⌋ + 1` computed exactly in i128 from the rational `S/K` (a non-negative sum over a positive energy): the
/// floor is the Euclidean quotient of numerator by denominator, so no float and no clamp is read. A negative `S/K`
/// is `ScaleNegative`, an overflow of the sum is `RationalOverflow`.
pub fn rounding_scale(s_over_k: Rat) -> Result<i128, MeterRefusal> {
    if s_over_k.num < 0 {
        return Err(MeterRefusal::ScaleNegative);
    }
    s_over_k
        .num
        .div_euclid(s_over_k.den)
        .checked_add(1)
        .ok_or(MeterRefusal::RationalOverflow("rounding scale"))
}

/// The two-sided decision on `|r|` for the enclosure `[lo, hi]` against `tol > 0`: `AtMost` iff `-tol <= lo` and
/// `hi <= tol`; `Above` iff the enclosure lies wholly outside `[-tol, tol]`; else `Undecided{[lo, hi]}`.
pub fn decide(lo: Rat, hi: Rat, tol: Rat) -> Result<String, MeterRefusal> {
    let neg_tol = ov(Rat::ZERO.sub(tol), "-tol")?;
    let within = ov_le(neg_tol, lo)? && ov_le(hi, tol)?;
    let outside = !ov_le(lo, tol)? || !ov_le(neg_tol, hi)?;
    Ok(if within {
        "AtMost".to_string()
    } else if outside {
        "Above".to_string()
    } else {
        format!("Undecided{{[{lo},{hi}]}}")
    })
}

fn reading(a: &Args, commit: &str) -> Result<String, MeterRefusal> {
    let (mass, v_in) = (a.mass, a.v_in);
    let run = |dt: f64| -> Result<(f64, f64), MeterRefusal> {
        let params = umst_manifold::physics::hertz_contact::HertzImpactParams {
            mass_kg: mass,
            radius_m: 0.037,
            e_star_pa: 1.0e9,
            v_in_m_s: v_in,
            hunt_crossley_chi_s_per_m: 0.15,
        };
        let o = integrate_hertz_impact(params, &[], dt)
            .map_err(|e| MeterRefusal::Hertz(format!("{e:?}")))?;
        Ok((o.kinetic_out_j, o.dissipated_j))
    };
    let kinetic_in = 0.5 * mass * v_in * v_in;
    let (ko1, dj1) = run(a.dt)?;
    let (ko2, dj2) = run(a.dt / 2.0)?;
    let (r1, s_over_k) = residual(kinetic_in, ko1, dj1)?;
    let (r2, _) = residual(kinetic_in, ko2, dj2)?;
    let scale = rounding_scale(s_over_k)?;
    let rounding = ov(Rat::new(scale, 1i128 << 48), "rounding bound")?;
    let bound = ov(
        ov(r1.sub(r2), "r(dt)-r(dt/2)")?.abs().add(rounding),
        "bound",
    )?;
    let lo = ov(r1.sub(bound), "lo")?;
    let hi = ov(r1.add(bound), "hi")?;
    let tol = a.tol;
    let abs = decide(lo, hi, tol)?;
    Ok(format!(
        "meter=PB-B10-ENERGY-SPLIT-RESIDUAL reading=rigid_untyped commit={commit} dt={:e} inputs=m:{:e},R:3.7e-2,Estar:1e9,v_in:{:e},chi:1.5e-1,no_modes residual={r1} bound={bound} rounding={rounding} lo={lo} hi={hi} residual_f64={:e} lo_f64={:e} hi_f64={:e} tolerance={tol} decision={abs} kinetic_out_j={ko1:e} dissipated_j={dj1:e} kinetic_in={kinetic_in:e}",
        a.dt,
        mass,
        v_in,
        r1.to_f64(),
        lo.to_f64(),
        hi.to_f64(),
    ))
}

fn run() -> Result<(), MeterRefusal> {
    let a = parse_args()?;
    let commit = match std::env::var("UMST_METER_COMMIT") {
        Ok(c) if !c.trim().is_empty() => c,
        _ => return Err(MeterRefusal::CommitUnstated),
    };
    println!("{}", reading(&a, &commit)?);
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
