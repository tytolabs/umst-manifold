// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold fold blackbox functor tests (`FOLD-BLACKBOX-FUNCTOR`, Law L-C).

use umst_math::adaptive_fold_blackbox_functor::{BlackboxRefusal, PassiveSubdiagram};

#[test]
fn blackbox_functor_commutes_with_series_and_parallel_composition_and_refuses_active() {
    let a = PassiveSubdiagram::new(2.0).expect("passive a");
    let b = PassiveSubdiagram::new(6.0).expect("passive b");

    let par_lhs = a.compose_parallel(b).expect("par").blackbox();
    let par_rhs = a.blackbox().compose_parallel(b.blackbox()).expect("bb par");
    assert!((par_lhs.boundary_conductance - par_rhs.boundary_conductance).abs() < 1e-12);
    assert!((par_lhs.boundary_conductance - 8.0).abs() < 1e-12);

    let ser_lhs = a.compose_series(b).expect("ser").blackbox();
    let ser_rhs = a.blackbox().compose_series(b.blackbox()).expect("bb ser");
    assert!((ser_lhs.boundary_conductance - ser_rhs.boundary_conductance).abs() < 1e-12);
    assert!((ser_lhs.boundary_conductance - 1.5).abs() < 1e-12);

    let active = PassiveSubdiagram::new(-0.25);
    assert!(matches!(
        active,
        Err(BlackboxRefusal::NonPassiveConductance(_))
    ));
}
