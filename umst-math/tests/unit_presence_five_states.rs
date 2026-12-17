// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unit presence five states: H-8 constructors and `Unchecked` actuation refusal.

use umst_math::hal::presence::{AbsentReason, UnitPresence};

#[test]
fn unit_presence_five_states_constructors_and_unchecked_actuation_refusal() {
    let here: UnitPresence<u32> = UnitPresence::here(42);
    assert_eq!(here, UnitPresence::Present(42));
    assert!(here.is_trusted_for_actuation());
    assert_eq!(here.short_label(), "Present");

    let unchecked: UnitPresence<u32> = UnitPresence::Unchecked(42);
    assert!(!unchecked.is_trusted_for_actuation());
    assert_eq!(unchecked.short_label(), "Unchecked");
    assert_eq!(unchecked.map(|x| x + 1), UnitPresence::Unchecked(43));

    let no_perm: UnitPresence<u32> = UnitPresence::here_no_permission();
    assert_eq!(no_perm, UnitPresence::AbsentByConfig);
    assert!(!no_perm.is_trusted_for_actuation());

    let abs: UnitPresence<u32> = UnitPresence::absent();
    assert_eq!(abs, UnitPresence::AbsentByArch);
    assert!(!abs.is_trusted_for_actuation());

    let reason = AbsentReason {
        code: 7,
        message: "probe fault".to_string(),
    };
    let fault: UnitPresence<u32> = UnitPresence::fault(reason.clone());
    assert_eq!(fault, UnitPresence::AbsentByFault(reason));
    assert!(!fault.is_trusted_for_actuation());
}
