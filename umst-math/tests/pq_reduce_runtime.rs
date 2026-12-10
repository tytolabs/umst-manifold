// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FORMAL-PQ-MODULAR-REDUCTION-BOUNDS on the crypto path: the reductions umst-math reaches are umst-constants'
//! own items, and they refuse the theorems' excluded edges there too.

use umst_math::crypto::pq_arith::reduce::{
    kem_barrett, DsaCaddqInput, DsaMontgomeryInput, DsaReduce32Input, KemMontgomeryInput,
};
use umst_math::crypto::pq_arith::PqArithRefusal;

#[test]
fn the_crypto_path_reaches_the_one_copy_of_each_reduction() {
    fn same<T>(a: T, b: T) {
        assert_eq!(std::any::type_name_of_val(&a), std::any::type_name_of_val(&b));
    }
    same(umst_constants::pq_arith::reduce::kem_barrett, kem_barrett);
    same(
        umst_constants::pq_arith::reduce::KemMontgomeryInput::new,
        KemMontgomeryInput::new,
    );
    same(
        umst_constants::pq_arith::reduce::DsaMontgomeryInput::new,
        DsaMontgomeryInput::new,
    );
    same(
        umst_constants::pq_arith::reduce::DsaReduce32Input::new,
        DsaReduce32Input::new,
    );
    same(
        umst_constants::pq_arith::reduce::DsaCaddqInput::new,
        DsaCaddqInput::new,
    );
}

#[test]
fn the_excluded_edges_are_refused_on_the_crypto_path() {
    let high = KemMontgomeryInput::HIGH_EXCLUSIVE;
    assert!(matches!(
        KemMontgomeryInput::new(high),
        Err(PqArithRefusal::InputOutOfRange { .. })
    ));
    assert_eq!(
        KemMontgomeryInput::new(high - 1).map(|i| i.reduce()),
        Ok(3160)
    );
    assert!(DsaMontgomeryInput::new(DsaMontgomeryInput::HIGH_EXCLUSIVE).is_err());
    assert!((-1664..=1664).contains(&kem_barrett(i16::MIN)));
}
