// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold guaranteed equilibrated estimator tests (`GUARANTEED-ESTIMATOR-EQUILIBRATED`).

use umst_algebra::ExactRat;
use umst_manifold::solve::adaptive_guaranteed_estimator_equilibrated::{
    certify_frictional_contact, certify_prager_synge, EquilibratedRefusal,
};

#[test]
fn prager_synge_and_frictional_contact_bounds_certify_and_refuse_violations() {
    let ps = certify_prager_synge(
        ExactRat::new(1, 1000).expect("rat"),
        ExactRat::new(1, 100).expect("rat"),
        ExactRat::new(3, 10).expect("rat"),
        ExactRat::new(1, 10).expect("rat"),
    )
    .expect("valid Prager-Synge");
    assert_eq!(ps.guaranteed_upper_sq, ExactRat::new(4, 10).expect("rat"));

    let bad_eq = certify_prager_synge(
        ExactRat::new(5, 100).expect("rat"),
        ExactRat::new(1, 100).expect("rat"),
        ExactRat::new(3, 10).expect("rat"),
        ExactRat::new(1, 10).expect("rat"),
    );
    assert!(matches!(
        bad_eq,
        Err(EquilibratedRefusal::EquilibriumResidualExceeded)
    ));

    let fc = certify_frictional_contact(
        ExactRat::int(10),
        ExactRat::new(3, 10).expect("rat"),
        ExactRat::int(3),
        ExactRat::new(2, 10).expect("rat"),
        ExactRat::new(1, 20).expect("rat"),
    )
    .expect("valid frictional contact");
    assert_eq!(fc.guaranteed_upper_sq, ExactRat::new(1, 4).expect("rat"));

    let slip_violation = certify_frictional_contact(
        ExactRat::int(10),
        ExactRat::new(3, 10).expect("rat"),
        ExactRat::int(4),
        ExactRat::new(2, 10).expect("rat"),
        ExactRat::new(1, 20).expect("rat"),
    );
    assert!(matches!(
        slip_violation,
        Err(EquilibratedRefusal::FrictionConeViolated)
    ));
}
