// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests for `UNFOLD-AS-LANDSCAPE-COMPOSITE`: thermal + mechanical factors typed by
//! `umst_algebra::landscape_regime::LandscapeRegime` compose into one admissible step
//! carrying monotone `umst_ucrs::observation::UcrsObservedAt` stamps, refusing energy
//! creation, regime mismatch, absent regimes, or non-monotone stamps.

use umst_algebra::landscape_regime::LandscapeRegime;
use umst_manifold::solve::landscape_composite::{
    compose_landscape_step, CompositeFactor, LandscapeCompositeRefusal,
};
use umst_math::exact::Rational;
use umst_ucrs::observation::{StampTier, UcrsObservedAt};

fn rat(n: i128, d: i128) -> Rational {
    Rational::new(n, d).expect("exact rational")
}

fn stamp(seq: u64) -> UcrsObservedAt {
    UcrsObservedAt {
        stamp_tier: StampTier::UcrsTier2,
        ucrs_seq: Some(seq),
        phase_entropy_bits_q: None,
        phase_entropy_bits_scale: None,
        credit_head_bits_q: None,
        credit_head_bits_scale: None,
        wall_ms: None,
    }
}

#[test]
fn thermal_and_mechanical_factors_compose_and_refuse_energy_creation_or_regime_mismatch() {
    let s0 = stamp(800_000);
    let s1 = stamp(800_010);
    let factors = vec![
        CompositeFactor {
            name: "thermal_diffusion".to_owned(),
            regime: LandscapeRegime::LocalEquilibrium,
            conserving_bracket_work: rat(1, 5),
            dissipation: rat(2, 5),
        },
        CompositeFactor {
            name: "mechanical_viscoelastic".to_owned(),
            regime: LandscapeRegime::LocalEquilibrium,
            conserving_bracket_work: rat(-1, 5),
            dissipation: rat(3, 10),
        },
    ];
    let step = compose_landscape_step(LandscapeRegime::LocalEquilibrium, s0.clone(), s1.clone(), &factors)
        .expect("admitted step");
    assert_eq!(step.total_dissipation, rat(7, 10));
    assert_eq!(step.net_conserving_work, Rational::int(0));
    assert_eq!(step.start_stamp.ucrs_seq, Some(800_000));
    assert_eq!(step.end_stamp.ucrs_seq, Some(800_010));
    assert_eq!(step.factor_count, 2);

    // Planted factor creating energy is refused.
    let bad_energy = vec![CompositeFactor {
        name: "planted_negative".to_owned(),
        regime: LandscapeRegime::LocalEquilibrium,
        conserving_bracket_work: Rational::int(0),
        dissipation: rat(-1, 4),
    }];
    assert_eq!(
        compose_landscape_step(LandscapeRegime::LocalEquilibrium, s0.clone(), s1.clone(), &bad_energy),
        Err(LandscapeCompositeRefusal::EnergyCreatingFactor {
            name: "planted_negative".to_owned(),
            dissipation: rat(-1, 4),
        })
    );

    // Out-of-regime factor is refused.
    let bad_regime = vec![CompositeFactor {
        name: "quantum_factor".to_owned(),
        regime: LandscapeRegime::QuantumCoherent,
        conserving_bracket_work: Rational::int(0),
        dissipation: rat(1, 4),
    }];
    assert_eq!(
        compose_landscape_step(LandscapeRegime::LocalEquilibrium, s0.clone(), s1.clone(), &bad_regime),
        Err(LandscapeCompositeRefusal::RegimeMismatch {
            factor: "quantum_factor".to_owned(),
            expected: LandscapeRegime::LocalEquilibrium,
            found: LandscapeRegime::QuantumCoherent,
        })
    );

    // Non-monotone UCRS interval is refused.
    assert_eq!(
        compose_landscape_step(LandscapeRegime::LocalEquilibrium, s1, s0, &factors),
        Err(LandscapeCompositeRefusal::NonMonotoneUcrsInterval {
            start_seq: Some(800_010),
            end_seq: Some(800_000),
        })
    );
}
