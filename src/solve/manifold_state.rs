// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lie-group states with an exact retraction and transport (cell UNFOLD-MANIFOLD-STATE, law L5 of
//! `workspace/docs/blueprints/UMST_UNFOLD_CROSS_DOMAIN.md`).
//!
//! A solve whose state lives on a rotation group steps in the tangent space and returns to the group by a
//! retraction. The Cayley map is used, because it sends a rational tangent to a rational rotation: no angle, no
//! `π` and no trigonometric enclosure enters, and the group constraint holds exactly in ℚ.
//!
//! - SO(2): `cay(ω) = ((1 − v²) / (1 + v²), 2v / (1 + v²))` with `v = ω / 2`, a unit complex number;
//!   [`So2::retract`] is `x · cay(ω)`.
//! - SO(3): `cay(ω) = ((1 − |v|²) I + 2 v vᵀ + 2 [v]ₓ) / (1 + |v|²)` with `v = ω / 2` (the rotation of the
//!   quaternion `(1, v)`); [`So3::retract`] is `R · cay(ω)`.
//!
//! Tangents are left-trivialised (body coordinates), so transport along the group keeps the body coordinates and
//! moves the spatial vector by `R_to R_fromᵀ`, an isometry.
//!
//! Law L5 (refinement commutes with the step within the tolerance chain) is the stated bound
//! [`So2::refinement_defect_bound`]: one retraction by `ω` and two by `ω / 2` differ in angle by
//! `|2 atan(ω/2) − 4 atan(ω/4)| ≤ |ω|³ / 16`, since `g(x) = 2 atan x − 4 atan(x/2)` has `|g'(x)| ≤ 3x²/2`; the chord
//! is at most the angle, so the squared chord is at most `ω⁶ / 256` (Derived).

use umst_math::exact::{RatRefusal, Rational};

/// Why a manifold state or step is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifoldStateRefusal {
    /// The components do not satisfy the group constraint exactly.
    NotOnManifold,
    /// Exact arithmetic left `i128` (repeated rational products grow).
    Arithmetic(RatRefusal),
}

impl From<RatRefusal> for ManifoldStateRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Arithmetic(r)
    }
}

fn one() -> Rational {
    Rational::int(1)
}

fn zero() -> Rational {
    Rational::int(0)
}

fn sum(xs: &[Rational]) -> Result<Rational, RatRefusal> {
    xs.iter().try_fold(zero(), |acc, &x| acc.checked_add(x))
}

/// A state on a Lie group with a left-trivialised tangent space.
pub trait ManifoldState: Sized + Clone + PartialEq {
    /// Body-frame tangent coordinates.
    type Tangent: Clone + PartialEq;

    /// The group identity.
    fn identity() -> Self;

    /// Retract the body tangent `v` at `self` back onto the group.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] when exact arithmetic leaves `i128`.
    fn retract(&self, v: &Self::Tangent) -> Result<Self, ManifoldStateRefusal>;

    /// Scale a tangent by an exact rational.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    fn scale(v: &Self::Tangent, k: Rational) -> Result<Self::Tangent, ManifoldStateRefusal>;

    /// Squared chordal distance in the ambient coordinates.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    fn chord_sq(&self, other: &Self) -> Result<Rational, ManifoldStateRefusal>;
}

/// A rotation of the plane as the unit complex number `c + i s`, `c² + s² = 1` exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct So2 {
    c: Rational,
    s: Rational,
}

impl So2 {
    /// Bind `(c, s)` on the unit circle.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::NotOnManifold`] when `c² + s² ≠ 1`.
    pub fn new(c: Rational, s: Rational) -> Result<Self, ManifoldStateRefusal> {
        if c.checked_mul(c)?.checked_add(s.checked_mul(s)?)? != one() {
            return Err(ManifoldStateRefusal::NotOnManifold);
        }
        Ok(Self { c, s })
    }

    /// `cos θ`.
    #[cfg(test)]
    pub(crate) fn cos(self) -> Rational {
        self.c
    }

    /// `sin θ`.
    #[cfg(test)]
    pub(crate) fn sin(self) -> Rational {
        self.s
    }

    /// The Cayley rotation of the tangent `ω`.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    pub fn cayley(omega: Rational) -> Result<Self, ManifoldStateRefusal> {
        let v = omega.checked_div(Rational::int(2))?;
        let v2 = v.checked_mul(v)?;
        let n = one().checked_add(v2)?;
        Ok(Self {
            c: one().checked_sub(v2)?.checked_div(n)?,
            s: v.checked_add(v)?.checked_div(n)?,
        })
    }

    /// Group product (complex multiplication).
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    pub(crate) fn compose(self, other: Self) -> Result<Self, ManifoldStateRefusal> {
        Ok(Self {
            c: self
                .c
                .checked_mul(other.c)?
                .checked_sub(self.s.checked_mul(other.s)?)?,
            s: self
                .c
                .checked_mul(other.s)?
                .checked_add(self.s.checked_mul(other.c)?)?,
        })
    }

    /// The L5 bound on the squared chord between one retraction by `ω` and two by `ω / 2`: `ω⁶ / 256`.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    pub fn refinement_defect_bound(omega: Rational) -> Result<Rational, ManifoldStateRefusal> {
        let w2 = omega.checked_mul(omega)?;
        Ok(w2
            .checked_mul(w2)?
            .checked_mul(w2)?
            .checked_div(Rational::int(256))?)
    }
}

impl ManifoldState for So2 {
    type Tangent = Rational;

    fn identity() -> Self {
        Self {
            c: one(),
            s: zero(),
        }
    }

    fn retract(&self, v: &Rational) -> Result<Self, ManifoldStateRefusal> {
        self.compose(Self::cayley(*v)?)
    }

    fn scale(v: &Rational, k: Rational) -> Result<Rational, ManifoldStateRefusal> {
        Ok(v.checked_mul(k)?)
    }

    fn chord_sq(&self, other: &Self) -> Result<Rational, ManifoldStateRefusal> {
        let dc = self.c.checked_sub(other.c)?;
        let ds = self.s.checked_sub(other.s)?;
        Ok(dc.checked_mul(dc)?.checked_add(ds.checked_mul(ds)?)?)
    }
}

/// A rotation of space as an exact orthogonal matrix with determinant one, row-major.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct So3 {
    m: [[Rational; 3]; 3],
}

impl So3 {
    /// Bind a matrix checked orthogonal (`RᵀR = I`) with `det R = 1`, exactly.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::NotOnManifold`] when either fails.
    pub fn new(m: [[Rational; 3]; 3]) -> Result<Self, ManifoldStateRefusal> {
        let r = Self { m };
        let rtr = r.transpose().compose(r)?;
        if rtr != Self::identity() || r.det()? != one() {
            return Err(ManifoldStateRefusal::NotOnManifold);
        }
        Ok(r)
    }

    /// The matrix.
    #[cfg(test)]
    pub(crate) fn matrix(&self) -> [[Rational; 3]; 3] {
        self.m
    }

    /// `Rᵀ = R⁻¹`.
    pub(crate) fn transpose(&self) -> Self {
        let mut t = self.m;
        for (i, row) in t.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x = self.m[j][i];
            }
        }
        Self { m: t }
    }

    /// Determinant.
    ///
    /// # Errors
    /// [`RatRefusal::Overflow`] on overflow.
    pub(crate) fn det(&self) -> Result<Rational, RatRefusal> {
        let m = &self.m;
        let minor = |a: usize, b: usize, c: usize, d: usize| -> Result<Rational, RatRefusal> {
            m[1][a]
                .checked_mul(m[2][b])?
                .checked_sub(m[1][c].checked_mul(m[2][d])?)
        };
        m[0][0]
            .checked_mul(minor(1, 2, 2, 1)?)?
            .checked_sub(m[0][1].checked_mul(minor(0, 2, 2, 0)?)?)?
            .checked_add(m[0][2].checked_mul(minor(0, 1, 1, 0)?)?)
    }

    /// Group product.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    pub(crate) fn compose(&self, other: Self) -> Result<Self, ManifoldStateRefusal> {
        let mut out = [[zero(); 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x = sum(&[
                    self.m[i][0].checked_mul(other.m[0][j])?,
                    self.m[i][1].checked_mul(other.m[1][j])?,
                    self.m[i][2].checked_mul(other.m[2][j])?,
                ])?;
            }
        }
        Ok(Self { m: out })
    }

    /// `R v`.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    #[cfg(test)]
    pub(crate) fn apply(&self, v: &[Rational; 3]) -> Result<[Rational; 3], ManifoldStateRefusal> {
        let mut out = [zero(); 3];
        for (i, x) in out.iter_mut().enumerate() {
            *x = sum(&[
                self.m[i][0].checked_mul(v[0])?,
                self.m[i][1].checked_mul(v[1])?,
                self.m[i][2].checked_mul(v[2])?,
            ])?;
        }
        Ok(out)
    }

    /// The Cayley rotation of the tangent `ω`.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    pub fn cayley(omega: &[Rational; 3]) -> Result<Self, ManifoldStateRefusal> {
        let two = Rational::int(2);
        let v = [
            omega[0].checked_div(two)?,
            omega[1].checked_div(two)?,
            omega[2].checked_div(two)?,
        ];
        let v2 = sum(&[
            v[0].checked_mul(v[0])?,
            v[1].checked_mul(v[1])?,
            v[2].checked_mul(v[2])?,
        ])?;
        let n = one().checked_add(v2)?;
        let diag = one().checked_sub(v2)?;
        // [v]ₓ: the cross-product matrix.
        let cross = [
            [zero(), v[2].checked_neg()?, v[1]],
            [v[2], zero(), v[0].checked_neg()?],
            [v[1].checked_neg()?, v[0], zero()],
        ];
        let mut m = [[zero(); 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                let d = if i == j { diag } else { zero() };
                let outer = two.checked_mul(v[i].checked_mul(v[j])?)?;
                let skew = two.checked_mul(cross[i][j])?;
                *x = sum(&[d, outer, skew])?.checked_div(n)?;
            }
        }
        Ok(Self { m })
    }

    /// Transport a spatial tangent at `self` to `to` along the left-invariant frame: the body coordinates are kept,
    /// so the spatial vector moves by `R_to R_selfᵀ`.
    ///
    /// # Errors
    /// [`ManifoldStateRefusal::Arithmetic`] on overflow.
    #[cfg(test)]
    pub(crate) fn transport(
        &self,
        to: &Self,
        v_spatial: &[Rational; 3],
    ) -> Result<[Rational; 3], ManifoldStateRefusal> {
        let body = self.transpose().apply(v_spatial)?;
        to.apply(&body)
    }
}

impl ManifoldState for So3 {
    type Tangent = [Rational; 3];

    fn identity() -> Self {
        let mut m = [[zero(); 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            row[i] = one();
        }
        Self { m }
    }

    fn retract(&self, v: &[Rational; 3]) -> Result<Self, ManifoldStateRefusal> {
        self.compose(Self::cayley(v)?)
    }

    fn scale(v: &[Rational; 3], k: Rational) -> Result<[Rational; 3], ManifoldStateRefusal> {
        Ok([
            v[0].checked_mul(k)?,
            v[1].checked_mul(k)?,
            v[2].checked_mul(k)?,
        ])
    }

    fn chord_sq(&self, other: &Self) -> Result<Rational, ManifoldStateRefusal> {
        let mut acc = zero();
        for i in 0..3 {
            for j in 0..3 {
                let d = self.m[i][j].checked_sub(other.m[i][j])?;
                acc = acc.checked_add(d.checked_mul(d)?)?;
            }
        }
        Ok(acc)
    }
}

/// One step by `v` against two steps by `v / 2`: the refinement defect of law L5, as a squared chord.
///
/// # Errors
/// [`ManifoldStateRefusal::Arithmetic`] on overflow.
pub fn refinement_defect<M: ManifoldState>(
    x: &M,
    v: &M::Tangent,
) -> Result<Rational, ManifoldStateRefusal> {
    let whole = x.retract(v)?;
    let half = M::scale(v, Rational::new(1, 2)?)?;
    let halves = x.retract(&half)?.retract(&half)?;
    whole.chord_sq(&halves)
}

#[cfg(test)]
mod tests {
    //! The cell's tests that read the crate-private accessors; the public-surface tests run in
    //! `tests/unfold_manifold_state.rs`.

    use super::{ManifoldState, ManifoldStateRefusal, So2, So3};
    use umst_math::exact::Rational;

    fn r(n: i128, d: i128) -> Rational {
        Rational::new(n, d).expect("rational")
    }

    fn omegas() -> Vec<Rational> {
        vec![
            r(-3, 1),
            r(-1, 1),
            r(-1, 3),
            r(0, 1),
            r(1, 7),
            r(1, 2),
            r(2, 1),
            r(5, 2),
        ]
    }

    #[test]
    fn so2_retractions_stay_on_the_circle_exactly() {
        let mut x = So2::identity();
        for w in omegas() {
            x = x.retract(&w).expect("retract");
            So2::new(x.cos(), x.sin()).expect("on the circle");
        }
        // ω = 2: v = 1, cay = (0, 1), a quarter turn.
        assert_eq!(
            So2::cayley(r(2, 1)).expect("cay"),
            So2::new(r(0, 1), r(1, 1)).expect("i")
        );
        assert_eq!(
            So2::new(r(1, 1), r(1, 1)),
            Err(ManifoldStateRefusal::NotOnManifold)
        );
    }

    #[test]
    fn so3_retractions_are_exact_rotations() {
        let tangents = [
            [r(1, 1), r(0, 1), r(0, 1)],
            [r(1, 2), r(-1, 3), r(2, 1)],
            [r(0, 1), r(0, 1), r(0, 1)],
        ];
        let mut x = So3::identity();
        for w in &tangents {
            x = x.retract(w).expect("retract");
            So3::new(x.matrix()).expect("orthogonal with det 1");
        }
        let reflection = [
            [r(-1, 1), r(0, 1), r(0, 1)],
            [r(0, 1), r(1, 1), r(0, 1)],
            [r(0, 1), r(0, 1), r(1, 1)],
        ];
        assert_eq!(
            So3::new(reflection),
            Err(ManifoldStateRefusal::NotOnManifold)
        );
    }

    #[test]
    fn so3_about_one_axis_agrees_with_so2() {
        for w in omegas() {
            let q = So3::cayley(&[r(0, 1), r(0, 1), w]).expect("so3").matrix();
            let p = So2::cayley(w).expect("so2");
            assert_eq!((q[0][0], q[1][0], q[2][2]), (p.cos(), p.sin(), r(1, 1)));
        }
    }

    #[test]
    fn transport_is_an_isometry_and_round_trips() {
        let a = So3::cayley(&[r(1, 2), r(1, 1), r(-1, 3)]).expect("a");
        let b = So3::cayley(&[r(-2, 1), r(1, 5), r(0, 1)]).expect("b");
        let v = [r(3, 1), r(-1, 2), r(1, 4)];
        let moved = a.transport(&b, &v).expect("transport");
        let norm = |u: &[Rational; 3]| {
            u.iter()
                .try_fold(Rational::int(0), |acc, x| {
                    acc.checked_add(x.checked_mul(*x)?)
                })
                .expect("norm")
        };
        assert_eq!(norm(&moved), norm(&v));
        assert_eq!(b.transport(&a, &moved).expect("back"), v);
    }
}
