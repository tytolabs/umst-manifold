// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cell UNFOLD-VECTOR-RESIDUAL-INTERVAL: the norm enclosures hold the exact norms, the max norm is a maximum and
//! a scalar residual stands beside its vector only inside the enclosure of the norm it names.

use ordered_float::NotNan;
use umst_math::exact::{Enclosure, Measured, Rational};
use umst_math::solve_vector_residual::{ResidualNorm, VectorResidual, VectorResidualRefusal};

fn r(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("rational")
}

fn nn(x: f64) -> NotNan<f64> {
    NotNan::new(x).expect("finite")
}

#[test]
fn a_three_four_residual_has_norm_five_and_max_four() {
    let v = VectorResidual::from_exact(&[r(3, 1), r(-4, 1)]).expect("vector");
    assert_eq!(
        v.enclosure_of(ResidualNorm::Euclidean).expect("norm"),
        Enclosure::point(r(5, 1))
    );
    assert_eq!(
        v.enclosure_of(ResidualNorm::Max).expect("norm"),
        Enclosure::point(r(4, 1))
    );
}

#[test]
fn the_euclidean_enclosure_holds_the_exact_norm_and_is_tight_on_the_grid() {
    // ‖(1, 1)‖₂ = √2: the enclosure is one grid step wide and its ends square to either side of 2.
    let v = VectorResidual::from_exact(&[r(1, 1), r(1, 1)]).expect("vector");
    let e = v.enclosure_of(ResidualNorm::Euclidean).expect("norm");
    let two = r(2, 1);
    assert!(e.lo().checked_mul(e.lo()).expect("lo²") <= two);
    assert!(two <= e.hi().checked_mul(e.hi()).expect("hi²"));
    assert_eq!(e.width().expect("width"), r(1, umst_math::exact::SCALE));
}

#[test]
fn norm_enclosures_hold_the_exact_norms_over_a_grid_of_vectors() {
    let entries = [r(-7, 3), r(-1, 2), r(0, 1), r(1, 5), r(9, 4)];
    for &a in &entries {
        for &b in &entries {
            for &c in &entries {
                let v = VectorResidual::from_exact(&[a, b, c]).expect("vector");
                let sq = [a, b, c]
                    .iter()
                    .try_fold(Rational::int(0), |acc, x| {
                        acc.checked_add(x.checked_mul(*x)?)
                    })
                    .expect("Σ");
                let n = v.enclosure_of(ResidualNorm::Euclidean).expect("norm");
                assert!(
                    n.lo().checked_mul(n.lo()).expect("lo²") <= sq
                        && sq <= n.hi().checked_mul(n.hi()).expect("hi²")
                );
                let max = [a, b, c]
                    .iter()
                    .map(|x| {
                        if x.is_negative() {
                            x.checked_neg().expect("neg")
                        } else {
                            *x
                        }
                    })
                    .fold(Rational::int(0), Rational::max);
                assert!(v
                    .enclosure_of(ResidualNorm::Max)
                    .expect("norm")
                    .contains(max));
            }
        }
    }
}

#[test]
fn a_measured_component_straddling_zero_contributes_from_zero() {
    let v = VectorResidual::from_measured(&[Measured::new(0.0, 0.5), Measured::new(3.0, 0.0)])
        .expect("vector");
    assert_eq!(
        v.enclosure_of(ResidualNorm::Max).expect("norm"),
        Enclosure::new(r(3, 1), r(3, 1)).expect("max")
    );
    // Σ rᵢ² ∈ [9, 37/4]: the straddling component contributes from zero, so the norm's lower end is √9 = 3 exactly
    // and its upper end squares to at least 37/4
    let n = v.enclosure_of(ResidualNorm::Euclidean).expect("norm");
    assert_eq!(n.lo(), r(3, 1));
    assert!(r(37, 4) <= n.hi().checked_mul(n.hi()).expect("hi²"));
}

#[test]
fn the_scalar_residual_stands_beside_the_norm_it_names() {
    let v = VectorResidual::from_exact(&[r(3, 1), r(4, 1)]).expect("vector");
    assert_eq!(
        v.beside(nn(5.0), ResidualNorm::Euclidean)
            .expect("2-norm")
            .scalar(),
        nn(5.0)
    );
    assert_eq!(
        v.beside(nn(4.0), ResidualNorm::Max).expect("max").scalar(),
        nn(4.0)
    );
    // A max-norm scalar claimed as the Euclidean norm, and a sum-of-magnitudes scalar claimed as the max norm.
    assert!(matches!(
        v.beside(nn(4.0), ResidualNorm::Euclidean),
        Err(VectorResidualRefusal::ScalarOutsideEnclosure {
            norm: ResidualNorm::Euclidean,
            ..
        })
    ));
    assert!(matches!(
        v.beside(nn(7.0), ResidualNorm::Max),
        Err(VectorResidualRefusal::ScalarOutsideEnclosure {
            norm: ResidualNorm::Max,
            ..
        })
    ));
}

#[test]
fn degenerate_inputs_are_typed_refusals() {
    assert_eq!(
        VectorResidual::from_exact(&[]),
        Err(VectorResidualRefusal::Empty)
    );
    assert!(matches!(
        VectorResidual::from_measured(&[Measured::new(f64::INFINITY, 0.0)]),
        Err(VectorResidualRefusal::NotFinite(_))
    ));
    // a full-mantissa float read exactly: its square leaves i128, so the Euclidean norm is a typed refusal while the
    // max norm stands and admits the scalar
    let x = std::f64::consts::SQRT_2 - 1.0;
    let v = VectorResidual::from_measured(&[Measured::new(x, 0.0)]).expect("vector");
    assert!(matches!(
        v.enclosure_of(ResidualNorm::Euclidean),
        Err(VectorResidualRefusal::Enclosure(_) | VectorResidualRefusal::Rational(_))
    ));
    assert_eq!(
        v.beside(nn(x), ResidualNorm::Max).expect("max").scalar(),
        nn(x)
    );
}
