// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Burn sensitivities exported as typed Derived values with a stated error bound (cell
//! MANIFOLD-AUTODIFF-DERIVED-BRIDGE, kernel half of E8).
//!
//! The runtime (Burn's autodiff backend) returns `f'(x)` as a float. The bridge brackets the derivative in exact
//! rationals and admits the float only inside that bracket:
//!
//! - the central difference `D_h = (f(x + h) − f(x − h)) / 2h` satisfies `|f'(x) − D_h| ≤ M₃ h² / 6` whenever
//!   `|f'''| ≤ M₃` on `[x − h, x + h]` (Taylor's theorem with the Lagrange remainder, applied at `x ± h` and
//!   subtracted; the intermediate-value theorem merges the two remainders into one `f'''(ξ)`);
//! - `M₃` is the caller's [`ThirdDerivativeBound`], stated in its own constant form (Derived, Bounded, Cited);
//! - the float is read exactly as its dyadic value ([`Measured::enclose`] with a zero bound), and it is admitted
//!   as [`DerivedSensitivity`] only when that value lies in `[D_h − M₃ h²/6, D_h + M₃ h²/6]`; its error bound is
//!   then the width of the bracket, since both the float and `f'(x)` lie in it.
//!
//! A float outside the bracket is the typed refusal [`AutodiffBridgeRefusal::OutsideEnclosure`]: the runtime
//! and the exact model disagree, and neither value is exported.

use umst_math::exact::{
    Enclosure, EnclosureRefusal, Measured, MeasuredRefusal, RatRefusal, Rational,
};

/// Why a derived sensitivity export fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutodiffBridgeRefusal {
    /// The difference step `h` is not strictly positive.
    NonPositiveStep(Rational),
    /// The third-derivative bound `M₃` is negative.
    NegativeThirdDerivativeBound(Rational),
    /// The runtime float is NaN or infinite, or its dyadic value leaves the exact carrier.
    RuntimeNotFinite(MeasuredRefusal),
    /// The runtime float lies outside the exact central-difference bracket.
    OutsideEnclosure {
        /// The runtime float, read exactly.
        runtime: Rational,
        /// The exact bracket of `f'(x)`.
        enclosure: Enclosure,
    },
    /// An exact rational operation (in the bridge or in the model `f`) refused.
    Rational(RatRefusal),
    /// The bracket could not be built.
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

/// A bound `M₃ ≥ 0` on `|f'''|` over the stencil `[x − h, x + h]`, supplied by the caller in its own constant form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThirdDerivativeBound(Rational);

impl ThirdDerivativeBound {
    /// Bind `M₃`.
    ///
    /// # Errors
    /// [`AutodiffBridgeRefusal::NegativeThirdDerivativeBound`] when `m3 < 0`.
    pub fn new(m3: Rational) -> Result<Self, AutodiffBridgeRefusal> {
        if m3.is_negative() {
            return Err(AutodiffBridgeRefusal::NegativeThirdDerivativeBound(m3));
        }
        Ok(Self(m3))
    }

    /// The bound `M₃`.
    pub fn value(self) -> Rational {
        self.0
    }
}

/// The exact central-difference bracket of `f'(x)`: `[D_h − M₃ h²/6, D_h + M₃ h²/6]`.
///
/// # Errors
/// [`AutodiffBridgeRefusal::NonPositiveStep`] for `h ≤ 0`, and the rational refusals of the bridge or of `f`.
pub fn central_difference_enclosure<F>(
    f: F,
    x: Rational,
    h: Rational,
    m3: ThirdDerivativeBound,
) -> Result<Enclosure, AutodiffBridgeRefusal>
where
    F: Fn(Rational) -> Result<Rational, RatRefusal>,
{
    if !h.is_positive() {
        return Err(AutodiffBridgeRefusal::NonPositiveStep(h));
    }
    let fp = f(x.checked_add(h)?)?;
    let fm = f(x.checked_sub(h)?)?;
    let slope = fp.checked_sub(fm)?.checked_div(h.checked_add(h)?)?;
    let half_width = m3
        .value()
        .checked_mul(h.checked_mul(h)?)?
        .checked_div(Rational::int(6))?;
    Ok(Enclosure::new(
        slope.checked_sub(half_width)?,
        slope.checked_add(half_width)?,
    )?)
}

/// A runtime sensitivity admitted as Derived: the float, its exact value, and the bracket that holds both it and
/// `f'(x)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DerivedSensitivity {
    runtime: f64,
    runtime_exact: Rational,
    enclosure: Enclosure,
}

impl DerivedSensitivity {
    /// The runtime float as Burn returned it.
    pub fn runtime(&self) -> f64 {
        self.runtime
    }

    /// The runtime float read exactly.
    pub fn runtime_exact(&self) -> Rational {
        self.runtime_exact
    }

    /// The exact bracket of `f'(x)`, which also holds [`Self::runtime_exact`].
    pub fn enclosure(&self) -> Enclosure {
        self.enclosure
    }

    /// The stated error bound `|runtime − f'(x)| ≤ width`, both values lying in the bracket.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] when the width leaves `i128`.
    pub fn error_bound(&self) -> Result<Rational, RatRefusal> {
        self.enclosure.width()
    }
}

/// Admit a runtime sensitivity `runtime ≈ f'(x)` as Derived when its exact value lies in the central-difference
/// bracket of `f` at `x` with step `h` and third-derivative bound `m3`.
///
/// # Errors
/// [`AutodiffBridgeRefusal::RuntimeNotFinite`] for a NaN or infinite float, [`AutodiffBridgeRefusal::OutsideEnclosure`]
/// when the float lies outside the bracket, and the refusals of [`central_difference_enclosure`].
pub fn derived_sensitivity<F>(
    runtime: f64,
    f: F,
    x: Rational,
    h: Rational,
    m3: ThirdDerivativeBound,
) -> Result<DerivedSensitivity, AutodiffBridgeRefusal>
where
    F: Fn(Rational) -> Result<Rational, RatRefusal>,
{
    let read = Measured::new(runtime, 0.0)
        .enclose()
        .map_err(AutodiffBridgeRefusal::RuntimeNotFinite)?;
    let enclosure = central_difference_enclosure(f, x, h, m3)?;
    if !(enclosure.contains(read.lo()) && enclosure.contains(read.hi())) {
        return Err(AutodiffBridgeRefusal::OutsideEnclosure {
            runtime: read.lo(),
            enclosure,
        });
    }
    Ok(DerivedSensitivity {
        runtime,
        runtime_exact: read.lo(),
        enclosure,
    })
}
