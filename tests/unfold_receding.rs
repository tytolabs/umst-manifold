// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `UNFOLD-RECEDING` (Law L3).

use umst_manifold::solve::receding::{certify_receding_horizon, RecedingRefusal};
use umst_manifold::solve::surrogate_certified::LyapunovCert;
use umst_algebra::ExactRat;

#[test]
fn receding_horizon_certifies_positive_barriers_and_terminal_lyapunov_and_refuses_violations() {
    let lyap = LyapunovCert {
        storage_before: ExactRat::int(10),
        storage_after: ExactRat::int(8),
        supply: ExactRat::int(1),
        dissipation: ExactRat::int(3),
    };
    let ok = certify_receding_horizon(&[0.5, 0.25, 0.4], lyap).expect("certified receding");
    assert_eq!(ok.horizon, 3);
    assert!((ok.min_barrier_margin - 0.25).abs() < 1e-12);

    assert_eq!(
        certify_receding_horizon(&[], lyap),
        Err(RecedingRefusal::EmptyHorizon)
    );
    assert_eq!(
        certify_receding_horizon(&[0.2, -0.05, 0.1], lyap),
        Err(RecedingRefusal::BarrierViolated {
            step: 1,
            margin: -0.05,
        })
    );

    let bad_lyap = LyapunovCert {
        storage_before: ExactRat::int(10),
        storage_after: ExactRat::int(15),
        supply: ExactRat::int(1),
        dissipation: ExactRat::int(0),
    };
    assert!(matches!(
        certify_receding_horizon(&[0.5, 0.4], bad_lyap),
        Err(RecedingRefusal::TerminalLyapunovFailed(_))
    ));
}
