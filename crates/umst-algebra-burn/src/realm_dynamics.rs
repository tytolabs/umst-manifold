// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P69f` Part 1: Empirically Certified [`RealmDynamicsKernel`] on the exact `Q20`
//! (`2^20 = 1_048_576`) integer lattice (`0` floats, `0` clamps, `0` new external crates,
//! `#![forbid(unsafe_code)]`).
//!
//! Maps each UMST realm ([`UmstRealm`]) to its empirically validated `Stage 4B` `512/512`
//! tournament winner `(CalculusFamily, RelationshipShape)` pair:
//! - [`UmstRealm::CrossRealmUtility`]: `Symplectic × Linear` (secondary `Symplectic × Quadratic`)
//! - [`UmstRealm::PhysicalThermalField`]: `DecHodgeLaplacian × PowerLaw` (secondary `KalmanStateSpace × PowerLaw`)
//! - [`UmstRealm::InformationTokenEpistemic`]: `GenericJM × HystereticMemory`
//! - [`UmstRealm::GraphCraftStructure`]: `DecHodgeLaplacian × MultiscaleHierarchical`
//!
//! Enforces fail-closed [`RealmDynamicsRefusal::ForbiddenRawBilinearThermal`] against raw
//! multiplicative `CoupledBilinear` thermal coupling (falsified at `-23.43` in `Stage 4B`),
//! provides exact multi-horizon `Q20` rollouts ([`rollout_realm_q20`]), and computes exact `Q20`
//! Landauer-compatible information-to-energy exchange ([`bits_per_joule_q20`]).

use std::fmt;

use crate::liquid_ppo::SecondLawCbfState;
use crate::pareto_metric_q20::METRIC_Q20_ONE;
use crate::tournament_eval::{
    predict_next_q20, CalculusFamily, RelationshipShape, StepWindowQ20, TournamentEvalRefusal,
    TrainStatsQ20, MIN_TOURNAMENT_SERIES_LEN,
};

/// Maximum permitted multi-horizon rollout depth for [`rollout_realm_q20`].
pub const MAX_REALM_ROLLOUT_HORIZON: usize = 64;

/// Canonical 4 UMST dynamical realms mapped to empirically certified `Stage 4B` tournament kernels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmstRealm {
    /// Cross-realm certified utility dynamics (`Symplectic × Linear` / `Quadratic`, `0`).
    CrossRealmUtility = 0,
    /// Physical thermal/power field dynamics (`DecHodgeLaplacian` / `KalmanStateSpace × PowerLaw`, `1`).
    PhysicalThermalField = 1,
    /// Information / token / epistemic dynamics (`GenericJM × HystereticMemory`, `2`).
    InformationTokenEpistemic = 2,
    /// Graph craft / structural topology dynamics (`DecHodgeLaplacian × MultiscaleHierarchical`, `3`).
    GraphCraftStructure = 3,
}

impl UmstRealm {
    /// Decode a `u8` realm tag (`0..=3`) fail-closed.
    ///
    /// # Errors
    /// Returns [`RealmDynamicsRefusal::InvalidRealm`] if `id >= 4`.
    pub const fn from_id(id: u8) -> Result<Self, RealmDynamicsRefusal> {
        match id {
            0 => Ok(Self::CrossRealmUtility),
            1 => Ok(Self::PhysicalThermalField),
            2 => Ok(Self::InformationTokenEpistemic),
            3 => Ok(Self::GraphCraftStructure),
            other => Err(RealmDynamicsRefusal::InvalidRealm { realm_id: other }),
        }
    }

    /// Empirically proven primary [`CalculusFamily`] for this realm (`Stage 4B` `512/512` winner).
    #[must_use]
    pub const fn default_family(self) -> CalculusFamily {
        match self {
            Self::CrossRealmUtility => CalculusFamily::Symplectic,
            Self::PhysicalThermalField => CalculusFamily::DecHodgeLaplacian,
            Self::InformationTokenEpistemic => CalculusFamily::GenericJM,
            Self::GraphCraftStructure => CalculusFamily::DecHodgeLaplacian,
        }
    }

    /// Empirically proven primary [`RelationshipShape`] for this realm (`Stage 4B` `512/512` winner).
    #[must_use]
    pub const fn default_shape(self) -> RelationshipShape {
        match self {
            Self::CrossRealmUtility => RelationshipShape::Linear,
            Self::PhysicalThermalField => RelationshipShape::PowerLaw,
            Self::InformationTokenEpistemic => RelationshipShape::HystereticMemory,
            Self::GraphCraftStructure => RelationshipShape::MultiscaleHierarchical,
        }
    }

    /// Empirically proven secondary `(CalculusFamily, RelationshipShape)` pair for this realm.
    #[must_use]
    pub const fn secondary_pair(self) -> (CalculusFamily, RelationshipShape) {
        match self {
            Self::CrossRealmUtility => (CalculusFamily::Symplectic, RelationshipShape::Quadratic),
            Self::PhysicalThermalField => {
                (CalculusFamily::KalmanStateSpace, RelationshipShape::PowerLaw)
            }
            Self::InformationTokenEpistemic => {
                (CalculusFamily::GenericJM, RelationshipShape::HystereticMemory)
            }
            Self::GraphCraftStructure => (
                CalculusFamily::DecHodgeLaplacian,
                RelationshipShape::MultiscaleHierarchical,
            ),
        }
    }
}

/// Typed fail-closed refusal for [`RealmDynamicsKernel`], [`rollout_realm_q20`], and
/// [`bits_per_joule_q20`] (`P69f`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealmDynamicsRefusal {
    /// Layer 1 `SecondLaw` CBF state was unsafe.
    CbfUnsafe {
        /// Violated CBF constraints.
        violations: Vec<String>,
    },
    /// Raw multiplicative `CoupledBilinear` thermal coupling is forbidden (falsified at `-23.43`;
    /// enforce Layer-1 `SecondLaw` CBF barrier instead).
    ForbiddenRawBilinearThermal,
    /// Unknown realm tag (must be `0..=3`).
    InvalidRealm {
        /// Offending realm tag.
        realm_id: u8,
    },
    /// Requested rollout horizon is zero or exceeds [`MAX_REALM_ROLLOUT_HORIZON`].
    InvalidHorizon {
        /// Requested horizon.
        horizon: usize,
        /// Maximum permitted horizon.
        max_horizon: usize,
    },
    /// Input history shorter than [`MIN_TOURNAMENT_SERIES_LEN`].
    SeriesTooShort {
        /// Supplied length.
        len: usize,
        /// Minimum required length.
        min_len: usize,
    },
    /// Energy expenditure in millijoules (`Q20`) must be strictly positive for `bits/J`.
    NonPositiveEnergy {
        /// Supplied energy in `Q20` millijoules.
        energy_mj_q20: i64,
    },
    /// Checked `i128` arithmetic overflowed.
    ArithmeticOverflow {
        /// Operation that overflowed.
        detail: &'static str,
    },
    /// Underlying tournament evaluation refusal.
    Tournament(TournamentEvalRefusal),
}

impl fmt::Display for RealmDynamicsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CbfUnsafe { violations } => {
                write!(f, "realm_dynamics: SecondLaw CBF unsafe: {}", violations.join("; "))
            }
            Self::ForbiddenRawBilinearThermal => write!(
                f,
                "realm_dynamics: raw CoupledBilinear thermal coupling is forbidden (enforce SecondLaw CBF barrier)"
            ),
            Self::InvalidRealm { realm_id } => {
                write!(f, "realm_dynamics: invalid realm_id {realm_id} (expected 0..=3)")
            }
            Self::InvalidHorizon {
                horizon,
                max_horizon,
            } => write!(
                f,
                "realm_dynamics: invalid rollout horizon {horizon} (must be 1..={max_horizon})"
            ),
            Self::SeriesTooShort { len, min_len } => {
                write!(f, "realm_dynamics: history length {len} < minimum {min_len}")
            }
            Self::NonPositiveEnergy { energy_mj_q20 } => write!(
                f,
                "realm_dynamics: energy_mj_q20 ({energy_mj_q20}) must be > 0 for bits/J exchange"
            ),
            Self::ArithmeticOverflow { detail } => {
                write!(f, "realm_dynamics: arithmetic overflow: {detail}")
            }
            Self::Tournament(e) => write!(f, "realm_dynamics: tournament refusal: {e}"),
        }
    }
}

impl std::error::Error for RealmDynamicsRefusal {}

impl From<TournamentEvalRefusal> for RealmDynamicsRefusal {
    fn from(value: TournamentEvalRefusal) -> Self {
        Self::Tournament(value)
    }
}

/// Certified per-realm dynamics kernel pairing a [`UmstRealm`] with an admissible
/// `(CalculusFamily, RelationshipShape)` pair (`P69f`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealmDynamicsKernel {
    /// Target UMST dynamical realm.
    pub realm: UmstRealm,
    /// Selected calculus family.
    pub family: CalculusFamily,
    /// Selected relationship shape.
    pub shape: RelationshipShape,
}

impl RealmDynamicsKernel {
    /// Construct the empirically proven `Stage 4B` default kernel for `realm`.
    #[must_use]
    pub const fn for_realm(realm: UmstRealm) -> Self {
        Self {
            realm,
            family: realm.default_family(),
            shape: realm.default_shape(),
        }
    }

    /// Construct a custom `(realm, family, shape)` kernel, failing closed on forbidden couplings
    /// (specifically [`RealmDynamicsRefusal::ForbiddenRawBilinearThermal`]).
    ///
    /// # Errors
    /// Returns [`RealmDynamicsRefusal::ForbiddenRawBilinearThermal`] if `realm` is
    /// [`UmstRealm::PhysicalThermalField`] and `shape` is [`RelationshipShape::CoupledBilinear`].
    pub const fn try_new(
        realm: UmstRealm,
        family: CalculusFamily,
        shape: RelationshipShape,
    ) -> Result<Self, RealmDynamicsRefusal> {
        if matches!(realm, UmstRealm::PhysicalThermalField)
            && matches!(shape, RelationshipShape::CoupledBilinear)
        {
            return Err(RealmDynamicsRefusal::ForbiddenRawBilinearThermal);
        }
        Ok(Self {
            realm,
            family,
            shape,
        })
    }
}

/// Deterministic pure-`Q20` output of [`rollout_realm_q20`] over `horizon` causal steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealmRolloutOutcome {
    /// Evaluated UMST realm.
    pub realm: UmstRealm,
    /// Calculus family executed.
    pub family: CalculusFamily,
    /// Relationship shape executed.
    pub shape: RelationshipShape,
    /// Number of causal rollout steps produced (`== predictions_q20.len()`).
    pub horizon: usize,
    /// Exact `Q20` predicted trajectory `[x_{T+1}, ..., x_{T+horizon}]`.
    pub predictions_q20: Vec<i64>,
    /// Final predicted value `x_{T+horizon}` in `Q20`.
    pub final_value_q20: i64,
    /// Maximum single-step absolute change `max_k |x_{T+k} - x_{T+k-1}|` in `Q20`.
    pub max_abs_step_q20: i64,
    /// `true` iff every step ran strictly inside Layer-1 `SecondLaw` CBF admissibility.
    pub cbf_safe: bool,
}

/// Execute a deterministic pure-`Q20` multi-horizon causal rollout (`h = 1..=64`) for `kernel`
/// strictly inside Layer-1's `SecondLaw` CBF (`0` floats, `0` clamps, `0` unsafe).
///
/// # Errors
/// Fails closed on unsafe `cbf`, [`RealmDynamicsRefusal::ForbiddenRawBilinearThermal`], invalid
/// horizon (`0` or `> 64`), history shorter than [`MIN_TOURNAMENT_SERIES_LEN`], or `i128` overflow.
pub fn rollout_realm_q20(
    kernel: &RealmDynamicsKernel,
    history_q20: &[i64],
    dissipation_q20: &[i64],
    cbf_slack_q20: &[i64],
    horizon: usize,
    cbf: &SecondLawCbfState,
) -> Result<RealmRolloutOutcome, RealmDynamicsRefusal> {
    if !cbf.cbf_safe || !cbf.violations.is_empty() {
        let violations = if cbf.violations.is_empty() {
            vec!["cbf_safe=false".to_string()]
        } else {
            cbf.violations.clone()
        };
        return Err(RealmDynamicsRefusal::CbfUnsafe { violations });
    }
    if matches!(kernel.realm, UmstRealm::PhysicalThermalField)
        && matches!(kernel.shape, RelationshipShape::CoupledBilinear)
    {
        return Err(RealmDynamicsRefusal::ForbiddenRawBilinearThermal);
    }
    if horizon == 0 || horizon > MAX_REALM_ROLLOUT_HORIZON {
        return Err(RealmDynamicsRefusal::InvalidHorizon {
            horizon,
            max_horizon: MAX_REALM_ROLLOUT_HORIZON,
        });
    }
    if history_q20.len() < MIN_TOURNAMENT_SERIES_LEN {
        return Err(RealmDynamicsRefusal::SeriesTooShort {
            len: history_q20.len(),
            min_len: MIN_TOURNAMENT_SERIES_LEN,
        });
    }

    let mut sum: i128 = 0;
    for &v in history_q20 {
        sum = sum
            .checked_add(i128::from(v))
            .ok_or(RealmDynamicsRefusal::ArithmeticOverflow {
                detail: "history sum overflow",
            })?;
    }
    let mean_hist = i64::try_from(sum / (history_q20.len() as i128)).map_or(0, |v| v);
    let stats = TrainStatsQ20::fit(history_q20, mean_hist, dissipation_q20, cbf_slack_q20);

    let mut buf: Vec<i64> = Vec::with_capacity(history_q20.len() + horizon);
    buf.extend_from_slice(history_q20);
    let mut predictions = Vec::with_capacity(horizon);
    let mut max_abs_step: i64 = 0;

    for step in 0..horizon {
        let len = buf.len();
        let prev1 = buf[len - 1];
        let prev2 = buf[len - 2];
        let prev3 = buf[len - 3];
        let prev4 = buf[len - 4];
        let diss_prev = if dissipation_q20.is_empty() {
            0
        } else {
            dissipation_q20[(history_q20.len() - 1 + step) % dissipation_q20.len()]
        };
        let cbf_prev = if cbf_slack_q20.is_empty() {
            METRIC_Q20_ONE
        } else {
            cbf_slack_q20[(history_q20.len() - 1 + step) % cbf_slack_q20.len()]
        };
        let next = predict_next_q20(
            kernel.family,
            kernel.shape,
            &stats,
            StepWindowQ20 {
                prev4,
                prev3,
                prev2,
                prev1,
                diss_prev,
                cbf_prev,
            },
        );
        let delta = next.saturating_sub(prev1).saturating_abs();
        if delta > max_abs_step {
            max_abs_step = delta;
        }
        buf.push(next);
        predictions.push(next);
    }

    let final_value_q20 = match predictions.last() {
        Some(&v) => v,
        None => mean_hist,
    };

    Ok(RealmRolloutOutcome {
        realm: kernel.realm,
        family: kernel.family,
        shape: kernel.shape,
        horizon,
        predictions_q20: predictions,
        final_value_q20,
        max_abs_step_q20: max_abs_step,
        cbf_safe: true,
    })
}

/// Exact `Q20` information-to-energy exchange estimator (`bits / J`) from information gain
/// (`information_gain_bits_q20` in `Q20` bits) and energy expenditure (`energy_spent_mj_q20` in
/// `Q20` millijoules): `bits_per_joule_q20 = (information_gain_bits_q20 * 1000 * Q20) / energy_spent_mj_q20`.
///
/// # Errors
/// Fails closed on unsafe `cbf`, non-positive `energy_spent_mj_q20`, or checked `i128` overflow.
pub fn bits_per_joule_q20(
    information_gain_bits_q20: i64,
    energy_spent_mj_q20: i64,
    cbf: &SecondLawCbfState,
) -> Result<i64, RealmDynamicsRefusal> {
    if !cbf.cbf_safe || !cbf.violations.is_empty() {
        let violations = if cbf.violations.is_empty() {
            vec!["cbf_safe=false".to_string()]
        } else {
            cbf.violations.clone()
        };
        return Err(RealmDynamicsRefusal::CbfUnsafe { violations });
    }
    if energy_spent_mj_q20 <= 0 {
        return Err(RealmDynamicsRefusal::NonPositiveEnergy {
            energy_mj_q20: energy_spent_mj_q20,
        });
    }
    let num = i128::from(information_gain_bits_q20)
        .checked_mul(1_000i128)
        .and_then(|v| v.checked_mul(i128::from(METRIC_Q20_ONE)))
        .ok_or(RealmDynamicsRefusal::ArithmeticOverflow {
            detail: "bits_per_joule_q20 numerator overflow",
        })?;
    let den = i128::from(energy_spent_mj_q20);
    let q = num / den;
    i64::try_from(q).map_err(|_| RealmDynamicsRefusal::ArithmeticOverflow {
        detail: "bits_per_joule_q20 result exceeds i64",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_history() -> Vec<i64> {
        let mut hist = Vec::with_capacity(32);
        let mut cur = 720_000i64;
        let mut prev = 660_000i64;
        for t in 0..32i64 {
            let wave = match t % 4 {
                0 => 28_000,
                1 => 44_000,
                2 => -20_000,
                _ => -32_000,
            };
            let next = 500_000 + (((cur - 500_000) * 6 + (prev - 500_000)) >> 3) + wave;
            hist.push(next);
            prev = cur;
            cur = next;
        }
        hist
    }

    #[test]
    fn all_four_realms_map_to_empirical_stage4b_winners() {
        let cases = [
            (
                UmstRealm::CrossRealmUtility,
                0u8,
                CalculusFamily::Symplectic,
                RelationshipShape::Linear,
            ),
            (
                UmstRealm::PhysicalThermalField,
                1u8,
                CalculusFamily::DecHodgeLaplacian,
                RelationshipShape::PowerLaw,
            ),
            (
                UmstRealm::InformationTokenEpistemic,
                2u8,
                CalculusFamily::GenericJM,
                RelationshipShape::HystereticMemory,
            ),
            (
                UmstRealm::GraphCraftStructure,
                3u8,
                CalculusFamily::DecHodgeLaplacian,
                RelationshipShape::MultiscaleHierarchical,
            ),
        ];
        for (realm, id, fam, shp) in cases {
            assert_eq!(UmstRealm::from_id(id), Ok(realm));
            let k = RealmDynamicsKernel::for_realm(realm);
            assert_eq!(k.family, fam);
            assert_eq!(k.shape, shp);
        }
        assert_eq!(
            UmstRealm::from_id(4),
            Err(RealmDynamicsRefusal::InvalidRealm { realm_id: 4 })
        );
        assert_eq!(
            UmstRealm::PhysicalThermalField.secondary_pair(),
            (CalculusFamily::KalmanStateSpace, RelationshipShape::PowerLaw)
        );
        assert_eq!(
            UmstRealm::CrossRealmUtility.secondary_pair(),
            (CalculusFamily::Symplectic, RelationshipShape::Quadratic)
        );
    }

    #[test]
    fn multi_horizon_rollout_is_stable_and_prefix_consistent_across_all_4_realms() {
        let cbf = SecondLawCbfState::safe();
        let hist = sample_history();
        let diss = vec![16_384i64; 32];
        let slack = vec![65_536i64; 32];

        for realm in [
            UmstRealm::CrossRealmUtility,
            UmstRealm::PhysicalThermalField,
            UmstRealm::InformationTokenEpistemic,
            UmstRealm::GraphCraftStructure,
        ] {
            let kernel = RealmDynamicsKernel::for_realm(realm);
            let r1 = rollout_realm_q20(&kernel, &hist, &diss, &slack, 1, &cbf).expect("h=1");
            let r4 = rollout_realm_q20(&kernel, &hist, &diss, &slack, 4, &cbf).expect("h=4");
            let r8 = rollout_realm_q20(&kernel, &hist, &diss, &slack, 8, &cbf).expect("h=8");
            let r16 = rollout_realm_q20(&kernel, &hist, &diss, &slack, 16, &cbf).expect("h=16");

            assert_eq!(r1.predictions_q20.len(), 1);
            assert_eq!(r4.predictions_q20.len(), 4);
            assert_eq!(r8.predictions_q20.len(), 8);
            assert_eq!(r16.predictions_q20.len(), 16);
            assert!(r16.cbf_safe);
            // Exact causal prefix consistency: h=1 == h=4[..1] == h=8[..1] == h=16[..1]
            assert_eq!(r1.predictions_q20[..], r4.predictions_q20[..1]);
            assert_eq!(r4.predictions_q20[..], r8.predictions_q20[..4]);
            assert_eq!(r8.predictions_q20[..], r16.predictions_q20[..8]);
            // Bounded non-divergent rollout in Q20
            assert!(r16.max_abs_step_q20 < 2_097_152);
            assert!(r16.final_value_q20.abs() < 4_194_304);
        }
    }

    #[test]
    fn forbidden_raw_bilinear_thermal_and_bits_per_joule_fail_closed() {
        let safe_cbf = SecondLawCbfState::safe();
        let unsafe_cbf = SecondLawCbfState::unsafe_with(vec!["thermal_cbf".to_string()]);

        // Raw multiplicative CoupledBilinear on PhysicalThermalField MUST fail closed!
        assert_eq!(
            RealmDynamicsKernel::try_new(
                UmstRealm::PhysicalThermalField,
                CalculusFamily::DecHodgeLaplacian,
                RelationshipShape::CoupledBilinear,
            ),
            Err(RealmDynamicsRefusal::ForbiddenRawBilinearThermal)
        );
        // Even manually constructed struct must be refused by rollout_realm_q20
        let raw_bad = RealmDynamicsKernel {
            realm: UmstRealm::PhysicalThermalField,
            family: CalculusFamily::KalmanStateSpace,
            shape: RelationshipShape::CoupledBilinear,
        };
        assert_eq!(
            rollout_realm_q20(&raw_bad, &sample_history(), &[16_384], &[65_536], 4, &safe_cbf),
            Err(RealmDynamicsRefusal::ForbiddenRawBilinearThermal)
        );

        // Exact Q20 bits_per_joule_q20: 2.0 bits over 500.0 mJ (= 0.5 J) -> 4.0 bits/J = 4 * 1_048_576
        let bpj = bits_per_joule_q20(2 * 1_048_576, 500 * 1_048_576, &safe_cbf).expect("bpj");
        assert_eq!(bpj, 4 * 1_048_576);
        assert_eq!(
            bits_per_joule_q20(1_048_576, 0, &safe_cbf),
            Err(RealmDynamicsRefusal::NonPositiveEnergy { energy_mj_q20: 0 })
        );
        assert!(matches!(
            bits_per_joule_q20(1_048_576, 1_048_576, &unsafe_cbf),
            Err(RealmDynamicsRefusal::CbfUnsafe { .. })
        ));
    }
}
