// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Exact rational intervals with outward rounding to a fixed scale: every operation returns an interval that
//! contains the exact result, so a decision taken on the endpoints is a decision about the real value.
//!
//! The interval and its refusal are re-exports of the exact-number kernel ([`crate::exact::Enclosure`]), never a
//! copy: the type this module defined until FLOAT-ROUTES-COMPARED-BY-ENCLOSURE moved into [`crate::exact`] whole.

pub use crate::exact::enclosure::{Enclosure as RatInterval, EnclosureRefusal as IntervalRefusal, SCALE};
