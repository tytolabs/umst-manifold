// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Backend-free section query port (`DIA-QUERY-PORT-ALIGN`).

use crate::runtime::gate::AdmissibilityMargin;

/// Refusal returned when a section margin query encounters empty, missing, or non-finite samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionQueryRefusal {
    /// No section registered under the requested identifier.
    UnknownSection,
    /// Section has no margin samples or contains a non-finite (`NaN`/`±∞`) value.
    NonFiniteMargin,
}

/// Reduce a slice of Clausius-Duhem margin samples to their true minimum.
///
/// Refuses empty slices and non-finite (`NaN`/`±∞`) samples instead of folding from `0.0`.
pub(crate) fn reduce_admissibility_margin(values: &[f32]) -> Result<f32, SectionQueryRefusal> {
    let mut min_val: Option<f32> = None;
    for &v in values {
        if !v.is_finite() {
            return Err(SectionQueryRefusal::NonFiniteMargin);
        }
        min_val = Some(match min_val {
            Some(cur) => {
                if v < cur {
                    v
                } else {
                    cur
                }
            }
            None => v,
        });
    }
    min_val.ok_or(SectionQueryRefusal::NonFiniteMargin)
}

/// Backend-free section query port (`DIA-QUERY-PORT-ALIGN`).
pub trait SectionQuery {
    /// Query the worst-case admissibility margin for `section_id`.
    fn query_section(&self, section_id: &str) -> Result<AdmissibilityMargin, SectionQueryRefusal>;
}

/// Deterministic [`SectionQuery`] implementation bound to pre-evaluated section margin slices.
#[derive(Clone, Debug)]
pub struct BoundSectionQuery<'a> {
    sections: &'a [(&'a str, &'a [f32])],
}

impl<'a> BoundSectionQuery<'a> {
    /// Construct a bound section query over `(section_id, margins)` pairs.
    #[must_use]
    pub const fn new(sections: &'a [(&'a str, &'a [f32])]) -> Self {
        Self { sections }
    }
}

impl SectionQuery for BoundSectionQuery<'_> {
    fn query_section(&self, section_id: &str) -> Result<AdmissibilityMargin, SectionQueryRefusal> {
        let (_, margins) = self
            .sections
            .iter()
            .find(|(id, _)| *id == section_id)
            .ok_or(SectionQueryRefusal::UnknownSection)?;
        Ok(AdmissibilityMargin(reduce_admissibility_margin(margins)?))
    }
}
