// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Self-weight topology probe: Bruyneel–Duysinx body force on a hanging chain.
//! Exit 2 if the mass-penalty force is non-finite or mismatches the expected −z load.

use std::collections::BTreeMap;
use umst_manifold::physics::mechanics::SelfWeightConfig;
use umst_manifold::solve::calibration_cert::{
    barc_cert_to_json, emit_barc_cert_from_fit, CalibrationBarcCert, CalibrationCertMetadata,
    CalibrationCertRefusal, CalibrationResidualSummary,
};

fn run_barc_cert_probe() {
    let mut bounds = BTreeMap::new();
    bounds.insert("fc_mpa".to_string(), 5_u64);
    let mut summary = BTreeMap::new();
    summary.insert(
        "fc_mpa".to_string(),
        CalibrationResidualSummary {
            max_abs_residual: 2,
            mean_abs_residual: 1,
            sample_count: 10,
            unit: "MPa".to_string(),
            workload_id: "uci_d1".to_string(),
        },
    );
    let meta = CalibrationCertMetadata {
        issued_at: "2026-12-17T00:00:00Z".to_string(),
        cadence: "T-Quick".to_string(),
        host_scope: "node-1".to_string(),
    };
    match emit_barc_cert_from_fit(
        "tytolabs/umst-cartridge-concrete",
        vec!["uci_d1".to_string()],
        bounds,
        summary,
        meta,
    ) {
        Ok(cert) => {
            let c: CalibrationBarcCert = cert;
            let json = barc_cert_to_json(&c);
            println!("barc_cert_ok keys={}", json.as_object().map_or(0, serde_json::Map::len));
        }
        Err(err) => {
            let r: CalibrationCertRefusal = err;
            eprintln!("barc_cert_refused: {r}");
            std::process::exit(2);
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("barc-cert") {
        run_barc_cert_probe();
        return;
    }
    let sw = SelfWeightConfig {
        gravity_m_s2: 9.81,
        voxel_volume_m3: 1e-3,
        mass_penalty_q: 1.5,
        direction: [0.0, 0.0, -1.0],
    };
    let f = sw.body_force_flat(&[0.5, 1.0], 2);
    if f.len() != 6 || !f.iter().all(|x| x.is_finite()) {
        eprintln!("refuse: non-finite or wrong-length body force");
        std::process::exit(2);
    }
    let m0 = 0.5_f32.powf(1.5) * 1e-3 * 9.81;
    let m1 = 1.0_f32 * 1e-3 * 9.81;
    if (f[2] + m0).abs() >= 1e-5 || (f[5] + m1).abs() >= 1e-5 {
        eprintln!("refuse: fz mismatch fz0={} fz1={} exp0={} exp1={}", f[2], f[5], -m0, -m1);
        std::process::exit(2);
    }
    println!("ok fz0={} fz1={}", f[2], f[5]);
}
