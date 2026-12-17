// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Integration tests for `UNFOLD-ENTROPY-FLUX-STEP` (Laws L3, L5 + Chorin split-step energy balance).

use umst_manifold::solve::entropy_flux_step::{
    check_entropy_flux_step, chorin_split_energy_balance, EntropyFluxRefusal,
};

#[test]
fn entropy_flux_step_and_chorin_split_energy_balance_pass_and_refuse_violations() {
    let report = check_entropy_flux_step(5.0, 4.7, 0.1, 0.2, 1e-9).expect("valid entropy step");
    assert!(report.balance_residual.abs() < 1e-12);
    assert_eq!(report.dissipation, 0.2);

    assert!(matches!(
        check_entropy_flux_step(5.0, 5.2, 0.0, 0.1, 1e-9),
        Err(EntropyFluxRefusal::DiscreteEntropyIncreased { .. })
    ));
    assert_eq!(
        check_entropy_flux_step(5.0, 4.9, 0.0, -0.1, 1e-9),
        Err(EntropyFluxRefusal::NegativeDissipation(-0.1))
    );

    let chorin = chorin_split_energy_balance(10.0, 10.0, 9.6, 1e-9).expect("valid Chorin split");
    assert!((chorin.split_dissipation - 0.4).abs() < 1e-12);

    assert!(matches!(
        chorin_split_energy_balance(10.0, 10.5, 9.6, 1e-9),
        Err(EntropyFluxRefusal::LStepNotConservative { .. })
    ));
    assert!(matches!(
        chorin_split_energy_balance(10.0, 10.0, 10.3, 1e-9),
        Err(EntropyFluxRefusal::MStepCreatedEnergy { .. })
    ));
}
