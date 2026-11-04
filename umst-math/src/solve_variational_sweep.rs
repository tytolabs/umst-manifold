// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Monotone-energy variational sweep with a Rayleigh enclosure and a truncation-weight grade (cell
//! UNFOLD-VARIATIONAL-SWEEP; rows 21 and 32, laws L2 and L8 of `UMST_UNFOLD_CROSS_DOMAIN.md` §4.1 and §6).
//!
//! For a symmetric operator `H` and any non-zero vector `ψ`, the Rayleigh quotient `R(ψ) = ψᵀHψ / ψᵀψ` bounds the
//! lowest eigenvalue from above, `E₀ ≤ R(ψ)` (Rayleigh–Ritz; White 1992 and Schollwöck 2011 for the sweep). A sweep
//! step replaces `ψ` by `ψ'` and discards a weight `w ∈ [0, 1]` of the truncated spectrum. This module
//!
//! - computes both quotients in exact rationals, so the certificate's energies are recomputed, never trusted (L8);
//! - admits the step only when `R(ψ') ≤ R(ψ)`, and refuses an energy increase as a typed value;
//! - encloses the ground energy as `(−∞, R(ψ')]`, an upper bound only, because the variational manifold is not
//!   convex and a global minimum is not certified (row 21);
//! - grades the step by its discarded weight, and the grades of a run add in the monoid `(ℚ≥0, +, 0)` (L2), so the
//!   ledger of a nested or split sweep carries the same total under any bracketing.
//!
//! A vector computed in floats is lifted exactly (each float is a dyadic rational), so the upper bound holds for the
//! float state itself.

use crate::exact::{Measured, RatRefusal, Rational};

/// Why a sweep, its operator or its ledger is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariationalSweepRefusal {
    /// The operator is not square of the stated order.
    NotSquare {
        /// Entries expected (`n²`).
        expected: usize,
        /// Entries found.
        found: usize,
    },
    /// The operator is not symmetric at `(row, col)`.
    NotSymmetric {
        /// Row.
        row: usize,
        /// Column.
        col: usize,
    },
    /// A vector's length differs from the operator's order.
    LengthMismatch {
        /// Operator order.
        expected: usize,
        /// Vector length.
        found: usize,
    },
    /// The vector is zero, so it has no Rayleigh quotient.
    ZeroVector,
    /// A float component is not finite or is finer than the exact carrier's grid.
    NotExact,
    /// The discarded weight lies outside `[0, 1]`.
    WeightOutOfRange(Rational),
    /// The sweep raised the energy.
    EnergyIncrease {
        /// `R(ψ)`.
        before: Rational,
        /// `R(ψ')`.
        after: Rational,
    },
    /// A step does not start where the ledger's last step ended.
    ChainBroken {
        /// Energy the ledger ended at.
        ledger: Rational,
        /// Energy the step starts at.
        step: Rational,
    },
    /// A certificate's stored energy disagrees with its exact recomputation.
    CertificateMismatch {
        /// Stored.
        stored: Rational,
        /// Recomputed.
        recomputed: Rational,
    },
    /// Exact arithmetic left `i128`.
    Rational(RatRefusal),
}

impl From<RatRefusal> for VariationalSweepRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Rational(r)
    }
}

/// A symmetric operator of order `n` in exact rationals, row-major.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymmetricOperator {
    order: usize,
    entries: Vec<Rational>,
}

impl SymmetricOperator {
    /// Bind a row-major `n × n` operator, checked square and symmetric.
    ///
    /// # Errors
    /// [`VariationalSweepRefusal::NotSquare`] or [`VariationalSweepRefusal::NotSymmetric`].
    pub fn new(order: usize, entries: Vec<Rational>) -> Result<Self, VariationalSweepRefusal> {
        let expected = order.checked_mul(order).ok_or(RatRefusal::Overflow)?;
        if entries.len() != expected {
            return Err(VariationalSweepRefusal::NotSquare {
                expected,
                found: entries.len(),
            });
        }
        for row in 0..order {
            for col in (row + 1)..order {
                if entries[row * order + col] != entries[col * order + row] {
                    return Err(VariationalSweepRefusal::NotSymmetric { row, col });
                }
            }
        }
        Ok(Self { order, entries })
    }

    /// Order `n`.
    pub fn order(&self) -> usize {
        self.order
    }

    /// The exact Rayleigh quotient `ψᵀHψ / ψᵀψ`.
    ///
    /// # Errors
    /// [`VariationalSweepRefusal::LengthMismatch`], [`VariationalSweepRefusal::ZeroVector`], or an arithmetic refusal.
    pub fn rayleigh_quotient(&self, psi: &[Rational]) -> Result<Rational, VariationalSweepRefusal> {
        if psi.len() != self.order {
            return Err(VariationalSweepRefusal::LengthMismatch {
                expected: self.order,
                found: psi.len(),
            });
        }
        let mut norm_sq = Rational::int(0);
        let mut energy = Rational::int(0);
        for (i, &pi) in psi.iter().enumerate() {
            norm_sq = norm_sq.checked_add(pi.checked_mul(pi)?)?;
            let mut row = Rational::int(0);
            for (j, &pj) in psi.iter().enumerate() {
                row = row.checked_add(self.entries[i * self.order + j].checked_mul(pj)?)?;
            }
            energy = energy.checked_add(pi.checked_mul(row)?)?;
        }
        if norm_sq.is_zero() {
            return Err(VariationalSweepRefusal::ZeroVector);
        }
        Ok(energy.checked_div(norm_sq)?)
    }
}

/// Lift a float vector exactly: each finite float is a dyadic rational.
///
/// # Errors
/// [`VariationalSweepRefusal::NotExact`] for a non-finite component or one finer than the carrier's grid.
pub fn lift_exact(psi: &[f64]) -> Result<Vec<Rational>, VariationalSweepRefusal> {
    psi.iter()
        .map(|&x| {
            let e = Measured::new(x, 0.0)
                .enclose()
                .map_err(|_| VariationalSweepRefusal::NotExact)?;
            if e.lo() == e.hi() {
                Ok(e.lo())
            } else {
                Err(VariationalSweepRefusal::NotExact)
            }
        })
        .collect()
}

/// The discarded weight of a sweep as a grade of the additive monoid `(ℚ≥0, +, 0)` (law L2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TruncationGrade(Rational);

impl TruncationGrade {
    /// Monoid identity: nothing discarded.
    pub const NONE: Self = Self(Rational::int(0));

    /// The grade of one step's discarded weight `w ∈ [0, 1]`.
    ///
    /// # Errors
    /// [`VariationalSweepRefusal::WeightOutOfRange`] outside `[0, 1]`.
    pub fn of_step(weight: Rational) -> Result<Self, VariationalSweepRefusal> {
        if weight.is_negative() || Rational::int(1) < weight {
            return Err(VariationalSweepRefusal::WeightOutOfRange(weight));
        }
        Ok(Self(weight))
    }

    /// Monoid operation: discarded weights add.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] when the sum leaves `i128`.
    pub fn combine(self, other: Self) -> Result<Self, RatRefusal> {
        Ok(Self(self.0.checked_add(other.0)?))
    }

    /// Total discarded weight.
    pub fn weight(self) -> Rational {
        self.0
    }
}

/// The certificate of one admitted sweep step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SweepCertificate {
    before: Rational,
    after: Rational,
    grade: TruncationGrade,
}

impl SweepCertificate {
    /// Admit the sweep `ψ → ψ'` with discarded weight `w`: both quotients are computed exactly and the energy must
    /// not rise.
    ///
    /// # Errors
    /// [`VariationalSweepRefusal::EnergyIncrease`] when `R(ψ') > R(ψ)`, and the refusals of
    /// [`SymmetricOperator::rayleigh_quotient`] and [`TruncationGrade::of_step`].
    pub fn admit(
        h: &SymmetricOperator,
        psi: &[Rational],
        psi_next: &[Rational],
        discarded_weight: Rational,
    ) -> Result<Self, VariationalSweepRefusal> {
        let grade = TruncationGrade::of_step(discarded_weight)?;
        let before = h.rayleigh_quotient(psi)?;
        let after = h.rayleigh_quotient(psi_next)?;
        if before < after {
            return Err(VariationalSweepRefusal::EnergyIncrease { before, after });
        }
        Ok(Self {
            before,
            after,
            grade,
        })
    }

    /// Independent exact check (L8): recompute `R(ψ')` and compare with the stored energy.
    ///
    /// # Errors
    /// [`VariationalSweepRefusal::CertificateMismatch`] when they differ, and the refusals of the recomputation.
    pub fn check(
        &self,
        h: &SymmetricOperator,
        psi_next: &[Rational],
    ) -> Result<(), VariationalSweepRefusal> {
        let recomputed = h.rayleigh_quotient(psi_next)?;
        if recomputed != self.after {
            return Err(VariationalSweepRefusal::CertificateMismatch {
                stored: self.after,
                recomputed,
            });
        }
        Ok(())
    }

    /// `R(ψ)`.
    pub fn energy_before(&self) -> Rational {
        self.before
    }

    /// `R(ψ')`.
    pub fn energy_after(&self) -> Rational {
        self.after
    }

    /// The exact energy drop `R(ψ) − R(ψ') ≥ 0`.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] when the difference leaves `i128`.
    pub fn energy_drop(&self) -> Result<Rational, RatRefusal> {
        self.before.checked_sub(self.after)
    }

    /// Rayleigh–Ritz enclosure of the ground energy: `E₀ ≤` this value (an upper bound only).
    pub fn ground_energy_upper_bound(&self) -> Rational {
        self.after
    }

    /// The step's truncation grade.
    pub fn grade(&self) -> TruncationGrade {
        self.grade
    }
}

/// The ledger of a sweep run: the energy it ended at, the total grade and the step count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SweepLedger {
    start: Rational,
    end: Rational,
    grade: TruncationGrade,
    steps: u64,
}

impl SweepLedger {
    /// A ledger of one step.
    pub fn of(step: SweepCertificate) -> Self {
        Self {
            start: step.before,
            end: step.after,
            grade: step.grade,
            steps: 1,
        }
    }

    /// Compose two runs, the second starting where the first ended; grades add (L2) and the energy stays monotone.
    ///
    /// # Errors
    /// [`VariationalSweepRefusal::ChainBroken`] when the runs do not meet, and an arithmetic refusal.
    pub fn then(self, next: Self) -> Result<Self, VariationalSweepRefusal> {
        if self.end != next.start {
            return Err(VariationalSweepRefusal::ChainBroken {
                ledger: self.end,
                step: next.start,
            });
        }
        Ok(Self {
            start: self.start,
            end: next.end,
            grade: self.grade.combine(next.grade)?,
            steps: self
                .steps
                .checked_add(next.steps)
                .ok_or(RatRefusal::Overflow)?,
        })
    }

    /// Energy at the start of the run.
    pub fn start(&self) -> Rational {
        self.start
    }

    /// Energy at the end of the run: an upper bound on `E₀`.
    pub fn end(&self) -> Rational {
        self.end
    }

    /// Total truncation grade.
    pub fn grade(&self) -> TruncationGrade {
        self.grade
    }

    /// Steps in the run.
    pub fn steps(&self) -> u64 {
        self.steps
    }
}
