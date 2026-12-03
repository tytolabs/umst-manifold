// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Multi-dimensional space-filling curve keys over `u128` for canonical octree prefixes
//! (cell `HILBERT-KEY-OF-CANONICAL-OCTREE-PREFIX`).
//!
//! - [`SkillingHilbert`]: integer-only `d`-dimensional Hilbert index in Skilling's transposed-axes
//!   form (Skilling, *Programming the Hilbert curve*, AIP Conf. Proc. 707, 2004, §3).
//! - [`MortonCurve`]: integer-only `d`-dimensional Morton Z-order bit interleaving
//!   (Morton, *A computer oriented geodetic data base and a new technique in file sequencing*,
//!   IBM report, 1966).
//! - Three-dimensional Hilbert curves are not unique (Haverkort, *How many three-dimensional
//!   Hilbert curves are there?*, J. Comput. Geom. 8, 2017); [`HILBERT_VARIANT_DEFINITION`] fixes
//!   Skilling's transposed-axes variant as a `Definition` row, and [`STORE_CURVE_DEFINITION`] fixes
//!   the default store curve as a second `Definition` row.

use std::fmt;

use super::{ResolutionLevel, MANIFOLD_OCTREE_MAX_DEPTH};

/// Bit width of the `u128` curve key.
pub const CURVE_KEY_BITS: u32 = u128::BITS;

/// Typed `Definition` row fixing the three-dimensional Hilbert curve variant (Haverkort 2017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveVariantDefinition {
    /// Evidence form (`"Definition"`).
    pub form: &'static str,
    /// Fixed variant identifier.
    pub variant: &'static str,
    /// Citation for the algorithm and non-uniqueness.
    pub citation: &'static str,
}

/// Definition row: the ecosystem's `d`-dimensional Hilbert curve is Skilling's transposed-axes form.
pub const HILBERT_VARIANT_DEFINITION: CurveVariantDefinition = CurveVariantDefinition {
    form: "Definition",
    variant: "skilling-transposed-axes",
    citation: "Skilling, AIP Conf. Proc. 707 (2004) §3; Haverkort, J. Comput. Geom. 8 (2017) §1",
};

/// Store curve selection (Hilbert or Morton), chosen by cluster count per recall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreCurveKind {
    /// Skilling's transposed-axes Hilbert curve.
    Hilbert,
    /// Morton Z-order bit interleaving.
    Morton,
}

/// Typed `Definition` row fixing the curve used by stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreCurveDefinition {
    /// Evidence form (`"Definition"`).
    pub form: &'static str,
    /// Selected curve family.
    pub curve: StoreCurveKind,
    /// Rationale naming the measuring cell.
    pub rationale: &'static str,
}

/// Definition row: stores default to the Hilbert curve, selected by cluster count per recall
/// (Moon, Jagadish, Faloutsos and Saltz, IEEE TKDE 13(1), 2001; measured by
/// `FACTS-RECALLED-BY-CURVE-KEY-INTERVALS`).
pub const STORE_CURVE_DEFINITION: StoreCurveDefinition = StoreCurveDefinition {
    form: "Definition",
    curve: StoreCurveKind::Hilbert,
    rationale: "Hilbert minimizes cluster count per range recall (Moon et al. 2001 §4); re-selected by FACTS-RECALLED-BY-CURVE-KEY-INTERVALS",
};

/// Typed refusal for [`CurveKey`] encoding, decoding, and octree prefix indexing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CurveKeyRefusal {
    /// Carrier dimension must be at least 1.
    ZeroDimension,
    /// `dim * order` exceeds the `u128` key width (128 bits) or `u32` coordinate width (32 bits).
    WidthExceeded {
        /// Carrier dimension `d`.
        dim: usize,
        /// Per-axis order (bits per axis).
        order: u8,
        /// Maximum key bits (`128`).
        max_bits: u32,
    },
    /// Octree resolution level exceeds [`MANIFOLD_OCTREE_MAX_DEPTH`].
    DepthExceeded {
        /// Requested resolution bits.
        depth: u8,
        /// Maximum supported octree depth.
        max_depth: u32,
    },
    /// Coordinate slice length does not match carrier dimension.
    DimensionMismatch {
        /// Expected dimension `d`.
        expected: usize,
        /// Provided coordinate count.
        found: usize,
    },
    /// Coordinate on `axis` is outside `[0, 2^order)`.
    CoordinateOutOfRange {
        /// Zero-based axis index.
        axis: usize,
        /// Coordinate value.
        value: u32,
        /// Grid side length `2^order`.
        side: u64,
    },
    /// Key is outside `[0, 2^(dim * order))`.
    IndexOutOfRange {
        /// Provided key.
        key: u128,
        /// Exclusive upper bound `2^(dim * order)` (`None` only when `dim * order == 128`, where all `u128` are in range).
        limit: u128,
    },
}

impl fmt::Display for CurveKeyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDimension => write!(f, "curve key dimension must be at least 1"),
            Self::WidthExceeded {
                dim,
                order,
                max_bits,
            } => write!(
                f,
                "curve key width exceeded: dim {dim} * order {order} exceeds {max_bits} bits"
            ),
            Self::DepthExceeded { depth, max_depth } => {
                write!(f, "octree depth {depth} exceeds max depth {max_depth}")
            }
            Self::DimensionMismatch { expected, found } => {
                write!(f, "coordinate dimension mismatch: expected {expected}, found {found}")
            }
            Self::CoordinateOutOfRange { axis, value, side } => {
                write!(f, "coordinate {value} on axis {axis} out of range 0..{side}")
            }
            Self::IndexOutOfRange { key, limit } => {
                write!(f, "curve key {key} out of range 0..{limit}")
            }
        }
    }
}

impl std::error::Error for CurveKeyRefusal {}

/// One trait over `d`-dimensional integer cells mapping bijectively to `u128` curve keys.
pub trait CurveKey {
    /// Stable name of this curve implementation.
    fn name(&self) -> &'static str;

    /// Encode a `d`-dimensional integer cell at `order` bits per axis into a `u128` key.
    ///
    /// # Errors
    ///
    /// Returns [`CurveKeyRefusal`] when `coords.is_empty()`, `d * order > 128`, `order > 32`, or
    /// any coordinate is `>= 2^order`.
    fn encode(&self, coords: &[u32], order: u8) -> Result<u128, CurveKeyRefusal>;

    /// Decode a `u128` key at carrier dimension `dim` and `order` bits per axis into coordinates.
    ///
    /// # Errors
    ///
    /// Returns [`CurveKeyRefusal`] when `dim == 0`, `dim * order > 128`, `order > 32`, or `key` is
    /// outside `[0, 2^(dim * order))`.
    fn decode(&self, dim: usize, order: u8, key: u128) -> Result<Vec<u32>, CurveKeyRefusal>;
}

fn validate_shape(dim: usize, order: u8) -> Result<u32, CurveKeyRefusal> {
    if dim == 0 {
        return Err(CurveKeyRefusal::ZeroDimension);
    }
    if u32::from(order) > u32::BITS {
        return Err(CurveKeyRefusal::WidthExceeded {
            dim,
            order,
            max_bits: CURVE_KEY_BITS,
        });
    }
    let total_bits = dim
        .checked_mul(usize::from(order))
        .and_then(|n| u32::try_from(n).ok());
    match total_bits {
        Some(bits) if bits <= CURVE_KEY_BITS => Ok(bits),
        _ => Err(CurveKeyRefusal::WidthExceeded {
            dim,
            order,
            max_bits: CURVE_KEY_BITS,
        }),
    }
}

fn validate_coords(coords: &[u32], order: u8) -> Result<u32, CurveKeyRefusal> {
    let total_bits = validate_shape(coords.len(), order)?;
    let side: u64 = 1u64 << u32::from(order);
    for (axis, &value) in coords.iter().enumerate() {
        if u64::from(value) >= side {
            return Err(CurveKeyRefusal::CoordinateOutOfRange { axis, value, side });
        }
    }
    Ok(total_bits)
}

fn validate_key(dim: usize, order: u8, key: u128) -> Result<u32, CurveKeyRefusal> {
    let total_bits = validate_shape(dim, order)?;
    if total_bits < CURVE_KEY_BITS {
        let limit = 1u128 << total_bits;
        if key >= limit {
            return Err(CurveKeyRefusal::IndexOutOfRange { key, limit });
        }
    }
    Ok(total_bits)
}

fn pack_interleaved(axes: &[u32], order: u8) -> u128 {
    let mut key: u128 = 0;
    for bit in (0..u32::from(order)).rev() {
        for &a in axes {
            key = (key << 1) | u128::from((a >> bit) & 1);
        }
    }
    key
}

fn unpack_interleaved(dim: usize, order: u8, key: u128) -> Vec<u32> {
    let mut axes = vec![0u32; dim];
    let mut pos = dim * usize::from(order);
    for bit in (0..u32::from(order)).rev() {
        for a in &mut axes {
            pos -= 1;
            if ((key >> pos) & 1) != 0 {
                *a |= 1u32 << bit;
            }
        }
    }
    axes
}

/// `d`-dimensional Hilbert curve in Skilling's transposed-axes form (Skilling 2004 §3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SkillingHilbert;

impl CurveKey for SkillingHilbert {
    fn name(&self) -> &'static str {
        HILBERT_VARIANT_DEFINITION.variant
    }

    fn encode(&self, coords: &[u32], order: u8) -> Result<u128, CurveKeyRefusal> {
        let _ = validate_coords(coords, order)?;
        if order == 0 {
            return Ok(0);
        }
        let d = coords.len();
        let b = u32::from(order);
        let mut x: Vec<u32> = coords.to_vec();
        let m: u32 = 1u32 << (b - 1);

        // Inverse undo: align lower bit-planes by upper bit-plane orientations.
        let mut q = m;
        while q > 1 {
            let p = q - 1;
            for i in 0..d {
                if (x[i] & q) != 0 {
                    x[0] ^= p;
                } else {
                    let t = (x[0] ^ x[i]) & p;
                    x[0] ^= t;
                    x[i] ^= t;
                }
            }
            q >>= 1;
        }

        // Gray encode across axes.
        for i in 1..d {
            x[i] ^= x[i - 1];
        }
        let mut t: u32 = 0;
        let mut q = m;
        while q > 1 {
            if (x[d - 1] & q) != 0 {
                t ^= q - 1;
            }
            q >>= 1;
        }
        for xi in &mut x {
            *xi ^= t;
        }

        Ok(pack_interleaved(&x, order))
    }

    fn decode(&self, dim: usize, order: u8, key: u128) -> Result<Vec<u32>, CurveKeyRefusal> {
        let _ = validate_key(dim, order, key)?;
        if order == 0 {
            return Ok(vec![0u32; dim]);
        }
        let d = dim;
        let b = u32::from(order);
        let mut x = unpack_interleaved(d, order, key);

        // Gray decode.
        let t = x[d - 1] >> 1;
        for i in (1..d).rev() {
            x[i] ^= x[i - 1];
        }
        x[0] ^= t;

        // Undo excess work from least significant to most significant bit-plane.
        let limit: u64 = 1u64 << b;
        let mut q: u64 = 2;
        while q < limit {
            let q32 = q as u32;
            let p = q32 - 1;
            for i in (0..d).rev() {
                if (x[i] & q32) != 0 {
                    x[0] ^= p;
                } else {
                    let t = (x[0] ^ x[i]) & p;
                    x[0] ^= t;
                    x[i] ^= t;
                }
            }
            q <<= 1;
        }

        Ok(x)
    }
}

/// `d`-dimensional Morton (Z-order) bit-interleaved curve (Morton 1966).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MortonCurve;

impl CurveKey for MortonCurve {
    fn name(&self) -> &'static str {
        "morton-z-order"
    }

    fn encode(&self, coords: &[u32], order: u8) -> Result<u128, CurveKeyRefusal> {
        let _ = validate_coords(coords, order)?;
        if order == 0 {
            return Ok(0);
        }
        Ok(pack_interleaved(coords, order))
    }

    fn decode(&self, dim: usize, order: u8, key: u128) -> Result<Vec<u32>, CurveKeyRefusal> {
        let _ = validate_key(dim, order, key)?;
        if order == 0 {
            return Ok(vec![0u32; dim]);
        }
        Ok(unpack_interleaved(dim, order, key))
    }
}

/// Extract the canonical 3D integer octree coordinates at `MANIFOLD_OCTREE_MAX_DEPTH` (16 bits per axis)
/// from a 32-byte canonical shape digest (e.g. from `canonicalize::sdf_shape_canonicalize`).
#[must_use]
pub fn canonical_octree_point(digest: [u8; 32]) -> [u32; 3] {
    let x = u32::from(u16::from_le_bytes([digest[0], digest[1]]));
    let y = u32::from(u16::from_le_bytes([digest[2], digest[3]]));
    let z = u32::from(u16::from_le_bytes([digest[4], digest[5]]));
    [x, y, z]
}

/// Return the curve key of the 3D octree cell at `level` holding the shape's canonical point.
///
/// Prefix property: for any `r < MANIFOLD_OCTREE_MAX_DEPTH`, the key at level `r` equals the key
/// at level `r + 1` shifted right by `3` bits.
///
/// # Errors
///
/// Returns [`CurveKeyRefusal::DepthExceeded`] when `level.bits > MANIFOLD_OCTREE_MAX_DEPTH`, or
/// any refusal from `curve.encode`.
pub fn key_of_octree_prefix(
    canonical_shape_digest: [u8; 32],
    level: ResolutionLevel,
    curve: &dyn CurveKey,
) -> Result<u128, CurveKeyRefusal> {
    if u32::from(level.bits) > MANIFOLD_OCTREE_MAX_DEPTH {
        return Err(CurveKeyRefusal::DepthExceeded {
            depth: level.bits,
            max_depth: MANIFOLD_OCTREE_MAX_DEPTH,
        });
    }
    let shift = MANIFOLD_OCTREE_MAX_DEPTH - u32::from(level.bits);
    let full = canonical_octree_point(canonical_shape_digest);
    let coords = [full[0] >> shift, full[1] >> shift, full[2] >> shift];
    curve.encode(&coords, level.bits)
}

/// Return the default store curve implementation named by [`STORE_CURVE_DEFINITION`].
#[must_use]
pub fn default_store_curve() -> &'static dyn CurveKey {
    match STORE_CURVE_DEFINITION.curve {
        StoreCurveKind::Hilbert => &SkillingHilbert,
        StoreCurveKind::Morton => &MortonCurve,
    }
}
