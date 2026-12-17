// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! MSDF-to-Atlas cover bridge (`MSDF-ATLAS-COVER-BRIDGE`):
//! supplies the `H` coordinate of the [`Atlas`] cover from an `umst_math::manifold` octree/SDF
//! hierarchy node, refines the MSDF node whenever an Atlas cell is refined, commutes lowering up
//! to a graded defect, and bridges the K16 impact-body contact seam.

use umst_math::exact::Rational;
use umst_math::manifold::octree::{build_linear_octree_with_depth, no_ancestor_loop};
use umst_math::manifold::primitives::box_sdf;

use crate::solve::atlas::{Atlas, AtlasRefusal, Section};

/// A node in the multi-channel signed-distance-field (MSDF) geometric hierarchy supplying the
/// exact-rational `H` resolution coordinate and `umst_math::manifold` SDF distance for an
/// [`Atlas`] cell.
#[derive(Debug, Clone, PartialEq)]
pub struct MsdfNode {
    /// MSDF node identifier.
    pub node_id: u64,
    /// Corresponding [`Atlas`] cover cell identifier.
    pub cell_id: u64,
    /// Hierarchy depth (`0` = root).
    pub depth: u32,
    /// Exact-rational cell resolution size `h` (halved by `1/2` on binary refinement).
    pub h_coord: Rational,
    /// Signed distance at the cell center from `umst_math::manifold::primitives::box_sdf`.
    pub center_sdf: f64,
    /// Coarse/current field evaluation on this MSDF cell for lowering commutation check.
    pub field_eval: f64,
    /// Whether this node sits on the K16 impact contact seam.
    pub is_seam_contact: bool,
}

/// Geometric box-cell bounds passed to [`MsdfNode::from_box_cell`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxCellBounds {
    /// Cell center `[x, y, z]`.
    pub center: [f64; 3],
    /// Cell half-extents `[hx, hy, hz]`.
    pub half_extents: [f64; 3],
}

impl MsdfNode {
    /// Construct an [`MsdfNode`] anchored to an `umst_math::manifold` `box_sdf` cell geometry.
    #[must_use]
    pub fn from_box_cell(
        node_id: u64,
        cell_id: u64,
        depth: u32,
        h_coord: Rational,
        bounds: BoxCellBounds,
        field_eval: f64,
        is_seam_contact: bool,
    ) -> Self {
        Self {
            node_id,
            cell_id,
            depth,
            h_coord,
            center_sdf: box_sdf(bounds.center, bounds.center, bounds.half_extents),
            field_eval,
            is_seam_contact,
        }
    }
}

/// Bridge pairing an [`Atlas`] cover with its MSDF/octree hierarchy nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct MsdfAtlasCoverBridge<S> {
    /// Underlying double-categorical [`Atlas`].
    pub atlas: Atlas<S>,
    /// MSDF nodes indexed alongside the cover cells.
    pub nodes: Vec<MsdfNode>,
    /// Verified octree depth from `umst_math::manifold::octree::build_linear_octree_with_depth`.
    pub max_octree_depth: u8,
}

/// Outcome of refining both an Atlas cell and its coupled MSDF node.
#[derive(Debug, Clone, PartialEq)]
pub struct CoupledRefinement<S> {
    /// Updated bridge after refinement.
    pub bridge: MsdfAtlasCoverBridge<S>,
    /// Lowering commutation defect `|sum(child_fluxes) - parent_flux| + |fine_eval - coarse_eval|`.
    pub lowering_defect: f64,
    /// Exact-rational dyadic scale ratio `child_h / parent_h` (`1/2` on binary refinement).
    pub dyadic_ratio: Rational,
}

impl<S: Copy> MsdfAtlasCoverBridge<S> {
    /// Construct a bridge from a [`Section`] and initial MSDF node descriptors, validating the
    /// octree hierarchy via `umst_math::manifold::octree::build_linear_octree_with_depth`.
    ///
    /// # Errors
    /// [`AtlasRefusal`] if `Atlas::new` rejects the section or the octree depth layout is invalid.
    pub fn new(section: Section<S>, nodes: Vec<MsdfNode>) -> Result<Self, AtlasRefusal> {
        let atlas = Atlas::new(section)?;
        let mut raw_depth = 1_u32;
        for n in &nodes {
            if n.depth > raw_depth {
                raw_depth = n.depth;
            }
        }
        let octree_levels = if raw_depth >= 16 { 16 } else { raw_depth as u8 };
        let (tree, _, _) =
            build_linear_octree_with_depth(octree_levels).map_err(|_| AtlasRefusal::EmptyCover)?;
        let valid_tree = tree.iter().all(|n| no_ancestor_loop(&tree, n.id));
        if !valid_tree {
            return Err(AtlasRefusal::EmptyCover);
        }
        Ok(Self {
            atlas,
            nodes,
            max_octree_depth: octree_levels,
        })
    }

    /// Count how many MSDF nodes currently sit on the K16 contact seam.
    #[must_use]
    pub fn seam_contact_count(&self) -> usize {
        self.nodes.iter().filter(|n| n.is_seam_contact).count()
    }

    /// Refine Atlas cell `cell_id` into `(child_a, child_b)` and simultaneously refine its coupled
    /// MSDF node into two child MSDF nodes with exact `h_coord * 1/2`, preserving `is_seam_contact`
    /// for K16 seam coupling and measuring lowering commutation defect against `fine_eval`.
    ///
    /// # Errors
    /// [`AtlasRefusal`] if `Atlas::refine` fails, the MSDF node is missing, or rational halving
    /// overflows.
    pub fn refine_coupled(
        &self,
        cell_id: u64,
        child_a: u64,
        child_b: u64,
        interior_seam: S,
        fine_eval: f64,
    ) -> Result<CoupledRefinement<S>, AtlasRefusal> {
        let parent_flux = self.atlas.section().total_face_flux();
        let refined_atlas = Atlas::refine(&self.atlas, cell_id, child_a, child_b, interior_seam)?;

        let parent_node = self
            .nodes
            .iter()
            .find(|n| n.cell_id == cell_id)
            .ok_or(AtlasRefusal::CellNotFound(cell_id))?
            .clone();

        let half = Rational::new(1, 2).map_err(|_| AtlasRefusal::EmptyCover)?;
        let child_h = parent_node
            .h_coord
            .checked_mul(half)
            .map_err(|_| AtlasRefusal::EmptyCover)?;
        let next_depth = parent_node.depth + 1;
        let octree_levels = if next_depth >= 16 {
            16
        } else {
            next_depth as u8
        };
        let (tree, _, _) =
            build_linear_octree_with_depth(octree_levels).map_err(|_| AtlasRefusal::EmptyCover)?;
        if !tree.iter().all(|n| no_ancestor_loop(&tree, n.id)) {
            return Err(AtlasRefusal::EmptyCover);
        }

        let mut next_nodes: Vec<MsdfNode> = self
            .nodes
            .iter()
            .filter(|n| n.cell_id != cell_id)
            .cloned()
            .collect();
        next_nodes.push(MsdfNode {
            node_id: parent_node.node_id * 2 + 1,
            cell_id: child_a,
            depth: next_depth,
            h_coord: child_h,
            center_sdf: parent_node.center_sdf,
            field_eval: fine_eval,
            is_seam_contact: parent_node.is_seam_contact,
        });
        next_nodes.push(MsdfNode {
            node_id: parent_node.node_id * 2 + 2,
            cell_id: child_b,
            depth: next_depth,
            h_coord: child_h,
            center_sdf: parent_node.center_sdf,
            field_eval: fine_eval,
            is_seam_contact: parent_node.is_seam_contact,
        });

        let flux_defect = (refined_atlas.section().total_face_flux() - parent_flux).abs();
        let eval_defect = (fine_eval - parent_node.field_eval).abs();

        Ok(CoupledRefinement {
            bridge: MsdfAtlasCoverBridge {
                atlas: refined_atlas,
                nodes: next_nodes,
                max_octree_depth: octree_levels.max(self.max_octree_depth),
            },
            lowering_defect: flux_defect + eval_defect,
            dyadic_ratio: half,
        })
    }
}
