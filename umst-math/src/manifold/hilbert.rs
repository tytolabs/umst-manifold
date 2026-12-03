// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Hilbert **2D** curve: the space-filling index of the order-`n` grid, the one curve of the ecosystem.
//!
//! `d2xy` and `xy2d` transliterate the recursion proved in `umst-formal` (Lean `Urge/HilbertPersist.lean`, Coq
//! `UrgeHilbertPersist.v`, Agda `UrgeHilbertPersist.agda`, Haskell `UMST/UrgeHilbertPersist.hs`): the quarter of an
//! index picks the quadrant, quadrant 0 swaps the axes, quadrants 1 and 2 translate, quadrant 3 reflects through the
//! anti-diagonal and translates. Proved for every order n (formal_parity.json rows `hilbert2.*`): the round trip in
//! both directions, consecutive indices at Manhattan distance 1, and the refusal of an index or a cell outside the
//! grid. An out-of-range query is a typed refusal, never the origin.

use super::error::ManifoldError;

/// Largest order whose indices fit a `u32`: two axes share the index's bits.
pub const HILBERT_MAX_ORDER: u8 = (u32::BITS / 2) as u8;

/// `{dim, bits}` — `bits` is the per-axis order `n` (grid side `1 << n`); M-0 tests `dim=2, bits=4` → 256 cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HilbertCurve {
    /// Ambient 2 (primary) or 3 (reserved; not wired in M-0).
    pub dim: u8,
    /// Hilbert order: side length `1 << bits`.
    pub bits: u8,
}

/// Side of the order-`n` grid, 2^n.
fn side(n: u8) -> u64 {
    1u64 << n
}

/// Number of cells of the order-`n` grid, 4^n.
fn cells(n: u8) -> u64 {
    1u64 << (2 * u32::from(n))
}

/// The proved recursion on the grid: `d < cells(n)` (checked by `d2xy`), so every subtraction stays in range
/// (hilbert2.d2xy_in_grid).
fn d2xy_grid(n: u8, d: u64) -> (u64, u64) {
    match n.checked_sub(1) {
        None => (0, 0),
        Some(m) => {
            let q = cells(m);
            let s = side(m);
            if d < q {
                let (x, y) = d2xy_grid(m, d);
                (y, x)
            } else if d < 2 * q {
                let (x, y) = d2xy_grid(m, d - q);
                (x, y + s)
            } else if d < 3 * q {
                let (x, y) = d2xy_grid(m, d - 2 * q);
                (x + s, y + s)
            } else {
                let (x, y) = d2xy_grid(m, d - 3 * q);
                (s + (s - 1 - y), s - 1 - x)
            }
        }
    }
}

/// The proved inverse on the grid: `x, y < side(n)` (checked by `xy2d`).
fn xy2d_grid(n: u8, x: u64, y: u64) -> u64 {
    match n.checked_sub(1) {
        None => 0,
        Some(m) => {
            let q = cells(m);
            let s = side(m);
            match (x < s, y < s) {
                (true, true) => xy2d_grid(m, y, x),
                (true, false) => q + xy2d_grid(m, x, y - s),
                (false, true) => 3 * q + xy2d_grid(m, s - 1 - y, s - 1 - (x - s)),
                (false, false) => 2 * q + xy2d_grid(m, x - s, y - s),
            }
        }
    }
}

/// The order itself is refused past `HILBERT_MAX_ORDER`.
fn check_order(n: u8) -> Result<(), ManifoldError> {
    if n > HILBERT_MAX_ORDER {
        return Err(ManifoldError::OutOfRange(u32::from(n), u32::from(HILBERT_MAX_ORDER)));
    }
    Ok(())
}

/// Largest index of the order-`n` grid, 4^n − 1 (fits `u32` for `n ≤ HILBERT_MAX_ORDER`).
fn last_index(n: u8) -> u32 {
    (cells(n) - 1) as u32
}

/// `d` in `0..4^n` to `(x, y)` in `0..2^n`; an index outside the grid (or an order past `HILBERT_MAX_ORDER`) is
/// refused `OutOfRange(value, max)` (hilbert2.d2xy_refuses).
pub fn d2xy(n: u8, d: u32) -> Result<(u32, u32), ManifoldError> {
    check_order(n)?;
    if u64::from(d) >= cells(n) {
        return Err(ManifoldError::OutOfRange(d, last_index(n)));
    }
    let (x, y) = d2xy_grid(n, u64::from(d));
    // x, y < 2^n ≤ 2^16 (hilbert2.d2xy_in_grid).
    Ok((x as u32, y as u32))
}

/// `(x, y)` in `0..2^n` to its index in `0..4^n`, in O(n); a cell outside the grid is refused
/// `OutOfRange(coordinate, side − 1)` (hilbert2.xy2d_refuses).
pub fn xy2d(n: u8, x: u32, y: u32) -> Result<u32, ManifoldError> {
    check_order(n)?;
    let top = (side(n) - 1) as u32;
    if u64::from(x) >= side(n) {
        return Err(ManifoldError::OutOfRange(x, top));
    }
    if u64::from(y) >= side(n) {
        return Err(ManifoldError::OutOfRange(y, top));
    }
    // < 4^n ≤ 2^32 (hilbert2.xy2d_in_range).
    Ok(xy2d_grid(n, u64::from(x), u64::from(y)) as u32)
}

impl HilbertCurve {
    /// `dim` must be 2; `bits` the order `n` (1..=8 in policy).
    pub fn new_2d(bits: u8) -> Option<Self> {
        if bits == 0 || bits > 8 {
            return None;
        }
        Some(HilbertCurve { dim: 2, bits })
    }

    /// `d2xy` on this curve's order; refused when `d` is out of range or the curve is not two-dimensional.
    pub fn d2xy(&self, d: u32) -> Result<(u32, u32), ManifoldError> {
        if self.dim != 2 {
            return Err(ManifoldError::OutOfRange(u32::from(self.dim), 2));
        }
        d2xy(self.bits, d)
    }
}

/// Manhattan distance on a 2D `bits`-grid.
pub fn manhattan(a: (u32, u32), b: (u32, u32)) -> u32 {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}
