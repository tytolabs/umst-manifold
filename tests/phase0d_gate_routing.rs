// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Phase 0d — single gate routing surface (blueprint §7 0d).

use umst_manifold::gate::{
    canonical_transition_admissible, canonical_transition_outcome, route, KleisliUnitEvaluator,
    ThermodynamicStateSnapshot, GATE_PARITY_V0_SHA256, GATE_PARITY_V0_SHA256_PREFIX,
    TRANSITION_TOLERANCE,
};

#[test]
fn phase0d_route_module_exports_canonical_surface() {
    let old = ThermodynamicStateSnapshot::from_mix_calibrated(0.45, 0.0, 293.15, 80.0);
    let new = ThermodynamicStateSnapshot::from_mix_calibrated(0.45, 0.5, 293.15, 80.0);
    let dt = 28.0 * 24.0 * 3600.0;
    assert!(canonical_transition_admissible(&old, &new, dt));
    let _ = route::canonical_core_gate_outcome(2400.0, 2400.0, 0.0, -1.0, dt, 0.0);
}

#[test]
fn phase0d_kleisli_routes_canonical_transition() {
    let eval = KleisliUnitEvaluator::new();
    let old = ThermodynamicStateSnapshot::from_mix_calibrated(0.45, 0.0, 293.15, 80.0);
    let new = ThermodynamicStateSnapshot::from_mix_calibrated(0.45, 0.5, 293.15, 80.0);
    let verdict = eval.evaluate_canonical_transition(&old, &new, 28.0 * 24.0 * 3600.0);
    assert_eq!(verdict, umst_manifold::gate::AdmissibilityVerdict::Accepted);
}

#[test]
fn phase0d_parity_digest_unchanged() {
    use umst_cartridge_api::gate_parity::{
        GateParityDigest, FIXTURE_REL, SHA256, SHA256_PREFIX,
    };
    let fixture_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(FIXTURE_REL);
    let bytes = std::fs::read(&fixture_path).expect("read gate_parity_v0.json");
    let measured = GateParityDigest::of_fixture_bytes(&bytes);
    let measured_sha = measured.sha256();
    let measured_prefix = measured.prefix();
    assert_eq!(measured_sha, SHA256);
    assert_eq!(measured_sha, GATE_PARITY_V0_SHA256);
    assert_eq!(measured_prefix, SHA256_PREFIX);
    assert_eq!(measured_prefix, GATE_PARITY_V0_SHA256_PREFIX);

    // Case 2: a mutated fixture produces a different digest prefix than the pinned anchor.
    let mut mutated = bytes;
    assert!(!mutated.is_empty());
    mutated[0] ^= 0x01;
    let mutated_digest = GateParityDigest::of_fixture_bytes(&mutated);
    assert_ne!(mutated_digest.prefix(), SHA256_PREFIX);
}

#[test]
fn phase0d_open_deltas_cleared_for_routing() {
    use umst_manifold::gate::OPEN_RECONCILIATION_DELTAS;
    let ids: Vec<_> = OPEN_RECONCILIATION_DELTAS.iter().map(|d| d.id).collect();
    assert!(!ids.contains(&"http_shim_strength_only"));
    assert!(!ids.contains(&"kleisli_partial_cd"));
    assert!(!ids.contains(&"mcp_composite_physics_path"));
    assert!(
        !ids.contains(&"cbf_open_system_extension"),
        "0e clears cbf_open_system_extension — see phase0e_open_system_spike"
    );
}

#[test]
fn phase0d_transition_outcome_matches_route() {
    let old = ThermodynamicStateSnapshot::from_mix_calibrated(0.45, 0.0, 293.15, 80.0);
    let new = ThermodynamicStateSnapshot::from_mix_calibrated(0.45, 0.5, 293.15, 80.0);
    let dt = 28.0 * 24.0 * 3600.0;
    let routed = canonical_transition_outcome(&old, &new, dt);
    let direct = umst_manifold::gate::transition_outcome(&old, &new, dt, TRANSITION_TOLERANCE);
    assert_eq!(routed, direct);
}
