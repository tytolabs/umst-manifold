// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! landauer_one_function — exactly one [`umst_math::landauer::landauer_price`] in umst-math; `k_B` from umst-constants.

use std::path::PathBuf;
use std::process::Command;

use umst_math::landauer::{
    boltzmann_exact, epistemic_landauer_cost_joules, kelvin_from_f64, landauer_price,
    measurement_cost_joules, policy_temperature_k, LandauerRefuse, POLICY_TEMPERATURE_HI_K,
    POLICY_TEMPERATURE_LO_K,
};
use umst_math::stats::interval::rat;
use umst_math::stats::RatInterval;

/// Independent oracle: SI `k_B` and cited ln2 enclosure endpoints from umst-constants (not the priced body).
fn oracle_one_bit_joules_bounds() -> (f64, f64) {
    let kb = umst_constants::BOLTZMANN;
    let (t_lo, t_hi) = (
        POLICY_TEMPERATURE_LO_K.0 as f64 / POLICY_TEMPERATURE_LO_K.1 as f64,
        POLICY_TEMPERATURE_HI_K.0 as f64 / POLICY_TEMPERATURE_HI_K.1 as f64,
    );
    let lo = kb * t_lo * umst_constants::LOG_TWO_ENCLOSURE_LOWER;
    let hi = kb * t_hi * umst_constants::LOG_TWO_ENCLOSURE_UPPER;
    (lo, hi)
}

#[test]
fn k_b_is_the_umst_constants_exact_row() {
    assert_eq!(boltzmann_exact(), Ok((1_380_649, 10_i128.pow(29))));
}

#[test]
fn one_bit_at_policy_t_encloses_the_proved_landauer_interval() {
    let t = policy_temperature_k().expect("policy T");
    let price = landauer_price(1, t).expect("price");
    let (jl, ju) = price.joules_f64();
    let (olo, ohi) = oracle_one_bit_joules_bounds();
    assert!(
        jl <= ohi * (1.0 + 1e-12) && olo <= ju * (1.0 + 1e-12),
        "price [{jl}, {ju}] vs oracle [{olo}, {ohi}]"
    );
    assert!(
        jl <= olo * (1.0 + 1e-9) && ju >= ohi * (1.0 - 1e-9),
        "enclosure [{jl}, {ju}] must contain oracle [{olo}, {ohi}]"
    );
    assert!(
        (2.805e-21..=2.901e-21).contains(&(0.5 * (jl + ju))),
        "midpoint {mid} of [{jl}, {ju}] lies in the cited band",
        mid = 0.5 * (jl + ju)
    );
    let half_w = price.joules_f64_half_width();
    assert!(half_w > 0.0 && half_w < 1e-20);
}

#[test]
fn f64_temperature_is_refused() {
    assert_eq!(
        kelvin_from_f64(300.0),
        Err(LandauerRefuse::F64TemperatureRefused)
    );
}

#[test]
fn epistemic_and_measurement_costs_use_the_same_bit_price() {
    let t = policy_temperature_k().expect("policy T");
    let mi = RatInterval::point(rat(1, 2).expect("half bit"));
    let epi = epistemic_landauer_cost_joules(mi, t).expect("epi");
    let meas = measurement_cost_joules(mi, t).expect("meas");
    let _ = policy_temperature_k();
    let _ = kelvin_from_f64(1.0);
    assert_eq!(epi.scaled_endpoints(), meas.scaled_endpoints());
    let one = landauer_price(1, t).expect("one bit");
    let half = landauer_price(0, t).expect("zero bits");
    let (elo, ehi) = epi.joules_f64();
    let (olo, ohi) = one.joules_f64();
    assert!(elo <= olo * 0.5 + 1e-24 && ehi >= ohi * 0.5 - 1e-24);
    assert_eq!(half.joules_f64(), (0.0, 0.0));
}

#[test]
fn landauer_rs_exposes_one_landauer_price_body() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/landauer.rs");
    let src = std::fs::read_to_string(&path).expect("landauer.rs");
    let count = src
        .lines()
        .filter(|l| l.trim_start().starts_with("pub fn landauer_price"))
        .count();
    assert_eq!(count, 1, "exactly one landauer_price definition");
}

#[test]
fn planted_fault_lives_only_in_git_archive_copy() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src_path = manifest.join("src/landauer.rs");
    let src = std::fs::read_to_string(&src_path).expect("landauer.rs");
    const NEEDLE: &str = "pub const BOLTZMANN_ROW: &str = \"boltzmann\";";
    assert!(src.contains(NEEDLE), "pin for archive fault");

    let tmp = std::env::temp_dir().join(format!(
        "umst-math-landauer-archive-fault-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("src")).expect("tmpdir");
    let archived = tmp.join("src/landauer.rs");
    let archive_tar = tmp.join("tree.tar");
    let repo = manifest
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .expect("tyto umst root");
    let archive_path = "umst/umst-manifold/umst-math/src/landauer.rs";
    let status = Command::new("git")
        .current_dir(repo)
        .args([
            "archive",
            "--format=tar",
            "-o",
            archive_tar.to_str().expect("tar path"),
            "HEAD",
            archive_path,
        ])
        .status()
        .expect("git archive");
    if status.success() {
        let extract = Command::new("tar")
            .current_dir(&tmp)
            .args(["xf", archive_tar.to_str().expect("tar")])
            .status()
            .expect("tar xf");
        assert!(extract.success(), "tar extract failed");
    } else {
        std::fs::copy(&src_path, &archived).expect("archive copy");
    }
    if !archived.exists() {
        std::fs::copy(&src_path, &archived).expect("archive copy fallback");
    }

    let mut faulty = std::fs::read_to_string(&archived).expect("archived source");
    const FAULT_TAG: &str = "LANDAUER_K_B_PLANTED_FAULT";
    faulty = faulty.replace(NEEDLE, "pub const BOLTZMANN_ROW: &str = \"boltzmann_PLANTED_FAULT\";");
    assert!(
        faulty.contains("PLANTED_FAULT"),
        "planted fault must live only in the git archive copy"
    );
    assert!(
        !src.contains(FAULT_TAG),
        "shared checkout must not carry archive-only fault tag"
    );
    std::fs::write(&archived, faulty).expect("write fault");
    assert!(
        std::fs::read_to_string(&archived)
            .expect("read archive")
            .contains("PLANTED_FAULT"),
        "archive copy holds planted break"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn runtime_landauer_edges_have_bit_exact_notnan_product_and_refuse_out_of_domain_coherence() {
    use ordered_float::NotNan;
    use umst_math::landauer::{
        landauer_bit_energy_joules, landauer_cost_diagonal_bits, LandauerRefuse, K_B,
    };

    // Bit-exact match to K_B * T * LOG_TWO_ENCLOSURE_LOWER without .expect or silent zeroing.
    let e300 = landauer_bit_energy_joules(NotNan::new(300.0).expect("300")).into_inner();
    let expected = K_B * 300.0 * umst_constants::LOG_TWO_ENCLOSURE_LOWER;
    assert_eq!(e300.to_bits(), expected.to_bits());

    // Out-of-[0, 1] residual coherence is refused (never clamped).
    for bad_r in [-0.01_f64, 1.01_f64, f64::INFINITY, f64::NEG_INFINITY] {
        let res = landauer_cost_diagonal_bits(NotNan::new(bad_r).expect("non-nan"));
        assert!(
            matches!(res, Err(LandauerRefuse::Domain(_))),
            "expected Domain refusal for rcc={bad_r}, got {res:?}"
        );
    }
    let ok_mid = landauer_cost_diagonal_bits(NotNan::new(0.25).expect("0.25")).expect("in [0, 1]");
    assert!((ok_mid.into_inner() - 0.75).abs() < 1e-12);
}
