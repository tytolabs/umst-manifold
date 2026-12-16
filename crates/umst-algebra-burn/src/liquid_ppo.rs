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

/// Canonical number of realm nodes (`Matter = 0`, `Information = 1`, `Bridge = 2`) in the
/// `3x3` cross-realm coupling graph (`P60`).
pub const CROSS_REALM_NODE_COUNT: usize = 3;

/// Construct the canonical symmetric, row-stochastic `3x3` cross-realm adjacency matrix
/// (`Matter <-> Information <-> Bridge`) on any Burn [`Backend`] `B` (`FloatElem = f32`) using
/// exact binary power-of-2 weights (`1/2` self-retention, `1/4` cross-realm coupling) (`P60`).
#[must_use]
pub fn cross_realm_adjacency_3x3<B: Backend<FloatElem = f32>>(device: &B::Device) -> Tensor<B, 2> {
    let half = f32::from(1u8) / f32::from(2u8);
    let quarter = f32::from(1u8) / f32::from(4u8);
    Tensor::from_data(
        Data::new(
            vec![
                half, quarter, quarter,
                quarter, half, quarter,
                quarter, quarter, half,
            ],
            Shape::new([CROSS_REALM_NODE_COUNT, CROSS_REALM_NODE_COUNT]),
        ),
        device,
    )
}

const fn realm_node_index(realm: RealmKind) -> usize {
    match realm {
        RealmKind::Matter => 0,
        RealmKind::Information => 1,
        RealmKind::Bridge => 2,
    }
}

/// Deterministic Layer-1-certified cached ODE trajectory over a [`CrossRealmEpisode`] (`P60`).
///
/// Reused across multi-epoch PPO readout updates and `Q20` alignment evaluations without
/// re-integrating the continuous-time `LiquidGraphCell` ODE when cell weights and episode
/// causal inputs are unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedOdeTrajectory {
    fingerprint: [u8; 32],
    matter_count: usize,
    information_count: usize,
    bridge_count: usize,
    utility_sum_q20: i128,
    /// Per-transition `(hidden_vec, action_index, old_log_prob, utility_q20)` in causal order.
    steps: Vec<(Vec<f32>, usize, f32, i128)>,
}

impl CachedOdeTrajectory {
    /// Number of causal transitions stored in this cached ODE trajectory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Whether the cached trajectory contains zero transitions.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Deterministic 256-bit causal fingerprint of the `(cell, episode)` pair that produced this cache.
    #[must_use]
    pub const fn fingerprint(&self) -> [u8; 32] {
        self.fingerprint
    }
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
        let h_dim = self.hidden_dim;
        let w_in: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.w_in.clone(), Shape::new([self.input_dim, h_dim])),
            &device,
        );
        let b_tau: Tensor<B, 2> = Tensor::from_data(
            Data::new(self.b_tau.clone(), Shape::new([1, h_dim])),
            &device,
        );

        // P60 (#8): Fuse `[W_self | W_tau]` (and for 1x1 `N == 1`, also fuse `adj_00 * W_msg` into
        // `W_self`) into ONE `[H, 2*H]` Burn matmul while preserving full `B: Backend<FloatElem = f32>`
        // polymorphism across `NdArray` and `Wgpu` (`--features gpu`).
        let (drive_base, raw_tau_x) = if n == 1 {
            let adj_vals = adj.clone().into_data().value;
            let adj_scalar = adj_vals[0];
            if !adj_scalar.is_finite() {
                return Err(LiquidPpoRefusal::NonFiniteTensor {
                    detail: "1x1 adjacency scalar is non-finite".to_string(),
                });
            }
            let mut w_fused = Vec::with_capacity(h_dim * (2 * h_dim));
            for r in 0..h_dim {
                let row_off = r * h_dim;
                for c in 0..h_dim {
                    w_fused.push(self.w_self[row_off + c] + adj_scalar * self.w_msg[row_off + c]);
                }
                for c in 0..h_dim {
                    w_fused.push(self.w_tau[row_off + c]);
                }
            }
            let w_fused_t: Tensor<B, 2> =
                Tensor::from_data(Data::new(w_fused, Shape::new([h_dim, 2 * h_dim])), &device);
            let fused_out = x.clone().matmul(w_fused_t);
            let drive_x = fused_out.clone().slice([0..1, 0..h_dim]);
            let tau_x = fused_out.slice([0..1, h_dim..(2 * h_dim)]);
            (drive_x, tau_x)
        } else {
            let mut w_fused = Vec::with_capacity(h_dim * (2 * h_dim));
            for r in 0..h_dim {
                let row_off = r * h_dim;
                for c in 0..h_dim {
                    w_fused.push(self.w_self[row_off + c]);
                }
                for c in 0..h_dim {
                    w_fused.push(self.w_tau[row_off + c]);
                }
            }
            let w_fused_t: Tensor<B, 2> =
                Tensor::from_data(Data::new(w_fused, Shape::new([h_dim, 2 * h_dim])), &device);
            let w_msg: Tensor<B, 2> = Tensor::from_data(
                Data::new(self.w_msg.clone(), Shape::new([h_dim, h_dim])),
                &device,
            );
            let fused_out = x.clone().matmul(w_fused_t);
            let self_x = fused_out.clone().slice([0..n, 0..h_dim]);
            let tau_x = fused_out.slice([0..n, h_dim..(2 * h_dim)]);
            let msg = adj.clone().matmul(x.clone()).matmul(w_msg);
            (self_x.add(msg), tau_x)
        };

        // Non-linear driving term f(x, u) = tanh(X W_self + (A X) W_msg + U W_in)
        let drive = drive_base.add(u.clone().matmul(w_in)).tanh();

        // Strictly positive time constant via numerically stable softplus (zero exp overflow for any finite f32):
        // softplus(z) = (z + |z|) / 2 + ln(1 + exp(-|z|)); tau(x) = tau_min + softplus(X W_tau + b_tau)
        let one_f32 = f32::from(1u8);
        let half_f32 = f32::from(1u8) / f32::from(2u8);
        let tau_min = f32::from(1u8) / f32::from(100u8);
        let raw_tau = raw_tau_x.add(b_tau);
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

    /// Execute a Layer-1-CBF-certified batched continuous-time Neural-ODE rollout over
    /// `[B, N, H]` trajectories on any Burn [`Backend`] `B` (`NdArray`, `Wgpu`, or
    /// `Autodiff<Wgpu>`), keeping all `K` steps resident on-device with zero per-step
    /// host readbacks (`P73a`).
    ///
    /// # Errors
    /// Fails closed on [`LiquidPpoRefusal::CbfUnsafe`], empty rollout, mismatched step
    /// slices, `dt_us == 0`, dimension mismatch, or non-finite terminal tensor.
    pub fn forward_rollout_batched_certified_on<B: Backend<FloatElem = f32>>(
        &self,
        x0: &Tensor<B, 3>,
        adj: &Tensor<B, 3>,
        u_steps: &[Tensor<B, 3>],
        dt_us_steps: &[u64],
        cbf: &SecondLawCbfState,
    ) -> Result<Tensor<B, 3>, LiquidPpoRefusal> {
        if !cbf.cbf_safe {
            return Err(LiquidPpoRefusal::CbfUnsafe {
                violations: cbf.violations.clone(),
            });
        }
        self.forward_rollout_batched_on::<B>(x0, adj, u_steps, dt_us_steps)
    }

    /// Execute a `K`-step batched exponential-Euler Neural-ODE rollout (`[B, N, H]`)
    /// entirely on-device without per-step `into_data()` synchronization (`P73a`).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal::ZeroCausalDeltaT`], [`LiquidPpoRefusal::DimensionMismatch`],
    /// or [`LiquidPpoRefusal::NonFiniteTensor`].
    pub fn forward_rollout_batched_on<B: Backend<FloatElem = f32>>(
        &self,
        x0: &Tensor<B, 3>,
        adj: &Tensor<B, 3>,
        u_steps: &[Tensor<B, 3>],
        dt_us_steps: &[u64],
    ) -> Result<Tensor<B, 3>, LiquidPpoRefusal> {
        if u_steps.is_empty() {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: 1,
                actual: 0,
            });
        }
        if u_steps.len() != dt_us_steps.len() {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: u_steps.len(),
                actual: dt_us_steps.len(),
            });
        }
        for &dt_us in dt_us_steps {
            if dt_us == 0 {
                return Err(LiquidPpoRefusal::ZeroCausalDeltaT { seq: 0 });
            }
        }
        let [b_batch, n, h] = x0.dims();
        let [ab, an0, an1] = adj.dims();
        if b_batch == 0 || n == 0 || h != self.hidden_dim {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: self.hidden_dim,
                actual: h,
            });
        }
        if ab != b_batch || an0 != n || an1 != n {
            return Err(LiquidPpoRefusal::DimensionMismatch {
                expected: b_batch,
                actual: ab,
            });
        }
        for u in u_steps {
            let [ub, un, ud] = u.dims();
            if ub != b_batch || un != n || ud != self.input_dim {
                return Err(LiquidPpoRefusal::DimensionMismatch {
                    expected: self.input_dim,
                    actual: ud,
                });
            }
        }

        let device = x0.device();
        let h_dim = self.hidden_dim;
        let d_dim = self.input_dim;

        // Upload weights ONCE per batched K-step rollout and broadcast across batch dim `B`.
        let w_in_b: Tensor<B, 3> = Tensor::<B, 3>::from_data(
            Data::new(self.w_in.clone(), Shape::new([1, d_dim, h_dim])),
            &device,
        )
        .repeat(0, b_batch);
        let w_self_b: Tensor<B, 3> = Tensor::<B, 3>::from_data(
            Data::new(self.w_self.clone(), Shape::new([1, h_dim, h_dim])),
            &device,
        )
        .repeat(0, b_batch);
        let w_msg_b: Tensor<B, 3> = Tensor::<B, 3>::from_data(
            Data::new(self.w_msg.clone(), Shape::new([1, h_dim, h_dim])),
            &device,
        )
        .repeat(0, b_batch);
        let w_tau_b: Tensor<B, 3> = Tensor::<B, 3>::from_data(
            Data::new(self.w_tau.clone(), Shape::new([1, h_dim, h_dim])),
            &device,
        )
        .repeat(0, b_batch);
        let b_tau_b: Tensor<B, 3> = Tensor::<B, 3>::from_data(
            Data::new(self.b_tau.clone(), Shape::new([1, 1, h_dim])),
            &device,
        )
        .repeat(0, b_batch)
        .repeat(1, n);

        let one_f32 = f32::from(1u8);
        let half_f32 = f32::from(1u8) / f32::from(2u8);
        let tau_min = f32::from(1u8) / f32::from(100u8);
        let us_per_sec = f32::from(1000u16) * f32::from(1000u16);

        let mut x = x0.clone();
        for (u, &dt_us) in u_steps.iter().zip(dt_us_steps.iter()) {
            let self_x = x.clone().matmul(w_self_b.clone());
            let msg_x = adj.clone().matmul(x.clone()).matmul(w_msg_b.clone());
            let in_u = u.clone().matmul(w_in_b.clone());
            let drive = self_x.add(msg_x).add(in_u).tanh();

            let raw_tau = x.clone().matmul(w_tau_b.clone()).add(b_tau_b.clone());
            let abs_tau = raw_tau.clone().abs();
            let relu_part = raw_tau.add(abs_tau.clone()).mul_scalar(half_f32);
            let log_part = abs_tau.neg().exp().add_scalar(one_f32).log();
            let tau = relu_part.add(log_part).add_scalar(tau_min);

            let dt_s = (dt_us as f32) / us_per_sec;
            let decay = tau.clone().recip().mul_scalar(-dt_s).exp();
            let one_minus_decay = decay.clone().neg().add_scalar(one_f32);
            let steady = tau.mul(drive);
            x = x.mul(decay).add(one_minus_decay.mul(steady));
        }

        // Single host readback check after the full K-step on-device unroll.
        let check_vals = x.clone().into_data().value;
        if check_vals.iter().any(|v| !v.is_finite()) {
            return Err(LiquidPpoRefusal::NonFiniteTensor {
                detail: "LiquidGraphCell::forward_rollout_batched produced non-finite state"
                    .to_string(),
            });
        }
        Ok(x)
    }
}

/// Law 1 (`Stage 4B-2`): Eikonal unit-gradient barrier regularizer `mean((||∇φ||_2 - 1)^2)`
/// over central finite-difference probes `[B, D]` on any Burn [`Backend`] `B` (`NdArray`, `Wgpu`,
/// or `Autodiff<Wgpu>`), failing closed on non-finite tensors, invalid `step_eps`, or when
/// `max_defect` is exceeded (`P75a`).
///
/// # Errors
/// Fails closed with [`LiquidPpoRefusal::DimensionMismatch`], [`LiquidPpoRefusal::NonFiniteTensor`],
/// or [`LiquidPpoRefusal::CbfUnsafe`] if the Eikonal defect exceeds `max_defect`.
pub fn eikonal_barrier_penalty_on<B: Backend<FloatElem = f32>>(
    phi_pos: &Tensor<B, 2>,
    phi_neg: &Tensor<B, 2>,
    step_eps: f32,
    max_defect: Option<f32>,
) -> Result<Tensor<B, 1>, LiquidPpoRefusal> {
    let zero_f32 = f32::from(0u8);
    if !step_eps.is_finite() || step_eps <= zero_f32 {
        return Err(LiquidPpoRefusal::NonFiniteTensor {
            detail: "eikonal_barrier_penalty_on: step_eps must be finite and > 0".to_string(),
        });
    }
    if let Some(limit) = max_defect {
        if !limit.is_finite() || limit < zero_f32 {
            return Err(LiquidPpoRefusal::NonFiniteTensor {
                detail: "eikonal_barrier_penalty_on: max_defect must be finite and >= 0"
                    .to_string(),
            });
        }
    }
    let [b_pos, d_pos] = phi_pos.dims();
    let [b_neg, d_neg] = phi_neg.dims();
    if b_pos == 0 || d_pos == 0 {
        return Err(LiquidPpoRefusal::DimensionMismatch {
            expected: 1,
            actual: 0,
        });
    }
    if b_pos != b_neg || d_pos != d_neg {
        return Err(LiquidPpoRefusal::DimensionMismatch {
            expected: b_pos.saturating_mul(d_pos),
            actual: b_neg.saturating_mul(d_neg),
        });
    }

    let one_f32 = f32::from(1u8);
    let two_eps = f32::from(2u8) * step_eps;
    let eps_stab =
        one_f32 / (f32::from(1000u16) * f32::from(1000u16) * f32::from(1000u16));

    let grad = phi_pos.clone().sub(phi_neg.clone()).div_scalar(two_eps);
    let grad_norm_sq = grad.clone().mul(grad).sum_dim(1);
    let grad_norm = grad_norm_sq.add_scalar(eps_stab).sqrt();
    let residual = grad_norm.sub_scalar(one_f32);
    let mean_defect = residual.clone().mul(residual).mean();

    let defect_val = mean_defect.clone().into_data().value[0];
    if !defect_val.is_finite() {
        return Err(LiquidPpoRefusal::NonFiniteTensor {
            detail: "eikonal_barrier_penalty_on: non-finite Eikonal defect".to_string(),
        });
    }
    if let Some(limit) = max_defect {
        if defect_val > limit {
            return Err(LiquidPpoRefusal::CbfUnsafe {
                violations: vec![format!("eikonal_defect_exceeded:{defect_val:.6}>{limit:.6}")],
            });
        }
    }
    Ok(mean_defect)
}

/// Cross-realm Clipped-Surrogate PPO policy over [`LiquidGraphCell`] certified by Layer 1
/// exact-rational `SecondLaw` CBF invariants (`P49` + `P60`).
#[derive(Debug, Clone)]
pub struct LiquidPpoPolicy {
    pub cell: LiquidGraphCell,
    pub num_actions: usize,
    policy_w: Vec<f32>,
    value_w: Vec<f32>,
    clip_eps: f32,
    learning_rate: f32,
    cached_trajectory: Option<CachedOdeTrajectory>,
    ode_cache_hits: u64,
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

fn quantize_unit_prob_q20(prob: f32) -> Result<i128, LiquidPpoRefusal> {
    if !prob.is_finite() || prob < f32::from(0u8) || prob > f32::from(1u8) {
        return Err(LiquidPpoRefusal::NonFiniteTensor {
            detail: format!("action probability {prob} outside [0, 1]"),
        });
    }
    let scaled = (f64::from(prob) * (UTILITY_LATTICE_Q20 as f64)).round();
    let q = scaled as i128;
    if q < 0 {
        Ok(0)
    } else if q > UTILITY_LATTICE_Q20 {
        Ok(UTILITY_LATTICE_Q20)
    } else {
        Ok(q)
    }
}

fn episode_ode_fingerprint(cell: &LiquidGraphCell, episode: &CrossRealmEpisode) -> [u8; 32] {
    let mut state: [u64; 4] = [
        0x243f_6a88_85a3_08d3,
        0x1319_8a2e_0370_7344,
        0xa409_3822_299f_31d0,
        0x082e_fa98_ec4e_6c89,
    ];
    let mut mix = |word: u64, idx: usize| {
        let lane = idx % 4;
        state[lane] = state[lane]
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .wrapping_add(word ^ (idx as u64));
        state[(lane + 1) % 4] ^= state[lane].rotate_left(19);
    };
    let mut step = 0usize;
    mix(cell.input_dim as u64, step);
    step += 1;
    mix(cell.hidden_dim as u64, step);
    step += 1;
    for &v in cell
        .w_self
        .iter()
        .chain(cell.w_msg.iter())
        .chain(cell.w_in.iter())
        .chain(cell.w_tau.iter())
        .chain(cell.b_tau.iter())
    {
        mix(u64::from(v.to_bits()), step);
        step += 1;
    }
    mix(episode.transitions.len() as u64, step);
    step += 1;
    for t in &episode.transitions {
        mix(realm_node_index(t.realm) as u64, step);
        step += 1;
        mix(t.prev_seq, step);
        step += 1;
        mix(t.next_seq, step);
        step += 1;
        mix(t.dt_us, step);
        step += 1;
        mix(t.action_index as u64, step);
        step += 1;
        mix(u64::from(t.old_log_prob.to_bits()), step);
        step += 1;
        mix(t.coupled_dissipation_mj.num() as u64, step);
        step += 1;
        mix(t.coupled_dissipation_mj.den() as u64, step);
        step += 1;
        mix(t.emi_gain.num() as u64, step);
        step += 1;
        mix(t.emi_gain.den() as u64, step);
        step += 1;
        for &f in &t.state_features {
            mix(u64::from(f.to_bits()), step);
            step += 1;
        }
        for chunk in t.witness_digest.chunks_exact(8) {
            let mut b = [0u8; 8];
            b.copy_from_slice(chunk);
            mix(u64::from_le_bytes(b), step);
            step += 1;
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 8..(i + 1) * 8].copy_from_slice(&word.to_le_bytes());
    }
    out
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
            cached_trajectory: None,
            ode_cache_hits: 0,
        }
    }

    /// Number of ODE trajectory cache hits served without re-integrating [`LiquidGraphCell`] (`P60`).
    #[must_use]
    pub const fn ode_cache_hits(&self) -> u64 {
        self.ode_cache_hits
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

    fn hidden_state_3x3_for_step(
        &self,
        prev_state_3xh: &[f32],
        adj_3x3: &Tensor<DefaultBackend, 2>,
        realm: RealmKind,
        features: &[f32],
        dt_us: u64,
        device: &<DefaultBackend as Backend>::Device,
    ) -> Result<(Vec<f32>, Vec<f32>), LiquidPpoRefusal> {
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
        let h_dim = self.cell.hidden_dim;
        let in_dim = self.cell.input_dim;
        let node_idx = realm_node_index(realm);
        let mut u_buf = vec![f32::from(0u8); CROSS_REALM_NODE_COUNT * in_dim];
        u_buf[node_idx * in_dim..(node_idx + 1) * in_dim].copy_from_slice(features);

        let x: Tensor<DefaultBackend, 2> = Tensor::from_data(
            Data::new(
                prev_state_3xh.to_vec(),
                Shape::new([CROSS_REALM_NODE_COUNT, h_dim]),
            ),
            device,
        );
        let u: Tensor<DefaultBackend, 2> = Tensor::from_data(
            Data::new(u_buf, Shape::new([CROSS_REALM_NODE_COUNT, in_dim])),
            device,
        );
        let next_all = self.cell.forward_step(&x, adj_3x3, &u, dt_us)?.into_data().value;
        let active_h = next_all[node_idx * h_dim..(node_idx + 1) * h_dim].to_vec();
        Ok((next_all, active_h))
    }

    /// Roll out the `3x3` cross-realm (`Matter <-> Information <-> Bridge`) continuous-time ODE
    /// trajectory for `episode` once, strictly certified inside Layer 1's `SecondLaw` CBF (`P60`).
    ///
    /// # Errors
    /// Fails closed on unsafe CBF, empty episode, non-monotone `ucrs_seq`, `dt_us == 0`,
    /// dimension mismatch, or non-finite tensor input.
    pub fn rollout_episode_trajectory(
        &self,
        episode: &CrossRealmEpisode,
        cbf: &SecondLawCbfState,
    ) -> Result<CachedOdeTrajectory, LiquidPpoRefusal> {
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
        let fingerprint = episode_ode_fingerprint(&self.cell, episode);
        let device = <DefaultBackend as Backend>::Device::default();
        let adj_3x3 = cross_realm_adjacency_3x3::<DefaultBackend>(&device);
        let mut state_3xh = vec![f32::from(0u8); CROSS_REALM_NODE_COUNT * self.cell.hidden_dim];

        let mut matter_count = 0usize;
        let mut information_count = 0usize;
        let mut bridge_count = 0usize;
        let mut utility_sum_q20: i128 = 0;
        let mut steps: Vec<(Vec<f32>, usize, f32, i128)> =
            Vec::with_capacity(episode.transitions.len());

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
            let (next_state, active_h) = self.hidden_state_3x3_for_step(
                &state_3xh,
                &adj_3x3,
                t.realm,
                &t.state_features,
                t.dt_us,
                &device,
            )?;
            state_3xh = next_state;
            steps.push((active_h, t.action_index, t.old_log_prob, util_q20));
        }

        Ok(CachedOdeTrajectory {
            fingerprint,
            matter_count,
            information_count,
            bridge_count,
            utility_sum_q20,
            steps,
        })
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

    /// Measure exact `Q20` (`2^20 = 1_048_576`) `i128` expected action-selection alignment over
    /// a cached ODE trajectory strictly inside Layer 1's `SecondLaw` CBF (`P60`).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal`] if `cbf` is unsafe, trajectory is empty, or arithmetic overflows.
    pub fn episode_certified_alignment_q20_from_cached(
        &self,
        cached: &CachedOdeTrajectory,
        cbf: &SecondLawCbfState,
    ) -> Result<i128, LiquidPpoRefusal> {
        if !cbf.cbf_safe || !cbf.violations.is_empty() {
            let violations = if cbf.violations.is_empty() {
                vec!["cbf_safe=false".to_string()]
            } else {
                cbf.violations.clone()
            };
            return Err(LiquidPpoRefusal::CbfUnsafe { violations });
        }
        if cached.steps.is_empty() {
            return Err(LiquidPpoRefusal::EmptyEpisode);
        }
        let mut weighted_num: i128 = 0;
        let mut weight_den: i128 = 0;
        for (h_vec, action_idx, _old_log_prob, util_q20) in &cached.steps {
            let (logits, _) = self.logits_and_value(h_vec);
            let probs = softmax_slice(&logits)?;
            let prob_q20 = quantize_unit_prob_q20(probs[*action_idx])?;
            let term = prob_q20.checked_mul(*util_q20).ok_or_else(|| {
                LiquidPpoRefusal::NonFiniteTensor {
                    detail: "Q20 alignment numerator product overflow".to_string(),
                }
            })?;
            weighted_num = weighted_num.checked_add(term).ok_or_else(|| {
                LiquidPpoRefusal::NonFiniteTensor {
                    detail: "Q20 alignment numerator sum overflow".to_string(),
                }
            })?;
            weight_den = weight_den.checked_add(*util_q20).ok_or_else(|| {
                LiquidPpoRefusal::NonFiniteTensor {
                    detail: "Q20 alignment denominator overflow".to_string(),
                }
            })?;
        }
        if weight_den > 0 {
            Ok(weighted_num / weight_den)
        } else {
            Ok(0)
        }
    }

    /// Measure exact `Q20` (`2^20 = 1_048_576`) `i128` expected action-selection alignment over
    /// `episode` strictly inside Layer 1's `SecondLaw` CBF, reusing the cached ODE trajectory
    /// when `episode` matches the last rollout (`P60`).
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal`] if `cbf` is unsafe, episode is empty, or any transition is invalid.
    pub fn episode_certified_alignment_q20(
        &self,
        episode: &CrossRealmEpisode,
        cbf: &SecondLawCbfState,
    ) -> Result<i128, LiquidPpoRefusal> {
        let fp = episode_ode_fingerprint(&self.cell, episode);
        if let Some(cached) = &self.cached_trajectory {
            if cached.fingerprint == fp {
                return self.episode_certified_alignment_q20_from_cached(cached, cbf);
            }
        }
        let rolled = self.rollout_episode_trajectory(episode, cbf)?;
        self.episode_certified_alignment_q20_from_cached(&rolled, cbf)
    }

    /// Measure the policy's expected action-selection probability on the episode's certified
    /// transitions in micro-units (`0..=1_000_000`), derived directly from the exact `Q20` `i128`
    /// readout [`Self::episode_certified_alignment_q20`].
    ///
    /// # Errors
    /// Returns [`LiquidPpoRefusal`] if `cbf` is unsafe, episode is empty, or any transition is invalid.
    pub fn episode_certified_alignment_micro(
        &self,
        episode: &CrossRealmEpisode,
        cbf: &SecondLawCbfState,
    ) -> Result<u64, LiquidPpoRefusal> {
        let q20 = self.episode_certified_alignment_q20(episode, cbf)?;
        if q20 <= 0 {
            return Ok(0);
        }
        let micro = q20.saturating_mul(1_000_000) / UTILITY_LATTICE_Q20;
        u64::try_from(micro).map_err(|_| LiquidPpoRefusal::NonFiniteTensor {
            detail: "micro alignment conversion overflow".to_string(),
        })
    }

    /// Perform one deterministic clipped-surrogate PPO update from a pre-rolled
    /// [`CachedOdeTrajectory`] strictly inside Layer 1's `SecondLaw` CBF (`P60`).
    ///
    /// # Errors
    /// Fails closed on unsafe CBF, empty trajectory, or non-finite logits/parameters.
    pub fn update_from_cached_trajectory(
        &mut self,
        cached: &CachedOdeTrajectory,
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
        if cached.steps.is_empty() {
            return Err(LiquidPpoRefusal::EmptyEpisode);
        }

        // Clipped-surrogate PPO policy + value gradient step (deterministic replay).
        let one_f32 = f32::from(1u8);
        let lo = one_f32 - self.clip_eps;
        let hi = one_f32 + self.clip_eps;
        let inv_n = one_f32 / (cached.steps.len() as f32);
        let mut grad_policy = vec![f32::from(0u8); self.policy_w.len()];
        let mut grad_value = vec![f32::from(0u8); self.value_w.len()];

        for (h_vec, action_idx, old_log_prob, util_q20) in &cached.steps {
            let reward = (*util_q20 as f32) / (UTILITY_LATTICE_Q20 as f32);
            let (logits, value_pred) = self.logits_and_value(h_vec);
            let probs = softmax_slice(&logits)?;
            let prob_a = probs[*action_idx];
            let eps_floor = f32::from(1u8) / (f32::from(1000u16) * f32::from(1000u16));
            let safe_prob = if prob_a > eps_floor { prob_a } else { eps_floor };
            let log_prob = safe_prob.ln();
            let ratio = (log_prob - *old_log_prob).exp();
            let advantage = reward - value_pred;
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

        let count_i128 = i128::try_from(cached.steps.len()).map_err(|_| {
            LiquidPpoRefusal::NonFiniteTensor {
                detail: "episode length overflow".to_string(),
            }
        })?;
        let mean_den = UTILITY_LATTICE_Q20.checked_mul(count_i128).ok_or_else(|| {
            LiquidPpoRefusal::NonFiniteTensor {
                detail: "mean utility denominator overflow".to_string(),
            }
        })?;
        let mean_util = Rational::new(cached.utility_sum_q20, mean_den).map_err(|_| {
            LiquidPpoRefusal::NonFiniteTensor {
                detail: "mean utility rational construction failed".to_string(),
            }
        })?;

        Ok(LiquidPpoUpdateReceipt {
            transitions_processed: cached.steps.len(),
            matter_count: cached.matter_count,
            information_count: cached.information_count,
            bridge_count: cached.bridge_count,
            mean_certified_utility_num: mean_util.num(),
            mean_certified_utility_den: mean_util.den(),
            policy_checksum: deterministic_param_checksum(&self.policy_w, &self.value_w),
        })
    }

    /// Perform one deterministic clipped-surrogate PPO update over a cross-realm `UCRS` episode,
    /// strictly certified inside Layer 1's `SecondLaw` CBF, reusing the cached `3x3` ODE
    /// trajectory on repeated epochs over the same episode (`P49` + `P60`).
    ///
    /// # Errors
    /// Fails closed on unsafe CBF, empty episode, non-monotone `ucrs_seq`, `dt_us == 0`,
    /// dimension mismatch, or non-finite tensor input.
    pub fn update_from_episode(
        &mut self,
        episode: &CrossRealmEpisode,
        cbf: &SecondLawCbfState,
    ) -> Result<LiquidPpoUpdateReceipt, LiquidPpoRefusal> {
        let fp = episode_ode_fingerprint(&self.cell, episode);
        let cache_hit = match &self.cached_trajectory {
            Some(c) => c.fingerprint == fp,
            None => false,
        };
        if cache_hit {
            self.ode_cache_hits = self.ode_cache_hits.saturating_add(1);
            if let Some(cached) = self.cached_trajectory.clone() {
                return self.update_from_cached_trajectory(&cached, cbf);
            }
        }
        let rolled = self.rollout_episode_trajectory(episode, cbf)?;
        let receipt = self.update_from_cached_trajectory(&rolled, cbf)?;
        self.cached_trajectory = Some(rolled);
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DefaultBackend;

    #[test]
    fn batched_rollout_matches_sequential_forward_step_ndarray() {
        let cell = LiquidGraphCell::new_deterministic(4, 6);
        let cbf = SecondLawCbfState::safe();
        let dev = <DefaultBackend as Backend>::Device::default();

        let b_batch = 3usize;
        let n = 3usize;
        let d = 4usize;
        let h = 6usize;
        let k_steps = 4usize;

        let x0_vec: Vec<f32> = (0..(b_batch * n * h))
            .map(|i| ((i % 11) as f32 - 5.0) * 0.05)
            .collect();
        let adj_single = vec![0.0, 0.5, 0.0, 0.5, 0.0, 0.5, 0.0, 0.5, 0.0];
        let mut adj_vec = Vec::with_capacity(b_batch * n * n);
        for _ in 0..b_batch {
            adj_vec.extend_from_slice(&adj_single);
        }

        let x0_3d: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(x0_vec.clone(), Shape::new([b_batch, n, h])), &dev);
        let adj_3d: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(adj_vec, Shape::new([b_batch, n, n])), &dev);

        let dt_steps = vec![20_000u64, 35_000, 15_000, 25_000];
        let mut u_steps_3d = Vec::with_capacity(k_steps);
        let mut u_vecs = Vec::with_capacity(k_steps);
        for step in 0..k_steps {
            let u_vec: Vec<f32> = (0..(b_batch * n * d))
                .map(|i| (((i + step * 3) % 7) as f32 - 3.0) * 0.1)
                .collect();
            u_steps_3d.push(Tensor::from_data(
                Data::new(u_vec.clone(), Shape::new([b_batch, n, d])),
                &dev,
            ));
            u_vecs.push(u_vec);
        }

        let batched = cell
            .forward_rollout_batched_certified_on(&x0_3d, &adj_3d, &u_steps_3d, &dt_steps, &cbf)
            .expect("batched rollout must succeed");
        let batched_vals = batched.into_data().value;

        let adj_2d: Tensor<DefaultBackend, 2> =
            Tensor::from_data(Data::new(adj_single, Shape::new([n, n])), &dev);
        for b in 0..b_batch {
            let x_slice = &x0_vec[b * n * h..(b + 1) * n * h];
            let mut x_2d: Tensor<DefaultBackend, 2> =
                Tensor::from_data(Data::new(x_slice.to_vec(), Shape::new([n, h])), &dev);
            for (step, &dt) in dt_steps.iter().enumerate() {
                let u_slice = &u_vecs[step][b * n * d..(b + 1) * n * d];
                let u_2d: Tensor<DefaultBackend, 2> =
                    Tensor::from_data(Data::new(u_slice.to_vec(), Shape::new([n, d])), &dev);
                x_2d = cell
                    .forward_step_certified_on(&x_2d, &adj_2d, &u_2d, dt, &cbf)
                    .expect("sequential step must succeed");
            }
            let seq_vals = x_2d.into_data().value;
            let got_slice = &batched_vals[b * n * h..(b + 1) * n * h];
            for (g, s) in got_slice.iter().zip(seq_vals.iter()) {
                assert!((g - s).abs() < 1e-5, "mismatch: got={g}, seq={s}");
            }
        }
    }

    #[test]
    fn batched_rollout_refuses_unsafe_cbf_and_zero_dt() {
        let cell = LiquidGraphCell::new_deterministic(2, 4);
        let dev = <DefaultBackend as Backend>::Device::default();
        let x0: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(vec![0.0; 2 * 2 * 4], Shape::new([2, 2, 4])), &dev);
        let adj: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(vec![0.0; 2 * 2 * 2], Shape::new([2, 2, 2])), &dev);
        let u: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(vec![0.1; 2 * 2 * 2], Shape::new([2, 2, 2])), &dev);

        let unsafe_cbf = SecondLawCbfState {
            cbf_safe: false,
            violations: vec!["dissipation_negative".to_string()],
            ..SecondLawCbfState::safe()
        };
        assert!(matches!(
            cell.forward_rollout_batched_certified_on(&x0, &adj, &[u.clone()], &[1000], &unsafe_cbf),
            Err(LiquidPpoRefusal::CbfUnsafe { .. })
        ));
        assert!(matches!(
            cell.forward_rollout_batched_certified_on(
                &x0,
                &adj,
                &[u],
                &[0],
                &SecondLawCbfState::safe()
            ),
            Err(LiquidPpoRefusal::ZeroCausalDeltaT { .. })
        ));
    }

    #[cfg(feature = "gpu")]
    #[test]
    fn batched_rollout_wgpu_b256_matches_ndarray() {
        use crate::{GpuBackend, GpuDevice};
        let cell = LiquidGraphCell::new_deterministic(4, 8);
        let cbf = SecondLawCbfState::safe();
        let b_batch = 256usize;
        let n = 3usize;
        let d = 4usize;
        let h = 8usize;
        let k_steps = 8usize;

        let x0_vec: Vec<f32> = (0..(b_batch * n * h))
            .map(|i| ((i % 13) as f32 - 6.0) * 0.03)
            .collect();
        let adj_single = [0.0f32, 0.5, 0.0, 0.5, 0.0, 0.5, 0.0, 0.5, 0.0];
        let mut adj_vec = Vec::with_capacity(b_batch * n * n);
        for _ in 0..b_batch {
            adj_vec.extend_from_slice(&adj_single);
        }
        let dt_steps = vec![20_000u64; k_steps];

        let cpu_dev = <DefaultBackend as Backend>::Device::default();
        let x0_cpu: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(x0_vec.clone(), Shape::new([b_batch, n, h])), &cpu_dev);
        let adj_cpu: Tensor<DefaultBackend, 3> =
            Tensor::from_data(Data::new(adj_vec.clone(), Shape::new([b_batch, n, n])), &cpu_dev);
        let u_cpu: Vec<Tensor<DefaultBackend, 3>> = (0..k_steps)
            .map(|s| {
                let v: Vec<f32> = (0..(b_batch * n * d))
                    .map(|i| (((i + s) % 9) as f32 - 4.0) * 0.05)
                    .collect();
                Tensor::from_data(Data::new(v, Shape::new([b_batch, n, d])), &cpu_dev)
            })
            .collect();
        let cpu_out = cell
            .forward_rollout_batched_certified_on(&x0_cpu, &adj_cpu, &u_cpu, &dt_steps, &cbf)
            .expect("cpu batched rollout")
            .into_data()
            .value;

        let gpu_dev = GpuDevice::default();
        let x0_gpu: Tensor<GpuBackend, 3> =
            Tensor::from_data(Data::new(x0_vec, Shape::new([b_batch, n, h])), &gpu_dev);
        let adj_gpu: Tensor<GpuBackend, 3> =
            Tensor::from_data(Data::new(adj_vec, Shape::new([b_batch, n, n])), &gpu_dev);
        let u_gpu: Vec<Tensor<GpuBackend, 3>> = (0..k_steps)
            .map(|s| {
                let v: Vec<f32> = (0..(b_batch * n * d))
                    .map(|i| (((i + s) % 9) as f32 - 4.0) * 0.05)
                    .collect();
                Tensor::from_data(Data::new(v, Shape::new([b_batch, n, d])), &gpu_dev)
            })
            .collect();
        let gpu_out = cell
            .forward_rollout_batched_certified_on(&x0_gpu, &adj_gpu, &u_gpu, &dt_steps, &cbf)
            .expect("wgpu batched rollout")
            .into_data()
            .value;

        assert_eq!(cpu_out.len(), gpu_out.len());
        for (c, g) in cpu_out.iter().zip(gpu_out.iter()) {
            assert!((c - g).abs() < 1e-4, "cpu={c} gpu={g}");
        }
    }

    #[cfg(all(feature = "gpu", feature = "autodiff"))]
    #[test]
    fn batched_rollout_autodiff_wgpu_produces_finite_grads() {
        use crate::{GpuAutodiffBackend, GpuDevice};
        let cell = LiquidGraphCell::new_deterministic(4, 8);
        let cbf = SecondLawCbfState::safe();
        let gpu_dev = GpuDevice::default();

        let b_batch = 64usize;
        let n = 3usize;
        let d = 4usize;
        let h = 8usize;
        let x0: Tensor<GpuAutodiffBackend, 3> = Tensor::from_data(
            Data::new(vec![0.1; b_batch * n * h], Shape::new([b_batch, n, h])),
            &gpu_dev,
        )
        .require_grad();
        let adj: Tensor<GpuAutodiffBackend, 3> = Tensor::from_data(
            Data::new(vec![0.25; b_batch * n * n], Shape::new([b_batch, n, n])),
            &gpu_dev,
        );
        let u_steps: Vec<Tensor<GpuAutodiffBackend, 3>> = (0..4)
            .map(|_| {
                Tensor::from_data(
                    Data::new(vec![0.05; b_batch * n * d], Shape::new([b_batch, n, d])),
                    &gpu_dev,
                )
            })
            .collect();
        let out = cell
            .forward_rollout_batched_certified_on(
                &x0,
                &adj,
                &u_steps,
                &[20_000, 20_000, 20_000, 20_000],
                &cbf,
            )
            .expect("autodiff wgpu rollout");
        let loss = out.clone().mul(out).mean();
        let grads = loss.backward();
        let x0_grad = x0.grad(&grads).expect("x0 grad must exist");
        let grad_vals = x0_grad.into_data().value;
        assert_eq!(grad_vals.len(), b_batch * n * h);
        assert!(grad_vals.iter().all(|v| v.is_finite()));
        assert!(grad_vals.iter().any(|&v| v.abs() > 0.0));
    }

    fn eval_sdf_and_cliff_probes<B: Backend<FloatElem = f32>>(device: &B::Device) {
        let eps = 1e-3f32;
        // Unit-gradient SDF phi(x) = ||x||_2 at (3.0, 4.0) and (-5.0, 12.0): ||grad|| = 1.
        let pts = [(3.0f32, 4.0f32), (-5.0f32, 12.0f32)];
        let mut sdf_pos = Vec::new();
        let mut sdf_neg = Vec::new();
        for &(x0, x1) in &pts {
            sdf_pos.push(((x0 + eps).powi(2) + x1.powi(2)).sqrt());
            sdf_pos.push((x0.powi(2) + (x1 + eps).powi(2)).sqrt());
            sdf_neg.push(((x0 - eps).powi(2) + x1.powi(2)).sqrt());
            sdf_neg.push((x0.powi(2) + (x1 - eps).powi(2)).sqrt());
        }
        let t_pos: Tensor<B, 2> = Tensor::from_data(Data::new(sdf_pos, Shape::new([2, 2])), device);
        let t_neg: Tensor<B, 2> = Tensor::from_data(Data::new(sdf_neg, Shape::new([2, 2])), device);
        let unit_defect = eikonal_barrier_penalty_on(&t_pos, &t_neg, eps, Some(1e-2))
            .expect("unit-gradient SDF must pass Eikonal gate")
            .into_data()
            .value[0];
        assert!(unit_defect < 1e-5, "expected ~0 defect, got {unit_defect}");

        // Steep CoupledBilinear cliff phi(x) = 10 * x0 * x1 at (1.0, 1.0): ||grad|| = sqrt(200),
        // Eikonal defect = (sqrt(200) - 1)^2 ~= 172.7 > 10.0 -> must penalize and reject.
        let cliff_pos = vec![10.0 * (1.0 + eps) * 1.0, 10.0 * 1.0 * (1.0 + eps)];
        let cliff_neg = vec![10.0 * (1.0 - eps) * 1.0, 10.0 * 1.0 * (1.0 - eps)];
        let c_pos: Tensor<B, 2> = Tensor::from_data(Data::new(cliff_pos, Shape::new([1, 2])), device);
        let c_neg: Tensor<B, 2> = Tensor::from_data(Data::new(cliff_neg, Shape::new([1, 2])), device);
        let raw_cliff_defect = eikonal_barrier_penalty_on(&c_pos, &c_neg, eps, None)
            .expect("unbounded penalty returns defect")
            .into_data()
            .value[0];
        assert!(raw_cliff_defect > 10.0, "cliff defect={raw_cliff_defect}");
        assert!(matches!(
            eikonal_barrier_penalty_on(&c_pos, &c_neg, eps, Some(10.0)),
            Err(LiquidPpoRefusal::CbfUnsafe { .. })
        ));
    }

    #[test]
    fn eikonal_barrier_accepts_unit_sdf_and_rejects_steep_cliff_ndarray() {
        let dev = <DefaultBackend as Backend>::Device::default();
        eval_sdf_and_cliff_probes::<DefaultBackend>(&dev);
    }

    #[cfg(feature = "gpu")]
    #[test]
    fn eikonal_barrier_accepts_unit_sdf_and_rejects_steep_cliff_wgpu() {
        use crate::{GpuBackend, GpuDevice};
        let dev = GpuDevice::default();
        eval_sdf_and_cliff_probes::<GpuBackend>(&dev);
    }

    #[cfg(all(feature = "gpu", feature = "autodiff"))]
    #[test]
    fn eikonal_barrier_autodiff_wgpu_produces_finite_grads() {
        use crate::{GpuAutodiffBackend, GpuDevice};
        let dev = GpuDevice::default();
        let phi_pos: Tensor<GpuAutodiffBackend, 2> =
            Tensor::from_data(Data::new(vec![1.01, 2.02, 3.01, 4.02], Shape::new([2, 2])), &dev)
                .require_grad();
        let phi_neg: Tensor<GpuAutodiffBackend, 2> =
            Tensor::from_data(Data::new(vec![0.99, 1.98, 2.99, 3.98], Shape::new([2, 2])), &dev);
        let penalty = eikonal_barrier_penalty_on(&phi_pos, &phi_neg, 1e-2, None)
            .expect("autodiff eikonal penalty");
        let grads = penalty.backward();
        let g = phi_pos.grad(&grads).expect("phi_pos grad").into_data().value;
        assert_eq!(g.len(), 4);
        assert!(g.iter().all(|v| v.is_finite()));
        assert!(g.iter().any(|&v| v.abs() > 0.0));
    }
}
