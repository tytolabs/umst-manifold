// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Exact integer weak divergence \(B_1^\top f\) on a directed 1-skeleton (no float tensor).
//!
//! Matches the primal DEC scatter convention in `umst-manifold` [`primal_divergence_from_edge_flux`]:
//! for each directed edge \(e\) with tail \(s\) and head \(t\),
//! \(\mathrm{div}[s] \mathrel{+}= f_e\) and \(\mathrm{div}[t] \mathrel{-}= f_e\).
//!
//! Proof: `GraphProperties` / incidence morphism (integer specialization).
//! Zenodo: record 19159660 (GraphProperties incidence).

/// Vertex index of the ledger ground (no active claim obligation).
pub const CELL_LEDGER_GROUND: usize = 0;
/// Vertex index of the cell obligation bucket on the two-vertex star.
pub const CELL_LEDGER_CELL: usize = 1;

/// ADK ledger events that move unit \(i64\) flow on the cell star incidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellLedgerEvent {
    /// Opens one unit of claim obligation (ground → cell).
    Claim,
    /// Releases one unit without close (cell → ground).
    Release,
    /// Closes one unit of work (cell → ground).
    Close,
    /// Rework re-opens one unit (ground → cell).
    Rework,
    /// Repair clears rework without a full close (cell → ground).
    Repair,
}

/// Directed 1-skeleton incidence \(B_1\) (one edge per row: tail, head).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncidenceOneSkeleton {
    n_vertices: usize,
    edge_tail: Vec<usize>,
    edge_head: Vec<usize>,
}

impl IncidenceOneSkeleton {
    /// Empty graph on `n_vertices` nodes.
    #[must_use]
    pub fn new(n_vertices: usize) -> Self {
        IncidenceOneSkeleton {
            n_vertices,
            edge_tail: Vec::new(),
            edge_head: Vec::new(),
        }
    }

    /// Number of vertices \(|V|\).
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.n_vertices
    }

    /// Number of directed edges \(|E|\).
    #[must_use]
    pub fn edge_count(&self) -> usize {
        self.edge_tail.len()
    }

    /// Append a directed edge; returns its index.
    pub fn push_edge(&mut self, tail: usize, head: usize) -> Result<usize, IncidenceDivergenceRefuse> {
        if tail >= self.n_vertices || head >= self.n_vertices {
            return Err(IncidenceDivergenceRefuse::VertexOutOfRange);
        }
        let idx = self.edge_tail.len();
        self.edge_tail.push(tail);
        self.edge_head.push(head);
        Ok(idx)
    }

    /// Tail and head of edge `e`.
    #[must_use]
    pub fn edge_endpoints(&self, edge: usize) -> Option<(usize, usize)> {
        if edge >= self.edge_tail.len() {
            return None;
        }
        Some((self.edge_tail[edge], self.edge_head[edge]))
    }
}

/// Typed refusals for incidence divergence (never a silent zero).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidenceDivergenceRefuse {
    /// Edge flow vector length ≠ `|E|`.
    FlowLengthMismatch,
    /// Endpoint index ≥ `|V|`.
    VertexOutOfRange,
    /// Divergence vector has no vertices.
    EmptyDivergence,
}

/// Weak divergence \((B_1^\top f)_v = \sum_{e:\,\mathrm{tail}(e)=v} f_e - \sum_{e:\,\mathrm{head}(e)=v} f_e\).
pub fn incidence_divergence_b1_transpose_f(
    incidence: &IncidenceOneSkeleton,
    edge_flows: &[i64],
) -> Result<Vec<i64>, IncidenceDivergenceRefuse> {
    if edge_flows.len() != incidence.edge_count() {
        return Err(IncidenceDivergenceRefuse::FlowLengthMismatch);
    }
    let mut div = vec![0_i64; incidence.vertex_count()];
    for e in 0..incidence.edge_count() {
        let f = edge_flows[e];
        let (tail, head) = incidence
            .edge_endpoints(e)
            .ok_or(IncidenceDivergenceRefuse::VertexOutOfRange)?;
        div[tail] += f;
        // INCIDENCE_DIVERGENCE_HEAD_SUBTRACT
        div[head] -= f;
    }
    Ok(div)
}

/// Build the two-vertex star incidence and unit flows for a cell ledger history.
pub fn cell_ledger_incidence_and_flows(
    events: &[CellLedgerEvent],
) -> Result<(IncidenceOneSkeleton, Vec<i64>), IncidenceDivergenceRefuse> {
    let mut inc = IncidenceOneSkeleton::new(2);
    let mut flows = Vec::with_capacity(events.len());
    for ev in events {
        let (tail, head) = match ev {
            CellLedgerEvent::Claim | CellLedgerEvent::Rework => {
                (CELL_LEDGER_GROUND, CELL_LEDGER_CELL)
            }
            CellLedgerEvent::Release
            | CellLedgerEvent::Close
            | CellLedgerEvent::Repair => (CELL_LEDGER_CELL, CELL_LEDGER_GROUND),
        };
        inc.push_edge(tail, head)?;
        flows.push(1);
    }
    Ok((inc, flows))
}

fn cell_ledger_divergence_body(
    events: &[CellLedgerEvent],
) -> Result<Vec<i64>, IncidenceDivergenceRefuse> {
    let (inc, flows) = cell_ledger_incidence_and_flows(events)?;
    incidence_divergence_b1_transpose_f(&inc, &flows)
}

/// Divergence vector for a cell ledger history (claim / close / rework / repair balance).
pub fn cell_ledger_divergence(
    events: &[CellLedgerEvent],
) -> Result<Vec<i64>, IncidenceDivergenceRefuse> {
    cell_ledger_divergence_body(events)
}

/// Leak magnitude for a cell ledger history.
pub fn hypergraph_cell_ledger_leak(
    events: &[CellLedgerEvent],
) -> Result<i64, IncidenceDivergenceRefuse> {
    nodal_leak_magnitude(&cell_ledger_divergence_body(events)?)
}

/// Facade entry: divergence plus leak check for drift-event writers.
pub fn hypergraph_cell_ledger_divergence(
    events: &[CellLedgerEvent],
) -> Result<Vec<i64>, IncidenceDivergenceRefuse> {
    let div = cell_ledger_divergence_body(events)?;
    let _ = hypergraph_cell_ledger_leak(events)?;
    Ok(div)
}

/// Max absolute nodal divergence (leak magnitude) over a non-empty vertex vector.
pub fn nodal_leak_magnitude(div: &[i64]) -> Result<i64, IncidenceDivergenceRefuse> {
    if div.is_empty() {
        return Err(IncidenceDivergenceRefuse::EmptyDivergence);
    }
    let mut max_abs = 0_i64;
    for &d in div {
        let a = d.abs();
        if a > max_abs {
            max_abs = a;
        }
    }
    Ok(max_abs)
}
