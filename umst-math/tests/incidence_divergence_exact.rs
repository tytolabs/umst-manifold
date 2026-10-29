// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! INCIDENCE-DIVERGENCE-EXACT-WITH-ITS-READERS: exact integer \(B_1^\top f\) for the cell-ledger claim and close
//! balance (no float tensor), checked against an independent dense oracle; a sum beyond `i64` is a typed refusal.

use umst_math::hypergraph::{
    cell_ledger_balance, incidence_divergence_b1_transpose_f, CellLedgerEvent, IncidenceDivergenceRefuse,
    IncidenceOneSkeleton,
};

/// Independent oracle: the dense \(B_1^\top\) matrix (rows vertices, columns edges) applied to `f` in `i128`.
fn oracle_b1_transpose_f(incidence: &IncidenceOneSkeleton, flows: &[i64]) -> Vec<i128> {
    let (n, m) = (incidence.vertex_count(), incidence.edge_count());
    let mut b = vec![vec![0_i128; m]; n];
    for e in 0..m {
        let (tail, head) = incidence.edge_endpoints(e).unwrap_or_else(|| panic!("edge {e}"));
        b[tail][e] += 1;
        b[head][e] -= 1;
    }
    b.iter().map(|row| row.iter().zip(flows).map(|(c, &f)| c * i128::from(f)).sum()).collect()
}

fn widen(v: &[i64]) -> Vec<i128> {
    v.iter().map(|&x| i128::from(x)).collect()
}

#[test]
fn planted_close_without_claim_leaks_exactly_one() {
    let b = cell_ledger_balance(&[CellLedgerEvent::Close]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(b.leak(), 1_i64);
    let mut inc = IncidenceOneSkeleton::new(2);
    inc.push_edge(1, 0).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(widen(b.divergence()), oracle_b1_transpose_f(&inc, &[1]));
}

#[test]
fn balanced_history_is_zero_on_every_node() {
    let history = [
        CellLedgerEvent::Claim,
        CellLedgerEvent::Close,
        CellLedgerEvent::Claim,
        CellLedgerEvent::Rework,
        CellLedgerEvent::Repair,
        CellLedgerEvent::Release,
    ];
    let b = cell_ledger_balance(&history).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(b.divergence().iter().all(|&d| d == 0), "nodal divergence {:?}", b.divergence());
    assert_eq!(b.leak(), 0);
    // A claim left open leaks one at both nodes.
    let open = cell_ledger_balance(&history[..1]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((open.divergence(), open.leak()), (&[1_i64, -1][..], 1));
}

#[test]
fn the_operator_matches_the_dense_oracle_on_a_cycle() {
    let mut inc = IncidenceOneSkeleton::new(3);
    for (t, h) in [(0, 1), (1, 2), (2, 0)] {
        inc.push_edge(t, h).unwrap_or_else(|e| panic!("{e:?}"));
    }
    let flows = [2_i64, -1, 1];
    let div = incidence_divergence_b1_transpose_f(&inc, &flows).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(widen(&div), oracle_b1_transpose_f(&inc, &flows));
}

#[test]
fn refusals_are_typed() {
    let mut inc = IncidenceOneSkeleton::new(2);
    assert_eq!(inc.push_edge(0, 2), Err(IncidenceDivergenceRefuse::VertexOutOfRange));
    inc.push_edge(0, 1).unwrap_or_else(|e| panic!("{e:?}"));
    inc.push_edge(0, 1).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(incidence_divergence_b1_transpose_f(&inc, &[1]), Err(IncidenceDivergenceRefuse::FlowLengthMismatch));
    // Two flows of i64::MAX out of one tail into two heads leave i64 at the tail only: refused, never wrapped (the
    // oracle in i128 shows the true sum).
    let mut fan = IncidenceOneSkeleton::new(3);
    fan.push_edge(0, 1).unwrap_or_else(|e| panic!("{e:?}"));
    fan.push_edge(0, 2).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        incidence_divergence_b1_transpose_f(&fan, &[i64::MAX, i64::MAX]),
        Err(IncidenceDivergenceRefuse::Overflow)
    );
    assert!(oracle_b1_transpose_f(&fan, &[i64::MAX, i64::MAX])[0] > i128::from(i64::MAX));
    // The empty history is balanced on the two-node star.
    let empty = cell_ledger_balance(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((empty.divergence(), empty.leak()), (&[0_i64, 0][..], 0));
}
