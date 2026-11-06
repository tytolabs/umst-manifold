// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The merge-safety predicate and merge of content-bound objects live once in umst-math.

use umst_math::merge_safe::{MergeObject, MergeRefusal, merge, merge_safe_pred};

fn obj(c: u64, t: &str) -> MergeObject<u64> {
    MergeObject {
        content_id: c,
        theorem_id: t.into(),
    }
}

#[test]
fn same_theorem_different_content_is_a_content_id_mismatch() {
    assert_eq!(
        merge(&obj(1, "T"), &obj(2, "T")),
        Err(MergeRefusal::ContentIdMismatch { left: 1, right: 2 })
    );
}

#[test]
fn same_content_different_theorem_is_a_theorem_id_mismatch() {
    assert_eq!(
        merge(&obj(1, "A"), &obj(1, "B")),
        Err(MergeRefusal::TheoremIdMismatch {
            left: "A".into(),
            right: "B".into()
        })
    );
}

#[test]
fn both_differing_reports_the_content_id_first() {
    assert!(matches!(
        merge(&obj(1, "A"), &obj(2, "B")),
        Err(MergeRefusal::ContentIdMismatch { .. })
    ));
}

#[test]
fn an_equal_pair_merges_and_the_predicate_agrees_with_merge() {
    let a = obj(7, "T");
    assert_eq!(merge(&a, &a.clone()), Ok(a.clone()));
    for (l, r) in [
        (obj(1, "T"), obj(1, "T")),
        (obj(1, "T"), obj(2, "T")),
        (obj(1, "A"), obj(1, "B")),
    ] {
        assert_eq!(merge_safe_pred(&l, &r), merge(&l, &r).is_ok());
    }
}

#[test]
fn the_content_id_type_is_generic() {
    let a = MergeObject {
        content_id: Some([3u8; 16]),
        theorem_id: "T".to_string(),
    };
    let b = MergeObject {
        content_id: None,
        theorem_id: "T".to_string(),
    };
    assert!(matches!(
        merge(&a, &b),
        Err(MergeRefusal::ContentIdMismatch { .. })
    ));
}
