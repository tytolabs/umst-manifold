// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Costed lax discretisation functor `D_h` (`UNFOLD-LAX-DISCRETISATION`; Kanal open problem #1;
//! laws L4, L5 of `UMST_UNFOLD_CROSS_DOMAIN.md`, and F9 order-free event ledger).
//!
//! Every boundary between a continuous physical program and a finite decision passes through
//! [`LaxDiscretised`], carrying a [`DiscretisationGrade`] that tracks:
//! - approximation error enclosure (`approx_error`),
//! - thermodynamic spend (`NestedSpend`: measured joules ≥ Landauer floor, law L2 / `SecondLaw`),
//! - information bought in bits (`info_bits`), and
//! - explicit lax composition defect (`composition_defect`), so `D_h(f ∘ g)` never silently drifts
//!   from `D_h(f) ∘ D_h(g)` (law L4).
//!
//! Proved four-language `formal_parity.json` keys (`UnfoldLaxDiscretisation`):
//! [`LAX_DISCRETISATION_FORMAL_KEYS`].

use crate::solve_combinator::{two_sum, CombinatorRefuse, EnergySpendProvenance};
use crate::solve_kleisli::{NestedSpend, SumEnclosure};

/// Proved four-language `formal_parity.json` keys grounding this module (Lean 4, Coq, Agda `--safe`,
/// LiquidHaskell SAFE).
pub const LAX_DISCRETISATION_FORMAL_KEYS: [&str; 6] = [
    "unfold_lax.lax_compose_assoc",
    "unfold_lax.lax_grade_honest_compose",
    "unfold_lax.lax_defect_bound",
    "unfold_lax.refinement_commutes_within_tolerance",
    "unfold_lax.discretised_selection_descends",
    "unfold_lax.event_ledger_order_free",
];

/// Typed refusal of the costed lax discretisation functor `D_h`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiscretisationRefusal {
    /// Resolution `h` was not finite and strictly positive.
    NonPositiveResolution,
    /// A stated error bound, defect, tolerance, or information quantity was negative or non-finite.
    InvalidNonNegativeQuantity,
    /// Measured energy fell below the certified Landauer floor (`SecondLaw` erase case violated).
    MeasuredBelowLandauerFloor,
    /// Composition defect exceeded the declared lax tolerance (no silent projection drift, L4).
    DefectExceedsTolerance {
        /// Observed lax composition defect.
        defect: f64,
        /// Declared maximum admissible defect.
        tolerance: f64,
    },
    /// Refined resolution `h_fine` was not strictly finer than `h_coarse` (`h_fine < h_coarse`).
    NotARefinement,
    /// Refinement `h -> h_fine` violated the tolerance chain `|y_coarse - y_fine| <= eps_coarse + eps_fine` (L5).
    RefinementToleranceExceeded {
        /// Observed discrepancy `|y_coarse - y_fine|`.
        discrepancy: f64,
        /// Summed tolerance `eps_coarse + eps_fine`.
        tolerance_sum: f64,
    },
    /// Underlying solve combinator refusal carried verbatim.
    Combinator(CombinatorRefuse),
}

impl From<CombinatorRefuse> for DiscretisationRefusal {
    fn from(cause: CombinatorRefuse) -> Self {
        Self::Combinator(cause)
    }
}

/// Bit-exact IEEE-754 `next_up` compatible with MSRV 1.74 (`f64::next_up` requires 1.86).
fn next_up_f64(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == 0.0 {
        return f64::from_bits(1);
    }
    let bits = x.to_bits();
    if x > 0.0 {
        f64::from_bits(bits + 1)
    } else {
        f64::from_bits(bits - 1)
    }
}

fn add_up(a: f64, b: f64) -> Option<f64> {
    let (s, err) = two_sum(a, b);
    if !s.is_finite() {
        return None;
    }
    let hi = if err > 0.0 { next_up_f64(s) } else { s };
    hi.is_finite().then_some(hi)
}

fn abs_diff_up(a: f64, b: f64) -> Option<f64> {
    let (d, err) = two_sum(a, -b);
    if !d.is_finite() {
        return None;
    }
    let hi = if d > 0.0 {
        if err > 0.0 { next_up_f64(d) } else { d }
    } else if d < 0.0 {
        let pos = -d;
        if err < 0.0 { next_up_f64(pos) } else { pos }
    } else {
        err.abs()
    };
    hi.is_finite().then_some(hi)
}

fn non_neg_point(v: f64) -> Result<SumEnclosure, DiscretisationRefusal> {
    if !v.is_finite() || v < 0.0 {
        return Err(DiscretisationRefusal::InvalidNonNegativeQuantity);
    }
    Ok(SumEnclosure::point(v)?)
}

fn meet_provenance(a: EnergySpendProvenance, b: EnergySpendProvenance) -> EnergySpendProvenance {
    a.min(b)
}

/// Resource grade of a discretised step: approximation error, Landauer-floored energy spend,
/// information bought (bits), and explicit lax composition defect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiscretisationGrade {
    /// Outward-rounded enclosure of the approximation error.
    pub approx_error: SumEnclosure,
    /// Metered thermodynamic spend (`joules >= floor`).
    pub spend: NestedSpend,
    /// Outward-rounded enclosure of information acquired (bits).
    pub info_bits: SumEnclosure,
    /// Outward-rounded enclosure of accumulated lax composition defect.
    pub composition_defect: SumEnclosure,
}

impl DiscretisationGrade {
    /// Construct a certified, honest discretisation grade, refusing any spend below its Landauer floor.
    pub fn new(
        approx_error: f64,
        measured_joules: f64,
        landauer_floor_joules: f64,
        info_bits: f64,
        provenance: EnergySpendProvenance,
    ) -> Result<Self, DiscretisationRefusal> {
        let approx_error = non_neg_point(approx_error)?;
        let joules = non_neg_point(measured_joules)?;
        let floor = non_neg_point(landauer_floor_joules)?;
        let info_bits = non_neg_point(info_bits)?;
        if joules.lo() < floor.hi() {
            return Err(DiscretisationRefusal::MeasuredBelowLandauerFloor);
        }
        Ok(Self {
            approx_error,
            spend: NestedSpend {
                joules,
                floor,
                provenance,
            },
            info_bits,
            composition_defect: SumEnclosure::zero(),
        })
    }

    /// Zero grade (monoid identity for order-free event ledgers).
    #[must_use]
    pub fn zero() -> Self {
        Self {
            approx_error: SumEnclosure::zero(),
            spend: NestedSpend {
                joules: SumEnclosure::zero(),
                floor: SumEnclosure::zero(),
                provenance: EnergySpendProvenance::Measured,
            },
            info_bits: SumEnclosure::zero(),
            composition_defect: SumEnclosure::zero(),
        }
    }

    /// Lax composition of two grades with an explicit composition defect `defect` bounded by `defect_tolerance` (L4).
    ///
    /// Composes `unfold_lax.lax_grade_honest_compose` and `unfold_lax.lax_defect_bound`.
    pub fn compose_lax(
        self,
        other: Self,
        defect: f64,
        defect_tolerance: f64,
    ) -> Result<Self, DiscretisationRefusal> {
        let d_enc = non_neg_point(defect)?;
        let _tol_enc = non_neg_point(defect_tolerance)?;
        if defect > defect_tolerance {
            return Err(DiscretisationRefusal::DefectExceedsTolerance {
                defect,
                tolerance: defect_tolerance,
            });
        }
        let approx_error = self
            .approx_error
            .plus(other.approx_error)?
            .plus(d_enc)?;
        let joules = self.spend.joules.plus(other.spend.joules)?;
        let floor = self.spend.floor.plus(other.spend.floor)?;
        if joules.lo() < floor.hi() {
            return Err(DiscretisationRefusal::MeasuredBelowLandauerFloor);
        }
        let info_bits = self.info_bits.plus(other.info_bits)?;
        let composition_defect = self
            .composition_defect
            .plus(other.composition_defect)?
            .plus(d_enc)?;
        Ok(Self {
            approx_error,
            spend: NestedSpend {
                joules,
                floor,
                provenance: meet_provenance(self.spend.provenance, other.spend.provenance),
            },
            info_bits,
            composition_defect,
        })
    }

    /// Order-free monoid addition (zero lax defect; used for F9 causal event ledgers).
    pub fn add_order_free(self, other: Self) -> Result<Self, DiscretisationRefusal> {
        self.compose_lax(other, 0.0, 0.0)
    }
}

/// Output of the costed lax discretisation functor `D_h` at resolution `h > 0`.
#[derive(Clone, Debug, PartialEq)]
pub struct LaxDiscretised<T> {
    /// Positive resolution parameter `h`.
    pub resolution_h: f64,
    /// Discretised value or candidate list.
    pub value: T,
    /// Certified resource and error grade.
    pub grade: DiscretisationGrade,
}

impl<T> LaxDiscretised<T> {
    /// Construct a discretised object at resolution `h > 0`.
    pub fn new(
        resolution_h: f64,
        value: T,
        grade: DiscretisationGrade,
    ) -> Result<Self, DiscretisationRefusal> {
        if !resolution_h.is_finite() || resolution_h <= 0.0 {
            return Err(DiscretisationRefusal::NonPositiveResolution);
        }
        Ok(Self {
            resolution_h,
            value,
            grade,
        })
    }
}

/// Compose two lax discretised steps with explicit composition defect and tolerance (law L4).
pub fn compose_lax<A, B, C, F>(
    first: &LaxDiscretised<A>,
    second: &LaxDiscretised<B>,
    combine: F,
    defect: f64,
    defect_tolerance: f64,
) -> Result<LaxDiscretised<C>, DiscretisationRefusal>
where
    F: FnOnce(&A, &B) -> C,
{
    let grade = first
        .grade
        .compose_lax(second.grade, defect, defect_tolerance)?;
    let resolution_h = first.resolution_h.max(second.resolution_h);
    LaxDiscretised::new(resolution_h, combine(&first.value, &second.value), grade)
}

/// Differential refinement witness (law L5: `unfold_lax.refinement_commutes_within_tolerance`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefinementWitness {
    /// Coarse resolution `h`.
    pub coarse_h: f64,
    /// Fine resolution `h_fine < h`.
    pub fine_h: f64,
    /// Observed discrepancy `|y_coarse - y_fine|`.
    pub discrepancy: f64,
    /// Summed tolerance `eps_coarse + eps_fine`.
    pub tolerance_sum: f64,
}

/// Check that refining `coarse` (`h`) to `fine` (`h_fine < h`) commutes within the summed
/// approximation-error tolerance chain (`|y_coarse - y_fine| <= eps_coarse + eps_fine`).
pub fn check_refinement(
    coarse: &LaxDiscretised<f64>,
    fine: &LaxDiscretised<f64>,
) -> Result<RefinementWitness, DiscretisationRefusal> {
    if !coarse.value.is_finite() || !fine.value.is_finite() {
        return Err(DiscretisationRefusal::InvalidNonNegativeQuantity);
    }
    if fine.resolution_h.partial_cmp(&coarse.resolution_h) != Some(core::cmp::Ordering::Less) {
        return Err(DiscretisationRefusal::NotARefinement);
    }
    let discrepancy =
        abs_diff_up(coarse.value, fine.value).ok_or(DiscretisationRefusal::InvalidNonNegativeQuantity)?;
    let tol_enc = coarse.grade.approx_error.plus(fine.grade.approx_error)?;
    let tolerance_sum = tol_enc.hi();
    if discrepancy > tolerance_sum {
        return Err(DiscretisationRefusal::RefinementToleranceExceeded {
            discrepancy,
            tolerance_sum,
        });
    }
    Ok(RefinementWitness {
        coarse_h: coarse.resolution_h,
        fine_h: fine.resolution_h,
        discrepancy,
        tolerance_sum,
    })
}

/// Check discretised Excitement descent (`unfold_lax.discretised_selection_descends`):
/// returns `true` iff the outward-rounded upper bound of `f_tgt + measured + approx_error`
/// lies strictly below `f_src` (sound over `ℝ` even when IEEE-754 `+` would round down).
#[must_use]
pub fn discretised_selection_descends(
    f_src: f64,
    f_tgt: f64,
    grade: &DiscretisationGrade,
) -> bool {
    if !f_src.is_finite() || !f_tgt.is_finite() {
        return false;
    }
    let Ok(cost) = grade.spend.joules.plus(grade.approx_error) else {
        return false;
    };
    let Some(lhs_hi) = add_up(f_tgt, cost.hi()) else {
        return false;
    };
    lhs_hi < f_src
}

/// One cell-local asynchronous variational event in a multi-rate causal ledger (F9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StampedCellEvent {
    /// Cell identifier.
    pub cell_id: u64,
    /// Per-cell causal time level (multi-rate clock).
    pub time_level: u64,
    /// Grade expended by this cell event.
    pub grade: DiscretisationGrade,
}

/// Order-free event ledger for multi-rate asynchronous variational integrators (F9,
/// `unfold_lax.event_ledger_order_free`).
///
/// Totals are computed by sorting on `(cell_id, time_level)` before folding, so any two linear
/// extensions of one causal partial order produce the exact same bit-for-bit [`DiscretisationGrade`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventLedger {
    events: Vec<StampedCellEvent>,
}

impl EventLedger {
    /// Create an empty ledger.
    #[must_use]
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    /// Record a stamped cell event.
    pub fn record(&mut self, event: StampedCellEvent) {
        self.events.push(event);
    }

    /// Number of recorded events.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether the ledger is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Compute the order-free total grade across all recorded cell events.
    pub fn total_grade(&self) -> Result<DiscretisationGrade, DiscretisationRefusal> {
        let mut sorted = self.events.clone();
        sorted.sort_by_key(|e| (e.cell_id, e.time_level));
        let mut acc = DiscretisationGrade::zero();
        for ev in sorted {
            acc = acc.add_order_free(ev.grade)?;
        }
        Ok(acc)
    }
}
