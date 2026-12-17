// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for backend-free [`SectionQuery`] and [`BoundSectionQuery`]
//! (`DIA-QUERY-PORT-ALIGN`).

use umst_manifold::design::query::{BoundSectionQuery, SectionQuery, SectionQueryRefusal};

#[test]
fn bound_section_query_preserves_positive_and_negative_min_margins() {
    let pos = [0.42_f32, 0.15_f32, 0.90_f32];
    let neg = [0.50_f32, -0.25_f32, 0.10_f32];
    let sections = [("face_pos", pos.as_slice()), ("edge_neg", neg.as_slice())];
    let query = BoundSectionQuery::new(&sections);

    let m_pos = query.query_section("face_pos").expect("positive section");
    assert!(
        (m_pos.0 - 0.15_f32).abs() < 1e-6,
        "positive margin must not collapse to 0.0; got {}",
        m_pos.0
    );

    let m_neg = query.query_section("edge_neg").expect("negative section");
    assert!(
        (m_neg.0 - (-0.25_f32)).abs() < 1e-6,
        "negative margin must return minimum -0.25; got {}",
        m_neg.0
    );
}

#[test]
fn bound_section_query_refuses_nan_infinite_empty_and_unknown_sections() {
    let with_nan = [0.25_f32, f32::NAN, 0.50_f32];
    let with_inf = [0.25_f32, f32::INFINITY];
    let empty: [f32; 0] = [];
    let sections = [
        ("nan_sec", with_nan.as_slice()),
        ("inf_sec", with_inf.as_slice()),
        ("empty_sec", empty.as_slice()),
    ];
    let query = BoundSectionQuery::new(&sections);

    assert_eq!(
        query.query_section("nan_sec"),
        Err(SectionQueryRefusal::NonFiniteMargin)
    );
    assert_eq!(
        query.query_section("inf_sec"),
        Err(SectionQueryRefusal::NonFiniteMargin)
    );
    assert_eq!(
        query.query_section("empty_sec"),
        Err(SectionQueryRefusal::NonFiniteMargin)
    );
    assert_eq!(
        query.query_section("missing_sec"),
        Err(SectionQueryRefusal::UnknownSection)
    );
}
