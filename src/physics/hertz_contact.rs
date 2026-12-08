// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hertz and Hunt–Crossley sphere-on-plane impact with optional modal coupling.
//!
//! Elastic Hertz force `F = n δ^{3/2}` with `n = (4/3) E* √R`. Maximum compression
//! follows energy balance `(2/5) n δ_max^{5/2} = (1/2) m v²` (**Derived**).
//! Elastic contact duration closed form `t_c = JOHNSON_DURATION_FACTOR · δ_max / v` with the factor **Derived** from
//! the same energy balance: `t_c v / δ_max = 2 ∫₀¹ dx / √(1 − x^{5/2}) = (4/5) B(2/5, 1/2) = 2.943275…`, enclosed in
//! the rational interval from [`JOHNSON_DURATION_FACTOR_LO`] to [`JOHNSON_DURATION_FACTOR_HI`], [294326/100000, 294329/100000],
//! by the monotone Riemann bracket [`johnson_factor_riemann_bracket`]. Johnson, K. L., *Contact Mechanics*, Cambridge
//! University Press, 1985, Ch. 11 (Impact) prints the same coefficient to three figures, 2.94, which agrees within
//! [`JOHNSON_FACTOR_PRINT_HALF_UNIT`]; the Derived form needs no printed equation number.
//!
//! Hunt–Crossley damping: `F = n δ^{3/2} (1 + (3/2) χ δ̇)` while `δ > 0`. Its damping part is passive: with
//! `c(δ) = (3/2) χ n δ^{3/2} ≥ 0` the dissipation potential `φ(δ̇) = ½ c δ̇²` is convex with `φ(0) = 0`, so the
//! dissipation rate `δ̇ ∂φ/∂δ̇ = c δ̇² ≥ 0` on the inward and the outward leg alike (the passive route of the second
//! law, `ConvexPhiDissipation.gsmCartridge_passive_secondLaw` of umst-formal).
//! Restitution `e = v_out / v_in` with `e > 1` refused by typed [`PhysicsError`]; the energy split
//! `kinetic_out + dissipated = kinetic_in` is checked on both sides.
//!
//! Modal coupling: the struck body is a set of modal oscillators [`ContactMode`] (modal mass `M_k`, circular
//! frequency `ω_k`, loss factor `η_k` and mode-shape value `φ_k` at the contact point). The compression is
//! `δ = x_b − Σ φ_k q_k`, the contact force `F(δ, δ̇)` pushes the ball back and drives each mode,
//! `M_k q̈_k + c_k q̇_k + M_k ω_k² q_k = φ_k F`, with the viscous coefficient equivalent to the loss factor at the
//! mode's own frequency, `c_k = η_k M_k ω_k` (**Derived** from the loss-factor definition `η = c ω / K` at `ω = ω_k`).
//! Each modal damper is the passive quadratic `φ(q̇) = ½ c_k q̇²`, so the split at the impact's end is
//! `kinetic_in = kinetic_out + contact dissipated + modal stored + modal dissipated`, every term non-negative.
//! A compliant face can re-strike a ball that leaves slowly: the integration goes on past each separation until the
//! outbound ball clears [`RECONTACT_REACH_MARGIN`] times the free face's energy reach `Σ |φ_k| √(2 E_k / K_k)`, which no
//! force feeds out of contact and the dampers only drain, so the gap cannot close again; every re-contact is folded
//! into the one outcome ([`HertzImpactOutcome::contacts`]) and the split covers the whole history.
//! The modes the acoustic identification gives ([`ImpactSoundMode`]: a pressure amplitude, a frequency and a loss
//! factor) carry no modal mass and no shape at the contact point; a contact with those modes alone meets a rigid plane
//! and the modal term is the typed absence [`ModalEnergy::NotCoupled`], never a number invented from the amplitudes.
//! [`ContactMode::from_sound_mode`] adds the two missing inputs.

use crate::physics::modal_loss::ImpactSoundMode;
use crate::physics::PhysicsError;
use umst_cartridge_api::convex_phi::PassivePhi;
use umst_math::exact::{Enclosure, Rational};

/// The elastic Hertz impact duration coefficient `t_c v_0 / δ_max` (**Derived**): `(4/5) B(2/5, 1/2)` from the energy
/// balance `½ m δ̇² + (2/5) n δ^{5/2} = ½ m v²` ([`johnson_factor_from_beta_integral`]), the f64 of
/// `0.8 Γ(2/5) Γ(1/2) / Γ(9/10)`. It lies in the rational enclosure from
/// [`JOHNSON_DURATION_FACTOR_LO`] to [`JOHNSON_DURATION_FACTOR_HI`], which [`check_johnson_factor`] requires of it. Johnson (1985) Ch. 11 prints it as
/// 2.94.
pub const JOHNSON_DURATION_FACTOR: f64 = 2.943_275_184_324_704_7;

/// A rational fixed at compile time; a zero denominator fails the build, never a run.
const fn pinned_rational(num: i128, den: i128) -> Rational {
    match Rational::new(num, den) {
        Ok(r) => r,
        Err(_) => panic!("a pinned rational needs a non-zero denominator"),
    }
}

/// Lower end of the duration coefficient's enclosure, 294326/100000 (**Derived**): below the left Riemann sum of
/// [`johnson_factor_riemann_bracket`] at 65536 panels (2.9432640) less its float bound.
pub const JOHNSON_DURATION_FACTOR_LO: Rational = pinned_rational(294_326, 100_000);

/// Upper end of the duration coefficient's enclosure, 294329/100000 (**Derived**): above the right Riemann sum at
/// 65536 panels (2.9432864) plus its float bound.
pub const JOHNSON_DURATION_FACTOR_HI: Rational = pinned_rational(294_329, 100_000);

/// `true` when `x` is finite and lies from [`JOHNSON_DURATION_FACTOR_LO`] to [`JOHNSON_DURATION_FACTOR_HI`]: the point's
/// outward enclosure on the 1e-9 grid (`Enclosure::around_f64`) lies inside the rational one, so a `true` holds for the
/// exact value of `x`. A non-finite `x` has no enclosure and is outside.
#[must_use]
pub fn johnson_factor_in_enclosure(x: f64) -> bool {
    Enclosure::around_f64(x, 0.0)
        .is_ok_and(|point| point.lo() >= JOHNSON_DURATION_FACTOR_LO && point.hi() <= JOHNSON_DURATION_FACTOR_HI)
}

/// The pin every outcome carries for its duration factor: the Derived form, with the chapter that prints it.
pub const JOHNSON_1985_DURATION_CITATION: &str =
    "Derived: t_c = (4/5) B(2/5, 1/2) δ_max / v_0 = 2.943275 δ_max / v_0 from the elastic Hertz energy balance, \
     enclosed in [294326/100000, 294329/100000] (monotone Riemann bracket, umst-manifold hertz_contact); \
     Johnson, K. L., Contact Mechanics, Cambridge Univ. Press, 1985, Ch. 11 (Impact) prints it as 2.94";

/// Half of `x`: the ½ of every quadratic energy and quadratic potential of this module (**Definition**: a kinetic
/// energy ½ m v², a strain energy ½ K q², a dissipation potential ½ c v²).
fn half_of(x: f64) -> f64 {
    0.5 * x
}

/// The quadratic energy `½ coeff x²`.
fn half_square(coeff: f64, x: f64) -> f64 {
    half_of(coeff) * x * x
}

/// Hertz contact stiffness `n = (4/3) E_star * sqrt(R)` [SI: N/m^{3/2}].
#[must_use]
pub fn hertz_stiffness_n(e_star_pa: f64, radius_m: f64) -> Result<f64, PhysicsError> {
    hertz_stiffness_n_typed(e_star_pa, radius_m).map_err(PhysicsError::from)
}

/// [`hertz_stiffness_n`] with its refusal as a typed [`HertzRefusal`].
///
/// # Errors
/// [`HertzRefusal::Input`] for E* or R not finite and positive; [`HertzRefusal::NonFinite`] for an overflow.
pub fn hertz_stiffness_n_typed(e_star_pa: f64, radius_m: f64) -> Result<f64, HertzRefusal> {
    positive_input("E*", e_star_pa)?;
    positive_input("R", radius_m)?;
    finite_positive((4.0 / 3.0) * e_star_pa * radius_m.sqrt(), "stiffness n = (4/3) E* sqrt(R)")
}

/// `value` when finite and positive, else [`HertzRefusal::Input`] naming `what`.
fn positive_input(what: &'static str, value: f64) -> Result<f64, HertzRefusal> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(HertzRefusal::Input { what, value })
    }
}

/// `x` when it is finite and positive, else a [`HertzRefusal::NonFinite`] naming `what` (an overflow of a product of
/// finite inputs is refused, never carried as `inf`).
fn finite_positive(x: f64, what: &'static str) -> Result<f64, HertzRefusal> {
    if x.is_finite() && x > 0.0 {
        Ok(x)
    } else {
        Err(HertzRefusal::NonFinite { what, value: x })
    }
}

/// Maximum elastic compression from energy balance (**Derived**).
#[must_use]
pub fn hertz_max_compression(mass_kg: f64, v_in_m_s: f64, n: f64) -> Result<f64, PhysicsError> {
    hertz_max_compression_typed(mass_kg, v_in_m_s, n).map_err(PhysicsError::from)
}

/// [`hertz_max_compression`] with its refusal as a typed [`HertzRefusal`].
///
/// # Errors
/// [`HertzRefusal::Input`] for m, v_in or n not finite and positive; [`HertzRefusal::NonFinite`] for an overflow.
pub fn hertz_max_compression_typed(mass_kg: f64, v_in_m_s: f64, n: f64) -> Result<f64, HertzRefusal> {
    positive_input("m", mass_kg)?;
    positive_input("v_in", v_in_m_s)?;
    positive_input("n", n)?;
    let kinetic = half_square(mass_kg, v_in_m_s);
    finite_positive((5.0 * kinetic / (2.0 * n)).powf(0.4), "maximum compression")
}

/// Closed-form elastic Hertz contact duration (Johnson Ch. 11 factor).
#[must_use]
pub fn johnson_hertz_contact_duration_s(
    mass_kg: f64,
    v_in_m_s: f64,
    n: f64,
) -> Result<f64, PhysicsError> {
    johnson_hertz_contact_duration_s_typed(mass_kg, v_in_m_s, n).map(|d| d.seconds()).map_err(PhysicsError::from)
}

/// [`johnson_hertz_contact_duration_s`] with its refusal as a typed [`HertzRefusal`], returning the duration with the
/// witness of the factor check it went through.
///
/// The `Ok` value is a [`JohnsonDuration`], which only [`JohnsonFactorChecked::contact_duration`] builds, and a
/// [`JohnsonFactorChecked`] only [`check_johnson_factor`] builds (both in the private `johnson_witness` module, whose
/// fields no other code of this file can name): a forged witness or a skipped check here does not compile.
///
/// # Errors
/// As [`hertz_max_compression_typed`]; [`HertzRefusal::JohnsonFactorUnsupported`] if the factor ever leaves the
/// beta integral's bound.
pub fn johnson_hertz_contact_duration_s_typed(
    mass_kg: f64,
    v_in_m_s: f64,
    n: f64,
) -> Result<JohnsonDuration, HertzRefusal> {
    check_johnson_factor(JOHNSON_DURATION_FACTOR)?.contact_duration(mass_kg, v_in_m_s, n)
}

/// The stated relative bound on `|t_numeric − t_Johnson| / t_Johnson` for an elastic impact (**Policy**: the cell's
/// acceptance, "the numerically integrated contact duration lies within 2 % of the closed-form duration").
pub const JOHNSON_DURATION_REL_TOL: f64 = 0.02;

/// The relative distance of an integrated elastic contact duration from the Johnson closed form, admitted only within
/// [`JOHNSON_DURATION_REL_TOL`].
///
/// # Errors
/// [`HertzRefusal::DurationUnreadable`] for a duration that is not finite and positive;
/// [`HertzRefusal::DurationOffJohnson`] beyond the bound.
pub fn check_duration_against_johnson(t_numeric_s: f64, t_johnson_s: f64) -> Result<f64, HertzRefusal> {
    if !(t_numeric_s.is_finite() && t_numeric_s > 0.0 && t_johnson_s.is_finite() && t_johnson_s > 0.0) {
        return Err(HertzRefusal::DurationUnreadable { t_numeric_s, t_johnson_s });
    }
    let rel = (t_numeric_s - t_johnson_s).abs() / t_johnson_s;
    if rel > JOHNSON_DURATION_REL_TOL {
        return Err(HertzRefusal::DurationOffJohnson { rel, t_johnson_s });
    }
    Ok(rel)
}

/// The rounding of Johnson's print (**Policy**): Johnson (1985) Ch. 11 prints the coefficient as 2.94, three
/// significant figures, so the print stands for the Derived factor within half a unit of its last place; a test checks
/// that agreement. It admits nothing: [`check_johnson_factor`] reads the Derived enclosure.
pub const JOHNSON_FACTOR_PRINT_HALF_UNIT: f64 = 0.005;

/// The elastic Hertz duration coefficient computed independently of the citation: with the energy balance
/// `½ m δ̇² + (2/5) n δ^{5/2} = ½ m v²` the contact time is `t_c = 2 ∫₀^{δ_max} dδ / δ̇ = (δ_max / v) · 2 ∫₀¹ dx / √(1 − x^{5/2})`
/// (**Derived** from the module's energy balance). The integrable singularity at `x = 1` is removed by `x = 1 − u²`,
/// giving `2 ∫₀¹ 2u / √(1 − (1 − u²)^{5/2}) du`, whose integrand tends to `2 / √(5/2)` at `u = 0`; composite Simpson
/// over 2048 panels evaluates it (the closed form is `(4/5) B(2/5, 1/2) ≈ 2.9432`).
#[must_use]
pub fn johnson_factor_from_beta_integral() -> f64 {
    let g = beta_integrand;
    let panels = 2048_usize;
    let h = 1.0 / panels as f64;
    let interior: f64 = (1..panels).map(|i| g(i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 }).sum();
    2.0 * h / 3.0 * (g(0.0) + interior + g(1.0))
}

/// The integrand `g(u) = 2u / √(1 − (1 − u²)^{5/2})` of the duration coefficient after `x = 1 − u²`, `2 / √(5/2)` at
/// `u = 0`. The difference `1 − (1 − u²)^{5/2}` is evaluated as `−expm1((5/2) ln1p(−u²))`, free of the cancellation
/// that `1 − powf` suffers near `u = 0`.
fn beta_integrand(u: f64) -> f64 {
    if u == 0.0 {
        2.0 / 2.5_f64.sqrt()
    } else {
        2.0 * u / (-(2.5 * (-(u * u)).ln_1p()).exp_m1()).sqrt()
    }
}

/// The lower and upper Riemann sums of the duration coefficient `∫₀¹ 2 g(u) du` over `panels` equal panels.
///
/// `g` is increasing on [0, 1]: with `s = u²`, `h(s) = 1 − (1 − s)^{5/2}` is concave with `h(0) = 0`, so `h(s) / s`
/// decreases and `g = 2 √(s / h(s))` increases. The left sum is therefore at most the integral and the right sum at
/// least it (**Derived**), up to the float rounding of `2 · panels` evaluations and their sums, below 1e-9 of the value
/// for 65536 panels (a few ε per evaluation, `panels · ε` for each sum).
#[must_use]
pub fn johnson_factor_riemann_bracket(panels: core::num::NonZeroUsize) -> (f64, f64) {
    let panels = panels.get();
    let h = 1.0 / panels as f64;
    let at = |i: usize| 2.0 * beta_integrand(i as f64 * h);
    let lower: f64 = (0..panels).map(at).sum::<f64>() * h;
    let upper: f64 = (1..=panels).map(at).sum::<f64>() * h;
    (lower, upper)
}

pub use johnson_witness::{check_johnson_factor, JohnsonDuration, JohnsonFactorChecked};

/// The factor check and its witnesses, apart from the rest of the file: the fields of [`JohnsonFactorChecked`] and
/// [`JohnsonDuration`] are private to this module, so [`check_johnson_factor`] is the only constructor of the first and
/// [`JohnsonFactorChecked::contact_duration`] the only constructor of the second, for every caller, this file's
/// admits and closed form included.
mod johnson_witness {
    use super::{
        finite_positive, hertz_max_compression_typed, johnson_factor_from_beta_integral, johnson_factor_in_enclosure,
        HertzRefusal,
    };

    /// The witness that a duration factor passed [`check_johnson_factor`]: its fields are private to this module, so
    /// no value of it exists except one that check returned, and the sphere-plane admit's `Ok` value
    /// ([`super::AdmittedSpherePlaneImpact`]) cannot be built without one. The Johnson closed form is a method of the
    /// witness, so the factor reaches a duration only through the check.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct JohnsonFactorChecked {
        cited: f64,
        derived: f64,
    }

    /// A closed-form elastic duration and the witness of the factor it used; built only by
    /// [`JohnsonFactorChecked::contact_duration`].
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct JohnsonDuration {
        seconds: f64,
        factor: JohnsonFactorChecked,
    }

    impl JohnsonDuration {
        /// The duration [s].
        #[must_use]
        pub fn seconds(&self) -> f64 {
            self.seconds
        }

        /// The witness of the factor check the duration went through.
        #[must_use]
        pub fn factor(&self) -> JohnsonFactorChecked {
            self.factor
        }
    }

    impl JohnsonFactorChecked {
        /// The factor the check admitted.
        #[must_use]
        pub fn cited(&self) -> f64 {
            self.cited
        }

        /// The beta-integral coefficient it was checked against ([`johnson_factor_from_beta_integral`]).
        #[must_use]
        pub fn derived(&self) -> f64 {
            self.derived
        }

        /// The closed-form elastic duration with the checked factor, `t_c = factor · δ_max / v_0`, carrying this
        /// witness.
        ///
        /// # Errors
        /// As [`hertz_max_compression_typed`]; [`HertzRefusal::NonFinite`] for an overflow.
        pub fn contact_duration(&self, mass_kg: f64, v_in_m_s: f64, n: f64) -> Result<JohnsonDuration, HertzRefusal> {
            let delta_max = hertz_max_compression_typed(mass_kg, v_in_m_s, n)?;
            let seconds = finite_positive(self.cited * delta_max / v_in_m_s, "Johnson duration")?;
            Ok(JohnsonDuration { seconds, factor: *self })
        }

        /// [`JohnsonFactorChecked::contact_duration`] in seconds.
        ///
        /// # Errors
        /// As [`JohnsonFactorChecked::contact_duration`].
        pub fn contact_duration_s(&self, mass_kg: f64, v_in_m_s: f64, n: f64) -> Result<f64, HertzRefusal> {
            self.contact_duration(mass_kg, v_in_m_s, n).map(|d| d.seconds())
        }
    }

    /// A duration factor checked against the Derived coefficient: admitted, as a [`JohnsonFactorChecked`] witness, only
    /// when the factor and the independently computed quadrature ([`johnson_factor_from_beta_integral`]) both lie in
    /// the rational enclosure from [`super::JOHNSON_DURATION_FACTOR_LO`] to [`super::JOHNSON_DURATION_FACTOR_HI`]
    /// ([`johnson_factor_in_enclosure`]).
    ///
    /// # Errors
    /// [`HertzRefusal::JohnsonFactorUnsupported`] naming both values (a NaN or infinite factor included).
    pub fn check_johnson_factor(cited: f64) -> Result<JohnsonFactorChecked, HertzRefusal> {
        let derived = johnson_factor_from_beta_integral();
        if !(johnson_factor_in_enclosure(cited) && johnson_factor_in_enclosure(derived)) {
            return Err(HertzRefusal::JohnsonFactorUnsupported { cited, derived });
        }
        Ok(JohnsonFactorChecked { cited, derived })
    }
}

/// The Derived [`JOHNSON_DURATION_FACTOR`] through [`check_johnson_factor`], returning the quadrature coefficient.
///
/// # Errors
/// [`HertzRefusal::JohnsonFactorUnsupported`] naming both values.
pub fn check_johnson_factor_against_beta_integral() -> Result<f64, HertzRefusal> {
    check_johnson_factor(JOHNSON_DURATION_FACTOR).map(|checked| checked.derived())
}

/// The typed refusals of the contact checks: each names the value refused; [`From`] carries one into
/// [`PhysicsError::Domain`] on the paths whose signature returns that error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HertzRefusal {
    /// A relative tolerance that is NaN, infinite, zero or negative: no tolerance at all, never an admit.
    Tolerance { rel_tol: f64 },
    /// A finite tolerance wider than [`MAX_ENERGY_REL_TOL`], which would admit an unconverged split.
    ToleranceAboveCap { rel_tol: f64, cap: f64 },
    /// A restitution coefficient that is NaN or infinite.
    RestitutionNonFinite { e: f64 },
    /// A negative restitution coefficient (the outgoing speed is a magnitude).
    RestitutionNegative { e: f64 },
    /// `e > 1 + RESTITUTION_ABOVE_ONE_BOUND`: the impact would create kinetic energy (the passive `transition` case of
    /// SecondLaw refuses it).
    RestitutionAboveOne { e: f64 },
    /// A term of the energy split (kinetic out, contact dissipated, modal stored or modal dissipated) that is negative
    /// or not finite: a negative dissipation is an active contact, never a term of a passive split.
    SplitTerm { term: &'static str, value_j: f64 },
    /// The split residual could not be read (kinetic in not finite and positive, or a non-finite sum).
    SplitUnreadable { kinetic_in_j: f64, sum_j: f64 },
    /// The split does not close: `residual` (negative a shortfall, positive a surplus) exceeds `rel_tol` in magnitude.
    SplitOpen { residual: f64, rel_tol: f64 },
    /// An integrated or closed-form duration that is not finite and positive.
    DurationUnreadable { t_numeric_s: f64, t_johnson_s: f64 },
    /// The elastic duration is `rel` of the Johnson duration away, beyond [`JOHNSON_DURATION_REL_TOL`].
    DurationOffJohnson { rel: f64, t_johnson_s: f64 },
    /// The duration factor offered (`cited`), or the independently computed beta integral (`derived`), lies outside
    /// the Derived enclosure from [`JOHNSON_DURATION_FACTOR_LO`] to [`JOHNSON_DURATION_FACTOR_HI`].
    JohnsonFactorUnsupported { cited: f64, derived: f64 },
    /// An input that is not finite or outside its domain (`what` names it: E*, R, m, v_in, n, dt, chi, a modal mass,
    /// frequency, loss factor or shape).
    Input { what: &'static str, value: f64 },
    /// A product of admitted inputs that is not finite and positive (an overflow), never carried as `inf`.
    NonFinite { what: &'static str, value: f64 },
    /// The cartridge API refused a passive quadratic potential or its dissipation (`what` names which).
    PotentialRefused { what: &'static str },
    /// A dissipation rate that is not a finite non-negative power.
    DissipationRate { rate: f64 },
    /// A contact force that is not finite, or negative (a pulling contact).
    ContactForce { force: f64 },
    /// A modal impact with no mode (the rigid plane is `integrate_hertz_impact`).
    NoModes,
    /// `ω dt` above [`MODAL_STEP_RESOLUTION`]: the step does not resolve the mode.
    ModalStepUnresolved { omega_dt: f64 },
    /// A contact exit that cannot be interpolated ([`contact_exit_fraction`]): the step does not cross from `delta > 0`
    /// to `delta_next <= 0`, the denominator `delta − delta_next` is not finite (an overflowed step), or the fraction
    /// leaves [0, 1].
    ExitInterpolation { delta: f64, delta_next: f64 },
    /// The integrated time passed [`MAX_CONTACT_DURATION_S`].
    DurationDiverged { t_s: f64 },
    /// No final separation within [`MAX_CONTACT_STEPS`] steps.
    NoFinalSeparation { steps: usize, contacts: usize },
    /// The ball is still inbound (or its velocity is NaN) when the impact closes ([`outbound_speed`]).
    StillInbound { v: f64 },
    /// An outcome whose duration citation is not [`JOHNSON_1985_DURATION_CITATION`] (`cited` names the one carried).
    CitationDrift { cited: &'static str },
}

impl core::fmt::Display for HertzRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Self::Tolerance { rel_tol } => write!(f, "hertz: tolerance {rel_tol} is not finite and > 0"),
            Self::ToleranceAboveCap { rel_tol, cap } => write!(f, "hertz: tolerance {rel_tol} exceeds the cap {cap}"),
            Self::RestitutionNonFinite { e } => write!(f, "hertz: restitution e={e} must be finite"),
            Self::RestitutionNegative { e } => write!(f, "hertz: restitution e={e} < 0 refused"),
            Self::RestitutionAboveOne { e } => write!(f, "hertz: restitution e={e} > 1 refused (passive transition)"),
            Self::SplitTerm { term, value_j } => write!(f, "hertz: energy split term {term} = {value_j} J is not finite and >= 0"),
            Self::SplitUnreadable { kinetic_in_j, sum_j } => {
                write!(f, "hertz: energy split unreadable (kinetic in {kinetic_in_j}, out plus dissipated {sum_j})")
            }
            Self::SplitOpen { residual, rel_tol } => write!(
                f,
                "hertz: energy split does not close: out plus dissipated plus modal differs from kinetic in by {residual} of it (tolerance {rel_tol})"
            ),
            Self::DurationUnreadable { t_numeric_s, t_johnson_s } => {
                write!(f, "hertz: duration {t_numeric_s} s or Johnson duration {t_johnson_s} s is not finite and > 0")
            }
            Self::DurationOffJohnson { rel, t_johnson_s } => {
                write!(f, "hertz: duration rel={rel} exceeds {JOHNSON_DURATION_REL_TOL} of Johnson t={t_johnson_s}")
            }
            Self::JohnsonFactorUnsupported { cited, derived } => write!(
                f,
                "hertz: Johnson factor {cited} or the beta integral {derived} lies outside the derived enclosure [2.94326, 2.94329]"
            ),
            Self::Input { what, value } => write!(f, "hertz: input {what} = {value} is not finite or outside its domain"),
            Self::NonFinite { what, value } => write!(f, "hertz: {what} = {value} is not finite and > 0"),
            Self::PotentialRefused { what } => write!(f, "hertz: the passive potential of {what} was refused"),
            Self::DissipationRate { rate } => write!(f, "hertz: dissipation rate {rate} is not a finite non-negative power"),
            Self::ContactForce { force } => write!(f, "hertz: contact force f={force} is not finite and >= 0"),
            Self::NoModes => write!(f, "hertz: a modal impact names at least one mode; a rigid plane is integrate_hertz_impact"),
            Self::ModalStepUnresolved { omega_dt } => write!(
                f,
                "hertz: modal step ω dt = {omega_dt} exceeds {MODAL_STEP_RESOLUTION}: the step does not resolve the mode"
            ),
            Self::ExitInterpolation { delta, delta_next } => write!(
                f,
                "hertz: contact exit from delta={delta} to delta_next={delta_next} cannot be interpolated in [0,1]"
            ),
            Self::DurationDiverged { t_s } => write!(f, "hertz: contact duration diverged at {t_s} s"),
            Self::NoFinalSeparation { steps, contacts } => {
                write!(f, "hertz: no final separation within {steps} steps ({contacts} contacts)")
            }
            Self::StillInbound { v } => write!(f, "hertz: still-inbound v={v} at contact exit refused"),
            Self::CitationDrift { cited } => {
                write!(f, "hertz: outcome citation pin drifted from JOHNSON_1985_DURATION_CITATION (carried {cited:?})")
            }
        }
    }
}

impl From<HertzRefusal> for PhysicsError {
    fn from(refusal: HertzRefusal) -> Self {
        PhysicsError::Domain { detail: refusal.to_string() }
    }
}

/// The widest relative tolerance an energy split admits (**Policy**). Reason: the split is a fraction of the incident
/// kinetic energy, and a tolerance wider than the 5 % every caller passes (the crate-root keeper and the suite) stops
/// telling a closed split from an unconverged integration: the damped ball misses by 3 % at dt = 3e-5 s and by 31 % at
/// dt = 1e-4 s, against 5e-5 at the suite's dt = 1e-7 s.
pub const MAX_ENERGY_REL_TOL: f64 = 0.05;

/// A relative tolerance, admitted only when finite, positive and at most [`MAX_ENERGY_REL_TOL`].
///
/// # Errors
/// [`HertzRefusal::Tolerance`] for NaN, ±inf, zero or a negative value; [`HertzRefusal::ToleranceAboveCap`] above
/// the cap.
pub fn check_rel_tol(rel_tol: f64) -> Result<f64, HertzRefusal> {
    if !(rel_tol.is_finite() && rel_tol > 0.0) {
        return Err(HertzRefusal::Tolerance { rel_tol });
    }
    if rel_tol > MAX_ENERGY_REL_TOL {
        return Err(HertzRefusal::ToleranceAboveCap { rel_tol, cap: MAX_ENERGY_REL_TOL });
    }
    Ok(rel_tol)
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

/// The energy an impact puts into the modes of the struck body.
///
/// It is a typed value on the outcome, never a bare number: the outcome's modal field reads as a `ModalEnergy`,
///
/// ```
/// use umst_manifold::physics::hertz_contact::{HertzImpactOutcome, ModalEnergy};
/// fn modal_of(o: &HertzImpactOutcome) -> ModalEnergy {
///     o.modal
/// }
/// let _ = modal_of;
/// assert_eq!(ModalEnergy::NotCoupled { modes: 2 }, ModalEnergy::NotCoupled { modes: 2 });
/// ```
///
/// and the `modal_j: f64` it replaced does not coerce into it:
///
/// ```compile_fail,E0308
/// use umst_manifold::physics::hertz_contact::HertzImpactOutcome;
/// fn set_modal(o: &mut HertzImpactOutcome, modal_j: f64) {
///     o.modal = modal_j;
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModalEnergy {
    /// The contact integration has no modal degree of freedom (a rigid plane): the modes given, `modes` of them,
    /// are not driven by the contact force, so no energy is drawn from the impact into them. The coupling needs the
    /// mode shapes at the contact point and the modal masses, which [`ImpactSoundMode`] does not carry (a pressure
    /// amplitude, a frequency and a loss factor); [`ContactMode`] carries them.
    NotCoupled { modes: usize },
    /// The contact force drove `modes` modal oscillators: at separation they hold `stored_j` (modal kinetic plus
    /// strain energy) and their dampers dissipated `dissipated_j` during the contact.
    Coupled { modes: usize, stored_j: f64, dissipated_j: f64 },
}

impl ModalEnergy {
    /// The energy the modes took from the impact: stored plus dissipated when coupled; `None` when not coupled (the
    /// rigid plane takes none, a typed absence and not a measured zero).
    #[must_use]
    pub fn taken_j(&self) -> Option<f64> {
        match *self {
            Self::NotCoupled { .. } => None,
            Self::Coupled { stored_j, dissipated_j, .. } => Some(stored_j + dissipated_j),
        }
    }
}

/// One modal oscillator of the struck body as the contact sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactMode {
    /// Modal mass `M_k` [kg].
    pub modal_mass_kg: f64,
    /// Circular frequency `ω_k` [rad/s].
    pub omega_rad_s: f64,
    /// Modal loss factor `η_k` (dimensionless).
    pub eta: f64,
    /// Mode-shape value `φ_k` at the contact point (dimensionless, the shape normalised with `M_k`).
    pub shape_at_contact: f64,
}

impl ContactMode {
    /// A contact mode, refused unless `M_k > 0`, `ω_k > 0`, `η_k ≥ 0` and `φ_k` are finite.
    ///
    /// # Errors
    /// [`PhysicsError::Domain`] naming the input that fails.
    pub fn new(modal_mass_kg: f64, omega_rad_s: f64, eta: f64, shape_at_contact: f64) -> Result<Self, PhysicsError> {
        positive_input("modal mass", modal_mass_kg)?;
        positive_input("modal frequency", omega_rad_s)?;
        if !(eta.is_finite() && eta >= 0.0) {
            return Err(HertzRefusal::Input { what: "modal loss factor", value: eta }.into());
        }
        if !shape_at_contact.is_finite() {
            return Err(HertzRefusal::Input { what: "mode shape at contact", value: shape_at_contact }.into());
        }
        Ok(Self { modal_mass_kg, omega_rad_s, eta, shape_at_contact })
    }

    /// A contact mode from an identified sound mode (its frequency and loss factor) plus the modal mass and the shape
    /// value at the contact point that the acoustic identification does not give.
    ///
    /// # Errors
    /// As [`ContactMode::new`].
    pub fn from_sound_mode(mode: &ImpactSoundMode, modal_mass_kg: f64, shape_at_contact: f64) -> Result<Self, PhysicsError> {
        Self::new(modal_mass_kg, mode.omega_rad_s, mode.eta, shape_at_contact)
    }

    /// The modal stiffness `K_k = M_k ω_k²`.
    fn stiffness(&self) -> f64 {
        self.modal_mass_kg * self.omega_rad_s * self.omega_rad_s
    }

    /// The viscous coefficient equivalent to the loss factor at the mode's frequency, `c_k = η_k M_k ω_k`.
    fn damping(&self) -> f64 {
        self.eta * self.modal_mass_kg * self.omega_rad_s
    }
}

/// Integrated impact outcome.
#[derive(Debug, Clone, Copy)]
pub struct HertzImpactOutcome {
    /// Time from first touch to the last separation [s]: the single contact's duration on a rigid plane, the dwell
    /// over every re-contact on a compliant face.
    pub contact_duration_s: f64,
    /// The number of contact intervals folded into this outcome (**Definition**): 1 on a rigid plane; more when the
    /// face re-strikes the ball after a separation.
    pub contacts: usize,
    pub v_out_m_s: f64,
    pub kinetic_out_j: f64,
    /// Work of the Hunt–Crossley damping force over the whole contact ([`hunt_crossley_dissipation_rate_typed`]).
    pub dissipated_j: f64,
    pub modal: ModalEnergy,
    pub restitution: f64,
    /// The duration factor's pin carried on every outcome ([`JOHNSON_1985_DURATION_CITATION`]: the Derived form and
    /// the Johnson (1985) Ch. 11 print).
    pub johnson_duration_citation: &'static str,
}

/// The stated numerical bound on `e − 1` (**Policy**): an `e` above `1 + RESTITUTION_ABOVE_ONE_BOUND` is refused as
/// creating energy. Reason: the semi-implicit Euler exit of an elastic impact overshoots `e = 1` at first order in
/// `dt`; at `dt = 1e-7 s` on the suite's ball it reads `e = 1.000000000098` (excess ~1e-10, admitted), at
/// `dt = 3e-5 s` it reads `e = 1.00198` (excess ~2e-3, refused). The bound sits one order above the first and six
/// below the second; it is a tolerance of the integrator, not a physical constant.
pub const RESTITUTION_ABOVE_ONE_BOUND: f64 = 1e-9;

/// The compression seeded at first touch [m] (**Policy**): the ball starts `INITIAL_COMPRESSION_M` into the body so
/// the first force is read inside the contact. Bound: its Hertz energy `(2/5) n δ^{5/2}` is below 1e-35 J for any
/// `n < 1e10` N/m^{3/2}, over thirty orders below the incident kinetic energy of the suite.
pub const INITIAL_COMPRESSION_M: f64 = 1e-18;

/// The step cap of the contact integrator (**Policy**: a compute budget; an impact not separated within it is
/// refused, never truncated into an outcome).
pub const MAX_CONTACT_STEPS: usize = 2_000_000;

/// The contact-time cap [s] (**Policy**: a divergence guard; an integrated contact longer than it is refused).
pub const MAX_CONTACT_DURATION_S: f64 = 10.0;

/// The factor by which an outbound ball must clear the free face's energy reach `Σ |φ_k| √(2 E_k / K_k)` before the
/// impact is closed (**Policy**). Reason: in continuous time the reach bounds the face for all later times, so a factor
/// of 1 would do; the semi-implicit Euler amplitude departs from `√(2E/K)` by a relative `O(ω dt / 2)`, at most 10 %
/// under [`MODAL_STEP_RESOLUTION`], and the factor 2 covers that departure with room.
pub const RECONTACT_REACH_MARGIN: f64 = 2.0;

/// The largest `ω_k dt` a modal impact admits (**Policy**): the step resolves each mode with at least `2π / 0.2 ≈ 31`
/// steps per period, the precondition of [`RECONTACT_REACH_MARGIN`].
pub const MODAL_STEP_RESOLUTION: f64 = 0.2;

/// A restitution coefficient admitted only when finite, non-negative and at most `1 + RESTITUTION_ABOVE_ONE_BOUND`.
///
/// # Errors
/// [`HertzRefusal::RestitutionNonFinite`], [`HertzRefusal::RestitutionNegative`] or
/// [`HertzRefusal::RestitutionAboveOne`].
pub fn check_restitution(e: f64) -> Result<f64, HertzRefusal> {
    if !e.is_finite() {
        return Err(HertzRefusal::RestitutionNonFinite { e });
    }
    if e < 0.0 {
        return Err(HertzRefusal::RestitutionNegative { e });
    }
    if e > 1.0 + RESTITUTION_ABOVE_ONE_BOUND {
        return Err(HertzRefusal::RestitutionAboveOne { e });
    }
    Ok(e)
}

/// Refuse restitution strictly greater than one (typed; no f64 clamp-as-admit); [`check_restitution`] as a
/// [`PhysicsError`].
#[must_use]
pub fn refuse_restitution_above_one(e: f64) -> Result<(), PhysicsError> {
    check_restitution(e).map(|_| ()).map_err(PhysicsError::from)
}

/// The Hunt–Crossley dissipation rate `c(δ) v²` [W] with `c(δ) = (3/2) χ n δ^{3/2}` at compression `delta` and
/// compression rate `v`: the rate `v ∂φ/∂v` of the convex potential `φ(v) = ½ c v²`, non-negative on both legs of the
/// contact; zero out of contact. The refusal is a typed [`HertzRefusal`]; there is no untyped path.
///
/// # Errors
/// [`HertzRefusal::PotentialRefused`] or [`HertzRefusal::DissipationRate`] for a non-finite or negative rate (a
/// negative χ or stiffness), never clamped.
pub fn hunt_crossley_dissipation_rate_typed(n: f64, delta: f64, v: f64, chi: f64) -> Result<f64, HertzRefusal> {
    if delta <= 0.0 {
        return Ok(0.0);
    }
    let c = hunt_crossley_damping_coefficient(hertz_elastic_force(n, delta), chi);
    // φ(v) = ½ c v² as the API's passive quadratic on one rate; its dissipation g·v at v is c v²
    let phi = PassivePhi::quad(1, &[half_of(c)])
        .map_err(|_| HertzRefusal::PotentialRefused { what: "Hunt–Crossley potential" })?;
    let rate = phi
        .dissipation(&[v])
        .map_err(|_| HertzRefusal::PotentialRefused { what: "Hunt–Crossley dissipation" })?;
    check_dissipation_rate(rate)
}

/// A dissipation rate admitted only when it is a finite non-negative power (the passive route of SecondLaw: a
/// negative rate is an active element, never a term of the split). Every dissipation rate the integrator accumulates,
/// the Hunt–Crossley contact's and each modal damper's, passes through it.
///
/// The cartridge API's quadratic already returns a finite `D = 2 a x²` with `a ≥ 0`, so from the integrator this
/// refusal cannot fire; it is the one gate a rate crosses, and it states the passivity it relies on.
///
/// # Errors
/// [`HertzRefusal::DissipationRate`] for a NaN, infinite or negative rate.
pub fn check_dissipation_rate(rate: f64) -> Result<f64, HertzRefusal> {
    if !(rate.is_finite() && rate >= 0.0) {
        return Err(HertzRefusal::DissipationRate { rate });
    }
    Ok(rate)
}

/// The fraction of the step at which the contact opened, `delta / (delta − delta_next)`, for a step from `delta > 0`
/// to `delta_next <= 0`.
///
/// # Errors
/// [`HertzRefusal::ExitInterpolation`] when the step does not cross (`delta <= 0`, `delta_next > 0` or a NaN), when the
/// denominator is not finite (a step that overflowed to `−inf`), or when the fraction leaves [0, 1].
pub fn contact_exit_fraction(delta: f64, delta_next: f64) -> Result<f64, HertzRefusal> {
    let denom = delta - delta_next;
    let frac = delta / denom;
    if !(delta > 0.0 && delta_next <= 0.0 && denom.is_finite() && denom > 0.0 && (0.0..=1.0).contains(&frac)) {
        return Err(HertzRefusal::ExitInterpolation { delta, delta_next });
    }
    Ok(frac)
}

/// The outbound speed `−v` of a ball whose final velocity `v` points out of the body (`v <= 0`).
///
/// The integrator closes an impact only on an outbound ball (its stop rule reads `v <= 0` and `v` is not changed
/// after it), so from there this refusal cannot fire; it is the gate the closing speed crosses.
///
/// # Errors
/// [`HertzRefusal::StillInbound`] for `v > 0` or a NaN.
pub fn outbound_speed(v: f64) -> Result<f64, HertzRefusal> {
    if !(v <= 0.0) {
        return Err(HertzRefusal::StillInbound { v });
    }
    Ok(-v)
}

/// The elastic Hertz force `n δ^{3/2}` at compression `delta`.
fn hertz_elastic_force(n: f64, delta: f64) -> f64 {
    n * delta.powf(1.5)
}

/// The Hunt–Crossley damping coefficient `c(δ) = (3/2) χ n δ^{3/2}` from the elastic force `n δ^{3/2}`, so the
/// contact force is `F = n δ^{3/2} + c(δ) δ̇`.
fn hunt_crossley_damping_coefficient(elastic_force: f64, chi: f64) -> f64 {
    1.5 * chi * elastic_force
}

fn contact_force(n: f64, delta: f64, v: f64, chi: f64) -> Result<f64, HertzRefusal> {
    if delta <= 0.0 {
        return Ok(0.0);
    }
    let f_el = hertz_elastic_force(n, delta);
    let f = f_el + hunt_crossley_damping_coefficient(f_el, chi) * v;
    if !(f.is_finite() && f >= 0.0) {
        return Err(HertzRefusal::ContactForce { force: f });
    }
    Ok(f)
}

/// Numerically integrate Hertz / Hunt–Crossley through one contact against a rigid plane (semi-implicit Euler). The
/// identified sound modes are not driven ([`ModalEnergy::NotCoupled`]); [`integrate_hertz_modal_impact`] couples
/// modes that carry a modal mass and a shape at the contact point.
pub fn integrate_hertz_impact(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    integrate_hertz_impact_typed(params, modal, dt_s).map_err(PhysicsError::from)
}

/// [`integrate_hertz_impact`] with its refusal as a typed [`HertzRefusal`].
///
/// # Errors
/// Every refusal of the integrator, typed.
pub fn integrate_hertz_impact_typed(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
) -> Result<HertzImpactOutcome, HertzRefusal> {
    let outcome = integrate_contact(params, &[], dt_s)?;
    Ok(HertzImpactOutcome { modal: ModalEnergy::NotCoupled { modes: modal.len() }, ..outcome })
}

/// Numerically integrate Hertz / Hunt–Crossley through one contact with the struck body's modes driven by the
/// contact force (semi-implicit Euler); the outcome's modal term is [`ModalEnergy::Coupled`].
///
/// # Errors
/// As [`integrate_hertz_impact`]; an empty mode list is refused, being the rigid plane of that function.
pub fn integrate_hertz_modal_impact(
    params: HertzImpactParams,
    modes: &[ContactMode],
    dt_s: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    integrate_hertz_modal_impact_typed(params, modes, dt_s).map_err(PhysicsError::from)
}

/// [`integrate_hertz_modal_impact`] with its refusal as a typed [`HertzRefusal`].
///
/// # Errors
/// [`HertzRefusal::NoModes`] and every refusal of the integrator, typed.
pub fn integrate_hertz_modal_impact_typed(
    params: HertzImpactParams,
    modes: &[ContactMode],
    dt_s: f64,
) -> Result<HertzImpactOutcome, HertzRefusal> {
    if modes.is_empty() {
        return Err(HertzRefusal::NoModes);
    }
    integrate_contact(params, modes, dt_s)
}

/// The one contact integrator: the ball, the Hertz / Hunt–Crossley contact and the modes `modes` (none for a rigid
/// plane, whose outcome callers retag).
fn integrate_contact(params: HertzImpactParams, modes: &[ContactMode], dt_s: f64) -> Result<HertzImpactOutcome, HertzRefusal> {
    let n = hertz_stiffness_n_typed(params.e_star_pa, params.radius_m)?;
    positive_input("m", params.mass_kg)?;
    positive_input("v_in", params.v_in_m_s)?;
    positive_input("dt", dt_s)?;
    if !(params.hunt_crossley_chi_s_per_m.is_finite() && params.hunt_crossley_chi_s_per_m >= 0.0) {
        return Err(HertzRefusal::Input { what: "chi", value: params.hunt_crossley_chi_s_per_m });
    }
    if let Some(omega_dt) = modes.iter().map(|m| m.omega_rad_s * dt_s).find(|w| *w > MODAL_STEP_RESOLUTION) {
        return Err(HertzRefusal::ModalStepUnresolved { omega_dt });
    }
    // each modal damper as the API's passive quadratic φ(q̇) = ½ c_k q̇², built once
    let dampers = modes
        .iter()
        .map(|m| {
            PassivePhi::quad(1, &[half_of(m.damping())]).map_err(|_| HertzRefusal::PotentialRefused { what: "modal damper" })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let m = params.mass_kg;
    let chi = params.hunt_crossley_chi_s_per_m;
    // ball displacement into the body from first touch, and its velocity
    let mut x_ball = INITIAL_COMPRESSION_M;
    let mut v = params.v_in_m_s;
    let mut q = vec![0.0_f64; modes.len()];
    let mut q_dot = vec![0.0_f64; modes.len()];
    let surface = |q: &[f64]| modes.iter().zip(q).map(|(m, qk)| m.shape_at_contact * qk).sum::<f64>();
    // the reach of the free face: |Σ φ_k q_k| ≤ Σ |φ_k| √(2 E_k / K_k) with E_k the mode's kinetic plus strain energy,
    // which out of contact no force feeds and the damper only drains (dE_k/dt = −c_k q̇_k² ≤ 0), so the reach never grows
    let reach = |q: &[f64], q_dot: &[f64]| {
        modes
            .iter()
            .zip(q.iter().zip(q_dot))
            .map(|(mode, (qk, vk))| {
                let energy = half_square(mode.modal_mass_kg, *vk) + half_square(mode.stiffness(), *qk);
                mode.shape_at_contact.abs() * (2.0 * energy / mode.stiffness()).sqrt()
            })
            .sum::<f64>()
    };
    let mut delta = x_ball - surface(&q);
    let mut t = 0.0_f64;
    let mut work_damp = 0.0_f64;
    let mut work_modal = 0.0_f64;
    let max_steps = MAX_CONTACT_STEPS;
    let mut separated = false;
    let mut in_contact = true;
    let mut contacts = 1_usize;
    let mut last_separation_s = 0.0_f64;

    for _ in 0..max_steps {
        let delta_dot = v - surface(&q_dot);
        let f = contact_force(n, delta, delta_dot, chi)?;
        // the damping force opposes the compression rate on both legs, so its work is c(δ) δ̇² dt in and out
        work_damp += hunt_crossley_dissipation_rate_typed(n, delta, delta_dot, chi)? * dt_s;
        for (k, mode) in modes.iter().enumerate() {
            let rate = dampers[k]
                .dissipation(&[q_dot[k]])
                .map_err(|_| HertzRefusal::PotentialRefused { what: "modal dissipation" })?;
            let rate = check_dissipation_rate(rate)?;
            work_modal += rate * dt_s;
            let a_k = (mode.shape_at_contact * f - mode.damping() * q_dot[k] - mode.stiffness() * q[k]) / mode.modal_mass_kg;
            q_dot[k] += a_k * dt_s;
            q[k] += q_dot[k] * dt_s;
        }
        v += -f / m * dt_s;
        x_ball += v * dt_s;
        let delta_next = x_ball - surface(&q);
        t += dt_s;

        if in_contact && delta > 0.0 && delta_next <= 0.0 {
            let frac = contact_exit_fraction(delta, delta_next)?;
            last_separation_s = t - dt_s * (1.0 - frac);
            in_contact = false;
        } else if !in_contact && delta_next > 0.0 {
            // the face (or a still-inbound ball) closes the gap again: one more contact of the same impact
            in_contact = true;
            contacts += 1;
        }
        // the impact is over once the ball is outbound and beyond the margin times the face's reach: it moves away at
        // constant speed and the reach never grows, so the gap cannot close again (a rigid plane has reach zero)
        if !in_contact && v <= 0.0 && x_ball <= -RECONTACT_REACH_MARGIN * reach(&q, &q_dot) {
            separated = true;
            break;
        }
        delta = delta_next;
        if t > MAX_CONTACT_DURATION_S {
            return Err(HertzRefusal::DurationDiverged { t_s: t });
        }
    }
    if !separated {
        return Err(HertzRefusal::NoFinalSeparation { steps: max_steps, contacts });
    }

    // At separation the integrated velocity has reversed sign; outbound speed is -v.
    let v_out = outbound_speed(v)?;
    let e = check_restitution(v_out / params.v_in_m_s)?;

    let kinetic_out = half_square(m, v_out);
    let stored: f64 = modes
        .iter()
        .zip(q.iter().zip(&q_dot))
        .map(|(mode, (qk, vk))| half_square(mode.modal_mass_kg, *vk) + half_square(mode.stiffness(), *qk))
        .sum();

    Ok(HertzImpactOutcome {
        contact_duration_s: last_separation_s,
        contacts,
        v_out_m_s: v_out,
        kinetic_out_j: kinetic_out,
        dissipated_j: work_damp,
        modal: ModalEnergy::Coupled { modes: modes.len(), stored_j: stored, dissipated_j: work_modal },
        restitution: e,
        johnson_duration_citation: JOHNSON_1985_DURATION_CITATION,
    })
}

/// The relative residual of the energy split, `(kinetic_out + dissipated + modal − kinetic_in) / kinetic_in`: negative
/// for a shortfall, positive for a surplus. The modal term is the stored plus dissipated modal energy of a coupled
/// impact; a rigid plane ([`ModalEnergy::NotCoupled`]) contributes no term.
///
/// The refusal is a typed [`HertzRefusal`]; there is no untyped path.
///
/// # Errors
/// [`HertzRefusal::SplitUnreadable`].
pub fn energy_split_residual_typed(kinetic_in_j: f64, outcome: &HertzImpactOutcome) -> Result<f64, HertzRefusal> {
    let sum = match outcome.modal.taken_j() {
        // a rigid plane: the split has two terms
        None => outcome.kinetic_out_j + outcome.dissipated_j,
        Some(modal) => outcome.kinetic_out_j + outcome.dissipated_j + modal,
    };
    if !(kinetic_in_j.is_finite() && kinetic_in_j > 0.0 && sum.is_finite()) {
        return Err(HertzRefusal::SplitUnreadable { kinetic_in_j, sum_j: sum });
    }
    Ok((sum - kinetic_in_j) / kinetic_in_j)
}

/// The checked energy split: every term finite and non-negative (kinetic out, contact dissipated and, when coupled,
/// modal stored and modal dissipated), the tolerance finite and positive, and the residual within it on both sides, a
/// shortfall as much as a surplus. Returns the residual.
///
/// # Errors
/// [`HertzRefusal::Tolerance`], [`HertzRefusal::SplitTerm`], [`HertzRefusal::SplitUnreadable`] or
/// [`HertzRefusal::SplitOpen`].
pub fn check_energy_split(kinetic_in_j: f64, outcome: &HertzImpactOutcome, rel_tol: f64) -> Result<f64, HertzRefusal> {
    let rel_tol = check_rel_tol(rel_tol)?;
    let mut terms = vec![("kinetic_out", outcome.kinetic_out_j), ("contact_dissipated", outcome.dissipated_j)];
    if let ModalEnergy::Coupled { stored_j, dissipated_j, .. } = outcome.modal {
        terms.push(("modal_stored", stored_j));
        terms.push(("modal_dissipated", dissipated_j));
    }
    if let Some(&(term, value_j)) = terms.iter().find(|(_, v)| !(v.is_finite() && *v >= 0.0)) {
        return Err(HertzRefusal::SplitTerm { term, value_j });
    }
    let residual = energy_split_residual_typed(kinetic_in_j, outcome)?;
    if residual.abs() > rel_tol {
        return Err(HertzRefusal::SplitOpen { residual, rel_tol });
    }
    Ok(residual)
}

/// Energy split: kinetic_out + dissipated (+ modal) equals kinetic_in within `rel_tol` on both sides; `true` exactly
/// when [`check_energy_split`] admits, so a refused tolerance or a negative term is never `true`.
#[must_use]
pub fn energy_split_closes(kinetic_in_j: f64, outcome: &HertzImpactOutcome, rel_tol: f64) -> bool {
    check_energy_split(kinetic_in_j, outcome, rel_tol).is_ok()
}

/// Production contact path with the struck body's modes driven by the contact: integrate, refuse e > 1, refuse a
/// negative modal term, and require the four-term split (kinetic out, contact dissipated, modal stored, modal
/// dissipated) to close on `kinetic_in` within `rel_tol` on both sides.
///
/// # Errors
/// [`PhysicsError::Domain`] for any refusal above or of [`integrate_hertz_modal_impact`].
pub fn admit_hertz_modal_impact(
    params: HertzImpactParams,
    modes: &[ContactMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    admit_hertz_modal_impact_typed(params, modes, dt_s, energy_rel_tol).map_err(PhysicsError::from)
}

/// [`admit_hertz_modal_impact`] with its refusal as a typed [`HertzRefusal`], end to end.
///
/// # Errors
/// Every refusal of the tolerance, the integrator and the split, typed.
pub fn admit_hertz_modal_impact_typed(
    params: HertzImpactParams,
    modes: &[ContactMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, HertzRefusal> {
    check_rel_tol(energy_rel_tol)?;
    let outcome = integrate_hertz_modal_impact_typed(params, modes, dt_s)?;
    admit_energy_split(params, outcome, energy_rel_tol)
}

/// The two-sided split check both admit paths share.
fn admit_energy_split(
    params: HertzImpactParams,
    outcome: HertzImpactOutcome,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, HertzRefusal> {
    // a NaN tolerance makes `residual.abs() > tol` false for every split, so it would admit any; refused here
    // (17639216), typed, by the stricter check (finite, > 0, at most the Policy cap) before the split is read
    check_rel_tol(energy_rel_tol)?;
    let kinetic_in = half_square(params.mass_kg, params.v_in_m_s);
    check_energy_split(kinetic_in, &outcome, energy_rel_tol)?;
    Ok(outcome)
}

/// Production contact path: integrate impact, refuse e>1, and require the energy split
/// to close within `rel_tol` on both sides, a shortfall as much as a surplus.
///
/// Elastic (χ = 0) paths still require the numeric duration within [`JOHNSON_DURATION_REL_TOL`] of
/// [`johnson_hertz_contact_duration_s`] ([`check_duration_against_johnson`]). A tolerance that is not finite and
/// positive is refused before any integration.
#[must_use]
pub fn admit_hertz_sphere_plane_impact(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    admit_hertz_sphere_plane_impact_typed(params, modal, dt_s, energy_rel_tol).map_err(PhysicsError::from)
}

/// [`admit_hertz_sphere_plane_impact`] with its refusal as a typed [`HertzRefusal`], end to end: the outcome of
/// [`admit_hertz_sphere_plane_impact_witnessed`].
///
/// # Errors
/// Every refusal of the tolerance, the Johnson checks, the integrator and the split, typed.
pub fn admit_hertz_sphere_plane_impact_typed(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, HertzRefusal> {
    admit_hertz_sphere_plane_impact_witnessed(params, modal, dt_s, energy_rel_tol).map(|admitted| admitted.outcome)
}

/// An admitted sphere-plane impact: the outcome and the [`JohnsonFactorChecked`] witness of the factor its Johnson
/// duration used. The witness field is private, so a value exists only where [`check_johnson_factor`] passed on the
/// admit path; dropping that call leaves the admit with nothing to build its `Ok` from.
#[derive(Debug, Clone, Copy)]
pub struct AdmittedSpherePlaneImpact {
    pub outcome: HertzImpactOutcome,
    johnson: JohnsonFactorChecked,
}

impl AdmittedSpherePlaneImpact {
    /// The witness of the factor check the admit passed.
    #[must_use]
    pub fn johnson_factor(&self) -> JohnsonFactorChecked {
        self.johnson
    }
}

/// [`admit_hertz_sphere_plane_impact_typed`] with the factor check's witness in its `Ok` value, against the cited
/// [`JOHNSON_DURATION_FACTOR`].
///
/// # Errors
/// As [`admit_hertz_sphere_plane_impact_against_factor`].
pub fn admit_hertz_sphere_plane_impact_witnessed(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<AdmittedSpherePlaneImpact, HertzRefusal> {
    admit_hertz_sphere_plane_impact_against_factor(params, modal, dt_s, energy_rel_tol, JOHNSON_DURATION_FACTOR)
}

/// The sphere-plane admit against a given cited duration factor: the tolerance, then [`check_johnson_factor`] (whose
/// witness supplies the closed-form duration and the `Ok` value), the integrator, the elastic duration against Johnson
/// and the two-sided split.
///
/// # Errors
/// [`HertzRefusal::JohnsonFactorUnsupported`] for a factor off the beta integral, before any integration; every other
/// refusal of the tolerance, the inputs, the integrator, the duration and the split, typed.
pub fn admit_hertz_sphere_plane_impact_against_factor(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
    energy_rel_tol: f64,
    cited_factor: f64,
) -> Result<AdmittedSpherePlaneImpact, HertzRefusal> {
    check_rel_tol(energy_rel_tol)?;
    let johnson = check_johnson_factor(cited_factor)?;
    let n = hertz_stiffness_n_typed(params.e_star_pa, params.radius_m)?;
    let t_johnson = johnson.contact_duration(params.mass_kg, params.v_in_m_s, n)?.seconds();
    let outcome = integrate_hertz_impact_typed(params, modal, dt_s)?;
    if params.hunt_crossley_chi_s_per_m == 0.0 {
        check_duration_against_johnson(outcome.contact_duration_s, t_johnson)?;
    }
    let outcome = admit_energy_split(params, outcome, energy_rel_tol)?;
    Ok(AdmittedSpherePlaneImpact { outcome, johnson })
}

/// `Ok` when `outcome` carries [`JOHNSON_1985_DURATION_CITATION`], the pin the crate-root surface checks.
///
/// # Errors
/// [`HertzRefusal::CitationDrift`] naming the citation carried.
pub fn check_outcome_citation_pin(outcome: &HertzImpactOutcome) -> Result<(), HertzRefusal> {
    if outcome.johnson_duration_citation == JOHNSON_1985_DURATION_CITATION {
        Ok(())
    } else {
        Err(HertzRefusal::CitationDrift { cited: outcome.johnson_duration_citation })
    }
}

/// The crate-root sphere-plane surface (`crate::hertz_sphere_plane_impact`) with its refusal typed end to end: the
/// typed admit composed with the citation pin, so the time-orchestration keeper reads the same path without the
/// [`PhysicsError`] string between it and the posture.
///
/// The `Ok` value keeps the admit's [`JohnsonFactorChecked`] witness, so the keeper holds the factor check's proof.
///
/// # Errors
/// Every refusal of [`admit_hertz_sphere_plane_impact_witnessed`], and [`HertzRefusal::CitationDrift`].
pub fn hertz_sphere_plane_surface_typed(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
    energy_rel_tol: f64,
) -> Result<AdmittedSpherePlaneImpact, HertzRefusal> {
    let admitted = admit_hertz_sphere_plane_impact_witnessed(params, modal, dt_s, energy_rel_tol)?;
    check_outcome_citation_pin(&admitted.outcome)?;
    Ok(admitted)
}

use crate::solve::dissipation_step::{
    admit, dissipative_unfold, DissipationStepRefuse, DissipativeStep, StepBalance, StepKind,
};
use ordered_float::NotNan;
use umst_gate::core_gate::{core_gate, CoreGateOutcome, ScalarConstitutiveResponse};
use umst_math::solve_combinator::{
    CombinatorRefuse, EnergyBudget, ProblemProgressWindow, ProblemTolerance, StepEnergyMeter, UnfoldStop,
};

/// One explicit [`DissipativeStep`] for Hertz modal impact:
/// state `x = [x_ball, v_ball, q_0, q_dot_0, ..., q_{k-1}, q_dot_{k-1}]`,
/// stored free energy = Hertz contact potential + ball kinetic energy + modal kinetic & strain energies,
/// and dissipation = [`PassivePhi`] over the modal loss dampers.
#[derive(Clone, Debug)]
struct HertzModalStep {
    params: HertzImpactParams,
    n: f64,
    modes: Vec<ContactMode>,
    phi: PassivePhi,
}

impl HertzModalStep {
    /// Construct a validated [`HertzModalStep`] over `params` and `modes`.
    ///
    /// # Errors
    /// Refuses invalid parameters, negative `chi`, or unresolved `omega * dt_s > MODAL_STEP_RESOLUTION`.
    pub fn new(params: HertzImpactParams, modes: &[ContactMode], dt_s: f64) -> Result<Self, HertzRefusal> {
        if modes.is_empty() {
            return Err(HertzRefusal::NoModes);
        }
        let n = hertz_stiffness_n_typed(params.e_star_pa, params.radius_m)?;
        positive_input("m", params.mass_kg)?;
        positive_input("v_in", params.v_in_m_s)?;
        positive_input("dt", dt_s)?;
        if !(params.hunt_crossley_chi_s_per_m.is_finite() && params.hunt_crossley_chi_s_per_m == 0.0) {
            return Err(HertzRefusal::Input {
                what: "chi",
                value: params.hunt_crossley_chi_s_per_m,
            });
        }
        if let Some(omega_dt) = modes.iter().map(|m| m.omega_rad_s * dt_s).find(|w| *w > MODAL_STEP_RESOLUTION) {
            return Err(HertzRefusal::ModalStepUnresolved { omega_dt });
        }
        // State is [x_ball, v_ball, q_0, q_dot_0, ...]; rate of q_k is q_dot_k.
        // PassivePhi::quad evaluates sum w_ij r_i r_j without 1/2, so weight is c_k (matching -dPsi/dt = c_k q_dot_k^2).
        let dim = 2 + 2 * modes.len();
        let mut weights = vec![0.0_f64; dim * dim];
        for (k, mode) in modes.iter().enumerate() {
            let idx = 2 + 2 * k;
            weights[idx * dim + idx] = mode.damping();
        }
        let phi = PassivePhi::quad(dim, &weights)
            .map_err(|_| HertzRefusal::PotentialRefused { what: "modal damper" })?;
        Ok(Self {
            params,
            n,
            modes: modes.to_vec(),
            phi,
        })
    }

    /// Initial state `[INITIAL_COMPRESSION_M, v_in, 0, 0, ...]`.
    #[must_use]
    pub fn initial_state(&self) -> Vec<f64> {
        let mut x = vec![0.0_f64; 2 + 2 * self.modes.len()];
        x[0] = INITIAL_COMPRESSION_M;
        x[1] = self.params.v_in_m_s;
        x
    }
}

impl DissipativeStep for HertzModalStep {
    fn free_energy(&self, x: &[f64]) -> f64 {
        let x_ball = x[0];
        let v_ball = x[1];
        let surface_q: f64 = self
            .modes
            .iter()
            .enumerate()
            .map(|(k, m)| m.shape_at_contact * x[2 + 2 * k])
            .sum();
        let delta = x_ball - surface_q;
        let contact_psi = if delta > 0.0 {
            (f64::from(2) / f64::from(5)) * self.n * delta * delta * delta.sqrt()
        } else {
            0.0
        };
        let kinetic_psi = half_square(self.params.mass_kg, v_ball);
        let modal_psi: f64 = self
            .modes
            .iter()
            .enumerate()
            .map(|(k, m)| {
                let qk = x[2 + 2 * k];
                let vk = x[3 + 2 * k];
                half_square(m.modal_mass_kg, vk) + half_square(m.stiffness(), qk)
            })
            .sum();
        contact_psi + kinetic_psi + modal_psi
    }

    fn dissipation(&self) -> &PassivePhi {
        &self.phi
    }

    fn work(&self, x: &[f64]) -> f64 {
        x.iter().map(|v| 0.0 * v).sum()
    }

    fn kind(&self) -> StepKind {
        StepKind::Explicit
    }

    fn propose(&self, x0: &[f64], tau: f64) -> Result<Vec<f64>, CombinatorRefuse> {
        if x0.len() != 2 + 2 * self.modes.len() {
            return Err(CombinatorRefuse::StepRefused);
        }
        let half = 1.0 / f64::from(2);
        let x_ball = x0[0];
        let v_ball = x0[1];
        let surface_q0: f64 = self
            .modes
            .iter()
            .enumerate()
            .map(|(k, m)| m.shape_at_contact * x0[2 + 2 * k])
            .sum();
        let surface_v0: f64 = self
            .modes
            .iter()
            .enumerate()
            .map(|(k, m)| m.shape_at_contact * x0[3 + 2 * k])
            .sum();
        let delta0 = x_ball - surface_q0;
        let contact_psi = |d: f64| -> f64 {
            if d > 0.0 {
                (f64::from(2) / f64::from(5)) * self.n * d * d * d.sqrt()
            } else {
                0.0
            }
        };
        let psi0 = contact_psi(delta0);
        let mut delta1_est = delta0 + (v_ball - surface_v0) * tau;
        let mut x1 = vec![0.0_f64; x0.len()];
        for _ in 0..4 {
            let f_contact = if (delta1_est - delta0).abs() > f64::EPSILON {
                let psi1 = contact_psi(delta1_est);
                (psi1 - psi0) / (delta1_est - delta0)
            } else {
                contact_force(self.n, half * (delta0 + delta1_est), 0.0, self.params.hunt_crossley_chi_s_per_m)
                    .map_err(|_| CombinatorRefuse::StepRefused)?
            };
            let mut surface_q1 = 0.0_f64;
            for (k, mode) in self.modes.iter().enumerate() {
                let qk = x0[2 + 2 * k];
                let vk = x0[3 + 2 * k];
                let ck = mode.damping();
                let kk = mode.stiffness();
                let mk = mode.modal_mass_kg;
                let denom = mk + half * ck * tau + (half * half) * kk * tau * tau;
                let vk_mid = (mk * vk + half * tau * (mode.shape_at_contact * f_contact - kk * qk)) / denom;
                let vk_next = f64::from(2) * vk_mid - vk;
                let qk_next = qk + vk_mid * tau;
                x1[2 + 2 * k] = qk_next;
                x1[3 + 2 * k] = vk_next;
                surface_q1 += mode.shape_at_contact * qk_next;
            }
            let v_next = v_ball - (f_contact / self.params.mass_kg) * tau;
            let x_next = x_ball + half * (v_ball + v_next) * tau;
            x1[0] = x_next;
            x1[1] = v_next;
            delta1_est = x_next - surface_q1;
        }
        Ok(x1)
    }
}

fn admit_hertz_step_through_core_gate(
    step: &HertzModalStep,
    x0: &[f64],
    x1: &[f64],
    tau: f64,
    tolerance: f64,
) -> Result<StepBalance, Box<DissipationStepRefuse>> {
    admit(step, x0, x1, tau, tolerance).map_err(Box::new)
}

/// Integrate a Hertz modal impact as explicit [`DissipativeStep`]s via [`dissipative_unfold`]
/// under an [`EnergyBudget`], admitting each step through [`core_gate`] and verifying restitution `<= 1`.
///
/// # Errors
/// Boxed [`HertzRefusal`] on invalid inputs, gate refusal, budget exhaustion, or restitution above one.
pub fn integrate_hertz_modal_impact_on_dissipative_step<Meter: StepEnergyMeter>(
    params: HertzImpactParams,
    modes: &[ContactMode],
    dt_s: f64,
    tolerance: f64,
    budget: EnergyBudget,
    meter: &Meter,
) -> Result<(HertzImpactOutcome, Vec<StepBalance>, CoreGateOutcome), Box<HertzRefusal>> {
    let step = HertzModalStep::new(params, modes, dt_s).map_err(Box::new)?;
    let initial = step.initial_state();
    let x1_probe = step
        .propose(&initial, dt_s)
        .map_err(|_| Box::new(HertzRefusal::NoFinalSeparation { steps: 0, contacts: 1 }))?;
    let _first_admitted = admit_hertz_step_through_core_gate(&step, &initial, &x1_probe, dt_s, tolerance)
        .map_err(|_| Box::new(HertzRefusal::NoFinalSeparation { steps: 1, contacts: 1 }))?;
    if !(tolerance.is_finite() && tolerance > 0.0) {
        return Err(Box::new(HertzRefusal::Input { what: "tolerance", value: tolerance }));
    }
    let window = ProblemProgressWindow::from_krylov_restart(8_192)
        .map_err(|_| Box::new(HertzRefusal::Input { what: "tolerance", value: tolerance }))?;
    let prob_tol = ProblemTolerance::from_problem(1.0, tolerance)
        .map_err(|_| Box::new(HertzRefusal::Input { what: "tolerance", value: tolerance }))?;
    let stop = UnfoldStop::new(prob_tol, budget, window, 1.0)
        .map_err(|_| Box::new(HertzRefusal::Input { what: "budget", value: tolerance }))?;
    let parts: [&dyn DissipativeStep; 1] = [&step];
    let converged = dissipative_unfold(
        &parts,
        |x| {
            let x_ball = x[0];
            let v_ball = x[1];
            let surface_q: f64 = modes
                .iter()
                .enumerate()
                .map(|(k, m)| m.shape_at_contact * x[2 + 2 * k])
                .sum();
            let reach: f64 = modes
                .iter()
                .enumerate()
                .map(|(k, m)| {
                    let qk = x[2 + 2 * k];
                    let vk = x[3 + 2 * k];
                    let energy = half_square(m.modal_mass_kg, vk) + half_square(m.stiffness(), qk);
                    m.shape_at_contact.abs() * (f64::from(2) * energy / m.stiffness()).sqrt()
                })
                .sum();
            let delta = x_ball - surface_q;
            let separated = delta <= 0.0 && v_ball <= 0.0 && x_ball <= -RECONTACT_REACH_MARGIN * reach;
            let residual = if separated {
                0.0
            } else {
                let vel_leg = if v_ball > 0.0 {
                    v_ball / params.v_in_m_s
                } else {
                    0.0
                };
                let gap = x_ball + RECONTACT_REACH_MARGIN * reach;
                let gap_leg = if gap > 0.0 { gap } else { 0.0 };
                f64::from(2) * tolerance + vel_leg + gap_leg
            };
            NotNan::new(residual).map_err(|_| CombinatorRefuse::StepRefused)
        },
        initial,
        dt_s,
        tolerance,
        stop,
        meter,
    )
    .map_err(|_| Box::new(HertzRefusal::NoFinalSeparation {
        steps: MAX_CONTACT_STEPS,
        contacts: 1,
    }))?;

    let final_state = converged.value().value();
    let steps = converged.value().steps().to_vec();
    let v_out = outbound_speed(final_state[1]).map_err(Box::new)?;
    let restitution = check_restitution(v_out / params.v_in_m_s).map_err(Box::new)?;
    let kinetic_out = half_square(params.mass_kg, v_out);
    let stored_j: f64 = modes
        .iter()
        .enumerate()
        .map(|(k, m)| {
            let qk = final_state[2 + 2 * k];
            let vk = final_state[3 + 2 * k];
            half_square(m.modal_mass_kg, vk) + half_square(m.stiffness(), qk)
        })
        .sum();
    let modal_dissipated_j: f64 = steps.iter().map(|b| b.dissipated()).sum();
    let outcome = HertzImpactOutcome {
        contact_duration_s: (steps.len() as f64) * dt_s,
        contacts: 1,
        v_out_m_s: v_out,
        kinetic_out_j: kinetic_out,
        dissipated_j: 0.0,
        modal: ModalEnergy::Coupled {
            modes: modes.len(),
            stored_j,
            dissipated_j: modal_dissipated_j,
        },
        restitution,
        johnson_duration_citation: JOHNSON_1985_DURATION_CITATION,
    };

    let total_slack: f64 = steps
        .iter()
        .map(|b| (b.work_in() + b.information() - b.delta_psi() - b.dissipated()) / dt_s)
        .sum();
    let gate_outcome = core_gate(
        &ScalarConstitutiveResponse {
            dissipation: total_slack,
            power_input: 0.0,
        },
        true,
        tolerance,
    );
    if !gate_outcome.is_accepted() {
        return Err(Box::new(HertzRefusal::PotentialRefused {
            what: "cumulative core_gate rejected impact",
        }));
    }
    Ok((outcome, steps, gate_outcome))
}
