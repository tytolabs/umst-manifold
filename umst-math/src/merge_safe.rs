// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The merge-safety predicate and merge of two content-bound history objects, once.
//!
//! Pinned to `Memory.MergeSafe` (`mergeSafePred`, umst-formal `Lean/Memory/MergeSafe.lean`): two objects merge when
//! their content ids and their theorem ids are equal. The content id is generic, so a `u64` commit surrogate
//! (umst-urge) and an optional 16-byte memory id (egoff) take the same predicate. The merge is total and pure; a
//! mismatch is a typed [`MergeRefusal`] naming both sides.

/// An object bound to a content id and to the theorem id of its attestation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeObject<C> {
    /// Canonical content id the object is bound to.
    pub content_id: C,
    /// Theorem registry string of the attestation (exact match).
    pub theorem_id: String,
}

/// Why two objects do not merge; the content id is checked before the theorem id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergeRefusal<C> {
    /// The content ids differ.
    ContentIdMismatch {
        /// Content id of the left object.
        left: C,
        /// Content id of the right object.
        right: C,
    },
    /// The content ids agree and the theorem ids differ.
    TheoremIdMismatch {
        /// Theorem id of the left object.
        left: String,
        /// Theorem id of the right object.
        right: String,
    },
}

/// `mergeSafePred`: equal content ids and equal theorem ids.
#[must_use]
pub fn merge_safe_pred<C: Eq>(left: &MergeObject<C>, right: &MergeObject<C>) -> bool {
    left.content_id == right.content_id && left.theorem_id == right.theorem_id
}

/// Merge two objects; `Ok` exactly when [`merge_safe_pred`] holds, else the first refusal.
///
/// # Errors
/// [`MergeRefusal::ContentIdMismatch`] when the content ids differ, else
/// [`MergeRefusal::TheoremIdMismatch`] when the theorem ids differ.
pub fn merge<C: Eq + Clone>(
    left: &MergeObject<C>,
    right: &MergeObject<C>,
) -> Result<MergeObject<C>, MergeRefusal<C>> {
    if left.content_id != right.content_id {
        return Err(MergeRefusal::ContentIdMismatch {
            left: left.content_id.clone(),
            right: right.content_id.clone(),
        });
    }
    if left.theorem_id != right.theorem_id {
        return Err(MergeRefusal::TheoremIdMismatch {
            left: left.theorem_id.clone(),
            right: right.theorem_id.clone(),
        });
    }
    Ok(left.clone())
}
