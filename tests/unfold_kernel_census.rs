// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `UNFOLD-AS-LANDSCAPE-COMPOSITE` (`kernel_census`):
//! enumerates every `.rs` solver module in `src/physics/solvers/` on disk and verifies
//! each has a non-empty `Factor` or `Absent` census row, and refuses an unlisted module.

use std::path::PathBuf;
use umst_manifold::solve::kernel_census::{audit_kernel_census, KernelCensusRefusal};

#[test]
fn every_solver_module_on_disk_is_accounted_for_and_unlisted_module_is_refused() {
    let solvers_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/physics/solvers");
    let mut modules = Vec::new();
    for entry in std::fs::read_dir(&solvers_dir).expect("read src/physics/solvers") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("module stem")
                .to_owned();
            if stem != "mod" {
                modules.push(stem);
            }
        }
    }
    let refs: Vec<&str> = modules.iter().map(String::as_str).collect();
    let audited = audit_kernel_census(&refs).expect("all solver modules listed in census");
    assert!(audited >= 18, "expected >= 18 solver modules, audited {audited}");

    assert_eq!(
        audit_kernel_census(&["unlisted_rogue_solver"]),
        Err(KernelCensusRefusal::UnlistedModule(
            "unlisted_rogue_solver".to_owned()
        ))
    );
}
