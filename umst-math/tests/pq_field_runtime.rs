// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FORMAL-PQ-PRIME-FIELDS-AND-ROOTS on the crypto path: umst-math's `crypto::pq_arith` is umst-constants' one copy
//! (the same items, not a mirror), and the field facts hold through it.

use umst_math::crypto::pq_arith::field::{pow_mod, td_check, MLDSA_TD_BOUND, MLKEM_TD_BOUND};
use umst_math::crypto::pq_arith::integers::{PQ_MLDSA_Q, PQ_MLDSA_ZETA, PQ_MLKEM_Q, PQ_MLKEM_ZETA};
use umst_math::crypto::pq_arith::PqArithRefusal;

#[test]
fn the_crypto_path_reexports_the_one_copy() {
    // the same type: a value of one is a value of the other without conversion
    let r: umst_constants::pq_arith::PqArithRefusal = PqArithRefusal::CoefficientNotReduced {
        index: 0,
        value: 3329,
        modulus: 3329,
    };
    assert!(matches!(r, PqArithRefusal::CoefficientNotReduced { .. }));
    // the same function item: each fn item has its own zero-sized type, so this unifies only if both paths
    // name one function
    fn same<T>(a: T, b: T) {
        assert_eq!(std::any::type_name_of_val(&a), std::any::type_name_of_val(&b));
    }
    same(umst_constants::pq_arith::field::td_check, td_check);
    same(umst_constants::pq_arith::field::pow_mod, pow_mod);
    // the same row type and the same rows
    let rows: &[umst_constants::integers::IntegerRow] =
        umst_math::crypto::pq_arith::integers::INTEGER_ROWS;
    assert_eq!(rows, umst_constants::integers::INTEGER_ROWS);
}

#[test]
fn the_field_facts_hold_through_the_crypto_path() {
    assert!(td_check(u64::from(PQ_MLKEM_Q), MLKEM_TD_BOUND));
    assert!(td_check(u64::from(PQ_MLDSA_Q), MLDSA_TD_BOUND));
    let (qk, qd) = (u64::from(PQ_MLKEM_Q), u64::from(PQ_MLDSA_Q));
    assert_eq!(pow_mod(u64::from(PQ_MLKEM_ZETA), 128, qk), qk - 1);
    assert_eq!(pow_mod(u64::from(PQ_MLDSA_ZETA), 256, qd), qd - 1);
}
