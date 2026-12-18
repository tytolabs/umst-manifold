// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! MSDF material field hierarchy tests.

use umst_math::exact::Rational;
use umst_math::manifold::msdf::{
    check_two_to_one_balance, coarsen_by_mix, HangingFaceMortar, MsdfNode, MsdfRefusal,
    RefinementCriterion,
};
use umst_math::manifold::multichannel::MaterialChannelId;
use umst_math::manifold::ResolutionLevel;

fn rat(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("valid rational")
}

#[test]
fn constant_flux_across_two_to_one_face_conserves_and_dropped_child_flux_fails() {
    // Constant flux density q = 3/5 across coarse face area A = 1 -> parent_flux = 3/5,
    // split evenly across 4 child faces of area 1/4 each -> child_flux = 3/20.
    let mortar = HangingFaceMortar {
        parent_flux: rat(3, 5),
        child_fluxes: [rat(3, 20), rat(3, 20), rat(3, 20), rat(3, 20)],
    };
    assert_eq!(mortar.verify_conservation(), Ok(()));

    // Dropping one child flux breaks exact conservation.
    let dropped = HangingFaceMortar {
        parent_flux: rat(3, 5),
        child_fluxes: [rat(3, 20), rat(3, 20), rat(3, 20), rat(0, 1)],
    };
    assert_eq!(
        dropped.verify_conservation(),
        Err(MsdfRefusal::FluxNotConserved {
            parent_flux: rat(3, 5),
            child_sum: rat(9, 20),
        })
    );
}

#[test]
fn octree_refinement_criteria_mix_coarsening_and_balance_invariant() {
    let iface = MsdfNode {
        level: ResolutionLevel { bits: 3 },
        distance: rat(1, 8),
        half_extent: rat(1, 4),
        material: MaterialChannelId(1),
        volume_fraction: rat(1, 2),
        residual_marked: false,
    };
    assert_eq!(
        iface.needs_refinement(rat(1, 2), rat(1, 10)).expect("eval"),
        Some(RefinementCriterion::InterfaceBox)
    );

    let grad = MsdfNode {
        distance: rat(2, 1),
        ..iface.clone()
    };
    assert_eq!(
        grad.needs_refinement(rat(0, 1), rat(1, 10)).expect("eval"),
        Some(RefinementCriterion::FractionGradient)
    );

    let res = MsdfNode {
        residual_marked: true,
        ..grad.clone()
    };
    assert_eq!(
        res.needs_refinement(rat(1, 2), rat(1, 10)).expect("eval"),
        Some(RefinementCriterion::ResidualMark)
    );

    let children = vec![iface; 8];
    let parent = coarsen_by_mix(&children).expect("8 siblings coarsen");
    assert_eq!(parent.level.bits, 2);
    assert_eq!(parent.distance, rat(1, 8));
    assert_eq!(parent.half_extent, rat(1, 2));
    assert_eq!(parent.volume_fraction, rat(1, 2));

    assert_eq!(
        check_two_to_one_balance(&[(ResolutionLevel { bits: 2 }, ResolutionLevel { bits: 3 })]),
        Ok(())
    );
    assert_eq!(
        check_two_to_one_balance(&[(ResolutionLevel { bits: 1 }, ResolutionLevel { bits: 3 })]),
        Err(MsdfRefusal::UnbalancedLevels { left: 1, right: 3 })
    );
}
