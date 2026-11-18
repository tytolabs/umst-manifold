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
//! The sphere meets a rigid plane: the integration carries no modal degree of freedom, so the energy the impact
//! puts into the plate's modes is a typed absence ([`ModalEnergy::NotCoupled`]), never a number invented from the
//! modes' pressure amplitudes.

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalEnergy {
    /// The contact integration has no modal degree of freedom (a rigid plane): the modes given, `modes` of them,
    /// are not driven by the contact force, so no energy is drawn from the impact into them. The coupling needs the
    /// mode shapes at the contact point and the modal masses, which [`ImpactSoundMode`] does not carry (a pressure
    /// amplitude, a frequency and a loss factor).
    NotCoupled { modes: usize },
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
    let phi = PassivePhi::quad(1, &[0.5 * c]).map_err(|e| PhysicsError::Domain {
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
        // the damping force opposes the compression rate on both legs, so its work is c(δ) v² dt in and out
        work_damp += hunt_crossley_dissipation_rate(n, delta, v, chi)? * dt_s;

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

    Ok(HertzImpactOutcome {
        contact_duration_s: t,
        v_out_m_s: v_out,
        kinetic_out_j: kinetic_out,
        dissipated_j: work_damp,
        modal: ModalEnergy::NotCoupled { modes: modal.len() },
        restitution: e,
        johnson_duration_citation: JOHNSON_1985_DURATION_CITATION,
    })
}

/// The relative residual of the energy split, `(kinetic_out + dissipated − kinetic_in) / kinetic_in`: negative for a
/// shortfall, positive for a surplus (the modes take no energy, [`ModalEnergy::NotCoupled`]).
///
/// # Errors
/// [`PhysicsError::Domain`] for a kinetic energy in that is not finite and positive, or a non-finite sum.
pub fn energy_split_residual(kinetic_in_j: f64, outcome: &HertzImpactOutcome) -> Result<f64, PhysicsError> {
    let sum = outcome.kinetic_out_j + outcome.dissipated_j;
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
    // a NaN tolerance makes `residual.abs() > tol` false for every split, so it would admit any; refused here
    if !(energy_rel_tol.is_finite() && energy_rel_tol >= 0.0) {
        return Err(PhysicsError::Domain {
            detail: format!("hertz: energy split tolerance {energy_rel_tol} must be finite and ≥ 0"),
        });
    }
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
    let kinetic_in = 0.5 * params.mass_kg * params.v_in_m_s * params.v_in_m_s;
    let residual = energy_split_residual(kinetic_in, &outcome)?;
    if residual.abs() > energy_rel_tol {
        return Err(PhysicsError::Domain {
            detail: format!(
                "hertz: energy split does not close: out plus dissipated differs from kinetic in by {residual} of it (tolerance {energy_rel_tol})"
            ),
        });
    }
    Ok(outcome)
}
