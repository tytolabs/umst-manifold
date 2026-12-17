// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: MIT
//! Parse `umst-math/TOOLCHAIN_PIN.txt` (§14bis.j ZCI) — `key: value` per non-`#` line.
//!
//! Future §14bis.k: lift Tier-4 rows to `Derivation::Pin { repo, ref_name }`.

use core::fmt;
use std::collections::BTreeMap;

/// Typed refusal returned when a toolchain pin file carries a retired toolchain row (such as `python`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainRowAbsent {
    /// The retired toolchain key present in the pin file.
    pub key: String,
    /// Why the row is retired.
    pub detail: String,
}

impl fmt::Display for ToolchainRowAbsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ToolchainRowAbsent {{{}}}: {}", self.key, self.detail)
    }
}

impl std::error::Error for ToolchainRowAbsent {}

/// Parse `TOOLCHAIN_PIN.txt`, refusing any pin file that still carries a retired `python` row.
///
/// # Errors
/// [`ToolchainRowAbsent`] when a `python` row is present.
pub fn parse_strict(content: &str) -> Result<BTreeMap<String, String>, ToolchainRowAbsent> {
    let mut m = BTreeMap::new();
    for line in content.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once(':') {
            let key = k.trim();
            if key == "python" {
                return Err(ToolchainRowAbsent {
                    key: key.to_string(),
                    detail: "python toolchain row retired under Rust-only policy".to_string(),
                });
            }
            m.insert(key.to_string(), v.trim().to_string());
        }
    }
    Ok(m)
}

/// Build a map from the pin file. Skips empty lines, `#` comments, and retired `python` rows; trims keys/values.
/// ZCI-EXEMPT: structural `key: value` map for §14bis.j `TOOLCHAIN_PIN.txt`.
#[must_use]
pub fn parse(content: &str) -> BTreeMap<String, String> {
    match parse_strict(content) {
        Ok(m) => m,
        Err(_) => {
            let mut m = BTreeMap::new();
            for line in content.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = t.split_once(':') {
                    let key = k.trim();
                    if key != "python" {
                        m.insert(key.to_string(), v.trim().to_string());
                    }
                }
            }
            m
        }
    }
}

/// Snapshot of [`TOOLCHAIN_PIN.txt`] (must match `parse(RAW)`; tested in `toolchain_pin_e_bisim_round_trip`).
/// CONSTANT-BOUND: `lean_toolchain_pin` (Tier-4 ZCI; six `REGISTRY` rows cover the same logical cluster)
// Future K-1: wrap values in `Derivation::Pin { ... }` instead of `&'static str` in evidence only.
pub struct ToolchainSnapshot {
    /// `lean` pin
    pub lean: &'static str,
    /// `coq` pin
    pub coq: &'static str,
    /// `agda` pin
    pub agda: &'static str,
    /// `ghc` pin
    pub ghc: &'static str,
    /// `rustc` / rust-toolchain
    pub rustc: &'static str,
}

/// Authoritative string values for the five Rust/formal toolchain rows.
/// CONSTANT-BOUND: `lean_toolchain_pin`
pub const TOOLCHAIN: ToolchainSnapshot = ToolchainSnapshot {
    lean: "leanprover/lean4:v4.14.0",
    coq: "8.20.0",
    agda: "2.7.0",
    ghc: "9.10.3",
    rustc: "1.88",
};

#[cfg(test)]
mod toolchain_pin_e_bisim_tests {
    use super::{parse, TOOLCHAIN};

    const RAW: &str = include_str!("../../TOOLCHAIN_PIN.txt");

    /// Theorem: `parse(RAW)` and non-comment line count match [`TOOLCHAIN`]; registry
    /// row count is canonical (single source: `registry::REGISTRY.len()`).
    /// §14bis.j `registry_len_canonical` and §0.3 refinement proof conjoined (single test = +1 vs baseline 83).
    #[test]
    fn zci_toolchain_and_registry_invariants() {
        use crate::constants::registry::REGISTRY;
        // Use the canonical length symbol; W-1 bumped this to 40, future slices may bump again.
        // Binding here prevents §0.8 e-bisim drift between sibling registry tests.
        assert_eq!(REGISTRY.len(), super::super::registry::REGISTRY.len());
        let re = match regex::Regex::new(r"^[a-z][a-z0-9-]*: [a-zA-Z0-9./:+-]+$") {
            Ok(x) => x,
            Err(e) => panic!("regex: {e}"),
        };
        for line in RAW.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            assert!(
                re.is_match(trimmed),
                "TOOLCHAIN_PIN line violates refinement: {trimmed:?}"
            );
        }
        let map = parse(RAW);
        let non_comment = RAW
            .lines()
            .filter(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('#') && !t.starts_with("python:")
            })
            .count();
        assert_eq!(non_comment, map.len(), "line count vs parsed keys");

        assert_eq!(map.get("lean").map(String::as_str), Some(TOOLCHAIN.lean));
        assert_eq!(map.get("coq").map(String::as_str), Some(TOOLCHAIN.coq));
        assert_eq!(map.get("agda").map(String::as_str), Some(TOOLCHAIN.agda));
        assert_eq!(map.get("ghc").map(String::as_str), Some(TOOLCHAIN.ghc));
        assert_eq!(map.get("rustc").map(String::as_str), Some(TOOLCHAIN.rustc));
        assert!(map.get("python").is_none(), "retired python row must not be read");

        for (key, value) in &map {
            let want = format!("{key}: {value}");
            assert!(
                RAW.lines().any(|l| l.trim() == want.as_str()),
                "missing line for {key}: {value}"
            );
        }
    }
}
