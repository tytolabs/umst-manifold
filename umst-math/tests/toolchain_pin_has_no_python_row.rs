// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `toolchain_pin_has_no_python_row`: verifies that the `umst-math` toolchain pin drops the
//! retired `python` row, refuses a pin file still carrying `python:` with `ToolchainRowAbsent`,
//! and no longer names `repo: "python"` as a derivation source in `tier2_derivation.rs`.

use umst_math::constants::derivation::Derivation;
use umst_math::constants::registry::REGISTRY;
use umst_math::constants::toolchain_pin::{parse, parse_strict, ToolchainRowAbsent, TOOLCHAIN};

#[test]
fn toolchain_pin_refuses_python_row_with_typed_absence() {
    let with_python = "lean: leanprover/lean4:v4.14.0\npython: 3.13.1\nrustc: 1.88\n";
    let err = parse_strict(with_python).expect_err("python row must be refused");
    assert_eq!(err.key, "python");
    assert!(matches!(err, ToolchainRowAbsent { .. }));

    // `parse` omits the retired `python` row.
    let map = parse(with_python);
    assert!(map.get("python").is_none());
    assert_eq!(map.get("rustc").map(String::as_str), Some(TOOLCHAIN.rustc));
}

#[test]
fn clean_toolchain_pin_parses_and_derivation_names_no_python_repo() {
    let clean = "lean: leanprover/lean4:v4.14.0\ncoq: 8.20.0\nagda: 2.7.0\nghc: 9.10.3\nrustc: 1.88\n";
    let map = parse_strict(clean).expect("clean pin parses");
    assert_eq!(map.get("lean").map(String::as_str), Some(TOOLCHAIN.lean));
    assert_eq!(map.get("coq").map(String::as_str), Some(TOOLCHAIN.coq));
    assert_eq!(map.get("agda").map(String::as_str), Some(TOOLCHAIN.agda));
    assert_eq!(map.get("ghc").map(String::as_str), Some(TOOLCHAIN.ghc));
    assert_eq!(map.get("rustc").map(String::as_str), Some(TOOLCHAIN.rustc));
    assert!(map.get("python").is_none());

    let entry = REGISTRY
        .iter()
        .find(|e| e.name == "python_version_pin")
        .expect("registry row present");
    assert!(
        !matches!(entry.derivation, Derivation::Pin { repo: "python", .. }),
        "registry python_version_pin must no longer use Derivation::Pin {{ repo: \"python\" }}"
    );
}
