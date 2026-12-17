// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `FLUIDS-IN-UNFOLD-COMPOSITION`: coupled channel-with-elastic-wall conserves
//! energy within its stated bound and a planted energy-creating coupling is refused.

use umst_manifold::solve::fluid_factor::{
    compose_fluid_unfold_factor, FieldAtomCoupling, FluidFactorRefusal,
};
use umst_math::exact::Rational;

fn rat(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("exact rational")
}

#[test]
fn coupled_channel_with_elastic_wall_admits_passive_sum_and_refuses_energy_creation() {
    let fluid_diss = rat(3, 10);
    let couplings = vec![
        FieldAtomCoupling {
            label: "elastic_wall_fsi".to_owned(),
            dissipation: rat(1, 20),
            energy_balance_residual: rat(1, 10000),
        },
        FieldAtomCoupling {
            label: "thermal_wall_exchange".to_owned(),
            dissipation: rat(1, 50),
            energy_balance_residual: rat(1, 20000),
        },
    ];
    let factor = compose_fluid_unfold_factor(fluid_diss, &couplings).expect("passive composition");
    assert_eq!(factor.total_dissipation, rat(37, 100));
    assert!(factor.max_residual <= rat(1, 1000));

    // Planted energy-creating coupling (negative dissipation) is refused.
    let bad = vec![FieldAtomCoupling {
        label: "planted_active_wall".to_owned(),
        dissipation: rat(-1, 10),
        energy_balance_residual: rat(0, 1),
    }];
    assert_eq!(
        compose_fluid_unfold_factor(fluid_diss, &bad),
        Err(FluidFactorRefusal::EnergyCreatingCoupling {
            label: "planted_active_wall".to_owned(),
            dissipation: rat(-1, 10),
        })
    );
}
