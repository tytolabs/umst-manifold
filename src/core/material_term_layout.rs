// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Recursive lowering from [`umst_cartridge_api::material_term::MaterialTerm`] to
//! [`crate::core::tensors::UnifiedMaterialStateTensor`] column layouts above
//! [`crate::core::umst_schema::UMST_SCALAR_CHANNEL_COUNT`] (`MATERIAL-TERM-STATE-LAYOUT`).
//!
//! Every `Process` window (e.g. `hydration` vs `cure`) gets a distinct named column above
//! `UMST_SCALAR_CHANNEL_COUNT`, every `Couple(Hygro)` claims `Humidity`, every channel carries
//! a non-empty SI unit, governance scores are refused from the physical bank, and each declared
//! flux mode gets one 2-form column per face over a non-placeholder `faces_b2` incidence list.

use std::collections::BTreeSet;
use umst_cartridge_api::material_term::{FieldAtom, MaterialTerm};

use crate::core::umst_schema::UMST_SCALAR_CHANNEL_COUNT;

/// Discrete exterior calculus degree carried by a state or flux column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecDegree {
    /// Cell-centred intensive scalar (0-form).
    ZeroForm,
    /// Edge-integrated gradient / potential difference (1-form).
    OneForm,
    /// Face-integrated flux density (2-form).
    TwoForm,
}

/// Energy-form column group typing the lowering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnergyFormGroup {
    /// Mechanical strain / stress channel.
    Mechanical,
    /// Thermal temperature / heat-flux channel.
    Thermal,
    /// Chemical reaction extent / species flux channel.
    Chemical,
    /// Hygroscopic moisture / humidity channel.
    Hygro,
    /// Electrical / magnetic field channel.
    Electromagnetic,
}

/// Typed refusal during `MaterialTerm` state-layout lowering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermLayoutRefusal {
    /// A declared channel carries an empty unit string.
    MissingUnit {
        /// Column name lacking a unit.
        column: String,
    },
    /// A `MaterialTerm::Absent` leaf was encountered while lowering.
    AbsentTerm {
        /// Worklist cell identifier named by the absent leaf.
        cell: String,
    },
    /// `faces_b2` was empty or contained a degenerate self-incident face `[c, c]`.
    InvalidFacesB2,
    /// A non-physical governance score attempted to enter the physical tensor bank.
    GovernanceScoreInPhysicalBank(String),
}

/// One column in the lowered state or flux bank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutColumn {
    /// Column index (`>= UMST_SCALAR_CHANNEL_COUNT` for lowered term coordinates).
    pub index: usize,
    /// Unique canonical column name.
    pub name: String,
    /// Non-empty SI unit string.
    pub unit: String,
    /// DEC cochain degree.
    pub dec_degree: DecDegree,
    /// Owning energy-form group.
    pub energy_form: EnergyFormGroup,
}

/// Lowered column layout over state channels above `UMST_SCALAR_CHANNEL_COUNT` and
/// per-face flux channels over an explicit `faces_b2` incidence list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialTermStateLayout {
    /// First index reserved for lowered term coordinates (`UMST_SCALAR_CHANNEL_COUNT`).
    pub base_scalar_offset: usize,
    /// Lowered physical state columns (indices start at `UMST_SCALAR_CHANNEL_COUNT`).
    pub columns: Vec<LayoutColumn>,
    /// Per-face flux columns (`declared_modes * faces_b2.len()`, 2-forms).
    pub face_flux_columns: Vec<LayoutColumn>,
    /// Explicit face-to-cell incidence pairs `[left_cell, right_cell]` (no `[2, 1]` placeholder).
    pub faces_b2: Vec<[usize; 2]>,
}

impl MaterialTermStateLayout {
    /// Look up the tensor column index of a named lowered coordinate.
    #[must_use]
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns.iter().find(|c| c.name == name).map(|c| c.index)
    }
}

fn push_unique_col(
    seen: &mut BTreeSet<String>,
    columns: &mut Vec<LayoutColumn>,
    name: String,
    unit: &str,
    dec_degree: DecDegree,
    energy_form: EnergyFormGroup,
) -> Result<(), TermLayoutRefusal> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("governance") || lower.contains("score") {
        return Err(TermLayoutRefusal::GovernanceScoreInPhysicalBank(name));
    }
    if unit.trim().is_empty() {
        return Err(TermLayoutRefusal::MissingUnit { column: name });
    }
    if seen.insert(name.clone()) {
        let index = UMST_SCALAR_CHANNEL_COUNT + columns.len();
        columns.push(LayoutColumn {
            index,
            name,
            unit: unit.to_owned(),
            dec_degree,
            energy_form,
        });
    }
    Ok(())
}

fn fold_term(
    term: &MaterialTerm,
    seen: &mut BTreeSet<String>,
    columns: &mut Vec<LayoutColumn>,
) -> Result<(), TermLayoutRefusal> {
    match term {
        MaterialTerm::Phase { row, .. } => push_unique_col(
            seen,
            columns,
            format!("phase_{}", row.as_str()),
            "1",
            DecDegree::ZeroForm,
            EnergyFormGroup::Mechanical,
        ),
        MaterialTerm::Mix { parts, .. } => {
            for part in parts.as_slice() {
                fold_term(&part.term, seen, columns)?;
            }
            Ok(())
        }
        MaterialTerm::Process { window, material } => {
            fold_term(material, seen, columns)?;
            push_unique_col(
                seen,
                columns,
                window.label.clone(),
                "1",
                DecDegree::ZeroForm,
                EnergyFormGroup::Chemical,
            )
        }
        MaterialTerm::Couple {
            material, field, ..
        } => {
            fold_term(material, seen, columns)?;
            let (name, unit, group) = match field {
                FieldAtom::Hygro => ("Humidity", "1", EnergyFormGroup::Hygro),
                FieldAtom::Thermo => ("Temperature", "K", EnergyFormGroup::Thermal),
                FieldAtom::Chemo => ("ChemicalPotential", "J/mol", EnergyFormGroup::Chemical),
                FieldAtom::Electro => ("ElectricPotential", "V", EnergyFormGroup::Electromagnetic),
                FieldAtom::Magneto => ("MagneticField", "A/m", EnergyFormGroup::Electromagnetic),
                _ => ("CoupledField", "1", EnergyFormGroup::Mechanical),
            };
            push_unique_col(seen, columns, name.to_owned(), unit, DecDegree::ZeroForm, group)
        }
        MaterialTerm::Open { material, .. } => {
            fold_term(material, seen, columns)?;
            push_unique_col(
                seen,
                columns,
                "open_supply_work".to_owned(),
                "J",
                DecDegree::ZeroForm,
                EnergyFormGroup::Mechanical,
            )
        }
        MaterialTerm::Absent { cell } => Err(TermLayoutRefusal::AbsentTerm {
            cell: cell.as_str().to_owned(),
        }),
        _ => Ok(()),
    }
}

/// Recursively lower a [`MaterialTerm`] into tensor columns above `UMST_SCALAR_CHANNEL_COUNT`
/// and per-face 2-form flux columns over `faces_b2`.
///
/// # Errors
/// Returns [`TermLayoutRefusal`] on empty/degenerate `faces_b2`, missing units,
/// governance scores in the physical bank, or [`MaterialTerm::Absent`].
pub fn lower_material_term(
    term: &MaterialTerm,
    face_modes: &[(&str, &str, EnergyFormGroup)],
    faces_b2: &[[usize; 2]],
) -> Result<MaterialTermStateLayout, TermLayoutRefusal> {
    if faces_b2.is_empty() || faces_b2.iter().any(|&[l, r]| l == r) {
        return Err(TermLayoutRefusal::InvalidFacesB2);
    }
    let mut seen = BTreeSet::new();
    let mut columns = Vec::new();
    fold_term(term, &mut seen, &mut columns)?;

    let mut face_flux_columns = Vec::with_capacity(face_modes.len() * faces_b2.len());
    for (face_idx, _) in faces_b2.iter().enumerate() {
        for &(mode_name, unit, group) in face_modes {
            if unit.trim().is_empty() {
                return Err(TermLayoutRefusal::MissingUnit {
                    column: format!("{mode_name}_face_{face_idx}"),
                });
            }
            let flux_idx = face_flux_columns.len();
            face_flux_columns.push(LayoutColumn {
                index: flux_idx,
                name: format!("{mode_name}_face_{face_idx}"),
                unit: unit.to_owned(),
                dec_degree: DecDegree::TwoForm,
                energy_form: group,
            });
        }
    }

    Ok(MaterialTermStateLayout {
        base_scalar_offset: UMST_SCALAR_CHANNEL_COUNT,
        columns,
        face_flux_columns,
        faces_b2: faces_b2.to_vec(),
    })
}
