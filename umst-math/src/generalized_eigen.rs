// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Certified lowest eigenpairs of a symmetric pencil `K x = λ M x` (`K` positive semidefinite, `M` positive
//! definite, both on one [`SymmetricProfile`]).
//!
//! **Method.** Shift-invert Lanczos in the `M` inner product on `A = (K − σM)⁻¹ M`, with `σ` below the wanted
//! spectrum, full re-orthogonalisation, and exact deflation of known eigenvectors (the rigid-body modes of a free
//! body). Each step is one step of the budgeted [`unfold`]: the state is the Krylov basis held in shared immutable
//! vectors, the residual is the largest relative Ritz residual estimate of the wanted pairs, and the stop is the
//! problem tolerance, a stall over a problem-derived window, or the energy budget.
//!
//! **Certificates, per pair.** With `x` normalised in `M`, Rayleigh quotient `ρ`, and `δ = ‖K x − ρ M x‖_{M⁻¹}`:
//!
//! - *Weinstein*: some eigenvalue of the pencil lies in `[ρ − δ, ρ + δ]`;
//! - *Kahan (clusters)*: overlapping Weinstein intervals may share one eigenvalue, so overlapping pairs are merged
//!   into a cluster, replaced by the Rayleigh–Ritz pairs of their span, and bounded together: `k` eigenvalues lie
//!   within `‖K X − M X H‖_F` of the `k` Ritz values (Parlett 1998, ch. 11);
//! - *Kato–Temple*: if `(a, b)` holds exactly one eigenvalue `λ*` and `a < ρ < b`, then
//!   `ρ − δ²/(b − ρ) ≤ λ* ≤ ρ + δ²/(ρ − a)`, issued only for isolated pairs under a certified count, with `σ` as
//!   the lower gap end of the first.
//!
//! Every interval is widened by `η`, an allowance for the rounding of the computed `ρ` (Higham 2002, §3.1). It is
//! an allowance and not a floating-point proof: the rounding of the residual vector is not bounded separately.
//!
//! **Completeness.** By Sylvester's law of inertia the number of negative pivots of `K − τM` is the number of
//! eigenvalues below `τ` ([`crate::profile_ldlt::LdltFactor::inertia`]), for the factored matrix up to the
//! perturbation of an unpivoted `L D Lᵀ`. With the clusters disjoint, `τ` above the last interval and below the
//! next Ritz value, a count equal to the number of pairs proves no eigenvalue was missed.
//!
//! References: Parlett, *The Symmetric Eigenvalue Problem* (SIAM 1998), §3 (Weinstein), §10 (Kato–Temple), §13
//! (Lanczos); Ericsson & Ruhe, *Math. Comp.* 35 (1980) 1251–1268 (spectral transformation Lanczos); Bathe,
//! *Finite Element Procedures* (2014) §11.4.3 (Sturm sequence check).

use std::rc::Rc;

use ordered_float::NotNan;

use crate::profile_ldlt::{
    ldlt, spd_factor, usize_to_f64, ProfileRefuse, SpdFactor, SymmetricProfile,
};
use crate::solve_combinator::{
    unfold, CombinatorRefuse, EnergyBudget, ProblemProgressWindow, ProblemTolerance, SolveOutcome,
    StepEnergyMeter, UnfoldStop,
};

/// Why the eigensolver refused to start or to finish its certificates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EigenRefuse {
    /// A profile operation refused.
    Profile(ProfileRefuse),
    /// The budgeted unfold refused.
    Combinator(CombinatorRefuse),
    /// `M` is not positive definite (first non-positive pivot).
    MassNotPositiveDefinite {
        /// Row of the pivot.
        row: usize,
    },
    /// `K − σM` has negative pivots: eigenvalues lie below the shift, so `σ` is not below the wanted spectrum.
    ShiftNotBelowSpectrum {
        /// Eigenvalues below `σ`.
        below: usize,
    },
    /// No pair was requested, or more were requested than the deflated space holds.
    WantedOutOfRange,
    /// A deflation vector has the wrong length, is zero, or depends on the others.
    DeflationInvalid,
    /// The tridiagonal Ritz problem did not converge within one bit of precision per sweep.
    TridiagonalNoConvergence,
    /// A computed `wᵀMw` is negative beyond the rounding bound of its own evaluation (see [`mass_norm`]): `M` is
    /// not positive on that vector, so no `M`-norm exists.
    MassIndefinite,
    /// Twice the number of wanted pairs, the progress window of the unfold, does not fit its `u32` length.
    ProgressWindowOverflow {
        /// The number of pairs wanted.
        wanted: usize,
    },
    /// A member of a cluster of overlapping pairs has no component outside the members before it (its `M`-norm
    /// after orthogonalisation is zero within rounding), so the cluster does not span as many directions as it
    /// has members and Kahan's bound has no basis.
    ClusterMemberVanished {
        /// Position of the member in its cluster, lowest Rayleigh quotient first.
        member: usize,
    },
    /// Every start candidate (see [`lowest_eigenpairs`]) vanished after projection out of the deflated space. The
    /// deflation itself was admitted; this is a refusal of the start, not of the deflation.
    StartVectorVanished,
    /// The rounding bound `γ_k = k u / (1 − k u)` does not exist for this many rounded operations (`k u ≥ 1`).
    RoundingBoundVacuous {
        /// The number of rounded operations `k`.
        terms: usize,
    },
}

impl From<ProfileRefuse> for EigenRefuse {
    fn from(e: ProfileRefuse) -> Self {
        Self::Profile(e)
    }
}

impl From<CombinatorRefuse> for EigenRefuse {
    fn from(e: CombinatorRefuse) -> Self {
        Self::Combinator(e)
    }
}

/// A known eigenvector removed from the iteration (for example a rigid-body mode of a free body). Its eigenvalue
/// is not taken on trust: the solution re-certifies it against the pencil.
#[derive(Clone, Debug, PartialEq)]
pub struct Deflation {
    /// The eigenvector (any normalisation).
    pub vector: Vec<f64>,
}

/// What to compute.
#[derive(Clone, Debug, PartialEq)]
pub struct EigenRequest {
    /// Number of lowest eigenpairs wanted after deflation.
    pub wanted: usize,
    /// Spectral shift `σ`, strictly below every wanted eigenvalue (negative for a free body).
    pub shift: f64,
    /// Known eigenpairs projected out of the iteration.
    pub deflation: Vec<Deflation>,
    /// Stopping rule: the relative Ritz residual of the shift-invert operator, from the problem. It does not fix
    /// the width of the pencil intervals, which each pair reports from its own residual.
    pub tolerance: ProblemTolerance,
}

/// Which bound produced a pair's interval.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EigenBound {
    /// `[ρ − δ, ρ + δ]`.
    Weinstein,
    /// Kato–Temple under a certified count, intersected with Weinstein.
    KatoTemple,
    /// A cluster of overlapping intervals bounded together by Kahan's theorem: the interval holds as many
    /// eigenvalues as the cluster has members.
    Cluster,
}

/// An eigenpair with a certified interval for its eigenvalue.
#[derive(Clone, Debug, PartialEq)]
pub struct CertifiedEigenpair {
    /// Rayleigh quotient `ρ = xᵀKx / xᵀMx`.
    pub lambda: f64,
    /// Lower bound of the eigenvalue: certified up to the floating-point allowance in `rounding`.
    pub lower: f64,
    /// Upper bound of the eigenvalue: certified up to the floating-point allowance in `rounding`.
    pub upper: f64,
    /// The bound used.
    pub bound: EigenBound,
    /// `δ = ‖K x − ρ M x‖_{M⁻¹}` for the `M`-normalised vector.
    pub residual: f64,
    /// Floating-point allowance `η` on the computed `ρ` (an allowance for the rounding of `ρ`, not a proof that
    /// covers the rounding of the residual; see the module documentation).
    pub rounding: f64,
    /// The eigenvector, normalised so `xᵀ M x = 1`.
    pub vector: Rc<[f64]>,
}

/// The `M`-norm of a vector, with its zero typed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MassNorm {
    /// `sqrt(wᵀMw)` for a computed `wᵀMw > 0`.
    Positive(f64),
    /// The computed `wᵀMw` lies in `[−b, 0]`, with `b` the rounding bound of [`mass_norm`]: the vector is zero in
    /// the `M`-norm to within the rounding of the evaluation.
    ZeroWithinRounding,
}

/// Upper end of the gap a Sturm shift is taken from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SturmUpper {
    /// The next Ritz value above the wanted pairs.
    NextRitz(f64),
    /// The Krylov space held no Ritz value above the wanted pairs (every Ritz value was taken, or the iteration
    /// broke down on an invariant subspace). The value is a probe above the last interval by that interval's
    /// width, or by `|upper|·√ε` when the width is smaller. A count at a probe is still a Sturm count; a `Missed`
    /// under a probe says an eigenvalue lies below the probe, not below a Ritz value.
    Probe(f64),
}

/// Which trial shift produced the count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SturmTrial {
    /// The midpoint of the gap.
    Midpoint,
    /// The lower third of the gap, after the midpoint factorisation refused with a near-zero pivot.
    LowerThird {
        /// The refusal at the midpoint.
        midpoint: ProfileRefuse,
    },
}

/// How a Sturm count was obtained.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SturmEvidence {
    /// The upper end of the gap.
    pub upper: SturmUpper,
    /// The trial shift that counted.
    pub trial: SturmTrial,
}

/// Why no Sturm count was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UncheckedReason {
    /// No pair was computed.
    NoPairs,
    /// Two intervals overlap outside one cluster, so an interval does not hold a known number of eigenvalues.
    IntervalsOverlap,
    /// The upper end does not lie above the last interval.
    NoGap {
        /// The upper end.
        upper: SturmUpper,
    },
    /// The factorisation of `K − τM` refused. `third` is absent when the midpoint refusal was not a near-zero
    /// pivot, for which moving the shift is no remedy.
    ShiftRefused {
        /// The refusal at the midpoint of the gap.
        midpoint: ProfileRefuse,
        /// The refusal at the lower third of the gap.
        third: Option<ProfileRefuse>,
    },
}

/// Whether the computed pairs are provably the lowest ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Completeness {
    /// `K − τM` has exactly `below` negative pivots, equal to the deflated plus the computed pairs.
    Certified {
        /// The Sturm shift.
        tau: f64,
        /// Eigenvalues below `τ`.
        below: usize,
        /// The gap and the trial shift behind the count.
        evidence: SturmEvidence,
    },
    /// The count disagrees: an eigenvalue below `τ` was not found.
    Missed {
        /// The Sturm shift.
        tau: f64,
        /// Eigenvalues below `τ`.
        below: usize,
        /// Deflated plus computed pairs.
        found: usize,
        /// The gap and the trial shift behind the count.
        evidence: SturmEvidence,
    },
    /// No count was made, for the reason carried.
    Unchecked {
        /// Why.
        reason: UncheckedReason,
    },
}

/// The result: deflated pairs with their residual certificates, the computed pairs in ascending order, and the
/// completeness certificate.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneralizedEigenSolution {
    /// The deflated pairs, re-certified against the pencil.
    pub deflated: Vec<CertifiedEigenpair>,
    /// The computed pairs, lowest first.
    pub pairs: Vec<CertifiedEigenpair>,
    /// Sturm count certificate.
    pub completeness: Completeness,
    /// Wanted pairs not delivered (an invariant subspace or the budget ended the iteration first).
    pub shortfall: usize,
}

/// The pencil `(K, M)`.
#[derive(Clone, Copy, Debug)]
pub struct Pencil<'a> {
    /// Stiffness, symmetric positive semidefinite.
    pub k: &'a SymmetricProfile,
    /// Mass, symmetric positive definite.
    pub m: &'a SymmetricProfile,
}

/// Vectors held in shared immutable storage, so cloning a basis copies pointers.
type Basis = Vec<Rc<[f64]>>;

/// Krylov state: an `M`-orthonormal basis, its `M` images, and the Lanczos tridiagonal.
#[derive(Clone, Debug)]
struct Krylov {
    q: Vec<Rc<[f64]>>,
    mq: Vec<Rc<[f64]>>,
    alpha: Vec<f64>,
    beta: Vec<f64>,
    exhausted: bool,
    /// The residual of this state ([`Context::residual`]), computed when the state is built so that a refusal of
    /// the Ritz problem is carried in `refusal` with its own type.
    ritz_residual: NotNan<f64>,
    /// A refusal met inside a step. The unfold's step speaks [`CombinatorRefuse`], which cannot carry it, so the
    /// state does: the iteration ends and [`finalise`] returns the refusal before it builds any pair.
    refusal: Option<EigenRefuse>,
}

/// Fixed context of one solve.
struct Context<'a> {
    shifted: crate::profile_ldlt::LdltFactor,
    z: Vec<Rc<[f64]>>,
    mz: Vec<Rc<[f64]>>,
    m: &'a SymmetricProfile,
    wanted: usize,
    capacity: usize,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn axpy(y: &[f64], a: f64, x: &[f64]) -> Vec<f64> {
    y.iter().zip(x).map(|(yi, xi)| yi + a * xi).collect()
}

fn scale(x: &[f64], a: f64) -> Vec<f64> {
    x.iter().map(|v| v * a).collect()
}

/// The rounding-error constant `γ_k = k u / (1 − k u)` of `k` rounded operations, the one place it is computed.
///
/// - **Definition**: `u = ε/2 = 2⁻⁵³`, the unit roundoff of IEEE 754 binary64 in round-to-nearest
///   (`f64::EPSILON` is the spacing `2⁻⁵²` at 1).
/// - **Cited**: N. J. Higham, *Accuracy and Stability of Numerical Algorithms*, 2nd ed., 2002, §3.1: a product of
///   `k` factors `(1 + δᵢ)^{±1}` with `|δᵢ| ≤ u` and `k u < 1` equals `1 + θ` with `|θ| ≤ γ_k`.
/// - **Absent** (follow-up cell: none filed): the lemma number within §3.1, the publisher and the DOI of that
///   edition. No file of this repository states them, so they are not written here. No worklist cell supplies
///   them yet (searched at rework 2 of PB-B8-SDF-EIGEN-CORE-CONNECTIONS-REWORK, which does not supply them
///   either); the cell that reads the book is to be filed and named here.
///
/// # Errors
/// [`EigenRefuse::RoundingBoundVacuous`] when `k u ≥ 1`, where the bound does not exist.
pub fn rounding_gamma(terms: usize) -> Result<f64, EigenRefuse> {
    let ku = usize_to_f64(terms) * (f64::EPSILON / usize_to_f64(2));
    if ku < 1.0 {
        Ok(ku / (1.0 - ku))
    } else {
        Err(EigenRefuse::RoundingBoundVacuous { terms })
    }
}

/// `‖w‖_M = sqrt(wᵀMw)` with a typed zero and a typed refusal.
///
/// The computed `q = fl(wᵀ fl(Mw))` differs from the exact value by at most `b = γ_k |w|ᵀ|M||w|`, with
/// `k = n + w_max` (dot length plus the widest row of `M`) and `γ_k` from [`rounding_gamma`]. So `q > 0` gives a
/// norm, `−b ≤ q ≤ 0` is zero to within that bound, and `q < −b` proves the exact `wᵀMw` negative.
///
/// # Errors
/// [`EigenRefuse::MassIndefinite`] for `q < −b`; [`EigenRefuse::Profile`] for a wrong length or a non-finite
/// input, product or `q`; [`EigenRefuse::RoundingBoundVacuous`] from [`rounding_gamma`].
pub fn mass_norm(m: &SymmetricProfile, w: &[f64]) -> Result<MassNorm, EigenRefuse> {
    let mw = m.mul(w)?;
    mass_norm_of(m, w, &mw)
}

/// [`mass_norm`] given the product `mw = M w`.
fn mass_norm_of(m: &SymmetricProfile, w: &[f64], mw: &[f64]) -> Result<MassNorm, EigenRefuse> {
    let q = dot(w, mw);
    if !q.is_finite() {
        return Err(ProfileRefuse::NonFinite.into());
    }
    if q > 0.0 {
        return Ok(MassNorm::Positive(q.sqrt()));
    }
    let bound = rounding_gamma(w.len() + m.max_row_width())? * m.abs_quadratic(w)?;
    if q >= -bound {
        Ok(MassNorm::ZeroWithinRounding)
    } else {
        Err(EigenRefuse::MassIndefinite)
    }
}

/// `w` minus its `M`-projection on each basis vector, given the basis and its `M` images.
fn orthogonalise(w: Vec<f64>, basis: &[Rc<[f64]>], mbasis: &[Rc<[f64]>]) -> Vec<f64> {
    basis.iter().zip(mbasis).fold(w, |w, (q, mq)| {
        let c = dot(&w, mq);
        axpy(&w, -c, q)
    })
}

impl Context<'_> {
    /// `M`-orthogonalise against the deflated space and the basis, twice (Kahan–Parlett "twice is enough").
    fn reorthogonalise(&self, w: Vec<f64>, k: &Krylov) -> Vec<f64> {
        let once = orthogonalise(orthogonalise(w, &self.z, &self.mz), &k.q, &k.mq);
        orthogonalise(orthogonalise(once, &self.z, &self.mz), &k.q, &k.mq)
    }

    fn step(&self, k: &Krylov) -> Result<Krylov, CombinatorRefuse> {
        if k.exhausted {
            return Ok(k.clone());
        }
        // A refused state ends the unfold (residual zero, exhausted); `finalise` returns the refusal, no pair.
        let refused = |e: EigenRefuse| Krylov {
            exhausted: true,
            ritz_residual: NotNan::default(),
            refusal: Some(e),
            ..k.clone()
        };
        let j = k.alpha.len();
        let qj = &k.q[j];
        let mqj = &k.mq[j];
        let w = match self.shifted.solve(mqj) {
            Ok(w) => w,
            Err(e) => return Ok(refused(e.into())),
        };
        let alpha = dot(&w, mqj);
        let w = axpy(&w, -alpha, qj);
        let w = match j {
            0 => w,
            _ => axpy(&w, -k.beta[j - 1], &k.q[j - 1]),
        };
        let w = self.reorthogonalise(w, k);
        let mw = match self.m.mul(&w) {
            Ok(mw) => mw,
            Err(e) => return Ok(refused(e.into())),
        };
        let norm = match mass_norm_of(self.m, &w, &mw) {
            Ok(norm) => norm,
            Err(e) => return Ok(refused(e)),
        };
        let scale_of_t = k
            .alpha
            .iter()
            .chain(std::iter::once(&alpha))
            .fold(0.0_f64, |s, a| s.max(a.abs()));
        let floor = f64::EPSILON * usize_to_f64(w.len()) * scale_of_t;
        // Breakdown (an invariant subspace) is a norm of zero within rounding, or one inside the floor of T.
        let beta = match norm {
            MassNorm::Positive(beta) if beta > floor => Some(beta),
            MassNorm::Positive(_) | MassNorm::ZeroWithinRounding => None,
        };
        let mut next = k.clone();
        next.alpha.push(alpha);
        let Some(beta) = beta.filter(|_| next.alpha.len() < self.capacity) else {
            next.exhausted = true;
            return Ok(self.measured(next, k));
        };
        next.beta.push(beta);
        next.q.push(Rc::from(scale(&w, beta.recip())));
        next.mq.push(Rc::from(scale(&mw, beta.recip())));
        Ok(self.measured(next, k))
    }

    /// `next` with its residual, or `before` carrying the refusal of the Ritz problem.
    fn measured(&self, next: Krylov, before: &Krylov) -> Krylov {
        match self.residual(&next) {
            Ok(ritz_residual) => Krylov {
                ritz_residual,
                ..next
            },
            Err(e) => Krylov {
                exhausted: true,
                ritz_residual: NotNan::default(),
                refusal: Some(e),
                ..before.clone()
            },
        }
    }

    /// Largest relative Ritz residual estimate `|β s_last| / |θ|` over the wanted pairs; zero on an invariant
    /// subspace; the largest finite `f64` until enough Ritz values exist. A refusal of the tridiagonal Ritz
    /// problem is returned as itself.
    fn residual(&self, k: &Krylov) -> Result<NotNan<f64>, EigenRefuse> {
        let m = k.alpha.len();
        if m < self.wanted {
            return Ok(if k.exhausted {
                NotNan::default()
            } else {
                not_nan(f64::MAX)?
            });
        }
        let (theta, s) = tridiagonal_eigen(&k.alpha, &k.beta[..m - 1])?;
        let tail = if k.exhausted || k.beta.len() < m {
            0.0
        } else {
            k.beta[m - 1]
        };
        // A Ritz value of exactly zero has no relative residual; the smallest positive `f64` as its divisor turns
        // a non-zero numerator into an estimate too large to meet any tolerance (never a pass), and leaves a
        // zero numerator (an invariant subspace) at zero.
        let worst = worst_estimate((0..self.wanted).map(|r| {
            let i = m - 1 - r;
            (tail * s[m - 1][i]).abs() / theta[i].abs().max(f64::MIN_POSITIVE)
        }));
        not_nan(worst)
    }
}

/// The largest of the estimates, zero for none, and NaN as soon as one of them is NaN: `f64::max` returns its
/// other operand for a NaN, which would report the residual of the remaining pairs and hide the one that has no
/// value. The caller refuses the NaN ([`not_nan`]).
fn worst_estimate(estimates: impl Iterator<Item = f64>) -> f64 {
    estimates.fold(0.0_f64, |worst, est| {
        if worst.is_nan() || est.is_nan() {
            f64::NAN
        } else {
            worst.max(est)
        }
    })
}

/// A residual that is a number; NaN is the non-finite refusal of the profile layer.
fn not_nan(x: f64) -> Result<NotNan<f64>, EigenRefuse> {
    NotNan::new(x).map_err(|_| EigenRefuse::Profile(ProfileRefuse::NonFinite))
}

/// The progress window of the unfold, twice the number wanted, as the `u32` the window type holds.
///
/// # Errors
/// [`EigenRefuse::ProgressWindowOverflow`] when twice `wanted` does not fit a `u32` (or overflows `usize`).
pub fn progress_window_len(wanted: usize) -> Result<u32, EigenRefuse> {
    wanted
        .checked_mul(2)
        .and_then(|len| u32::try_from(len).ok())
        .ok_or(EigenRefuse::ProgressWindowOverflow { wanted })
}

/// Lowest `request.wanted` eigenpairs of `(K, M)` with certificates, as a budgeted unfold.
///
/// The start is the first of these candidates that keeps a positive `M`-norm after projection out of the deflated
/// space: the low-discrepancy vector `r = frac(i·φ)` pushed through `A` once; `r` itself; then each unit vector
/// in index order. The later candidates are a deterministic re-seed for a first candidate that lands exactly in
/// the deflated span; when every candidate vanishes the refusal is [`EigenRefuse::StartVectorVanished`].
///
/// The progress window is twice the number wanted: Lanczos with a spectral transformation typically converges
/// the `p` extreme pairs within about `2p` steps (Parlett 1998 §13.4), so a longer flat stretch is a stall.
///
/// # Errors
/// [`EigenRefuse`] when `M` is not positive definite, `σ` is not below the spectrum, the request or deflation is
/// malformed, a factorisation refuses, no start candidate survives the deflation, a step refuses, or the unfold
/// refuses.
pub fn lowest_eigenpairs<Meter: StepEnergyMeter>(
    pencil: Pencil<'_>,
    request: &EigenRequest,
    budget: EnergyBudget,
    meter: &Meter,
) -> Result<SolveOutcome<GeneralizedEigenSolution>, EigenRefuse> {
    let n = pencil.k.n();
    if pencil.m.n() != n {
        return Err(ProfileRefuse::DimMismatch.into());
    }
    let mfac = spd_factor(pencil.m).map_err(|e| match e {
        ProfileRefuse::NotPositiveDefinite { row } | ProfileRefuse::NearZeroPivot { row } => {
            EigenRefuse::MassNotPositiveDefinite { row }
        }
        other => EigenRefuse::Profile(other),
    })?;
    let shifted = ldlt(&pencil.k.combine(1.0, pencil.m, -request.shift)?)?;
    let below = shifted.inertia().negative;
    if below > 0 {
        return Err(EigenRefuse::ShiftNotBelowSpectrum { below });
    }
    let (z, mz) = deflation_basis(pencil.m, &request.deflation, n)?;
    let capacity = n - z.len();
    if request.wanted == 0 || request.wanted > capacity {
        return Err(EigenRefuse::WantedOutOfRange);
    }
    let ctx = Context {
        shifted,
        z,
        mz,
        m: pencil.m,
        wanted: request.wanted,
        capacity,
    };
    let start = start_vector(&ctx, n)?;
    let window = ProblemProgressWindow::from_krylov_restart(progress_window_len(request.wanted)?)?;
    // One Lanczos step erases the bits of one new basis vector.
    let bits = usize_to_f64(n) * f64::from(f64::MANTISSA_DIGITS);
    let outcome = unfold(
        start,
        |k| Ok(k.ritz_residual),
        |k, _rung| ctx.step(k),
        UnfoldStop::new(request.tolerance, budget, window, bits)?,
        meter,
    )?;
    let finish = |k: Krylov| finalise(&ctx, pencil, &mfac, request, &k);
    Ok(match outcome {
        SolveOutcome::Converged { x, certificate } => SolveOutcome::Converged {
            x: finish(x)?,
            certificate,
        },
        SolveOutcome::Stalled { best, evidence } => SolveOutcome::Stalled {
            best: finish(best)?,
            evidence,
        },
        SolveOutcome::BudgetSpent {
            best,
            spent,
            progress_certificate,
        } => SolveOutcome::BudgetSpent {
            best: finish(best)?,
            spent,
            progress_certificate,
        },
    })
}

/// `M`-orthonormalise the deflation vectors (twice) and return them with their `M` images.
fn deflation_basis(
    m: &SymmetricProfile,
    deflation: &[Deflation],
    n: usize,
) -> Result<(Basis, Basis), EigenRefuse> {
    deflation.iter().try_fold(
        (Vec::new(), Vec::new()),
        |(mut z, mut mz): (Basis, Basis), d| {
            if d.vector.len() != n || d.vector.iter().any(|v| !v.is_finite()) {
                return Err(EigenRefuse::DeflationInvalid);
            }
            // A zero vector (in the M-norm, within rounding) deflates nothing.
            let MassNorm::Positive(norm0) = mass_norm(m, &d.vector)? else {
                return Err(EigenRefuse::DeflationInvalid);
            };
            let w = orthogonalise(orthogonalise(d.vector.clone(), &z, &mz), &z, &mz);
            let mw = m.mul(&w)?;
            // A vector that loses all but rounding of its M-norm to the others is dependent on them.
            let norm = match mass_norm_of(m, &w, &mw)? {
                MassNorm::Positive(norm) if norm > f64::EPSILON.sqrt() * norm0 => norm,
                MassNorm::Positive(_) | MassNorm::ZeroWithinRounding => {
                    return Err(EigenRefuse::DeflationInvalid)
                }
            };
            z.push(Rc::from(scale(&w, norm.recip())));
            mz.push(Rc::from(scale(&mw, norm.recip())));
            Ok((z, mz))
        },
    )
}

/// A deterministic start: the low-discrepancy sequence `frac(i·φ)` with `φ` the golden ratio conjugate, pushed
/// through `A` once and orthogonalised against the deflated space, so no eigenvector is favoured by structure.
/// When that vector vanishes in the deflated space the re-seed candidates of [`lowest_eigenpairs`] follow.
fn start_vector(ctx: &Context<'_>, n: usize) -> Result<Krylov, EigenRefuse> {
    let five = usize_to_f64(5);
    let phi = (five.sqrt() - 1.0) / usize_to_f64(2);
    let raw: Vec<f64> = (0..n)
        .map(|i| (usize_to_f64(i + 1) * phi).fract())
        .collect();
    let pushed = ctx.shifted.solve(&ctx.m.mul(&raw)?)?;
    let unit = |i: usize| -> Vec<f64> { (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect() };
    let candidates = [pushed, raw].into_iter().chain((0..n).map(unit));
    for candidate in candidates {
        let v = orthogonalise(orthogonalise(candidate, &ctx.z, &ctx.mz), &ctx.z, &ctx.mz);
        let mv = ctx.m.mul(&v)?;
        if let MassNorm::Positive(norm) = mass_norm_of(ctx.m, &v, &mv)? {
            let start = Krylov {
                q: vec![Rc::from(scale(&v, norm.recip()))],
                mq: vec![Rc::from(scale(&mv, norm.recip()))],
                alpha: Vec::new(),
                beta: Vec::new(),
                exhausted: false,
                ritz_residual: NotNan::default(),
                refusal: None,
            };
            let ritz_residual = ctx.residual(&start)?;
            return Ok(Krylov {
                ritz_residual,
                ..start
            });
        }
    }
    Err(EigenRefuse::StartVectorVanished)
}

/// Rayleigh quotient `ρ` and the certificate radius of an `M`-normalised `x`: `δ = ‖K x − ρ M x‖_{M⁻¹}` plus the
/// floating-point allowance `η = γ_k (|x|ᵀ|K||x| + |ρ| |x|ᵀ|M||x|) / xᵀMx`, with `k = n + w` (dot length plus the
/// widest row) and `γ_k` from [`rounding_gamma`], which carries the citation. The allowance covers the rounding of the computed `ρ`, so an
/// exact eigenpair yields an interval that still contains its eigenvalue.
fn rayleigh(
    pencil: Pencil<'_>,
    mfac: &SpdFactor,
    x: &[f64],
) -> Result<(f64, f64, f64), EigenRefuse> {
    let kx = pencil.k.mul(x)?;
    let mx = pencil.m.mul(x)?;
    let xmx = dot(x, &mx);
    let rho = dot(x, &kx) / xmx;
    let r = axpy(&kx, -rho, &mx);
    let delta = (mfac.inverse_norm_sq(&r)? / xmx).sqrt();
    let gamma = rounding_gamma(x.len() + pencil.k.max_row_width().max(pencil.m.max_row_width()))?;
    let eta = gamma * (pencil.k.abs_quadratic(x)? + rho.abs() * pencil.m.abs_quadratic(x)?) / xmx;
    Ok((rho, delta, eta))
}

fn finalise(
    ctx: &Context<'_>,
    pencil: Pencil<'_>,
    mfac: &SpdFactor,
    request: &EigenRequest,
    k: &Krylov,
) -> Result<GeneralizedEigenSolution, EigenRefuse> {
    if let Some(refusal) = k.refusal {
        return Err(refusal);
    }
    let deflated = ctx
        .z
        .iter()
        .map(|z| {
            let (rho, delta, eta) = rayleigh(pencil, mfac, z)?;
            Ok(weinstein(rho, delta, eta, Rc::clone(z)))
        })
        .collect::<Result<Vec<_>, EigenRefuse>>()?;
    let m = k.alpha.len();
    if m == 0 {
        return Ok(GeneralizedEigenSolution {
            deflated,
            pairs: Vec::new(),
            completeness: Completeness::Unchecked {
                reason: UncheckedReason::NoPairs,
            },
            shortfall: request.wanted,
        });
    }
    let (theta, s) = tridiagonal_eigen(&k.alpha, &k.beta[..m - 1])?;
    // Largest θ first is lowest λ = σ + 1/θ; keep positive θ only (λ > σ).
    let order: Vec<usize> = (0..m).rev().filter(|&i| theta[i] > 0.0).collect();
    let ritz = |i: usize| -> Vec<f64> {
        (0..m).fold(vec![0.0_f64; pencil.k.n()], |x, row| {
            axpy(&x, s[row][i], &k.q[row])
        })
    };
    let take = request.wanted.min(order.len());
    let mut pairs = order[..take]
        .iter()
        .map(|&i| {
            let x = ritz(i);
            let (rho, delta, eta) = rayleigh(pencil, mfac, &x)?;
            Ok(weinstein(rho, delta, eta, Rc::from(x)))
        })
        .collect::<Result<Vec<_>, EigenRefuse>>()?;
    pairs.sort_by(|a, b| a.lambda.total_cmp(&b.lambda));
    let next_ritz = order.get(take).map(|&i| request.shift + theta[i].recip());
    let deflated = isolate(pencil, mfac, deflated)?;
    // Rayleigh–Ritz rotation can reorder a cluster's members; report every list lowest first.
    let mut deflated = deflated;
    deflated.sort_by(|a, b| a.lambda.total_cmp(&b.lambda));
    let mut pairs = isolate(pencil, mfac, pairs)?;
    pairs.sort_by(|a, b| a.lambda.total_cmp(&b.lambda));
    let disjoint = disjoint_groups(&deflated, &pairs);
    let completeness = match pairs.last() {
        None => Completeness::Unchecked {
            reason: UncheckedReason::NoPairs,
        },
        Some(_) if !disjoint => Completeness::Unchecked {
            reason: UncheckedReason::IntervalsOverlap,
        },
        Some(last) => sturm_count(
            pencil,
            deflated.len() + pairs.len(),
            (last.lower, last.upper),
            next_ritz,
        ),
    };
    let pairs = match completeness {
        Completeness::Certified { tau, .. } => kato_temple(&deflated, pairs, tau, request.shift),
        _ => pairs,
    };
    Ok(GeneralizedEigenSolution {
        deflated,
        shortfall: request.wanted - pairs.len(),
        pairs,
        completeness,
    })
}

fn weinstein(rho: f64, delta: f64, eta: f64, vector: Rc<[f64]>) -> CertifiedEigenpair {
    CertifiedEigenpair {
        lambda: rho,
        lower: rho - delta - eta,
        upper: rho + delta + eta,
        bound: EigenBound::Weinstein,
        residual: delta,
        rounding: eta,
        vector,
    }
}

/// Merge pairs whose intervals overlap into clusters until the clusters are disjoint. A cluster of `k` pairs is
/// replaced by the Rayleigh–Ritz pairs of its span, `M`-orthonormalised, and every member carries the cluster
/// interval `[min μ − r, max μ + r]` with `r = ‖K X − M X H‖_F / (1 − e) + max η`, `e` the measured
/// `M`-orthogonality defect of `X`. By Kahan's theorem (Parlett 1998, ch. 11) `k` eigenvalues of the pencil lie
/// within `‖R‖₂ ≤ ‖R‖_F` of the `k` values `μ`, so the cluster interval holds `k` eigenvalues counted with
/// multiplicity. Each merge removes a cluster boundary, so the merging ends after at most one pass per pair.
fn isolate(
    pencil: Pencil<'_>,
    mfac: &SpdFactor,
    pairs: Vec<CertifiedEigenpair>,
) -> Result<Vec<CertifiedEigenpair>, EigenRefuse> {
    let mut groups: Vec<Vec<CertifiedEigenpair>> = pairs.into_iter().map(|p| vec![p]).collect();
    loop {
        let before = groups.len();
        groups = groups
            .into_iter()
            .fold(Vec::new(), |mut acc: Vec<Vec<CertifiedEigenpair>>, g| {
                let overlaps = acc.last().is_some_and(|prev| {
                    let prev_hi = prev
                        .iter()
                        .map(|p| p.upper)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let lo = g.iter().map(|p| p.lower).fold(f64::INFINITY, f64::min);
                    lo <= prev_hi
                });
                match acc.last_mut() {
                    Some(prev) if overlaps => prev.extend(g),
                    _ => acc.push(g),
                }
                acc
            });
        groups = groups
            .into_iter()
            .map(|g| {
                if g.len() > 1 {
                    cluster_bound(pencil, mfac, &g)
                } else {
                    Ok(g)
                }
            })
            .collect::<Result<_, _>>()?;
        if groups.len() == before {
            return Ok(groups.into_iter().flatten().collect());
        }
    }
}

fn cluster_bound(
    pencil: Pencil<'_>,
    mfac: &SpdFactor,
    group: &[CertifiedEigenpair],
) -> Result<Vec<CertifiedEigenpair>, EigenRefuse> {
    // M-orthonormalise the members (twice), then Rayleigh–Ritz on their span.
    let (x, mx) = group.iter().try_fold(
        (Vec::new(), Vec::new()),
        |(mut x, mut mx): (Basis, Basis), p| {
            let w = orthogonalise(orthogonalise(p.vector.to_vec(), &x, &mx), &x, &mx);
            let mw = pencil.m.mul(&w)?;
            let MassNorm::Positive(norm) = mass_norm_of(pencil.m, &w, &mw)? else {
                return Err(EigenRefuse::ClusterMemberVanished { member: x.len() });
            };
            x.push(Rc::from(scale(&w, norm.recip())));
            mx.push(Rc::from(scale(&mw, norm.recip())));
            Ok((x, mx))
        },
    )?;
    let k = x.len();
    let kx: Vec<Vec<f64>> = x
        .iter()
        .map(|v| pencil.k.mul(v))
        .collect::<Result<_, _>>()?;
    // H = XᵀKX, symmetrised: the two triangles are rounded apart, and Jacobi needs an exactly symmetric matrix.
    let h: Vec<Vec<f64>> = (0..k)
        .map(|i| {
            (0..k)
                .map(|j| (dot(&x[i], &kx[j]) + dot(&x[j], &kx[i])) / usize_to_f64(2))
                .collect()
        })
        .collect();
    let defect = (0..k)
        .flat_map(|i| (0..k).map(move |j| (i, j)))
        .map(|(i, j)| (dot(&x[i], &mx[j]) - if i == j { 1.0 } else { 0.0 }).powi(2))
        .sum::<f64>()
        .sqrt();
    let (mu, v) = symmetric_eigen_small(&h)?;
    // R = K X − M X H, column by column, in the M⁻¹ norm.
    let r_f = (0..k)
        .map(|j| {
            let col: Vec<f64> = (0..kx[j].len())
                .map(|row| kx[j][row] - (0..k).map(|i| mx[i][row] * h[i][j]).sum::<f64>())
                .collect();
            mfac.inverse_norm_sq(&col)
        })
        .sum::<Result<f64, _>>()?
        .sqrt();
    let eta = group.iter().map(|p| p.rounding).fold(0.0_f64, f64::max);
    let radius = if defect < 1.0 {
        r_f / (1.0 - defect) + eta
    } else {
        f64::INFINITY
    };
    let lo = mu.iter().copied().fold(f64::INFINITY, f64::min) - radius;
    let hi = mu.iter().copied().fold(f64::NEG_INFINITY, f64::max) + radius;
    Ok((0..k)
        .map(|c| {
            let y = (0..k).fold(vec![0.0_f64; x[0].len()], |acc, i| {
                axpy(&acc, v[i][c], &x[i])
            });
            CertifiedEigenpair {
                lambda: mu[c],
                lower: lo,
                upper: hi,
                bound: EigenBound::Cluster,
                residual: r_f,
                rounding: eta,
                vector: Rc::from(y),
            }
        })
        .collect())
}

/// Whether the deflated and computed intervals, taken in order, never overlap except inside one cluster.
fn disjoint_groups(deflated: &[CertifiedEigenpair], pairs: &[CertifiedEigenpair]) -> bool {
    let all: Vec<&CertifiedEigenpair> = deflated.iter().chain(pairs).collect();
    all.windows(2).all(|w| {
        let same_cluster = w[0].bound == EigenBound::Cluster
            && w[1].bound == EigenBound::Cluster
            && w[0].lower == w[1].lower;
        same_cluster || w[1].lower > w[0].upper
    })
}

/// Eigenvalues and eigenvectors of a small dense symmetric matrix by cyclic Jacobi rotations, one sweep per bit of
/// `f64` precision at most (Jacobi converges quadratically once the off-diagonal is small). The eigenvalues come in
/// no particular order; column `k` of the returned matrix (`v[i][k]` over `i`) is the unit eigenvector of
/// eigenvalue `k`.
///
/// # Errors
/// [`EigenRefuse::TridiagonalNoConvergence`] when the sweeps run out.
pub fn symmetric_eigen_small(a: &[Vec<f64>]) -> Result<(Vec<f64>, Vec<Vec<f64>>), EigenRefuse> {
    let n = a.len();
    let mut a: Vec<Vec<f64>> = a.to_vec();
    let mut v: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
        .collect();
    // Converged when every off-diagonal entry is below rounding of the whole matrix (its Frobenius norm).
    let frobenius = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let floor = f64::EPSILON * frobenius;
    for _ in 0..f64::MANTISSA_DIGITS {
        let off = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i][j].abs())
            .fold(0.0, f64::max);
        if off <= floor {
            return Ok(((0..n).map(|i| a[i][i]).collect(), v));
        }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() <= floor {
                    continue;
                }
                let tau = (a[q][q] - a[p][p]) / (a[p][q] + a[p][q]);
                let t = tau.signum() / (tau.abs() + (1.0 + tau * tau).sqrt());
                let t = if tau == 0.0 { 1.0 } else { t };
                let c = (1.0 + t * t).sqrt().recip();
                let s = t * c;
                for row in &mut a {
                    let (akp, akq) = (row[p], row[q]);
                    row[p] = c * akp - s * akq;
                    row[q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                // The rotation annihilates a_pq; set it to zero so rounding cannot hold the sweep above its floor.
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for row in &mut v {
                    let (vp, vq) = (row[p], row[q]);
                    row[p] = c * vp - s * vq;
                    row[q] = s * vp + c * vq;
                }
            }
        }
    }
    Err(EigenRefuse::TridiagonalNoConvergence)
}

/// Count the eigenvalues of the pencil below a shift `τ` in the gap above `last = (lower, upper)`, the last
/// interval, and compare the count with `found`, the number of eigenvalues the intervals at or below `last` hold.
///
/// The upper end of the gap is `next_ritz`, or a typed probe when there is none ([`SturmUpper::Probe`]). The
/// midpoint of the gap is tried first; when its factorisation refuses with a near-zero pivot the lower third is
/// tried, and the result names the trial ([`SturmTrial`]). Every refusal is carried in
/// [`Completeness::Unchecked`]. The count is a certificate only when the intervals are disjoint clusters, so that
/// each holds as many eigenvalues as it has members; [`lowest_eigenpairs`] calls it only then.
#[must_use]
pub fn sturm_count(
    pencil: Pencil<'_>,
    found: usize,
    last: (f64, f64),
    next_ritz: Option<f64>,
) -> Completeness {
    let (lo, hi) = last;
    let upper = match next_ritz {
        Some(next) => SturmUpper::NextRitz(next),
        None => SturmUpper::Probe(hi + (hi - lo).max(hi.abs() * f64::EPSILON.sqrt())),
    };
    let (SturmUpper::NextRitz(next) | SturmUpper::Probe(next)) = upper;
    if next.partial_cmp(&hi) != Some(std::cmp::Ordering::Greater) {
        return Completeness::Unchecked {
            reason: UncheckedReason::NoGap { upper },
        };
    }
    let gap = next - hi;
    let count = |offset: f64, trial: SturmTrial| -> Result<Completeness, ProfileRefuse> {
        let tau = hi + offset;
        let below = ldlt(&pencil.k.combine(1.0, pencil.m, -tau)?)?
            .inertia()
            .negative;
        let evidence = SturmEvidence { upper, trial };
        Ok(if below == found {
            Completeness::Certified {
                tau,
                below,
                evidence,
            }
        } else {
            Completeness::Missed {
                tau,
                below,
                found,
                evidence,
            }
        })
    };
    match count(gap / usize_to_f64(2), SturmTrial::Midpoint) {
        Ok(counted) => counted,
        Err(midpoint @ ProfileRefuse::NearZeroPivot { .. }) => {
            match count(gap / usize_to_f64(3), SturmTrial::LowerThird { midpoint }) {
                Ok(counted) => counted,
                Err(third) => Completeness::Unchecked {
                    reason: UncheckedReason::ShiftRefused {
                        midpoint,
                        third: Some(third),
                    },
                },
            }
        }
        Err(midpoint) => Completeness::Unchecked {
            reason: UncheckedReason::ShiftRefused {
                midpoint,
                third: None,
            },
        },
    }
}

/// Tighten each isolated (non-cluster) interval with Kato–Temple, using the neighbouring intervals as the gap ends;
/// below the first, the shift `σ`, under which the entry check certified no eigenvalue. Valid only under a
/// certified count of disjoint clusters, which isolates each such eigenvalue. The theorem holds for the exact
/// Rayleigh quotient, within `η` of the computed one: `[ρ − η − d²/(b − ρ − η), ρ + η + d²/(ρ − η − a)]`,
/// `d = δ + η`.
fn kato_temple(
    deflated: &[CertifiedEigenpair],
    pairs: Vec<CertifiedEigenpair>,
    tau: f64,
    sigma: f64,
) -> Vec<CertifiedEigenpair> {
    let floor = deflated.iter().map(|d| d.upper).fold(sigma, f64::max);
    let uppers: Vec<f64> = pairs.iter().map(|p| p.upper).collect();
    // Upper end of the gap above each pair: the lower bound of the next interval, and `τ` above the last pair.
    // `τ` is that end by the certificate this function is called under, not by default: `K − τM` has exactly as
    // many negative pivots as there are deflated and computed pairs, so every eigenvalue below `τ` is one of
    // them and none lies between the last interval and `τ`. One entry per pair, so the lookup below is total.
    let gap_tops: Vec<f64> = pairs
        .iter()
        .skip(1)
        .map(|p| p.lower)
        .chain(std::iter::once(tau))
        .collect();
    pairs
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            if p.bound == EigenBound::Cluster {
                return p;
            }
            let a = if i == 0 { floor } else { uppers[i - 1] };
            let b = gap_tops[i];
            let (lo_rho, hi_rho) = (p.lambda - p.rounding, p.lambda + p.rounding);
            let d = p.residual + p.rounding;
            if !(a < lo_rho && hi_rho < b) {
                return p;
            }
            let lower = (lo_rho - d * d / (b - hi_rho)).max(p.lower);
            let upper = (hi_rho + d * d / (lo_rho - a)).min(p.upper);
            CertifiedEigenpair {
                lower,
                upper,
                bound: EigenBound::KatoTemple,
                ..p
            }
        })
        .collect()
}

/// Eigenvalues (ascending) and eigenvectors (columns of the returned row-major matrix) of the symmetric
/// tridiagonal matrix with diagonal `alpha` and off-diagonal `beta`, by the implicit QL method with Wilkinson-type
/// shifts (Bowdler, Martin, Reinsch & Wilkinson, *Numer. Math.* 11 (1968) 293–306).
///
/// Each eigenvalue is allowed one sweep per bit of `f64` precision: shifted QL converges at least linearly and in
/// practice cubically, so a longer run is a failure, not slow progress.
///
/// # Errors
/// [`EigenRefuse::TridiagonalNoConvergence`] when an eigenvalue exceeds its sweeps or a computed eigenvalue is not
/// finite (overflow inside the sweep); [`EigenRefuse::Profile`] with [`ProfileRefuse::DimMismatch`] for a length
/// mismatch or no rows, and with [`ProfileRefuse::NonFinite`] for a NaN or infinite entry of `alpha` or `beta`.
pub fn tridiagonal_eigen(
    alpha: &[f64],
    beta: &[f64],
) -> Result<(Vec<f64>, Vec<Vec<f64>>), EigenRefuse> {
    let n = alpha.len();
    if n == 0 || beta.len() + 1 != n {
        return Err(EigenRefuse::Profile(ProfileRefuse::DimMismatch));
    }
    // An infinite entry would make the scale `tst1` infinite and every off-diagonal, the infinite one included,
    // negligible against it: the sweep would return the diagonal as converged eigenvalues.
    if alpha.iter().chain(beta).any(|x| !x.is_finite()) {
        return Err(EigenRefuse::Profile(ProfileRefuse::NonFinite));
    }
    let mut d = alpha.to_vec();
    let mut e: Vec<f64> = beta.iter().copied().chain(std::iter::once(0.0)).collect();
    let mut v: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
        .collect();
    let sweeps = f64::MANTISSA_DIGITS;
    let mut f = 0.0_f64;
    let mut tst1 = 0.0_f64;
    for l in 0..n {
        tst1 = tst1.max(d[l].abs() + e[l].abs());
        // The unreduced block that starts at row `l` ends at the first row `m ≥ l` whose off-diagonal to row
        // `m + 1` is negligible. Row `n − 1` is the last row of the matrix and has no row below it (`e[n − 1]` is
        // padding, not an entry), so a block that meets no negligible off-diagonal ends there: the count of
        // rows in `l..n − 1` before the first negligible one is the whole search, with no case left over. A NaN
        // off-diagonal is never negligible (the comparison is false).
        let m = l
            + (l..n - 1)
                .take_while(|&row| e[row].abs() > f64::EPSILON * tst1 || e[row].is_nan())
                .count();
        if m > l {
            let mut iter = 0_u32;
            loop {
                iter += 1;
                if iter > sweeps {
                    return Err(EigenRefuse::TridiagonalNoConvergence);
                }
                let g = d[l];
                let p = (d[l + 1] - g) / (e[l] + e[l]);
                let r = p.hypot(1.0);
                let r = if p < 0.0 { -r } else { r };
                d[l] = e[l] / (p + r);
                d[l + 1] = e[l] * (p + r);
                let dl1 = d[l + 1];
                let h = g - d[l];
                d.iter_mut().skip(l + 2).for_each(|di| *di -= h);
                f += h;
                let mut p = d[m];
                let (mut c, mut c2, mut c3) = (1.0_f64, 1.0_f64, 1.0_f64);
                let el1 = e[l + 1];
                let (mut s, mut s2) = (0.0_f64, 0.0_f64);
                for i in (l..m).rev() {
                    c3 = c2;
                    c2 = c;
                    s2 = s;
                    let g = c * e[i];
                    let h = c * p;
                    let r = p.hypot(e[i]);
                    e[i + 1] = s * r;
                    s = e[i] / r;
                    c = p / r;
                    p = c * d[i] - s * g;
                    d[i + 1] = h + s * (c * g + s * d[i]);
                    for row in &mut v {
                        let h = row[i + 1];
                        row[i + 1] = s * row[i] + c * h;
                        row[i] = c * row[i] - s * h;
                    }
                }
                p = -s * s2 * c3 * el1 * e[l] / dl1;
                e[l] = s * p;
                d[l] = c * p;
                if e[l].abs() <= f64::EPSILON * tst1 {
                    break;
                }
            }
        }
        d[l] += f;
        e[l] = 0.0;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| d[a].total_cmp(&d[b]));
    let values: Vec<f64> = idx.iter().map(|&i| d[i]).collect();
    let vectors: Vec<Vec<f64>> = v
        .iter()
        .map(|row| idx.iter().map(|&i| row[i]).collect())
        .collect();
    if values.iter().any(|x| !x.is_finite()) {
        return Err(EigenRefuse::TridiagonalNoConvergence);
    }
    Ok((values, vectors))
}

#[cfg(test)]
mod tests {
    //! Unit seam for the refusals no public input reaches: `spd_factor` and the start vector refuse an indefinite
    //! mass before a Lanczos step runs, so the step and `finalise` are driven here on injected states.
    use super::*;
    use crate::profile_ldlt::{Clique, ProfilePattern};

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

    fn identity(n: usize) -> SymmetricProfile {
        let e: Vec<f64> = (0..n * n)
            .map(|i| if i / n == i % n { 1.0 } else { 0.0 })
            .collect();
        dense(n, &e)
    }

    fn context<'a>(shifted: &SymmetricProfile, m: &'a SymmetricProfile) -> Context<'a> {
        Context {
            shifted: ldlt(shifted).expect("shifted factor"),
            z: Vec::new(),
            mz: Vec::new(),
            m,
            wanted: 1,
            capacity: 2,
        }
    }

    fn state(q: &[f64], mq: &[f64]) -> Krylov {
        Krylov {
            q: vec![Rc::from(q.to_vec())],
            mq: vec![Rc::from(mq.to_vec())],
            alpha: Vec::new(),
            beta: Vec::new(),
            exhausted: false,
            ritz_residual: not_nan(f64::MAX).expect("number"),
            refusal: None,
        }
    }

    fn request() -> EigenRequest {
        EigenRequest {
            wanted: 1,
            shift: -1.0,
            deflation: Vec::new(),
            tolerance: ProblemTolerance::from_problem(1.0, 1e-10).expect("tol"),
        }
    }

    /// The step on `start` must carry exactly `refusal`: no Lanczos coefficient pushed (a breakdown pushes `α` and
    /// carries no refusal), and `finalise` returns the refusal instead of pairs.
    fn assert_carried(ctx: &Context<'_>, start: &Krylov, refusal: EigenRefuse) {
        let next = ctx.step(start).expect("the step itself returns a state");
        assert_eq!(next.refusal, Some(refusal));
        assert!(next.exhausted, "a refused state ends the iteration");
        assert!(
            next.alpha.is_empty() && next.beta.is_empty() && next.q.len() == 1,
            "a refusal is not a breakdown: no coefficient is recorded"
        );
        assert_eq!(ctx.step(&next).expect("idempotent").refusal, Some(refusal));
        let spd = identity(2);
        let mfac = spd_factor(&spd).expect("spd");
        let pencil = Pencil { k: &spd, m: &spd };
        assert_eq!(
            finalise(ctx, pencil, &mfac, &request(), &next).err(),
            Some(refusal)
        );
    }

    #[test]
    fn a_mass_norm_refusal_inside_a_step_reaches_finalise_and_is_not_a_breakdown() {
        // M = [[1, 2], [2, 1]] (indefinite), K − σM = I, q₀ = e₀: w = Mq₀ − 5q₀ = (−4, 2), wᵀMw = −12.
        let m = dense(2, &[1.0, 2.0, 2.0, 1.0]);
        let ctx = context(&identity(2), &m);
        assert_carried(
            &ctx,
            &state(&[1.0, 0.0], &[1.0, 2.0]),
            EigenRefuse::MassIndefinite,
        );
    }

    #[test]
    fn a_true_breakdown_records_its_coefficient_and_carries_no_refusal() {
        // M = I, K − σM = I: A = I, so w = 0 after one step. This is the breakdown the refusals must differ from.
        let m = identity(2);
        let ctx = context(&identity(2), &m);
        let next = ctx.step(&state(&[1.0, 0.0], &[1.0, 0.0])).expect("step");
        assert_eq!(next.refusal, None);
        assert!(next.exhausted);
        assert_eq!(next.alpha, vec![1.0]);
        assert_eq!(next.ritz_residual, NotNan::default());
    }

    #[test]
    fn a_solve_refusal_inside_a_step_reaches_finalise() {
        let m = identity(2);
        let ctx = context(&identity(2), &m);
        assert_carried(
            &ctx,
            &state(&[1.0, 0.0], &[f64::NAN, 0.0]),
            EigenRefuse::Profile(ProfileRefuse::NonFinite),
        );
    }

    #[test]
    fn a_multiply_refusal_inside_a_step_reaches_finalise() {
        // The solve is of order 2 and succeeds; M is of order 3, so the product M w refuses with its own value.
        let m = identity(3);
        let ctx = context(&identity(2), &m);
        assert_carried(
            &ctx,
            &state(&[1.0, 0.0], &[1.0, 0.0]),
            EigenRefuse::Profile(ProfileRefuse::DimMismatch),
        );
    }

    #[test]
    fn a_tridiagonal_refusal_is_the_residual_refusal_and_is_carried_by_the_step() {
        let m = identity(2);
        let ctx = context(&identity(2), &m);
        let bad = Krylov {
            alpha: vec![f64::NAN, 1.0],
            beta: vec![1.0],
            exhausted: true,
            ..state(&[1.0, 0.0], &[1.0, 0.0])
        };
        // `tridiagonal_eigen` refuses the NaN entry as non-finite (it was `TridiagonalNoConvergence` until the
        // entry check of rework 2); `residual` returns that refusal as itself and the step carries it.
        let refusal = EigenRefuse::Profile(ProfileRefuse::NonFinite);
        assert_eq!(
            tridiagonal_eigen(&bad.alpha, &bad.beta).err(),
            Some(refusal)
        );
        assert_eq!(ctx.residual(&bad), Err(refusal));
        let before = state(&[1.0, 0.0], &[1.0, 0.0]);
        let carried = ctx.measured(bad, &before);
        assert_eq!(carried.refusal, Some(refusal));
        assert!(carried.exhausted && carried.alpha.is_empty());
    }

    #[test]
    fn the_worst_estimate_keeps_a_nan_wherever_it_stands() {
        assert_eq!(worst_estimate(std::iter::empty()), 0.0);
        assert_eq!(worst_estimate([0.5, 2.0, 1.0].into_iter()), 2.0);
        assert_eq!(
            worst_estimate([0.5, f64::INFINITY].into_iter()),
            f64::INFINITY
        );
        for at in 0..3 {
            let mut ests = [0.5, 2.0, 1.0];
            ests[at] = f64::NAN;
            let worst = worst_estimate(ests.into_iter());
            assert!(worst.is_nan(), "NaN at {at} gave {worst}");
            assert_eq!(
                not_nan(worst),
                Err(EigenRefuse::Profile(ProfileRefuse::NonFinite))
            );
        }
    }

    #[test]
    fn the_progress_window_refuses_what_u32_cannot_hold() {
        assert_eq!(progress_window_len(3), Ok(6));
        let half = usize::try_from(u32::MAX / 2).expect("usize holds u32");
        assert_eq!(progress_window_len(half), Ok(u32::MAX - 1));
        assert_eq!(
            progress_window_len(half + 1),
            Err(EigenRefuse::ProgressWindowOverflow { wanted: half + 1 })
        );
        assert_eq!(
            progress_window_len(usize::MAX),
            Err(EigenRefuse::ProgressWindowOverflow { wanted: usize::MAX })
        );
    }

    #[test]
    fn a_vanished_cluster_member_is_named() {
        let m = identity(2);
        let k = dense(2, &[2.0, 0.0, 0.0, 3.0]);
        let mfac = spd_factor(&m).expect("spd");
        let pair = |v: &[f64]| weinstein(2.0, 0.0, 0.0, Rc::from(v.to_vec()));
        // The second member is the first again: nothing of it is left outside the first.
        let twice = [pair(&[1.0, 0.0]), pair(&[1.0, 0.0])];
        assert_eq!(
            cluster_bound(Pencil { k: &k, m: &m }, &mfac, &twice).err(),
            Some(EigenRefuse::ClusterMemberVanished { member: 1 })
        );
        let independent = [pair(&[1.0, 0.0]), pair(&[0.0, 1.0])];
        assert_eq!(
            cluster_bound(Pencil { k: &k, m: &m }, &mfac, &independent)
                .expect("cluster")
                .len(),
            2
        );
    }
}
