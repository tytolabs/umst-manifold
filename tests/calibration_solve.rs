// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for `MANIFOLD-CALIBRATION-SOLVE`:
//! 1. Planted dataset recovered within stated error with non-negative dissipation on every row.
//! 2. Fit leaving the admissible set is refused by the core gate.
//! 3. Product-only model (`u = θ₀ · θ₁ · f_e`) returns a 1-dimensional identifiability
//!    quotient typed absence naming the separating instrument and `k_B · T · ln 2` price.
//! 4. Full `calibration_solve` certifies exact discrete CBF, Prager–Synge equilibrated bound,
//!    Bayesian EIG + posterior covariance update, expected-improvement acquisition, and emits
//!    a `Measured` `fit.json` receipt.

use burn::backend::Autodiff;
use burn::tensor::Tensor;
use burn_ndarray::{NdArray, NdArrayDevice};
use ordered_float::NotNan;
use umst_algebra::acquisition::{AcquisitionCandidate, FormalBound, IntervalKey};
use umst_algebra::discrete_cbf::{BarrierRate, ExactRat};
use umst_algebra::eig::{GaussianPrior, LinearReading};
use umst_algebra::select_excitement::Rat;
use umst_gate::core_gate::ScalarConstitutiveResponse;
use umst_manifold::solve::{
    calibrate, calibration_solve, CalibrationEquilibratedInput, CalibrationModel,
    CalibrationRefuse, CalibrationSolveConfig, CalibrationSolveRefuse, ForwardSolve,
    NextExperimentPool,
};
use umst_math::constants::registry::REFERENCE_TEMPERATURE_293_15_K;
use umst_math::landauer::landauer_bit_energy_joules;
use umst_math::solve_combinator::{
    CombinatorRefuse, EnergyBudget, FixedJouleMeter, ProblemProgressWindow, ProblemTolerance,
    StrategyRung, UnfoldStop,
};
use umst_math::solve_kleisli::nested_unfold;

type B = Autodiff<NdArray<f64>>;
type ResidualOf = Box<dyn Fn(&Vec<f64>) -> Result<NotNan<f64>, CombinatorRefuse>>;
type Step = Box<dyn FnMut(&Vec<f64>, StrategyRung) -> Result<Vec<f64>, CombinatorRefuse>>;

const FORCES: [f64; 4] = [0.5, 1.0, 2.0, 4.0];

fn stop(tolerance: f64, joules: f64, window: u32) -> UnfoldStop {
    UnfoldStop::new(
        ProblemTolerance::from_problem(1.0, tolerance).expect("tolerance"),
        EnergyBudget::from_joules_at(joules, REFERENCE_TEMPERATURE_293_15_K).expect("budget"),
        ProblemProgressWindow::from_krylov_restart(window).expect("window"),
        1.0,
    )
    .expect("stop")
}

fn meter() -> FixedJouleMeter {
    FixedJouleMeter::from_joules(1.0e-18).expect("meter")
}

fn drag_forward(force: f64, theta: &[f64]) -> ForwardSolve<ResidualOf, Step> {
    let (a, b) = (theta[0], theta[1]);
    let r = move |v: f64| a * v + b * v * v * v - force;
    ForwardSolve {
        initial: vec![force / a],
        residual_of: Box::new(move |v: &Vec<f64>| {
            NotNan::new(r(v[0]).abs()).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
        }),
        step: Box::new(move |v: &Vec<f64>, _rung: StrategyRung| {
            Ok(vec![v[0] - r(v[0]) / (a + 3.0 * b * v[0] * v[0])])
        }),
        stop: stop(1.0e-13, 1.0e-12, 1),
    }
}

fn planted_drag(theta: [f64; 2]) -> Vec<f64> {
    FORCES
        .iter()
        .map(|&f| {
            let ForwardSolve {
                initial,
                residual_of,
                step,
                stop,
            } = drag_forward(f, &theta);
            nested_unfold(initial, residual_of, step, stop, &meter())
                .expect("planted drag solve converges")
                .value()[0]
        })
        .collect()
}

struct DragModel {
    observed: Vec<f64>,
}

impl CalibrationModel<B> for DragModel {
    type ResidualOf = ResidualOf;
    type Step = Step;

    fn experiments(&self) -> usize {
        self.observed.len()
    }

    fn observed(&self, experiment: usize) -> f64 {
        self.observed[experiment]
    }

    fn forward(&self, experiment: usize, theta: &[f64]) -> ForwardSolve<ResidualOf, Step> {
        drag_forward(FORCES[experiment], theta)
    }

    fn residual(&self, experiment: usize, v: Tensor<B, 1>, theta: Tensor<B, 1>) -> Tensor<B, 1> {
        let a = theta.clone().narrow(0, 0, 1);
        let b = theta.narrow(0, 1, 1);
        a * v.clone() + b * v.clone() * v.clone() * v - FORCES[experiment]
    }

    fn observable(&self, _experiment: usize, v: Tensor<B, 1>) -> Tensor<B, 1> {
        v
    }

    fn predicted(&self, _experiment: usize, v: &[f64]) -> f64 {
        v[0]
    }

    fn response(&self, theta: &[f64]) -> ScalarConstitutiveResponse {
        ScalarConstitutiveResponse {
            dissipation: theta[0].min(theta[1]),
            power_input: 0.0,
        }
    }
}

/// Unidentifiable product model: `R_e(u, θ) = u − θ₀ · θ₁ · f_e = 0`.
/// Only the product `θ₀ · θ₁` is observable, so `rank_ℚ(JᵀJ) = 1 < 2` and the null space
/// is 1-dimensional along `[θ₀, −θ₁]`.
struct ProductOnlyModel {
    observed: Vec<f64>,
}

impl CalibrationModel<B> for ProductOnlyModel {
    type ResidualOf = ResidualOf;
    type Step = Step;

    fn experiments(&self) -> usize {
        self.observed.len()
    }

    fn observed(&self, experiment: usize) -> f64 {
        self.observed[experiment]
    }

    fn forward(&self, experiment: usize, theta: &[f64]) -> ForwardSolve<ResidualOf, Step> {
        let target = theta[0] * theta[1] * FORCES[experiment];
        ForwardSolve {
            initial: vec![target],
            residual_of: Box::new(move |u: &Vec<f64>| {
                NotNan::new((u[0] - target).abs()).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
            }),
            step: Box::new(move |_u: &Vec<f64>, _rung: StrategyRung| Ok(vec![target])),
            stop: stop(1.0e-12, 1.0e-12, 1),
        }
    }

    fn residual(&self, experiment: usize, u: Tensor<B, 1>, theta: Tensor<B, 1>) -> Tensor<B, 1> {
        let t0 = theta.clone().narrow(0, 0, 1);
        let t1 = theta.narrow(0, 1, 1);
        u - t0 * t1 * FORCES[experiment]
    }

    fn observable(&self, _experiment: usize, u: Tensor<B, 1>) -> Tensor<B, 1> {
        u
    }

    fn predicted(&self, _experiment: usize, u: &[f64]) -> f64 {
        u[0]
    }

    fn response(&self, theta: &[f64]) -> ScalarConstitutiveResponse {
        ScalarConstitutiveResponse {
            dissipation: theta[0].min(theta[1]),
            power_input: 0.0,
        }
    }

    fn separating_instrument(&self) -> &'static str {
        "independent_modulus_interferometer"
    }
}

fn default_prior_and_reading() -> (GaussianPrior, LinearReading) {
    let one = ExactRat::int(1);
    let zero = ExactRat::int(0);
    let prior = GaussianPrior::new(vec![vec![one, zero], vec![zero, one]]).expect("unit prior");
    let reading = LinearReading::new(
        vec![ExactRat::new(1, 2).expect("1/2"), one],
        ExactRat::new(1, 4).expect("1/4"),
    )
    .expect("linear reading");
    (prior, reading)
}

#[test]
fn calibration_solve_recovers_planted_parameters_certifies_and_emits_fit_json() {
    let truth = [2.0, 0.5];
    let model = DragModel {
        observed: planted_drag(truth),
    };
    let (prior, reading) = default_prior_and_reading();
    let formal_bound = FormalBound {
        lo: Rat::new(0, 1),
        hi: Rat::new(10, 1),
    };
    let candidates = vec![
        AcquisitionCandidate {
            rank: 1,
            id: "exp-high-load".to_owned(),
            index: IntervalKey::try_new(Rat::new(2, 1), Rat::new(5, 1)).expect("index"),
            witness: IntervalKey::try_new(Rat::new(1, 1), Rat::new(4, 1)).expect("witness"),
        },
        AcquisitionCandidate {
            rank: 2,
            id: "exp-low-load".to_owned(),
            index: IntervalKey::try_new(Rat::new(1, 1), Rat::new(2, 1)).expect("index"),
            witness: IntervalKey::try_new(Rat::new(1, 1), Rat::new(3, 1)).expect("witness"),
        },
    ];

    let config = CalibrationSolveConfig {
        stop: stop(1.0e-11, 1.0e-9, 2),
        barrier_rate: BarrierRate::try_new(ExactRat::new(1, 2).expect("alpha=1/2"))
            .expect("valid barrier rate"),
        equilibrated: CalibrationEquilibratedInput {
            div_residual_abs: ExactRat::new(1, 1000).expect("div"),
            equilibrium_tol: ExactRat::new(1, 100).expect("tol"),
            flux_discrepancy_sq: ExactRat::new(1, 10_000).expect("flux"),
            oscillation_sq: ExactRat::new(1, 100_000).expect("osc"),
        },
        prior: &prior,
        next_reading: &reading,
        acquisition_pool: Some(NextExperimentPool {
            formal_bound: &formal_bound,
            f_star: Rat::new(3, 2),
            candidates: &candidates,
        }),
        ucrs_stamp: "node-1#559400@2026-12-17T22:00:00Z".to_owned(),
    };

    let outcome = calibration_solve(
        &model,
        vec![1.0, 1.0],
        &config,
        &meter(),
        &NdArrayDevice::default(),
    )
    .expect("calibration_solve succeeds");

    for (got, want) in outcome.fit.theta().iter().zip(truth) {
        assert!((got - want).abs() <= 1.0e-8, "theta={:?}", outcome.fit.theta());
    }
    assert!(outcome.cbf_verdict.admits());
    assert!(outcome.receipt.dissipation_at_fit >= 0.0);
    // Non-negative dissipation on every experiment row at the fitted θ.
    let theta = outcome.fit.theta();
    for (e, &f) in FORCES.iter().enumerate() {
        let v = model.observed(e);
        let d = theta[0] * v * v + theta[1] * v * v * v * v;
        assert!(d >= 0.0 && f > 0.0, "row {e} dissipation {d} must be >= 0");
    }
    assert!(outcome.receipt.eig_bits_lo > 0.0);
    assert!(outcome.receipt.eig_bits_hi >= outcome.receipt.eig_bits_lo);
    assert!(outcome.receipt.guaranteed_estimator_bound_sq > 0.0);
    assert_eq!(
        outcome.receipt.proposed_next_experiment.as_deref(),
        Some("exp-high-load")
    );

    let json = outcome.receipt.to_fit_json().expect("fit.json serializes");
    assert!(json.contains("\"receipt_kind\": \"Measured\""));
    assert!(json.contains("\"cbf_verdict\": \"Admissible\""));
    assert!(json.contains("\"ucrs_stamp\": \"node-1#559400@2026-12-17T22:00:00Z\""));
}

#[test]
fn product_only_unidentifiable_model_returns_one_dimensional_quotient_absence() {
    // True product is 6.0, starting from θ₀ = 2.0, θ₁ = 1.0 (product 2.0 != 6.0)
    // so the outer unfold takes a Gauss–Newton step and checks exact ℚ-rank of JᵀJ.
    let model = ProductOnlyModel {
        observed: FORCES.iter().map(|&f| 6.0 * f).collect(),
    };
    let err = calibrate::<B, _, _>(
        &model,
        vec![2.0, 1.0],
        stop(1.0e-9, 1.0e-8, 2),
        &meter(),
        &NdArrayDevice::default(),
    )
    .expect_err("product-only model must refuse with an identifiability quotient");

    match err {
        CalibrationRefuse::UnidentifiedQuotient(q) => {
            assert_eq!(q.rank, 1, "only the product θ₀·θ₁ is identifiable");
            assert_eq!(q.parameter_dim, 2);
            assert_eq!(
                q.null_space_basis.len(),
                1,
                "null space must be 1-dimensional"
            );
            // At θ = (2, 1), J rows are proportional to [1, 2], so ker(J) is spanned by [-2, 1].
            let v = &q.null_space_basis[0];
            assert!((v[0] * 1.0 + v[1] * 2.0).abs() <= 1.0e-9, "v={v:?}");
            assert_eq!(q.separating_instrument, "independent_modulus_interferometer");
            let expected_landauer = landauer_bit_energy_joules(
                NotNan::new(REFERENCE_TEMPERATURE_293_15_K).expect("finite temp"),
            )
            .into_inner();
            assert_eq!(
                q.landauer_price_joules_per_bit.to_bits(),
                expected_landauer.to_bits()
            );
        }
        other => panic!("expected UnidentifiedQuotient, got {other:?}"),
    }
}

#[test]
fn calibration_solve_refuses_inadmissible_target_leaving_safe_set() {
    let model = DragModel {
        observed: planted_drag([2.0, -0.05]),
    };
    let (prior, reading) = default_prior_and_reading();
    let config = CalibrationSolveConfig {
        stop: stop(1.0e-11, 1.0e-9, 2),
        barrier_rate: BarrierRate::try_new(ExactRat::new(1, 2).expect("alpha")).expect("rate"),
        equilibrated: CalibrationEquilibratedInput {
            div_residual_abs: ExactRat::int(0),
            equilibrium_tol: ExactRat::new(1, 100).expect("tol"),
            flux_discrepancy_sq: ExactRat::new(1, 1000).expect("flux"),
            oscillation_sq: ExactRat::int(0),
        },
        prior: &prior,
        next_reading: &reading,
        acquisition_pool: None,
        ucrs_stamp: "node-1#559401@2026-12-17T22:00:00Z".to_owned(),
    };

    let err = calibration_solve(
        &model,
        vec![2.0, 0.5],
        &config,
        &meter(),
        &NdArrayDevice::default(),
    )
    .expect_err("inadmissible target must be refused");

    assert!(matches!(
        err,
        CalibrationSolveRefuse::Fit(ref inner)
            if matches!(inner.as_ref(), CalibrationRefuse::Inadmissible { .. })
    ));
}

#[test]
fn calibration_solve_refuses_when_cbf_decay_bound_is_violated() {
    // Start at θ₀ = (1.0, 1.0) (dissipation margin h_init = 1.0) and converge to (2.0, 0.5)
    // (dissipation margin h_fit = 0.5). With α = 1/4, discrete_cbf requires
    // h_fit >= (1 - α) * h_init = 0.75 * 1.0 = 0.75, so h_fit = 0.5 violates the CBF!
    let model = DragModel {
        observed: planted_drag([2.0, 0.5]),
    };
    let (prior, reading) = default_prior_and_reading();
    let config = CalibrationSolveConfig {
        stop: stop(1.0e-11, 1.0e-9, 2),
        barrier_rate: BarrierRate::try_new(ExactRat::new(1, 4).expect("alpha=1/4")).expect("rate"),
        equilibrated: CalibrationEquilibratedInput {
            div_residual_abs: ExactRat::int(0),
            equilibrium_tol: ExactRat::new(1, 100).expect("tol"),
            flux_discrepancy_sq: ExactRat::new(1, 1000).expect("flux"),
            oscillation_sq: ExactRat::int(0),
        },
        prior: &prior,
        next_reading: &reading,
        acquisition_pool: None,
        ucrs_stamp: "node-1#559402@2026-12-17T22:00:00Z".to_owned(),
    };

    let err = calibration_solve(
        &model,
        vec![1.0, 1.0],
        &config,
        &meter(),
        &NdArrayDevice::default(),
    )
    .expect_err("CBF decay violation must be refused");

    assert!(
        matches!(err, CalibrationSolveRefuse::CbfRefused(_)),
        "expected CbfRefused, got {err:?}"
    );
}
