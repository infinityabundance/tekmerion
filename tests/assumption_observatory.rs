//! XI.E.3: the Assumption Observatory is a well-formed first-class registry.
//!
//! Every assumption must name a class from the declared set, a meaning, a
//! provenance, a scope, a justification and an invalidation condition. The test
//! also refuses a *physical* measurement masquerading as an axiom: a physical
//! entry must cite a measurement, not a proof.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::json::{parse, Json};

fn registry() -> Json {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("research/assumptions.json");
    let bytes = fs::read(&path).expect("read research/assumptions.json");
    parse(&bytes).expect("assumption registry is valid JSON")
}

fn classes(registry: &Json) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if let Some(Json::Arr(values)) = registry.get("classes") {
        for value in values {
            if let Some(s) = value.as_str() {
                out.insert(s.to_string());
            }
        }
    }
    out
}

fn entries(registry: &Json) -> &[Json] {
    match registry.get("entries") {
        Some(Json::Arr(v)) => v,
        _ => panic!("registry has no entries array"),
    }
}

#[test]
fn every_assumption_declares_a_known_class_and_all_fields() {
    let registry = registry();
    let declared = classes(&registry);
    assert!(!declared.is_empty(), "no class set");
    let entries = entries(&registry);
    assert!(!entries.is_empty(), "registry is empty");

    let mut ids = BTreeSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let id = entry.get("id").and_then(Json::as_str).unwrap_or_default();
        assert!(!id.is_empty(), "entry {i} has no id");
        assert!(ids.insert(id.to_string()), "duplicate id {id}");

        let class = entry
            .get("class")
            .and_then(Json::as_str)
            .unwrap_or_default();
        assert!(
            declared.contains(class),
            "entry {id} has an undeclared class {class:?}"
        );

        for key in [
            "meaning",
            "provenance",
            "scope",
            "justification",
            "invalidation",
        ] {
            let value = entry.get(key).and_then(Json::as_str).unwrap_or_default();
            assert!(
                !value.trim().is_empty(),
                "entry {id} is missing a non-empty {key}"
            );
        }
    }
}

#[test]
fn a_physical_measurement_is_not_dressed_as_an_axiom() {
    let registry = registry();
    for entry in entries(&registry) {
        if entry.get("class").and_then(Json::as_str) != Some("physical") {
            continue;
        }
        let id = entry.get("id").and_then(Json::as_str).unwrap_or("?");
        let provenance = entry
            .get("provenance")
            .and_then(Json::as_str)
            .unwrap_or_default();
        assert!(
            provenance.starts_with("measurement:") || provenance.contains("measurement"),
            "physical assumption {id} does not cite a measurement"
        );
    }
}

#[test]
fn the_registry_records_the_environment_blockers() {
    let registry = registry();
    let ids: BTreeSet<&str> = entries(&registry)
        .iter()
        .filter_map(|e| e.get("id").and_then(Json::as_str))
        .collect();
    // F4 (no model credentials) and the missing cadical are not allowed to
    // disappear from the record while they remain true.
    assert!(ids.contains("E2"), "the F4 blocker is not recorded");
    assert!(ids.contains("E3"), "the cadical dependency is not recorded");
}
