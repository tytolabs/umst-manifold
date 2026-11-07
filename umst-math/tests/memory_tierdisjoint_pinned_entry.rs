// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `Memory.TierDisjoint` pinned: entry sets of distinct tiers are disjoint; promotion edges and refusals are typed.

use umst_math::memory_tier::{
    AttestationRefusal, MemoryTier, OperatorAttestation, TierEntry, TierPromotionRefusal, in_tier, promote,
};
use MemoryTier::{Device, Ephemeral, Federated};

#[test]
fn entry_sets_of_distinct_tiers_are_disjoint() {
    for e in MemoryTier::ALL {
        let entry = TierEntry { tier: e, payload: 7u8 };
        let members: Vec<_> = MemoryTier::ALL.iter().filter(|t| in_tier(&entry, **t)).collect();
        assert_eq!(members, vec![&e]);
    }
}

#[test]
fn ephemeral_to_federated_is_a_typed_refusal() {
    let a = OperatorAttestation::new([1; 16]).unwrap();
    let r = promote(TierEntry { tier: Ephemeral, payload: () }, Federated, Some(&a));
    assert_eq!(r, Err(TierPromotionRefusal::NotAnEdge { from: Ephemeral, to: Federated }));
}

#[test]
fn device_to_federated_needs_attestation() {
    let e = TierEntry { tier: Device, payload: 3u32 };
    assert_eq!(promote(e.clone(), Federated, None), Err(TierPromotionRefusal::AttestationRequired));
    let a = OperatorAttestation::new([9; 16]).unwrap();
    assert_eq!(promote(e, Federated, Some(&a)), Ok(TierEntry { tier: Federated, payload: 3u32 }));
}

#[test]
fn ephemeral_persists_to_device_and_same_tier_and_reverse_refuse() {
    assert_eq!(
        promote(TierEntry { tier: Ephemeral, payload: 1 }, Device, None),
        Ok(TierEntry { tier: Device, payload: 1 })
    );
    assert_eq!(promote(TierEntry { tier: Device, payload: 1 }, Device, None), Err(TierPromotionRefusal::SameTier(Device)));
    assert_eq!(
        promote(TierEntry { tier: Federated, payload: 1 }, Device, None),
        Err(TierPromotionRefusal::NotAnEdge { from: Federated, to: Device })
    );
}

#[test]
fn zero_nonce_is_no_attestation() {
    let refused = OperatorAttestation::new([0; 16]);
    assert!(matches!(refused, Err(AttestationRefusal::ZeroNonce)));
    let nonce: [u8; 16] = core::array::from_fn(|i| i as u8 + 1);
    assert_eq!(OperatorAttestation::new(nonce).map(|a| a.nonce()).ok(), Some(nonce));
}
