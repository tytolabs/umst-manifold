// SPDX-FileCopyrightText: 2026 Santosh Prabhu Shenbagamoorthy and Santhosh Shyamsundar
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Physics sources hold no literal iteration cap (`O4-CAPS-MANIFOLD-TO-0`).
//!
//! Walks `src/physics/**/*.rs` outside `#[cfg(test)]` with the exact census matchers of
//! `tests/solver_cap_census.rs` and asserts that the literal iteration cap count is `0`, and
//! verifies that `src/physics/solvers/fracture_field.rs` delegates its sweep budget through
//! `control_flow_iterate_budget`.

use std::fs;
use std::path::{Path, PathBuf};

const FIELD_CAP_KEYS: &[&str] = &[
    "max_iterations",
    "max_cg_iterations",
    "pcg_max_iter",
    "max_iter",
];

const CONST_CAP_NAME_MARKERS: &[&str] = &[
    "MAX_ITER",
    "PCG_MAX",
    "KRYLOV_MAX_ITER",
    "JACOBI_SWEEPS",
    "CG_MAX_IT",
];

fn physics_tree_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/physics")
}

fn strip_line_comment(line: &str) -> &str {
    line.split("//").next().unwrap_or(line)
}

fn positive_literal_prefix(s: &str) -> Option<usize> {
    let s = s.trim_start();
    let digits: usize = s
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok()
        .filter(|n| *n > 0)?;
    Some(digits)
}

fn value_after_colon_or_eq(rest: &str) -> Option<usize> {
    let t = rest.trim_start();
    let t = t
        .strip_prefix(':')
        .or_else(|| t.strip_prefix('='))
        .map(str::trim_start)
        .unwrap_or(t);
    let t = t.strip_prefix("std::num::").unwrap_or(t);
    if let Some(inner) = t
        .strip_prefix("Some(")
        .or_else(|| t.strip_prefix("NonZeroUsize::new("))
    {
        return positive_literal_prefix(inner);
    }
    positive_literal_prefix(t)
}

fn field_literal_iteration_cap_line(line: &str) -> bool {
    let line = strip_line_comment(line);
    for key in FIELD_CAP_KEYS {
        let mut search = line;
        while let Some(idx) = search.find(key) {
            let before_ok = match search[..idx].chars().last() {
                None => true,
                Some(c) => !c.is_ascii_alphanumeric() && c != '_',
            };
            let after_key = &search[idx + key.len()..];
            let after_ok = match after_key.chars().next() {
                None => true,
                Some(c) => !c.is_ascii_alphanumeric() && c != '_',
            };
            if before_ok && after_ok && value_after_colon_or_eq(after_key).is_some() {
                return true;
            }
            search = &search[idx + key.len()..];
        }
    }
    false
}

fn const_literal_iteration_cap_line(line: &str) -> bool {
    let line = strip_line_comment(line).trim();
    if !line.contains("const ") || !line.contains(": usize = ") {
        return false;
    }
    let Some(eq_idx) = line.find(": usize = ") else {
        return false;
    };
    let head = line[..eq_idx].trim();
    let name = head.rsplit(' ').next().unwrap_or(head);
    if !CONST_CAP_NAME_MARKERS.iter().any(|m| name.contains(m)) {
        return false;
    }
    let tail = line[eq_idx + ": usize = ".len()..].trim_end_matches(';');
    positive_literal_prefix(tail).is_some()
}

fn non_test_prefix(body: &str) -> &str {
    match body.find("#[cfg(test)]") {
        Some(idx) => &body[..idx],
        None => body,
    }
}

fn collect_caps_in_tree(dir: &Path, hits: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read_dir entry in {}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_caps_in_tree(&path, hits)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            let body =
                fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
            for (i, line) in non_test_prefix(&body).lines().enumerate() {
                if field_literal_iteration_cap_line(line) || const_literal_iteration_cap_line(line)
                {
                    hits.push(format!("{}:{}: {}", path.display(), i + 1, line.trim()));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn physics_sources_hold_no_literal_iteration_cap() {
    let physics = physics_tree_root();
    assert!(physics.is_dir(), "src/physics missing");
    let mut hits = Vec::new();
    collect_caps_in_tree(&physics, &mut hits).expect("walk src/physics");
    assert!(
        hits.is_empty(),
        "found {} literal iteration cap line(s) in src/physics:\n{}",
        hits.len(),
        hits.join("\n")
    );
}

#[test]
fn fracture_field_delegates_jacobi_budget_to_control_flow_iterate_budget() {
    let fracture = physics_tree_root().join("solvers/fracture_field.rs");
    let body = fs::read_to_string(&fracture).expect("read fracture_field.rs");
    assert!(
        body.contains("control_flow_iterate_budget"),
        "fracture_field.rs must route sweeps through control_flow_iterate_budget"
    );
    assert!(
        !body.contains("const JACOBI_SWEEPS"),
        "fracture_field.rs must not declare literal const JACOBI_SWEEPS"
    );
}
