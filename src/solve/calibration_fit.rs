// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calibration at fixed resolution: Gauss–Newton over the parameters `θ` as an outer
//! unfold around the forward solves of each experiment.
//!
//! For experiments `e = 1..m` with observed values `y_e`, the misfit is
//! `r_e(θ) = J_e(u_e(θ)) − y_e`, where `u_e(θ)` solves `R_e(u, θ) = 0`. One outer step
//! solves every forward problem with [`solve_then_sensitivity`], which returns the
//! converged state and the row `dJ_e/dθ` by one adjoint solve, then takes the
//! Gauss–Newton step `θ₊ = θ − (JᵀJ)⁻¹ Jᵀ r` (Nocedal and Wright 2006, *Numerical
//! Optimization*, Springer, doi:10.1007/978-0-387-40065-5, the Gauss–Newton method of the
//! nonlinear least-squares chapter).
//!
//! Both the outer unfold stop measure and the Gauss–Newton step minimise the same
//! sum-of-squares objective (`‖r(θ)‖₂ = √(∑ r_e²)`). Before solving the normal equations,
//! the exact rank of `JᵀJ` is decided over `ℚ` (via exact rational row-reduction of `J`);
//! rank deficiency returns [`CalibrationRefuse::UnidentifiedQuotient`] naming the
//! null-space basis, the separating instrument, and its `k_B · T · ln 2` Landauer price.
//! On convergence, [`calibrate`] returns [`CalibrationFit`] carrying the fitted
//! parameters, the per-experiment residual vector, and the parameter covariance
//! `(JᵀJ)⁻¹ s²`.

use std::cell::RefCell;

use burn::tensor::backend::AutodiffBackend;
use burn::tensor::Tensor;
use ordered_float::NotNan;
use umst_algebra::ExactRat;
use umst_gate::core_gate::{core_gate, CoreGateOutcome, ScalarConstitutiveResponse};
use umst_math::constants::registry::REFERENCE_TEMPERATURE_293_15_K;
use umst_math::landauer::landauer_bit_energy_joules;
use umst_math::solve_combinator::{CombinatorRefuse, StepEnergyMeter, StrategyRung, UnfoldStop};
use umst_math::solve_kleisli::{nested_unfold, Converged, NestedRefuse};

use super::implicit_adjoint::{
    solve_dense, solve_then_sensitivity, AdjointRefuse, ForwardSolve, ImplicitModel,
};

/// Exact rational quantisation scale (`10⁶`) for exact `ℚ`-rank and null-space elimination.
const RATIONAL_JACOBIAN_SCALE: i128 = 1_000_000;

/// A forward model with experiments and observations, stated for the fit.
pub trait CalibrationModel<B: AutodiffBackend> {
    /// Residual norm of a forward state.
    type ResidualOf: Fn(&Vec<f64>) -> Result<NotNan<f64>, CombinatorRefuse>;
    /// One forward solver step.
    type Step: FnMut(&Vec<f64>, StrategyRung) -> Result<Vec<f64>, CombinatorRefuse>;

    /// Number of experiments.
    fn experiments(&self) -> usize;
    /// Observed value `y_e`.
    fn observed(&self, experiment: usize) -> f64;
    /// The forward solve of experiment `e` at `θ`.
    fn forward(
        &self,
        experiment: usize,
        theta: &[f64],
    ) -> ForwardSolve<Self::ResidualOf, Self::Step>;
    /// `R_e(u, θ)` on Burn tensors.
    fn residual(&self, experiment: usize, u: Tensor<B, 1>, theta: Tensor<B, 1>) -> Tensor<B, 1>;
    /// `J_e(u)` on Burn tensors, of length 1.
    fn observable(&self, experiment: usize, u: Tensor<B, 1>) -> Tensor<B, 1>;
    /// `J_e(u)` on a converged state.
    fn predicted(&self, experiment: usize, u: &[f64]) -> f64;
    /// The constitutive response the core gate judges at `θ`.
    fn response(&self, theta: &[f64]) -> ScalarConstitutiveResponse;
    /// Name of the separating instrument that resolves an unidentifiable parameter quotient.
    fn separating_instrument(&self) -> &'static str {
        "orthogonal_sensitivity_probe"
    }
}

/// Typed absence returned when `rank_ℚ(JᵀJ) < p` (`IDENTIFIABILITY-QUOTIENT-TYPED-ABSENCE`).
///
/// The identifiable quotient has dimension `rank`, and `null_space_basis` spans the
/// unidentifiable directions (`parameter_dim - rank` linearly independent vectors over `ℚ`).
#[derive(Clone, Debug, PartialEq)]
pub struct IdentifiabilityQuotient {
    /// Exact rank of `JᵀJ` over `ℚ`.
    pub rank: usize,
    /// Parameter dimension `p`.
    pub parameter_dim: usize,
    /// Basis vectors of `ker_ℚ(JᵀJ)` (dimension `parameter_dim - rank`).
    pub null_space_basis: Vec<Vec<f64>>,
    /// Separating instrument required to lift the unidentifiable quotient.
    pub separating_instrument: String,
    /// Landauer minimum energy price `k_B · T · ln 2` [J/bit] at the reference temperature.
    pub landauer_price_joules_per_bit: f64,
}

/// Converged Gauss–Newton calibration fit carrying `θ`, per-experiment residuals, and
/// parameter covariance `(JᵀJ)⁻¹ s²`.
#[derive(Clone, Debug)]
pub struct CalibrationFit {
    /// Converged outer unfold carrying the fitted parameter vector `θ`, spend ledger, and certificates.
    pub converged: Converged<Vec<f64>>,
    /// Per-experiment residual vector `r_e = J_e(u_e(θ)) − y_e` at the fitted `θ`.
    pub residuals: Vec<f64>,
    /// Parameter covariance matrix `(JᵀJ)⁻¹ s²` where `s² = (∑ r_e²) / max(1, m − p)`.
    pub covariance: Vec<Vec<f64>>,
    /// Two-sigma (95%) confidence-box half-widths `2 · √(cov[i][i])` per parameter.
    pub half_widths_95: Vec<f64>,
    /// Jacobian `J` (`m × p`) evaluated at the converged `θ`.
    pub jacobian: Vec<Vec<f64>>,
}

impl CalibrationFit {
    /// Fitted parameter vector `θ`.
    #[must_use]
    pub fn theta(&self) -> &[f64] {
        self.converged.value()
    }

    /// 95% confidence box `[θ_i − hw_i, θ_i + hw_i]` for each parameter.
    #[must_use]
    pub fn confidence_box_95(&self) -> Vec<[f64; 2]> {
        self.theta()
            .iter()
            .zip(&self.half_widths_95)
            .map(|(&t, &hw)| [t - hw, t + hw])
            .collect()
    }

    /// Sum-of-squares objective `∑ r_e²`.
    #[must_use]
    pub fn sum_of_squares(&self) -> f64 {
        self.residuals.iter().map(|&r| r * r).sum()
    }

    /// L2 residual norm `√(∑ r_e²)`.
    #[must_use]
    pub fn residual_l2(&self) -> f64 {
        self.sum_of_squares().sqrt()
    }
}

/// Why the fit returns no parameters.
#[derive(Clone, Debug, PartialEq)]
pub enum CalibrationRefuse {
    /// The model states no experiment.
    NoExperiments,
    /// A parameter vector failed the core admissibility gate.
    Inadmissible {
        /// The parameters refused.
        theta: Vec<f64>,
        /// The gate's verdict and terms.
        outcome: CoreGateOutcome,
    },
    /// A forward solve did not converge.
    Forward {
        /// Experiment index.
        experiment: usize,
        /// The nested solve's refusal.
        refuse: Box<NestedRefuse>,
    },
    /// The adjoint refused.
    Adjoint {
        /// Experiment index.
        experiment: usize,
        /// The adjoint's refusal.
        refuse: Box<AdjointRefuse>,
    },
    /// `JᵀJ` is rank-deficient over `ℚ`: returns the identifiable quotient and null-space basis.
    UnidentifiedQuotient(Box<IdentifiabilityQuotient>),
    /// `JᵀJ` is numerically singular or non-finite during linear solve.
    Unidentified,
    /// The outer unfold stalled, spent its budget or refused.
    Outer(Box<NestedRefuse>),
}

/// Exact rank and null-space basis of `J` (hence of `JᵀJ`) over `ℚ` using rational RREF.
///
/// Over `ℚ`, `rank(JᵀJ) == rank(J)` and `ker(JᵀJ) == ker(J)`. Reducing `J` directly avoids
/// squaring condition numbers and keeps rational numerators/denominators compact.
fn rational_jacobian_rank_and_null_space(
    jacobian: &[Vec<f64>],
) -> Result<(usize, Vec<Vec<f64>>), CalibrationRefuse> {
    let m = jacobian.len();
    let p = jacobian.first().map_or(0, Vec::len);
    if m == 0 || p == 0 {
        return Err(CalibrationRefuse::Unidentified);
    }
    let mut mat: Vec<Vec<ExactRat>> = Vec::with_capacity(m);
    for row in jacobian {
        if row.len() != p {
            return Err(CalibrationRefuse::Unidentified);
        }
        let mut qrow = Vec::with_capacity(p);
        for &v in row {
            if !v.is_finite() {
                return Err(CalibrationRefuse::Unidentified);
            }
            let scaled = (v * (RATIONAL_JACOBIAN_SCALE as f64)).round();
            if !scaled.is_finite() || scaled.abs() > (i64::MAX as f64) {
                return Err(CalibrationRefuse::Unidentified);
            }
            let rat = ExactRat::new(scaled as i128, RATIONAL_JACOBIAN_SCALE)
                .map_err(|_| CalibrationRefuse::Unidentified)?;
            qrow.push(rat);
        }
        mat.push(qrow);
    }

    let zero = ExactRat::int(0);
    let one = ExactRat::int(1);
    let mut pivot_cols: Vec<usize> = Vec::new();
    let mut r = 0usize;
    for col in 0..p {
        if r >= m {
            break;
        }
        let Some(pivot_row) = (r..m).find(|&i| mat[i][col] != zero) else {
            continue;
        };
        mat.swap(r, pivot_row);
        let pv = mat[r][col];
        for j in col..p {
            mat[r][j] = mat[r][j]
                .checked_div(pv)
                .map_err(|_| CalibrationRefuse::Unidentified)?;
        }
        for i in 0..m {
            if i == r || mat[i][col] == zero {
                continue;
            }
            let factor = mat[i][col];
            for j in col..p {
                let prod = factor
                    .checked_mul(mat[r][j])
                    .map_err(|_| CalibrationRefuse::Unidentified)?;
                mat[i][j] = mat[i][j]
                    .checked_sub(prod)
                    .map_err(|_| CalibrationRefuse::Unidentified)?;
            }
        }
        pivot_cols.push(col);
        r += 1;
    }

    let rank = pivot_cols.len();
    let mut null_basis: Vec<Vec<f64>> = Vec::with_capacity(p - rank);
    for free_col in 0..p {
        if pivot_cols.contains(&free_col) {
            continue;
        }
        let mut vec_q = vec![zero; p];
        vec_q[free_col] = one;
        for (row_idx, &pcol) in pivot_cols.iter().enumerate() {
            vec_q[pcol] = zero
                .checked_sub(mat[row_idx][free_col])
                .map_err(|_| CalibrationRefuse::Unidentified)?;
        }
        let vec_f: Vec<f64> = vec_q
            .iter()
            .map(|q| (q.num() as f64) / (q.den() as f64))
            .collect();
        null_basis.push(vec_f);
    }
    Ok((rank, null_basis))
}

/// Fit `θ` from `theta0` by Gauss–Newton under `stop`; each accepted `θ` passes the core
/// gate. Returns [`CalibrationFit`] carrying `θ`, per-experiment residuals, and parameter
/// covariance `(JᵀJ)⁻¹ s²`.
pub fn calibrate<B, M, Meter>(
    model: &M,
    theta0: Vec<f64>,
    stop: UnfoldStop,
    meter: &Meter,
    device: &B::Device,
) -> Result<CalibrationFit, CalibrationRefuse>
where
    B: AutodiffBackend,
    M: CalibrationModel<B>,
    Meter: StepEnergyMeter,
{
    if model.experiments() == 0 {
        return Err(CalibrationRefuse::NoExperiments);
    }
    admit(model, &theta0)?;
    let cause: RefCell<Option<CalibrationRefuse>> = RefCell::new(None);
    let carry = |refuse: CalibrationRefuse| {
        *cause.borrow_mut() = Some(refuse);
        CombinatorRefuse::StepRefused
    };
    let outcome = nested_unfold(
        theta0,
        |theta: &Vec<f64>| misfit_l2(model, theta, meter).map_err(carry),
        |theta: &Vec<f64>, _rung| {
            gauss_newton_step::<B, M, Meter>(model, theta, meter, device).map_err(carry)
        },
        stop,
        meter,
    );
    let converged = outcome.map_err(|outer| match cause.borrow_mut().take() {
        Some(inner) => inner,
        None => CalibrationRefuse::Outer(Box::new(outer)),
    })?;

    let ResidualSystem {
        residuals,
        jacobian,
        jtj,
        ..
    } = evaluate_jacobian_and_residuals::<B, M, Meter>(model, converged.value(), meter, device)?;
    check_identifiability(model, &jacobian)?;

    let p = converged.value().len();
    let m = model.experiments();
    let ssr: f64 = residuals.iter().map(|&r| r * r).sum();
    let dof = if m > p { (m - p) as f64 } else { 1.0 };
    let s2 = ssr / dof;

    let mut inv_jtj = vec![vec![0.0; p]; p];
    for col in 0..p {
        let mut e_col = vec![0.0; p];
        e_col[col] = 1.0;
        let x = solve_dense(jtj.clone(), e_col).map_err(|_| CalibrationRefuse::Unidentified)?;
        for row in 0..p {
            inv_jtj[row][col] = x[row];
        }
    }

    let covariance: Vec<Vec<f64>> = inv_jtj
        .iter()
        .map(|row| row.iter().map(|&v| v * s2).collect())
        .collect();
    let mut half_widths_95 = Vec::with_capacity(p);
    for (i, row) in covariance.iter().enumerate() {
        let diag = row[i];
        if !diag.is_finite() || diag < 0.0 {
            return Err(CalibrationRefuse::Unidentified);
        }
        let sigma = diag.sqrt();
        half_widths_95.push(sigma + sigma);
    }

    Ok(CalibrationFit {
        converged,
        residuals,
        covariance,
        half_widths_95,
        jacobian,
    })
}

/// The core gate on the response the model states at `θ`.
fn admit<B: AutodiffBackend, M: CalibrationModel<B>>(
    model: &M,
    theta: &[f64],
) -> Result<(), CalibrationRefuse> {
    let outcome = core_gate(&model.response(theta), true, 0.0);
    if outcome.is_accepted() {
        Ok(())
    } else {
        Err(CalibrationRefuse::Inadmissible {
            theta: theta.to_vec(),
            outcome,
        })
    }
}

/// `‖r(θ)‖₂ = √(∑_e (J_e(u_e(θ)) − y_e)²)` — same sum-of-squares objective minimised by
/// the Gauss–Newton step.
fn misfit_l2<B: AutodiffBackend, M: CalibrationModel<B>, Meter: StepEnergyMeter>(
    model: &M,
    theta: &[f64],
    meter: &Meter,
) -> Result<NotNan<f64>, CalibrationRefuse> {
    let mut ssr = 0.0_f64;
    for e in 0..model.experiments() {
        let ForwardSolve {
            initial,
            residual_of,
            step,
            stop,
        } = model.forward(e, theta);
        let state = nested_unfold(initial, residual_of, step, stop, meter).map_err(|refuse| {
            CalibrationRefuse::Forward {
                experiment: e,
                refuse: Box::new(refuse),
            }
        })?;
        let r = model.predicted(e, state.value()) - model.observed(e);
        ssr += r * r;
    }
    NotNan::new(ssr.sqrt()).map_err(|_| CalibrationRefuse::Unidentified)
}

/// Check exact `ℚ`-rank of `J` (hence `JᵀJ`); refuse with [`IdentifiabilityQuotient`] if rank < p.
fn check_identifiability<B: AutodiffBackend, M: CalibrationModel<B>>(
    model: &M,
    jacobian: &[Vec<f64>],
) -> Result<(), CalibrationRefuse> {
    let p = jacobian.first().map_or(0, Vec::len);
    let (rank, null_space_basis) = rational_jacobian_rank_and_null_space(jacobian)?;
    if rank < p {
        let temp = NotNan::new(REFERENCE_TEMPERATURE_293_15_K)
            .map_err(|_| CalibrationRefuse::Unidentified)?;
        let price = landauer_bit_energy_joules(temp).into_inner();
        return Err(CalibrationRefuse::UnidentifiedQuotient(Box::new(
            IdentifiabilityQuotient {
                rank,
                parameter_dim: p,
                null_space_basis,
                separating_instrument: model.separating_instrument().to_owned(),
                landauer_price_joules_per_bit: price,
            },
        )));
    }
    Ok(())
}

/// Linearised residual system `(r, J, JᵀJ, Jᵀr)` at a parameter vector `θ`.
struct ResidualSystem {
    residuals: Vec<f64>,
    jacobian: Vec<Vec<f64>>,
    jtj: Vec<Vec<f64>>,
    jtr: Vec<f64>,
}

/// Evaluate residuals, Jacobian `J`, `JᵀJ`, and `Jᵀr` at `θ`.
fn evaluate_jacobian_and_residuals<B, M, Meter>(
    model: &M,
    theta: &[f64],
    meter: &Meter,
    device: &B::Device,
) -> Result<ResidualSystem, CalibrationRefuse>
where
    B: AutodiffBackend,
    M: CalibrationModel<B>,
    Meter: StepEnergyMeter,
{
    let m = model.experiments();
    let p = theta.len();
    let mut residuals = Vec::with_capacity(m);
    let mut jacobian = Vec::with_capacity(m);
    let mut jtj = vec![vec![0.0; p]; p];
    let mut jtr = vec![0.0; p];
    for e in 0..m {
        let (state, sensitivity) = solve_then_sensitivity::<B, _, _, _, _, _>(
            model.forward(e, theta),
            meter,
            &ImplicitModel {
                theta,
                residual: |u, t| model.residual(e, u, t),
                target: |u| model.observable(e, u),
            },
            device,
        );
        let state = state.map_err(|refuse| CalibrationRefuse::Forward {
            experiment: e,
            refuse: Box::new(refuse),
        })?;
        let row = sensitivity
            .map_err(|refuse| CalibrationRefuse::Adjoint {
                experiment: e,
                refuse: Box::new(refuse),
            })?
            .dj_dtheta;
        let r = model.predicted(e, state.value()) - model.observed(e);
        for i in 0..p {
            jtr[i] += row[i] * r;
            for k in 0..p {
                jtj[i][k] += row[i] * row[k];
            }
        }
        residuals.push(r);
        jacobian.push(row);
    }
    Ok(ResidualSystem {
        residuals,
        jacobian,
        jtj,
        jtr,
    })
}

/// One Gauss–Newton step from `θ`, checked for exact `ℚ`-identifiability and admitted by the core gate.
fn gauss_newton_step<B, M, Meter>(
    model: &M,
    theta: &[f64],
    meter: &Meter,
    device: &B::Device,
) -> Result<Vec<f64>, CalibrationRefuse>
where
    B: AutodiffBackend,
    M: CalibrationModel<B>,
    Meter: StepEnergyMeter,
{
    let ResidualSystem {
        jacobian, jtj, jtr, ..
    } = evaluate_jacobian_and_residuals::<B, M, Meter>(model, theta, meter, device)?;
    check_identifiability(model, &jacobian)?;
    let delta = solve_dense(jtj, jtr).map_err(|_| CalibrationRefuse::Unidentified)?;
    let next: Vec<f64> = theta.iter().zip(&delta).map(|(t, d)| t - d).collect();
    admit(model, &next)?;
    Ok(next)
}
