// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A [`StepEnergyMeter`] over the host package energy counter, with HAL fallback through
//! [`PackagePowerReader`] (`ENERGY-READER-ONE-HOME-MACOS`).
//!
//! Each step is bracketed by two readings of `umst_ucrs::rapl::read_package_energy`; their
//! difference is a `Measured` spend. Where RAPL is unavailable (e.g. macOS),
//! [`FallbackPackageEnergyMeter`] falls back to an injected [`PackagePowerReader`] multiplying
//! measured package power (W) by step duration (s) into `EnergySpent::measured`. When neither
//! RAPL nor the HAL power reader is available, the spend is the typed absence
//! [`EnergySpent::absent`], never a fabricated number.

use std::time::Instant;

use umst_math::solve_combinator::{
    CombinatorRefuse, EnergySpent, PackagePowerReader, StepEnergyMeter,
};
use umst_ucrs::rapl::{read_package_energy, EnergyReading};

/// The host package energy counter as a step meter.
#[derive(Clone, Copy, Debug, Default)]
pub struct PackageEnergyMeter;

/// One counter reading, or `None` when the host gives none to this process.
fn reading() -> Option<EnergyReading> {
    read_package_energy().ok()
}

impl PackageEnergyMeter {
    /// Measure one solver step with RAPL first, falling back to `hal_reader` over `elapsed_s`
    /// seconds when RAPL is unavailable (`NotAvailable`). Returns `EnergySpent::absent()` if
    /// both RAPL and `hal_reader` are unavailable.
    pub fn measure_with_fallback<R, F, T>(
        hal_reader: &R,
        elapsed_s: f64,
        step: F,
    ) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        R: PackagePowerReader,
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let before = reading();
        let value = step()?;
        let spent = match (before, reading()) {
            (Some(a), Some(b)) => EnergySpent::measured(b.delta(&a))?,
            _ => match hal_reader.package_power_watts() {
                Ok(watts) if elapsed_s.is_finite() && elapsed_s > 0.0 => {
                    EnergySpent::measured(watts.into_inner() * elapsed_s)?
                }
                _ => EnergySpent::absent(),
            },
        };
        Ok((value, spent))
    }
}

impl StepEnergyMeter for PackageEnergyMeter {
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let before = reading();
        let value = step()?;
        let spent = match (before, reading()) {
            (Some(a), Some(b)) => EnergySpent::measured(b.delta(&a))?,
            _ => EnergySpent::absent(),
        };
        Ok((value, spent))
    }
}

/// [`StepEnergyMeter`] pairing the host RAPL counter with a [`PackagePowerReader`] HAL fallback.
#[derive(Clone, Copy, Debug)]
pub struct FallbackPackageEnergyMeter<R> {
    /// HAL package power reader consulted when RAPL returns `NotAvailable`.
    pub reader: R,
}

impl<R: PackagePowerReader> StepEnergyMeter for FallbackPackageEnergyMeter<R> {
    fn measure<F, T>(&self, step: F) -> Result<(T, EnergySpent), CombinatorRefuse>
    where
        F: FnOnce() -> Result<T, CombinatorRefuse>,
    {
        let before = reading();
        let t0 = Instant::now();
        let value = step()?;
        let elapsed_s = t0.elapsed().as_secs_f64();
        let spent = match (before, reading()) {
            (Some(a), Some(b)) => EnergySpent::measured(b.delta(&a))?,
            _ => match self.reader.package_power_watts() {
                Ok(watts) if elapsed_s.is_finite() && elapsed_s > 0.0 => {
                    EnergySpent::measured(watts.into_inner() * elapsed_s)?
                }
                _ => EnergySpent::absent(),
            },
        };
        Ok((value, spent))
    }
}
