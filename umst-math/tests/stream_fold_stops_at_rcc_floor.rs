// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Stream fold stops at rcc floor.

use umst_math::stream_fold::{
    contract_surrogate, fold_until_rcc_floor, StreamFoldRefusal, RccFold,
};

#[test]
fn the_fold_consumes_exactly_the_chunks_up_to_the_stop_index() {
    let units = vec![10_000_u64; 20];
    let stop = fold_until_rcc_floor(&units, 0.5).expect("floor 1/2");
    let mut fold = RccFold::start(0.5).expect("floor 1/2");
    let mut consumed = 0usize;
    for &units in &units {
        consumed += 1;
        let crossed = fold.push_token_units(units);
        if crossed {
            break;
        }
    }
    assert_eq!(consumed, stop.stop_index);
    assert_eq!(consumed, 14);
    assert!(stop.stopped_on_floor);
    assert!(stop.residual < 0.5);
}

#[test]
fn the_surrogate_never_increases_along_the_fold() {
    let mut prior = 1.0;
    for _ in 0..14 {
        let next = contract_surrogate(prior, 10_000);
        assert!(next <= prior);
        prior = next;
    }
    assert!(prior < 0.5);
}

#[test]
fn a_floor_outside_the_unit_interval_is_refused() {
    let units = [1_u64];
    assert_eq!(
        fold_until_rcc_floor(&units, 1.5),
        Err(StreamFoldRefusal::FloorOutsideUnit)
    );
    assert_eq!(
        fold_until_rcc_floor(&units, -0.1),
        Err(StreamFoldRefusal::FloorOutsideUnit)
    );
    assert_eq!(
        fold_until_rcc_floor(&units, f64::NAN),
        Err(StreamFoldRefusal::FloorOutsideUnit)
    );
}

#[test]
fn a_unit_floor_stops_on_the_first_chunk() {
    let stop = fold_until_rcc_floor(&[1], 1.0).expect("floor 1");
    assert_eq!(stop.stop_index, 1);
    assert!(stop.stopped_on_floor);
    assert!(stop.residual < 1.0);
}
