// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Thermodynamic control barrier function (CBF) for PPO / [`ManifoldGateway`] admissibility.
//!
//! **Honest status:** scalar + tensor barrier bookkeeping is measured — not physics GREEN,
//! not `PRODUCTION_WIRED`, not `MASTER_RETICK`. Gate-layer aliases live in [`crate::gate::cbf`];
//! volumetric CD proxies bridge via [`crate::gate::cbf_bridge`].
//!
//! **Witness:** `cargo test -p umst-manifold cbf` · cell `W29-005-CBF`.

use burn::tensor::{backend::Backend, Tensor};
use num_traits::ToPrimitive;

pub use crate::core::error_boundary::CbfReject;

/// W29 deepen cell id — honest barrier slice only.
pub const CBF_CELL_ID: &str = "W29-005-CBF";

/// Honest posture tag — tests deepen only; no GREEN invent (`MASTER_RETICK=no`).
pub const CBF_POSTURE_TAG: &str = "honest-cbf-barrier-only";

/// PHY-001 morphism id @ AI manifold CBF band.
pub const CBF_BARRIER_MORPHISM_ID: &str = "thermodynamic_cbf_landauer_cd_barrier";

/// Conservative cushion on the Landauer branch inside [`ThermodynamicCBF::verify_tensor_update`].
pub const LANDAUER_MARGIN_FACTOR: f64 = 1.05;

/// Honest physics posture — barrier computes; continuum lift deferred.
pub const CBF_PHYSICS_GREEN: bool = false;

/// Production wiring at trait / cartridge seam — deferred beyond W29 slice.
pub const CBF_PRODUCTION_WIRED: bool = false;

/// Control Barrier Function (CBF) for Thermodynamic Admissibility.
/// This enforces the Clausius-Duhem inequality and Landauer erasure costs.
///
/// It acts as a Natural Transformation between the Topology State and the physical
/// limits defined by global thermodynamic bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct ThermodynamicCBF {
    /// Local temperature of the physical system (Kelvin)
    pub temperature_k: f64,
    /// Available energy budget for the PPO agent, sourced from the external thermodynamic budget source.
    pub available_credit_joules: f64,
    /// Converts the **batch sum** of integrated dissipation `d_int` (cartridge-native `f32` units from
    /// [`PhysicalResult::dissipation`](crate::core::traits::PhysicalResult::dissipation) reductions)
    /// into additional joule-equivalent entropy production for the Clausius–Duhem check in
    /// [`Self::verify_tensor_update`]. Defaults to `1.0` (identity bridge); set per cartridge when
    /// dissipation is calibrated to SI. See `docs/DISSIPATION_CBF_AUDIT.md`.
    pub k_phys_dint_to_joules: f64,
}

/// Honest slice posture — barrier evaluators landed, physics GREEN refused.
#[must_use]
pub const fn cbf_posture_is_honest() -> bool {
    !CBF_PHYSICS_GREEN && !CBF_PRODUCTION_WIRED
}

/// W29 honest posture bundle — evaluators landed, physics GREEN refused.
#[must_use]
pub const fn cbf_w29_honest_posture_bundle() -> bool {
    cbf_posture_is_honest() && !CBF_PHYSICS_GREEN && !CBF_PRODUCTION_WIRED
}

/// Whether the CBF barrier morphism is pinned @ HEAD (identity clamp + Landauer margin semantics).
#[must_use]
pub fn cbf_barrier_morphism_pinned() -> bool {
    CBF_BARRIER_MORPHISM_ID == "thermodynamic_cbf_landauer_cd_barrier"
        && CBF_POSTURE_TAG == "honest-cbf-barrier-only"
        && CBF_CELL_ID == "W29-005-CBF"
        && (LANDAUER_MARGIN_FACTOR - 1.05).abs() < f64::EPSILON
}

impl ThermodynamicCBF {
    pub fn new(temperature_k: f64, initial_credit_joules: f64) -> Self {
        Self {
            temperature_k,
            available_credit_joules: initial_credit_joules,
            k_phys_dint_to_joules: 1.0,
        }
    }

    /// Calculates the Landauer erasure cost required to resolve `bits_of_uncertainty`.
    /// Cost = k_B * T * ln(2) * N_bits
    pub fn calculate_landauer_cost(&self, bits_of_uncertainty: f64) -> f64 {
        crate::constants::landauer_bit_energy_joules(self.temperature_k) * bits_of_uncertainty
    }

    /// Evaluates if a proposed topology update from the RL agent is thermodynamically permissible.
    ///
    /// # Arguments
    /// * `entropy_production_joules` - The macroscopic entropy produced by the material state transition.
    /// * `bits_resolved` - The mutual information gained by the PPO agent choosing this topology mutation.
    ///
    /// # Returns
    /// * `Ok(cost_in_joules)` if the agent has enough energy credit and the transition satisfies Clausius-Duhem.
    /// * `Err` if the agent attempts an unphysical or unfunded topological change.
    pub fn verify_and_deduct_update(
        &mut self,
        entropy_production_joules: f64,
        bits_resolved: f64,
    ) -> Result<f64, CbfReject> {
        // 0. A non-finite input would pass every `<` comparison below and poison the credit pool.
        let erasure_cost = self.calculate_landauer_cost(bits_resolved);
        for (what, value) in [
            ("entropy production", entropy_production_joules),
            ("bits resolved", bits_resolved),
            ("erasure cost", erasure_cost),
            ("available credit", self.available_credit_joules),
        ] {
            if !value.is_finite() {
                return Err(CbfReject::LegacyDetail {
                    detail: format!("non-finite {what}"),
                });
            }
        }

        // 1. The minimum thermodynamic cost of this computation is `erasure_cost`.

        // 2. Check Global Thermodynamic Limits (Economic/Computational Bound)

        if erasure_cost > self.available_credit_joules {
            return Err(CbfReject::InsufficientGlobalEnergyCredit {
                required_j: erasure_cost,
                available_j: self.available_credit_joules,
            });
        }

        // 3. Clausius-Duhem Inequality (Physical Bound)
        // The physical entropy produced must be strictly non-negative when accounting for Landauer erasure.
        let generalized_entropy = entropy_production_joules - erasure_cost;
        if generalized_entropy < 0.0 {
            return Err(CbfReject::ClausiusDuhemViolation {
                generalized_entropy,
            });
        }

        // 4. Deduct the exact erasure cost from the agent's energy pool
        self.available_credit_joules -= erasure_cost;

        Ok(erasure_cost)
    }

    /// Processes a full batch gradient step to ensure gradient descent directions
    /// do not push the topology into a physically invalid state.
    ///
    /// **Scalar / host barrier:** sums `info_gain` and **`d_int`** then performs deliberate
    /// `.into_scalar()` syncs for the [`crate::ai::ppo::ManifoldGateway`] stack — total resolved bits
    /// and batch-summed dissipation become `f64` for Landauer cost, material entropy bookkeeping, and
    /// credit deduction. Prefer keeping other solver paths free of per-iteration `.into_scalar()` unless
    /// a kernel truly needs a host scalar for control flow.
    pub fn verify_tensor_update<B: Backend>(
        &mut self,
        d_int: Tensor<B, 1>,
        info_gain: Tensor<B, 1>,
    ) -> Result<f64, CbfReject> {
        self.verify_tensor_update_typed(d_int, info_gain)
            .map_err(CbfReject::from)
    }

    /// Same check as [`Self::verify_tensor_update`] with the refusal kept as its own type: each
    /// cell of `d_int` and `info_gain` is read through a checked conversion, a cell whose
    /// dissipation is negative (the passive route requires φ ≥ 0, so a negative value violates
    /// Clausius–Duhem) or whose reading does not convert to a finite `f64` is a refusal naming the
    /// cell, and no credit is debited on any refusal.
    pub fn verify_tensor_update_typed<B: Backend>(
        &mut self,
        d_int: Tensor<B, 1>,
        info_gain: Tensor<B, 1>,
    ) -> Result<f64, TensorUpdateRefusal> {
        let dissipation_cells = read_cells(d_int, ReadingChannel::Dissipation)?;
        let information_cells = read_cells(info_gain, ReadingChannel::InformationGain)?;

        if let Some((cell, value)) = dissipation_cell_verdicts(&dissipation_cells)
            .into_iter()
            .enumerate()
            .find_map(|(cell, v)| match v {
                DissipationVerdict::Negative { value } => Some((cell, value)),
                DissipationVerdict::Admissible => None,
            })
        {
            return Err(TensorUpdateRefusal::NegativeDissipation {
                cell,
                joules_per_unit: value,
            });
        }

        let total_bits_resolved = finite_sum(&information_cells, ReadingChannel::InformationGain)?;
        let d_sum = finite_sum(&dissipation_cells, ReadingChannel::Dissipation)?;
        let dissipation_entropy_joules = self.k_phys_dint_to_joules * d_sum;
        if !dissipation_entropy_joules.is_finite() {
            return Err(TensorUpdateRefusal::NonFinite {
                what: "dissipation entropy in joules",
            });
        }

        // Landauer floor (informational branch) plus irreversible material entropy from `d_int`.
        // The margin remains a small conservative cushion on the Landauer term alone.
        let landauer_floor =
            self.calculate_landauer_cost(total_bits_resolved) * LANDAUER_MARGIN_FACTOR;
        let entropy_production = landauer_floor + dissipation_entropy_joules;

        self.verify_and_deduct_update(entropy_production, total_bits_resolved)
            .map_err(TensorUpdateRefusal::Barrier)
    }
}

/// Which tensor channel a reading came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingChannel {
    /// Integrated dissipation `d_int` per cell.
    Dissipation,
    /// Mutual information gained per batch element, in bits.
    InformationGain,
}

/// Verdict on one cell of integrated dissipation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DissipationVerdict {
    /// Finite and non-negative, so φ ≥ 0 holds for the cell.
    Admissible,
    /// Negative, so the cell violates the passive route.
    Negative { value: f64 },
}

/// Typed refusal of a tensor update, kept distinct from [`CbfReject`] until that enum names
/// non-finite readings.
#[derive(Debug, Clone, PartialEq)]
pub enum TensorUpdateRefusal {
    /// A cell did not convert to a finite `f64`.
    NonFiniteReading {
        channel: ReadingChannel,
        cell: usize,
    },
    /// A batch sum or a product with the dissipation bridge left the finite range.
    NonFinite { what: &'static str },
    /// A cell carries negative dissipation.
    NegativeDissipation { cell: usize, joules_per_unit: f64 },
    /// The scalar barrier refused.
    Barrier(CbfReject),
}

impl From<TensorUpdateRefusal> for CbfReject {
    fn from(refusal: TensorUpdateRefusal) -> Self {
        match refusal {
            TensorUpdateRefusal::Barrier(reject) => reject,
            TensorUpdateRefusal::NegativeDissipation {
                joules_per_unit, ..
            } => CbfReject::ClausiusDuhemViolation {
                generalized_entropy: joules_per_unit,
            },
            TensorUpdateRefusal::NonFiniteReading { channel, cell } => CbfReject::LegacyDetail {
                detail: format!("non-finite {channel:?} reading at cell {cell}"),
            },
            TensorUpdateRefusal::NonFinite { what } => CbfReject::LegacyDetail {
                detail: format!("non-finite {what}"),
            },
        }
    }
}

/// Verdict per cell of integrated dissipation.
#[must_use]
pub fn dissipation_cell_verdicts(cells: &[f64]) -> Vec<DissipationVerdict> {
    cells
        .iter()
        .map(|&value| {
            if value < 0.0 {
                DissipationVerdict::Negative { value }
            } else {
                DissipationVerdict::Admissible
            }
        })
        .collect()
}

fn read_cells<B: Backend>(
    tensor: Tensor<B, 1>,
    channel: ReadingChannel,
) -> Result<Vec<f64>, TensorUpdateRefusal> {
    tensor
        .into_data()
        .value
        .iter()
        .enumerate()
        .map(|(cell, v)| {
            v.to_f64()
                .filter(|x| x.is_finite())
                .ok_or(TensorUpdateRefusal::NonFiniteReading { channel, cell })
        })
        .collect()
}

fn finite_sum(cells: &[f64], channel: ReadingChannel) -> Result<f64, TensorUpdateRefusal> {
    let sum: f64 = cells.iter().sum();
    if sum.is_finite() {
        Ok(sum)
    } else {
        Err(TensorUpdateRefusal::NonFinite {
            what: match channel {
                ReadingChannel::Dissipation => "dissipation batch sum",
                ReadingChannel::InformationGain => "information gain batch sum",
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use burn::tensor::Tensor;
    use burn_ndarray::{NdArray, NdArrayDevice};

    type B = NdArray<f32>;

    use crate::constants::AMBIENT_REFERENCE_TEMPERATURE_K as TEMP_K;
    const CREDIT_J: f64 = 1.0e-9_f64;

    #[test]
    fn cbf_posture_is_honest_witness() {
        assert!(cbf_posture_is_honest());
    }

    #[test]
    fn cbf_w29_honest_posture_bundle_holds() {
        assert!(cbf_w29_honest_posture_bundle());
        assert_eq!(CBF_CELL_ID, "W29-005-CBF");
    }

    #[test]
    fn cbf_barrier_morphism_pinned_at_head() {
        assert!(cbf_barrier_morphism_pinned());
        assert_eq!(
            CBF_BARRIER_MORPHISM_ID,
            "thermodynamic_cbf_landauer_cd_barrier"
        );
    }

    #[test]
    fn cbf_posture_tag_honest_not_green() {
        assert!(CBF_POSTURE_TAG.contains("honest"));
        assert!(!CBF_POSTURE_TAG.to_ascii_lowercase().contains("green"));
        assert!(!CBF_POSTURE_TAG.to_ascii_lowercase().contains("production"));
    }

    #[test]
    fn cbf_landauer_margin_factor_matches_tensor_shim() {
        assert_relative_eq!(
            LANDAUER_MARGIN_FACTOR,
            1.05,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64
        );
    }

    #[test]
    fn cbf_new_defaults_k_phys_unity_bridge() {
        let cbf = ThermodynamicCBF::new(TEMP_K, CREDIT_J);
        assert_relative_eq!(
            cbf.k_phys_dint_to_joules,
            1.0,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64
        );
        assert_relative_eq!(
            cbf.temperature_k,
            TEMP_K,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64
        );
        assert_relative_eq!(
            cbf.available_credit_joules,
            CREDIT_J,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64
        );
    }

    #[test]
    fn cbf_verify_and_deduct_debits_credit_on_admissible_step() {
        let mut cbf = ThermodynamicCBF::new(TEMP_K, CREDIT_J);
        let bits = 2.0_f64;
        let erasure = cbf.calculate_landauer_cost(bits);
        let cost = cbf
            .verify_and_deduct_update(erasure, bits)
            .expect("admissible scalar step must debit credit");
        assert_relative_eq!(
            cost,
            erasure,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64,
            max_relative = umst_math::numeric_tolerance::APPROX_MAX_RELATIVE_DEFAULT
        );
        assert_relative_eq!(
            cbf.available_credit_joules,
            CREDIT_J - erasure,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64,
            max_relative = umst_math::numeric_tolerance::APPROX_MAX_RELATIVE_DEFAULT
        );
    }

    #[test]
    fn cbf_rejects_insufficient_global_energy_credit() {
        let mut cbf = ThermodynamicCBF::new(TEMP_K, 0.0);
        let bits = 1.0_f64;
        let err = cbf
            .verify_and_deduct_update(0.0, bits)
            .expect_err("zero credit must reject positive bit resolution");
        assert!(matches!(
            err,
            CbfReject::InsufficientGlobalEnergyCredit { .. }
        ));
    }

    #[test]
    fn cbf_rejects_clausius_duhem_violation() {
        let mut cbf = ThermodynamicCBF::new(TEMP_K, CREDIT_J);
        let bits = 1.0_f64;
        let erasure = cbf.calculate_landauer_cost(bits);
        let err = cbf
            .verify_and_deduct_update(erasure * 0.5, bits)
            .expect_err("entropy below Landauer floor must violate CD");
        assert!(matches!(err, CbfReject::ClausiusDuhemViolation { .. }));
    }

    #[test]
    fn cbf_scalar_cd_boundary_is_admissible() {
        let mut cbf = ThermodynamicCBF::new(TEMP_K, CREDIT_J);
        let bits = 1.0_f64;
        let erasure = cbf.calculate_landauer_cost(bits);
        cbf.verify_and_deduct_update(erasure, bits)
            .expect("entropy == erasure must sit on CD boundary");
    }

    #[test]
    fn cbf_verify_tensor_update_zero_bits_admits() {
        let dev = NdArrayDevice::default();
        let mut cbf = ThermodynamicCBF::new(TEMP_K, 1.0e-12_f64);
        cbf.k_phys_dint_to_joules = 1.0;
        let d_int = Tensor::<B, 1>::from_floats([0.0_f32], &dev);
        let info_gain = Tensor::<B, 1>::from_floats([0.0_f32], &dev);
        cbf.verify_tensor_update(d_int, info_gain)
            .expect("zero info gain and zero dissipation must admit");
    }

    #[test]
    fn cbf_verify_tensor_update_refuses_negative_d_int() {
        let dev = NdArrayDevice::default();
        let mut cbf = ThermodynamicCBF::new(TEMP_K, 1.0e-12_f64);
        cbf.k_phys_dint_to_joules = 1.0;
        let d_int = Tensor::<B, 1>::from_floats([-1.0e6_f32], &dev);
        let info_gain = Tensor::<B, 1>::from_floats([0.0_f32], &dev);
        let err = cbf
            .verify_tensor_update(d_int, info_gain)
            .expect_err("negative d_int violates Clausius-Duhem and is refused");
        assert!(matches!(err, CbfReject::ClausiusDuhemViolation { .. }));
    }

    #[test]
    fn cbf_tensor_batch_sums_info_gain_elements() {
        let dev = NdArrayDevice::default();
        let mut cbf = ThermodynamicCBF::new(TEMP_K, CREDIT_J);
        let d_int = Tensor::<B, 1>::from_floats([0.0_f32, 0.0_f32], &dev);
        let info_gain = Tensor::<B, 1>::from_floats([1.0_f32, 3.0_f32], &dev);
        let total_bits = 4.0_f64;
        let expected_debit = cbf.calculate_landauer_cost(total_bits);
        let cost = cbf
            .verify_tensor_update(d_int, info_gain)
            .expect("batch sum of info_gain must admit");
        assert_relative_eq!(
            cost,
            expected_debit,
            epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64,
            max_relative = umst_math::numeric_tolerance::APPROX_MAX_RELATIVE_DEFAULT
        );
    }

    #[test]
    fn cbf_tensor_rejects_insufficient_global_credit() {
        let dev = NdArrayDevice::default();
        let mut cbf = ThermodynamicCBF::new(TEMP_K, 0.0);
        let d_int = Tensor::<B, 1>::from_floats([0.0_f32], &dev);
        let info_gain = Tensor::<B, 1>::from_floats([2.0_f32], &dev);
        let err = cbf
            .verify_tensor_update(d_int, info_gain)
            .expect_err("positive batch info_gain with zero credit must reject");
        assert!(matches!(
            err,
            CbfReject::InsufficientGlobalEnergyCredit { .. }
        ));
    }

    #[test]
    fn cbf_tensor_negative_info_gain_rejects_clausius_duhem() {
        let dev = NdArrayDevice::default();
        let mut cbf = ThermodynamicCBF::new(TEMP_K, CREDIT_J);
        let d_int = Tensor::<B, 1>::from_floats([0.0_f32], &dev);
        let info_gain = Tensor::<B, 1>::from_floats([-1.0_f32], &dev);
        let err = cbf
            .verify_tensor_update(d_int, info_gain)
            .expect_err("negative batch info_gain must violate CD through tensor shim");
        assert!(matches!(err, CbfReject::ClausiusDuhemViolation { .. }));
    }

    #[test]
    fn cbf_reject_insufficient_credit_carries_required_and_available() {
        let mut cbf = ThermodynamicCBF::new(TEMP_K, 1.0e-20_f64);
        let bits = 8.0_f64;
        let required = cbf.calculate_landauer_cost(bits);
        let err = cbf
            .verify_and_deduct_update(0.0, bits)
            .expect_err("credit below Landauer floor must report joules");
        match err {
            CbfReject::InsufficientGlobalEnergyCredit {
                required_j,
                available_j,
            } => {
                assert_relative_eq!(
                    required_j,
                    required,
                    epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64,
                    max_relative = umst_math::numeric_tolerance::APPROX_MAX_RELATIVE_DEFAULT
                );
                assert_relative_eq!(
                    available_j,
                    1.0e-20_f64,
                    epsilon = umst_math::numeric_tolerance::APPROX_EPSILON_F64,
                    max_relative = umst_math::numeric_tolerance::APPROX_MAX_RELATIVE_DEFAULT
                );
            }
            other => panic!("expected InsufficientGlobalEnergyCredit, got {other:?}"),
        }
    }
}
