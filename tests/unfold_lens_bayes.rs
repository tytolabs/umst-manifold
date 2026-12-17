// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `UNFOLD-LENS-BAYES` (Laws L6, L13).

use umst_manifold::solve::atlas::{Atlas, MaterialState, Section};
use umst_manifold::solve::lens_bayes::{AtlasBayesLens, AtlasSolveLens, LensBayesRefusal};

#[test]
fn atlas_solve_lens_and_conjugate_bayesian_lens_compute_exact_sensitivity_and_kl() {
    let atlas = Atlas::new(Section::<u32> {
        cells: vec![MaterialState {
            cell_id: 1,
            level: 0,
            free_energy: 8.0,
            conserved_mass: 2.0,
        }],
        seams: Vec::new(),
    })
    .expect("atlas");

    let solve_lens = AtlasSolveLens { retention: 0.75 };
    let (next, view) = solve_lens.evaluate(&atlas, 1).expect("solve lens");
    assert!((view.forward_free_energy - 6.0).abs() < 1e-12);
    assert!((view.retention_sensitivity - 8.0).abs() < 1e-12);
    assert!((next.section().total_free_energy() - 6.0).abs() < 1e-12);

    let bayes = AtlasBayesLens {
        prior_mean: 5.0,
        prior_variance: 2.0,
        noise_variance: 2.0,
    };
    let post = bayes.condition(7.0).expect("posterior");
    assert!((post.mean - 6.0).abs() < 1e-12);
    assert!((post.variance - 1.0).abs() < 1e-12);
    assert!(post.kl_nats > 0.0);

    let bad_bayes = AtlasBayesLens {
        prior_mean: 0.0,
        prior_variance: -1.0,
        noise_variance: 1.0,
    };
    assert_eq!(
        bad_bayes.condition(1.0),
        Err(LensBayesRefusal::NonPositiveVariance(-1.0))
    );
}
