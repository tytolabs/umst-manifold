// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Sheaf of material states over a cell complex (`MATERIAL-STATE-LATTICE-SHEAF`).
//!
//! Composes:
//! - [`crate::core::dec_typestate::ScalarChannelIdx`] for DEC channel binding,
//! - [`umst_algebra::discrete_cbf::discrete_cbf`] for exact rational barrier gating,
//! - [`umst_ucrs::observation::UcrsObservedAt`] for UCRS stamping, and
//! - scale-functor refinement/coarsening preserving total non-negative face dissipation.

use std::collections::BTreeMap;
use umst_algebra::discrete_cbf::{discrete_cbf, BarrierRate, CbfVerdict};
use umst_math::exact::{RatRefusal, Rational};
use umst_ucrs::observation::UcrsObservedAt;

use crate::core::dec_typestate::{DecTypestateError, ScalarChannelIdx};

/// Typed refusal for material-state lattice sheaf operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LatticeSheafRefusal {
    /// A shared face has no declared heat or mass exchange term (typed absence).
    MissingFaceExchange {
        /// Identifier of the face lacking an exchange term.
        face_id: usize,
    },
    /// A face failed the discrete control barrier function (`h_next < 0` or decay violated).
    EnergyCreationBarrier {
        /// Identifier of the offending face.
        face_id: usize,
        /// Exact face dissipation.
        dissipation: Rational,
        /// Barrier verdict returned by `umst_algebra::discrete_cbf`.
        verdict: CbfVerdict,
    },
    /// Two cells share the same identifier inside one lattice.
    DuplicateCellId(usize),
    /// A face references a cell identifier not present in the lattice.
    UnknownCell(usize),
    /// Gluing two lattices disagreed on the state of a shared cell.
    GlueMismatch {
        /// Shared cell identifier with conflicting state.
        cell_id: usize,
    },
    /// DEC scalar channel index was out of range.
    InvalidDecChannel(String),
    /// Exact rational arithmetic overflow.
    Arithmetic(RatRefusal),
}

impl From<RatRefusal> for LatticeSheafRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Arithmetic(r)
    }
}

impl From<DecTypestateError> for LatticeSheafRefusal {
    fn from(e: DecTypestateError) -> Self {
        Self::InvalidDecChannel(e.to_string())
    }
}

/// One cell of the material-state lattice complex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatticeCell {
    /// Unique cell identifier.
    pub id: usize,
    /// Material tag owned by this cell.
    pub material_tag: String,
    /// Validated DEC scalar channel index in `UnifiedMaterialStateTensor`.
    pub dec_channel: ScalarChannelIdx,
    /// Absolute temperature (K) as exact rational.
    pub temperature_k: Rational,
    /// Chemical potential (J/mol) as exact rational.
    pub chemical_potential_j_mol: Rational,
}

/// Shared face carrying heat and/or mass flux paired with its conjugate thermodynamic force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceExchange {
    /// Face identifier.
    pub face_id: usize,
    /// Left incident cell ID.
    pub left_cell: usize,
    /// Right incident cell ID.
    pub right_cell: usize,
    /// Optional heat flux `J_q` (W); `None` if thermal exchange is absent.
    pub heat_flux_w: Option<Rational>,
    /// Optional mass flux `J_m` (mol/s); `None` if mass exchange is absent.
    pub mass_flux_mol_s: Option<Rational>,
    /// Conjugate thermal driving force `Delta(1/T)` (1/K).
    pub thermal_force_inv_k: Rational,
    /// Conjugate chemical driving force `-Delta(mu/T)` (J/(mol*K)).
    pub chemical_force_j_mol_k: Rational,
}

/// Material-state lattice sheaf over cells and shared faces, stamped by UCRS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialStateLattice {
    /// Cells of the complex.
    pub cells: Vec<LatticeCell>,
    /// Shared exchange faces between cells.
    pub faces: Vec<FaceExchange>,
    /// UCRS observation stamp for this lattice state.
    pub stamp: UcrsObservedAt,
}

impl MaterialStateLattice {
    /// Verify every face declares an exchange term, references known cells, and passes the
    /// exact discrete control barrier function (`umst_algebra::discrete_cbf`) at `barrier_rate`.
    ///
    /// # Errors
    /// Returns [`LatticeSheafRefusal`] on duplicate/unknown cells, missing exchange,
    /// barrier refusal (`EnergyCreationBarrier`), or rational overflow.
    pub fn verify_admissible(
        &self,
        barrier_rate: BarrierRate,
    ) -> Result<Rational, LatticeSheafRefusal> {
        let mut cell_map = BTreeMap::new();
        for c in &self.cells {
            if cell_map.insert(c.id, c).is_some() {
                return Err(LatticeSheafRefusal::DuplicateCellId(c.id));
            }
        }
        let zero = Rational::int(0);
        let mut total = zero;
        for f in &self.faces {
            if !cell_map.contains_key(&f.left_cell) {
                return Err(LatticeSheafRefusal::UnknownCell(f.left_cell));
            }
            if !cell_map.contains_key(&f.right_cell) {
                return Err(LatticeSheafRefusal::UnknownCell(f.right_cell));
            }
            if f.heat_flux_w.is_none() && f.mass_flux_mol_s.is_none() {
                return Err(LatticeSheafRefusal::MissingFaceExchange { face_id: f.face_id });
            }
            let mut face_sigma = zero;
            if let Some(jq) = f.heat_flux_w {
                face_sigma = face_sigma.checked_add(jq.checked_mul(f.thermal_force_inv_k)?)?;
            }
            if let Some(jm) = f.mass_flux_mol_s {
                face_sigma = face_sigma.checked_add(jm.checked_mul(f.chemical_force_j_mol_k)?)?;
            }
            let verdict = discrete_cbf(None, face_sigma, barrier_rate)
                .map_err(|_| LatticeSheafRefusal::Arithmetic(RatRefusal::Overflow))?;
            if !verdict.admits() {
                return Err(LatticeSheafRefusal::EnergyCreationBarrier {
                    face_id: f.face_id,
                    dissipation: face_sigma,
                    verdict,
                });
            }
            total = total.checked_add(face_sigma)?;
        }
        Ok(total)
    }

    /// Glue two admissible lattices along shared cell identifiers, preserving barrier admissibility.
    ///
    /// # Errors
    /// Returns [`LatticeSheafRefusal::GlueMismatch`] if a shared cell disagrees on state,
    /// or any admissibility refusal from either lattice.
    pub fn glue(
        &self,
        other: &Self,
        barrier_rate: BarrierRate,
    ) -> Result<Self, LatticeSheafRefusal> {
        self.verify_admissible(barrier_rate)?;
        other.verify_admissible(barrier_rate)?;
        let mut merged_cells: BTreeMap<usize, LatticeCell> = BTreeMap::new();
        for c in &self.cells {
            merged_cells.insert(c.id, c.clone());
        }
        for c in &other.cells {
            if let Some(existing) = merged_cells.get(&c.id) {
                if existing != c {
                    return Err(LatticeSheafRefusal::GlueMismatch { cell_id: c.id });
                }
            } else {
                merged_cells.insert(c.id, c.clone());
            }
        }
        let mut merged_faces = self.faces.clone();
        merged_faces.extend(other.faces.iter().cloned());
        let glued = Self {
            cells: merged_cells.into_values().collect(),
            faces: merged_faces,
            stamp: other.stamp.clone(),
        };
        glued.verify_admissible(barrier_rate)?;
        Ok(glued)
    }

    /// Scale-functor 1->2 refinement of every face (splitting each flux in half while preserving
    /// total exact dissipation and barrier admissibility).
    ///
    /// # Errors
    /// Returns [`LatticeSheafRefusal`] on arithmetic overflow.
    pub fn refine_scale(&self) -> Result<Self, LatticeSheafRefusal> {
        let half = Rational::new(1, 2)?;
        let mut refined_faces = Vec::with_capacity(self.faces.len() * 2);
        for f in &self.faces {
            let jq_half = match f.heat_flux_w {
                Some(v) => Some(v.checked_mul(half)?),
                None => None,
            };
            let jm_half = match f.mass_flux_mol_s {
                Some(v) => Some(v.checked_mul(half)?),
                None => None,
            };
            for sub in 0..2usize {
                refined_faces.push(FaceExchange {
                    face_id: f.face_id * 2 + sub,
                    left_cell: f.left_cell,
                    right_cell: f.right_cell,
                    heat_flux_w: jq_half,
                    mass_flux_mol_s: jm_half,
                    thermal_force_inv_k: f.thermal_force_inv_k,
                    chemical_force_j_mol_k: f.chemical_force_j_mol_k,
                });
            }
        }
        Ok(Self {
            cells: self.cells.clone(),
            faces: refined_faces,
            stamp: self.stamp.clone(),
        })
    }
}
