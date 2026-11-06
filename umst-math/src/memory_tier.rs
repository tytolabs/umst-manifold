// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The three memory tiers as one type, with pairwise disjoint entry sets and the legal promotion edges, once.
//!
//! Pinned to `Memory.TierDisjoint` (umst-formal `Lean/Memory/TierDisjoint.lean`, `MemoryTier.PairwiseDisjoint`): an
//! entry belongs to the tier its tag names, so the entry sets of two distinct tiers share no entry. The promotion
//! edges are a Policy: an ephemeral entry persists to the device tier, a device entry federates under an operator
//! attestation, and every other pair is a typed [`TierPromotionRefusal`]. Everything here is total and pure.

/// Memory tier tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MemoryTier {
    /// Held for the process lifetime only.
    Ephemeral,
    /// Persisted on one device.
    Device,
    /// Shared across devices.
    Federated,
}

impl MemoryTier {
    /// Every tier, once.
    pub const ALL: [Self; 3] = [Self::Ephemeral, Self::Device, Self::Federated];
}

/// An entry carrying its tier tag; it belongs to exactly that tier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierEntry<P> {
    /// The tier the entry belongs to.
    pub tier: MemoryTier,
    /// The entry content.
    pub payload: P,
}

/// Tier membership: `entry` is in the entry set of `tier` iff its tag equals `tier`.
#[must_use]
pub fn in_tier<P>(entry: &TierEntry<P>, tier: MemoryTier) -> bool {
    entry.tier == tier
}

/// An operator attestation: a non-zero 16-byte session nonce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperatorAttestation {
    nonce: [u8; 16],
}

/// Refusal to form an attestation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttestationRefusal {
    /// The all-zero nonce names no operator session.
    ZeroNonce,
}

impl OperatorAttestation {
    /// Attestation from a session nonce; the zero nonce is refused.
    pub fn new(nonce: [u8; 16]) -> Result<Self, AttestationRefusal> {
        if nonce.iter().all(|b| *b == 0) {
            Err(AttestationRefusal::ZeroNonce)
        } else {
            Ok(Self { nonce })
        }
    }

    /// The session nonce.
    #[must_use]
    pub fn nonce(&self) -> [u8; 16] {
        self.nonce
    }
}

/// Refusal of a promotion edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TierPromotionRefusal {
    /// Source and target tier are equal.
    SameTier(MemoryTier),
    /// Device to federated needs an operator attestation.
    AttestationRequired,
    /// The pair is not a promotion edge.
    NotAnEdge {
        /// Source tier.
        from: MemoryTier,
        /// Target tier.
        to: MemoryTier,
    },
}

/// Promote an entry across one legal edge; the entry keeps its payload and takes the target tag.
pub fn promote<P>(
    entry: TierEntry<P>,
    to: MemoryTier,
    attestation: Option<&OperatorAttestation>,
) -> Result<TierEntry<P>, TierPromotionRefusal> {
    use MemoryTier::{Device, Ephemeral, Federated};
    match (entry.tier, to) {
        (a, _) if in_tier(&entry, to) => Err(TierPromotionRefusal::SameTier(a)),
        (Ephemeral, Device) => Ok(TierEntry { tier: to, payload: entry.payload }),
        (Device, Federated) => match attestation {
            Some(_) => Ok(TierEntry { tier: to, payload: entry.payload }),
            None => Err(TierPromotionRefusal::AttestationRequired),
        },
        (from, to) => Err(TierPromotionRefusal::NotAnEdge { from, to }),
    }
}
