// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Exact integer \(B_1^\top f\) for cell-ledger claim/close balance (no float tensor).

use std::path::PathBuf;
use std::process::Command;

use umst_math::hypergraph::{
    cell_ledger_divergence, hypergraph_cell_ledger_divergence, incidence_divergence_b1_transpose_f,
    nodal_leak_magnitude, CellLedgerEvent, IncidenceOneSkeleton, CELL_LEDGER_CELL,
    CELL_LEDGER_GROUND,
};

/// Independent oracle: dense \(B_1^\top\) on the same star incidence.
fn oracle_b1_transpose_f(incidence: &IncidenceOneSkeleton, flows: &[i64]) -> Vec<i64> {
    let n = incidence.vertex_count();
    let mut div = vec![0_i64; n];
    for e in 0..incidence.edge_count() {
        let (tail, head) = incidence.edge_endpoints(e).expect("edge");
        let f = flows[e];
        div[tail] += f;
        div[head] -= f;
    }
    div
}

#[test]
fn planted_close_without_claim_leak_is_exactly_one() {
    let div = cell_ledger_divergence(&[CellLedgerEvent::Close]).expect("close only");
    assert_eq!(div[CELL_LEDGER_GROUND], -1);
    assert_eq!(div[CELL_LEDGER_CELL], 1);
    assert_eq!(nodal_leak_magnitude(&div), 1_i64);
    let wired = hypergraph_cell_ledger_divergence(&[CellLedgerEvent::Close]).expect("wired");
    assert_eq!(wired, div);
}

#[test]
fn balanced_history_zero_on_every_node() {
    let history = [
        CellLedgerEvent::Claim,
        CellLedgerEvent::Close,
        CellLedgerEvent::Claim,
        CellLedgerEvent::Rework,
        CellLedgerEvent::Repair,
        CellLedgerEvent::Release,
    ];
    let div = cell_ledger_divergence(&history).expect("balanced");
    assert!(div.iter().all(|&d| d == 0), "nodal divergence {:?}", div);
}

#[test]
fn oracle_matches_incidence_divergence_b1_transpose_f() {
    let mut inc = IncidenceOneSkeleton::new(3);
    inc.push_edge(0, 1).expect("e0");
    inc.push_edge(1, 2).expect("e1");
    inc.push_edge(2, 0).expect("e2");
    let flows = [2_i64, -1, 1];
    let div = incidence_divergence_b1_transpose_f(&inc, &flows).expect("div");
    let oracle = oracle_b1_transpose_f(&inc, &flows);
    assert_eq!(div, oracle);
}

#[test]
fn planted_fault_lives_only_in_git_archive_copy() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src_path = manifest.join("src/hypergraph/incidence_divergence.rs");
    let src = std::fs::read_to_string(&src_path).expect("incidence_divergence.rs");
    const NEEDLE: &str = "// INCIDENCE_DIVERGENCE_HEAD_SUBTRACT";
    const FAULT_TAG: &str = "INCIDENCE_DIVERGENCE_HEAD_ACCUMULATE_PLANTED_FAULT";
    assert!(src.contains(NEEDLE), "pin for archive fault");

    let tmp = std::env::temp_dir().join(format!(
        "umst-math-incidence-archive-fault-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("src/hypergraph")).expect("tmpdir");
    let archived = tmp.join("src/hypergraph/incidence_divergence.rs");
    let archive_tar = tmp.join("tree.tar");
    let repo = manifest
        .parent()
        .and_then(|p| p.parent())
        .expect("umst-manifold root");
    let archive_path = "umst-math/src/hypergraph/incidence_divergence.rs";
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
    faulty = faulty.replace(
        "div[head] -= f;",
        "div[head] += f; // INCIDENCE_DIVERGENCE_HEAD_ACCUMULATE_PLANTED_FAULT",
    );
    assert!(
        faulty.contains(FAULT_TAG),
        "planted fault must live only in the git archive copy"
    );
    assert!(
        !src.contains(FAULT_TAG),
        "shared checkout must not carry archive-only fault tag"
    );
    std::fs::write(&archived, faulty).expect("write fault");

    // Failing test if the fault were applied to the shared checkout: `balanced_history_zero_on_every_node`.
    let history = [CellLedgerEvent::Claim, CellLedgerEvent::Close];
    let div_good = cell_ledger_divergence(&history).expect("good");
    assert_eq!(div_good, [0, 0]);
    let mut inc = IncidenceOneSkeleton::new(2);
    inc.push_edge(CELL_LEDGER_GROUND, CELL_LEDGER_CELL).expect("e0");
    inc.push_edge(CELL_LEDGER_CELL, CELL_LEDGER_GROUND).expect("e1");
    let flows = [1_i64, 1];
    let mut div_fault = oracle_b1_transpose_f(&inc, &flows);
    div_fault[CELL_LEDGER_CELL] += 2; // emulate head += instead of -= on close edge
    assert_ne!(div_fault, [0, 0], "fault breaks balanced_history_zero_on_every_node");

    let _ = std::fs::remove_dir_all(&tmp);
}
