//! T11.22.12: the certificate checker must not depend on the inference engine.
//!
//! The checker (`src/tools/arith_derive/check.rs`) replays a certificate from
//! its own data.  It is meant to share only `exact_int` and `expr` with the
//! derivation, never the lifter (`lift`), the loop/summation layer (`sum`), the
//! defect operator (`defect`), the outer composition (`eliminate`), or the
//! emitter (`emit`).
//!
//! This test is a **lexical check plus a module-graph assertion** over the
//! `use super::` edges between the submodules.  It is *not* a true
//! dependency-boundary proof: Rust links the whole crate into one compilation
//! unit, so a hidden reachability could still exist at the type level.  It does
//! catch the regression the split was meant to prevent — the checker naming or
//! importing an inference module.

use std::collections::{BTreeMap, BTreeSet};

const CHECK: &str = include_str!("../src/tools/arith_derive/check.rs");
const MOD: &str = include_str!("../src/tools/arith_derive/mod.rs");
const EXACT_INT: &str = include_str!("../src/tools/arith_derive/exact_int.rs");
const EXPR: &str = include_str!("../src/tools/arith_derive/expr.rs");
const CERTIFICATION: &str = include_str!("../src/tools/arith_derive/certification.rs");
const LIFT: &str = include_str!("../src/tools/arith_derive/lift.rs");
const ELIMINATE: &str = include_str!("../src/tools/arith_derive/eliminate.rs");
const SUM: &str = include_str!("../src/tools/arith_derive/sum.rs");
const DEFECT: &str = include_str!("../src/tools/arith_derive/defect.rs");

/// Remove `//` and `/* */` comments so a word in prose is not a code reference.
fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).expect("the checker source is UTF-8")
}

/// Word-boundary containment (so `Summation` does not match `sum`).
fn contains_word(hay: &str, word: &str) -> bool {
    let mut rest = hay;
    while let Some(pos) = rest.find(word) {
        let before = rest[..pos].chars().next_back();
        let after = rest[pos + word.len()..].chars().next();
        let boundary_before = !before.is_some_and(|c| c == '_' || c.is_alphanumeric());
        let boundary_after = !after.is_some_and(|c| c == '_' || c.is_alphanumeric());
        if boundary_before && boundary_after {
            return true;
        }
        rest = &rest[pos + word.len()..];
    }
    false
}

/// The sibling modules a source file imports through `use super::<name>`.
fn super_imports(src: &str) -> BTreeSet<String> {
    let code = strip_comments(src);
    let mut out = BTreeSet::new();
    for line in code.lines() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("use super::") else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() {
            out.insert(name);
        }
    }
    out
}

#[test]
fn the_checker_source_never_names_an_inference_module() {
    let code = strip_comments(CHECK);
    for forbidden in ["lift", "sum", "defect", "emit", "eliminate"] {
        assert!(
            !contains_word(&code, forbidden),
            "check.rs must not reference `{forbidden}` (found in code, comments ignored)"
        );
    }
}

#[test]
fn the_checker_only_imports_expr_and_exact_int() {
    let imports = super_imports(CHECK);
    // T11.60.7 (`690974d`) gave the checker the witness types it mints when a
    // candidate is promoted.  `certification` is a data module: it imports only
    // `expr` and the hash helper, never an inference module.  The dependency set
    // this test guards is therefore the expression basis plus that certificate
    // vocabulary; the module-graph test below traverses `certification` so the
    // independence property is still checked transitively.
    let allowed: BTreeSet<String> = ["expr", "exact_int", "certification"]
        .into_iter()
        .map(String::from)
        .collect();
    assert!(
        imports.is_subset(&allowed),
        "check.rs imports {:?}; only {allowed:?} are allowed",
        imports
    );
    assert!(
        imports.contains("expr"),
        "check.rs must build on the expression module"
    );
}

#[test]
fn the_facade_declares_the_checker_and_its_basis() {
    for module in [
        "check",
        "exact_int",
        "expr",
        "lift",
        "eliminate",
        "sum",
        "defect",
    ] {
        // The declaration may carry a visibility modifier (e.g. T11.131.7c's
        // `pub(crate) mod exact_int;` so ported modules can share it); the
        // facade must still declare the module itself.
        let declared = MOD.lines().any(|line| {
            let trimmed = line.trim();
            let declaration = trimmed
                .strip_prefix("pub(crate) ")
                .or_else(|| trimmed.strip_prefix("pub "))
                .unwrap_or(trimmed);
            declaration == format!("mod {module};")
        });
        assert!(
            declared,
            "mod.rs must declare `mod {module};` (optionally with visibility)"
        );
    }
}

#[test]
fn the_module_graph_has_no_path_from_the_checker_to_the_inference_engine() {
    let sources: BTreeMap<&str, &str> = [
        ("check", CHECK),
        ("certification", CERTIFICATION),
        ("exact_int", EXACT_INT),
        ("expr", EXPR),
        ("lift", LIFT),
        ("eliminate", ELIMINATE),
        ("sum", SUM),
        ("defect", DEFECT),
    ]
    .into_iter()
    .collect();

    let forbidden: BTreeSet<&str> = ["lift", "eliminate", "sum", "defect"].into_iter().collect();
    let mut reached: BTreeSet<String> = BTreeSet::new();
    let mut frontier: Vec<String> = vec!["check".to_string()];
    while let Some(module) = frontier.pop() {
        let Some(src) = sources.get(module.as_str()) else {
            continue;
        };
        for next in super_imports(src) {
            if reached.insert(next.clone()) {
                frontier.push(next);
            }
        }
    }

    let leaked: Vec<&str> = reached
        .iter()
        .map(String::as_str)
        .filter(|name| forbidden.contains(name))
        .collect();
    assert!(
        leaked.is_empty(),
        "the checker reaches inference modules through `use super::` edges: {leaked:?}"
    );
}
