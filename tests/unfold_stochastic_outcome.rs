// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `UNFOLD-STOCHASTIC-OUTCOME` (Law L12).

use umst_manifold::solve::stochastic_outcome::{
    evaluate_stochastic_outcome, gelman_rubin_r_hat, StochasticOutcome, StochasticRefusal,
};

#[test]
fn well_mixed_chains_converge_and_separated_chains_stall_on_r_hat() {
    let a = [1.0, 1.1, 0.9, 1.02, 0.99];
    let b = [0.95, 1.05, 1.0, 0.98, 1.01];
    let r_hat = gelman_rubin_r_hat(&[&a, &b]).expect("r_hat");
    assert!(r_hat < 1.1, "expected mixed chains r_hat < 1.1, got {r_hat}");

    let conv = evaluate_stochastic_outcome(&[&a, &b], 0.05, 0.01, 1.1).expect("converged");
    assert!(matches!(
        conv,
        StochasticOutcome::Converged {
            coupled: true,
            ..
        }
    ));

    let c1 = [0.0, 0.01, -0.01, 0.0, 0.01];
    let c2 = [10.0, 10.01, 9.99, 10.0, 10.01];
    let stalled = evaluate_stochastic_outcome(&[&c1, &c2], 0.05, 0.01, 1.1).expect("stalled");
    assert!(matches!(stalled, StochasticOutcome::Stalled { .. }));

    assert_eq!(
        gelman_rubin_r_hat(&[&a]),
        Err(StochasticRefusal::InsufficientChains)
    );
}
