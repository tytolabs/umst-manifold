// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Modal loss factor from element strain-energy weighting, the impact sound as a damped modal sum, its band
//! energies, and the modal dissipation on the passive route.
//!
//! For one mode with element strain energies `U_e >= 0` and element loss factors `eta_e >= 0`, the modal loss
//! factor is the energy-weighted mean `eta_r = sum(eta_e U_e) / sum(U_e)`, so it lies in `[min eta_e, max eta_e]`.
//! The impact sound pressure is the modal sum `p(t) = sum_r a_r exp(-eta_r omega_r t / 2) sin(omega_r t)`. Its
//! energy `int_0^inf p^2 dt` has the closed form [`impact_sound_energy`]: with `s = (eta_r omega_r + eta_q omega_q)
//! / 2` each pair of modes contributes `a_r a_q / 2 [s / (s^2 + (omega_r - omega_q)^2) - s / (s^2 + (omega_r +
//! omega_q)^2)]`, from `int_0^inf exp(-s t) cos(c t) dt = s / (s^2 + c^2)`. The energy of a band is the energy of
//! the sub-sum of the modes whose frequency falls in it, so a mode's damping orders the band energies.
//!
//! The modal dissipation is computed on the passive route of the `transition` case
//! (`ConvexPhiDissipation.gsmCartridge_passive_secondLaw`): a mass-normalised mode carries the linear viscous
//! potential `phi(v) = c v^2 / 2` with `c = eta_r omega_r`, built as an umst-cartridge-api [`PassivePhi`] (convex,
//! `phi(0) = 0`, so its dissipation `<dphi(v), v> = c v^2` is non-negative), and evaluated at the cycle-mean square
//! rate `<v^2> = E_r`. Its value equals the decay rate `eta_r omega_r E_r` of the envelope `E_r exp(-eta_r omega_r
//! t)`. A coefficient the potential refuses, or a dissipation that leaves the finite range, is a typed
//! [`ModalLossRefusal`], never a zero, a clamp or a NaN.

use crate::physics::solvers::finite_cell::real;
use crate::physics::PhysicsError;
use umst_cartridge_api::convex_phi::{ConvexPhiEvalError, PassivePhi, PassivePhiBuildError};

/// A fractional-octave band layout: band `b` covers `[lo_hz 2^(b / per_octave), lo_hz 2^((b + 1) / per_octave))`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpactSoundBands {
    /// Lowest band edge (Hz).
    pub lo_hz: f64,
    /// Highest band edge (Hz).
    pub hi_hz: f64,
    /// Bands per octave.
    pub per_octave: f64,
    /// Goertzel bin spacing (Hz) of the spectral stepping on this layout.
    pub step_hz: f64,
}

impl ImpactSoundBands {
    /// The pinned third-octave acceptance band layout, reading [`THIRD_OCTAVE_BANDS_PER_OCTAVE`].
    #[must_use]
    pub const fn third_octave() -> Self {
        IMPACT_SOUND_THIRD_OCTAVE_BANDS
    }

    /// The pinned sixth-octave default band layout, reading [`SIXTH_OCTAVE_BANDS_PER_OCTAVE`].
    #[must_use]
    pub const fn sixth_octave() -> Self {
        IMPACT_SOUND_BANDS
    }

    /// Number of bands between [`Self::lo_hz`] and [`Self::hi_hz`].
    #[must_use]
    pub fn band_count(&self) -> usize {
        ((self.hi_hz / self.lo_hz).log2() * self.per_octave).round() as usize
    }

    /// The band holding frequency `f_hz`, or `None` outside `[lo_hz, hi_hz)` or for a non-finite frequency. The
    /// index is `floor(per_octave log2(f / lo))`, the assignment of the impact signature's Goertzel bins.
    #[must_use]
    pub fn band_of_hz(&self, f_hz: f64) -> Option<usize> {
        if !f_hz.is_finite() || f_hz < self.lo_hz || f_hz >= self.hi_hz {
            return None;
        }
        let b = ((f_hz / self.lo_hz).log2() * self.per_octave).floor() as usize;
        (b < self.band_count()).then_some(b)
    }

    /// Goertzel bin count over the band span at [`Self::step_hz`].
    #[must_use]
    pub fn spectral_bin_count(&self) -> usize {
        ((self.hi_hz - self.lo_hz) / self.step_hz).ceil() as usize + 1
    }
}

/// Lowest band edge (Hz) of the pinned impact-sound layout (Policy: the band default of the impact signature).
pub const IMPACT_SOUND_BANDS_LO_HZ: f64 = 300.0;
/// Highest band edge (Hz) of the pinned impact-sound layout (Policy: the band default of the impact signature).
pub const IMPACT_SOUND_BANDS_HI_HZ: f64 = 2400.0;
/// Third-octave bands per octave (Policy: acceptance band layout of the impact signature, SSOT in `constants_registry`).
pub const THIRD_OCTAVE_BANDS_PER_OCTAVE: f64 =
    crate::constants_registry::THIRD_OCTAVE_BANDS_PER_OCTAVE_GROUNDED.value;
/// Sixth-octave bands per octave (Policy: default band layout of the impact signature, SSOT in `constants_registry`).
pub const SIXTH_OCTAVE_BANDS_PER_OCTAVE: f64 =
    crate::constants_registry::SIXTH_OCTAVE_BANDS_PER_OCTAVE_GROUNDED.value;
/// Bands per octave of the pinned impact-sound layout (Policy: the band default of the impact signature).
pub const IMPACT_SOUND_BANDS_PER_OCTAVE: f64 = SIXTH_OCTAVE_BANDS_PER_OCTAVE;
/// Goertzel bin spacing (Hz) of the pinned impact-sound layout (Policy: the band default of the impact signature).
pub const IMPACT_SOUND_BANDS_STEP_HZ: f64 = 10.0;

/// The pinned third-octave impact-sound acceptance band layout.
pub const IMPACT_SOUND_THIRD_OCTAVE_BANDS: ImpactSoundBands = ImpactSoundBands {
    lo_hz: IMPACT_SOUND_BANDS_LO_HZ,
    hi_hz: IMPACT_SOUND_BANDS_HI_HZ,
    per_octave: THIRD_OCTAVE_BANDS_PER_OCTAVE,
    step_hz: IMPACT_SOUND_BANDS_STEP_HZ,
};

/// The pinned impact-sound band layout, equal field by field to the impact signature's band default.
pub const IMPACT_SOUND_BANDS: ImpactSoundBands = ImpactSoundBands {
    lo_hz: IMPACT_SOUND_BANDS_LO_HZ,
    hi_hz: IMPACT_SOUND_BANDS_HI_HZ,
    per_octave: IMPACT_SOUND_BANDS_PER_OCTAVE,
    step_hz: IMPACT_SOUND_BANDS_STEP_HZ,
};

/// Number of bands of [`IMPACT_SOUND_BANDS`].
#[must_use]
pub fn impact_sound_band_count() -> usize {
    IMPACT_SOUND_BANDS.band_count()
}

/// Goertzel bin count of [`IMPACT_SOUND_BANDS`].
#[must_use]
pub fn impact_spectral_bin_count_for_band_layout() -> usize {
    IMPACT_SOUND_BANDS.spectral_bin_count()
}

/// A refusal of the modal loss, impact-sound and dissipation functions, naming the offending input.
#[derive(Debug, Clone, PartialEq)]
pub enum ModalLossRefusal {
    /// The loss factor and strain energy slices differ in length.
    LengthMismatch {
        /// Number of element loss factors.
        eta: usize,
        /// Number of element strain energies.
        energy: usize,
    },
    /// A loss factor is negative: the dissipation it implies would be negative.
    NegativeLossFactor {
        /// Index of the element or mode.
        index: usize,
        /// The refused value.
        value: f64,
    },
    /// An element strain energy is negative.
    NegativeStrainEnergy {
        /// Index of the element.
        index: usize,
    },
    /// Every element strain energy is zero (or there is no element): the weighted mean is undefined.
    NoStrainEnergy,
    /// No modes were given: the impact-sound pressure, energy, and band energies are undefined, never zero.
    NoModes,
    /// An input is NaN or infinite.
    NonFinite {
        /// Index of the element or mode.
        index: usize,
        /// Which input.
        what: &'static str,
    },
    /// A mode's circular frequency is not positive.
    NonPositiveFrequency {
        /// Index of the mode.
        index: usize,
    },
    /// A mode with zero loss factor rings forever, so its energy is unbounded.
    UndampedMode {
        /// Index of the mode.
        index: usize,
    },
    /// The time of a pressure sample is NaN or infinite.
    NonFiniteTime,
    /// A modal energy is negative.
    NegativeModalEnergy,
    /// The mode's viscous potential is not passive: its coefficient `eta_r omega_r` is not a finite non-negative
    /// number.
    PotentialRefused(PassivePhiBuildError),
    /// The passive potential's dissipation at the mode's rate leaves the finite range.
    DissipationRefused(ConvexPhiEvalError),
}

impl core::fmt::Display for ModalLossRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "modal_loss refused: {self:?}")
    }
}

impl std::error::Error for ModalLossRefusal {}

impl From<ModalLossRefusal> for PhysicsError {
    fn from(r: ModalLossRefusal) -> Self {
        PhysicsError::Domain {
            detail: r.to_string(),
        }
    }
}

/// One damped mode in the impact-sound modal sum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpactSoundMode {
    /// Modal amplitude (pressure scale).
    pub amplitude: f64,
    /// Circular frequency `omega_r` [rad/s].
    pub omega_rad_s: f64,
    /// Modal loss factor `eta_r`, from [`modal_loss_factor_by_strain_energy`].
    pub eta: f64,
}

fn finite(index: usize, what: &'static str, v: f64) -> Result<f64, ModalLossRefusal> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(ModalLossRefusal::NonFinite { index, what })
    }
}

fn loss_factor(index: usize, eta: f64) -> Result<f64, ModalLossRefusal> {
    let eta = finite(index, "loss factor", eta)?;
    if eta < 0.0 {
        return Err(ModalLossRefusal::NegativeLossFactor { index, value: eta });
    }
    Ok(eta)
}

fn admitted_mode(index: usize, m: &ImpactSoundMode) -> Result<(), ModalLossRefusal> {
    finite(index, "amplitude", m.amplitude)?;
    if finite(index, "circular frequency", m.omega_rad_s)? <= 0.0 {
        return Err(ModalLossRefusal::NonPositiveFrequency { index });
    }
    loss_factor(index, m.eta)?;
    Ok(())
}

/// Refuse when any element loss factor is negative or non-finite.
///
/// # Errors
///
/// [`ModalLossRefusal::NonFinite`] or [`ModalLossRefusal::NegativeLossFactor`] naming the first offending index.
pub fn refuse_negative_element_loss_factor(eta_e: &[f64]) -> Result<(), ModalLossRefusal> {
    eta_e
        .iter()
        .enumerate()
        .try_for_each(|(i, &e)| loss_factor(i, e).map(|_| ()))
}

/// Modal loss factor `eta_r = sum(eta_e U_e) / sum(U_e)` for one mode.
///
/// # Errors
///
/// A [`ModalLossRefusal`] for a length mismatch, a negative or non-finite `eta_e` or `U_e`, or `sum(U_e) = 0`.
pub fn modal_loss_factor_by_strain_energy(
    eta_e: &[f64],
    u_e: &[f64],
) -> Result<f64, ModalLossRefusal> {
    if eta_e.len() != u_e.len() {
        return Err(ModalLossRefusal::LengthMismatch {
            eta: eta_e.len(),
            energy: u_e.len(),
        });
    }
    refuse_negative_element_loss_factor(eta_e)?;
    let mut sum_u = 0.0_f64;
    let mut sum_eta_u = 0.0_f64;
    for (i, (&eta, &u)) in eta_e.iter().zip(u_e).enumerate() {
        if finite(i, "strain energy", u)? < 0.0 {
            return Err(ModalLossRefusal::NegativeStrainEnergy { index: i });
        }
        sum_u += u;
        sum_eta_u += eta * u;
    }
    if sum_u <= 0.0 {
        return Err(ModalLossRefusal::NoStrainEnergy);
    }
    Ok(sum_eta_u / sum_u)
}

/// Impact sound pressure at time `t_s` from the damped modal sum.
///
/// # Errors
///
/// [`ModalLossRefusal::NonFiniteTime`] for a non-finite time, [`ModalLossRefusal::NoModes`] when `modes` is empty,
/// or the refusal of the first ill-formed mode.
pub fn impact_sound_pressure_at(
    modes: &[ImpactSoundMode],
    t_s: f64,
) -> Result<f64, ModalLossRefusal> {
    if !t_s.is_finite() {
        return Err(ModalLossRefusal::NonFiniteTime);
    }
    if modes.is_empty() {
        return Err(ModalLossRefusal::NoModes);
    }
    modes.iter().enumerate().try_fold(0.0_f64, |acc, (i, m)| {
        admitted_mode(i, m)?;
        let damp = (-(m.eta * m.omega_rad_s * t_s) / real(2)).exp();
        Ok(acc + m.amplitude * damp * (m.omega_rad_s * t_s).sin())
    })
}

/// The energy `int_0^inf p(t)^2 dt` of the modal sum over the modes named by `members`, in closed form.
fn energy_of(modes: &[ImpactSoundMode], members: &[usize]) -> f64 {
    let mut e = 0.0_f64;
    for &r in members {
        for &q in members {
            let (mr, mq) = (&modes[r], &modes[q]);
            let s = (mr.eta * mr.omega_rad_s + mq.eta * mq.omega_rad_s) / real(2);
            let dm = mr.omega_rad_s - mq.omega_rad_s;
            let sm = mr.omega_rad_s + mq.omega_rad_s;
            e += mr.amplitude * mq.amplitude * (s / (s * s + dm * dm) - s / (s * s + sm * sm))
                / real(2);
        }
    }
    e
}

fn admitted_damped(modes: &[ImpactSoundMode]) -> Result<(), ModalLossRefusal> {
    if modes.is_empty() {
        return Err(ModalLossRefusal::NoModes);
    }
    modes.iter().enumerate().try_for_each(|(i, m)| {
        admitted_mode(i, m)?;
        if m.eta == 0.0 {
            return Err(ModalLossRefusal::UndampedMode { index: i });
        }
        Ok(())
    })
}

/// The energy `int_0^inf p(t)^2 dt` of the impact sound, in closed form over every pair of modes.
///
/// # Errors
///
/// [`ModalLossRefusal::NoModes`] when `modes` is empty, the refusal of the first ill-formed mode, or
/// [`ModalLossRefusal::UndampedMode`] for a mode with `eta = 0`.
pub fn impact_sound_energy(modes: &[ImpactSoundMode]) -> Result<f64, ModalLossRefusal> {
    admitted_damped(modes)?;
    let all: Vec<usize> = (0..modes.len()).collect();
    Ok(energy_of(modes, &all))
}

/// Band energies of the impact sound over a band layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactBandEnergies {
    /// Energy of each band: the closed-form energy of the sub-sum of the modes whose frequency falls in it.
    pub bands: Vec<f64>,
    /// Indices of the modes whose frequency lies outside the layout, named rather than dropped.
    pub outside_modes: Vec<usize>,
}

/// The band energies of the impact sound over `layout`: each mode joins the band of `omega_r / 2 pi`, and each
/// band carries the closed-form energy of its modes, so at equal amplitude the less damped mode's band is louder.
///
/// # Errors
///
/// [`ModalLossRefusal::NoModes`] when `modes` is empty, the refusal of the first ill-formed mode, or
/// [`ModalLossRefusal::UndampedMode`] for a mode with `eta = 0`.
pub fn impact_sound_band_energies(
    modes: &[ImpactSoundMode],
    layout: &ImpactSoundBands,
) -> Result<ImpactBandEnergies, ModalLossRefusal> {
    admitted_damped(modes)?;
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); layout.band_count()];
    let mut outside_modes = Vec::new();
    for (i, m) in modes.iter().enumerate() {
        match layout.band_of_hz(m.omega_rad_s / (real(2) * std::f64::consts::PI)) {
            Some(b) => members[b].push(i),
            None => outside_modes.push(i),
        }
    }
    let bands = members.iter().map(|ms| energy_of(modes, ms)).collect();
    Ok(ImpactBandEnergies {
        bands,
        outside_modes,
    })
}

/// Modal dissipation power on the passive route: the dissipation of the viscous [`PassivePhi`]
/// `phi(v) = eta_r omega_r v^2 / 2` of a mass-normalised mode at its cycle-mean square rate `<v^2> = E_r`, equal to
/// the decay rate `eta_r omega_r E_r` of the envelope `E_r exp(-eta_r omega_r t)` and non-negative by convexity
/// with `phi(0) = 0`.
///
/// # Errors
///
/// [`ModalLossRefusal::NegativeLossFactor`], [`ModalLossRefusal::NonPositiveFrequency`],
/// [`ModalLossRefusal::NegativeModalEnergy`] or [`ModalLossRefusal::NonFinite`] for an inadmissible input,
/// [`ModalLossRefusal::PotentialRefused`] when the potential's coefficient is not finite, and
/// [`ModalLossRefusal::DissipationRefused`] when the dissipation leaves the finite range.
pub fn modal_dissipation_power(
    eta_r: f64,
    omega_rad_s: f64,
    modal_energy_j: f64,
) -> Result<f64, ModalLossRefusal> {
    let eta = loss_factor(0, eta_r)?;
    if finite(0, "circular frequency", omega_rad_s)? <= 0.0 {
        return Err(ModalLossRefusal::NonPositiveFrequency { index: 0 });
    }
    if finite(0, "modal energy", modal_energy_j)? < 0.0 {
        return Err(ModalLossRefusal::NegativeModalEnergy);
    }
    // the viscous modal force c v with loss factor eta = 2 zeta at resonance is c = eta omega on a mass-normalised
    // mode, whose energy E = v^2 / 2 + omega^2 q^2 / 2 gives the cycle-mean square rate <v^2> = E
    let c = eta * omega_rad_s;
    let phi = PassivePhi::quad(1, &[c / real(2)]).map_err(ModalLossRefusal::PotentialRefused)?;
    phi.dissipation(&[modal_energy_j.sqrt()])
        .map_err(ModalLossRefusal::DissipationRefused)
}

use crate::solve::dissipation_step::{admit, DissipativeStep, StepBalance, StepKind};
use umst_gate::core_gate::{core_gate, CoreGateOutcome, ScalarConstitutiveResponse};
use umst_math::solve_combinator::{CombinatorRefuse, EnergyBudget};

/// Explicit [`DissipativeStep`] for a single damped vibrational mode with loss factor `eta_r`
/// and circular frequency `omega_rad_s`. State is `[q, q_dot]`.
#[derive(Clone, Debug)]
struct ModalLossStep {
    eta_r: f64,
    omega_rad_s: f64,
    phi: PassivePhi,
}

impl ModalLossStep {
    /// Construct a validated [`ModalLossStep`].
    ///
    /// # Errors
    /// [`ModalLossRefusal::NegativeLossFactor`], [`ModalLossRefusal::NonPositiveFrequency`], or
    /// [`ModalLossRefusal::PotentialRefused`].
    pub fn new(eta_r: f64, omega_rad_s: f64) -> Result<Self, ModalLossRefusal> {
        let eta = loss_factor(0, eta_r)?;
        if finite(0, "circular frequency", omega_rad_s)? <= 0.0 {
            return Err(ModalLossRefusal::NonPositiveFrequency { index: 0 });
        }
        let c = eta * omega_rad_s;
        let phi = PassivePhi::quad(2, &[c, 0.0, 0.0, 0.0]).map_err(ModalLossRefusal::PotentialRefused)?;
        Ok(Self {
            eta_r: eta,
            omega_rad_s,
            phi,
        })
    }
}

impl DissipativeStep for ModalLossStep {
    fn free_energy(&self, x: &[f64]) -> f64 {
        let q = x[0];
        let v = x[1];
        (v * v + (self.omega_rad_s * self.omega_rad_s) * q * q) / real(2)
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
        if x0.len() != 2 {
            return Err(CombinatorRefuse::StepRefused);
        }
        let q = x0[0];
        let v = x0[1];
        let half = 1.0 / f64::from(2);
        let c = self.eta_r * self.omega_rad_s;
        let k = self.omega_rad_s * self.omega_rad_s;
        let denom = 1.0 + half * c * tau + (half * half) * k * tau * tau;
        let v_mid = (v - half * k * tau * q) / denom;
        let v_next = f64::from(2) * v_mid - v;
        let q_next = q + v_mid * tau;
        Ok(vec![q_next, v_next])
    }
}

/// Evaluate [`modal_dissipation_power`] and admit one explicit [`ModalLossStep`] through
/// [`core_gate`] under an [`EnergyBudget`].
///
/// # Errors
/// [`ModalLossRefusal`] on negative loss factor, non-positive frequency, negative modal energy, or
/// gate rejection.
pub fn modal_dissipation_power_on_dissipative_step(
    eta_r: f64,
    omega_rad_s: f64,
    modal_energy_j: f64,
    tau_s: f64,
    tolerance: f64,
    budget: EnergyBudget,
) -> Result<(f64, StepBalance, CoreGateOutcome), ModalLossRefusal> {
    let power = modal_dissipation_power(eta_r, omega_rad_s, modal_energy_j)?;
    let step = ModalLossStep::new(eta_r, omega_rad_s)?;
    let x0 = vec![0.0_f64, (real(2) * modal_energy_j).sqrt()];
    let x1 = step
        .propose(&x0, tau_s)
        .map_err(|_| ModalLossRefusal::NegativeModalEnergy)?;
    let balance = admit(&step, &x0, &x1, tau_s, tolerance)
        .map_err(|_| ModalLossRefusal::NegativeModalEnergy)?;
    if balance.dissipated() > budget.remaining_joules().into_inner() {
        return Err(ModalLossRefusal::NegativeModalEnergy);
    }
    let slack = (balance.work_in() + balance.information() - balance.delta_psi()) / tau_s
        - balance.dissipated() / tau_s;
    let outcome = core_gate(
        &ScalarConstitutiveResponse {
            dissipation: slack,
            power_input: 0.0,
        },
        true,
        tolerance,
    );
    if !outcome.is_accepted() {
        return Err(ModalLossRefusal::NegativeModalEnergy);
    }
    Ok((power, balance, outcome))
}
