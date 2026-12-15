// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `P49`: Unified Layer 2 Cross-Realm Continuous-Time Graph-Based Liquid PPO over `UCRS`
//! causal `dt_us` on `umst-algebra-burn` (`DefaultBackend` / `NdArray`).
//!
//! Shared by both Matter Realm (`umst-manifold`, `umst-cartridges`, `umst-design`) and
//! Information Realm (`umst-adk`, `umst-gateway`, `umst-urge`) as well as Bridge consumers.
//! All admission and utility certification runs strictly inside Layer 1 exact-rational
//! `SecondLaw` CBF invariants (fail-closed on non-monotone `ucrs_seq`, `dt_us == 0`,
//! non-finite tensor values, or unsafe `SecondLaw` CBF state).

use std::fmt;

use burn::tensor::{backend::Backend, Data, Shape, Tensor};
use umst_math::exact::Rational;

use crate::tensor::DefaultBackend;

/// Realm provenance for a `UCRS` causal transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealmKind {
    /// Physical / continuum / materials realm (`umst-manifold`, `umst-cartridges`, `umst-design`).
    Matter,
    /// Agentic / verification / gateway realm (`umst-adk`, `umst-gateway`, `umst-urge`).
    Information,
    /// Cross-realm bridge (`egoff`, `umst-kanal`, `umst-web`, `umst-xr`).
    Bridge,
}

/// Layer 1 exact `SecondLaw` CBF admission state (zero floats, zero relaxation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondLawCbfState {
    pub cbf_safe: bool,
    pub violations: Vec<String>,
}

impl SecondLawCbfState {
    /// Safe `SecondLaw` CBF state admitting certified updates.
    #[must_use]
    pub const fn safe() -> Self {
        Self {
            cbf_safe: true,
            violations: Vec::new(),
        }
    }

    /// Fail-closed unsafe `SecondLaw` CBF state.
    #[must_use]
    pub const fn unsafe_with(violations: Vec<String>) -> Self {
        Self {
            cbf_safe: false,
            violations,
        }
    }
}

/// Typed fail-closed refusal for [`LiquidGraphCell`] and [`LiquidPpoPolicy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiquidPpoRefusal {
    /// `UCRS` sequence numbers did not strictly advance (`next_seq <= prev_seq`).
    NonMonotoneUcrsSeq { prev_seq: u64, next_seq: u64 },
    /// Causal time step `dt_us` was zero.
    ZeroCausalDeltaT { seq: u64 },
    /// Layer 1 `SecondLaw` CBF state is unsafe.
    CbfUnsafe { violations: Vec<String> },
    /// Input or intermediate tensor contained `NaN` or `±inf`.
    NonFiniteTensor { detail: String },
    /// Episode contained no transitions.
    EmptyEpisode,
    /// Tensor or feature dimension did not match cell/policy configuration.
    DimensionMismatch { expected: usize, actual: usize },
}

impl fmt::Display for LiquidPpoRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonMonotoneUcrsSeq { prev_seq, next_seq } => {
                write!(f, "non-monotone UCRS sequence: next_seq ({next_seq}) <= prev_seq ({prev_seq})")
            }
            Self::ZeroCausalDeltaT { seq } => {
                write!(f, "zero UCRS causal delta-t (dt_us == 0) at seq {seq}")
            }
            Self::CbfUnsafe { violations } => {
                write!(f, "SecondLaw CBF unsafe: {}", violations.join("; "))
            }
            Self::NonFiniteTensor { detail } => write!(f, "non-finite tensor value: {detail}"),
            Self::EmptyEpisode => write!(f, "cross-realm episode contains no transitions"),
            Self::DimensionMismatch { expected, actual } => {
                write!(f, "dimension mismatch: expected {expected}, got {actual}")
            }
        }
    }
}

impl std::error::Error for LiquidPpoRefusal {}

/// One `UCRS`-stamped causal transition from Matter, Information, or Bridge realms.
#[derive(Debug, Clone, PartialEq)]
pub struct UcrsCausalTransition {
    pub realm: RealmKind,
    pub prev_seq: u64,
    pub next_seq: u64,
    pub dt_us: u64,
    pub coupled_dissipation_mj: Rational,
    pub emi_gain: Rational,
    pub state_features: Vec<f32>,
    pub action_index: usize,
    pub old_log_prob: f32,
    pub witness_digest: [u8; 32],
}

/// Ordered sequence of cross-realm `UCRS` causal transitions forming one PPO episode.
#[derive(Debug, Clone, PartialEq)]
pub struct CrossRealmEpisode {
    pub transitions: Vec<UcrsCausalTransition>,
}

/// Deterministic Layer-1-certified receipt emitted after a [`LiquidPpoPolicy::update_from_episode`] step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidPpoUpdateReceipt {
    pub transitions_processed: usize,
    pub matter_count: usize,
    pub information_count: usize,
    pub bridge_count: usize,
    pub mean_certified_utility_num: i128,
    pub mean_certified_utility_den: i128,
    pub policy_checksum: [u8; 32],
}

/// Continuous-time Graph Liquid Cell integrating `dx/dt = -x/tau(x,u) + f(x,u)` over irregular
/// `UCRS` `dt_us` using unconditionally stable exponential-Euler integration on
/// `Tensor<DefaultBackend, 2>` (`NdArray`).
#[derive(Debug, Clone)]
pub struct LiquidGraphCell {
    pub input_dim: usize,
    pub hidden_dim: usize,
    w_self: Vec<f32>,
    w_msg: Vec<f32>,
    w_in: Vec<f32>,
    w_tau: Vec<f32>,
    b_tau: Vec<f32>,
}

impl LiquidGraphCell {
    /// Construct a deterministic [`LiquidGraphCell`] with strictly positive time-constant bias.
    #[must_use]
    pub fn new_deterministic(input_dim: usize, hidden_dim: usize) -> Self {
        let mut w_self = Vec::with_capacity(hidden_dim * hidden_dim);
        let mut w_msg = Vec::with_capacity(hidden_dim * hidden_dim);
        let mut w_tau = Vec::with_capacity(hidden_dim * hidden_dim);
        let mut b_tau = Vec::with_capacity(hidden_dim);
        let scale = f32::from(1u8) / f32::from(8u8);
        for r in 0..hidden_dim {
            for c in 0..hidden_dim {
                let sign = if (r + c) % 2 == 0 {
                    f32::from(1u8)
                } else {
                    -f32::from(1u8)
                };
                let diag = if r == c { f32::from(2u8) } else { f32::from(1u8) };
                w_self.push(sign * scale / diag);
                w_msg.push(scale / f32::from(4u8));
                w_tau.push(scale / f32::from(4u8));
            }
            b_tau.push(f32::from(1u8));
        }
        let mut w_in = Vec::with_capacity(input_dim * hidden_dim);
        for r in 0..input_dim {
            for c in 0..hidden_dim {
                let sign = if (r + c) % 2 == 0 {
                    f32::from(1u8)
                } else {
                    -f32::from(1u8)
                };
                let denom = ((r + c) % 5 + 2) as f32;
                w_in.push(sign / denom);
            }
        }
        Self {
            input_dim,
            hidden_dim,
            w_self,
            w_msg,
            w_in,
            w_tau,
            b_tau,
        }
    }

    /// Execute one unconditionally stable exponential-Euler continuous-time graph liquid step on
    /// `x: [N, H]`, adjacency `adj: [N, N]`, input `u: [N, D]`, over causal `dt_us > 0` using
    /// [`DefaultBackend`] (`NdArray`).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal::ZeroCausalDeltaT`], [`LiquidPpoRefusal::DimensionMismatch`],
    /// or [`LiquidPpoRefusal::NonFiniteTensor`].
    pub fn forward_step(
        &self,
        x: &Tensor<DefaultBackend, 2>,
        adj: &Tensor<DefaultBackend, 2>,
        u: &Tensor<DefaultBackend, 2>,
        dt_us: u64,
    ) -> Result<Tensor<DefaultBackend, 2>, LiquidPpoRefusal> {
        self.forward_step_on::<DefaultBackend>(x, adj, u, dt_us)
    }

    /// Execute one Layer-1-certified continuous-time graph liquid step on any Burn [`Backend`] `B`
    /// (`NdArray` locally or `GpuBackend` under `--features gpu`), enforcing `SecondLawCbfState`
    /// fail-closed BEFORE any tensor compute executes on `B` (`P55`).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal::CbfUnsafe`] if `cbf` is unsafe, or any step refusal from
    /// [`Self::forward_step_on`].
    pub fn forward_step_certified_on<B: Backend<FloatElem = f32>>(
        &self,
        x: &Tensor<B, 2>,
        adj: &Tensor<B, 2>,
        u: &Tensor<B, 2>,
        dt_us: u64,
        cbf: &SecondLawCbfState,
    ) -> Result<Tensor<B, 2>, LiquidPpoRefusal> {
        if !cbf.cbf_safe {
            return Err(LiquidPpoRefusal::CbfUnsafe {
                violations: cbf.violations.clone(),
            });
        }
        self.forward_step_on::<B>(x, adj, u, dt_us)
    }

    /// Execute one unconditionally stable exponential-Euler continuous-time graph liquid step on
    /// any Burn [`Backend`] `B` (`FloatElem = f32`), preserving identical semantics across CPU
    /// (`NdArray`) and GPU (`Wgpu` / `--features gpu`) backends (`P55`).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal::ZeroCausalDeltaT`], [`LiquidPpoRefusal::DimensionMismatch`],
    /// or [`LiquidPpoRefusal::NonFiniteTensor`].
    pub fn forward_step_on<B: Backend<FloatElem = f32>>(
        &self,
        x: &Tensor<B, 2>,
        adj: &Tensor<B, 2>,
        u: &Tensor<B, 2>,
        dt_us: u64,
    ) -> Result<Tensor<B, 2>, LiquidPpoRefusal> {
        if dt_us == 0 {
            return Err(LiquidPpoRefusal::ZeroCausalDeltaT { seq: 0 });
        }
        let [n, h] = x.dims();
        let [an0, an1] = adj.dims();
        let [un, ud] = u.dims();
        if h != self.hidden_dim {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: self.hidden_dim,
                actual: h,
            });
        }
        if an0 != n || an1 != n || un != n {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: n,
                actual: un,
            });
        }
        if ud != self.input_dim {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: self.input_dim,
                actual: ud,
            });
        }

        let device = x.device();
        let w_self: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.w_self.clone(), Shape::new([self.hidden_dim, self.hidden_dim])),
            &device,
        );
        let w_msg: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.w_msg.clone(), Shape::new([self.hidden_dim, self.hidden_dim])),
            &device,
        );
        let w_in: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.w_in.clone(), Shape::new([self.input_dim, self.hidden_dim])),
            &device,
        );
        let w_tau: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.w_tau.clone(), Shape::new([self.hidden_dim, self.hidden_dim])),
            &device,
        );
        let b_tau: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.b_tau.clone(), Shape::new([1, self.hidden_dim])),
            &device,
        );

        // Graph message passing: M = A * X
        let msg = adj.clone().matmul(x.clone());

        // Non-linear driving term f(x, u) = tanh(X W_self + M W_msg + U W_in)
        let drive = x
            .clone()
            .matmul(w_self)
            .add(msg.matmul(w_msg))
            .add(u.clone().matmul(w_in))
            .tanh();

        // Strictly positive time constant via numerically stable softplus (zero exp overflow for any finite f32):
        // softplus(z) = (z + |z|) / 2 + ln(1 + exp(-|z|)); tau(x) = tau_min + softplus(X W_tau + b_tau)
        let one_f32 = f32::from(1u8);
        let half_f32 = f32::from(1u8) / f32::from(2u8);
        let tau_min = f32::from(1u8) / f32::from(100u8);
        let raw_tau = x.clone().matmul(w_tau).add(b_tau);
        let abs_tau = raw_tau.clone().abs();
        let relu_part = raw_tau.add(abs_tau.clone()).mul_scalar(half_f32);
        let log_part = abs_tau.neg().exp().add_scalar(one_f32).log();
        let tau = relu_part.add(log_part).add_scalar(tau_min);

        // Unconditionally stable exponential-Euler integration over irregular UCRS dt_us:
        // decay = exp(-dt_s / tau) in (0, 1]; x_next = x * decay + (1 - decay) * (tau * f)
        let us_per_sec = f32::from(1000u16) * f32::from(1000u16);
        let dt_s = (dt_us as f32) / us_per_sec;
        let neg_dt_over_tau = tau.clone().recip().mul_scalar(-dt_s);
        let decay = neg_dt_over_tau.exp();
        let one_minus_decay = decay.clone().neg().add_scalar(one_f32);
        let steady = tau.mul(drive);
        let x_next = x.clone().mul(decay).add(one_minus_decay.mul(steady));

        let check_vals = x_next.clone().into_data().value;
        if check_vals.iter().any(|v| !v.is_finite()) {
            return Err(LiquidPpoRefusal::NonFiniteTensor {
                detail: "LiquidGraphCell::forward_step produced non-finite state".to_string(),
            });
        }
        Ok(x_next)
    }
}

/// Cross-realm Clipped-Surrogate PPO policy over [`LiquidGraphCell`] certified by Layer 1
/// exact-rational `SecondLaw` CBF invariants (`P49`).
#[derive(Debug, Clone)]
pub struct LiquidPpoPolicy {
    pub cell: LiquidGraphCell,
    pub num_actions: usize,
    policy_w: Vec<f32>,
    value_w: Vec<f32>,
    clip_eps: f32,
    learning_rate: f32,
}

fn softmax_slice(logits: &[f32]) -> Result<Vec<f32>, LiquidPpoRefusal> {
    if logits.is_empty() {
        return Err(LiquidPpoRefusal::DimensionMismatch {
            expected: 1,
            actual: 0,
        });
    }
    let mut max_v = logits[0];
    for &v in logits {
        if !v.is_finite() {
            return Err(LiquidPpoRefusal::NonFiniteTensor {
                detail: "non-finite policy logit".to_string(),
            });
        }
        if v > max_v {
            max_v = v;
        }
    }
    let mut exps = Vec::with_capacity(logits.len());
    let mut sum = f32::from(0u8);
    for &v in logits {
        let e = (v - max_v).exp();
        exps.push(e);
        sum += e;
    }
    if !sum.is_finite() || sum <= f32::from(0u8) {
        return Err(LiquidPpoRefusal::NonFiniteTensor {
            detail: "degenerate softmax denominator".to_string(),
        });
    }
    Ok(exps.into_iter().map(|e| e / sum).collect())
}

const UTILITY_LATTICE_Q20: i128 = 1_048_576;

/// Exact Euclidean projection of a `Rational` onto the power-of-2 rational lattice `Q20 = 2^20`:
/// `q * Q20 + (r * Q20) / den` (zero floats, prevents `i128` LCM denominator overflow when
/// summing arbitrary coprime transition utilities).
fn project_utility_q20(u: Rational) -> Result<i128, LiquidPpoRefusal> {
    let den = u.den();
    if den <= 0 {
        return Err(LiquidPpoRefusal::NonFiniteTensor {
            detail: "utility denominator non-positive".to_string(),
        });
    }
    let q = u.num() / den;
    let r = u.num() % den;
    let whole = q.checked_mul(UTILITY_LATTICE_Q20).ok_or_else(|| {
        LiquidPpoRefusal::NonFiniteTensor {
            detail: "utility Q20 whole overflow".to_string(),
        }
    })?;
    let frac = match r.checked_mul(UTILITY_LATTICE_Q20) {
        Some(scaled_r) => scaled_r / den,
        None => {
            let scaled_den = den / UTILITY_LATTICE_Q20;
            if scaled_den <= 0 {
                return Err(LiquidPpoRefusal::NonFiniteTensor {
                    detail: "utility Q20 remainder overflow".to_string(),
                });
            }
            r / scaled_den
        }
    };
    whole.checked_add(frac).ok_or_else(|| {
        LiquidPpoRefusal::NonFiniteTensor {
            detail: "utility Q20 sum overflow".to_string(),
        }
    })
}

fn certified_transition_utility(t: &UcrsCausalTransition) -> Result<Rational, LiquidPpoRefusal> {
    if t.coupled_dissipation_mj < Rational::int(0) {
        return Err(LiquidPpoRefusal::CbfUnsafe {
            violations: vec![format!(
                "SecondLaw: negative coupled_dissipation_mj ({}/{}) at seq {}",
                t.coupled_dissipation_mj.num(),
                t.coupled_dissipation_mj.den(),
                t.next_seq
            )],
        });
    }
    let one = Rational::int(1);
    let denom = t
        .coupled_dissipation_mj
        .checked_add(one)
        .map_err(|_| LiquidPpoRefusal::NonFiniteTensor {
            detail: "coupled_dissipation_mj overflow".to_string(),
        })?;
    if denom <= Rational::int(0) {
        return Err(LiquidPpoRefusal::NonFiniteTensor {
            detail: "non-positive dissipation denominator".to_string(),
        });
    }
    t.emi_gain
        .checked_div(denom)
        .map_err(|_| LiquidPpoRefusal::NonFiniteTensor {
            detail: "certified utility division failed".to_string(),
        })
}

fn deterministic_param_checksum(policy_w: &[f32], value_w: &[f32]) -> [u8; 32] {
    // Pure deterministic 256-bit mixing over IEEE-754 parameter bit patterns (zero external deps).
    let mut state: [u64; 4] = [
        0x6a09_e667_f3bc_c908,
        0xbb67_ae85_84ca_a73b,
        0x3c6e_f372_fe94_f82b,
        0xa54f_f53a_5f1d_36f1,
    ];
    for (idx, &v) in policy_w.iter().chain(value_w.iter()).enumerate() {
        let bits = u64::from(v.to_bits());
        let lane = idx % 4;
        state[lane] = state[lane]
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .wrapping_add(bits ^ (idx as u64));
        state[(lane + 1) % 4] ^= state[lane].rotate_left(17);
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        let bytes = word.to_le_bytes();
        out[i * 8..(i + 1) * 8].copy_from_slice(&bytes);
    }
    out
}

impl LiquidPpoPolicy {
    /// Construct a deterministic cross-realm [`LiquidPpoPolicy`].
    #[must_use]
    pub fn new_deterministic(input_dim: usize, hidden_dim: usize, num_actions: usize) -> Self {
        let cell = LiquidGraphCell::new_deterministic(input_dim, hidden_dim);
        let policy_w = vec![f32::from(0u8); num_actions * hidden_dim];
        let value_w = vec![f32::from(0u8); hidden_dim];
        Self {
            cell,
            num_actions,
            policy_w,
            value_w,
            clip_eps: f32::from(2u8) / f32::from(10u8),
            learning_rate: f32::from(25u8) / f32::from(100u8),
        }
    }

    fn hidden_vec_for_step(
        &self,
        prev_h: &[f32],
        features: &[f32],
        dt_us: u64,
    ) -> Result<Vec<f32>, LiquidPpoRefusal> {
        if features.len() != self.cell.input_dim {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: self.cell.input_dim,
                actual: features.len(),
            });
        }
        if features.iter().any(|v| !v.is_finite()) {
            return Err(LiquidPpoRefusal::NonFiniteTensor {
                detail: "state_features contains non-finite value".to_string(),
            });
        }
        let device = <DefaultBackend as Backend>::Device::default();
        let x: Tensor<DefaultBackend, 2> = Tensor::from_data(
            Data::new(prev_h.to_vec(), Shape::new([1, self.cell.hidden_dim])),
            &device,
        );
        let adj: Tensor<DefaultBackend, 2> = Tensor::from_data(
            Data::new(vec![f32::from(1u8)], Shape::new([1, 1])),
            &device,
        );
        let u: Tensor<DefaultBackend, 2> = Tensor::from_data(
            Data::new(features.to_vec(), Shape::new([1, self.cell.input_dim])),
            &device,
        );
        let next = self.cell.forward_step(&x, &adj, &u, dt_us)?;
        Ok(next.into_data().value)
    }

    fn logits_and_value(&self, h: &[f32]) -> (Vec<f32>, f32) {
        let mut logits = Vec::with_capacity(self.num_actions);
        for a in 0..self.num_actions {
            let mut acc = f32::from(0u8);
            for (j, &hj) in h.iter().enumerate() {
                acc += self.policy_w[a * self.cell.hidden_dim + j] * hj;
            }
            logits.push(acc);
        }
        let mut val = f32::from(0u8);
        for (j, &hj) in h.iter().enumerate() {
            val += self.value_w[j] * hj;
        }
        (logits, val)
    }

    /// Evaluate the policy's action probability distribution for a single state feature vector.
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal`] on dimension mismatch or non-finite inputs.
    pub fn action_probs(&self, features: &[f32], dt_us: u64) -> Result<Vec<f32>, LiquidPpoRefusal> {
        let zero_h = vec![f32::from(0u8); self.cell.hidden_dim];
        let h = self.hidden_vec_for_step(&zero_h, features, dt_us)?;
        let (logits, _) = self.logits_and_value(&h);
        softmax_slice(&logits)
    }

    /// Measure the policy's expected action-selection probability on the episode's certified
    /// transitions (higher = better alignment with high-EMI, low-dissipation actions).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal`] if `cbf` is unsafe, episode is empty, or any transition is invalid.
    pub fn episode_certified_alignment_micro(
        &self,
        episode: &CrossRealmEpisode,
        cbf: &SecondLawCbfState,
    ) -> Result<u64, LiquidPpoRefusal> {
        if !cbf.cbf_safe || !cbf.violations.is_empty() {
            let violations = if cbf.violations.is_empty() {
                vec!["cbf_safe=false".to_string()]
            } else {
                cbf.violations.clone()
            };
            return Err(LiquidPpoRefusal::CbfUnsafe { violations });
        }
        if episode.transitions.is_empty() {
            return Err(LiquidPpoRefusal::EmptyEpisode);
        }
        let mut h = vec![f32::from(0u8); self.cell.hidden_dim];
        let mut weighted_sum = f32::from(0u8);
        let mut weight_total = f32::from(0u8);
        let mut prev_end_seq: Option<u64> = None;
        for t in &episode.transitions {
            if let Some(prev_end) = prev_end_seq {
                if t.prev_seq < prev_end {
                    return Err(LiquidPpoRefusal::NonMonotoneUcrsSeq {
                        prev_seq: prev_end,
                        next_seq: t.prev_seq,
                    });
                }
            }
            if t.next_seq <= t.prev_seq {
                return Err(LiquidPpoRefusal::NonMonotoneUcrsSeq {
                    prev_seq: t.prev_seq,
                    next_seq: t.next_seq,
                });
            }
            prev_end_seq = Some(t.next_seq);
            if t.dt_us == 0 {
                return Err(LiquidPpoRefusal::ZeroCausalDeltaT { seq: t.next_seq });
            }
            if t.action_index >= self.num_actions {
                return Err(LiquidPpoRefusal::DimensionMismatch {
                    expected: self.num_actions,
                    actual: t.action_index + 1,
                });
            }
            let util = certified_transition_utility(t)?;
            let util_f32 = (util.num() as f32) / (util.den() as f32);
            h = self.hidden_vec_for_step(&h, &t.state_features, t.dt_us)?;
            let (logits, _) = self.logits_and_value(&h);
            let probs = softmax_slice(&logits)?;
            weighted_sum += probs[t.action_index] * util_f32;
            weight_total += util_f32;
        }
        let micro_scale = f32::from(1000u16) * f32::from(1000u16);
        let score = if weight_total > f32::from(0u8) {
            (weighted_sum / weight_total) * micro_scale
        } else {
            f32::from(0u8)
        };
        Ok(score as u64)
    }

    /// Perform one deterministic clipped-surrogate PPO update over a cross-realm `UCRS` episode,
    /// strictly certified inside Layer 1's `SecondLaw` CBF.
    ///
    /// # Errors
    /// Fails closed on unsafe CBF, empty episode, non-monotone `ucrs_seq`, `dt_us == 0`,
    /// dimension mismatch, or non-finite tensor input.
    pub fn update_from_episode(
        &mut self,
        episode: &CrossRealmEpisode,
        cbf: &SecondLawCbfState,
    ) -> Result<LiquidPpoUpdateReceipt, LiquidPpoRefusal> {
        if !cbf.cbf_safe || !cbf.violations.is_empty() {
            let violations = if cbf.violations.is_empty() {
                vec!["cbf_safe=false".to_string()]
            } else {
                cbf.violations.clone()
            };
            return Err(LiquidPpoRefusal::CbfUnsafe { violations });
        }
        if episode.transitions.is_empty() {
            return Err(LiquidPpoRefusal::EmptyEpisode);
        }

        let mut matter_count = 0usize;
        let mut information_count = 0usize;
        let mut bridge_count = 0usize;
        let mut utility_sum_q20: i128 = 0;
        let mut trajectory: Vec<(Vec<f32>, usize, f32, f32)> =
            Vec::with_capacity(episode.transitions.len());

        let mut h = vec![f32::from(0u8); self.cell.hidden_dim];
        let mut prev_end_seq: Option<u64> = None;
        for t in &episode.transitions {
            if let Some(prev_end) = prev_end_seq {
                if t.prev_seq < prev_end {
                    return Err(LiquidPpoRefusal::NonMonotoneUcrsSeq {
                        prev_seq: prev_end,
                        next_seq: t.prev_seq,
                    });
                }
            }
            if t.next_seq <= t.prev_seq {
                return Err(LiquidPpoRefusal::NonMonotoneUcrsSeq {
                    prev_seq: t.prev_seq,
                    next_seq: t.next_seq,
                });
            }
            prev_end_seq = Some(t.next_seq);
            if t.dt_us == 0 {
                return Err(LiquidPpoRefusal::ZeroCausalDeltaT { seq: t.next_seq });
            }
            if t.action_index >= self.num_actions {
                return Err(LiquidPpoRefusal::DimensionMismatch {
                    expected: self.num_actions,
                    actual: t.action_index + 1,
                });
            }
            if !t.old_log_prob.is_finite() {
                return Err(LiquidPpoRefusal::NonFiniteTensor {
                    detail: "old_log_prob is non-finite".to_string(),
                });
            }
            match t.realm {
                RealmKind::Matter => matter_count += 1,
                RealmKind::Information => information_count += 1,
                RealmKind::Bridge => bridge_count += 1,
            }
            let util = certified_transition_utility(t)?;
            let util_q20 = project_utility_q20(util)?;
            utility_sum_q20 = utility_sum_q20.checked_add(util_q20).ok_or_else(|| {
                LiquidPpoRefusal::NonFiniteTensor {
                    detail: "utility sum overflow".to_string(),
                }
            })?;
            let reward_f32 = (util.num() as f32) / (util.den() as f32);
            h = self.hidden_vec_for_step(&h, &t.state_features, t.dt_us)?;
            trajectory.push((h.clone(), t.action_index, t.old_log_prob, reward_f32));
        }

        // Clipped-surrogate PPO policy + value gradient step (deterministic replay).
        let one_f32 = f32::from(1u8);
        let lo = one_f32 - self.clip_eps;
        let hi = one_f32 + self.clip_eps;
        let inv_n = one_f32 / (trajectory.len() as f32);
        let mut grad_policy = vec![f32::from(0u8); self.policy_w.len()];
        let mut grad_value = vec![f32::from(0u8); self.value_w.len()];

        for (h_vec, action_idx, old_log_prob, reward) in &trajectory {
            let (logits, value_pred) = self.logits_and_value(h_vec);
            let probs = softmax_slice(&logits)?;
            let prob_a = probs[*action_idx];
            let eps_floor = f32::from(1u8) / (f32::from(1000u16) * f32::from(1000u16));
            let safe_prob = if prob_a > eps_floor { prob_a } else { eps_floor };
            let log_prob = safe_prob.ln();
            let ratio = (log_prob - *old_log_prob).exp();
            let advantage = *reward - value_pred;
            // Clipped-surrogate PPO trust-region gradient:
            // d/dtheta [min(r * A, clip(r, 1-eps, 1+eps) * A)] is `r * A * grad(log pi)` inside
            // the unclipped region and strictly `0` when saturated (A >= 0 && r >= 1+eps, or
            // A < 0 && r <= 1-eps).
            let saturated = (advantage >= f32::from(0u8) && ratio >= hi)
                || (advantage < f32::from(0u8) && ratio <= lo);
            let eff_scale = if saturated {
                f32::from(0u8)
            } else {
                ratio * advantage
            };

            for a in 0..self.num_actions {
                let indicator = if a == *action_idx { one_f32 } else { f32::from(0u8) };
                let d_logit = eff_scale * (indicator - probs[a]) * inv_n;
                for (j, &hj) in h_vec.iter().enumerate() {
                    grad_policy[a * self.cell.hidden_dim + j] += d_logit * hj;
                }
            }
            let d_val = advantage * inv_n;
            for (j, &hj) in h_vec.iter().enumerate() {
                grad_value[j] += d_val * hj;
            }
        }

        for (w, g) in self.policy_w.iter_mut().zip(grad_policy.iter()) {
            *w += self.learning_rate * *g;
        }
        for (w, g) in self.value_w.iter_mut().zip(grad_value.iter()) {
            *w += self.learning_rate * *g;
        }

        let count_i128 = i128::try_from(trajectory.len()).map_err(|_| {
            LiquidPpoRefusal::NonFiniteTensor {
                detail: "episode length overflow".to_string(),
            }
        })?;
        let mean_den = UTILITY_LATTICE_Q20.checked_mul(count_i128).ok_or_else(|| {
            LiquidPpoRefusal::NonFiniteTensor {
                detail: "mean utility denominator overflow".to_string(),
            }
        })?;
        let mean_util = Rational::new(utility_sum_q20, mean_den).map_err(|_| {
            LiquidPpoRefusal::NonFiniteTensor {
                detail: "mean utility rational construction failed".to_string(),
            }
        })?;

        Ok(LiquidPpoUpdateReceipt {
            transitions_processed: trajectory.len(),
            matter_count,
            information_count,
            bridge_count,
            mean_certified_utility_num: mean_util.num(),
            mean_certified_utility_den: mean_util.den(),
            policy_checksum: deterministic_param_checksum(&self.policy_w, &self.value_w),
        })
    }
}
