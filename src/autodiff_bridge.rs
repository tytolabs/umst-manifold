// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Burn sensitivity as Derived with finite-difference enclosure (cell MANIFOLD-AUTODIFF-DERIVED-BRIDGE).

use umst_math::exact::{Enclosure, EnclosureRefusal, Rational, RatRefusal};

/// Why a derived sensitivity export fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutodiffBridgeRefusal {
    /// Step size is not positive.
    NonPositiveStep,
    /// Exact rational operation failed.
    Rational(RatRefusal),
    /// Enclosure could not be built.
    Enclosure(EnclosureRefusal),
}

impl From<RatRefusal> for AutodiffBridgeRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Rational(r)
    }
}

impl From<EnclosureRefusal> for AutodiffBridgeRefusal {
    fn from(e: EnclosureRefusal) -> Self {
        Self::Enclosure(e)
    }
}

/// Typed Derived export: value plus symmetric finite-difference error bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DerivedSensitivity {
    /// Central estimate at `x`.
    pub value: Rational,
    /// Enclosed absolute error from the FD stencil.
    pub error_bound: Enclosure,
}

fn abs_rat(x: Rational) -> Result<Rational, RatRefusal> {
    if x.is_negative() {
        x.checked_neg()
    } else {
        Ok(x)
    }
}

/// Export `f'(x)` with a stated enclosure from three-point central differences.
pub fn derived_from_finite_difference<F>(
    f: F,
    x: Rational,
    h: Rational,
) -> Result<DerivedSensitivity, AutodiffBridgeRefusal>
where
    F: Fn(Rational) -> Rational,
{
    if h <= Rational::int(0) {
        return Err(AutodiffBridgeRefusal::NonPositiveStep);
    }
    let fp = f(x.checked_add(h)?);
    let fm = f(x.checked_sub(h)?);
    let two_h = h.checked_add(h)?;
    let slope = fp.checked_sub(fm)?.checked_div(two_h)?;
    let center = f(x);
    let second = fp
        .checked_add(fm)?
        .checked_sub(center.checked_add(center)?)?;
    let bound_mag = abs_rat(
        second
            .checked_mul(h)?
            .checked_mul(h)?
            .checked_div(Rational::new(6, 1)?)?,
    )?;
    let bound = Enclosure::point(bound_mag);
    Ok(DerivedSensitivity {
        value: slope,
        error_bound: bound,
    })
}
