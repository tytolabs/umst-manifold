// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Fixed-size block tensors per adaptive level (`ATLAS-BURN-BLOCKS`).
//!
//! Provides deterministic gather/scatter transfers for `Substitute` (fine refinement) and
//! `Coarsen` (restriction), paired with a forward-error grade bounding transfer residual.

use core::fmt;

/// Forward-error grade carried by block gather/scatter operations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForwardErrorGrade {
    /// Relative forward-error upper bound `||y_hat - y||_inf / max(||y||_inf, 1)`.
    pub rel_bound: f64,
    /// Number of floating-point accumulations contributing to the bound.
    pub ops: usize,
}

/// Fixed-size block tensor living at a single refinement level.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockTensor {
    /// Adaptive level index.
    pub level: u32,
    /// Fixed number of entries per block.
    pub block_len: usize,
    /// Contiguous storage of `n_blocks * block_len` scalars.
    pub data: Vec<f64>,
}

/// Typed refusals for [`BlockTensor`] gather/scatter operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockTensorRefusal {
    /// Block length must be positive.
    ZeroBlockLen,
    /// Data length is not a multiple of `block_len`.
    MisalignedData {
        /// Length of `data`.
        len: usize,
        /// Declared `block_len`.
        block_len: usize,
    },
    /// Requested block index is out of bounds.
    BlockOutOfBounds {
        /// Requested block index.
        index: usize,
        /// Available block count.
        n_blocks: usize,
    },
    /// Non-finite scalar encountered in block tensor.
    NonFiniteEntry,
}

impl fmt::Display for BlockTensorRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroBlockLen => write!(f, "block_len must be positive"),
            Self::MisalignedData { len, block_len } => {
                write!(f, "data len {len} not divisible by block_len {block_len}")
            }
            Self::BlockOutOfBounds { index, n_blocks } => {
                write!(f, "block index {index} out of bounds (n_blocks={n_blocks})")
            }
            Self::NonFiniteEntry => write!(f, "non-finite entry in block tensor"),
        }
    }
}

impl std::error::Error for BlockTensorRefusal {}

impl BlockTensor {
    /// Construct a validated fixed-size block tensor for `level`.
    pub fn new(level: u32, block_len: usize, data: Vec<f64>) -> Result<Self, BlockTensorRefusal> {
        if block_len == 0 {
            return Err(BlockTensorRefusal::ZeroBlockLen);
        }
        if data.len() % block_len != 0 {
            return Err(BlockTensorRefusal::MisalignedData {
                len: data.len(),
                block_len,
            });
        }
        if data.iter().any(|v| !v.is_finite()) {
            return Err(BlockTensorRefusal::NonFiniteEntry);
        }
        Ok(Self {
            level,
            block_len,
            data,
        })
    }

    /// Number of fixed-size blocks stored at this level.
    #[must_use]
    pub fn block_count(&self) -> usize {
        self.data.len() / self.block_len
    }

    /// Gather blocks listed in `indices` into a finer (`Substitute`) block tensor, conserving block sums.
    pub fn gather_substitute(
        &self,
        indices: &[usize],
    ) -> Result<(Self, ForwardErrorGrade), BlockTensorRefusal> {
        let n_blocks = self.block_count();
        let mut out = Vec::with_capacity(indices.len() * self.block_len);
        for &idx in indices {
            if idx >= n_blocks {
                return Err(BlockTensorRefusal::BlockOutOfBounds {
                    index: idx,
                    n_blocks,
                });
            }
            let start = idx * self.block_len;
            out.extend_from_slice(&self.data[start..start + self.block_len]);
        }
        let ops = out.len();
        let rel_bound = (ops as f64) * f64::EPSILON;
        Ok((
            Self {
                level: self.level.saturating_add(1),
                block_len: self.block_len,
                data: out,
            },
            ForwardErrorGrade { rel_bound, ops },
        ))
    }

    /// Scatter-average pairs of child blocks into coarser (`Coarsen`) parent blocks.
    pub fn scatter_coarsen(
        &self,
        pairs: &[(usize, usize)],
    ) -> Result<(Self, ForwardErrorGrade), BlockTensorRefusal> {
        let n_blocks = self.block_count();
        let half = f64::from(1_i32) / f64::from(2_i32);
        let mut out = Vec::with_capacity(pairs.len() * self.block_len);
        for &(a, b) in pairs {
            if a >= n_blocks {
                return Err(BlockTensorRefusal::BlockOutOfBounds { index: a, n_blocks });
            }
            if b >= n_blocks {
                return Err(BlockTensorRefusal::BlockOutOfBounds { index: b, n_blocks });
            }
            let sa = a * self.block_len;
            let sb = b * self.block_len;
            for k in 0..self.block_len {
                out.push((self.data[sa + k] + self.data[sb + k]) * half);
            }
        }
        let ops = out.len() * 2;
        let rel_bound = (ops as f64) * f64::EPSILON;
        Ok((
            Self {
                level: self.level.saturating_sub(1),
                block_len: self.block_len,
                data: out,
            },
            ForwardErrorGrade { rel_bound, ops },
        ))
    }
}
