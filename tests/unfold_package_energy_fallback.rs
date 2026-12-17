// SPDX-FileCopyrightText: 2026 Santhosh Shyamsundar and Santosh Prabhu Shenbagamoorthy
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Unfold package energy HAL fallback tests (`ENERGY-READER-ONE-HOME-MACOS`).

use ordered_float::NotNan;
use umst_manifold::solve::package_energy_meter::PackageEnergyMeter;
use umst_math::solve_combinator::{
    CombinatorRefuse, EnergySpendProvenance, PackagePowerReader,
};

struct FixtureHalPower(f64);

impl PackagePowerReader for FixtureHalPower {
    fn package_power_watts(&self) -> Result<NotNan<f64>, CombinatorRefuse> {
        NotNan::new(self.0).map_err(|_| CombinatorRefuse::Unmeasured)
    }
}

struct AbsentHalPower;

impl PackagePowerReader for AbsentHalPower {
    fn package_power_watts(&self) -> Result<NotNan<f64>, CombinatorRefuse> {
        Err(CombinatorRefuse::Unmeasured)
    }
}

#[test]
fn hal_fallback_reports_25_j_for_12_5_w_over_2_s_and_absent_when_both_absent() {
    let reader = FixtureHalPower(12.5);
    let (val, spent) = PackageEnergyMeter::measure_with_fallback(&reader, 2.0, || Ok(42_u32))
        .expect("measured fallback");
    assert_eq!(val, 42);
    assert_eq!(spent.provenance(), EnergySpendProvenance::Measured);
    assert!((spent.ucrs_ledger_joules().expect("measured joules").into_inner() - 25.0).abs() < 1e-12);

    let absent_reader = AbsentHalPower;
    let (val2, spent2) =
        PackageEnergyMeter::measure_with_fallback(&absent_reader, 2.0, || Ok(7_u32))
            .expect("absent fallback");
    assert_eq!(val2, 7);
    assert_eq!(spent2.provenance(), EnergySpendProvenance::Absent);
    assert!(spent2.ucrs_ledger_joules().is_err());
}
