// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Compile-time constants registry for manifold solvers: each row names its value, the evidence it
//! rests on and its typed derivation; migrated rows point at a single Rust `const` or a `umst-math`
//! re-export. THMC reaction-extent floats stay in their solver until cartridge calibration lands.

pub use umst_math::constants::derivation::Derivation;

/// One grounded numerical parameter (pure FP: copy types only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundedConst<T: Copy> {
    pub name: &'static str,
    pub value: T,
    pub evidence: &'static str,
    /// How the value is known, in the umst-math registry's terms (`Theorem`, `Definition`, `Policy`, `Absent`, …).
    /// `None` when the value pins `umst_constants` by code (the formal table row is its derivation) and for a
    /// test fixture literal, which grounds nothing.
    pub derivation: Option<Derivation>,
}

/// Q1-hex f32 PCG lane relative tolerance (SSOT: `hex_elasticity::HEX_PCG_REL_TOL_F32`).
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub const HEX_PCG_REL_TOL_F32_GROUNDED: GroundedConst<f32> = GroundedConst {
    name: "hex_pcg_rel_tol_f32",
    value: crate::physics::hex_elasticity::HEX_PCG_REL_TOL_F32,
    evidence: "src/physics/hex_elasticity.rs — attainable κ·ε floor (arm-A 9×8×2, 2026-06-10)",
    derivation: Some(Derivation::Policy {
        rationale: "stopping rule of the f32 Q1-hex PCG lane: the attainable condition-number times f32 epsilon floor on the arm-A 9x8x2 mesh (2026-06-10); a solver choice, not a property of the material",
    }),
};

/// Q1-hex f64 Striatus lane relative tolerance (SSOT: `hex_elasticity::HEX_PCG_REL_TOL_F64`).
#[cfg(any(
    feature = "topology-density-evolution",
    feature = "mechanics-voigt-cauchy"
))]
pub const HEX_PCG_REL_TOL_F64_GROUNDED: GroundedConst<f32> = GroundedConst {
    name: "hex_pcg_rel_tol_f64",
    value: crate::physics::hex_elasticity::HEX_PCG_REL_TOL_F64,
    evidence: "src/physics/hex_elasticity.rs — re-grounded Striatus lane (2026-06-10)",
    derivation: Some(Derivation::Policy {
        rationale: "stopping rule of the f64 Striatus PCG lane (re-grounded 2026-06-10); a solver choice, not a property of the material",
    }),
};

/// Default bar-network PCG relative tolerance (`MechanicsInnerLoopConfig` default).
pub const DEFAULT_BAR_PCG_REL_TOL: GroundedConst<f32> = GroundedConst {
    name: "mechanics_default_pcg_rel_tol",
    value: 1e-6,
    evidence: "src/physics/time_orchestration.rs MechanicsInnerLoopConfig::default",
    derivation: Some(Derivation::Policy {
        rationale: "default relative residual of the bar-network PCG (MechanicsInnerLoopConfig::default); a solver choice, not a property of the material",
    }),
};

/// Third-octave bands per octave for impact-sound acceptance (`modal_loss::THIRD_OCTAVE_BANDS_PER_OCTAVE`).
pub const THIRD_OCTAVE_BANDS_PER_OCTAVE_GROUNDED: GroundedConst<f64> = GroundedConst {
    name: "third_octave_bands_per_octave",
    value: 3.0,
    evidence: "src/physics/modal_loss.rs THIRD_OCTAVE_BANDS_PER_OCTAVE",
    derivation: Some(Derivation::Policy {
        rationale: "third-octave acceptance band spacing for paddle impact-sound evaluation (PB-B9-MODAL-LOSS, 17 Nov 2026, xmail seq 115); a reporting choice, not a material property",
    }),
};

/// Sixth-octave bands per octave for the default impact-sound signature (`modal_loss::SIXTH_OCTAVE_BANDS_PER_OCTAVE`).
pub const SIXTH_OCTAVE_BANDS_PER_OCTAVE_GROUNDED: GroundedConst<f64> = GroundedConst {
    name: "sixth_octave_bands_per_octave",
    value: 6.0,
    evidence: "src/physics/modal_loss.rs SIXTH_OCTAVE_BANDS_PER_OCTAVE",
    derivation: Some(Derivation::Policy {
        rationale: "sixth-octave default band spacing for paddle impact-sound signature (PB-B9-MODAL-LOSS, 17 Nov 2026, xmail seq 115); a reporting choice, not a material property",
    }),
};

/// Dense monolithic THMC stacked-DOF cap (SSOT: `thmc_residual::THMC_DENSE_NEWTON_MAX_STACKED_DOFS`).
#[cfg(feature = "thmc-coupled")]
pub const THMC_DENSE_NEWTON_MAX_STACKED_DOFS_GROUNDED: GroundedConst<usize> = GroundedConst {
    name: "thmc_dense_newton_max_stacked_dofs",
    value: crate::physics::solvers::THMC_DENSE_NEWTON_MAX_STACKED_DOFS,
    evidence: "src/physics/solvers/thmc_residual.rs post-3394b96",
    derivation: Some(Derivation::Policy {
        rationale: "largest stacked THMC system the dense monolithic Newton factorises; above it the sparse path runs; a memory and time bound, not physics",
    }),
};

/// The notional shrinkage law of the THMC step (`thmc::mc2010_style_notional_shrink_strain`,
/// `thmc::shrink_strain_from_saturation_loss`): its two coefficients, its normalisations and the ranges its inputs are
/// stated on. The binder-liquid ratio it normalises is the w/c of Powers' cement rows (FORMAL-CONSTANTS-POWERS-QHYD).
#[cfg(feature = "thmc-coupled")]
pub mod thmc_shrinkage {
    use super::{Derivation, GroundedConst};

    /// Coefficient of the notional total shrinkage strain at the reference ratio, full reaction, dry exposure and
    /// the reference age (dimensionless).
    pub const NOTIONAL_SHRINK_COEFF: GroundedConst<f32> = GroundedConst {
        name: "thmc_notional_shrink_coeff",
        value: 1.05e-3,
        evidence: "src/physics/solvers/thmc.rs mc2010_style_notional_shrink_strain; order of magnitude of the CEB-FIP MC2010 notional drying and autogenous shrinkage of a bulk binder at the reference w/c of Powers' cement rows",
        derivation: Some(Derivation::Policy {
            rationale: "MC2010-style notional shrinkage scale with no pinned source in the repo; use bounded by the thmc_shrinkage rows NORMALISED_RATIO_RANGE, NOTIONAL_REACTION_EXTENT_RANGE and AGE_ROOT_RANGE about REFERENCE_BINDER_LIQUID_RATIO and REFERENCE_AGE_DAYS. Owner: MANIFOLD-GROUNDEDCONST-DERIVATION-CONNECTIONS-REWORK.",
        }),
    };

    /// Coefficient of the shrinkage strain per unit saturation loss on an exposed facet (dimensionless).
    pub const SATURATION_SHRINK_COEFF: GroundedConst<f32> = GroundedConst {
        name: "thmc_saturation_shrink_coeff",
        value: 1.1e-3,
        evidence: "src/physics/solvers/thmc.rs shrink_strain_from_saturation_loss; the order of magnitude of NOTIONAL_SHRINK_COEFF per unit saturation deficit, at the reference w/c of Powers' cement rows",
        derivation: Some(Derivation::Policy {
            rationale: "Saturation-loss shrinkage scale with no pinned source; use bounded by the thmc_shrinkage rows SATURATION_REACTION_ROOT_RANGE and UNIT_FRACTION_RANGE. Owner: MANIFOLD-GROUNDEDCONST-DERIVATION-CONNECTIONS-REWORK.",
        }),
    };

    /// Binder-liquid ratio the law normalises by (dimensionless).
    pub const REFERENCE_BINDER_LIQUID_RATIO: GroundedConst<f32> = GroundedConst {
        name: "thmc_shrink_reference_binder_liquid_ratio",
        value: 0.4,
        evidence: "src/physics/solvers/thmc.rs; the w/c at which the coefficients are stated, within the range of Powers' cement rows",
        derivation: Some(Derivation::Policy {
            rationale: "normalisation of the shrinkage law: the binder-liquid ratio at which its coefficients are stated; a choice of reference, not a property of a material",
        }),
    };

    /// Exposure age the law normalises by [days].
    pub const REFERENCE_AGE_DAYS: GroundedConst<f32> = GroundedConst {
        name: "thmc_shrink_reference_age_days",
        value: 28.0,
        evidence: "src/physics/solvers/thmc.rs; the conventional 28-day reference age of concrete properties",
        derivation: Some(Derivation::Policy {
            rationale: "normalisation of the shrinkage law's time function at the conventional 28-day reference age; a choice of reference, not a property of a material",
        }),
    };

    /// Per cent per unit fraction, the unit of the ambient relative humidity input.
    pub const PERCENT_PER_UNIT: GroundedConst<f32> = GroundedConst {
        name: "percent_per_unit",
        value: 100.0,
        evidence: "the unit per cent",
        derivation: Some(Derivation::Policy {
            rationale: "the input unit of ambient relative humidity: one hundred per cent per unit fraction",
        }),
    };

    /// The ranges the law's inputs are stated on: an input outside its range is refused, never clamped into it.
    const RANGE_RATIONALE: &str = "the domain the shrinkage law is stated on; an input outside it is a typed refusal of the step";

    /// Binder-liquid ratio over the reference ratio, inclusive bounds.
    pub const NORMALISED_RATIO_RANGE: GroundedConst<[f32; 2]> = GroundedConst {
        name: "thmc_shrink_normalised_ratio_range",
        value: [0.5, 1.2],
        evidence:
            "src/physics/solvers/thmc.rs, the former clamp of the normalised binder-liquid ratio",
        derivation: Some(Derivation::Policy {
            rationale: RANGE_RATIONALE,
        }),
    };

    /// Reaction extent of the notional law, inclusive bounds.
    pub const NOTIONAL_REACTION_EXTENT_RANGE: GroundedConst<[f32; 2]> = GroundedConst {
        name: "thmc_shrink_notional_reaction_extent_range",
        value: [0.1, 1.0],
        evidence: "src/physics/solvers/thmc.rs, the former clamp of the reaction extent of the notional law",
        derivation: Some(Derivation::Policy {
            rationale: RANGE_RATIONALE,
        }),
    };

    /// Square root of the reaction extent in the saturation-loss law, inclusive bounds.
    pub const SATURATION_REACTION_ROOT_RANGE: GroundedConst<[f32; 2]> = GroundedConst {
        name: "thmc_shrink_saturation_reaction_root_range",
        value: [0.2, 1.0],
        evidence: "src/physics/solvers/thmc.rs, the former clamp of the root of the reaction extent in the saturation-loss law",
        derivation: Some(Derivation::Policy {
            rationale: RANGE_RATIONALE,
        }),
    };

    /// Square root of the age over the reference age, inclusive bounds.
    pub const AGE_ROOT_RANGE: GroundedConst<[f32; 2]> = GroundedConst {
        name: "thmc_shrink_age_root_range",
        value: [0.0, 1.5],
        evidence: "src/physics/solvers/thmc.rs, the former clamp of the time function",
        derivation: Some(Derivation::Policy {
            rationale: RANGE_RATIONALE,
        }),
    };

    /// A unit fraction (relative humidity, saturation loss), inclusive bounds.
    pub const UNIT_FRACTION_RANGE: GroundedConst<[f32; 2]> = GroundedConst {
        name: "thmc_shrink_unit_fraction_range",
        value: [0.0, 1.0],
        evidence: "src/physics/solvers/thmc.rs, the former clamps of relative humidity and saturation loss",
        derivation: Some(Derivation::Policy {
            rationale: RANGE_RATIONALE,
        }),
    };
}

/// Boltzmann constant (J/K), SI 2019 exact — re-export from `umst-math` when `math-constants` is on;
/// `umst_math::landauer::K_B` reads the generated formal table (`umst_constants::BOLTZMANN`).
#[cfg(feature = "math-constants")]
pub const K_BOLTZMANN_CODATA: GroundedConst<f64> = GroundedConst {
    name: "k_boltzmann_j_per_k",
    value: umst_math::constants::registry::K_BOLTZMANN_J_PER_K,
    evidence: "umst-math::constants::registry::K_BOLTZMANN_J_PER_K = umst_constants::BOLTZMANN (SI 2019 exact)",
    derivation: None,
};

/// Landauer bit energy at 300 K (J/bit): `k_B T ln 2`, the floor `Constants.SIBridge.landauerBoundSI` fixes
/// (umst-formal; the erase case of the second law with the exact SI `k_B`; Lean, Coq, Agda, Haskell parity).
/// `k_B` is `umst_math::landauer::K_B`, which reads the generated formal table (`umst_constants::BOLTZMANN`).
pub const LANDAUER_BIT_ENERGY_300K_J: GroundedConst<f64> = GroundedConst {
    name: "landauer_bit_energy_300k_j",
    value: umst_math::landauer::K_B * 300.0 * std::f64::consts::LN_2,
    evidence: "Constants.SIBridge.landauerBoundSI (umst-formal): erasing one bit at T costs at least k_B T ln 2 J; evaluated at T = 300 K with k_B = umst_constants::BOLTZMANN",
    derivation: None,
};

/// THMC reaction-extent floats — SSOT in domain cartridge (`material_transition.rs` / `solvers/thmc.rs`).
/// Listed here for `scripts/check_constants.py --check-thmc-todo`; **not** duplicated as registry rows.
pub const THMC_FLOATS_TODO: &[(&str, &str)] = &[
    (
        "HYDRATION_ARRHENIUS_PREFACTOR_S",
        "src/physics/solvers/thmc.rs",
    ),
    (
        "HYDRATION_ACTIVATION_ENERGY_J_PER_MOL",
        "src/physics/solvers/thmc.rs",
    ),
    ("HYDRATION_T_MIN_K", "src/physics/solvers/thmc.rs"),
    ("HYDRATION_T_BOOST_REF_K", "src/physics/solvers/thmc.rs"),
    ("HYDRATION_T_BOOST_PER_K", "src/physics/solvers/thmc.rs"),
    (
        "HYDRATION_EXOTHERMIC_K_PER_ALPHA_RATE",
        "src/physics/solvers/thmc.rs",
    ),
    (
        "UNIVERSAL_GAS_CONSTANT_J_PER_MOL_K",
        "src/physics/solvers/thmc.rs",
    ),
];

/// All migrated row names for `scripts/check_constants.py` (values checked in Rust unit tests).
#[must_use]
#[allow(unused_mut)] // cfg-gated `push` extends the vec when features are on
pub fn migrated_registry_names() -> Vec<&'static str> {
    let mut names = vec![
        DEFAULT_BAR_PCG_REL_TOL.name,
        LANDAUER_BIT_ENERGY_300K_J.name,
        THIRD_OCTAVE_BANDS_PER_OCTAVE_GROUNDED.name,
        SIXTH_OCTAVE_BANDS_PER_OCTAVE_GROUNDED.name,
    ];
    #[cfg(any(
        feature = "topology-density-evolution",
        feature = "mechanics-voigt-cauchy"
    ))]
    {
        names.push(HEX_PCG_REL_TOL_F32_GROUNDED.name);
        names.push(HEX_PCG_REL_TOL_F64_GROUNDED.name);
    }
    #[cfg(feature = "thmc-coupled")]
    names.push(THMC_DENSE_NEWTON_MAX_STACKED_DOFS_GROUNDED.name);
    #[cfg(feature = "math-constants")]
    names.push(K_BOLTZMANN_CODATA.name);
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrated_registry_names_always_include_bar_landauer_and_octave_bands() {
        let names = migrated_registry_names();
        assert!(names.contains(&"mechanics_default_pcg_rel_tol"));
        assert!(names.contains(&"landauer_bit_energy_300k_j"));
        assert!(names.contains(&"third_octave_bands_per_octave"));
        assert!(names.contains(&"sixth_octave_bands_per_octave"));
        assert!(names.len() >= 4);
    }

    #[test]
    fn octave_band_layouts_drive_expected_band_counts() {
        // 300 Hz to 2400 Hz spans 3 octaves: 3 * 3 = 9 third-octave bands, 3 * 6 = 18 sixth-octave bands.
        assert_eq!(
            crate::physics::modal_loss::ImpactSoundBands::third_octave().band_count(),
            9
        );
        assert_eq!(
            crate::physics::modal_loss::ImpactSoundBands::sixth_octave().band_count(),
            18
        );
    }

    #[test]
    fn default_bar_tols_match_orchestration() {
        let d = crate::physics::time_orchestration::MechanicsInnerLoopConfig::default();
        assert_eq!(DEFAULT_BAR_PCG_REL_TOL.value, d.pcg_tolerance);
    }

    /// Stated relative error bound (Policy) of one `f64` route to `k_B · T · ln 2` read in units of
    /// `k_B · T`: the route rounds `k_B`, its `ln 2` literal and at most two products (four unit
    /// roundoffs `2^-53`), and the ratio rounds `k_B · T` and the quotient (two more), so six roundoffs
    /// stay under `2^-50`; `2^-49` also covers the outward rounding of the widening itself.
    const ROUTE_RATIO_RELATIVE_ERROR: f64 = 1.0 / 562_949_953_421_312.0; // 2^-49

    /// The verdict of one route's value `joules` at `temperature_k` against the certified ln 2
    /// enclosure (GATE-LANDAUER-ADMITS-THROUGH-CERTIFIED-LN2): the exact dyadic interval holding
    /// `joules / (k_B · T) · (1 ± 2^-49)` is compared with `[6931471803, 6931471808] / 10^10`.
    /// `Refuse` means no exact value within the route's stated bound is `k_B · T · ln 2`.
    fn route_against_ln2_enclosure(
        joules: f64,
        temperature_k: f64,
    ) -> Result<umst_gate::IntervalVerdict, umst_cartridge_api::IntervalRefuse> {
        use umst_cartridge_api::RatInterval;
        let ratio = joules / (umst_math::landauer::K_B * temperature_k);
        let a = ratio * (1.0 - ROUTE_RATIO_RELATIVE_ERROR);
        let b = ratio * (1.0 + ROUTE_RATIO_RELATIVE_ERROR);
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let value = RatInterval::try_closed(
            RatInterval::enclosing_f64(lo)?.lo(),
            RatInterval::enclosing_f64(hi)?.hi(),
        )?;
        Ok(umst_gate::interval_verdict(
            value,
            umst_gate::certified_ln2_bound()?,
        ))
    }

    /// LANDAUER-300K-ENCLOSED-ACROSS-TARGETS: the registry value, the runtime helper and the umst-math
    /// kernel each lie in the rational enclosure of `k_B · 300 K · ln 2` widened by their stated float
    /// bound, so a target whose rounding differs fails only when a route leaves the enclosure (the
    /// earlier 4-epsilon comparison of two float routes failed on every target once the kernel took the
    /// lower end of the ln 2 enclosure).
    #[test]
    fn landauer_300k_matches_runtime_helper() {
        let t = ordered_float::NotNan::new(AMBIENT_300K).expect("finite");
        let routes = [
            ("registry", LANDAUER_BIT_ENERGY_300K_J.value),
            (
                "runtime_helper",
                crate::constants::landauer_bit_energy_joules(AMBIENT_300K),
            ),
            (
                "umst_math_kernel",
                umst_math::landauer::landauer_bit_energy_joules(t).into_inner(),
            ),
        ];
        for (route, joules) in routes {
            let verdict = route_against_ln2_enclosure(joules, AMBIENT_300K)
                .unwrap_or_else(|e| panic!("{route}: enclosure refused: {e:?}"));
            assert_ne!(
                verdict,
                umst_gate::IntervalVerdict::Refuse,
                "{route}: {joules} J lies outside k_B T ln 2 at 300 K within 2^-49"
            );
        }
    }

    /// The enclosure check is not vacuous: a route one part in 10^9 off `k_B · T · ln 2` (the
    /// bracket's relative width is 7·10^-10) and a route evaluated at 301 K both refuse.
    #[test]
    fn landauer_300k_enclosure_refuses_a_shifted_route() {
        let exact_route = LANDAUER_BIT_ENERGY_300K_J.value;
        let shifted = exact_route * (1.0 + 1.0 / 1_000_000_000.0);
        assert_eq!(
            route_against_ln2_enclosure(shifted, AMBIENT_300K),
            Ok(umst_gate::IntervalVerdict::Refuse)
        );
        assert_eq!(
            route_against_ln2_enclosure(exact_route, 301.0),
            Ok(umst_gate::IntervalVerdict::Refuse)
        );
    }

    /// The 300 K reference temperature of the registry row, from the one ambient reference constant.
    const AMBIENT_300K: f64 = crate::constants::AMBIENT_REFERENCE_TEMPERATURE_K;

    #[cfg(any(
        feature = "topology-density-evolution",
        feature = "mechanics-voigt-cauchy"
    ))]
    #[test]
    fn hex_lane_tols_match_q1_hex() {
        assert_eq!(
            HEX_PCG_REL_TOL_F32_GROUNDED.value,
            crate::physics::hex_elasticity::HEX_PCG_REL_TOL_F32
        );
        assert_eq!(
            HEX_PCG_REL_TOL_F64_GROUNDED.value,
            crate::physics::hex_elasticity::HEX_PCG_REL_TOL_F64
        );
    }
}
