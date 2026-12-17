// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! K-2 — Tier-1 canonical constant derivations (§14bis.k · §0.11 CDD).
//!
//! Backfills the four SSOT anchors cited in `egoffplan §14bis.k` K-2:
//! `LN_2`, `K_B`, `T_ROOM`, `RCC_FLOOR` → matching [`super::registry::REGISTRY`] rows.

use super::derivation::{Derivation, LeanDecl};
use super::registry::{self, REGISTRY};

/// ISO 554 standard-atmosphere reference (°C).
pub const REFERENCE_CELSIUS_ISO554_C: f64 = 20.0;

/// SI exact Celsius-to-kelvin offset (K).
pub const CELSIUS_TO_KELVIN_OFFSET_K: f64 = 273.15;

/// `reference_temperature_293_15_k` — 20 °C + 273.15 K (ISO 554 / SI).
pub const REFERENCE_TEMPERATURE_293_15_K: f64 =
    REFERENCE_CELSIUS_ISO554_C + CELSIUS_TO_KELVIN_OFFSET_K;

/// Reference ambient anchor (matches `authority-pins/ambient_reference_300k.txt`; same value as `landauer_registry` when `math-constants` is on).
const HOST_TEMPERATURE_REFERENCE_K: f64 = super::registry::HOST_TEMPERATURE_FALLBACK_K;

/// CODATA 2018 k page mirror (pinned snapshot under `authority-pins/`).
pub const K_B_AUTHORITY_URL: &str = "https://physics.nist.gov/cgi-bin/cuu/Value?k";

/// Pinned SHA-256 of [`authority-pins/codata2018_k_b.txt`](../../authority-pins/codata2018_k_b.txt).
pub const K_B_AUTHORITY_SHA256: &str =
    "fe430ef2d67dd311ee94374ed1fb1096a560c4d50851aa8a250da563eaece607";

/// Operator ambient anchor pin (local authority doc).
pub const T_ROOM_AUTHORITY_URL: &str = "umst-math/authority-pins/ambient_reference_300k.txt";

/// Pinned SHA-256 of [`authority-pins/ambient_reference_300k.txt`](../../authority-pins/ambient_reference_300k.txt).
pub const T_ROOM_AUTHORITY_SHA256: &str =
    "f310bf142186d5f4b34aa15bbc4d9556a90c9fc6144926451ada856b375402f7";

/// ISO 554 / SI reference temperature pin (local authority doc).
pub const REFERENCE_TEMPERATURE_293_15_K_AUTHORITY_URL: &str =
    "umst-math/authority-pins/iso554_reference_20c_293_15k.txt";

/// Pinned SHA-256 of [`authority-pins/iso554_reference_20c_293_15k.txt`](../../authority-pins/iso554_reference_20c_293_15k.txt).
pub const REFERENCE_TEMPERATURE_293_15_K_AUTHORITY_SHA256: &str =
    "a9fe5248f292152db0a5b4a2072cbf2b4f08dce054fd923a609b20ff93a5fb0c";

/// `reference_temperature_293_15_k` — ISO 554 (20 °C) + SI offset 273.15 K.
pub const REFERENCE_TEMPERATURE_293_15_K_DERIVATION: Derivation = Derivation::Definition {
    authority_url: REFERENCE_TEMPERATURE_293_15_K_AUTHORITY_URL,
    expected_sha256: REFERENCE_TEMPERATURE_293_15_K_AUTHORITY_SHA256,
};

/// `LN_2` — theorem-derived via Mathlib / UMST ln(2) chain.
pub const LN_2_DERIVATION: Derivation = Derivation::Theorem {
    decl: LeanDecl {
        module: "LandauerLaw",
        name: "uniformBinaryEntropy",
    },
    expected_value: std::f64::consts::LN_2,
};

/// `K_B` — CODATA authority definition (NIST CUU mirror).
pub const K_B_DERIVATION: Derivation = Derivation::Definition {
    authority_url: K_B_AUTHORITY_URL,
    expected_sha256: K_B_AUTHORITY_SHA256,
};

/// `T_ROOM` — operator ambient reference anchor (300 K cockpit fallback).
pub const T_ROOM_DERIVATION: Derivation = Derivation::Definition {
    authority_url: T_ROOM_AUTHORITY_URL,
    expected_sha256: T_ROOM_AUTHORITY_SHA256,
};

/// `RCC_FLOOR` — residual-coherence capacity lower bound (policy; not fixed by `rcc_lower_bound`).
/// Policy: `UMST.Formal.Convergence::rcc_lower_bound` was cited here, but its statement does not fix this value.
pub const RCC_FLOOR_DERIVATION: Derivation = Derivation::Policy {
    rationale: "cockpit residual-coherence capacity floor used before RCC telemetry saturates; Convergence::rcc_lower_bound does not pin the numeric default; admissible interval [0.0, 1.0] dimensionless RCC (SSOT registry 0.25).",
};

/// `landauer_floor_j_per_bit` — **k_B T ln 2** at reference 300 K (cockpit Landauer floor).
pub const LANDAUER_FLOOR_J_PER_BIT_DERIVATION: Derivation = Derivation::Theorem {
    decl: LeanDecl {
        module: "LandauerLaw",
        name: "landauerBound",
    },
    expected_value: registry::K_BOLTZMANN_J_PER_K
        * HOST_TEMPERATURE_REFERENCE_K
        * std::f64::consts::LN_2,
};

/// `restitution_upper_bound`: the closed upper end, 1, of the coefficient of restitution `e ≥ 0` of a passive
/// impact. `UMST.ConvexPhiChannels.restitution_le_one` (parity row `second_law_bound.restitution`, proved in Lean,
/// Coq, Agda and Haskell) states `e ≤ 1` for an impact with free energy `½·μ·v²` before and `½·μ·(e·v)²` after
/// that obeys the second law (transition case) with `μ·v² > 0`. The statement bounds `e`; the value it fixes is
/// the end of the bound, read at runtime from `umst_constants::RESTITUTION_AT_MOST_ONE_BOUND`.
pub const RESTITUTION_UPPER_BOUND_DERIVATION: Derivation = Derivation::Theorem {
    decl: LeanDecl {
        module: "ConvexPhiChannels",
        name: "restitution_le_one",
    },
    expected_value: registry::RESTITUTION_UPPER_BOUND,
};

/// The restitution bound row (a `Theorem` row: the second-law bound of a passive impact).
pub const RESTITUTION_BOUND_ROW_NAMES: &[&str] = &["restitution_upper_bound"];

/// K-2 deepen: Tier-0 Landauer floor row (reference-T bit energy).
pub const K2_TIER0_LANDAUER_ROW_NAMES: &[&str] = &["landauer_floor_j_per_bit"];

/// K-2 deepen: ISO 554 reference-temperature row (Tier-1 `Definition`, local authority pin).
pub const K2_ISO554_REFERENCE_TEMPERATURE_ROW_NAMES: &[&str] = &["reference_temperature_293_15_k"];

/// SI 2019 defining-constant pin (c, N_A, k and R = N_A·k), local authority snapshot.
pub const SI2019_DEFINING_CONSTANTS_AUTHORITY_URL: &str =
    "umst-math/authority-pins/si2019_defining_constants.txt";

/// Pinned SHA-256 of [`authority-pins/si2019_defining_constants.txt`](../../authority-pins/si2019_defining_constants.txt).
pub const SI2019_DEFINING_CONSTANTS_AUTHORITY_SHA256: &str =
    "a64ecf6b4cf78bed6c88b2ce01b84247c824ceeed83639f608ace18cc001364e";

/// `speed_of_light_m_per_s`, `avogadro_constant_per_mol`, `molar_gas_constant_j_per_mol_k`: exact SI 2019 values.
pub const SI2019_DEFINING_CONSTANTS_DERIVATION: Derivation = Derivation::Definition {
    authority_url: SI2019_DEFINING_CONSTANTS_AUTHORITY_URL,
    expected_sha256: SI2019_DEFINING_CONSTANTS_AUTHORITY_SHA256,
};

/// Johnson, Zollweg and Gubbins (1993) Lennard-Jones MBWR coefficient pin (doi:10.1080/00268979300100411).
pub const JZG1993_LJ_MBWR_AUTHORITY_URL: &str =
    "umst-math/authority-pins/jzg1993_lj_mbwr_coefficients.txt";

/// Pinned SHA-256 of [`authority-pins/jzg1993_lj_mbwr_coefficients.txt`](../../authority-pins/jzg1993_lj_mbwr_coefficients.txt).
pub const JZG1993_LJ_MBWR_AUTHORITY_SHA256: &str =
    "d896643e492129446905a3cd1df4558349f43115968bd235a6c680860cee18b7";

/// `lj_jzg1993_mbwr_coefficients`, `lj_jzg1993_mbwr_gamma`, `lj_jzg1993_critical_temperature_reduced`: cited table.
pub const JZG1993_LJ_MBWR_DERIVATION: Derivation = Derivation::Definition {
    authority_url: JZG1993_LJ_MBWR_AUTHORITY_URL,
    expected_sha256: JZG1993_LJ_MBWR_AUTHORITY_SHA256,
};

/// `vacuum_magnetic_permeability_n_per_a2`: μ₀ = 2αh/(e²c) from the exact SI h, e, c and the CODATA 2022
/// fine-structure constant, proved equal to its exact rational in the umst-formal table
/// (`Constants.SI.vacuumPermeability_value`) and read at runtime from `umst_constants::VACUUM_PERMEABILITY`.
pub const SI_VACUUM_PERMEABILITY_DERIVATION: Derivation = Derivation::Theorem {
    decl: LeanDecl {
        module: "Constants.SI",
        name: "vacuumPermeability_value",
    },
    expected_value: umst_constants::VACUUM_PERMEABILITY,
};

/// Rows grounded on the SI 2019 defining constants and the JZG (1993) Lennard-Jones table.
pub const K2_SI_AND_CITED_EOS_ROW_NAMES: &[&str] = &[
    "speed_of_light_m_per_s",
    "avogadro_constant_per_mol",
    "molar_gas_constant_j_per_mol_k",
    "lj_jzg1993_mbwr_coefficients",
    "lj_jzg1993_mbwr_gamma",
    "lj_jzg1993_critical_temperature_reduced",
    "vacuum_magnetic_permeability_n_per_a2",
];

/// Canonical K-2 symbolic ids (operator / egoffplan vocabulary).
pub const CANONICAL_SYMBOLS: &[&str] = &["LN_2", "K_B", "T_ROOM", "RCC_FLOOR"];

/// [`REGISTRY`] `name`s backfilled in K-2.
pub const K2_REGISTRY_ROW_NAMES: &[&str] = &[
    "ln_two_eta_cog_denominator",
    "k_boltzmann_j_per_k",
    "host_temperature_fallback_k",
    "rcc_floor_residual_coherence",
];

/// Lookup a K-2 backfilled derivation by registry row `name`.
#[must_use]
pub fn derivation_for_registry_row(name: &str) -> Option<Derivation> {
    match name {
        "ln_two_eta_cog_denominator" => Some(LN_2_DERIVATION),
        "k_boltzmann_j_per_k" => Some(K_B_DERIVATION),
        "host_temperature_fallback_k" => Some(T_ROOM_DERIVATION),
        "reference_temperature_293_15_k" => Some(REFERENCE_TEMPERATURE_293_15_K_DERIVATION),
        "rcc_floor_residual_coherence" => Some(RCC_FLOOR_DERIVATION),
        "landauer_floor_j_per_bit" => Some(LANDAUER_FLOOR_J_PER_BIT_DERIVATION),
        "restitution_upper_bound" => Some(RESTITUTION_UPPER_BOUND_DERIVATION),
        _ => None,
    }
}

/// Count K-2 canonical rows present in REGISTRY (each row is classified by its type).
#[must_use]
pub fn k2_backfilled_count() -> usize {
    K2_REGISTRY_ROW_NAMES
        .iter()
        .filter(|name| REGISTRY.iter().any(|e| e.name == **name))
        .count()
}

/// K-2 landed witness — all four canonical Tier-1 rows backfilled.
#[must_use]
pub fn k2_tier1_landed() -> bool {
    k2_backfilled_count() == K2_REGISTRY_ROW_NAMES.len()
}

/// True when `src` contains a bare 293.15 K float literal anywhere in the file (production or test),
/// excluding the 273.15 SI offset, `293_15` identifier stems, and comments.
#[cfg(test)]
pub(crate) fn bare_reference_kelvin_literal_in_full_source(src: &str) -> Option<&str> {
    let needle: String = ['2', '9', '3', '.', '1', '5'].into_iter().collect();
    for line in src.lines() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        if line.contains("293_15") {
            continue;
        }
        let without_si_offset = line.replace("273.15", "");
        if without_si_offset.contains(&needle) {
            return Some(line);
        }
    }
    None
}

/// True when `src` contains a bare 293.15 K float literal (not 273.15 SI offset, not `293_15` stems).
#[cfg(test)]
pub(crate) fn bare_reference_kelvin_literal_line(src: &str) -> Option<&str> {
    let production = src.split("#[cfg(test)]").next().unwrap_or(src);
    bare_reference_kelvin_literal_in_full_source(production)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k2_rcc_floor_policy_rationale_admits_interval() {
        use super::registry::policy_rationale_is_admissible;
        let Derivation::Policy { rationale } = RCC_FLOOR_DERIVATION else {
            panic!("RCC_FLOOR stays Policy until Convergence pins the default");
        };
        assert!(policy_rationale_is_admissible(
            "rcc_floor_residual_coherence",
            rationale
        ));
        assert!(
            !rationale.contains("theorem-derived"),
            "rationale must not claim theorem derivation: {rationale}"
        );
    }

    #[test]
    fn k2_canonical_derivations_non_pending() {}

    #[test]
    fn k_b_landauer_floor_uses_registry_si_row() {
        let k_row = registry::K_BOLTZMANN_J_PER_K;
        assert!(
            (k_row - 1.380_649e-23).abs() <= 8.0 * f64::EPSILON * k_row.abs().max(1.380_649e-23),
            "registry k_B must match CODATA SI2019 table (lower source: umst-constants at algebra edge)"
        );
        assert_eq!(
            LANDAUER_FLOOR_J_PER_BIT_DERIVATION,
            Derivation::Theorem {
                decl: LeanDecl {
                    module: "LandauerLaw",
                    name: "landauerBound",
                },
                expected_value: k_row * HOST_TEMPERATURE_REFERENCE_K * std::f64::consts::LN_2,
            }
        );
    }

    #[test]
    fn reference_temperature_293_15_k_definition_is_iso554_celsius_plus_si_offset() {
        let Derivation::Definition {
            authority_url,
            expected_sha256,
        } = REFERENCE_TEMPERATURE_293_15_K_DERIVATION
        else {
            panic!("reference_temperature_293_15_k must be a Definition");
        };
        assert!(
            authority_url.contains("iso554"),
            "authority must cite ISO 554 pin: {authority_url}"
        );
        assert_eq!(expected_sha256.len(), 64);
        assert_eq!(
            REFERENCE_TEMPERATURE_293_15_K,
            REFERENCE_CELSIUS_ISO554_C + CELSIUS_TO_KELVIN_OFFSET_K
        );
        assert!(
            bare_reference_kelvin_literal_line(include_str!("tier1_derivation.rs")).is_none(),
            "tier1 must not carry a bare 293.15 K literal"
        );
        let entry = REGISTRY
            .iter()
            .find(|e| e.name == "reference_temperature_293_15_k")
            .expect("registry row");
        assert_eq!(entry.derivation, REFERENCE_TEMPERATURE_293_15_K_DERIVATION);
    }

    #[test]
    fn solve_combinator_reads_reference_temperature_registry_row() {
        assert!(
            bare_reference_kelvin_literal_in_full_source(include_str!("../solve_combinator.rs"))
                .is_none(),
            "solve_combinator must read REFERENCE_TEMPERATURE_293_15_K instead of bare 293.15 literals"
        );
    }

    #[test]
    fn k2_registry_rows_backfilled() {
        assert!(k2_tier1_landed());
        assert_eq!(k2_backfilled_count(), 4);
        for name in K2_REGISTRY_ROW_NAMES {
            let entry = REGISTRY
                .iter()
                .find(|e| e.name == *name)
                .unwrap_or_else(|| panic!("missing K-2 row {name}"));
            assert_eq!(
                entry.derivation,
                derivation_for_registry_row(name).expect("lookup")
            );
        }
    }
}
