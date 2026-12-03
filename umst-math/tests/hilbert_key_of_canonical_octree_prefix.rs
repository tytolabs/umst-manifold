// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Laws for `HILBERT-KEY-OF-CANONICAL-OCTREE-PREFIX`:
//! - For both `SkillingHilbert` and `MortonCurve` at `d = 2` and `d = 3` and fixture orders:
//!   - keys of one level are a bijection onto `0..2^(d*order)`
//!   - every cell of level `k` is one contiguous index interval of length `2^(d*k)`
//!   - the parent key is the child key shifted right by `d` bits
//! - For `SkillingHilbert`, consecutive indices name face-adjacent cells (L1 distance = 1)
//! - `key_of_octree_prefix` satisfies `key(r) == key(r + 1) >> 3` up to `MANIFOLD_OCTREE_MAX_DEPTH`
//! - `d * order > 128` is a typed `WidthExceeded` refusal, and `hilbert::d2xy` past the curve refuses.

use std::collections::BTreeSet;

use umst_math::manifold::canonicalize::sdf_shape_canonicalize;
use umst_math::manifold::curve_key::{
    default_store_curve, key_of_octree_prefix, CurveKey, CurveKeyRefusal, MortonCurve,
    SkillingHilbert,
};
use umst_math::manifold::hilbert::d2xy;
use umst_math::manifold::sdf::SphereSdf;
use umst_math::manifold::{ResolutionLevel, MANIFOLD_OCTREE_MAX_DEPTH};

fn check_bijection_and_parent_prefix(curve: &dyn CurveKey, dim: usize, order: u8, check_adjacent: bool) {
    let total: u128 = 1u128 << (dim * usize::from(order));
    let mut seen_coords: BTreeSet<Vec<u32>> = BTreeSet::new();
    let mut prev: Option<Vec<u32>> = None;

    for key in 0..total {
        let coords = curve.decode(dim, order, key).expect("key in range");
        assert_eq!(coords.len(), dim);
        assert!(seen_coords.insert(coords.clone()), "duplicate coord at key {key}");
        let re_encoded = curve.encode(&coords, order).expect("coord in range");
        assert_eq!(re_encoded, key, "round-trip failed for {coords:?} at key {key}");

        // Parent key equals child key shifted right by `dim` bits.
        if order > 0 {
            let parent_coords: Vec<u32> = coords.iter().map(|&c| c >> 1).collect();
            let parent_key = curve.encode(&parent_coords, order - 1).expect("parent in range");
            assert_eq!(
                parent_key,
                key >> dim,
                "parent key mismatch for {} dim={dim} order={order} key={key}",
                curve.name()
            );
        }

        // Consecutive Hilbert indices name face-adjacent cells (Manhattan distance == 1).
        if check_adjacent {
            if let Some(ref p) = prev {
                let l1: u64 = p
                    .iter()
                    .zip(coords.iter())
                    .map(|(&a, &b)| u64::from(a.abs_diff(b)))
                    .sum();
                assert_eq!(
                    l1, 1,
                    "Hilbert consecutive keys {} and {} not face-adjacent: {p:?} -> {coords:?}",
                    key - 1,
                    key
                );
            }
        }
        prev = Some(coords);
    }

    assert_eq!(seen_coords.len() as u128, total);
    // Key past the last index is refused.
    assert_eq!(
        curve.decode(dim, order, total),
        Err(CurveKeyRefusal::IndexOutOfRange {
            key: total,
            limit: total,
        })
    );
}

fn check_level_k_cells_are_intervals(curve: &dyn CurveKey, dim: usize, order: u8, k: u8) {
    let total: u128 = 1u128 << (dim * usize::from(order));
    let block_len: u128 = 1u128 << (dim * usize::from(k));
    let num_blocks = total / block_len;

    for b in 0..num_blocks {
        let start = b * block_len;
        let first_coords = curve.decode(dim, order, start).expect("start");
        let block_prefix: Vec<u32> = first_coords.iter().map(|&c| c >> k).collect();
        for offset in 0..block_len {
            let coords = curve.decode(dim, order, start + offset).expect("member");
            let prefix: Vec<u32> = coords.iter().map(|&c| c >> k).collect();
            assert_eq!(
                prefix, block_prefix,
                "cell of level {k} is not one contiguous interval of length 2^(d*k)"
            );
        }
    }
}

#[test]
fn hilbert_and_morton_satisfy_bijection_interval_prefix_and_adjacency_laws() {
    for &(dim, order) in &[(2usize, 3u8), (3usize, 2u8), (3usize, 3u8)] {
        check_bijection_and_parent_prefix(&SkillingHilbert, dim, order, true);
        check_bijection_and_parent_prefix(&MortonCurve, dim, order, false);
        for k in 1..order {
            check_level_k_cells_are_intervals(&SkillingHilbert, dim, order, k);
            check_level_k_cells_are_intervals(&MortonCurve, dim, order, k);
        }
    }
}

#[test]
fn key_of_octree_prefix_shifts_right_by_3_per_level_and_refuses_past_max_depth() {
    let sphere = SphereSdf { c: [0.1, -0.2, 0.3], r: 0.5 };
    let digest = sdf_shape_canonicalize(&sphere, 2).expect("canonicalize");

    for curve in [&SkillingHilbert as &dyn CurveKey, &MortonCurve as &dyn CurveKey] {
        for r in 0..(MANIFOLD_OCTREE_MAX_DEPTH as u8) {
            let kr = key_of_octree_prefix(digest, ResolutionLevel { bits: r }, curve).expect("r");
            let kr1 =
                key_of_octree_prefix(digest, ResolutionLevel { bits: r + 1 }, curve).expect("r+1");
            assert_eq!(kr, kr1 >> 3, "octree prefix shift law failed at r={r} for {}", curve.name());
        }
        assert_eq!(
            key_of_octree_prefix(
                digest,
                ResolutionLevel {
                    bits: (MANIFOLD_OCTREE_MAX_DEPTH as u8) + 1
                },
                curve
            ),
            Err(CurveKeyRefusal::DepthExceeded {
                depth: (MANIFOLD_OCTREE_MAX_DEPTH as u8) + 1,
                max_depth: MANIFOLD_OCTREE_MAX_DEPTH,
            })
        );
    }
}

#[test]
fn width_exceeded_and_d2xy_out_of_range_are_typed_refusals() {
    // 5 dimensions * 26 bits = 130 > 128 -> typed refusal.
    assert_eq!(
        SkillingHilbert.encode(&[0, 0, 0, 0, 0], 26),
        Err(CurveKeyRefusal::WidthExceeded {
            dim: 5,
            order: 26,
            max_bits: 128,
        })
    );
    assert_eq!(
        MortonCurve.decode(5, 26, 0),
        Err(CurveKeyRefusal::WidthExceeded {
            dim: 5,
            order: 26,
            max_bits: 128,
        })
    );
    // d2xy past the last index returns a typed refusal in place of (0, 0).
    assert!(d2xy(4, 256).is_err());
    assert!(d2xy(4, 259).is_err());
    // Default store curve matches SkillingHilbert on a 3D octree cell.
    let via_default = default_store_curve().encode(&[3, 5, 2], 3).expect("default store curve");
    let via_hilbert = SkillingHilbert.encode(&[3, 5, 2], 3).expect("hilbert");
    assert_eq!(via_default, via_hilbert);
    assert_eq!(default_store_curve().decode(3, 3, via_default), Ok(vec![3, 5, 2]));
}
