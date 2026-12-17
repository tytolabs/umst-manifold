// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Coalgebraic solve combinator: a budgeted unfold with typed outcomes.
//!
//! Termination is the second-law budget, never a compiled iteration cap.
//! Each step debits **measured** energy (elapsed × package power from a
//! UCRS/powermetrics reader). Landauer `k_B · T · ln 2 · bits` is a certified
//! floor: measured must be ≥ floor. No reader ⇒ [`CombinatorRefuse::Unmeasured`].
//! Stall is judged over a problem-derived window, not a single residual bump.
//!
//! Proof anchors: `LandauerBound` / `idealResetErasure`; Gate `clausiusDuhemFwd`.
//! DOI: 10.5281/zenodo.19159660

use crate::landauer::K_B;
use ordered_float::NotNan;

/// Why the combinator refuses to start or continue (not a solve outcome).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombinatorRefuse {
    /// A quantity was NaN or infinite.
    NonFiniteQuantity,
    /// Operator/problem budget was not strictly positive.
    NonPositiveBudget,
    /// Temperature was not strictly positive.
    NonPositiveTemperature,
    /// Problem-derived tolerance was not strictly positive.
    NonPositiveTolerance,
    /// Bits erased per step was not strictly positive (would stall the measure).
    NonPositiveBits,
    /// No UCRS/powermetrics package-power reader is available.
    Unmeasured,
    /// Measured step energy was below the certified Landauer floor.
    MeasuredBelowFloor,
    /// Progress window length was not strictly positive.
    NonPositiveWindow,
    /// Two energy budgets at different temperatures were added or compared.
    TemperatureMismatch,
    /// A budget split or sum is not exact in binary64: its parts would not add back to the whole.
    InexactBudgetSum,
    /// A step's own nested solve, adjoint or admissibility gate refused; the caller that
    /// built the step carries the typed cause.
    StepRefused,
    /// The scalar residual is not the norm of its residual vector (a signed or mis-normed residual would meet any
    /// tolerance from below).
    ResidualNotItsNorm(crate::solve_vector_residual::VectorResidualRefusal),
}

/// Remaining energy, set by the operator or the problem. Never a compiled cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnergyBudget {
    joules: NotNan<f64>,
    temperature_k: NotNan<f64>,
}

impl EnergyBudget {
    /// Build a live budget. Both arguments must be finite and strictly positive.
    pub fn from_joules_at(joules: f64, temperature_k: f64) -> Result<Self, CombinatorRefuse> {
        let joules = finite_positive(joules, CombinatorRefuse::NonPositiveBudget)?;
        let temperature_k =
            finite_positive(temperature_k, CombinatorRefuse::NonPositiveTemperature)?;
        Ok(Self {
            joules,
            temperature_k,
        })
    }

    /// Joules still available.
    pub fn remaining_joules(self) -> NotNan<f64> {
        self.joules
    }

    /// Absolute temperature used for the Landauer floor (kelvin).
    pub fn temperature_k(self) -> NotNan<f64> {
        self.temperature_k
    }

    /// Monoid operation: the budget of an outer solve is the sum of its inner budgets.
    ///
    /// Defined for budgets at one temperature whose binary64 sum is exact (zero
    /// two-sum error), so the operation is associative and commutative with
    /// the zero share of [`EnergyBudget::split`] as identity; anything else is a typed refusal.
    pub fn plus(self, other: Self) -> Result<Self, CombinatorRefuse> {
        if self.temperature_k != other.temperature_k {
            return Err(CombinatorRefuse::TemperatureMismatch);
        }
        let (sum, err) = two_sum(self.joules.into_inner(), other.joules.into_inner());
        if err != 0.0 {
            return Err(CombinatorRefuse::InexactBudgetSum);
        }
        Ok(Self {
            joules: finite_non_negative(sum)?,
            temperature_k: self.temperature_k,
        })
    }

    /// Split into a share of `first_joules` for one nested solve and the rest.
    ///
    /// The two shares add back to `self` exactly under [`EnergyBudget::plus`];
    /// a share outside `[0, remaining]` or a split that would not add back exactly is refused.
    pub fn split(self, first_joules: f64) -> Result<(Self, Self), CombinatorRefuse> {
        let first = finite_non_negative(first_joules)?;
        if first > self.joules {
            return Err(CombinatorRefuse::NonPositiveBudget);
        }
        let rest = finite_non_negative(self.joules.into_inner() - first.into_inner())?;
        let (sum, err) = two_sum(first.into_inner(), rest.into_inner());
        if err != 0.0 || sum != self.joules.into_inner() {
            return Err(CombinatorRefuse::InexactBudgetSum);
        }
        let share = |joules| Self {
            joules,
            temperature_k: self.temperature_k,
        };
        Ok((share(first), share(rest)))
    }

    fn try_debit(self, joules: f64) -> Result<Self, CombinatorRefuse> {
        let next = self.joules.into_inner() - joules;
        if next < 0.0 {
            return Err(CombinatorRefuse::NonPositiveBudget);
        }
        let joules = finite_non_negative(next)?;
        Ok(Self {
            joules,
            temperature_k: self.temperature_k,
        })
    }
}

/// The grade of a step spend: measured live, bounded above from elapsed × ceiling, or absent.
///
/// Ordered `Absent < BoundedAbove < Measured`; the grade of a sum is the meet (the weaker one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnergySpendProvenance {
    /// No reading: the step ran and its joules are unknown (a typed absence, never a number).
    Absent,
    /// Elapsed × operator-supplied package power ceiling (conservative upper bound).
    BoundedAbove,
    /// Elapsed × package power, or a package energy counter, from a reader or injected meter.
    Measured,
}

/// Energy already spent, graded by [`EnergySpendProvenance`]. Commutative monoid under
/// addition with the meet of grades.
///
/// `joules` is finite and ≥ 0 when present, and absent exactly when the grade is
/// [`EnergySpendProvenance::Absent`] (constructor invariant).
#[derive(Clone, Copy, Debug)]
pub struct EnergySpent {
    joules: Option<f64>,
    provenance: EnergySpendProvenance,
}

impl PartialEq for EnergySpent {
    fn eq(&self, other: &Self) -> bool {
        self.joules == other.joules
    }
}

impl Eq for EnergySpent {}

impl EnergySpent {
    /// Additive identity (Defined 0 J).
    pub fn zero() -> Self {
        Self {
            joules: Some(0.0),
            provenance: EnergySpendProvenance::Measured,
        }
    }

    /// A spend measured by a reader: finite and ≥ 0, else refused.
    pub fn measured(joules: f64) -> Result<Self, CombinatorRefuse> {
        Self::from_finite_non_negative(joules)
    }

    /// The spend of a step no reader measured.
    pub fn absent() -> Self {
        Self {
            joules: None,
            provenance: EnergySpendProvenance::Absent,
        }
    }

    /// How this spend was obtained.
    pub fn provenance(self) -> EnergySpendProvenance {
        self.provenance
    }

    fn from_finite_non_negative(joules: f64) -> Result<Self, CombinatorRefuse> {
        let nn = finite_non_negative(joules)?;
        Ok(Self {
            joules: Some(nn.into_inner()),
            provenance: EnergySpendProvenance::Measured,
        })
    }

    fn from_bounded_finite_non_negative(joules: f64) -> Result<Self, CombinatorRefuse> {
        let nn = finite_non_negative(joules)?;
        Ok(Self {
            joules: Some(nn.into_inner()),
            provenance: EnergySpendProvenance::BoundedAbove,
        })
    }

    /// Joules recorded on the UCRS Landauer ledger for this spend;
    /// [`CombinatorRefuse::Unmeasured`] when the spend is absent.
    pub fn ucrs_ledger_joules(self) -> Result<NotNan<f64>, CombinatorRefuse> {
        finite_non_negative(self.joules.ok_or(CombinatorRefuse::Unmeasured)?)
    }

    /// Monoid operation. Parallel composition adds spends; the grade is the meet, so one
    /// absent part makes the sum absent.
    pub fn plus(self, other: Self) -> Result<Self, CombinatorRefuse> {
        let provenance = self.provenance.min(other.provenance);
        let joules = match (self.joules, other.joules) {
            (Some(a), Some(b)) => Some(finite_non_negative(a + b)?.into_inner()),
            _ => None,
        };
        Ok(Self { joules, provenance })
    }

    /// Joules debited from the budget for this step: the spend when present, the certified
    /// Landauer floor when absent, so every step still debits at least the floor (law L-E).
    fn debit_joules(self, floor: Self) -> Result<f64, CombinatorRefuse> {
        self.joules
            .or(floor.joules)
            .ok_or(CombinatorRefuse::Unmeasured)
    }

    fn is_below(self, floor: Self) -> bool {
        match (self.joules, floor.joules) {
            (Some(j), Some(f)) => j < f,
            _ => false,
        }
    }
}

/// Residual tolerance derived from the problem (conditioning × data uncertainty).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProblemTolerance {
    residual: NotNan<f64>,
}

impl ProblemTolerance {
    /// `tolerance = conditioning × data_uncertainty`. Neither factor may be non-positive.
    pub fn from_problem(
        conditioning: f64,
        data_uncertainty: f64,
    ) -> Result<Self, CombinatorRefuse> {
        let c = finite_positive(conditioning, CombinatorRefuse::NonPositiveTolerance)?;
        let u = finite_positive(data_uncertainty, CombinatorRefuse::NonPositiveTolerance)?;
        let residual = finite_positive(
            c.into_inner() * u.into_inner(),
            CombinatorRefuse::NonPositiveTolerance,
        )?;
        Ok(Self { residual })
    }

    /// Derived residual target.
    pub fn residual(self) -> NotNan<f64> {
        self.residual
    }
}

/// A-posteriori residual versus the problem-derived tolerance, as `unfold` measured it.
///
/// The fields are private and the only constructor is crate-private, so a certificate
/// exists only where `unfold` compared a residual it computed; a caller reads it and
/// cannot forge or alter one (law L-J of the adaptive unfold blueprint).
///
/// ```compile_fail,E0624
/// use umst_math::solve_combinator::{ProblemTolerance, ResidualCertificate};
/// use ordered_float::NotNan;
/// fn forge(residual: NotNan<f64>, tolerance: ProblemTolerance) -> ResidualCertificate {
///     ResidualCertificate::of(residual, tolerance)
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResidualCertificate {
    residual: NotNan<f64>,
    tolerance: ProblemTolerance,
    meets: bool,
}

impl ResidualCertificate {
    /// Compare a residual to the problem tolerance.
    pub(crate) fn of(residual: NotNan<f64>, tolerance: ProblemTolerance) -> Self {
        Self {
            residual,
            tolerance,
            meets: residual <= tolerance.residual,
        }
    }

    /// Measured residual (floats compute; exact/ball decide at N4).
    pub fn residual(self) -> NotNan<f64> {
        self.residual
    }

    /// Problem-derived target.
    pub fn tolerance(self) -> ProblemTolerance {
        self.tolerance
    }

    /// Whether `residual ≤ tolerance`.
    pub fn meets(self) -> bool {
        self.meets
    }
}

/// Evidence that the residual stopped decreasing on the last lattice rung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StallEvidence {
    /// Residual that failed to decrease.
    pub residual: NotNan<f64>,
    /// Residual before the stalled window.
    pub prior_residual: NotNan<f64>,
    /// Rung at which the lattice was exhausted.
    pub rung: StrategyRung,
    /// Problem-derived progress window that was exhausted.
    pub window: ProblemProgressWindow,
}

/// Consecutive non-improving steps allowed before stall/escalate (e.g. Krylov restart).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProblemProgressWindow {
    length: u32,
}

impl ProblemProgressWindow {
    /// Window from a Krylov restart length (or any problem-derived count ≥ 1).
    pub fn from_krylov_restart(restart_length: u32) -> Result<Self, CombinatorRefuse> {
        if restart_length == 0 {
            return Err(CombinatorRefuse::NonPositiveWindow);
        }
        Ok(Self {
            length: restart_length,
        })
    }

    /// Window length in steps.
    pub fn length(self) -> u32 {
        self.length
    }
}

/// Instantaneous package power from the UCRS / powermetrics reader.
pub trait PackagePowerReader {
    /// Package power in watts, or [`CombinatorRefuse::Unmeasured`].
    fn package_power_watts(&self) -> Result<NotNan<f64>, CombinatorRefuse>;
}

/// Measures the energy of one solver step. Never guesses.
pub trait StepEnergyMeter {
    /// Run `step` and return the value plus the measured spend.
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>;
}

/// Typed absence of a package-power reader.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnmeasuredMeter {}

impl StepEnergyMeter for UnmeasuredMeter {
    fn measure<F, T>(&self, _step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        Err(CombinatorRefuse::Unmeasured)
    }
}

/// Test / injected meter that posts a known joule spend (not a live guess).
#[derive(Clone, Copy, Debug)]
pub struct FixedJouleMeter {
    joules: f64,
}

impl FixedJouleMeter {
    /// Finite non-negative joules posted for every measured step.
    pub fn from_joules(joules: f64) -> Result<Self, CombinatorRefuse> {
        let _ = finite_non_negative(joules)?;
        Ok(Self { joules })
    }
}

impl StepEnergyMeter for FixedJouleMeter {
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let value = step()?;
        Ok((value, EnergySpent::from_finite_non_negative(self.joules)?))
    }
}

/// Live meter: elapsed seconds × package watts from [`PackagePowerReader`].
#[derive(Clone, Copy, Debug)]
pub struct MeasuredPackageMeter<R> {
    reader: R,
}

impl<R: PackagePowerReader> MeasuredPackageMeter<R> {
    /// Bind a reader. Absence is [`UnmeasuredMeter`], not this type.
    pub fn from_reader(reader: R) -> Self {
        Self { reader }
    }
}

/// Convert a non-zero wall-clock interval and power reading into joules.
///
/// When `elapsed.is_zero()`, the monotonic clock did not resolve the step; refusing with
/// [`CombinatorRefuse::Unmeasured`] avoids misreporting clock-quantum underflow as a Landauer
/// violation ([`CombinatorRefuse::MeasuredBelowFloor`]).
fn elapsed_joules(watts: f64, elapsed: std::time::Duration) -> Result<f64, CombinatorRefuse> {
    if elapsed.is_zero() {
        return Err(CombinatorRefuse::Unmeasured);
    }
    Ok(watts * elapsed.as_secs_f64())
}

impl<R: PackagePowerReader> StepEnergyMeter for MeasuredPackageMeter<R> {
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let watts = self.reader.package_power_watts()?;
        let t0 = std::time::Instant::now();
        let value = step()?;
        let joules = elapsed_joules(watts.into_inner(), t0.elapsed())?;
        Ok((value, EnergySpent::from_finite_non_negative(joules)?))
    }
}

/// Conservative meter: energy ≤ elapsed monotonic time × operator-supplied package ceiling.
///
/// Registry row [`solve_combinator_macos_package_power_ceiling_watts`] is unmeasured until
/// the operator passes watts from a `sudo powermetrics` sample. Without a ceiling use
/// [`UnmeasuredMeter`].
#[derive(Clone, Copy, Debug)]
pub struct BoundedPackageMeter {
    ceiling_watts: NotNan<f64>,
}

impl BoundedPackageMeter {
    /// Ceiling watts from an operator powermetrics sample (machine-specific; not invented here).
    pub fn from_operator_ceiling_watts(watts: f64) -> Result<Self, CombinatorRefuse> {
        let ceiling_watts = finite_positive(watts, CombinatorRefuse::NonFiniteQuantity)?;
        Ok(Self { ceiling_watts })
    }
}

impl StepEnergyMeter for BoundedPackageMeter {
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let t0 = std::time::Instant::now();
        let value = step()?;
        let joules = elapsed_joules(self.ceiling_watts.into_inner(), t0.elapsed())?;
        Ok((
            value,
            EnergySpent::from_bounded_finite_non_negative(joules)?,
        ))
    }
}

/// Progress recorded when the budget is exhausted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProgressCertificate {
    /// Best residual reached.
    pub residual: NotNan<f64>,
    /// Energy posted to the UCRS ledger.
    pub spent: EnergySpent,
}

/// Typed solve result. Never an unconverged value dressed as an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SolveOutcome<X> {
    /// Problem-derived tolerance met, with a residual certificate.
    Converged {
        /// Certified state.
        x: X,
        /// Residual certificate.
        certificate: ResidualCertificate,
    },
    /// Residual stopped decreasing under every available strategy.
    Stalled {
        /// Best state reached.
        best: X,
        /// Stall evidence.
        evidence: StallEvidence,
    },
    /// Operator/problem energy budget exhausted.
    BudgetSpent {
        /// Best state reached.
        best: X,
        /// Energy posted to the UCRS ledger.
        spent: EnergySpent,
        /// Progress at exhaustion.
        progress_certificate: ProgressCertificate,
    },
}

/// Finite strategy lattice for linear solves (monotone ascent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyRung {
    /// Point Jacobi.
    Jacobi,
    /// Block Jacobi.
    BlockJacobi,
    /// Algebraic multigrid.
    AlgebraicMultigrid,
    /// Geometric multigrid.
    GeometricMultigrid,
    /// Sparse direct (last rung).
    SparseDirect,
}

impl StrategyRung {
    /// Next rung, or `None` at the top of the lattice.
    pub fn escalate(self) -> Option<Self> {
        match self {
            Self::Jacobi => Some(Self::BlockJacobi),
            Self::BlockJacobi => Some(Self::AlgebraicMultigrid),
            Self::AlgebraicMultigrid => Some(Self::GeometricMultigrid),
            Self::GeometricMultigrid => Some(Self::SparseDirect),
            Self::SparseDirect => None,
        }
    }
}

/// Success fragment of `Thermo a = Budget → Either Refusal (a, Spent)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thermo<A> {
    /// Carried value.
    pub value: A,
    /// Energy spent to produce it.
    pub spent: EnergySpent,
}

impl<A> Thermo<A> {
    /// Monad unit.
    pub fn unit(value: A) -> Self {
        Self {
            value,
            spent: EnergySpent::zero(),
        }
    }

    /// Kleisli bind: sequential composition threads the spend monoid.
    pub fn bind<B, F>(self, f: F) -> Result<Thermo<B>, CombinatorRefuse>
    where
        F: FnOnce(A) -> Result<Thermo<B>, CombinatorRefuse>,
    {
        let next = f(self.value)?;
        Ok(Thermo {
            value: next.value,
            spent: self.spent.plus(next.spent)?,
        })
    }
}

/// Landauer floor for `bits_erased` at temperature `T`, enclosed from below: `k_B · T · ln2_lo · bits` with
/// `ln2_lo = 6931471803 / 10^10` the lower end of the rational enclosure of ln 2 (`umst_constants::
/// LOG_TWO_ENCLOSURE_LOWER`, Lean `UnfoldTermination.ln2Lower_lt_log_two`), rounded down. The product takes four
/// roundings to nearest (the constant and three multiplications), each within half an ulp, so the factor
/// `1 − 4ε` leaves the result at or below the exact `k_B · T · ln2_lo · bits` of the given `T` and `bits`, and
/// `ln2_lo < ln 2` leaves that below the Landauer floor itself: a spend below this value is below the real floor,
/// so [`CombinatorRefuse::MeasuredBelowFloor`] decides about the real floor.
pub fn landauer_step_joules(
    temperature_k: NotNan<f64>,
    bits_erased: NotNan<f64>,
) -> Result<EnergySpent, CombinatorRefuse> {
    let bits = bits_erased.into_inner();
    if bits <= 0.0 {
        return Err(CombinatorRefuse::NonPositiveBits);
    }
    let t = temperature_k.into_inner();
    if t <= 0.0 {
        return Err(CombinatorRefuse::NonPositiveTemperature);
    }
    let j = K_B * t * umst_constants::LOG_TWO_ENCLOSURE_LOWER * bits * (1.0 - 4.0 * f64::EPSILON);
    let _ = finite_positive(j, CombinatorRefuse::NonFiniteQuantity)?;
    EnergySpent::from_finite_non_negative(j)
}

/// Stop policy of [`unfold`]: the residual target, the energy budget, the progress window
/// and the bits erased per step that set the Landauer floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnfoldStop {
    tolerance: ProblemTolerance,
    budget: EnergyBudget,
    window: ProblemProgressWindow,
    bits_per_step: NotNan<f64>,
}

impl UnfoldStop {
    /// Bind the stop policy. `bits_per_step` must be finite and strictly positive.
    pub fn new(
        tolerance: ProblemTolerance,
        budget: EnergyBudget,
        window: ProblemProgressWindow,
        bits_per_step: f64,
    ) -> Result<Self, CombinatorRefuse> {
        let bits_per_step = finite_positive(bits_per_step, CombinatorRefuse::NonPositiveBits)?;
        Ok(Self {
            tolerance,
            budget,
            window,
            bits_per_step,
        })
    }

    /// Problem-derived residual target.
    pub fn tolerance(self) -> ProblemTolerance {
        self.tolerance
    }

    /// Energy available to the unfold.
    pub fn budget(self) -> EnergyBudget {
        self.budget
    }

    /// Consecutive non-improving steps allowed before escalation.
    pub fn window(self) -> ProblemProgressWindow {
        self.window
    }

    /// Bits erased per step (sets the Landauer floor).
    pub fn bits_per_step(self) -> NotNan<f64> {
        self.bits_per_step
    }

    /// Law L-E (Lean `UnfoldTermination.unfold_terminates_of_secondLaw`): an [`unfold`] under this stop debits at
    /// most `⌊B / ε⌋` steps, with `B` the budget and `ε` the enclosed Landauer floor of one step
    /// ([`landauer_step_joules`]), because every debited step spends at least `ε` and the debits sum to at most `B`.
    /// The quotient is raised by `2ε` relative before the floor, so the count is never below the exact `⌊B / ε⌋`.
    /// [`unfold`] takes the count as its fuel: a run whose debits pass it ends in `BudgetSpent`, so the bound the
    /// second law gives is the loop bound the code runs, and `tests/unfold_termination_pin.rs` checks a floor-priced
    /// run meets it exactly.
    pub fn max_steps(self) -> Result<u64, CombinatorRefuse> {
        let floor = landauer_step_joules(self.budget.temperature_k(), self.bits_per_step)?
            .ucrs_ledger_joules()?
            .into_inner();
        let q = self.budget.remaining_joules().into_inner() / floor * (1.0 + 2.0 * f64::EPSILON);
        if !q.is_finite() || q >= u64::MAX as f64 {
            return Err(CombinatorRefuse::NonFiniteQuantity);
        }
        Ok(q.floor() as u64)
    }
}

/// Coalgebraic unfold. Stops only for Converged, Stalled (lattice exhausted),
/// or BudgetSpent. No compiled iteration ceiling: every step debits at least the Landauer
/// floor (a measured spend below it is refused, an absent spend is debited at it), so at
/// most [`UnfoldStop::max_steps`] debits fit the budget (law L-E), and the loop runs on
/// that fuel; when the count exceeds `u64` the budget alone bounds the run.
pub fn unfold<S, ResidualOf, Step, Meter>(
    initial: S,
    residual_of: ResidualOf,
    mut step: Step,
    stop: UnfoldStop,
    meter: &Meter,
) -> Result<SolveOutcome<S>, CombinatorRefuse>
where
    S: Clone,
    ResidualOf: Fn(&S) -> Result<NotNan<f64>, CombinatorRefuse>,
    Step: FnMut(&S, StrategyRung) -> Result<S, CombinatorRefuse>,
    Meter: StepEnergyMeter,
{
    let UnfoldStop {
        tolerance,
        budget,
        window,
        bits_per_step: bits,
    } = stop;
    let mut state = initial;
    let mut residual = residual_of(&state)?;
    let mut best = state.clone();
    let mut best_residual = residual;
    let mut spent = EnergySpent::zero();
    let mut remaining = budget;
    let mut strategy = StrategyRung::Jacobi;
    let mut stale = 0_u32;
    let initial_cert = ResidualCertificate::of(residual, tolerance);
    if initial_cert.meets {
        return Ok(SolveOutcome::Converged {
            x: state,
            certificate: initial_cert,
        });
    }

    // L-E fuel: debits that fit the budget at the floor. `max_steps` refuses a count past
    // `u64` with NonFiniteQuantity; that run is bounded by its budget alone.
    let fuel = match stop.max_steps() {
        Ok(n) => Some(n),
        Err(CombinatorRefuse::NonFiniteQuantity) => None,
        Err(other) => return Err(other),
    };
    let mut debits: u64 = 0;
    loop {
        if fuel.is_some_and(|f| debits > f) {
            return Ok(SolveOutcome::BudgetSpent {
                best,
                spent,
                progress_certificate: ProgressCertificate {
                    residual: best_residual,
                    spent,
                },
            });
        }
        let floor = landauer_step_joules(remaining.temperature_k(), bits)?;

        let (next, cost) = meter.measure(|| step(&state, strategy))?;
        if cost.is_below(floor) {
            return Err(CombinatorRefuse::MeasuredBelowFloor);
        }
        match remaining.try_debit(cost.debit_joules(floor)?) {
            Ok(next_budget) => {
                remaining = next_budget;
                spent = spent.plus(cost)?;
                debits += 1;
            }
            Err(_) => {
                return Ok(SolveOutcome::BudgetSpent {
                    best,
                    spent,
                    progress_certificate: ProgressCertificate {
                        residual: best_residual,
                        spent,
                    },
                });
            }
        }

        state = next;
        residual = residual_of(&state)?;
        let cert = ResidualCertificate::of(residual, tolerance);
        if cert.meets {
            return Ok(SolveOutcome::Converged {
                x: state,
                certificate: cert,
            });
        }

        if residual < best_residual {
            best = state.clone();
            best_residual = residual;
            stale = 0;
            continue;
        }

        stale = stale.saturating_add(1);
        if stale < window.length() {
            continue;
        }
        stale = 0;
        match strategy.escalate() {
            Some(next_rung) => {
                strategy = next_rung;
            }
            None => {
                return Ok(SolveOutcome::Stalled {
                    best,
                    evidence: StallEvidence {
                        residual,
                        prior_residual: best_residual,
                        rung: strategy,
                        window,
                    },
                });
            }
        }
    }
}

/// Knuth's error-free two-sum: `a + b = sum + err` exactly for finite binary64 inputs
/// whose sum does not overflow.
pub(crate) fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let b_virtual = sum - a;
    let a_virtual = sum - b_virtual;
    (sum, (a - a_virtual) + (b - b_virtual))
}

fn finite_positive(
    x: f64,
    on_non_positive: CombinatorRefuse,
) -> Result<NotNan<f64>, CombinatorRefuse> {
    let nn = finite(x)?;
    if nn.into_inner() <= 0.0 {
        return Err(on_non_positive);
    }
    Ok(nn)
}

fn finite_non_negative(x: f64) -> Result<NotNan<f64>, CombinatorRefuse> {
    let nn = finite(x)?;
    if nn.into_inner() < 0.0 {
        return Err(CombinatorRefuse::NonPositiveBudget);
    }
    Ok(nn)
}

/// `NotNan` admits ±∞; a combinator quantity must be finite.
fn finite(x: f64) -> Result<NotNan<f64>, CombinatorRefuse> {
    if !x.is_finite() {
        return Err(CombinatorRefuse::NonFiniteQuantity);
    }
    NotNan::new(x).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
}

/// Witness that a deterministic coalgebraic unfold entered a cycle (`COALG-2-PERIOD-WITNESS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodWitness {
    /// Index of the first state on the cycle (pre-period stem length).
    pub offset: usize,
    /// Strictly positive cycle length (`state[offset + period] == state[offset]`).
    pub period: usize,
}

/// Detect whether a deterministic unfold `x_{k+1} = step(&x_k)` is periodic within `max_steps`.
///
/// Returns `Some(PeriodWitness { offset, period })` for the earliest repeated state, or `None`
/// if all `max_steps + 1` visited states are distinct.
#[must_use]
pub fn detect_period_witness<S, F>(initial: S, step: F, max_steps: usize) -> Option<PeriodWitness>
where
    S: Eq,
    F: Fn(&S) -> S,
{
    let mut visited = std::vec::Vec::with_capacity(max_steps.saturating_add(1));
    visited.push(initial);
    for _ in 0..max_steps {
        let next = step(&visited[visited.len() - 1]);
        if let Some(offset) = visited.iter().position(|s| *s == next) {
            let period = visited.len() - offset;
            return Some(PeriodWitness { offset, period });
        }
        visited.push(next);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nn(x: f64) -> NotNan<f64> {
        NotNan::new(x).expect("test finite")
    }

    fn abs_residual(x: &f64) -> Result<NotNan<f64>, CombinatorRefuse> {
        NotNan::new(x.abs()).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
    }

    fn paid_meter() -> FixedJouleMeter {
        FixedJouleMeter::from_joules(1e-18).expect("above floor")
    }

    fn one_step_window() -> ProblemProgressWindow {
        ProblemProgressWindow::from_krylov_restart(1).expect("window")
    }

    fn measured_joules(j: f64) -> EnergySpent {
        EnergySpent::from_finite_non_negative(j).expect("test joules")
    }

    #[test]
    fn energy_spent_is_commutative_monoid() {
        let a = measured_joules(1.5);
        let b = measured_joules(2.5);
        let c = measured_joules(3.5);
        let z = EnergySpent::zero();
        assert_eq!(a.plus(z).expect("a+0"), a);
        assert_eq!(z.plus(a).expect("0+a"), a);
        assert_eq!(a.plus(b).expect("a+b"), b.plus(a).expect("b+a"));
        let left = a.plus(b).expect("a+b").plus(c).expect("(a+b)+c");
        let right = a.plus(b.plus(c).expect("b+c")).expect("a+(b+c)");
        assert_eq!(left, right);
    }

    #[test]
    fn thermo_left_and_right_identity() {
        let m = Thermo::unit(7_i32);
        let right = m.clone().bind(|x| Ok(Thermo::unit(x))).expect("right id");
        assert_eq!(right, Thermo::unit(7));
        let left = Thermo::unit(7)
            .bind(|x| {
                Ok(Thermo {
                    value: x + 1,
                    spent: EnergySpent::zero(),
                })
            })
            .expect("left id");
        assert_eq!(left.value, 8);
        assert_eq!(left.spent, EnergySpent::zero());
    }

    #[test]
    fn thermo_bind_associative_and_adds_spend() {
        let spend = measured_joules;
        let f = |x: i32| {
            Ok(Thermo {
                value: x + 1,
                spent: spend(1.0),
            })
        };
        let g = |x: i32| {
            Ok(Thermo {
                value: x * 2,
                spent: spend(2.0),
            })
        };
        let m = Thermo {
            value: 3,
            spent: spend(4.0),
        };
        let left = m.clone().bind(f).expect("f").bind(g).expect("g");
        let right = m.bind(|x| f(x)?.bind(g)).expect("assoc");
        assert_eq!(left, right);
        assert_eq!(left.value, 8);
        assert_eq!(left.spent, spend(7.0));
    }

    #[test]
    fn landauer_step_strictly_decreases_budget() {
        let t = nn(crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K);
        let bits = nn(1.0);
        let cost = landauer_step_joules(t, bits).expect("cost");
        let budget = EnergyBudget::from_joules_at(1e-18, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("budget");
        let before = budget.remaining_joules();
        let after = budget
            .try_debit(cost.ucrs_ledger_joules().expect("cost").into_inner())
            .expect("debit");
        assert!(after.remaining_joules() < before);
        assert!(cost.ucrs_ledger_joules().expect("finite").into_inner() > 0.0);
    }

    #[test]
    fn unfold_converges_with_problem_derived_tolerance() {
        let tolerance = ProblemTolerance::from_problem(4.0, 1e-3).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let out = unfold(
            1.0_f64,
            abs_residual,
            |x, _rung| Ok(x * 0.5),
            UnfoldStop::new(tolerance, budget, one_step_window(), 1.0).expect("stop"),
            &paid_meter(),
        )
        .expect("unfold");
        match out {
            SolveOutcome::Converged { x, certificate } => {
                assert!(certificate.meets());
                assert!(x.abs() <= tolerance.residual().into_inner());
            }
            other => panic!("expected Converged, got {other:?}"),
        }
    }

    #[test]
    fn unfold_stalls_when_lattice_exhausted() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-6).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let out = unfold(
            1.0_f64,
            abs_residual,
            |x, _rung| Ok(*x),
            UnfoldStop::new(tolerance, budget, one_step_window(), 1.0).expect("stop"),
            &paid_meter(),
        )
        .expect("unfold");
        match out {
            SolveOutcome::Stalled { best, evidence } => {
                assert_eq!(best, 1.0);
                assert_eq!(evidence.rung, StrategyRung::SparseDirect);
                assert_eq!(evidence.residual, nn(1.0));
                assert_eq!(evidence.window.length(), 1);
            }
            other => panic!("expected Stalled, got {other:?}"),
        }
    }

    #[test]
    fn unfold_budget_spent_when_landauer_floor_exceeds_remaining() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-6).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-40, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("tiny B");
        let out = unfold(
            1.0_f64,
            abs_residual,
            |x, _rung| Ok(x * 0.5),
            UnfoldStop::new(tolerance, budget, one_step_window(), 1.0).expect("stop"),
            &paid_meter(),
        )
        .expect("unfold");
        match out {
            SolveOutcome::BudgetSpent {
                best,
                spent,
                progress_certificate,
            } => {
                assert_eq!(best, 1.0);
                assert_eq!(spent, EnergySpent::zero());
                assert_eq!(progress_certificate.residual, nn(1.0));
            }
            other => panic!("expected BudgetSpent, got {other:?}"),
        }
    }

    #[test]
    fn unfold_refuses_compiled_style_zero_bits() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-3).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let err =
            UnfoldStop::new(tolerance, budget, one_step_window(), 0.0).expect_err("zero bits");
        assert_eq!(err, CombinatorRefuse::NonPositiveBits);
    }

    #[test]
    fn infinite_quantities_refused_as_non_finite() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-3).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        assert_eq!(
            UnfoldStop::new(tolerance, budget, one_step_window(), f64::INFINITY),
            Err(CombinatorRefuse::NonFiniteQuantity)
        );
        assert_eq!(
            EnergyBudget::from_joules_at(f64::INFINITY, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K),
            Err(CombinatorRefuse::NonFiniteQuantity)
        );
        assert_eq!(
            ProblemTolerance::from_problem(f64::INFINITY, 1e-3),
            Err(CombinatorRefuse::NonFiniteQuantity)
        );
        assert!(FixedJouleMeter::from_joules(f64::INFINITY).is_err());
    }

    #[test]
    fn unfold_refuses_unmeasured_when_no_reader() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-3).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let err = unfold(
            1.0_f64,
            abs_residual,
            |x, _| Ok(x * 0.5),
            UnfoldStop::new(tolerance, budget, one_step_window(), 1.0).expect("stop"),
            &UnmeasuredMeter {},
        )
        .expect_err("unmeasured");
        assert_eq!(err, CombinatorRefuse::Unmeasured);
    }

    #[test]
    fn unfold_debits_measured_joules_not_landauer_times_bits() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-3).expect("tol");
        let meter = FixedJouleMeter::from_joules(3.0).expect("3 J");
        let floor = landauer_step_joules(nn(crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K), nn(1.0)).expect("floor");
        assert!(floor.ucrs_ledger_joules().expect("finite").into_inner() < 1e-15);
        // One debit per measured step (Landauer is a floor check only). Identity stall needs
        // 5 rungs × 3 J = 15 J; budget 10 J allows 3 full debits (9 J) then BudgetSpent on the 4th.
        let budget_tight = EnergyBudget::from_joules_at(10.0, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let out = unfold(
            1.0_f64,
            abs_residual,
            |x, _| Ok(*x),
            UnfoldStop::new(tolerance, budget_tight, one_step_window(), 1.0).expect("stop"),
            &meter,
        )
        .expect("unfold");
        match out {
            SolveOutcome::BudgetSpent { spent, .. } => {
                assert_eq!(
                    spent.ucrs_ledger_joules().expect("finite").into_inner(),
                    9.0
                );
                assert_eq!(spent.provenance(), EnergySpendProvenance::Measured);
            }
            other => panic!("expected BudgetSpent for 10 J / 3 J per step, got {other:?}"),
        }
        let posts = std::cell::Cell::new(0_u32);
        let counting = CountingMeter {
            inner: meter,
            posts: &posts,
        };
        let budget_stall = EnergyBudget::from_joules_at(16.0, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B stall");
        let out = unfold(
            1.0_f64,
            abs_residual,
            |x, _| Ok(*x),
            UnfoldStop::new(tolerance, budget_stall, one_step_window(), 1.0).expect("stop"),
            &counting,
        )
        .expect("count");
        match out {
            SolveOutcome::Stalled { .. } => {
                assert_eq!(posts.get(), 5);
                assert!(
                    3.0 * f64::from(posts.get())
                        > floor.ucrs_ledger_joules().expect("f").into_inner() * 1e10
                );
            }
            other => panic!("expected Stalled after 5×3 J with 16 J budget, got {other:?}"),
        }
    }

    #[test]
    fn unfold_refuses_measured_below_landauer_floor() {
        let tolerance = ProblemTolerance::from_problem(2.0, 1e-3).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let err = unfold(
            1.0_f64,
            abs_residual,
            |x, _| Ok(x * 0.5),
            UnfoldStop::new(tolerance, budget, one_step_window(), 1.0).expect("stop"),
            &FixedJouleMeter::from_joules(1e-40).expect("tiny"),
        )
        .expect_err("below floor");
        assert_eq!(err, CombinatorRefuse::MeasuredBelowFloor);
    }

    const NON_MONO_RESIDUALS: [f64; 4] = [1.0, 1.3, 0.8, 0.4];

    fn residual_at_index(idx: &usize) -> Result<NotNan<f64>, CombinatorRefuse> {
        let r = NON_MONO_RESIDUALS
            .get(*idx)
            .copied()
            .ok_or(CombinatorRefuse::NonFiniteQuantity)?;
        NotNan::new(r).map_err(|_| CombinatorRefuse::NonFiniteQuantity)
    }

    fn advance_index(idx: &usize, _rung: StrategyRung) -> Result<usize, CombinatorRefuse> {
        if *idx + 1 >= NON_MONO_RESIDUALS.len() {
            Ok(*idx)
        } else {
            Ok(idx.saturating_add(1))
        }
    }

    #[test]
    fn unfold_non_monotone_sequence_converges_with_window_two() {
        // Pre: residuals [1.0, 1.3, 0.8, 0.4]; tolerance 0.5 so 0.4 converges; window 2 tolerates one bump.
        let tolerance = ProblemTolerance::from_problem(1.0, 0.5).expect("tol");
        assert!(tolerance.residual().into_inner() >= 0.4);
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let window = ProblemProgressWindow::from_krylov_restart(2).expect("restart 2");
        let out = unfold(
            0_usize,
            residual_at_index,
            advance_index,
            UnfoldStop::new(tolerance, budget, window, 1.0).expect("stop"),
            &paid_meter(),
        )
        .expect("unfold");
        match out {
            SolveOutcome::Converged { x, certificate } => {
                assert_eq!(x, 3);
                assert!(certificate.meets());
                assert_eq!(certificate.residual(), nn(0.4));
            }
            other => panic!("expected Converged, got {other:?}"),
        }
    }

    #[test]
    fn unfold_non_monotone_sequence_escalates_with_window_one() {
        // Pre: same sequence; window 1 escalates on the 1.3 bump (state still advances to index 1).
        let tolerance = ProblemTolerance::from_problem(1.0, 0.5).expect("tol");
        let budget = EnergyBudget::from_joules_at(1e-12, crate::constants::registry::REFERENCE_TEMPERATURE_293_15_K).expect("B");
        let window = one_step_window();
        let strategies = std::cell::Cell::new(StrategyRung::Jacobi);
        let out = unfold(
            0_usize,
            residual_at_index,
            |idx, rung| {
                strategies.set(rung);
                advance_index(idx, rung)
            },
            UnfoldStop::new(tolerance, budget, window, 1.0).expect("stop"),
            &paid_meter(),
        )
        .expect("unfold");
        match out {
            SolveOutcome::Converged { x, .. } => {
                assert_eq!(x, 3);
                assert_ne!(strategies.get(), StrategyRung::Jacobi);
            }
            other => panic!("expected Converged after escalation past bump, got {other:?}"),
        }
    }

    #[test]
    fn bounded_package_meter_labels_spend_bounded_above() {
        let meter = BoundedPackageMeter::from_operator_ceiling_watts(42.0).expect("ceiling");
        let (_v, spent) = meter
            .measure(|| {
                std::thread::sleep(std::time::Duration::from_micros(10));
                Ok(1_i32)
            })
            .expect("bounded measure");
        assert_eq!(spent.provenance(), EnergySpendProvenance::BoundedAbove);
    }

    #[test]
    fn sub_tick_elapsed_returns_unmeasured_not_below_floor() {
        assert_eq!(
            elapsed_joules(42.0, std::time::Duration::ZERO),
            Err(CombinatorRefuse::Unmeasured)
        );
    }

    struct CountingMeter<'a> {
        inner: FixedJouleMeter,
        posts: &'a std::cell::Cell<u32>,
    }

    impl StepEnergyMeter for CountingMeter<'_> {
        fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
        where
            F: FnOnce() -> Result<T, CombinatorRefuse>,
        {
            self.posts.set(self.posts.get().saturating_add(1));
            self.inner.measure(step)
        }
    }
}
