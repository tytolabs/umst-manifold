// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! FORMAL-PQ-NTT-IS-NEGACYCLIC-MULTIPLICATION on the crypto path: the transforms umst-math reaches are
//! umst-constants' own items, and X·X^255 = X^256 = −1 holds through them in both rings.

use umst_math::crypto::pq_arith::integers::{PQ_MLDSA_Q, PQ_MLKEM_Q};
use umst_math::crypto::pq_arith::ntt::{DsaPoly, KemPoly, N};

#[test]
fn the_crypto_path_reaches_the_one_copy_of_each_transform() {
    fn same<T>(a: T, b: T) {
        assert_eq!(std::any::type_name_of_val(&a), std::any::type_name_of_val(&b));
    }
    same(umst_constants::pq_arith::ntt::KemPoly::ntt, KemPoly::ntt);
    same(
        umst_constants::pq_arith::ntt::KemPoly::ntt_inverse,
        KemPoly::ntt_inverse,
    );
    same(
        umst_constants::pq_arith::ntt::KemPoly::multiply_ntts,
        KemPoly::multiply_ntts,
    );
    same(umst_constants::pq_arith::ntt::DsaPoly::ntt, DsaPoly::ntt);
    same(
        umst_constants::pq_arith::ntt::DsaPoly::ntt_inverse,
        DsaPoly::ntt_inverse,
    );
    same(
        umst_constants::pq_arith::ntt::DsaPoly::multiply_ntt,
        DsaPoly::multiply_ntt,
    );
}

fn monomial(i: usize) -> [u32; N] {
    let mut c = [0u32; N];
    c[i] = 1;
    c
}

#[test]
fn x_times_x255_is_minus_one_in_both_rings() {
    let mut minus_one_kem = [0u32; N];
    minus_one_kem[0] = u32::from(PQ_MLKEM_Q) - 1;
    let (x, x255) = (
        KemPoly::new(monomial(1)).expect("reduced"),
        KemPoly::new(monomial(255)).expect("reduced"),
    );
    let p = x.ntt().multiply_ntts(&x255.ntt()).ntt_inverse();
    assert_eq!(p.coefficients(), &minus_one_kem);
    let mut minus_one_dsa = [0u32; N];
    minus_one_dsa[0] = PQ_MLDSA_Q - 1;
    let (x, x255) = (
        DsaPoly::new(monomial(1)).expect("reduced"),
        DsaPoly::new(monomial(255)).expect("reduced"),
    );
    let p = x.ntt().multiply_ntt(&x255.ntt()).ntt_inverse();
    assert_eq!(p.coefficients(), &minus_one_dsa);
}
