// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Landauer cost scaling for diagonal erasure / extraction (session accounting).
//!
//! One price function [`landauer_price`] prices erasure through `k_B` (umst-constants) and `ln 2`
//! (umst-math [`stats::ln2_enclosure`]). Epistemic and measurement costs multiply that bit price by
//! epistemic MI in bits.

use ordered_float::NotNan;

use core::cmp::Ordering;

use crate::local_gravity::interval::IntervalRefusal;
use crate::stats::interval::{ln2_enclosure, rat, round_outward, StatsRefusal};
use crate::stats::{ExactRat, RatInterval};

/// Boltzmann constant (J / K), SI 2019 exact row in umst-constants.
/// DOI: 10.5281/zenodo.19159660
pub const K_B: f64 = umst_constants::BOLTZMANN;

/// umst-constants row id for `k_B`.
pub const BOLTZMANN_ROW: &str = "boltzmann";

/// Policy ambient interval `29315/100` .. `30315/100` K (constants registry; not a defaulted 300 K point).
/// Lower policy ambient bound `(numerator, denominator)` in kelvin.
pub const POLICY_TEMPERATURE_LO_K: (i128, i128) = (29315, 100);
/// Upper policy ambient bound `(numerator, denominator)` in kelvin.
pub const POLICY_TEMPERATURE_HI_K: (i128, i128) = (30315, 100);

/// Policy: the grid, in parts of one scaled joule, to which [`Joule::interval`] rounds outward when the exact
/// quotient leaves `i128`. A scaled bit energy is of order 10^8, so the widening is below one part in 10^11, finer
/// than the 10^-10 grid of the ln 2 enclosure.
pub const SCALED_JOULE_GRID: i128 = 1000;

/// Why Landauer pricing refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LandauerRefuse {
    /// The umst-constants table has no Boltzmann row.
    NoBoltzmannRow,
    /// The Boltzmann row is not an exact positive ratio.
    NotExactBoltzmann,
    /// `ln 2` enclosure or interval step failed.
    Enclosure(StatsRefusal),
    /// A product left `i128`.
    Overflow,
    /// Bit count or MI was negative.
    Domain(&'static str),
    /// `f64` temperature is not an admissible Kelvin input (use [`Kelvin`]).
    F64TemperatureRefused,
    /// A named constant row is absent from umst-constants (typed absence, never `0.0`).
    Absent(&'static str),
}

impl From<StatsRefusal> for LandauerRefuse {
    fn from(r: StatsRefusal) -> Self {
        Self::Enclosure(r)
    }
}

impl From<IntervalRefusal> for LandauerRefuse {
    fn from(_: IntervalRefusal) -> Self {
        Self::Enclosure(StatsRefusal::Overflow)
    }
}

/// Temperature in kelvin as an exact rational interval (no bare `f64` channel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kelvin(RatInterval);

impl Kelvin {
    /// The enclosed interval.
    #[must_use]
    pub const fn interval(self) -> RatInterval {
        self.0
    }
}

/// Energy in joules: exact rationals `[lower, upper] / joule_scale` (scale is `k_B`'s denominator).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Joule {
    lower: ExactRat,
    upper: ExactRat,
    joule_scale: i128,
}

impl Joule {
    /// Exact rational endpoints before division by [`Joule::joule_scale`].
    #[must_use]
    pub const fn scaled_endpoints(self) -> (ExactRat, ExactRat, i128) {
        (self.lower, self.upper, self.joule_scale)
    }

    /// Enclosed interval in joules (after dividing by `joule_scale`).
    ///
    /// The quotient is exact where it stays inside `i128`. Where it leaves `i128` (an enclosed temperature interval
    /// carries its own denominator beside those of ln 2 and `k_B`), the scaled endpoints are first rounded outward
    /// to [`SCALED_JOULE_GRID`], so the result still encloses the energy.
    pub fn interval(self) -> Result<RatInterval, LandauerRefuse> {
        let scale = rat(self.joule_scale, 1)?;
        let exact = self
            .lower
            .checked_div(scale)
            .and_then(|lo| self.upper.checked_div(scale).map(|hi| (lo, hi)));
        let (lo, hi) = match exact {
            Ok(ends) => ends,
            Err(_) => {
                let wide =
                    round_outward(RatInterval::new(self.lower, self.upper)?, SCALED_JOULE_GRID)?;
                (
                    wide.lo().checked_div(scale).map_err(|_| LandauerRefuse::Overflow)?,
                    wide.hi().checked_div(scale).map_err(|_| LandauerRefuse::Overflow)?,
                )
            }
        };
        Ok(RatInterval::new(lo, hi)?)
    }

    /// Runtime edge in joules: `(lower, upper)` with half-width at most the interval grid slack.
    #[must_use]
    pub fn joules_f64(self) -> (f64, f64) {
        let f = |r: ExactRat| r.num() as f64 / r.den() as f64 / self.joule_scale as f64;
        (f(self.lower), f(self.upper))
    }

    /// Stated `f64` edge half-width (joules).
    #[must_use]
    pub fn joules_f64_half_width(self) -> f64 {
        let (lo, hi) = self.joules_f64();
        (hi - lo) * (f64::from(1) / f64::from(2))
    }

    fn from_corners(corners: &[ExactRat], joule_scale: i128) -> Result<Self, LandauerRefuse> {
        let mut lo = corners[0];
        let mut hi = corners[0];
        for c in corners.iter().skip(1) {
            if c.try_cmp(lo).map_err(|_| LandauerRefuse::Overflow)? == Ordering::Less {
                lo = *c;
            }
            if c.try_cmp(hi).map_err(|_| LandauerRefuse::Overflow)? == Ordering::Greater {
                hi = *c;
            }
        }
        Ok(Self {
            lower: lo,
            upper: hi,
            joule_scale,
        })
    }
}

/// `k_B` exactly as umst-constants states it: `(numerator, denominator)` in J/K.
///
/// # Errors
/// [`LandauerRefuse::NoBoltzmannRow`] or [`LandauerRefuse::NotExactBoltzmann`].
pub fn boltzmann_exact() -> Result<(i128, i128), LandauerRefuse> {
    let row = umst_constants::ROWS
        .iter()
        .find(|r| r.id == BOLTZMANN_ROW)
        .ok_or(LandauerRefuse::NoBoltzmannRow)?;
    let num: i128 = row
        .exact_num
        .parse()
        .map_err(|_| LandauerRefuse::NotExactBoltzmann)?;
    let den: i128 = row
        .exact_den
        .parse()
        .map_err(|_| LandauerRefuse::NotExactBoltzmann)?;
    if num <= 0 || den <= 0 {
        return Err(LandauerRefuse::NotExactBoltzmann);
    }
    Ok((num, den))
}

/// Policy ambient temperature interval `29315/100` .. `30315/100` K.
pub fn policy_temperature_k() -> Result<Kelvin, LandauerRefuse> {
    let (lo_n, lo_d) = POLICY_TEMPERATURE_LO_K;
    let (hi_n, hi_d) = POLICY_TEMPERATURE_HI_K;
    let lo = rat(lo_n, lo_d)?;
    let hi = rat(hi_n, hi_d)?;
    Ok(Kelvin(RatInterval::new(lo, hi)?))
}

/// Build kelvin from an exact rational interval (positive endpoints required for pricing).
pub fn kelvin(iv: RatInterval) -> Result<Kelvin, LandauerRefuse> {
    if iv.lo().sign() != core::cmp::Ordering::Greater {
        return Err(LandauerRefuse::Domain("temperature must be positive"));
    }
    Ok(Kelvin(iv))
}

/// Refuse bare `f64` kelvin (callers must pass [`Kelvin`]).
pub fn kelvin_from_f64(_temperature_k: f64) -> Result<Kelvin, LandauerRefuse> {
    Err(LandauerRefuse::F64TemperatureRefused)
}

/// Landauer price of `bits` erased at `temperature`: `k_B · T · ln 2 · bits` as an exact rational enclosure.
///
/// Proof: `LandauerBound` / `idealResetErasure` family.
/// DOI: 10.5281/zenodo.19159660
pub fn landauer_price(bits: u64, temperature: Kelvin) -> Result<Joule, LandauerRefuse> {
    if bits == 0 {
        return Ok(Joule {
            lower: ExactRat::ZERO,
            upper: ExactRat::ZERO,
            joule_scale: 1,
        });
    }
    let (kb_num, kb_den) = boltzmann_exact()?;
    let ln2 = round_outward(ln2_enclosure()?, 10_000_000_000)?;
    let bits_r = ExactRat::int(i128::from(bits));
    let t_iv = temperature.interval();
    let corners = [
        corner_kt(kb_num, bits_r, t_iv.lo(), ln2.lo())?,
        corner_kt(kb_num, bits_r, t_iv.lo(), ln2.hi())?,
        corner_kt(kb_num, bits_r, t_iv.hi(), ln2.lo())?,
        corner_kt(kb_num, bits_r, t_iv.hi(), ln2.hi())?,
    ];
    Joule::from_corners(&corners, kb_den)
}

/// Direction of a per-step mutual-information bound violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MiBoundSign {
    /// Estimate is strictly below `-rounding_bound`.
    BelowZero,
    /// Estimate is strictly above `ln2_cap + rounding_bound`.
    AboveCap,
    /// Estimate is `NaN` or `±∞`.
    NonFinite,
}

/// Typed refusal returned by [`MiStep::try_new`] when a binary-readout MI estimate
/// lies outside `[0, ln 2]` beyond its floating-point rounding bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiOutsideCap {
    /// Raw estimated mutual information (nats).
    pub estimate: f64,
    /// Upper bound derived from the exact `ln 2` rational enclosure (nats).
    pub cap: f64,
    /// Sign/kind of the violation.
    pub sign: MiBoundSign,
}

/// Typed per-step mutual-information value proved within `[0, ln 2]` up to estimator rounding
/// (`EPISTEMIC-STEP-REFUSES-OUTSIDE-THE-PROVED-CAP`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiStep {
    value: f64,
}

impl MiStep {
    /// Upper endpoint of the exact rational `ln 2` enclosure from `crate::stats::interval`.
    #[must_use]
    pub fn ln2_cap_from_enclosure() -> f64 {
        match ln2_enclosure() {
            Ok(iv) => (iv.hi().num() as f64) / (iv.hi().den() as f64),
            Err(_) => core::f64::consts::LN_2,
        }
    }

    /// Floating-point rounding bound `fp_ops * u` where `u = f64::EPSILON / 2`.
    #[must_use]
    pub fn estimator_rounding_bound(fp_ops: usize) -> f64 {
        (fp_ops as f64) * (f64::EPSILON / f64::from(2u8))
    }

    /// Construct a certified per-step MI value or refuse with [`MiOutsideCap`].
    ///
    /// # Errors
    /// Returns [`MiOutsideCap`] when `estimate` is non-finite, below `-rounding_bound`,
    /// or above `ln2_cap + rounding_bound`.
    pub fn try_new(estimate: f64, fp_ops: usize) -> Result<Self, MiOutsideCap> {
        let cap = Self::ln2_cap_from_enclosure();
        let rounding_bound = Self::estimator_rounding_bound(fp_ops);
        if !estimate.is_finite() {
            return Err(MiOutsideCap {
                estimate,
                cap,
                sign: MiBoundSign::NonFinite,
            });
        }
        if estimate < -rounding_bound {
            return Err(MiOutsideCap {
                estimate,
                cap,
                sign: MiBoundSign::BelowZero,
            });
        }
        if estimate > cap + rounding_bound {
            return Err(MiOutsideCap {
                estimate,
                cap,
                sign: MiBoundSign::AboveCap,
            });
        }
        Ok(Self { value: estimate })
    }

    /// Certified mutual information in nats.
    #[must_use]
    pub const fn nats(self) -> f64 {
        self.value
    }
}

fn corner_kt(
    kb_num: i128,
    bits: ExactRat,
    temperature_k: ExactRat,
    ln_two: ExactRat,
) -> Result<ExactRat, LandauerRefuse> {
    ExactRat::new(kb_num, 1)
        .map_err(|_| LandauerRefuse::Overflow)?
        .checked_mul(temperature_k)
        .map_err(|_| LandauerRefuse::Overflow)?
        .checked_mul(bits)
        .map_err(|_| LandauerRefuse::Overflow)?
        .checked_mul(ln_two)
        .map_err(|_| LandauerRefuse::Overflow)
}

/// Landauer bit energy **k_B T ln 2** [J] at enclosed temperature (one bit).
pub fn landauer_bit_energy_enclosed(temperature: Kelvin) -> Result<Joule, LandauerRefuse> {
    landauer_price(1, temperature)
}

/// Reconstruct a normal positive `f64` constant as `NotNan<f64>` using infallible
/// `NotNan::<f64>::from(u32)` arithmetic on its IEEE-754 significand and binary exponent
/// (exact bit-for-bit, zero `.expect`, zero `.unwrap`, zero `unsafe`).
fn normal_positive_const_to_notnan(x: f64) -> NotNan<f64> {
    let bits = x.to_bits();
    let exp_bits = i32::try_from((bits >> 52) & 0x7ff).map_or(0, |e| e);
    let mant: u64 = (bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
    let hi = u32::try_from(mant >> 32).map_or(0, |v| v);
    let lo = u32::try_from(mant & 0xffff_ffff).map_or(0, |v| v);
    let two_32 = NotNan::<f64>::from(u32::MAX) + NotNan::<f64>::from(1_u32);
    let mut val = NotNan::<f64>::from(hi) * two_32 + NotNan::<f64>::from(lo);
    let shift = exp_bits - 1023 - 52;
    let two = NotNan::<f64>::from(2_u32);
    if shift > 0 {
        for _ in 0..shift {
            val *= two;
        }
    } else if shift < 0 {
        for _ in 0..(-shift) {
            val /= two;
        }
    }
    val
}

/// Landauer bit energy **k_B T ln 2** [J] at temperature `T` [K] (runtime `f64` edge).
///
/// `k_B` and `ln 2` come from umst-constants enclosures, not local literals.
pub fn landauer_bit_energy_joules(temperature_k: NotNan<f64>) -> NotNan<f64> {
    let kb = normal_positive_const_to_notnan(K_B);
    let ln2 = normal_positive_const_to_notnan(umst_constants::LOG_TWO_ENCLOSURE_LOWER);
    kb * temperature_k * ln2
}

/// Epistemic Landauer cost [J]: bit energy times epistemic MI in bits (Lean `epistemicLandauerCost`).
pub fn epistemic_landauer_cost_joules(
    epistemic_mi_bits: RatInterval,
    temperature: Kelvin,
) -> Result<Joule, LandauerRefuse> {
    if epistemic_mi_bits.lo().sign() == core::cmp::Ordering::Less {
        return Err(LandauerRefuse::Domain("epistemic MI bits are non-negative"));
    }
    let bit = landauer_bit_energy_enclosed(temperature)?;
    let (blo, bhi, scale) = bit.scaled_endpoints();
    let corners = [
        blo.checked_mul(epistemic_mi_bits.lo()).map_err(|_| LandauerRefuse::Overflow)?,
        blo.checked_mul(epistemic_mi_bits.hi()).map_err(|_| LandauerRefuse::Overflow)?,
        bhi.checked_mul(epistemic_mi_bits.lo()).map_err(|_| LandauerRefuse::Overflow)?,
        bhi.checked_mul(epistemic_mi_bits.hi()).map_err(|_| LandauerRefuse::Overflow)?,
    ];
    Joule::from_corners(&corners, scale)
}

/// Measurement / sync-look cost [J]: same morphism as epistemic Landauer (Lean `measurementCost`).
pub fn measurement_cost_joules(
    path_entropy_bits: RatInterval,
    temperature: Kelvin,
) -> Result<Joule, LandauerRefuse> {
    epistemic_landauer_cost_joules(path_entropy_bits, temperature)
}

/// Diagonal Landauer **cost proxy** in bits: **(1 − RCC) · H_bit** scale; here returns **1 − RCC**
/// as the dimensionless factor paired with [`landauer_bit_energy_joules`] in UMST Oracle v2.
///
/// Refuses any `residual_coherence` outside `[0, 1]` or non-finite with [`LandauerRefuse::Domain`]
/// (never clamps an out-of-domain coherence violation).
///
/// Proof: `principle_of_maximal_information_collapse` linkage (PMIC + Landauer).
/// DOI: 10.5281/zenodo.19159660
///
/// # Errors
/// Returns [`LandauerRefuse::Domain`] when `residual_coherence` is non-finite or outside `[0, 1]`.
pub fn landauer_cost_diagonal_bits(
    residual_coherence: NotNan<f64>,
) -> Result<NotNan<f64>, LandauerRefuse> {
    let r = residual_coherence.into_inner();
    if !r.is_finite() || !(0.0..=1.0).contains(&r) {
        return Err(LandauerRefuse::Domain(
            "residual coherence must be finite and lie in [0, 1]",
        ));
    }
    NotNan::new(1.0 - r).map_err(|_| LandauerRefuse::Domain("non-finite residual coherence"))
}

#[cfg(test)]
mod wire {
    use super::*;
    use crate::stats::interval::rat;

    #[test]
    fn landauer_public_surface_is_wired_in_crate_tests() {
        let t = policy_temperature_k().expect("policy T");
        let mi = RatInterval::point(rat(1, 4).expect("r"));
        let price = landauer_price(1, t).expect("price");
        let _ = price.joules_f64_half_width();
        let _ = kelvin_from_f64(1.0);
        let _ = measurement_cost_joules(mi, t);
        let _ = epistemic_landauer_cost_joules(mi, t);
    }
}
