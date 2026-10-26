// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Combinatorics: gate CSG conjunction (`max` on gate SDFs), geometric FRep union (`min`),
//! and Quilez smooth union (`smooth_union_sdf`; Haskell `SDFGate.smoothUnionSDF`).
//!
//! Gate half-spaces use the outside-positive reading aggregated by [`gate_conjunction`].
//! Inside-negative FRep bodies compose with [`geometric_union`] / [`geometric_intersection`].

// Algebra reference: umst-formal/Haskell/SDFGate.hs (intersectSDF, rUnionSDF, smoothUnionSDF)

/// REGISTRY `manifold_csg_smooth_k_default` — Quilez smoothMin blend (SDFGate.hs).
pub const MANIFOLD_CSG_SMOOTH_K_DEFAULT: f64 = 0.05;
const CSG_SMOOTH_K: f64 = MANIFOLD_CSG_SMOOTH_K_DEFAULT;

/// Gate **conjunction** on scalar gate SDFs: `max(a, b)` (SDFGate `intersectSDF`).
///
/// Used by [`gate_sdf`] to aggregate admissible gate half-spaces (value ≤ 0 admissible).
#[inline]
pub fn gate_conjunction(a: f64, b: f64) -> f64 {
    a.max(b)
}

/// Geometric CSG **union** for inside-negative FRep SDFs: `min(a, b)`.
#[inline]
pub fn geometric_union(a: f64, b: f64) -> f64 {
    a.min(b)
}

/// Geometric CSG **intersection** for inside-negative FRep SDFs: `max(a, b)`.
#[inline]
pub fn geometric_intersection(a: f64, b: f64) -> f64 {
    a.max(b)
}

/// Legacy name for [`gate_conjunction`] (max on gate SDFs — not geometric union).
#[inline]
pub fn hard_union(a: f64, b: f64) -> f64 {
    gate_conjunction(a, b)
}

/// Legacy name for [`geometric_union`] (`min` — not geometric intersection).
#[inline]
pub fn hard_intersection(a: f64, b: f64) -> f64 {
    geometric_union(a, b)
}

/// Quilez polynomial smooth union (`SDFGate.smoothUnionSDF`) with blend parameter `k > 0`.
///
/// As `k → 0^+`, converges to [`geometric_union`] (`min`).
pub fn smooth_union_sdf(a: f64, b: f64, k: f64) -> f64 {
    let k = k.max(1e-12);
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * h * k / 6.0
}

/// Legacy name for [`smooth_union_sdf`].
pub fn smooth_min(a: f64, b: f64, k: f64) -> f64 {
    smooth_union_sdf(a, b, k)
}

/// Default smoothness from REGISTRY (Tier-3 policy placeholder; B-Arc may tune).
pub fn default_smooth_k() -> f64 {
    CSG_SMOOTH_K
}

/// 1D Helmholtz SDF from `umst-formal/Haskell/SDFGate.hs` — `-(q * α)`.
pub fn helmholtz_sdf_1d(alpha: f64, q_hyd: f64) -> f64 {
    -(q_hyd * alpha)
}

/// Constant `∂ψ/∂α` from SDFGate (`helmholtzGradient` = -q_hyd).
pub fn helmholtz_gradient(q_hyd: f64) -> f64 {
    -q_hyd
}

// --- UMST gate SDF (ThermodynamicState product space; sign agrees with SDFGate.hs) ---

/// Heat of complete hydration in J/kg.
///
/// Formal `hydrationHeatDefault` is 450 J/g (`constants.json`, Lean
/// `UMST.Constants.SI.hydrationHeatDefault`). One kilogram is 1000 grams, so
/// the joule-per-kilogram figure is that row times 1000. ψ = −Q_hyd·α is linear
/// in α, so its Hessian is zero and ψ stays convex for α ∈ [0, 1].
pub const Q_HYDRATION_J_PER_KG: f64 = umst_constants::HYDRATION_HEAT_DEFAULT * 1_000.0;
const Q_HYDR: f64 = Q_HYDRATION_J_PER_KG;
/// Mass-jump band (kg/m³) — registry: `gate_mass_tolerance_kg_m3`.
pub const GATE_MASS_TOLERANCE_KG_M3: f64 = 100.0;
const M_TOL: f64 = GATE_MASS_TOLERANCE_KG_M3;

/// `ThermodynamicState` mirror for pure gate SDF only (5 fields, Haskell `UMST.ThermodynamicState`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermoGateState {
    /// ρ kg/m³
    pub density: f64,
    /// ψ J/kg
    pub free_energy: f64,
    /// α
    pub hydration: f64,
    /// f_c MPa
    pub strength: f64,
    /// f_c max MPa
    pub max_strength: f64,
}

/// Build gate state from thermodynamic scalars (`reaction_extent` maps to formal hydration conjunct).
#[must_use]
pub fn thermo_gate_from_reaction_extent(
    density: f64,
    free_energy: f64,
    reaction_extent: f64,
    strength: f64,
    max_strength: f64,
) -> ThermoGateState {
    ThermoGateState {
        density,
        free_energy,
        hydration: reaction_extent,
        strength,
        max_strength,
    }
}

pub fn mass_conservation_sdf(old: &ThermoGateState, new: &ThermoGateState) -> f64 {
    (new.density - old.density).abs() - M_TOL
}

pub fn clausius_duhem_sdf(old: &ThermoGateState, new: &ThermoGateState) -> f64 {
    new.free_energy - old.free_energy
}

/// Clausius–Duhem admissibility conjunct (`Gate.lean`: `new.freeEnergy ≤ old.freeEnergy`).
///
/// Parametric over any scalar ψ (material free energy, clock desync energy, etc.).
#[must_use]
pub fn clausius_duhem_admissible(old_free_energy: f64, new_free_energy: f64) -> bool {
    new_free_energy <= old_free_energy
}

pub fn hydration_irreversibility_sdf(old: &ThermoGateState, new: &ThermoGateState) -> f64 {
    old.hydration - new.hydration
}

pub fn strength_monotonicity_sdf(old: &ThermoGateState, new: &ThermoGateState) -> f64 {
    old.strength - new.strength
}

/// `gateSDF` = `maximum` of the four (SDFGate.gateSDF).
pub fn gate_sdf(old: &ThermoGateState, new: &ThermoGateState) -> f64 {
    gate_conjunction(
        mass_conservation_sdf(old, new),
        gate_conjunction(
            clausius_duhem_sdf(old, new),
            gate_conjunction(
                hydration_irreversibility_sdf(old, new),
                strength_monotonicity_sdf(old, new),
            ),
        ),
    )
}

/// `helmholtzSDF` at α with canonical `Q_hyd` from `UMST.qHydration`.
pub fn umst_helmholtz_sdf(alpha: f64) -> f64 {
    helmholtz_sdf_1d(alpha, Q_HYDR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_associates_three() {
        let a: f64 = 0.1;
        let b: f64 = 0.2;
        let c: f64 = 0.15;
        let u1 = gate_conjunction(a, gate_conjunction(b, c));
        let u2 = gate_conjunction(gate_conjunction(a, b), c);
        assert!(
            (u1 - u2).abs() < 1e-15,
            "I2 monoid: associativity of max on f64"
        );
    }
}
