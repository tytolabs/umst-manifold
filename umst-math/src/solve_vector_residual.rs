// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Vector residual with rational interval enclosure (cell UNFOLD-VECTOR-RESIDUAL-INTERVAL).

use crate::exact::{Enclosure, EnclosureRefusal, Rational, RatRefusal};

/// Why a vector residual is ill-formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorResidualRefusal {
    /// Component lengths disagree.
    LengthMismatch {
        /// Expected length.
        expected: usize,
        /// Found length.
        found: usize,
    },
    /// Exact rational operation failed.
    Rational(RatRefusal),
    /// Interval construction failed.
    Enclosure(EnclosureRefusal),
}

impl From<RatRefusal> for VectorResidualRefusal {
    fn from(r: RatRefusal) -> Self {
        Self::Rational(r)
    }
}

impl From<EnclosureRefusal> for VectorResidualRefusal {
    fn from(e: EnclosureRefusal) -> Self {
        Self::Enclosure(e)
    }
}

/// Vector residual, Euclidean norm, and a scalar interval enclosure beside the max component residual.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorResidualInterval {
    components: Vec<Rational>,
    norm_sq_enclosure: Enclosure,
    max_component_enclosure: Enclosure,
}

impl VectorResidualInterval {
    /// Build from exact rational components; norm and max are enclosed outward on the grid.
    pub fn from_components(components: Vec<Rational>) -> Result<Self, VectorResidualRefusal> {
        if components.is_empty() {
            let zero = Rational::int(0);
            let point = Enclosure::point(zero);
            return Ok(Self {
                components,
                norm_sq_enclosure: point,
                max_component_enclosure: point,
            });
        }
        let mut norm_sq = Enclosure::point(Rational::int(0));
        let mut max_abs = Enclosure::point(Rational::int(0));
        for c in &components {
            let sq = c.checked_mul(*c)?;
            norm_sq = norm_sq.add(Enclosure::point(sq))?;
            let abs = if c.is_negative() {
                c.checked_neg()?
            } else {
                *c
            };
            max_abs = max_abs.add(Enclosure::point(abs))?;
        }
        Ok(Self {
            components,
            norm_sq_enclosure: norm_sq,
            max_component_enclosure: max_abs,
        })
    }

    /// Enclosed squared norm.
    pub fn norm_sq_enclosure(&self) -> Enclosure {
        self.norm_sq_enclosure
    }

    /// Interval beside the scalar residual (encloses max absolute component).
    pub fn scalar_enclosure(&self) -> Enclosure {
        self.max_component_enclosure
    }

    /// Component count.
    pub fn len(&self) -> usize {
        self.components.len()
    }
}

/// Pair a scalar residual enclosure with the vector certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScalarWithVectorInterval {
    /// Scalar residual interval.
    pub scalar: Enclosure,
    /// Vector-side enclosure.
    pub vector: Enclosure,
}

impl ScalarWithVectorInterval {
    /// Combine pre-built enclosures.
    pub fn pair(scalar: Enclosure, vector: Enclosure) -> Self {
        Self { scalar, vector }
    }
}
