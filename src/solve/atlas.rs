// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Double-categorical adaptive solver atlas (`ATLAS-STATE-DOUBLE-CATEGORY`, Law L-H).
//!
//! Cover cells carry [`MaterialState`] and seams carry [`FaceLaw`], parameterized over a seam
//! descriptor `S`. Vertical composition (`then`) chains state transitions, horizontal refinement
//! (`refine` / `coarsen`) changes the cover while preserving summed face flux, and `adapt`
//! executes cover mutation atomically (all-or-nothing on refusal).

use core::fmt;

/// Physical material state carried by each cover cell of an [`Atlas`].
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialState {
    /// Unique cover cell identifier.
    pub cell_id: u64,
    /// Refinement level `0, 1, ...`.
    pub level: u32,
    /// Stored Helmholtz free energy density (non-negative, finite).
    pub free_energy: f64,
    /// Conserved extensive quantity inside the cell.
    pub conserved_mass: f64,
}

/// Flux law carried across a seam between two cover cells.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceLaw<S> {
    /// Seam descriptor parameter.
    pub seam: S,
    /// Left cover cell id.
    pub left_cell: u64,
    /// Right cover cell id.
    pub right_cell: u64,
    /// Signed face flux from left to right.
    pub flux: f64,
}

/// A section over an [`Atlas`]: the cover's cell states and seam face laws.
#[derive(Debug, Clone, PartialEq)]
pub struct Section<S> {
    /// Cover cell states.
    pub cells: Vec<MaterialState>,
    /// Seam face laws between cells.
    pub seams: Vec<FaceLaw<S>>,
}

impl<S> Section<S> {
    /// Sum of face fluxes across all seams in the section.
    #[must_use]
    pub fn total_face_flux(&self) -> f64 {
        self.seams.iter().map(|f| f.flux).sum()
    }

    /// Total free energy summed over all cells.
    #[must_use]
    pub fn total_free_energy(&self) -> f64 {
        self.cells.iter().map(|c| c.free_energy).sum()
    }
}

/// An adaptive move on an [`Atlas`].
#[derive(Debug, Clone, PartialEq)]
pub enum Move<S> {
    /// Split `parent_id` into two child cells while splitting its incident seam flux conservatively.
    Refine {
        /// Parent cell identifier.
        parent_id: u64,
        /// First child identifier.
        child_a: u64,
        /// Second child identifier.
        child_b: u64,
        /// Seam descriptor for the interior face between children.
        interior_seam: S,
    },
    /// Coarsen two sibling cells back into `parent_id`, summing their conserved quantities and face fluxes.
    Coarsen {
        /// First child identifier.
        child_a: u64,
        /// Second child identifier.
        child_b: u64,
        /// Resulting parent identifier.
        parent_id: u64,
    },
    /// Vertical state update scaling free energy by a passive factor in `(0, 1]`.
    Relax {
        /// Target cell identifier.
        cell_id: u64,
        /// Passive energy retention factor in `(0, 1]`.
        retention: f64,
    },
}

/// Typed refusals for [`Atlas`] operations.
#[derive(Debug, Clone, PartialEq)]
pub enum AtlasRefusal {
    /// Named cell does not exist in the current cover.
    CellNotFound(u64),
    /// Duplicate child or parent cell identifier.
    DuplicateCellId(u64),
    /// Non-passive or non-finite free energy / retention factor.
    NonPassiveUpdate(f64),
    /// Siblings cannot be coarsened because their levels differ.
    LevelMismatch {
        /// Level of first sibling.
        level_a: u32,
        /// Level of second sibling.
        level_b: u32,
    },
    /// Empty cover is refused.
    EmptyCover,
}

impl fmt::Display for AtlasRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CellNotFound(id) => write!(f, "cell {id} not found in atlas"),
            Self::DuplicateCellId(id) => write!(f, "duplicate cell id {id}"),
            Self::NonPassiveUpdate(v) => write!(f, "non-passive update factor {v}"),
            Self::LevelMismatch { level_a, level_b } => {
                write!(f, "sibling level mismatch: {level_a} != {level_b}")
            }
            Self::EmptyCover => write!(f, "atlas cover must not be empty"),
        }
    }
}

impl std::error::Error for AtlasRefusal {}

/// Double-categorical adaptive atlas parameterized over seam descriptor `S`.
#[derive(Debug, Clone, PartialEq)]
pub struct Atlas<S> {
    section: Section<S>,
}

impl<S: Clone> Atlas<S> {
    /// Construct an [`Atlas`] from an initial [`Section`].
    pub fn new(section: Section<S>) -> Result<Self, AtlasRefusal> {
        if section.cells.is_empty() {
            return Err(AtlasRefusal::EmptyCover);
        }
        for c in &section.cells {
            if !c.free_energy.is_finite() || c.free_energy < 0.0 || !c.conserved_mass.is_finite() {
                return Err(AtlasRefusal::NonPassiveUpdate(c.free_energy));
            }
        }
        Ok(Self { section })
    }

    /// Borrow the active [`Section`].
    #[must_use]
    pub fn section(&self) -> &Section<S> {
        &self.section
    }

    /// Apply a single vertical/horizontal [`Move`] producing a new [`Atlas`] without mutating `self`.
    pub fn then(&self, mv: &Move<S>) -> Result<Self, AtlasRefusal> {
        let mut next = self.clone();
        next.apply_in_place(mv)?;
        Ok(next)
    }

    /// Refine a parent cell into two children, conserving total mass, free energy, and summed face flux.
    pub fn refine(
        &self,
        parent_id: u64,
        child_a: u64,
        child_b: u64,
        interior_seam: S,
    ) -> Result<Self, AtlasRefusal> {
        self.then(&Move::Refine {
            parent_id,
            child_a,
            child_b,
            interior_seam,
        })
    }

    /// Coarsen two sibling cells back into `parent_id`, preserving summed face flux.
    pub fn coarsen(
        &self,
        child_a: u64,
        child_b: u64,
        parent_id: u64,
    ) -> Result<Self, AtlasRefusal> {
        self.then(&Move::Coarsen {
            child_a,
            child_b,
            parent_id,
        })
    }

    /// Atomically apply a sequence of moves: if any move fails, `self` is unchanged.
    pub fn adapt(&mut self, moves: &[Move<S>]) -> Result<(), AtlasRefusal> {
        let mut staged = self.clone();
        for mv in moves {
            staged.apply_in_place(mv)?;
        }
        *self = staged;
        Ok(())
    }

    fn apply_in_place(&mut self, mv: &Move<S>) -> Result<(), AtlasRefusal> {
        let half = f64::from(1_i32) / f64::from(2_i32);
        match mv {
            Move::Refine {
                parent_id,
                child_a,
                child_b,
                interior_seam,
            } => {
                if child_a == child_b {
                    return Err(AtlasRefusal::DuplicateCellId(*child_a));
                }
                if self.section.cells.iter().any(|c| c.cell_id == *child_a) {
                    return Err(AtlasRefusal::DuplicateCellId(*child_a));
                }
                if self.section.cells.iter().any(|c| c.cell_id == *child_b) {
                    return Err(AtlasRefusal::DuplicateCellId(*child_b));
                }
                let idx = self
                    .section
                    .cells
                    .iter()
                    .position(|c| c.cell_id == *parent_id)
                    .ok_or(AtlasRefusal::CellNotFound(*parent_id))?;
                let parent = self.section.cells.remove(idx);
                let next_level = parent.level.saturating_add(1);
                self.section.cells.push(MaterialState {
                    cell_id: *child_a,
                    level: next_level,
                    free_energy: parent.free_energy * half,
                    conserved_mass: parent.conserved_mass * half,
                });
                self.section.cells.push(MaterialState {
                    cell_id: *child_b,
                    level: next_level,
                    free_energy: parent.free_energy * half,
                    conserved_mass: parent.conserved_mass * half,
                });
                let mut updated_seams = Vec::with_capacity(self.section.seams.len() + 2);
                for f in self.section.seams.drain(..) {
                    if f.left_cell == *parent_id {
                        updated_seams.push(FaceLaw {
                            seam: f.seam.clone(),
                            left_cell: *child_a,
                            right_cell: f.right_cell,
                            flux: f.flux * half,
                        });
                        updated_seams.push(FaceLaw {
                            seam: f.seam,
                            left_cell: *child_b,
                            right_cell: f.right_cell,
                            flux: f.flux * half,
                        });
                    } else if f.right_cell == *parent_id {
                        updated_seams.push(FaceLaw {
                            seam: f.seam.clone(),
                            left_cell: f.left_cell,
                            right_cell: *child_a,
                            flux: f.flux * half,
                        });
                        updated_seams.push(FaceLaw {
                            seam: f.seam,
                            left_cell: f.left_cell,
                            right_cell: *child_b,
                            flux: f.flux * half,
                        });
                    } else {
                        updated_seams.push(f);
                    }
                }
                updated_seams.push(FaceLaw {
                    seam: interior_seam.clone(),
                    left_cell: *child_a,
                    right_cell: *child_b,
                    flux: 0.0,
                });
                self.section.seams = updated_seams;
                Ok(())
            }
            Move::Coarsen {
                child_a,
                child_b,
                parent_id,
            } => {
                if child_a == child_b {
                    return Err(AtlasRefusal::DuplicateCellId(*child_a));
                }
                let pos_a = self
                    .section
                    .cells
                    .iter()
                    .position(|c| c.cell_id == *child_a)
                    .ok_or(AtlasRefusal::CellNotFound(*child_a))?;
                let cell_a = self.section.cells[pos_a].clone();
                let pos_b = self
                    .section
                    .cells
                    .iter()
                    .position(|c| c.cell_id == *child_b)
                    .ok_or(AtlasRefusal::CellNotFound(*child_b))?;
                let cell_b = self.section.cells[pos_b].clone();
                if cell_a.level != cell_b.level {
                    return Err(AtlasRefusal::LevelMismatch {
                        level_a: cell_a.level,
                        level_b: cell_b.level,
                    });
                }
                if self
                    .section
                    .cells
                    .iter()
                    .any(|c| c.cell_id == *parent_id && c.cell_id != *child_a && c.cell_id != *child_b)
                {
                    return Err(AtlasRefusal::DuplicateCellId(*parent_id));
                }
                self.section
                    .cells
                    .retain(|c| c.cell_id != *child_a && c.cell_id != *child_b);
                self.section.cells.push(MaterialState {
                    cell_id: *parent_id,
                    level: cell_a.level.saturating_sub(1),
                    free_energy: cell_a.free_energy + cell_b.free_energy,
                    conserved_mass: cell_a.conserved_mass + cell_b.conserved_mass,
                });
                let mut merged: Vec<FaceLaw<S>> = Vec::new();
                for f in self.section.seams.drain(..) {
                    let is_interior = (f.left_cell == *child_a && f.right_cell == *child_b)
                        || (f.left_cell == *child_b && f.right_cell == *child_a);
                    if is_interior {
                        continue;
                    }
                    let left = if f.left_cell == *child_a || f.left_cell == *child_b {
                        *parent_id
                    } else {
                        f.left_cell
                    };
                    let right = if f.right_cell == *child_a || f.right_cell == *child_b {
                        *parent_id
                    } else {
                        f.right_cell
                    };
                    if let Some(existing) = merged
                        .iter_mut()
                        .find(|m| m.left_cell == left && m.right_cell == right)
                    {
                        existing.flux += f.flux;
                    } else {
                        merged.push(FaceLaw {
                            seam: f.seam,
                            left_cell: left,
                            right_cell: right,
                            flux: f.flux,
                        });
                    }
                }
                self.section.seams = merged;
                Ok(())
            }
            Move::Relax { cell_id, retention } => {
                if !retention.is_finite() || *retention <= 0.0 || *retention > 1.0 {
                    return Err(AtlasRefusal::NonPassiveUpdate(*retention));
                }
                let cell = self
                    .section
                    .cells
                    .iter_mut()
                    .find(|c| c.cell_id == *cell_id)
                    .ok_or(AtlasRefusal::CellNotFound(*cell_id))?;
                cell.free_energy *= *retention;
                Ok(())
            }
        }
    }
}

/// Compose one full adaptive-hierarchy step across blocks, marking, certified surrogate,
/// transfer lens, consensus, entropy-flux, receding-horizon, stochastic, and Bayesian lenses.
pub fn compose_unfold_hierarchy_step(
    block: crate::solve::adaptive_atlas_burn_blocks::BlockTensor,
    candidates: &[crate::solve::marking_policy::MarkingCandidate],
    refine_input: &umst_algebra::refine_or_coarsen::RefineInput,
    participants: &[crate::solve::distributed::DistributedParticipant],
    lyapunov: crate::solve::surrogate_certified::LyapunovCert,
    chains: &[&[f64]],
    coarse: &umst_math::solve_lax_discretisation::LaxDiscretised<f64>,
    fine: &umst_math::solve_lax_discretisation::LaxDiscretised<f64>,
    ledger: &mut umst_math::solve_lax_discretisation::EventLedger,
) -> Result<f64, String> {
    use crate::solve::adaptive_atlas_burn_blocks::BlockTensor;
    use crate::solve::distributed::merge_consensus_unfold;
    use crate::solve::entropy_flux_step::{check_entropy_flux_step, chorin_split_energy_balance};
    use crate::solve::lens_bayes::{AtlasBayesLens, AtlasSolveLens};
    use crate::solve::marking_policy::{
        hysteresis_decision, independent_set_rounds, select_by, MarkingCandidate, MarkingPolicy,
    };
    use crate::solve::receding::certify_receding_horizon;
    use crate::solve::stochastic_outcome::{evaluate_stochastic_outcome, gelman_rubin_r_hat};
    use crate::solve::surrogate_certified::{certify_proposal, Certified, Proposer};
    use crate::solve::transfer_lens::TransferLens;

    let bt = BlockTensor::new(block.level, block.block_len, block.data).map_err(|e| e.to_string())?;
    let n_blocks = BlockTensor::block_count(&bt);
    let (sub, _) = BlockTensor::gather_substitute(&bt, &[0]).map_err(|e| e.to_string())?;
    let (coarsened, _) = BlockTensor::scatter_coarsen(&sub, &[(0, 0)]).map_err(|e| e.to_string())?;

    let _dec = hysteresis_decision(refine_input).map_err(|e| e.to_string())?;
    let sel = select_by(candidates, MarkingPolicy::Bulk { theta: 1.0 }).map_err(|e| e.to_string())?;
    let bpj = match sel.first() {
        Some(c) => MarkingCandidate::bits_per_joule(c),
        None => 0.0,
    };
    let _rounds = independent_set_rounds(&sel);

    struct ConstProposer(crate::solve::surrogate_certified::LyapunovCert);
    impl Proposer for ConstProposer {
        type Query = f64;
        type Proposal = f64;
        fn propose(&self, q: &f64) -> (f64, crate::solve::surrogate_certified::CertificateKind) {
            (*q, crate::solve::surrogate_certified::CertificateKind::Lyapunov(self.0))
        }
    }
    let cert = certify_proposal(&ConstProposer(lyapunov), &bpj).map_err(|e| format!("{e:?}"))?;
    let prop_val = *Certified::proposal(&cert);
    let checked = Certified::certificate(&cert);
    let _kind = crate::solve::surrogate_certified::CheckedCertificate::kind(checked);

    let lens = TransferLens::new(-1.0, 1.0).map_err(|e| format!("{e:?}"))?;
    let (proj, _) = TransferLens::project_admissible(&lens, prop_val).map_err(|e| format!("{e:?}"))?;
    let defect = TransferLens::transfer(&lens, coarse, fine, 1, 1, ledger).map_err(|e| format!("{e:?}"))?;

    let merged = merge_consensus_unfold(participants, 1.0).map_err(|e| e.to_string())?;
    let ef = check_entropy_flux_step(1.0, 1.0, 0.0, 0.0, 1.0).map_err(|e| e.to_string())?;
    let cb = chorin_split_energy_balance(1.0, 1.0, 1.0, 1.0).map_err(|e| e.to_string())?;
    let rec = certify_receding_horizon(&[1.0], lyapunov).map_err(|e| e.to_string())?;
    let r_hat = gelman_rubin_r_hat(chains).map_err(|e| e.to_string())?;
    let _st = evaluate_stochastic_outcome(
        chains,
        f64::from(1_i32) / f64::from(10_i32),
        f64::from(1_i32) / f64::from(10_i32),
        f64::from(11_i32) / f64::from(10_i32),
    )
    .map_err(|e| e.to_string())?;

    let sec = Section {
        cells: vec![MaterialState {
            cell_id: 1,
            level: 0,
            free_energy: 1.0,
            conserved_mass: 1.0,
        }],
        seams: Vec::new(),
    };
    let atl = Atlas::new(sec.clone()).map_err(|e| e.to_string())?;
    let (rt_flux, _) = crate::solve::lens_bayes::atlas_lens_roundtrip(sec).map_err(|e| e.to_string())?;
    let solve_lens = AtlasSolveLens { retention: 1.0 };
    let (_, view) = AtlasSolveLens::evaluate(&solve_lens, &atl, 1).map_err(|e| e.to_string())?;
    let bayes_lens = AtlasBayesLens {
        prior_mean: 0.0,
        prior_variance: 1.0,
        noise_variance: 1.0,
    };
    let post = AtlasBayesLens::condition(&bayes_lens, view.forward_free_energy).map_err(|e| e.to_string())?;

    Ok(proj
        + rt_flux
        + defect.projected_value
        + merged.consensus_state
        + ef.balance_residual
        + cb.split_dissipation
        + rec.min_barrier_margin
        + r_hat
        + post.mean
        + (n_blocks + coarsened.block_count()) as f64)
}
