// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Solver kernel census for `UNFOLD-AS-LANDSCAPE-COMPOSITE`.
//!
//! Lists every solver module of `src/physics/solvers/` and `src/physics/`, recording either
//! `Factor` (naming the unfold factor type) or `Absent` (naming the worklist cell that
//! brings it into the unfold composition).

/// Disposition of a solver module with respect to the unfold composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelDisposition {
    /// Solver is an active factor in the unfold composition.
    Factor(&'static str),
    /// Solver is not yet in the unfold composition; names its owning worklist cell.
    Absent(&'static str),
}

/// One row of the solver kernel census.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelCensusRow {
    /// Rust module name under `src/physics/solvers/` or `src/physics/`.
    pub module: &'static str,
    /// Active factor type or typed absence naming a worklist cell.
    pub disposition: KernelDisposition,
}

/// Typed refusal returned by [`audit_kernel_census`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelCensusRefusal {
    /// A solver module exists in the source tree with no census row.
    UnlistedModule(String),
    /// A census row carries an empty factor or worklist cell name.
    EmptyName(&'static str),
}

/// Complete census of solver modules in `umst-manifold`.
pub const SOLVER_KERNEL_CENSUS: &[KernelCensusRow] = &[
    KernelCensusRow { module: "fluid_flow", disposition: KernelDisposition::Factor("FluidUnfoldFactor") },
    KernelCensusRow { module: "rheology_flow", disposition: KernelDisposition::Absent("FLUIDS-IN-UNFOLD-COMPOSITION") },
    KernelCensusRow { module: "thmc", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_envelope", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_epilogue", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_jfnk", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_residual", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_residual_inventory", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_split_passes", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "thmc_step", disposition: KernelDisposition::Absent("THMC-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "electrochemistry", disposition: KernelDisposition::Absent("ELECTROCHEMISTRY-PNP-ON-DISSIPATIVE-STEP") },
    KernelCensusRow { module: "fracture_field", disposition: KernelDisposition::Absent("O4-CAPS-MANIFOLD-TO-0") },
    KernelCensusRow { module: "finite_cell", disposition: KernelDisposition::Absent("O4-CAPS-MANIFOLD-TO-0") },
    KernelCensusRow { module: "fixed_point", disposition: KernelDisposition::Absent("O4-CAPS-MANIFOLD-TO-0") },
    KernelCensusRow { module: "acoustics", disposition: KernelDisposition::Absent("COALG-3-MODAL-BANK") },
    KernelCensusRow { module: "photonics", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "statistical_mechanics", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "topology_solver", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "krylov_host", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "lj_johnson_1993_reference", disposition: KernelDisposition::Absent("STATMECH-VIRIAL-PLANT-READS-A-COMMITTED-PRE-CELL-COPY") },
    KernelCensusRow { module: "mechanics", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "mechanics_operator", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "mechanics_solve_port", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "hex_elasticity", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "hertz_contact", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
    KernelCensusRow { module: "topology_filter", disposition: KernelDisposition::Absent("UNFOLD-AS-LANDSCAPE-COMPOSITE") },
];

/// Audit that every discovered solver module has a non-empty row in [`SOLVER_KERNEL_CENSUS`].
///
/// # Errors
/// Returns [`KernelCensusRefusal::UnlistedModule`] or [`KernelCensusRefusal::EmptyName`].
pub fn audit_kernel_census(discovered_modules: &[&str]) -> Result<usize, KernelCensusRefusal> {
    for row in SOLVER_KERNEL_CENSUS {
        match row.disposition {
            KernelDisposition::Factor(s) | KernelDisposition::Absent(s) if s.trim().is_empty() => {
                return Err(KernelCensusRefusal::EmptyName(row.module));
            }
            _ => {}
        }
    }
    for &m in discovered_modules {
        if !SOLVER_KERNEL_CENSUS.iter().any(|row| row.module == m) {
            return Err(KernelCensusRefusal::UnlistedModule(m.to_owned()));
        }
    }
    Ok(discovered_modules.len())
}
