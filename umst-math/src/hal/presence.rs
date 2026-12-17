// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! `UnitPresence<U>` — Q5 *tagged sum* (FORWARD-PLAN §0.1) with four *honest* absence reasons (NED §0.5).
//!
//! - [`UnitPresence::Present`]: a witness `U` (in H-8, a [`super::traits::HardwareUnit`] impl)
//! - [`UnitPresence::AbsentByArch`]: *physically* absent (e.g. ANE on Linux, dGPU on MacBook w/o dGPU)
//! - [`UnitPresence::AbsentByConfig`]: not exposed / policy-off (H-8 stub: **all** units start here)
//! - [`UnitPresence::AbsentByFault(Reason)`]: *could* exist but we failed to read it
//!
//! # I2 (category)
//! `UnitPresence` is the object carrier per [`super::kinds::UnitKind`] in [`super::inventory::HardwareInventory`].
//! Pattern matching on this ADT is **exhaustive** in Rust; law (c) in `hal_trait_laws` reifies totality.
//!
//! # I3
//! No hidden `null`: every row is *one* of the four.

use std::string::String;

/// NED-typed fault reason (serial patterns scrubbed in B-7; H-8 carries structure only)
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AbsentReason {
    /// Opaque u32 for RED fixtures / stable hashing
    pub code: u32,
    /// Human/operator message (not a device serial in H-8)
    pub message: String,
}

/// The five-state presence ADT (Q5 + `UNITPRESENCE-GENERIC-IN-MATH`):
///
/// Mapping between H-8 names and `umst-hal` constructors:
/// - `here(u)` -> [`UnitPresence::Present`]
/// - `here_no_permission()` -> [`UnitPresence::AbsentByConfig`]
/// - `absent()` -> [`UnitPresence::AbsentByArch`]
/// - `fault(reason)` -> [`UnitPresence::AbsentByFault`]
/// - [`UnitPresence::Unchecked`] -> seen on the bus but not yet calibrated (actuation must reject)
#[derive(Clone, Debug, PartialEq)]
pub enum UnitPresence<U> {
    /// Present: hardware unit *witness* (calibrated and trusted for actuation).
    Present(U),
    /// Seen on the host but not calibrated; actuation must refuse.
    Unchecked(U),
    /// Not on this architecture.
    AbsentByArch,
    /// Policy / configuration excludes this lane (H-8 *stub* default for every kind).
    AbsentByConfig,
    /// Probing failed honestly.
    AbsentByFault(AbsentReason),
}

impl<U> UnitPresence<U> {
    /// Construct a calibrated present unit (`Here = Present`).
    #[must_use]
    pub const fn here(u: U) -> Self {
        Self::Present(u)
    }

    /// Construct a policy/permission-excluded unit (`HereNoPermission = AbsentByConfig`).
    #[must_use]
    pub const fn here_no_permission() -> Self {
        Self::AbsentByConfig
    }

    /// Construct a physically absent unit (`Absent = AbsentByArch`).
    #[must_use]
    pub const fn absent() -> Self {
        Self::AbsentByArch
    }

    /// Construct a faulted probe (`Fault = AbsentByFault`).
    #[must_use]
    pub const fn fault(reason: AbsentReason) -> Self {
        Self::AbsentByFault(reason)
    }

    /// `true` iff this unit is calibrated and present (`Present`); `Unchecked` and all absences
    /// return `false` so actuation refuses uncalibrated or absent hardware.
    #[must_use]
    pub const fn is_trusted_for_actuation(&self) -> bool {
        matches!(self, Self::Present(_))
    }

    /// Stable string for operator logs (H-9 `tracing::info!`); not a `REGISTRY` token.
    #[must_use]
    pub fn short_label(&self) -> &'static str {
        if self.is_trusted_for_actuation() {
            return "Present";
        }
        match self {
            Self::Present(_) => "Present",
            Self::Unchecked(_) => "Unchecked",
            Self::AbsentByArch => "AbsentByArch",
            Self::AbsentByConfig => "AbsentByConfig",
            Self::AbsentByFault(_) => "AbsentByFault",
        }
    }

    /// Map `Present` and `Unchecked` through `f`; preserve absence functorially on the remaining cases.
    #[must_use]
    pub fn map<V, F: FnOnce(U) -> V>(self, f: F) -> UnitPresence<V> {
        match self {
            Self::Present(u) => UnitPresence::here(f(u)),
            Self::Unchecked(u) => UnitPresence::Unchecked(f(u)),
            Self::AbsentByArch => UnitPresence::absent(),
            Self::AbsentByConfig => UnitPresence::here_no_permission(),
            Self::AbsentByFault(r) => UnitPresence::fault(r),
        }
    }
}
