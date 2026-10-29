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
const CELL_LEDGER_GROUND: usize = 0;
/// Vertex index of the cell obligation bucket on the two-vertex star.
const CELL_LEDGER_CELL: usize = 1;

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
    ///
    /// # Errors
    /// [`IncidenceDivergenceRefuse::VertexOutOfRange`] for an endpoint `≥ |V|`.
    pub fn push_edge(&mut self, tail: usize, head: usize) -> Result<usize, IncidenceDivergenceRefuse> {
        if tail >= self.n_vertices || head >= self.n_vertices {
            return Err(IncidenceDivergenceRefuse::VertexOutOfRange);
        }
        let idx = self.edge_tail.len();
        self.edge_tail.push(tail);
        self.edge_head.push(head);
        Ok(idx)
    }

    /// Tail and head of edge `e`, `None` beyond `|E|`.
    #[must_use]
    pub fn edge_endpoints(&self, edge: usize) -> Option<(usize, usize)> {
        Some((*self.edge_tail.get(edge)?, *self.edge_head.get(edge)?))
    }
}

/// Typed refusals for incidence divergence (never a silent zero, a wrap or a saturation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncidenceDivergenceRefuse {
    /// Edge flow vector length ≠ `|E|`.
    FlowLengthMismatch,
    /// Endpoint index ≥ `|V|`.
    VertexOutOfRange,
    /// Divergence vector has no vertices.
    EmptyDivergence,
    /// A nodal sum or a magnitude left the `i64` range.
    Overflow,
}

/// Weak divergence \((B_1^\top f)_v = \sum_{e:\,\mathrm{tail}(e)=v} f_e - \sum_{e:\,\mathrm{head}(e)=v} f_e\), exact over
/// `i64`: a sum that leaves the range is refused, so the value is the same on every target.
///
/// # Errors
/// [`IncidenceDivergenceRefuse::FlowLengthMismatch`], [`IncidenceDivergenceRefuse::Overflow`].
pub fn incidence_divergence_b1_transpose_f(
    incidence: &IncidenceOneSkeleton,
    edge_flows: &[i64],
) -> Result<Vec<i64>, IncidenceDivergenceRefuse> {
    if edge_flows.len() != incidence.edge_count() {
        return Err(IncidenceDivergenceRefuse::FlowLengthMismatch);
    }
    let mut div = vec![0_i64; incidence.vertex_count()];
    for (e, &f) in edge_flows.iter().enumerate() {
        let (tail, head) = incidence
            .edge_endpoints(e)
            .ok_or(IncidenceDivergenceRefuse::VertexOutOfRange)?;
        div[tail] = div[tail].checked_add(f).ok_or(IncidenceDivergenceRefuse::Overflow)?;
        // INCIDENCE_DIVERGENCE_HEAD_SUBTRACT
        div[head] = div[head].checked_sub(f).ok_or(IncidenceDivergenceRefuse::Overflow)?;
    }
    Ok(div)
}

/// The two-vertex star incidence and unit flows of a cell ledger history.
fn cell_ledger_incidence_and_flows(
    events: &[CellLedgerEvent],
) -> Result<(IncidenceOneSkeleton, Vec<i64>), IncidenceDivergenceRefuse> {
    let mut inc = IncidenceOneSkeleton::new(2);
    let mut flows = Vec::with_capacity(events.len());
    for ev in events {
        let (tail, head) = match ev {
            CellLedgerEvent::Claim | CellLedgerEvent::Rework => (CELL_LEDGER_GROUND, CELL_LEDGER_CELL),
            CellLedgerEvent::Release | CellLedgerEvent::Close | CellLedgerEvent::Repair => {
                (CELL_LEDGER_CELL, CELL_LEDGER_GROUND)
            }
        };
        inc.push_edge(tail, head)?;
        flows.push(1);
    }
    Ok((inc, flows))
}

/// Max absolute nodal divergence (leak magnitude) over a non-empty vertex vector.
fn nodal_leak_magnitude(div: &[i64]) -> Result<i64, IncidenceDivergenceRefuse> {
    let mut max_abs: Option<i64> = None;
    for &d in div {
        let a = d.checked_abs().ok_or(IncidenceDivergenceRefuse::Overflow)?;
        max_abs = Some(max_abs.map_or(a, |m| m.max(a)));
    }
    max_abs.ok_or(IncidenceDivergenceRefuse::EmptyDivergence)
}

/// The balance of a cell ledger history (claim, release, close, rework, repair) on the cell star: the nodal
/// divergence and its leak magnitude. A balanced history has divergence zero at both nodes; a close with no claim
/// leaks exactly one. The reader is the drift-event writer (DRIFT-EVENTS-FROM-URGE-HISTORY).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellLedgerBalance {
    divergence: Vec<i64>,
    leak: i64,
}

impl CellLedgerBalance {
    /// The nodal divergence `[ground, cell]`.
    #[must_use]
    pub fn divergence(&self) -> &[i64] {
        &self.divergence
    }

    /// The leak magnitude, `max |div|`.
    #[must_use]
    pub const fn leak(&self) -> i64 {
        self.leak
    }
}

/// The balance of a cell ledger history.
///
/// # Errors
/// [`IncidenceDivergenceRefuse::Overflow`] for a history whose nodal sums leave `i64`.
pub fn cell_ledger_balance(events: &[CellLedgerEvent]) -> Result<CellLedgerBalance, IncidenceDivergenceRefuse> {
    let (inc, flows) = cell_ledger_incidence_and_flows(events)?;
    let divergence = incidence_divergence_b1_transpose_f(&inc, &flows)?;
    let leak = nodal_leak_magnitude(&divergence)?;
    Ok(CellLedgerBalance { divergence, leak })
}
