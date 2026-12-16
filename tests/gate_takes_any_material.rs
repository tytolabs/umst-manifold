// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Gate takes any material: verifies `umst-manifold` depends on no material crate and evaluates
//! arbitrary `MaterialConjuncts` implementations through the Core + Material gate composition.

use std::path::Path;
use std::process::Command;

use umst_cartridge_api::material_class::MaterialClass;
use umst_cartridge_api::material_conjuncts::{
    ConjunctSpec, ConjunctSpecRefusal, ConjunctVerdict, FormalParityAnchor, GateRejectReason,
    MaterialConjuncts, SecondLawCase,
};
use umst_manifold::gate::{
    canonical_material_verdict, canonical_open_system_transition_with_material,
    canonical_transition_outcome_with_material, transition_outcome_with_material,
    CoreThermodynamicState, CoreTransitionRefusal, MaterialGateRefusal, TRANSITION_TOLERANCE,
};

#[derive(Debug, Clone, Copy, PartialEq)]
struct DamageWitness {
    old_damage: f64,
    new_damage: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum DamageRefusal {
    OutOfRange { damage: f64 },
}

impl std::fmt::Display for DamageRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfRange { damage } => {
                write!(f, "damage variable must be finite in [0, 1] (got {damage})")
            }
        }
    }
}

impl std::error::Error for DamageRefusal {}

#[derive(Debug, Clone, Copy, Default)]
struct DamageFixtureMaterial {
    tolerance: f64,
}

impl MaterialConjuncts for DamageFixtureMaterial {
    type Witness = DamageWitness;
    type Refuse = DamageRefusal;

    fn class(&self) -> MaterialClass {
        MaterialClass::CompositeSandwich
    }

    fn conjuncts(&self) -> Result<Vec<ConjunctSpec>, ConjunctSpecRefusal> {
        Ok(vec![ConjunctSpec::new(
            "damage_irreversible",
            Some(SecondLawCase::Transition),
            FormalParityAnchor::ParityKey("fracture.at2_damage_update".to_owned()),
        )?])
    }

    fn evaluate(&self, witness: &Self::Witness) -> Result<ConjunctVerdict, Self::Refuse> {
        for d in [witness.old_damage, witness.new_damage] {
            if !d.is_finite() || !(0.0..=1.0).contains(&d) {
                return Err(DamageRefusal::OutOfRange { damage: d });
            }
        }
        if witness.new_damage + self.tolerance >= witness.old_damage {
            Ok(ConjunctVerdict::Accepted)
        } else {
            Ok(ConjunctVerdict::Rejected(
                GateRejectReason::ReactionExtentRegression,
            ))
        }
    }
}

fn valid_core_step() -> (CoreThermodynamicState, CoreThermodynamicState) {
    let old = CoreThermodynamicState {
        density: 1800.0,
        temperature: 298.15,
        free_energy: 1_200.0,
        entropy: 400.0,
    };
    let new = CoreThermodynamicState {
        density: 1800.0,
        temperature: 298.15,
        free_energy: 1_120.0,
        entropy: 402.0,
    };
    (old, new)
}

#[test]
fn cargo_tree_of_umst_manifold_names_no_material_crate() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_path = manifest_dir.join("Cargo.toml");
    let cargo_toml = std::fs::read_to_string(&manifest_path).expect("read umst-manifold Cargo.toml");
    for forbidden in [
        "umst-cartridge-concrete",
        "umst-concrete-cartridge",
        "umst-cartridge-polymers",
        "umst-cartridge-metals",
        "umst-cartridge-composites",
        "umst-cartridge-steel",
    ] {
        assert!(
            !cargo_toml.contains(forbidden),
            "umst-manifold/Cargo.toml must not reference material crate `{forbidden}`"
        );
    }

    let output = Command::new("cargo")
        .args([
            "tree",
            "--offline",
            "--manifest-path",
            manifest_path.to_str().expect("utf-8 manifest path"),
        ])
        .output()
        .expect("run cargo tree --offline on umst-manifold");
    assert!(
        output.status.success(),
        "cargo tree --offline failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8_lossy(&output.stdout);
    for line in tree.lines() {
        if let Some(rest) = line.split("umst-cartridge-").nth(1) {
            let pkg = rest.split_whitespace().next().unwrap_or("");
            assert_eq!(
                pkg, "api",
                "umst-manifold cargo tree must not depend on material crate `umst-cartridge-{pkg}`"
            );
        }
    }
}

#[test]
fn fixture_damage_material_passes_and_refuses_through_manifold_gate() {
    let material = DamageFixtureMaterial {
        tolerance: TRANSITION_TOLERANCE,
    };
    let specs = material.conjuncts().expect("valid damage conjunct spec");
    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0].second_law_case(), SecondLawCase::Transition);
    assert_eq!(specs[0].anchor().as_str(), "fracture.at2_damage_update");

    let (old, new) = valid_core_step();
    let growing_damage = DamageWitness {
        old_damage: 0.10,
        new_damage: 0.25,
    };

    let passive =
        canonical_transition_outcome_with_material(&old, &new, 1.0, &material, &growing_damage)
            .expect("valid damage transition must evaluate");
    assert!(passive.is_accepted());
    assert_eq!(passive.verdict, ConjunctVerdict::Accepted);
    assert_eq!(passive.material_verdict, ConjunctVerdict::Accepted);

    let open = canonical_open_system_transition_with_material(
        &old,
        &new,
        1.0,
        10.0,
        &material,
        &growing_damage,
    )
    .expect("valid open-system damage transition must evaluate");
    assert!(open.is_accepted());

    let healing_damage = DamageWitness {
        old_damage: 0.25,
        new_damage: 0.10,
    };
    let rejected =
        canonical_transition_outcome_with_material(&old, &new, 1.0, &material, &healing_damage)
            .expect("damage healing evaluates to typed rejection");
    assert!(!rejected.is_accepted());
    assert!(rejected.core.is_accepted());
    assert_eq!(
        rejected.verdict,
        ConjunctVerdict::Rejected(GateRejectReason::ReactionExtentRegression)
    );

    let bad_witness = DamageWitness {
        old_damage: 0.10,
        new_damage: 1.5,
    };
    let err = canonical_material_verdict(&material, &bad_witness)
        .expect_err("damage > 1.0 must return typed refusal");
    assert_eq!(err, DamageRefusal::OutOfRange { damage: 1.5 });
}

#[test]
fn core_rejection_short_circuits_even_when_material_conjunct_passes() {
    let material = DamageFixtureMaterial {
        tolerance: TRANSITION_TOLERANCE,
    };
    let (old, mut new) = valid_core_step();
    // Free energy rises in a passive step -> negative dissipation in Core.
    new.free_energy = old.free_energy + 250.0;

    let growing_damage = DamageWitness {
        old_damage: 0.10,
        new_damage: 0.20,
    };
    let outcome = transition_outcome_with_material(
        &old,
        &new,
        1.0,
        TRANSITION_TOLERANCE,
        &material,
        &growing_damage,
    )
    .expect("core rejection must still evaluate cleanly");
    assert!(!outcome.is_accepted());
    assert_eq!(outcome.material_verdict, ConjunctVerdict::Accepted);
    assert_eq!(
        outcome.verdict,
        ConjunctVerdict::Rejected(GateRejectReason::NegativeDissipation)
    );
}

#[test]
fn core_thermodynamic_state_rejects_malformed_inputs() {
    let material = DamageFixtureMaterial {
        tolerance: TRANSITION_TOLERANCE,
    };
    let (mut old, new) = valid_core_step();
    old.temperature = 0.0;
    let witness = DamageWitness {
        old_damage: 0.0,
        new_damage: 0.1,
    };
    let err = canonical_transition_outcome_with_material(&old, &new, 1.0, &material, &witness)
        .expect_err("non-positive temperature must be refused");
    assert_eq!(
        err,
        MaterialGateRefusal::Core(CoreTransitionRefusal::MalformedState)
    );

    let (valid_old, valid_new) = valid_core_step();
    let dt_err =
        canonical_transition_outcome_with_material(&valid_old, &valid_new, 0.0, &material, &witness)
            .expect_err("dt <= 0 must be refused");
    assert_eq!(
        dt_err,
        MaterialGateRefusal::Core(CoreTransitionRefusal::NonPositiveDt { dt: 0.0 })
    );
}
