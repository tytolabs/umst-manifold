// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A Burn tensor solve state whose exact certificate is lifted to rationals at Converged (cell
//! UNFOLD-TENSOR-STATE-CERTIFICATE, six-fibre blueprint §12.6; law L8 of the cross-domain unfold).
//!
//! The unfold runs on Burn tensors and decides convergence on a float residual. At `Converged` the iterate is lifted
//! to exact rationals (every finite float is a dyadic rational, read by [`Measured::enclose`] with a zero bound), the
//! residual `r = b − A x` of the exact problem is recomputed in ℚ, its norm is enclosed by
//! [`VectorResidual`] and the certificate stands only when the upper end of that enclosure meets the tolerance
//! the unfold used, itself read exactly. A float convergence that the exact recomputation does not confirm is the
//! typed refusal [`TensorCertificateRefusal::ExactResidualAboveTolerance`], never a certificate.

use burn::tensor::backend::Backend;
use burn::tensor::Tensor;
use umst_math::exact::{Measured, RatRefusal, Rational};
use umst_math::solve_combinator::SolveOutcome;
use umst_math::solve_vector_residual::{ResidualNorm, VectorResidual, VectorResidualRefusal};

/// Why a certificate lift fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TensorCertificateRefusal {
    /// The outcome is not `Converged`.
    NotConverged,
    /// A tensor component (or the tolerance) is not finite or is finer than the exact carrier's grid.
    NotExact {
        /// Index of the component, or `None` for the tolerance.
        index: Option<usize>,
    },
    /// The problem is not square, or the iterate's length differs from its order.
    ShapeMismatch {
        /// Order of the problem.
        order: usize,
        /// Length found.
        found: usize,
    },
    /// The exact residual's norm exceeds the tolerance: the float convergence is not confirmed in ℚ.
    ExactResidualAboveTolerance {
        /// Upper end of the exact residual norm's enclosure.
        residual: Rational,
        /// Tolerance, read exactly.
        tolerance: Rational,
    },
    /// The residual vector was refused.
    Residual(VectorResidualRefusal),
    /// Exact arithmetic left `i128`.
    Rational(RatRefusal),
}

impl From<RatRefusal> for TensorCertificateRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Rational(r)
    }
}

impl From<VectorResidualRefusal> for TensorCertificateRefusal {
    fn from(r: VectorResidualRefusal) -> Self {
        Self::Residual(r)
    }
}

/// The exact linear problem `A x = b` a tensor solve approximates; `A` is row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExactLinearProblem {
    order: usize,
    a: Vec<Rational>,
    b: Vec<Rational>,
}

impl ExactLinearProblem {
    /// Bind `A` (`n × n`, row-major) and `b` (`n`).
    ///
    /// # Errors
    /// [`TensorCertificateRefusal::ShapeMismatch`] when the lengths disagree with `n`.
    pub fn new(
        order: usize,
        a: Vec<Rational>,
        b: Vec<Rational>,
    ) -> Result<Self, TensorCertificateRefusal> {
        let square = order.checked_mul(order).ok_or(RatRefusal::Overflow)?;
        if a.len() != square {
            return Err(TensorCertificateRefusal::ShapeMismatch {
                order,
                found: a.len(),
            });
        }
        if b.len() != order {
            return Err(TensorCertificateRefusal::ShapeMismatch {
                order,
                found: b.len(),
            });
        }
        Ok(Self { order, a, b })
    }

    /// Order `n`.
    pub fn order(&self) -> usize {
        self.order
    }

    /// The exact residual `b − A x`.
    ///
    /// # Errors
    /// [`TensorCertificateRefusal::ShapeMismatch`] or an arithmetic refusal.
    pub fn residual(&self, x: &[Rational]) -> Result<Vec<Rational>, TensorCertificateRefusal> {
        if x.len() != self.order {
            return Err(TensorCertificateRefusal::ShapeMismatch {
                order: self.order,
                found: x.len(),
            });
        }
        (0..self.order)
            .map(|i| {
                let ax = x
                    .iter()
                    .enumerate()
                    .try_fold(Rational::int(0), |acc, (j, &xj)| {
                        acc.checked_add(self.a[i * self.order + j].checked_mul(xj)?)
                    })?;
                Ok(self.b[i].checked_sub(ax)?)
            })
            .collect()
    }
}

/// A Burn tensor solve state: the iterate as a rank-one tensor.
#[derive(Clone, Debug)]
pub struct TensorSolveState<B: Backend> {
    x: Tensor<B, 1>,
}

impl<B: Backend> TensorSolveState<B> {
    /// Wrap an iterate.
    pub fn new(x: Tensor<B, 1>) -> Self {
        Self { x }
    }

    /// The iterate.
    pub fn tensor(&self) -> &Tensor<B, 1> {
        &self.x
    }

    /// The iterate's components read as `f64` (each `f32` or `f64` element widens exactly).
    pub fn components(&self) -> Vec<f64> {
        self.x.clone().into_data().convert::<f64>().value
    }
}

/// The exact certificate of a converged tensor solve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TensorStateCertificate {
    x: Vec<Rational>,
    residual_norm_hi: Rational,
    tolerance: Rational,
    norm: ResidualNorm,
}

impl TensorStateCertificate {
    /// The iterate, lifted exactly.
    pub fn x(&self) -> &[Rational] {
        &self.x
    }

    /// Upper end of the exact residual norm's enclosure, at most [`Self::tolerance`].
    pub fn residual_norm_hi(&self) -> Rational {
        self.residual_norm_hi
    }

    /// The tolerance the unfold used, read exactly.
    pub fn tolerance(&self) -> Rational {
        self.tolerance
    }

    /// The norm the residual is taken in.
    pub fn norm(&self) -> ResidualNorm {
        self.norm
    }
}

fn lift(x: f64, index: Option<usize>) -> Result<Rational, TensorCertificateRefusal> {
    let e = Measured::new(x, 0.0)
        .enclose()
        .map_err(|_| TensorCertificateRefusal::NotExact { index })?;
    if e.lo() == e.hi() {
        Ok(e.lo())
    } else {
        Err(TensorCertificateRefusal::NotExact { index })
    }
}

/// Lift a converged tensor solve of `problem` to its exact certificate in the residual norm `norm`.
///
/// # Errors
/// [`TensorCertificateRefusal::NotConverged`] for a stalled or budget-spent outcome,
/// [`TensorCertificateRefusal::ExactResidualAboveTolerance`] when the exact residual does not meet the tolerance,
/// and the lifting, shape and arithmetic refusals.
pub fn certificate_at_converged<B: Backend>(
    outcome: &SolveOutcome<TensorSolveState<B>>,
    problem: &ExactLinearProblem,
    norm: ResidualNorm,
) -> Result<TensorStateCertificate, TensorCertificateRefusal> {
    let (state, certificate) = match outcome {
        SolveOutcome::Converged { x, certificate } => (x, certificate),
        SolveOutcome::Stalled { .. } | SolveOutcome::BudgetSpent { .. } => {
            return Err(TensorCertificateRefusal::NotConverged)
        }
    };
    let tolerance = lift(certificate.tolerance().residual().into_inner(), None)?;
    let x = state
        .components()
        .into_iter()
        .enumerate()
        .map(|(i, v)| lift(v, Some(i)))
        .collect::<Result<Vec<_>, _>>()?;
    let residual = VectorResidual::from_exact(&problem.residual(&x)?)?;
    let residual_norm_hi = residual.enclosure_of(norm)?.hi();
    if tolerance < residual_norm_hi {
        return Err(TensorCertificateRefusal::ExactResidualAboveTolerance {
            residual: residual_norm_hi,
            tolerance,
        });
    }
    Ok(TensorStateCertificate {
        x,
        residual_norm_hi,
        tolerance,
        norm,
    })
}
