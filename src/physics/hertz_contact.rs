// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hertz and Hunt–Crossley sphere-on-plane impact with optional modal coupling.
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
//! Each modal damper is the passive quadratic `φ(q̇) = ½ c_k q̇²`, so the split at separation is
//! `kinetic_in = kinetic_out + contact dissipated + modal stored + modal dissipated`, every term non-negative.
//! The modes the acoustic identification gives ([`ImpactSoundMode`]: a pressure amplitude, a frequency and a loss
//! factor) carry no modal mass and no shape at the contact point; a contact with those modes alone meets a rigid plane
//! and the modal term is the typed absence [`ModalEnergy::NotCoupled`], never a number invented from the amplitudes.
//! [`ContactMode::from_sound_mode`] adds the two missing inputs.

use crate::physics::modal_loss::ImpactSoundMode;
use crate::physics::PhysicsError;
use umst_cartridge_api::convex_phi::PassivePhi;

/// Johnson (1985) Ch. 11 elastic Hertz impact duration coefficient (**Cited**).
///
/// Total contact time `t_c ≈ 2.94 δ_max / v_0` for elastic sphere–plane impact.
pub const JOHNSON_DURATION_FACTOR: f64 = 2.94;

/// Citation pin for the Johnson duration factor (print equation number not yet recorded).
pub const JOHNSON_1985_DURATION_CITATION: &str =
    "Johnson, K. L., Contact Mechanics, Cambridge Univ. Press, 1985, Ch. 11 (Impact); \
     duration factor 2.94 for elastic Hertz sphere impact (t_c = 2.94 δ_max / v_0). \
     Print equation number: Absent until operator desk consult";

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
    let kinetic = half_square(mass_kg, v_in_m_s);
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
        if !(modal_mass_kg.is_finite() && modal_mass_kg > 0.0) {
            return Err(PhysicsError::Domain { detail: format!("hertz: modal mass {modal_mass_kg} must be finite and > 0") });
        }
        if !(omega_rad_s.is_finite() && omega_rad_s > 0.0) {
            return Err(PhysicsError::Domain { detail: format!("hertz: modal frequency {omega_rad_s} must be finite and > 0") });
        }
        if !(eta.is_finite() && eta >= 0.0) {
            return Err(PhysicsError::Domain { detail: format!("hertz: modal loss factor {eta} must be finite and >= 0") });
        }
        if !shape_at_contact.is_finite() {
            return Err(PhysicsError::Domain { detail: "hertz: mode shape at contact must be finite".into() });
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
    pub contact_duration_s: f64,
    pub v_out_m_s: f64,
    pub kinetic_out_j: f64,
    /// Work of the Hunt–Crossley damping force over the whole contact ([`hunt_crossley_dissipation_rate`]).
    pub dissipated_j: f64,
    pub modal: ModalEnergy,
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

/// The Hunt–Crossley dissipation rate `c(δ) v²` [W] with `c(δ) = (3/2) χ n δ^{3/2}` at compression `delta` and
/// compression rate `v`: the rate `v ∂φ/∂v` of the convex potential `φ(v) = ½ c v²`, non-negative on both legs of the
/// contact; zero out of contact.
///
/// # Errors
/// [`PhysicsError::Domain`] for a non-finite or negative rate (a negative χ or stiffness), never clamped.
pub fn hunt_crossley_dissipation_rate(n: f64, delta: f64, v: f64, chi: f64) -> Result<f64, PhysicsError> {
    if delta <= 0.0 {
        return Ok(0.0);
    }
    let c = hunt_crossley_damping_coefficient(hertz_elastic_force(n, delta), chi);
    // φ(v) = ½ c v² as the API's passive quadratic on one rate; its dissipation g·v at v is c v²
    let phi = PassivePhi::quad(1, &[half_of(c)]).map_err(|e| PhysicsError::Domain {
        detail: format!("hertz: Hunt–Crossley potential refused: {e}"),
    })?;
    let rate = phi.dissipation(&[v]).map_err(|e| PhysicsError::Domain {
        detail: format!("hertz: Hunt–Crossley dissipation refused: {e}"),
    })?;
    if !(rate.is_finite() && rate >= 0.0) {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: Hunt–Crossley dissipation rate {rate} is not a finite non-negative power"),
        });
    }
    Ok(rate)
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

fn contact_force(n: f64, delta: f64, v: f64, chi: f64) -> Result<f64, PhysicsError> {
    if delta <= 0.0 {
        return Ok(0.0);
    }
    let f_el = hertz_elastic_force(n, delta);
    let f = f_el + hunt_crossley_damping_coefficient(f_el, chi) * v;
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

/// Numerically integrate Hertz / Hunt–Crossley through one contact against a rigid plane (semi-implicit Euler). The
/// identified sound modes are not driven ([`ModalEnergy::NotCoupled`]); [`integrate_hertz_modal_impact`] couples
/// modes that carry a modal mass and a shape at the contact point.
pub fn integrate_hertz_impact(
    params: HertzImpactParams,
    modal: &[ImpactSoundMode],
    dt_s: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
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
    if modes.is_empty() {
        return Err(PhysicsError::Domain {
            detail: "hertz: a modal impact names at least one mode; a rigid plane is integrate_hertz_impact".into(),
        });
    }
    integrate_contact(params, modes, dt_s)
}

/// The one contact integrator: the ball, the Hertz / Hunt–Crossley contact and the modes `modes` (none for a rigid
/// plane, whose outcome callers retag).
fn integrate_contact(params: HertzImpactParams, modes: &[ContactMode], dt_s: f64) -> Result<HertzImpactOutcome, PhysicsError> {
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
    // each modal damper as the API's passive quadratic φ(q̇) = ½ c_k q̇², built once
    let dampers = modes
        .iter()
        .map(|m| {
            PassivePhi::quad(1, &[half_of(m.damping())]).map_err(|e| PhysicsError::Domain {
                detail: format!("hertz: modal damper refused: {e}"),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let m = params.mass_kg;
    let chi = params.hunt_crossley_chi_s_per_m;
    // ball displacement into the body from first touch, and its velocity
    let mut x_ball = 1e-18_f64;
    let mut v = params.v_in_m_s;
    let mut q = vec![0.0_f64; modes.len()];
    let mut q_dot = vec![0.0_f64; modes.len()];
    let surface = |q: &[f64]| modes.iter().zip(q).map(|(m, qk)| m.shape_at_contact * qk).sum::<f64>();
    let mut delta = x_ball - surface(&q);
    let mut t = 0.0_f64;
    let mut work_damp = 0.0_f64;
    let mut work_modal = 0.0_f64;
    let max_steps = 2_000_000usize;
    let mut separated = false;

    for _ in 0..max_steps {
        let delta_dot = v - surface(&q_dot);
        let f = contact_force(n, delta, delta_dot, chi)?;
        // the damping force opposes the compression rate on both legs, so its work is c(δ) δ̇² dt in and out
        work_damp += hunt_crossley_dissipation_rate(n, delta, delta_dot, chi)? * dt_s;
        for (k, mode) in modes.iter().enumerate() {
            let rate = dampers[k].dissipation(&[q_dot[k]]).map_err(|e| PhysicsError::Domain {
                detail: format!("hertz: modal dissipation refused: {e}"),
            })?;
            work_modal += rate * dt_s;
            let a_k = (mode.shape_at_contact * f - mode.damping() * q_dot[k] - mode.stiffness() * q[k]) / mode.modal_mass_kg;
            q_dot[k] += a_k * dt_s;
            q[k] += q_dot[k] * dt_s;
        }
        v += -f / m * dt_s;
        x_ball += v * dt_s;
        let delta_next = x_ball - surface(&q);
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
            separated = true;
            break;
        }
        delta = delta_next;
        if t > 10.0 {
            return Err(PhysicsError::Domain {
                detail: "hertz: contact duration diverged".into(),
            });
        }
    }
    if !separated {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: no separation within {max_steps} steps of {dt_s} s"),
        });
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

    let kinetic_out = half_square(m, v_out);
    let stored: f64 = modes
        .iter()
        .zip(q.iter().zip(&q_dot))
        .map(|(mode, (qk, vk))| half_square(mode.modal_mass_kg, *vk) + half_square(mode.stiffness(), *qk))
        .sum();

    Ok(HertzImpactOutcome {
        contact_duration_s: t,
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
/// # Errors
/// [`PhysicsError::Domain`] for a kinetic energy in that is not finite and positive, or a non-finite sum.
pub fn energy_split_residual(kinetic_in_j: f64, outcome: &HertzImpactOutcome) -> Result<f64, PhysicsError> {
    let sum = match outcome.modal.taken_j() {
        // a rigid plane: the split has two terms
        None => outcome.kinetic_out_j + outcome.dissipated_j,
        Some(modal) => outcome.kinetic_out_j + outcome.dissipated_j + modal,
    };
    if !(kinetic_in_j.is_finite() && kinetic_in_j > 0.0 && sum.is_finite()) {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: energy split unreadable (kinetic in {kinetic_in_j}, out plus dissipated {sum})"),
        });
    }
    Ok((sum - kinetic_in_j) / kinetic_in_j)
}

/// Energy split: kinetic_out + dissipated equals kinetic_in within `rel_tol` on both sides.
#[must_use]
pub fn energy_split_closes(kinetic_in_j: f64, outcome: &HertzImpactOutcome, rel_tol: f64) -> bool {
    energy_split_residual(kinetic_in_j, outcome).is_ok_and(|r| r.abs() <= rel_tol)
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
    let outcome = integrate_hertz_modal_impact(params, modes, dt_s)?;
    if let ModalEnergy::Coupled { stored_j, dissipated_j, .. } = outcome.modal {
        if !(stored_j.is_finite() && stored_j >= 0.0 && dissipated_j.is_finite() && dissipated_j >= 0.0) {
            return Err(PhysicsError::Domain {
                detail: format!("hertz: modal energy stored {stored_j}, dissipated {dissipated_j} is not finite non-negative"),
            });
        }
    }
    admit_energy_split(params, outcome, energy_rel_tol)
}

/// The two-sided split check both admit paths share.
fn admit_energy_split(
    params: HertzImpactParams,
    outcome: HertzImpactOutcome,
    energy_rel_tol: f64,
) -> Result<HertzImpactOutcome, PhysicsError> {
    // a NaN tolerance makes `residual.abs() > tol` false for every split, so it would admit any; refused here
    if !(energy_rel_tol.is_finite() && energy_rel_tol >= 0.0) {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: energy split tolerance {energy_rel_tol} must be finite and ≥ 0"),
        });
    }
    let kinetic_in = half_square(params.mass_kg, params.v_in_m_s);
    let residual = energy_split_residual(kinetic_in, &outcome)?;
    if residual.abs() > energy_rel_tol {
        return Err(PhysicsError::Domain {
            detail: format!(
                "hertz: energy split does not close: out plus dissipated plus modal differs from kinetic in by {residual} of it (tolerance {energy_rel_tol})"
            ),
        });
    }
    Ok(outcome)
}

/// Production contact path: integrate impact, refuse e>1, and require the energy split
/// to close within `rel_tol` on both sides, a shortfall as much as a surplus.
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
    }
    admit_energy_split(params, outcome, energy_rel_tol)
}
