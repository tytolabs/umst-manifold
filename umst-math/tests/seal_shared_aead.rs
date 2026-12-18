// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Seal shared AEAD post-quantum round-trip and adversarial refusal tests (`SEC-SEAL-SHARED-AEAD`).

use umst_math::crypto::seal::{
    generate_pq_keypair, open_envelope, seal_to_recipients, SealRecipient, SealRefusal,
    SealSuiteId,
};

#[test]
fn pq_seal_round_trip_and_refuses_tamper_wrong_key_classical_and_mixed() {
    let (pk1, sk1) = generate_pq_keypair();
    let (_pk2, sk2) = generate_pq_keypair();
    let plaintext = b"umst-post-quantum-sealed-payload";

    let env = seal_to_recipients(
        SealSuiteId::MlKem768Blake3Aead,
        &[SealRecipient::PqMlKem768(pk1.clone())],
        plaintext,
    )
    .expect("pq seal succeeds");
    let opened = open_envelope(&env, &sk1).expect("pq open succeeds");
    assert_eq!(opened, plaintext);

    // Wrong key is refused.
    assert_eq!(
        open_envelope(&env, &sk2),
        Err(SealRefusal::AuthenticationFailed)
    );

    // Single flipped ciphertext byte is refused.
    let mut tampered = env.clone();
    tampered.ciphertext[0] ^= 0x01;
    assert_eq!(
        open_envelope(&tampered, &sk1),
        Err(SealRefusal::AuthenticationFailed)
    );

    // Classical suite id is refused.
    assert_eq!(
        seal_to_recipients(
            SealSuiteId::ClassicalX25519Only,
            &[SealRecipient::PqMlKem768(pk1.clone())],
            plaintext,
        ),
        Err(SealRefusal::ClassicalSuiteRefused)
    );

    // Mixed classical + PQ recipient set is refused.
    assert_eq!(
        seal_to_recipients(
            SealSuiteId::MlKem768Blake3Aead,
            &[
                SealRecipient::PqMlKem768(pk1),
                SealRecipient::ClassicalOnly(vec![0xAA; 32]),
            ],
            plaintext,
        ),
        Err(SealRefusal::MixedRecipientSetRefused)
    );
}
