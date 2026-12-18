// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Action SDF reexported at root (`UMST-MATH-ROOT-REEXPORTS-ACTION-SDF`).

use std::any::TypeId;

#[test]
fn action_sdf_types_and_functions_resolve_at_umst_math_root() {
    assert_eq!(
        TypeId::of::<umst_math::Action>(),
        TypeId::of::<umst_math::manifold::action_sdf::Action>()
    );
    assert_eq!(
        TypeId::of::<umst_math::ActionSdf<'static>>(),
        TypeId::of::<umst_math::manifold::action_sdf::ActionSdf<'static>>()
    );
    assert_eq!(
        TypeId::of::<umst_math::ActionShapeId>(),
        TypeId::of::<umst_math::manifold::action_sdf::ActionShapeId>()
    );
    assert_eq!(
        TypeId::of::<umst_math::ComposeOp>(),
        TypeId::of::<umst_math::manifold::action_sdf::ComposeOp>()
    );

    let chair = umst_math::compose_chair_action(true, 1.0);
    let shape_id = umst_math::action_sdf_canonicalize(&chair, 4).expect("canonicalize chair");
    let quot_id = umst_math::action_quotient_id(&shape_id);
    let geom_key = umst_math::action_geometry_quotient_key(&chair);
    assert_eq!(
        quot_id,
        umst_math::manifold::action_sdf::action_quotient_id(&shape_id)
    );
    assert_eq!(
        geom_key,
        umst_math::manifold::action_sdf::action_geometry_quotient_key(&chair)
    );
}
