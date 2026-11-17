// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Profile `L D Lᵀ` and certified generalised eigenpairs against closed-form spectra.
//!
//! References: the spring chain `tridiag(−1, 2, −1)` has `λ_j = 2 − 2 cos(jπ/(n+1))`; the linear two-node bar
//! with consistent mass has the discrete spectrum `λ_j = (6/h²)(1 − cos θ_j)/(2 + cos θ_j)` with `θ_j = jπ/N`
//! (fixed–fixed, `j = 1…N−1`; free–free, `j = 0…N`), per unit `E/ρ` (Hughes, *The Finite Element Method*, 2000,
//! §9.2, dispersion of the consistent-mass linear element).

use std::f64::consts::PI;

use umst_math::generalized_eigen::{
    lowest_eigenpairs, mass_norm, progress_window_len, rounding_gamma, sturm_count,
    tridiagonal_eigen, Completeness, Deflation, EigenBound, EigenRefuse, EigenRequest, MassNorm,
    Pencil, SturmEvidence, SturmTrial, SturmUpper, UncheckedReason,
};
use umst_math::profile_ldlt::{
    ldlt, spd_factor, Clique, Inertia, ProfilePattern, ProfileRefuse, SymmetricProfile,
};
use umst_math::solve_combinator::{EnergyBudget, FixedJouleMeter, ProblemTolerance, SolveOutcome};

fn budget() -> EnergyBudget {
    EnergyBudget::from_joules_at(1.0e6, 300.0).expect("budget")
}

fn meter() -> FixedJouleMeter {
    FixedJouleMeter::from_joules(1.0e-3).expect("meter")
}

/// Two-node bar elements on `nodes` nodes; `fixed_ends` removes both end nodes.
fn bar(n_el: usize, fixed_ends: bool) -> (SymmetricProfile, SymmetricProfile) {
    let h = 1.0 / n_el as f64;
    let ke = [1.0 / h, -1.0 / h, -1.0 / h, 1.0 / h];
    let me = [2.0 * h / 6.0, h / 6.0, h / 6.0, 2.0 * h / 6.0];
    let dof = |node: usize| -> Option<usize> {
        if fixed_ends {
            (node > 0 && node < n_el).then(|| node - 1)
        } else {
            Some(node)
        }
    };
    let n = if fixed_ends { n_el - 1 } else { n_el + 1 };
    // Keep only the free rows and columns of each element block.
    let cliques: Vec<(Vec<usize>, Vec<f64>, Vec<f64>)> = (0..n_el)
        .map(|e| {
            let local: Vec<(usize, usize)> = [e, e + 1]
                .iter()
                .enumerate()
                .filter_map(|(a, &node)| dof(node).map(|d| (a, d)))
                .collect();
            let dofs: Vec<usize> = local.iter().map(|&(_, d)| d).collect();
            let pick = |blk: &[f64; 4]| -> Vec<f64> {
                local
                    .iter()
                    .flat_map(|&(a, _)| local.iter().map(move |&(b, _)| blk[a * 2 + b]))
                    .collect()
            };
            (dofs, pick(&ke), pick(&me))
        })
        .collect();
    let pattern =
        ProfilePattern::from_cliques(n, cliques.iter().map(|c| c.0.as_slice())).expect("pattern");
    let k = pattern
        .assemble(cliques.iter().map(|c| Clique {
            dofs: &c.0,
            block: &c.1,
        }))
        .expect("K");
    let m = pattern
        .assemble(cliques.iter().map(|c| Clique {
            dofs: &c.0,
            block: &c.2,
        }))
        .expect("M");
    (k, m)
}

fn bar_exact(n_el: usize, j: usize) -> f64 {
    let h = 1.0 / n_el as f64;
    let t = j as f64 * PI / n_el as f64;
    (6.0 / (h * h)) * (1.0 - t.cos()) / (2.0 + t.cos())
}

fn converged<X>(o: SolveOutcome<X>) -> X {
    match o {
        SolveOutcome::Converged { x, .. } => x,
        SolveOutcome::Stalled { .. } => panic!("stalled"),
        SolveOutcome::BudgetSpent { .. } => panic!("budget spent"),
    }
}

#[test]
fn profile_matches_dense_and_ldlt_solves() {
    // Random-looking symmetric positive definite matrix from overlapping 3-cliques with a diagonal boost.
    let n = 9;
    let cliques: Vec<(Vec<usize>, Vec<f64>)> = (0..n - 2)
        .map(|i| {
            let dofs = vec![i, i + 1, i + 2];
            let a = 1.0 + i as f64 * 0.37;
            let block = vec![
                4.0 * a,
                -a,
                0.5,
                -a,
                4.0 * a,
                -0.3 * a,
                0.5,
                -0.3 * a,
                4.0 * a,
            ];
            (dofs, block)
        })
        .collect();
    let pattern =
        ProfilePattern::from_cliques(n, cliques.iter().map(|c| c.0.as_slice())).expect("pattern");
    let a = pattern
        .assemble(cliques.iter().map(|c| Clique {
            dofs: &c.0,
            block: &c.1,
        }))
        .expect("A");
    let dense = |i: usize, j: usize| -> f64 {
        cliques
            .iter()
            .filter_map(|(d, b)| {
                let p = d.iter().position(|&x| x == i)?;
                let q = d.iter().position(|&x| x == j)?;
                Some(b[p * 3 + q])
            })
            .sum()
    };
    (0..n).for_each(|i| (0..n).for_each(|j| assert!((a.get(i, j) - dense(i, j)).abs() < 1e-14)));
    let x_true: Vec<f64> = (0..n).map(|i| (i as f64 * 0.7).sin() + 0.2).collect();
    let b = a.mul(&x_true).expect("b");
    let x = spd_factor(&a).expect("spd").solve(&b).expect("solve");
    let err = x
        .iter()
        .zip(&x_true)
        .map(|(p, q)| (p - q).abs())
        .fold(0.0, f64::max);
    assert!(err < 1e-12, "solve error {err}");
}

#[test]
fn inertia_counts_eigenvalues_below_a_shift() {
    let (k, m) = bar(20, true);
    // Between the third and fourth eigenvalues exactly three lie below.
    let tau = 0.5 * (bar_exact(20, 3) + bar_exact(20, 4));
    let f = ldlt(&k.combine(1.0, &m, -tau).expect("pencil")).expect("factor");
    assert_eq!(f.inertia().negative, 3);
    assert_eq!(f.inertia().positive, 16);
}

#[test]
fn singular_and_indefinite_matrices_refuse() {
    let pattern = ProfilePattern::from_cliques(2, [&[0_usize, 1][..]]).expect("pattern");
    let singular = pattern
        .assemble([Clique {
            dofs: &[0, 1],
            block: &[1.0, 1.0, 1.0, 1.0],
        }])
        .expect("A");
    assert_eq!(
        ldlt(&singular),
        Err(ProfileRefuse::NearZeroPivot { row: 1 })
    );
    let indefinite = pattern
        .assemble([Clique {
            dofs: &[0, 1],
            block: &[1.0, 2.0, 2.0, 1.0],
        }])
        .expect("A");
    assert_eq!(
        spd_factor(&indefinite),
        Err(ProfileRefuse::NotPositiveDefinite { row: 1 })
    );
    assert_eq!(ldlt(&indefinite).expect("ldlt").inertia().negative, 1);
    assert_eq!(
        ProfilePattern::from_cliques(2, [&[0_usize, 2][..]]),
        Err(ProfileRefuse::IndexOutOfRange { index: 2 })
    );
}

#[test]
fn tridiagonal_ql_matches_the_spring_chain() {
    let n = 7;
    let (values, vectors) = tridiagonal_eigen(&vec![2.0; n], &vec![-1.0; n - 1]).expect("ql");
    for (j, v) in values.iter().enumerate() {
        let exact = 2.0 - 2.0 * ((j + 1) as f64 * PI / (n + 1) as f64).cos();
        assert!((v - exact).abs() < 1e-13, "λ_{j} = {v}, exact {exact}");
    }
    // Columns are orthonormal.
    for a in 0..n {
        for b in 0..n {
            let d: f64 = (0..n).map(|r| vectors[r][a] * vectors[r][b]).sum();
            assert!((d - if a == b { 1.0 } else { 0.0 }).abs() < 1e-12);
        }
    }
}

#[test]
fn fixed_bar_lowest_modes_are_certified_and_complete() {
    let n_el = 60;
    let (k, m) = bar(n_el, true);
    let request = EigenRequest {
        wanted: 5,
        shift: -1.0,
        deflation: Vec::new(),
        tolerance: ProblemTolerance::from_problem(1.0, 1e-10).expect("tol"),
    };
    let sol = converged(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &request, budget(), &meter()).expect("solve"),
    );
    assert_eq!(sol.pairs.len(), 5);
    assert!(
        matches!(sol.completeness, Completeness::Certified { below: 5, .. }),
        "{:?}",
        sol.completeness
    );
    for (j, p) in sol.pairs.iter().enumerate() {
        let exact = bar_exact(n_el, j + 1);
        assert!(
            p.lower <= exact && exact <= p.upper,
            "mode {j}: [{}, {}] misses {exact}",
            p.lower,
            p.upper
        );
        assert!(
            (p.lambda - exact).abs() <= 1e-9 * exact,
            "mode {j}: {} vs {exact}",
            p.lambda
        );
        assert_eq!(p.bound, EigenBound::KatoTemple);
    }
}

#[test]
fn free_bar_deflates_the_rigid_mode_and_tightens_with_kato_temple() {
    let n_el = 40;
    let (k, m) = bar(n_el, false);
    let rigid = Deflation {
        vector: vec![1.0; n_el + 1],
    };
    let request = EigenRequest {
        wanted: 4,
        shift: -1.0,
        deflation: vec![rigid],
        tolerance: ProblemTolerance::from_problem(1.0, 1e-10).expect("tol"),
    };
    let sol = converged(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &request, budget(), &meter()).expect("solve"),
    );
    assert_eq!(sol.deflated.len(), 1);
    assert!(
        sol.deflated[0].lambda.abs() < 1e-10,
        "rigid mode Rayleigh quotient {}",
        sol.deflated[0].lambda
    );
    assert!(
        matches!(sol.completeness, Completeness::Certified { below: 5, .. }),
        "{:?}",
        sol.completeness
    );
    for (j, p) in sol.pairs.iter().enumerate() {
        let exact = bar_exact(n_el, j + 1);
        assert!(p.lower <= exact && exact <= p.upper, "mode {j}");
        assert_eq!(
            p.bound,
            EigenBound::KatoTemple,
            "mode {j} must be tightened"
        );
        assert!(
            p.upper - p.lower < 2.0 * (p.residual + p.rounding),
            "mode {j}: Kato–Temple must narrow the Weinstein width"
        );
    }
}

#[test]
fn shift_above_the_spectrum_refuses() {
    let (k, m) = bar(10, true);
    let request = EigenRequest {
        wanted: 2,
        shift: bar_exact(10, 1) + 1.0,
        deflation: Vec::new(),
        tolerance: ProblemTolerance::from_problem(1.0, 1e-8).expect("tol"),
    };
    assert_eq!(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &request, budget(), &meter()).err(),
        Some(EigenRefuse::ShiftNotBelowSpectrum { below: 1 })
    );
}

#[test]
fn malformed_requests_refuse() {
    let (k, m) = bar(10, true);
    let tol = ProblemTolerance::from_problem(1.0, 1e-8).expect("tol");
    let none = EigenRequest {
        wanted: 0,
        shift: -1.0,
        deflation: Vec::new(),
        tolerance: tol,
    };
    assert_eq!(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &none, budget(), &meter()).err(),
        Some(EigenRefuse::WantedOutOfRange)
    );
    let bad = EigenRequest {
        wanted: 1,
        shift: -1.0,
        deflation: vec![Deflation {
            vector: vec![1.0; 3],
        }],
        tolerance: tol,
    };
    assert_eq!(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &bad, budget(), &meter()).err(),
        Some(EigenRefuse::DeflationInvalid)
    );
}

#[test]
fn owned_and_borrowed_cliques_assemble_the_same_matrix() {
    let cliques: Vec<(Vec<usize>, Vec<f64>)> = (0..5)
        .map(|i| (vec![i, i + 2], vec![3.0 + i as f64, -1.0, -1.0, 2.0]))
        .collect();
    let pattern =
        ProfilePattern::from_cliques(7, cliques.iter().map(|c| c.0.clone())).expect("pattern");
    let borrowed = pattern
        .assemble(cliques.iter().map(|c| Clique {
            dofs: &c.0,
            block: &c.1,
        }))
        .expect("A");
    let owned = pattern.assemble_owned(cliques).expect("A");
    assert_eq!(borrowed, owned);
}

/// Two uncoupled spring chains of `n` masses each; the second chain's springs scaled by `1 + split`.
fn twin_chains(n: usize, split: f64) -> (SymmetricProfile, SymmetricProfile) {
    let mut cliques: Vec<(Vec<usize>, Vec<f64>, Vec<f64>)> = Vec::new();
    for (block, k) in [(0, 1.0), (1, 1.0 + split)] {
        let base = block * n;
        // Fixed–fixed chain: diagonal 2k, off-diagonal −k, as element pairs plus end springs.
        for i in 0..n - 1 {
            cliques.push((
                vec![base + i, base + i + 1],
                vec![k, -k, -k, k],
                vec![0.5, 0.0, 0.0, 0.5],
            ));
        }
        cliques.push((vec![base], vec![k], vec![0.5]));
        cliques.push((vec![base + n - 1], vec![k], vec![0.5]));
    }
    let pattern = ProfilePattern::from_cliques(2 * n, cliques.iter().map(|c| c.0.as_slice()))
        .expect("pattern");
    let k = pattern
        .assemble(cliques.iter().map(|c| Clique {
            dofs: &c.0,
            block: &c.1,
        }))
        .expect("K");
    let m = pattern
        .assemble(cliques.iter().map(|c| Clique {
            dofs: &c.0,
            block: &c.2,
        }))
        .expect("M");
    (k, m)
}

#[test]
fn near_double_eigenvalues_are_bounded_as_a_cluster() {
    let n = 30;
    let split = 1e-13;
    let (k, m) = twin_chains(n, split);
    let request = EigenRequest {
        wanted: 4,
        shift: -1.0,
        deflation: Vec::new(),
        tolerance: ProblemTolerance::from_problem(1.0, 1e-12).expect("tol"),
    };
    let sol = converged(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &request, budget(), &meter()).expect("solve"),
    );
    let exact = |j: usize, s: f64| (1.0 + s) * (2.0 - 2.0 * (j as f64 * PI / (n + 1) as f64).cos());
    assert!(
        matches!(sol.completeness, Completeness::Certified { below: 4, .. }),
        "{:?}",
        sol.completeness
    );
    assert_eq!(sol.shortfall, 0);
    for p in &sol.pairs {
        let j = if p.lambda < 0.5 * (exact(1, 0.0) + exact(2, 0.0)) {
            1
        } else {
            2
        };
        assert!(
            p.lower <= exact(j, 0.0) && exact(j, split) <= p.upper,
            "{p:?} misses chain {j}"
        );
    }
    assert!(
        sol.pairs.iter().any(|p| p.bound == EigenBound::Cluster),
        "overlapping pairs must form a cluster"
    );
    eprintln!(
        "near-double: {:?}, {} pairs, shortfall {}",
        sol.completeness,
        sol.pairs.len(),
        sol.shortfall
    );
}

#[test]
fn a_missed_copy_of_a_double_eigenvalue_is_never_certified() {
    let (k, m) = twin_chains(20, 0.0);
    let request = EigenRequest {
        wanted: 1,
        shift: -1.0,
        deflation: Vec::new(),
        tolerance: ProblemTolerance::from_problem(1.0, 1e-10).expect("tol"),
    };
    let sol = converged(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &request, budget(), &meter()).expect("solve"),
    );
    // λ₁ has multiplicity two and one pair was asked for: the Sturm count must run and find two below τ (a
    // count that never ran would read Unchecked or Certified).
    assert!(
        matches!(
            sol.completeness,
            Completeness::Missed {
                below: 2,
                found: 1,
                ..
            }
        ),
        "{:?}",
        sol.completeness
    );
}

/// A dense symmetric matrix as one clique over all rows (row-major `n × n`).
fn dense(n: usize, entries: &[f64]) -> SymmetricProfile {
    let dofs: Vec<usize> = (0..n).collect();
    ProfilePattern::from_cliques(n, [dofs.as_slice()])
        .expect("pattern")
        .assemble([Clique {
            dofs: &dofs,
            block: entries,
        }])
        .expect("matrix")
}

fn request(wanted: usize, shift: f64) -> EigenRequest {
    EigenRequest {
        wanted,
        shift,
        deflation: Vec::new(),
        tolerance: ProblemTolerance::from_problem(1.0, 1e-10).expect("tol"),
    }
}

#[test]
fn a_mass_matrix_that_is_not_positive_definite_refuses_with_its_row() {
    let k = dense(2, &[2.0, -1.0, -1.0, 2.0]);
    // Pivots 1 and 1 − 4 = −3: indefinite at row 1.
    let indefinite = dense(2, &[1.0, 2.0, 2.0, 1.0]);
    // Pivots 1 and 1 − 1 = 0: singular at row 1.
    let singular = dense(2, &[1.0, 1.0, 1.0, 1.0]);
    // First pivot −1: negative definite, refused at row 0.
    let negative = dense(2, &[-1.0, 0.0, 0.0, -1.0]);
    for (m, row) in [(&indefinite, 1), (&singular, 1), (&negative, 0)] {
        assert_eq!(
            lowest_eigenpairs(Pencil { k: &k, m }, &request(1, -1.0), budget(), &meter()).err(),
            Some(EigenRefuse::MassNotPositiveDefinite { row })
        );
    }
}

#[test]
fn a_shift_exactly_at_an_eigenvalue_refuses_with_the_pivot_row() {
    // K = diag(1, 2, 3), M = I: the shift 2 is the second eigenvalue, and the pivot of row 1 is exactly zero.
    let k = dense(3, &[1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0]);
    let m = dense(3, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        lowest_eigenpairs(
            Pencil { k: &k, m: &m },
            &request(1, 2.0),
            budget(),
            &meter()
        )
        .err(),
        Some(EigenRefuse::Profile(ProfileRefuse::NearZeroPivot {
            row: 1
        }))
    );
    // One step to either side the factor exists and the entry check counts what lies below.
    assert_eq!(
        lowest_eigenpairs(
            Pencil { k: &k, m: &m },
            &request(1, 2.5),
            budget(),
            &meter()
        )
        .err(),
        Some(EigenRefuse::ShiftNotBelowSpectrum { below: 2 })
    );
}

#[test]
fn inertia_of_an_all_negative_factor_counts_every_row() {
    let (k, m) = bar(8, true);
    let n = k.n();
    let minus_k = k.combine(-1.0, &m, 0.0).expect("−K");
    assert_eq!(
        ldlt(&minus_k).expect("factor").inertia(),
        Inertia {
            negative: n,
            positive: 0
        }
    );
    assert_eq!(
        spd_factor(&minus_k).err(),
        Some(ProfileRefuse::NotPositiveDefinite { row: 0 })
    );
    // A shift above the whole spectrum: every pivot of K − σM is negative and the solver names the count.
    assert_eq!(
        lowest_eigenpairs(
            Pencil { k: &k, m: &m },
            &request(1, bar_exact(8, 7) + 1.0),
            budget(),
            &meter()
        )
        .err(),
        Some(EigenRefuse::ShiftNotBelowSpectrum { below: n })
    );
}

/// `tridiag(1, 2, 1)` of order 3 with `M = I`: eigenvalues `2 − √2`, `2`, `2 + √2`. Its leading `2 × 2` block
/// has eigenvalues 1 and 3, and its leading `1 × 1` block has eigenvalue 2, so the unpivoted factor of `K − τI`
/// has an exactly zero pivot at row 1 for `τ = 1` and at row 0 for `τ = 2`.
fn chain3() -> (SymmetricProfile, SymmetricProfile) {
    (
        dense(3, &[2.0, 1.0, 0.0, 1.0, 2.0, 1.0, 0.0, 1.0, 2.0]),
        dense(3, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
    )
}

#[test]
fn sturm_falls_back_to_the_lower_third_after_a_near_zero_midpoint_pivot() {
    let (k, m) = chain3();
    let pencil = Pencil { k: &k, m: &m };
    // Gap (0.75, 1.25): the midpoint is exactly 1, where the pivot of row 1 vanishes; the lower third,
    // 0.75 + 0.5/3, has one eigenvalue (2 − √2 ≈ 0.586) below it.
    let third = 0.75 + 0.5 / 3.0;
    let evidence = SturmEvidence {
        upper: SturmUpper::NextRitz(1.25),
        trial: SturmTrial::LowerThird {
            midpoint: ProfileRefuse::NearZeroPivot { row: 1 },
        },
    };
    assert_eq!(
        sturm_count(pencil, 1, (0.5, 0.75), Some(1.25)),
        Completeness::Certified {
            tau: third,
            below: 1,
            evidence
        }
    );
    // The same fallback reports a disagreeing count as missed, never as certified.
    assert_eq!(
        sturm_count(pencil, 0, (0.5, 0.75), Some(1.25)),
        Completeness::Missed {
            tau: third,
            below: 1,
            found: 0,
            evidence
        }
    );
    // A gap whose midpoint factors is counted there: (0.75, 1.75) has midpoint 1.25.
    assert_eq!(
        sturm_count(pencil, 1, (0.5, 0.75), Some(1.75)),
        Completeness::Certified {
            tau: 1.25,
            below: 1,
            evidence: SturmEvidence {
                upper: SturmUpper::NextRitz(1.75),
                trial: SturmTrial::Midpoint,
            },
        }
    );
}

#[test]
fn sturm_carries_both_refusals_when_no_trial_shift_factors() {
    let (k, m) = chain3();
    let pencil = Pencil { k: &k, m: &m };
    // Gap (−1, 5): midpoint 2 (zero pivot at row 0) and lower third 1 (zero pivot at row 1).
    assert_eq!(
        sturm_count(pencil, 0, (-2.0, -1.0), Some(5.0)),
        Completeness::Unchecked {
            reason: UncheckedReason::ShiftRefused {
                midpoint: ProfileRefuse::NearZeroPivot { row: 0 },
                third: Some(ProfileRefuse::NearZeroPivot { row: 1 }),
            }
        }
    );
    // A refusal that is not a near-zero pivot is not retried: an infinite upper end makes τ infinite.
    assert_eq!(
        sturm_count(pencil, 0, (-2.0, -1.0), Some(f64::INFINITY)),
        Completeness::Unchecked {
            reason: UncheckedReason::ShiftRefused {
                midpoint: ProfileRefuse::NonFinite,
                third: None,
            }
        }
    );
    // No gap: the upper end at or below the last interval, or not a number.
    for next in [0.75, 0.5, f64::NAN] {
        let got = sturm_count(pencil, 1, (0.5, 0.75), Some(next));
        assert!(
            matches!(
                got,
                Completeness::Unchecked {
                    reason: UncheckedReason::NoGap {
                        upper: SturmUpper::NextRitz(_)
                    }
                }
            ),
            "{got:?}"
        );
    }
}

#[test]
fn no_next_ritz_value_is_a_typed_probe() {
    let (k, m) = chain3();
    let pencil = Pencil { k: &k, m: &m };
    // Directly: the probe lies one interval width above the last interval, τ at the midpoint of that gap.
    assert_eq!(
        sturm_count(pencil, 1, (0.5, 0.75), None),
        Completeness::Certified {
            tau: 0.875,
            below: 1,
            evidence: SturmEvidence {
                upper: SturmUpper::Probe(1.0),
                trial: SturmTrial::Midpoint,
            },
        }
    );
    // A zero-width interval at zero leaves no probe above it: typed, not a default shift.
    assert_eq!(
        sturm_count(pencil, 0, (0.0, 0.0), None),
        Completeness::Unchecked {
            reason: UncheckedReason::NoGap {
                upper: SturmUpper::Probe(0.0)
            }
        }
    );
    // Through the solver: asking for every pair leaves no Ritz value above the wanted ones.
    let sol =
        converged(lowest_eigenpairs(pencil, &request(3, -1.0), budget(), &meter()).expect("solve"));
    assert_eq!(sol.pairs.len(), 3);
    let exact = [2.0 - 2.0_f64.sqrt(), 2.0, 2.0 + 2.0_f64.sqrt()];
    for (p, e) in sol.pairs.iter().zip(exact) {
        assert!(p.lower <= e && e <= p.upper, "{p:?} misses {e}");
    }
    match sol.completeness {
        Completeness::Certified {
            tau,
            below: 3,
            evidence:
                SturmEvidence {
                    upper: SturmUpper::Probe(probe),
                    trial: SturmTrial::Midpoint,
                },
        } => {
            let last = sol.pairs.last().expect("last");
            assert!(last.upper < tau && tau < probe, "τ {tau}, probe {probe}");
        }
        other => panic!("{other:?}"),
    }
    // With a next Ritz value the same solver reports it as the upper end.
    let two =
        converged(lowest_eigenpairs(pencil, &request(2, -1.0), budget(), &meter()).expect("solve"));
    assert!(
        matches!(
            two.completeness,
            Completeness::Certified {
                below: 2,
                evidence: SturmEvidence {
                    upper: SturmUpper::NextRitz(_),
                    trial: SturmTrial::Midpoint
                },
                ..
            }
        ),
        "{:?}",
        two.completeness
    );
}

#[test]
fn lanczos_breakdown_at_step_one_is_reported_as_shortfall_and_missed() {
    // K = 2M: every vector is an eigenvector of eigenvalue 2, so the Krylov space is invariant after one step.
    let (_, m) = bar(8, true);
    let k = m.combine(2.0, &m, 0.0).expect("K");
    let n = m.n();
    let pencil = Pencil { k: &k, m: &m };
    let one =
        converged(lowest_eigenpairs(pencil, &request(1, -1.0), budget(), &meter()).expect("solve"));
    assert_eq!(one.pairs.len(), 1);
    assert_eq!(one.shortfall, 0);
    let p = &one.pairs[0];
    assert!(
        p.lower <= 2.0 && 2.0 <= p.upper && (p.lambda - 2.0).abs() < 1e-12,
        "{p:?}"
    );
    // One pair found, `n` eigenvalues at 2: the count runs at a probe (no next Ritz value) and reports the rest.
    match one.completeness {
        Completeness::Missed {
            below,
            found: 1,
            evidence:
                SturmEvidence {
                    upper: SturmUpper::Probe(_),
                    ..
                },
            ..
        } => assert_eq!(below, n),
        other => panic!("{other:?}"),
    }
    // Three wanted, one deliverable: the breakdown is a shortfall of two, never three invented pairs.
    let three =
        converged(lowest_eigenpairs(pencil, &request(3, -1.0), budget(), &meter()).expect("solve"));
    assert_eq!(three.pairs.len(), 1);
    assert_eq!(three.shortfall, 2);
    assert!(
        !matches!(three.completeness, Completeness::Certified { .. }),
        "{:?}",
        three.completeness
    );
}

#[test]
fn mass_norm_types_zero_and_refuses_a_negative_quadratic_form() {
    let identity = dense(2, &[1.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        mass_norm(&identity, &[3.0, 4.0]),
        Ok(MassNorm::Positive(5.0))
    );
    assert_eq!(
        mass_norm(&identity, &[0.0, 0.0]),
        Ok(MassNorm::ZeroWithinRounding)
    );
    // M = [[1, 2], [2, 1]] on w = (1, −1): wᵀMw = −2, far outside rounding. A clamp would report norm 0.
    let indefinite = dense(2, &[1.0, 2.0, 2.0, 1.0]);
    assert_eq!(
        mass_norm(&indefinite, &[1.0, -1.0]),
        Err(EigenRefuse::MassIndefinite)
    );
    // The same M on w = (1, 1) is positive: the refusal belongs to the vector, as the type says.
    assert_eq!(
        mass_norm(&indefinite, &[1.0, 1.0]),
        Ok(MassNorm::Positive(6.0_f64.sqrt()))
    );
    // Singular M = [[1, 1], [1, 1]] on its null vector: exactly zero, typed as zero and not refused.
    let singular = dense(2, &[1.0, 1.0, 1.0, 1.0]);
    assert_eq!(
        mass_norm(&singular, &[1.0, -1.0]),
        Ok(MassNorm::ZeroWithinRounding)
    );
    // A rounding-negative value inside the bound γ_k |w|ᵀ|M||w| is zero within rounding: with
    // M = [[1, −1], [−1, 1 − 2⁻⁵²]] and w = (1, 1), Mw = (0, −2⁻⁵²) and wᵀMw = −2⁻⁵² against a bound of
    // γ₄ · 4 ≈ 8 · 2⁻⁵².
    let nearly = dense(2, &[1.0, -1.0, -1.0, 1.0 - f64::EPSILON]);
    assert_eq!(
        mass_norm(&nearly, &[1.0, 1.0]),
        Ok(MassNorm::ZeroWithinRounding)
    );
    assert_eq!(
        mass_norm(&identity, &[1.0]),
        Err(EigenRefuse::Profile(ProfileRefuse::DimMismatch))
    );
    assert_eq!(
        mass_norm(&identity, &[f64::NAN, 0.0]),
        Err(EigenRefuse::Profile(ProfileRefuse::NonFinite))
    );
    // An indefinite vector offered as a deflation vector cannot reach the solver through a positive definite
    // mass; a zero deflation vector is the typed zero and refuses as invalid.
    let (k, m) = chain3();
    let zero = EigenRequest {
        deflation: vec![Deflation {
            vector: vec![0.0; 3],
        }],
        ..request(1, -1.0)
    };
    assert_eq!(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &zero, budget(), &meter()).err(),
        Some(EigenRefuse::DeflationInvalid)
    );
    let dependent = EigenRequest {
        deflation: vec![
            Deflation {
                vector: vec![1.0, 0.0, 0.0],
            },
            Deflation {
                vector: vec![2.0, 0.0, 0.0],
            },
        ],
        ..request(1, -1.0)
    };
    assert_eq!(
        lowest_eigenpairs(Pencil { k: &k, m: &m }, &dependent, budget(), &meter()).err(),
        Some(EigenRefuse::DeflationInvalid)
    );
}

#[test]
fn inverse_norm_sq_is_the_sum_of_squares_over_the_pivots() {
    // A = [[4, 2], [2, 2]]: L = [[1, 0], [1/2, 1]], D = diag(4, 1); r = (4, 4) gives y = (4, 2) and
    // rᵀA⁻¹r = 16/4 + 4/1 = 8, every term exact.
    let a = dense(2, &[4.0, 2.0, 2.0, 2.0]);
    let f = spd_factor(&a).expect("spd");
    assert_eq!(f.inverse_norm_sq(&[4.0, 4.0]), Ok(8.0));
    assert_eq!(f.inverse_norm_sq(&[0.0, 0.0]), Ok(0.0));
    // It agrees with r · A⁻¹ r from the solve on a larger matrix, and is never negative.
    let (_, m) = bar(12, true);
    let mf = spd_factor(&m).expect("spd");
    let r: Vec<f64> = (0..m.n()).map(|i| (i as f64 * 1.3).sin()).collect();
    let x = mf.solve(&r).expect("solve");
    let direct: f64 = r.iter().zip(&x).map(|(a, b)| a * b).sum();
    let q = mf.inverse_norm_sq(&r).expect("norm");
    assert!(
        q > 0.0 && (q - direct).abs() <= 1e-12 * direct,
        "{q} vs {direct}"
    );
    assert_eq!(f.inverse_norm_sq(&[1.0]), Err(ProfileRefuse::DimMismatch));
    assert_eq!(
        f.inverse_norm_sq(&[f64::INFINITY, 0.0]),
        Err(ProfileRefuse::NonFinite)
    );
}

// Challenger second pass (PB-B8-SDF-EIGEN-CORE-CONNECTIONS-REWORK). The `gap_` tests below fail on 53cd32b7 by
// design: each names a refusal that is swallowed, defaulted or relabelled (W-PREDICATE-INTEGRITY) and passes once
// the refusal is carried as its own typed value. The `syntactic_` tests are weak witnesses: they kill the planted
// faults "finalise ignores the carried refusal" and "in-step mass-norm refusal taken as breakdown", which no input
// reaches through the public API (spd_factor and the start vector refuse first); a unit seam in the source for
// `Context::step` and `finalise` should replace them.

const EIGEN_SRC: &str = include_str!("../src/generalized_eigen.rs");

/// The source text from `sig` to the first `end` after it, with all whitespace removed.
fn squeezed_item(sig: &str, end: &str) -> String {
    let start = EIGEN_SRC
        .find(sig)
        .unwrap_or_else(|| panic!("{sig} not found"));
    let rest = &EIGEN_SRC[start..];
    let stop = rest.find(end).unwrap_or_else(|| panic!("end of {sig}"));
    rest[..stop].split_whitespace().collect()
}

#[test]
fn gap_residual_keeps_the_tridiagonal_refusal() {
    // `residual` maps every `tridiagonal_eigen` refusal (TridiagonalNoConvergence, DimMismatch) to
    // CombinatorRefuse::NonFiniteQuantity: the refusal is relabelled, and the caller sees a non-finite quantity
    // where the tridiagonal problem did not converge.
    let body = squeezed_item("    fn residual(", "\n    }\n");
    let at = body
        .find("tridiagonal_eigen(")
        .expect("residual calls tridiagonal_eigen");
    let stmt = &body[at..at + body[at..].find(';').expect("statement")];
    assert!(
        !stmt.contains("map_err(|_|"),
        "residual discards the tridiagonal_eigen refusal: {stmt}"
    );
}

#[test]
fn gap_window_length_refuses_instead_of_saturating() {
    // Rework 2 (gap G2): behaviour in place of the former source-text search for `unwrap_or(u32::MAX)`. A window
    // that `u32` cannot hold is a typed refusal naming the request, never the largest `u32` and never a wrapped
    // product; the last length that fits is admitted exactly.
    assert_eq!(progress_window_len(0), Ok(0));
    assert_eq!(progress_window_len(1), Ok(2));
    assert_eq!(progress_window_len(3), Ok(6));
    let half = usize::try_from(u32::MAX / 2).expect("usize holds u32");
    assert_eq!(progress_window_len(half), Ok(u32::MAX - 1));
    for wanted in [half + 1, usize::MAX / 2, usize::MAX / 2 + 1, usize::MAX] {
        assert_eq!(
            progress_window_len(wanted),
            Err(EigenRefuse::ProgressWindowOverflow { wanted }),
            "wanted = {wanted}"
        );
    }
}

#[test]
fn the_solver_stalls_over_a_window_of_twice_the_pairs_wanted() {
    // Rework 2 (gap G2): the window as the solver uses it, read from the stall evidence of the public entry
    // point. A residual target of 1e-300 is below what the Ritz estimate reaches before the Krylov space of the
    // 199-row bar is exhausted, so the unfold stalls at its last rung and reports the window it counted over.
    let (k, m) = bar(200, true);
    for wanted in [2_usize, 3] {
        let req = EigenRequest {
            tolerance: ProblemTolerance::from_problem(1.0, 1e-300).expect("tol"),
            ..request(wanted, 0.0)
        };
        match lowest_eigenpairs(Pencil { k: &k, m: &m }, &req, budget(), &meter()).expect("solve") {
            SolveOutcome::Stalled { best, evidence } => {
                assert_eq!(
                    Ok(evidence.window.length()),
                    progress_window_len(wanted),
                    "wanted = {wanted}"
                );
                assert_eq!(
                    usize::try_from(evidence.window.length()).expect("usize"),
                    2 * wanted
                );
                // The stalled best state still carries every wanted pair, each bracketing its closed form.
                assert_eq!((best.pairs.len(), best.shortfall), (wanted, 0));
                for (j, p) in best.pairs.iter().enumerate() {
                    let exact = bar_exact(200, j + 1);
                    assert!(p.lower <= exact && exact <= p.upper, "{p:?} vs {exact}");
                }
            }
            SolveOutcome::Converged { certificate, .. } => {
                panic!("wanted = {wanted}: converged at {certificate:?}, no stall to read the window from")
            }
            SolveOutcome::BudgetSpent { spent, .. } => {
                panic!("wanted = {wanted}: budget spent {spent:?}")
            }
        }
    }
    // The window does not reach the unfold when the request is out of range: that refusal comes first.
    assert_eq!(
        lowest_eigenpairs(
            Pencil { k: &k, m: &m },
            &request(m.n() + 1, 0.0),
            budget(),
            &meter()
        )
        .err(),
        Some(EigenRefuse::WantedOutOfRange)
    );
}

#[test]
fn gap_a_vanished_cluster_member_is_not_a_deflation_refusal() {
    // cluster_bound orthogonalises computed pairs, not deflation vectors; a member that vanishes there is a
    // dependent Ritz vector, and DeflationInvalid ("a deflation vector has the wrong length, is zero, or depends
    // on the others") names the wrong input.
    let body = squeezed_item("fn cluster_bound(", "\n}\n");
    assert!(
        !body.contains("EigenRefuse::DeflationInvalid"),
        "cluster_bound reports a vanished cluster member as DeflationInvalid"
    );
}

#[test]
fn gap_a_vanished_start_vector_is_not_a_deflation_refusal() {
    // The start vector is frac(iφ) pushed through (K − σM)⁻¹M. With M = diag(1, m₁), m₁r₁ = r₀/4 and
    // K = [[r₀, r₀/4], [r₀/4, 1]], σ = 0, the solve returns e₀ exactly; deflating e₀ (non-zero, of M-norm 1,
    // independent: a well-formed deflation by the doc of DeflationInvalid) leaves an exactly zero start vector.
    let phi = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (r0, r1) = (phi.fract(), (2.0 * phi).fract());
    let m1 = (r0 / 4.0) / r1;
    assert_eq!(m1 * r1, r0 / 4.0, "precondition: M·raw is exact");
    let k = dense(2, &[r0, r0 / 4.0, r0 / 4.0, 1.0]);
    let m = dense(2, &[1.0, 0.0, 0.0, m1]);
    let raw = [r0, r1];
    let v = ldlt(&k)
        .expect("K factors")
        .solve(&m.mul(&raw).expect("M raw"))
        .expect("solve");
    assert_eq!(
        v,
        vec![1.0, 0.0],
        "precondition: the start solve is exactly e0"
    );
    let e0 = EigenRequest {
        deflation: vec![Deflation {
            vector: vec![1.0, 0.0],
        }],
        ..request(1, 0.0)
    };
    // The same deflation under the same M is accepted when the start vector does not vanish (K = 2M: every
    // vector is an eigenvector).
    let k2 = m.combine(2.0, &m, 0.0).expect("2M");
    assert!(
        lowest_eigenpairs(Pencil { k: &k2, m: &m }, &e0, budget(), &meter()).is_ok(),
        "the deflation is well-formed"
    );
    let got = lowest_eigenpairs(Pencil { k: &k, m: &m }, &e0, budget(), &meter()).err();
    assert_ne!(
        got,
        Some(EigenRefuse::DeflationInvalid),
        "a start vector inside the deflated span is relabelled as an invalid deflation"
    );
}

#[test]
fn syntactic_finalise_returns_the_carried_refusal_first() {
    let body = squeezed_item("fn finalise(", "\n}\n");
    let carried = body
        .find("ifletSome(refusal)=k.refusal{returnErr(refusal);}")
        .expect("finalise returns k.refusal");
    let built = body.find("letdeflated").expect("deflated pairs");
    assert!(
        carried < built,
        "finalise builds pairs before returning the refusal"
    );
}

#[test]
fn syntactic_step_carries_every_refusal_in_the_krylov_state() {
    let body = squeezed_item("    fn step(", "\n    }\n");
    for call in [
        "matchself.shifted.solve(mqj){Ok(w)=>w,Err(e)=>returnOk(refused(e.into())),}",
        "matchself.m.mul(&w){Ok(mw)=>mw,Err(e)=>returnOk(refused(e.into())),}",
        "matchmass_norm_of(self.m,&w,&mw){Ok(norm)=>norm,Err(e)=>returnOk(refused(e)),}",
    ] {
        assert!(
            body.contains(call),
            "step does not carry the refusal of {call}"
        );
    }
}

// Builder tests for the second-pass fixes. The step, `finalise` and the cluster member are private; their refusals
// are exercised by the unit tests in `src/generalized_eigen.rs` (`--lib generalized_eigen`). The progress window is
// public from rework 2 and is tested above.

#[test]
fn a_start_vector_inside_the_deflated_span_is_reseeded_and_agrees_across_stiffness() {
    // The challenger's pencil: the first start candidate is exactly e₀, the deflated vector. The solver re-seeds
    // with the next candidate, so the same well-formed deflation is admitted here as it is under K = 2M.
    let phi = (5.0_f64.sqrt() - 1.0) / 2.0;
    let (r0, r1) = (phi.fract(), (2.0 * phi).fract());
    let m = dense(2, &[1.0, 0.0, 0.0, (r0 / 4.0) / r1]);
    let e0 = EigenRequest {
        deflation: vec![Deflation {
            vector: vec![1.0, 0.0],
        }],
        ..request(1, 0.0)
    };
    for k in [
        dense(2, &[r0, r0 / 4.0, r0 / 4.0, 1.0]),
        m.clone(),
        m.combine(2.0, &m, 0.0).expect("2M"),
    ] {
        let sol = converged(
            lowest_eigenpairs(Pencil { k: &k, m: &m }, &e0, budget(), &meter()).expect("admitted"),
        );
        assert_eq!(
            (sol.deflated.len(), sol.pairs.len(), sol.shortfall),
            (1, 1, 0)
        );
        // M is diagonal, so the M-complement of e₀ is e₁: the pair is ±e₁/‖e₁‖_M.
        let x = &sol.pairs[0].vector;
        assert!(x[0].abs() <= 1e-14 * x[1].abs(), "{x:?}");
    }
    // K = M and K = 2M: every vector is an eigenvector, eigenvalues 1 and 2.
    for (scale, lambda) in [(1.0, 1.0), (2.0, 2.0)] {
        let k = m.combine(scale, &m, 0.0).expect("K");
        let sol = converged(
            lowest_eigenpairs(Pencil { k: &k, m: &m }, &e0, budget(), &meter()).expect("admitted"),
        );
        let p = &sol.pairs[0];
        assert!(p.lower <= lambda && lambda <= p.upper, "{p:?}");
    }
    // A deflation that spans the whole space leaves no pair to want: refused by its range, before any start.
    let both = EigenRequest {
        deflation: vec![
            Deflation {
                vector: vec![1.0, 0.0],
            },
            Deflation {
                vector: vec![0.0, 1.0],
            },
        ],
        ..request(1, 0.0)
    };
    assert_eq!(
        lowest_eigenpairs(Pencil { k: &m, m: &m }, &both, budget(), &meter()).err(),
        Some(EigenRefuse::WantedOutOfRange)
    );
}

#[test]
fn rounding_gamma_is_ku_over_one_minus_ku_and_refuses_when_vacuous() {
    let u = f64::EPSILON / 2.0;
    assert_eq!(rounding_gamma(0), Ok(0.0));
    assert_eq!(rounding_gamma(4), Ok(4.0 * u / (1.0 - 4.0 * u)));
    // γ_k > k u strictly, and it grows with k.
    assert!(rounding_gamma(1000).expect("γ") > 1000.0 * u);
    assert!(rounding_gamma(1001).expect("γ") > rounding_gamma(1000).expect("γ"));
    // k u = 1 at k = 2⁵³: the bound does not exist there or beyond, and one below it does.
    let vacuous = 1_usize << 53;
    assert_eq!(
        rounding_gamma(vacuous),
        Err(EigenRefuse::RoundingBoundVacuous { terms: vacuous })
    );
    assert_eq!(
        rounding_gamma(usize::MAX),
        Err(EigenRefuse::RoundingBoundVacuous { terms: usize::MAX })
    );
    assert!(rounding_gamma(vacuous - 1).expect("γ").is_finite());
}

// Challenger third pass (Opus): the unit-vector stage of the start re-seed.

#[test]
fn a_start_whose_first_two_candidates_vanish_is_reseeded_by_a_unit_vector() {
    // M = K = μI and σ = 0, so A = (K − σM)⁻¹M = I and the first candidate A r is r itself. μ is chosen so that
    // the computed M-norm of r = frac(iφ) is exactly 1: deflating r then annuls A r and r exactly (r − 1·r = 0),
    // and only a unit vector can start the iteration. The preconditions are recomputed here with the solver's
    // own operations, so a construction that does not annul both candidates fails here, not silently.
    let phi = (5.0_f64.sqrt() - 1.0) / 2.0;
    let r: Vec<f64> = (1..=2).map(|i| (i as f64 * phi).fract()).collect();
    let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
    let ortho = |w: &[f64], z: &[f64], mz: &[f64]| -> Vec<f64> {
        let c = dot(w, mz);
        w.iter().zip(z).map(|(wi, zi)| wi + -c * zi).collect()
    };
    let vanishes = |w: &[f64], mz: &[f64]| {
        let once = ortho(w, &r, mz);
        ortho(&once, &r, mz).iter().all(|v| *v == 0.0)
    };
    let mu0 = 1.0 / (r[0] * r[0] + r[1] * r[1]);
    let m = (0..4096_u64)
        .flat_map(|j| [mu0.to_bits() + j, mu0.to_bits() - j])
        .map(f64::from_bits)
        .find_map(|mu| {
            let m = dense(2, &[mu, 0.0, 0.0, mu]);
            let mz = m.mul(&r).expect("M r");
            let shifted = ldlt(&m.combine(1.0, &m, -0.0).expect("K − 0M")).expect("factor");
            let pushed = shifted.solve(&mz).expect("A r");
            (dot(&r, &mz) == 1.0 && vanishes(&pushed, &mz) && vanishes(&r, &mz)).then_some(m)
        })
        .expect("a μ with ‖r‖_M = 1 that annuls both candidates");
    let req = EigenRequest {
        deflation: vec![Deflation { vector: r.clone() }],
        ..request(1, 0.0)
    };
    let sol = converged(
        lowest_eigenpairs(Pencil { k: &m, m: &m }, &req, budget(), &meter())
            .expect("a unit vector survives the deflation, so the start is admitted"),
    );
    assert_eq!(
        (sol.deflated.len(), sol.pairs.len(), sol.shortfall),
        (1, 1, 0)
    );
    let p = &sol.pairs[0];
    assert!(p.lower <= 1.0 && 1.0 <= p.upper, "{p:?}");
    // The re-seeded start stays in the M-complement of the deflated vector, and so does the pair.
    let mr = m.mul(&r).expect("M r");
    assert!(dot(&p.vector, &mr).abs() <= 1e-12, "{p:?}");
}

// Rework 2 (PB-B8-SDF-EIGEN-CORE-CONNECTIONS-REWORK), gap G1: the rounding bound of `mass_norm` pinned on both
// sides. The Sonnet verification widened the allowance (`q >= -bound - 1.0`) and no test failed, because the only
// refused form had `q = −2`.

/// `M` of order `n` with the block `[[1, −1], [−1, 1 − j u]]` on rows 0 and 1 and a unit diagonal below it, and
/// `w = s (1, 1, 0, …, 0)`, for `u = 2⁻⁵³` and `s` a power of two.
///
/// Every operation of `wᵀ(Mw)` is exact here (`−1 + (1 − j u) = −j u` by Sterbenz, the rest are products with
/// powers of two and sums with zero), so the computed `q` is exactly `−j u s²`; and `|w|ᵀ|M||w| = (4 − j u) s²`.
fn knife_edge(n: usize, dense_rows: bool, j: u32, s: f64) -> (SymmetricProfile, Vec<f64>) {
    let u = f64::EPSILON / 2.0;
    let corner = 1.0 - f64::from(j) * u;
    assert_eq!(-1.0 + corner, -f64::from(j) * u, "precondition: exact");
    let m = if dense_rows {
        let entries: Vec<f64> = (0..n * n)
            .map(|at| match (at / n, at % n) {
                (0, 0) => 1.0,
                (0, 1) | (1, 0) => -1.0,
                (1, 1) => corner,
                (r, c) if r == c => 1.0,
                _ => 0.0,
            })
            .collect();
        dense(n, &entries)
    } else {
        let cliques: Vec<(Vec<usize>, Vec<f64>)> =
            std::iter::once((vec![0, 1], vec![1.0, -1.0, -1.0, corner]))
                .chain((2..n).map(|i| (vec![i], vec![1.0])))
                .collect();
        ProfilePattern::from_cliques(n, cliques.iter().map(|c| c.0.clone()))
            .expect("pattern")
            .assemble_owned(cliques)
            .expect("matrix")
    };
    let w: Vec<f64> = (0..n).map(|i| if i < 2 { s } else { 0.0 }).collect();
    (m, w)
}

#[test]
fn mass_norm_refuses_just_beyond_its_rounding_bound_and_admits_just_inside_it() {
    // The bound is b = γ_k |w|ᵀ|M||w| with γ_k = k u / (1 − k u) (Higham 2002 §3.1) and k = n + w_max. On the
    // knife-edge form q = −j u s² and |w|ᵀ|M||w| = (4 − j u) s², so q ≥ −b ⇔ j (1 − k u) ≤ k (4 − j u) ⇔ j ≤ 4k:
    // the bound sits at j = 4k exactly, j = 4k − 1 is inside it and j = 4k + 1 is beyond it. The margin of either
    // side is one part in 4k (at most 2.5e-4 here), far above the rounding of the bound's own evaluation (1e-15).
    let u = f64::EPSILON / 2.0;
    for (n, dense_rows, w_max) in [(2, true, 2), (3, true, 3), (9, true, 9), (1022, false, 2)] {
        for s in [1.0, 1024.0, 1.0 / 1_048_576.0] {
            let k = n + w_max;
            let edge = u32::try_from(4 * k).expect("small");
            let gamma = rounding_gamma(k).expect("γ");
            let (inside, w) = knife_edge(n, dense_rows, edge - 1, s);
            assert_eq!(inside.max_row_width(), w_max, "k = n + w_max, n = {n}");
            // Inside: admitted as the typed zero, and the admitted q obeys the stated bound −b ≤ q ≤ 0.
            let q_inside = -f64::from(edge - 1) * u * s * s;
            let b_inside = gamma * inside.abs_quadratic(&w).expect("|w|ᵀ|M||w|");
            let exact: f64 = w
                .iter()
                .zip(inside.mul(&w).expect("Mw"))
                .map(|(a, b)| a * b)
                .sum();
            assert_eq!(
                exact, q_inside,
                "precondition: q is exact, n = {n}, s = {s}"
            );
            assert!(-b_inside <= q_inside && q_inside < 0.0, "n = {n}, s = {s}");
            assert_eq!(
                mass_norm(&inside, &w),
                Ok(MassNorm::ZeroWithinRounding),
                "q = −(4k − 1) u s² is inside the bound: n = {n}, s = {s}"
            );
            // Beyond: the exact wᵀMw is proved negative, so the refusal is typed; never a zero norm.
            let (beyond, w) = knife_edge(n, dense_rows, edge + 1, s);
            let q_beyond = -f64::from(edge + 1) * u * s * s;
            let b_beyond = gamma * beyond.abs_quadratic(&w).expect("|w|ᵀ|M||w|");
            assert!(q_beyond < -b_beyond, "n = {n}, s = {s}");
            assert_eq!(
                mass_norm(&beyond, &w),
                Err(EigenRefuse::MassIndefinite),
                "q = −(4k + 1) u s² is beyond the bound: n = {n}, s = {s}"
            );
            // The bound the code is documented to use lies strictly between the two forms.
            assert!(
                f64::from(edge - 1) * u * s * s < b_beyond
                    && b_inside < f64::from(edge + 1) * u * s * s,
                "n = {n}, s = {s}"
            );
        }
    }
    // The bound scales with the vector: the form refused at s = 1 stays refused at any scale, and a q that is
    // tiny in absolute terms is still refused when it is beyond its own bound (no absolute allowance).
    let (beyond, w) = knife_edge(2, true, 17, 1.0 / 1_048_576.0);
    assert!(beyond.mul(&w).expect("Mw")[1].abs() < 1e-20);
    assert_eq!(mass_norm(&beyond, &w), Err(EigenRefuse::MassIndefinite));
}

// Rework 2, second verification (Haiku): the gap above the last pair ends at the Sturm shift τ by the certificate,
// not by a default. This test reaches that end of `kato_temple` through the public entry point.

#[test]
fn kato_temple_closes_the_gap_above_the_last_pair_at_the_certified_sturm_shift() {
    // Loose residual targets leave residuals large enough for the gap term d²/(τ − ρ − η) to be far above the
    // rounding of ρ, so a different upper end of the gap gives a different lower bound. The cases cover a single
    // pair (first and last at once, with a probe as the upper end of the Sturm gap) and two or three pairs.
    for (n_el, wanted, rel) in [(12, 1, 1e-1), (12, 2, 1e-1), (40, 3, 1e-2), (200, 2, 1e-3)] {
        let (k, m) = bar(n_el, true);
        let req = EigenRequest {
            tolerance: ProblemTolerance::from_problem(1.0, rel).expect("tol"),
            ..request(wanted, 0.0)
        };
        let sol = converged(
            lowest_eigenpairs(Pencil { k: &k, m: &m }, &req, budget(), &meter()).expect("solve"),
        );
        let case = format!("n_el = {n_el}, wanted = {wanted}");
        let tau = match sol.completeness {
            Completeness::Certified { tau, below, .. } => {
                assert_eq!(below, wanted, "{case}");
                tau
            }
            other => panic!("{case}: {other:?}"),
        };
        assert_eq!(sol.pairs.len(), wanted, "{case}");
        let last = sol.pairs.last().expect("a pair");
        assert_eq!(last.bound, EigenBound::KatoTemple, "{case}");
        // The Kato–Temple lower bound with b = τ, in the operations of the documented formula.
        let (lo_rho, hi_rho) = (last.lambda - last.rounding, last.lambda + last.rounding);
        let d = last.residual + last.rounding;
        assert!(hi_rho < tau, "{case}: τ lies above the last pair");
        let gap_term = d * d / (tau - hi_rho);
        assert!(
            gap_term > 1e-9 * last.lambda,
            "precondition, {case}: the gap term {gap_term} is visible"
        );
        // It is tighter than the Weinstein bound ρ − δ − η here, so it is the bound reported.
        assert!(
            lo_rho - gap_term > last.lambda - last.residual - last.rounding,
            "{case}"
        );
        assert_eq!(
            last.lower,
            lo_rho - gap_term,
            "{case}: the gap ends at τ = {tau}"
        );
        // Every pair, not only the last: the gap of pair i runs from the Weinstein upper bound of pair i − 1 (the
        // shift σ = 0 below the first) to the Weinstein lower bound of pair i + 1 (τ above the last). The fields
        // ρ, δ and η of each pair are public, so both ends and both bounds are recomputed here.
        let weinstein: Vec<(f64, f64)> = sol
            .pairs
            .iter()
            .map(|p| {
                (
                    p.lambda - p.residual - p.rounding,
                    p.lambda + p.residual + p.rounding,
                )
            })
            .collect();
        for (i, p) in sol.pairs.iter().enumerate() {
            let a = if i == 0 { 0.0 } else { weinstein[i - 1].1 };
            let b = if i + 1 == wanted {
                tau
            } else {
                weinstein[i + 1].0
            };
            let (lo_rho, hi_rho) = (p.lambda - p.rounding, p.lambda + p.rounding);
            let d = p.residual + p.rounding;
            assert!(a < lo_rho && hi_rho < b, "{case}, pair {i}: isolated");
            assert_eq!(p.bound, EigenBound::KatoTemple, "{case}, pair {i}");
            assert_eq!(
                p.lower,
                (lo_rho - d * d / (b - hi_rho)).max(weinstein[i].0),
                "{case}, pair {i}: lower bound from the gap end {b}"
            );
            assert_eq!(
                p.upper,
                (hi_rho + d * d / (lo_rho - a)).min(weinstein[i].1),
                "{case}, pair {i}: upper bound from the gap end {a}"
            );
        }
        // The interval is a true enclosure of the closed-form eigenvalue, and no eigenvalue was left out below τ.
        let exact = bar_exact(n_el, wanted);
        assert!(
            last.lower <= exact && exact <= last.upper,
            "{case}: {last:?} vs {exact}"
        );
        assert!(exact < tau && tau < bar_exact(n_el, wanted + 1), "{case}");
    }
}

// Rework 2, third item (coordinator): the block search of the tridiagonal QL sweep is total, with no fallback.

#[test]
fn tridiagonal_ql_blocks_end_at_a_negligible_off_diagonal_or_at_the_last_row() {
    // No negligible off-diagonal: the one block runs to the last row. [[2, 1], [1, 2]] has eigenvalues 1 and 3
    // with eigenvectors (1, ∓1)/√2; an end anywhere before the last row would leave the diagonal (2, 2).
    let (values, vectors) = tridiagonal_eigen(&[2.0, 2.0], &[1.0]).expect("ql");
    assert!(
        (values[0] - 1.0).abs() < 1e-15 && (values[1] - 3.0).abs() < 1e-15,
        "{values:?}"
    );
    let h = 0.5_f64.sqrt();
    assert!((vectors[0][0].abs() - h).abs() < 1e-15 && (vectors[1][0].abs() - h).abs() < 1e-15);
    assert!(vectors[0][0] * vectors[1][0] < 0.0 && vectors[0][1] * vectors[1][1] > 0.0);
    // The same holds from every start row of a longer unreduced matrix: T v = λ v for every pair.
    let residual = |alpha: &[f64], beta: &[f64]| -> f64 {
        let n = alpha.len();
        let (values, vectors) = tridiagonal_eigen(alpha, beta).expect("ql");
        assert!(
            values.windows(2).all(|w| w[0] <= w[1]),
            "ascending: {values:?}"
        );
        (0..n)
            .flat_map(|j| (0..n).map(move |r| (j, r)))
            .map(|(j, r)| {
                let below = if r > 0 {
                    beta[r - 1] * vectors[r - 1][j]
                } else {
                    0.0
                };
                let above = if r + 1 < n {
                    beta[r] * vectors[r + 1][j]
                } else {
                    0.0
                };
                (below + alpha[r] * vectors[r][j] + above - values[j] * vectors[r][j]).abs()
            })
            .fold(0.0, f64::max)
    };
    let alpha = [4.0, -1.0, 3.0, 0.5, 2.0, -2.5];
    assert!(residual(&alpha, &[1.0, 2.0, -1.5, 0.75, 3.0]) < 1e-13);
    // Exact zeros split the matrix: each block ends at its zero, the last at the last row. Blocks
    // [[2, 1], [1, 2]], [5] and [[0, 2], [2, 0]] give 1, 3; 5; −2, 2, and the vectors do not mix blocks.
    let (values, vectors) =
        tridiagonal_eigen(&[2.0, 2.0, 5.0, 0.0, 0.0], &[1.0, 0.0, 0.0, 2.0]).expect("ql");
    for (v, exact) in values.iter().zip([-2.0, 1.0, 2.0, 3.0, 5.0]) {
        assert!((v - exact).abs() < 1e-14, "{values:?}");
    }
    let block = |row: usize| [0, 0, 1, 2, 2][row];
    let home = [2, 0, 2, 0, 1];
    for (j, &b) in home.iter().enumerate() {
        for (r, row) in vectors.iter().enumerate() {
            assert!(
                block(r) == b || row[j] == 0.0,
                "pair {j} leaks into row {r}: {}",
                row[j]
            );
        }
    }
    // A negligible, non-zero off-diagonal ends a block as a zero does: the eigenvalues are the diagonal.
    let (values, _) = tridiagonal_eigen(&[1.0, 2.0, 3.0], &[1e-300, 1e-300]).expect("ql");
    assert_eq!(values, vec![1.0, 2.0, 3.0]);
    // A single row is its own block; the search range is empty and the end is that row.
    assert_eq!(
        tridiagonal_eigen(&[7.0], &[]),
        Ok((vec![7.0], vec![vec![1.0]]))
    );
    // A non-finite entry anywhere refuses as itself. Before this rework an infinite off-diagonal made the scale
    // infinite and itself negligible against it: `tridiagonal_eigen(&[2, 2], &[∞])` returned the diagonal (2, 2).
    for n in 1..=4_usize {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for at in 0..2 * n - 1 {
                let mut alpha = vec![2.0; n];
                let mut beta = vec![-1.0; n - 1];
                if at < n {
                    alpha[at] = bad;
                } else {
                    beta[at - n] = bad;
                }
                assert_eq!(
                    tridiagonal_eigen(&alpha, &beta),
                    Err(EigenRefuse::Profile(ProfileRefuse::NonFinite)),
                    "n = {n}, {bad} at {at}"
                );
            }
        }
    }
    // Finite entries near the top of the range: whatever the sweep overflows to is refused, never returned.
    for big in [1e150, 1e300, f64::MAX] {
        for (alpha, beta) in [
            (vec![big, -big, big], vec![big, big]),
            (vec![big, big], vec![big]),
            (vec![1.0, big, 1.0], vec![big, 1.0]),
        ] {
            match tridiagonal_eigen(&alpha, &beta) {
                Ok((values, vectors)) => assert!(
                    values
                        .iter()
                        .chain(vectors.iter().flatten())
                        .all(|x| x.is_finite()),
                    "big = {big}: {values:?} {vectors:?}"
                ),
                Err(e) => assert_eq!(e, EigenRefuse::TridiagonalNoConvergence, "big = {big}"),
            }
        }
    }
    assert_eq!(
        tridiagonal_eigen(&[], &[]),
        Err(EigenRefuse::Profile(ProfileRefuse::DimMismatch))
    );
    assert_eq!(
        tridiagonal_eigen(&[1.0, 2.0], &[]),
        Err(EigenRefuse::Profile(ProfileRefuse::DimMismatch))
    );
}

// Rework 2, fourth item (coordinator): `abs_quadratic` refuses a vector of the wrong length, where it used to sum
// over the rows the vector and the matrix both have.

#[test]
fn abs_quadratic_refuses_a_short_or_long_vector_and_a_magnitude_that_is_not_finite() {
    // M = [[1, −2], [−2, 3]] and x = (1, −1): |x|ᵀ|M||x| = 1 + 2 + 2 + 3 = 8, where xᵀMx = 1 + 4 + 3 = 8 too;
    // x = (1, 1) keeps the magnitude 8 while xᵀMx = 0. Scaling x scales it by the square.
    let m = dense(2, &[1.0, -2.0, -2.0, 3.0]);
    assert_eq!(m.abs_quadratic(&[1.0, -1.0]), Ok(8.0));
    assert_eq!(m.abs_quadratic(&[1.0, 1.0]), Ok(8.0));
    assert_eq!(m.abs_quadratic(&[-3.0, 3.0]), Ok(72.0));
    assert_eq!(m.abs_quadratic(&[0.0, 0.0]), Ok(0.0));
    assert_eq!(m.abs_quadratic(&[0.0, 2.0]), Ok(12.0));
    // Short and long: before this rework these returned 1 (row 0 alone) and 8 (the third entry ignored).
    assert_eq!(m.abs_quadratic(&[]), Err(ProfileRefuse::DimMismatch));
    assert_eq!(m.abs_quadratic(&[1.0]), Err(ProfileRefuse::DimMismatch));
    assert_eq!(
        m.abs_quadratic(&[1.0, -1.0, 5.0]),
        Err(ProfileRefuse::DimMismatch)
    );
    // The length is judged before the entries: a long vector with a NaN beyond the matrix is a length refusal.
    assert_eq!(
        m.abs_quadratic(&[1.0, -1.0, f64::NAN]),
        Err(ProfileRefuse::DimMismatch)
    );
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for at in 0..2 {
            let mut x = [1.0, -1.0];
            x[at] = bad;
            assert_eq!(
                m.abs_quadratic(&x),
                Err(ProfileRefuse::NonFinite),
                "{bad} at {at}"
            );
        }
    }
    // Finite entries whose magnitude overflows: an infinite bound would admit any negative quadratic form as
    // zero within rounding, so it is refused here and by `mass_norm`, which reads it.
    assert_eq!(
        m.abs_quadratic(&[1e200, 1e200]),
        Err(ProfileRefuse::NonFinite)
    );
    assert!(m
        .abs_quadratic(&[1e150, 1e150])
        .expect("finite")
        .is_finite());
    // The profile form (rows that do not reach column 0) sums the same entries as the dense form.
    let (k, _) = bar(6, true);
    let x: Vec<f64> = (0..k.n()).map(|i| (i as f64 * 0.7).cos()).collect();
    let direct: f64 = (0..k.n())
        .flat_map(|i| (0..k.n()).map(move |j| (i, j)))
        .map(|(i, j)| x[i].abs() * k.get(i, j).abs() * x[j].abs())
        .sum();
    let got = k.abs_quadratic(&x).expect("magnitude");
    assert!((got - direct).abs() <= 1e-13 * direct, "{got} vs {direct}");
    assert_eq!(k.abs_quadratic(&x[1..]), Err(ProfileRefuse::DimMismatch));
    // `mass_norm` carries the refusals of its magnitude: the wrong length through `mul`, the overflow through
    // the bound. For M = [[1, 2], [2, 1]] and w = (c, −c) with c = 7e153, wᵀMw = −2c² = −9.8e307 is finite
    // while |w|ᵀ|M||w| = 6c² = 2.94e308 overflows.
    let indefinite = dense(2, &[1.0, 2.0, 2.0, 1.0]);
    let c = 7e153;
    let mw = indefinite.mul(&[c, -c]).expect("Mw");
    let q = c * mw[0] + -c * mw[1];
    assert!(q.is_finite() && q < 0.0, "precondition: q = {q}");
    assert_eq!(
        indefinite.abs_quadratic(&[c, -c]),
        Err(ProfileRefuse::NonFinite)
    );
    assert_eq!(
        mass_norm(&indefinite, &[c, -c, 0.0]),
        Err(EigenRefuse::Profile(ProfileRefuse::DimMismatch))
    );
    assert_eq!(
        mass_norm(&indefinite, &[c, -c]),
        Err(EigenRefuse::Profile(ProfileRefuse::NonFinite))
    );
}
