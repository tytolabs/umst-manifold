// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The runtime curve against its proved laws (umst-formal rows hilbert2.*, proved for every order n in Lean, Coq,
//! Agda and Haskell): the order-3 table evaluated from the Lean definition, the round trip in both directions and the
//! locality of every step on every order up to 8 (the persist key's order), and the refusal of indices, cells and
//! orders outside the grid (the old kernel sent d = 259 at order 4 to the origin).

use umst_math::manifold::ManifoldError;
use umst_math::manifold::hilbert::{d2xy, manhattan, xy2d, HILBERT_MAX_ORDER};

/// Persist key order of umst-urge (`PERSIST_HILBERT_BITS`) and the policy cap of `HilbertCurve::new_2d`.
const ORDER_CHECKED: u8 = 8;

/// `d2xy 3 d` for d in 0..64, printed by `#eval (List.range (cells 3)).map (fun d => d2xy 3 d)` over
/// `UMST.Urge.HilbertPersist.d2xy` (umst-formal Lean/Urge/HilbertPersist.lean).
const PROVED_ORDER_3: [(u32, u32); 64] = [
    (0, 0),
    (0, 1),
    (1, 1),
    (1, 0),
    (2, 0),
    (3, 0),
    (3, 1),
    (2, 1),
    (2, 2),
    (3, 2),
    (3, 3),
    (2, 3),
    (1, 3),
    (1, 2),
    (0, 2),
    (0, 3),
    (0, 4),
    (1, 4),
    (1, 5),
    (0, 5),
    (0, 6),
    (0, 7),
    (1, 7),
    (1, 6),
    (2, 6),
    (2, 7),
    (3, 7),
    (3, 6),
    (3, 5),
    (2, 5),
    (2, 4),
    (3, 4),
    (4, 4),
    (5, 4),
    (5, 5),
    (4, 5),
    (4, 6),
    (4, 7),
    (5, 7),
    (5, 6),
    (6, 6),
    (6, 7),
    (7, 7),
    (7, 6),
    (7, 5),
    (6, 5),
    (6, 4),
    (7, 4),
    (7, 3),
    (7, 2),
    (6, 2),
    (6, 3),
    (5, 3),
    (4, 3),
    (4, 2),
    (5, 2),
    (5, 1),
    (4, 1),
    (4, 0),
    (5, 0),
    (6, 0),
    (6, 1),
    (7, 1),
    (7, 0),
];

fn cells(n: u8) -> u32 {
    1u32 << (2 * u32::from(n))
}

fn side(n: u8) -> u32 {
    1u32 << n
}

#[test]
fn runtime_matches_the_proved_order_3_table() -> Result<(), ManifoldError> {
    for (d, want) in (0u32..).zip(PROVED_ORDER_3) {
        assert_eq!(d2xy(3, d)?, want, "d = {d}");
    }
    Ok(())
}

#[test]
fn round_trip_on_every_order_up_to_the_persist_order() -> Result<(), ManifoldError> {
    for n in 0..=ORDER_CHECKED {
        for d in 0..cells(n) {
            let (x, y) = d2xy(n, d)?;
            assert!(x < side(n) && y < side(n), "n = {n}, d = {d}");
            assert_eq!(xy2d(n, x, y)?, d, "n = {n}, d = {d}");
        }
        for x in 0..side(n) {
            for y in 0..side(n) {
                assert_eq!(d2xy(n, xy2d(n, x, y)?)?, (x, y), "n = {n}");
            }
        }
    }
    Ok(())
}

#[test]
fn consecutive_indices_are_four_adjacent() -> Result<(), ManifoldError> {
    for n in 0..=ORDER_CHECKED {
        for d in 1..cells(n) {
            assert_eq!(manhattan(d2xy(n, d - 1)?, d2xy(n, d)?), 1, "n = {n}, d = {d}");
        }
    }
    Ok(())
}

#[test]
fn out_of_range_is_refused_not_the_origin() {
    assert_eq!(d2xy(4, 259), Err(ManifoldError::OutOfRange(259, 255)));
    for n in 0..=ORDER_CHECKED {
        assert_eq!(d2xy(n, cells(n)), Err(ManifoldError::OutOfRange(cells(n), cells(n) - 1)));
        assert_eq!(xy2d(n, side(n), 0), Err(ManifoldError::OutOfRange(side(n), side(n) - 1)));
        assert_eq!(xy2d(n, 0, side(n)), Err(ManifoldError::OutOfRange(side(n), side(n) - 1)));
    }
    let past = HILBERT_MAX_ORDER + 1;
    assert_eq!(d2xy(past, 0), Err(ManifoldError::OutOfRange(u32::from(past), u32::from(HILBERT_MAX_ORDER))));
    assert_eq!(xy2d(past, 0, 0), Err(ManifoldError::OutOfRange(u32::from(past), u32::from(HILBERT_MAX_ORDER))));
    assert_eq!(d2xy(HILBERT_MAX_ORDER, u32::MAX).map(|_| ()), Ok(()));
}
