// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Backend-free integer DEC twin (same literals as `umst_dec`, no dependency on that crate).

use core::fmt;

/// Why an incidence operator cannot be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecRefusal {
    /// Matrix dimensions disagree for multiplication.
    DimensionMismatch {
        left_cols: usize,
        right_rows: usize,
    },
}

impl fmt::Display for DecRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionMismatch {
                left_cols,
                right_rows,
            } => write!(f, "multiply {left_cols}×? by ?×{right_rows} refused"),
        }
    }
}

/// Dense integer matrix stored row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntMatrix {
    rows: usize,
    cols: usize,
    data: Vec<i64>,
}

impl IntMatrix {
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![0; rows.saturating_mul(cols)],
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    fn index(&self, row: usize, col: usize) -> usize {
        row * self.cols + col
    }

    pub fn get(&self, row: usize, col: usize) -> i64 {
        self.data[self.index(row, col)]
    }

    fn set(&mut self, row: usize, col: usize, value: i64) {
        let idx = row * self.cols + col;
        self.data[idx] = value;
    }

    pub fn mul(&self, other: &Self) -> Result<Self, DecRefusal> {
        if self.cols != other.rows {
            return Err(DecRefusal::DimensionMismatch {
                left_cols: self.cols,
                right_rows: other.rows,
            });
        }
        let mut out = Self::zeros(self.rows, other.cols);
        for r in 0..self.rows {
            for c in 0..other.cols {
                let mut sum = 0i64;
                for k in 0..self.cols {
                    sum += self.get(r, k) * other.get(k, c);
                }
                out.set(r, c, sum);
            }
        }
        Ok(out)
    }

    pub fn is_zero(&self) -> bool {
        self.data.iter().all(|&x| x == 0)
    }

    pub fn max_abs(&self) -> i64 {
        self.data.iter().map(|x| x.abs()).max().unwrap_or(0)
    }
}

/// Oriented complex: `d0` (edges × vertices) and `d1` (faces × edges).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrientedComplex {
    pub n_vertices: usize,
    pub d0: IntMatrix,
    pub d1: IntMatrix,
    pub edge_weight_sq: Vec<i64>,
}

impl OrientedComplex {
    pub fn hodge_star_one(&self, omega: &[i64]) -> Result<Vec<i64>, DecRefusal> {
        if omega.len() != self.d0.rows() {
            return Err(DecRefusal::DimensionMismatch {
                left_cols: omega.len(),
                right_rows: self.d0.rows(),
            });
        }
        Ok(omega
            .iter()
            .zip(self.edge_weight_sq.iter())
            .map(|(&o, &w)| o * w)
            .collect())
    }
}

/// Computed witness that `d1 ∘ d0 = 0` over ℤ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdZeroWitness {
    pub d1_d0_is_zero: bool,
    pub max_entry: i64,
}

impl DdZeroWitness {
    pub const fn formal_anchor() -> &'static str {
        "boundary_squared_zero"
    }

    pub fn landed(self) -> bool {
        self.d1_d0_is_zero
    }
}

pub fn witness_dd_zero(complex: &OrientedComplex) -> Result<DdZeroWitness, DecRefusal> {
    let product = complex.d1.mul(&complex.d0)?;
    Ok(DdZeroWitness {
        d1_d0_is_zero: product.is_zero(),
        max_entry: product.max_abs(),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CanonicalTetrahedronBoundaryDecCoo {
    pub edges_b1_flat: [i64; 12],
    pub faces_b2_flat: [i64; 24],
    pub face_column_ranges: [(usize, usize); 4],
}

pub fn canonical_tetrahedron_boundary_dec_coo() -> CanonicalTetrahedronBoundaryDecCoo {
    CanonicalTetrahedronBoundaryDecCoo {
        edges_b1_flat: [
            0, 0, 0, 1, 1, 2, //
            1, 2, 3, 2, 3, 3,
        ],
        faces_b2_flat: [
            3, 5, 4, 1, 5, 2, 0, 4, 2, 0, 3, 1, //
            1, 1, -1, 1, 1, -1, 1, 1, -1, 1, 1, -1,
        ],
        face_column_ranges: [(0, 3), (3, 6), (6, 9), (9, 12)],
    }
}

pub fn canonical_tetrahedron_complex() -> Result<OrientedComplex, DecRefusal> {
    let coo = canonical_tetrahedron_boundary_dec_coo();
    let n_edges = coo.edges_b1_flat.len() / 2;
    let n_vertices = 4usize;
    let n_faces = coo.face_column_ranges.len();
    let mut d0 = IntMatrix::zeros(n_edges, n_vertices);
    for e in 0..n_edges {
        let tail = coo.edges_b1_flat[e] as usize;
        let head = coo.edges_b1_flat[n_edges + e] as usize;
        d0.set(e, tail, -1);
        d0.set(e, head, 1);
    }
    let mut d1 = IntMatrix::zeros(n_faces, n_edges);
    for (f, &(lo, hi)) in coo.face_column_ranges.iter().enumerate() {
        for col in lo..hi {
            let edge = coo.faces_b2_flat[col];
            let sign = coo.faces_b2_flat[coo.faces_b2_flat.len() / 2 + col];
            d1.set(f, edge as usize, sign);
        }
    }
    Ok(OrientedComplex {
        n_vertices,
        d0,
        d1,
        edge_weight_sq: vec![1i64; n_edges],
    })
}

pub fn flip_edge_orientation(
    mut complex: OrientedComplex,
    edge: usize,
) -> Result<OrientedComplex, DecRefusal> {
    if edge >= complex.d0.rows() {
        return Err(DecRefusal::DimensionMismatch {
            left_cols: edge,
            right_rows: complex.d0.rows(),
        });
    }
    for v in 0..complex.n_vertices {
        complex.d0.set(edge, v, -complex.d0.get(edge, v));
    }
    Ok(complex)
}
