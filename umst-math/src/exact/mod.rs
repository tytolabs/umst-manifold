// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The exact-number kernel: one [`Rational`], one [`Enclosure`], one [`LnTwoEnclosure`] and one entry for floats,
//! [`Measured`].
//!
//! A result computed over the exact carrier is a value, identical on every target by construction (integer and
//! rational arithmetic has no rounding mode, no fused multiply-add and no library `ln`), so an int or float drift
//! between architectures cannot reach a decision, a gate or a digest that takes these types. A float enters only at
//! the edge, as a [`Measured`] value with its stated bound, and becomes an [`Enclosure`] only through
//! [`Measured::enclose`]. The endpoints of ln 2 and `k_B` are pinned from the umst-constants rows at compile time
//! (charter section 4: proof, constant source, runtime pin).
//!
//! Composes the exact-carrier proofs of umst-formal: `ExactRatFreeEnergy` (`executableCandEnergy_eq_candEnergy`,
//! `select_strictImprovement_exact_rat`: the executable free energy and the selection are exact over ℚ),
//! `PrimeSpectralGuidance` (`spectralFilter_deviation_le_l1`), `ExactAlgCoeffs`, `unfold.error_chain` (`mem_add`:
//! interval addition encloses sums) and `culture.meanLive_le_of_enclosure` (`log_two_mem_enclosure`: ln 2 lies in the
//! pinned enclosure). The laws of soundness under ×, monotone refinement and decision invariance are
//! EXACT-ENCLOSURE-LAWS-IN-FOUR-LANGUAGES.
//!
//! Re-exported, never copied, as `umst_math::local_gravity::{ExactRat, RatRefusal}`,
//! `umst_math::local_gravity::interval::{RatInterval, IntervalRefusal}`, `umst_model_core::{Rational, Interval,
//! ArithmeticRefusal, IntervalRefusal, Disagreement}`, `umst_algebra::interval_dominance::{RatInterval,
//! IntervalRefuse}` and `umst_algebra::ln_two::{LnTwoEnclosure, LnTwoRefuse}` (the enclosure at the algebra's `i64`
//! rational, `LnTwoEnclosure<Rat>`).

pub mod enclosure;
pub mod ln_two;
pub mod measured;
pub mod rational;

pub use enclosure::{Decision, Disagreement, Enclosure, EnclosureRefusal, SCALE};
pub use ln_two::{
    RationalEndpoint, LnTwoEnclosure, LnTwoRefuse, BOLTZMANN, BOLTZMANN_QUECTOJOULES_PER_KELVIN, LN_TWO_DERIVATION,
    LN_TWO_MAX_WIDTH_DEN, LN_TWO_SCALE, LN_TWO_TERMS,
};
pub use measured::{Measured, MeasuredRefusal};
pub use rational::{RatRefusal, Rational};
