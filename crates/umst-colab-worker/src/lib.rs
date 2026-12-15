// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `P56` — Stateless Post-Quantum Level-5 Ephemeral Compute Worker (`umst-colab-worker`).
//!
//! Security & sovereignty invariants:
//! - `#![forbid(unsafe_code)]`, zero Python, zero SSH, zero network sockets, zero client/project
//!   identifiers on the wire or in binary strings.
//! - Verifies dispatcher `ML-DSA-65` signature and constant-time `BLAKE3` MAC before decrypting
//!   `ML-KEM-1024` + `BLAKE3` Keyed XOF job payloads in RAM (`umst_math::pq_job_bundle`).
//! - Executes blinded dimensionless numerical kernels (`BlindedDenseLinear` or Layer-1-CBF-certified
//!   `LiquidGraphStep` over `umst_algebra_burn`), signs return bundles with a fresh ephemeral
//!   per-job `ML-DSA-65` keypair bound to `input_bundle_sha256`, and scrubs key buffers in RAM.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::sync::atomic::{compiler_fence, Ordering};

use serde::{Deserialize, Serialize};
use umst_algebra_burn::burn::tensor::{backend::Backend, Data, Shape, Tensor};
use umst_algebra_burn::{DefaultBackend, LiquidGraphCell, LiquidPpoRefusal, SecondLawCbfState};
use umst_math::pq_job_bundle::{
    pack_result_envelope, unpack_job_envelope, PqJobBundleError, PqJobEnvelope,
};

/// Dimensionless numerical kernel selector (zero free-text identifiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerJobKind {
    /// Solve a blinded dense linear system `A_tilde * y_tilde = b_tilde`.
    BlindedDenseLinear,
    /// Execute one certified continuous-time `LiquidGraphCell` step on Burn backend.
    LiquidGraphStep,
}

/// Dimensionless numeric job payload decrypted from a verified [`PqJobEnvelope`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkerJobPayload {
    /// Selected numerical kernel.
    pub kind: WorkerJobKind,
    /// Matrix or graph node count `N > 0`.
    pub dim_n: u32,
    /// Row-major `N x N` matrix (`A_tilde` or graph adjacency).
    pub matrix_row_major: Vec<f64>,
    /// Length-`N` right-hand side vector `b_tilde` (for `BlindedDenseLinear`).
    pub rhs: Vec<f64>,
    /// Flattened `N x H` state matrix (for `LiquidGraphStep`).
    pub state_rows: Vec<f32>,
    /// Flattened `N x D` input matrix (for `LiquidGraphStep`).
    pub input_rows: Vec<f32>,
    /// Input feature dimension `D` (for `LiquidGraphStep`).
    pub input_dim: u32,
    /// Hidden state dimension `H` (for `LiquidGraphStep`).
    pub hidden_dim: u32,
    /// Causal time step in microseconds `dt_us > 0` (for `LiquidGraphStep`).
    pub dt_us: u64,
    /// Exact rational relative residual tolerance numerator (`>= 0`).
    pub max_residual_tol_num: u64,
    /// Exact rational relative residual tolerance denominator (`> 0`).
    pub max_residual_tol_den: u64,
}

/// Dimensionless numeric result payload encrypted into a signed [`PqResultEnvelope`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkerResultPayload {
    /// Kernel that produced this result.
    pub kind: WorkerJobKind,
    /// Matrix or graph node count `N`.
    pub dim_n: u32,
    /// Blinded linear solution `y_tilde` (for `BlindedDenseLinear`).
    pub solution: Vec<f64>,
    /// Updated `N x H` graph state (for `LiquidGraphStep`).
    pub next_state: Vec<f32>,
    /// Measured relative infinity-norm residual scaled by `1_000_000`.
    pub residual_inf_micro: u64,
    /// Backend tag (`0 = NdArray`, `1 = Wgpu`).
    pub backend_tag: u8,
}

/// Typed fail-closed error for [`execute_encrypted_job_bytes`] and numerical kernels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerError {
    /// Cryptographic envelope verification, MAC, decryption, or packing failed.
    Crypto(PqJobBundleError),
    /// Layer 1/2 `LiquidGraphCell` refusal (CBF unsafe, zero `dt_us`, non-finite, dimension).
    Liquid(LiquidPpoRefusal),
    /// Payload JSON serialization or deserialization failed.
    PayloadEncoding(String),
    /// Matrix, vector, or tensor dimensions were zero or inconsistent.
    InvalidDimensions(&'static str),
    /// Non-finite (`NaN` / `±inf`) numerical input or output encountered.
    NonFiniteValue(&'static str),
    /// Linear system pivot was zero (singular or rank-deficient matrix).
    SingularMatrix {
        /// Column index where pivot collapsed.
        col: usize,
    },
    /// Computed linear solution exceeded the exact rational relative residual ceiling.
    ResidualExceeded {
        /// Relative infinity-norm residual scaled by `1_000_000`.
        residual_micro: u64,
    },
    /// File I/O or key file decoding error.
    Io(String),
}

impl fmt::Display for WorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crypto(e) => write!(f, "crypto envelope error: {e}"),
            Self::Liquid(e) => write!(f, "liquid graph refusal: {e}"),
            Self::PayloadEncoding(msg) => write!(f, "payload encoding error: {msg}"),
            Self::InvalidDimensions(msg) => write!(f, "invalid dimensions: {msg}"),
            Self::NonFiniteValue(msg) => write!(f, "non-finite numerical value: {msg}"),
            Self::SingularMatrix { col } => write!(f, "singular matrix at pivot column {col}"),
            Self::ResidualExceeded { residual_micro } => {
                write!(f, "relative residual exceeded tolerance ({residual_micro}e-6)")
            }
            Self::Io(msg) => write!(f, "worker I/O error: {msg}"),
        }
    }
}

impl std::error::Error for WorkerError {}

impl From<PqJobBundleError> for WorkerError {
    fn from(value: PqJobBundleError) -> Self {
        Self::Crypto(value)
    }
}

impl From<LiquidPpoRefusal> for WorkerError {
    fn from(value: LiquidPpoRefusal) -> Self {
        Self::Liquid(value)
    }
}

fn scrub_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        *b = 0;
    }
    let _ = black_box(&*buf);
    compiler_fence(Ordering::SeqCst);
}

/// Solve a blinded dense linear system `A * y = b` via Gaussian elimination with partial pivoting
/// and verify the relative infinity-norm residual against `tol_num / tol_den`.
///
/// # Errors
///
/// Fails closed on zero/mismatched dimensions, non-finite inputs, singular pivots, or residuals
/// exceeding `tol_num / tol_den`.
pub fn solve_blinded_dense_linear(
    n: usize,
    a_row_major: &[f64],
    b: &[f64],
    tol_num: u64,
    tol_den: u64,
) -> Result<(Vec<f64>, u64), WorkerError> {
    if n == 0 {
        return Err(WorkerError::InvalidDimensions("dim_n must be > 0"));
    }
    let expected_a = n
        .checked_mul(n)
        .ok_or(WorkerError::InvalidDimensions("dim_n * dim_n overflow"))?;
    if a_row_major.len() != expected_a {
        return Err(WorkerError::InvalidDimensions(
            "matrix_row_major.len() != dim_n * dim_n",
        ));
    }
    if b.len() != n {
        return Err(WorkerError::InvalidDimensions("rhs.len() != dim_n"));
    }
    if tol_den == 0 {
        return Err(WorkerError::InvalidDimensions(
            "max_residual_tol_den must be > 0",
        ));
    }
    if a_row_major.iter().any(|v| !v.is_finite()) || b.iter().any(|v| !v.is_finite()) {
        return Err(WorkerError::NonFiniteValue(
            "non-finite entry in linear system input",
        ));
    }

    let zero = f64::from(0u8);
    let one = f64::from(1u8);
    let mut mat = a_row_major.to_vec();
    let mut rhs = b.to_vec();

    // Forward elimination with partial pivoting.
    for k in 0..n {
        let mut pivot_row = k;
        let mut pivot_abs = mat[k * n + k].abs();
        for r in (k + 1)..n {
            let cand = mat[r * n + k].abs();
            if cand > pivot_abs {
                pivot_abs = cand;
                pivot_row = r;
            }
        }
        if !pivot_abs.is_finite() || pivot_abs == zero {
            return Err(WorkerError::SingularMatrix { col: k });
        }
        if pivot_row != k {
            for c in k..n {
                mat.swap(k * n + c, pivot_row * n + c);
            }
            rhs.swap(k, pivot_row);
        }
        let pivot = mat[k * n + k];
        for r in (k + 1)..n {
            let factor = mat[r * n + k] / pivot;
            if !factor.is_finite() {
                return Err(WorkerError::NonFiniteValue("non-finite elimination factor"));
            }
            mat[r * n + k] = zero;
            for c in (k + 1)..n {
                mat[r * n + c] -= factor * mat[k * n + c];
            }
            rhs[r] -= factor * rhs[k];
        }
    }

    // Back substitution.
    let mut y = vec![zero; n];
    for k in (0..n).rev() {
        let mut sum = rhs[k];
        for c in (k + 1)..n {
            sum -= mat[k * n + c] * y[c];
        }
        let diag = mat[k * n + k];
        if !diag.is_finite() || diag == zero {
            return Err(WorkerError::SingularMatrix { col: k });
        }
        let val = sum / diag;
        if !val.is_finite() {
            return Err(WorkerError::NonFiniteValue("non-finite solution entry"));
        }
        y[k] = val;
    }

    // Compute infinity-norm relative residual ||A*y - b||_inf / max(||b||_inf, 1).
    let mut b_inf = one;
    for &bi in b {
        let ab = bi.abs();
        if ab > b_inf {
            b_inf = ab;
        }
    }
    let mut res_inf = zero;
    for r in 0..n {
        let mut ax = zero;
        for c in 0..n {
            ax += a_row_major[r * n + c] * y[c];
        }
        let err = (ax - b[r]).abs();
        if !err.is_finite() {
            return Err(WorkerError::NonFiniteValue("non-finite residual"));
        }
        if err > res_inf {
            res_inf = err;
        }
    }
    let rel_res = res_inf / b_inf;
    let tol = (tol_num as f64) / (tol_den as f64);
    let micro_scale = f64::from(1_000_000u32);
    let residual_micro = (rel_res * micro_scale).round() as u64;
    if !rel_res.is_finite() || rel_res > tol {
        return Err(WorkerError::ResidualExceeded { residual_micro });
    }

    Ok((y, residual_micro))
}

/// Execute one Layer-1-CBF-certified `LiquidGraphCell` step over `DefaultBackend` (`NdArray`).
///
/// # Errors
///
/// Fails closed on dimension mismatch, non-finite input, or `LiquidPpoRefusal`.
pub fn run_liquid_graph_step(
    n: usize,
    input_dim: usize,
    hidden_dim: usize,
    adj_row_major: &[f64],
    state_rows: &[f32],
    input_rows: &[f32],
    dt_us: u64,
) -> Result<Vec<f32>, WorkerError> {
    if n == 0 || input_dim == 0 || hidden_dim == 0 {
        return Err(WorkerError::InvalidDimensions(
            "dim_n, input_dim, and hidden_dim must be > 0",
        ));
    }
    if adj_row_major.len() != n.saturating_mul(n) {
        return Err(WorkerError::InvalidDimensions(
            "matrix_row_major.len() != dim_n * dim_n",
        ));
    }
    if state_rows.len() != n.saturating_mul(hidden_dim) {
        return Err(WorkerError::InvalidDimensions(
            "state_rows.len() != dim_n * hidden_dim",
        ));
    }
    if input_rows.len() != n.saturating_mul(input_dim) {
        return Err(WorkerError::InvalidDimensions(
            "input_rows.len() != dim_n * input_dim",
        ));
    }
    if adj_row_major.iter().any(|v| !v.is_finite())
        || state_rows.iter().any(|v| !v.is_finite())
        || input_rows.iter().any(|v| !v.is_finite())
    {
        return Err(WorkerError::NonFiniteValue(
            "non-finite entry in liquid graph input",
        ));
    }

    let cell = LiquidGraphCell::new_deterministic(input_dim, hidden_dim);
    let device = <DefaultBackend as Backend>::Device::default();
    let adj_f32: Vec<f32> = adj_row_major.iter().map(|&v| v as f32).collect();
    let x: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(state_rows.to_vec(), Shape::new([n, hidden_dim])), &device);
    let adj: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(adj_f32, Shape::new([n, n])), &device);
    let u: Tensor<DefaultBackend, 2> =
        Tensor::from_data(Data::new(input_rows.to_vec(), Shape::new([n, input_dim])), &device);

    let cbf = SecondLawCbfState::safe();
    let next = cell.forward_step_certified_on::<DefaultBackend>(&x, &adj, &u, dt_us, &cbf)?;
    Ok(next.into_data().value)
}

/// Execute an end-to-end encrypted PQ Level-5 job wire buffer in RAM and return the signed,
/// encrypted PQ Level-5 result wire buffer.
///
/// # Errors
///
/// Fails closed on any signature, MAC, decryption, payload decoding, or numerical kernel error.
pub fn execute_encrypted_job_bytes(
    job_wire_bytes: &[u8],
    worker_kem_sk: &[u8],
    dispatcher_sign_pk: &[u8],
    node0_kem_pk: &[u8],
) -> Result<Vec<u8>, WorkerError> {
    let job_env = PqJobEnvelope::from_json_bytes(job_wire_bytes)?;
    let unpacked = unpack_job_envelope(&job_env, worker_kem_sk, dispatcher_sign_pk)?;
    let payload: WorkerJobPayload = serde_json::from_slice(&unpacked.plaintext)
        .map_err(|e| WorkerError::PayloadEncoding(format!("parse job payload: {e}")))?;

    let n = payload.dim_n as usize;
    let result_payload = match payload.kind {
        WorkerJobKind::BlindedDenseLinear => {
            let (solution, residual_inf_micro) = solve_blinded_dense_linear(
                n,
                &payload.matrix_row_major,
                &payload.rhs,
                payload.max_residual_tol_num,
                payload.max_residual_tol_den,
            )?;
            WorkerResultPayload {
                kind: WorkerJobKind::BlindedDenseLinear,
                dim_n: payload.dim_n,
                solution,
                next_state: Vec::new(),
                residual_inf_micro,
                backend_tag: 0,
            }
        }
        WorkerJobKind::LiquidGraphStep => {
            let next_state = run_liquid_graph_step(
                n,
                payload.input_dim as usize,
                payload.hidden_dim as usize,
                &payload.matrix_row_major,
                &payload.state_rows,
                &payload.input_rows,
                payload.dt_us,
            )?;
            WorkerResultPayload {
                kind: WorkerJobKind::LiquidGraphStep,
                dim_n: payload.dim_n,
                solution: Vec::new(),
                next_state,
                residual_inf_micro: 0,
                backend_tag: 0,
            }
        }
    };

    let result_bytes = serde_json::to_vec(&result_payload)
        .map_err(|e| WorkerError::PayloadEncoding(format!("serialize result payload: {e}")))?;
    let result_env = pack_result_envelope(
        unpacked.ucrs_seq.saturating_add(1),
        &unpacked.job_id,
        unpacked.input_bundle_sha256,
        &result_bytes,
        node0_kem_pk,
    )?;
    Ok(result_env.to_json_bytes()?)
}

/// Read an encrypted job envelope and key files (e.g. from `/dev/shm`), execute the blinded
/// numerical kernel, write the encrypted result envelope atomically, and scrub secret key RAM.
///
/// # Errors
///
/// Fails closed on any I/O, cryptographic, or numerical error without writing partial output.
pub fn execute_encrypted_job_files(
    in_path: &Path,
    out_path: &Path,
    worker_kem_sk_path: &Path,
    dispatcher_sign_pk_path: &Path,
    node0_kem_pk_path: &Path,
) -> Result<(), WorkerError> {
    let job_wire = fs::read(in_path)
        .map_err(|e| WorkerError::Io(format!("read input {}: {e}", in_path.display())))?;
    let mut worker_sk = fs::read(worker_kem_sk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read worker KEM sk {}: {e}",
            worker_kem_sk_path.display()
        ))
    })?;
    let dispatcher_pk = fs::read(dispatcher_sign_pk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read dispatcher sign pk {}: {e}",
            dispatcher_sign_pk_path.display()
        ))
    })?;
    let node0_pk = fs::read(node0_kem_pk_path).map_err(|e| {
        WorkerError::Io(format!(
            "read node0 KEM pk {}: {e}",
            node0_kem_pk_path.display()
        ))
    })?;

    let result = execute_encrypted_job_bytes(&job_wire, &worker_sk, &dispatcher_pk, &node0_pk);
    scrub_bytes(&mut worker_sk);
    let out_bytes = result?;

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                WorkerError::Io(format!("create output dir {}: {e}", parent.display()))
            })?;
        }
    }
    let tmp_path = out_path.with_extension("tmp");
    fs::write(&tmp_path, &out_bytes)
        .map_err(|e| WorkerError::Io(format!("write tmp {}: {e}", tmp_path.display())))?;
    fs::rename(&tmp_path, out_path).map_err(|e| {
        WorkerError::Io(format!(
            "rename {} -> {}: {e}",
            tmp_path.display(),
            out_path.display()
        ))
    })
}
