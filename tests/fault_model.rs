//! XI.F.2: the bounded fault model is a well-formed and honest registry.
//!
//! The test enforces what the document promises: every entry fills the required
//! fields, every class is declared, every cited repository path exists, and at
//! least one residual risk is explicitly unmodelled. The last check is the point:
//! a registry that silently claimed completeness would fail it.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::json::{parse, Json};

const REQUIRED: [&str; 7] = [
    "id",
    "class",
    "meaning",
    "detection",
    "containment",
    "residual_risk",
    "evidence",
];

const PATH_PREFIXES: [&str; 3] = ["src/", "research/", "tests/"];

const UNMODELLED: [&str; 5] = [
    "not modelled",
    "not modeled",
    "outside the current fault model",
    "unmodelled",
    "unmodeled",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn registry() -> Json {
    let path = root().join("research/fault-model.json");
    let bytes = fs::read(&path).expect("read research/fault-model.json");
    parse(&bytes).expect("fault model registry is valid JSON")
}

fn string(entry: &Json, key: &str) -> String {
    entry
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string()
}

fn entries(registry: &Json) -> &[Json] {
    match registry.get("entries") {
        Some(Json::Arr(v)) => v,
        _ => panic!("registry has no entries array"),
    }
}

fn declared_classes(registry: &Json) -> BTreeSet<String> {
    match registry.get("classes") {
        Some(Json::Arr(v)) => v
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_string)
            .collect(),
        _ => panic!("registry has no classes array"),
    }
}

fn is_unmodelled(risk: &str) -> bool {
    let lower = risk.to_lowercase();
    UNMODELLED.iter().any(|marker| lower.contains(marker))
}

#[test]
fn registry_has_a_version_and_a_declared_class_set() {
    let registry = registry();
    match registry.get("version").expect("registry has no version") {
        Json::Num(n) => assert!(n.is_finite() && *n >= 0.0, "version is not a finite number"),
        Json::Str(s) => assert!(!s.trim().is_empty(), "version is empty"),
        other => panic!("version has unexpected type {other:?}"),
    }

    let classes = declared_classes(&registry);
    assert!(!classes.is_empty(), "declared class set is empty");
}

#[test]
fn every_entry_declares_a_known_class_and_all_required_fields() {
    let registry = registry();
    let declared = declared_classes(&registry);
    let entries = entries(&registry);
    assert!(!entries.is_empty(), "registry is empty");

    let mut ids = BTreeSet::new();
    for (i, entry) in entries.iter().enumerate() {
        for key in REQUIRED {
            if key == "evidence" {
                match entry.get(key) {
                    Some(Json::Arr(v)) => assert!(
                        !v.is_empty()
                            && v.iter()
                                .all(|item| item.as_str().is_some_and(|s| !s.trim().is_empty())),
                        "entry {i} has no non-empty evidence"
                    ),
                    _ => panic!("entry {i} has no evidence array"),
                }
            } else {
                let value = string(entry, key);
                assert!(!value.trim().is_empty(), "entry {i} has no non-empty {key}");
            }
        }
        let id = string(entry, "id");
        assert!(ids.insert(id.clone()), "duplicate entry id {id}");
        let class = string(entry, "class");
        assert!(
            declared.contains(&class),
            "entry {id} has undeclared class {class:?}"
        );
    }
}

#[test]
fn every_declared_class_is_actually_considered() {
    let registry = registry();
    let declared = declared_classes(&registry);
    let used: BTreeSet<String> = entries(&registry)
        .iter()
        .map(|entry| string(entry, "class"))
        .collect();
    assert_eq!(
        used, declared,
        "the declared class set and the classes used by entries differ"
    );
}

#[test]
fn every_evidence_path_that_is_a_repository_path_exists() {
    let registry = registry();
    for entry in entries(&registry) {
        let id = string(entry, "id");
        let evidence = match entry.get("evidence") {
            Some(Json::Arr(v)) => v,
            _ => panic!("entry {id} has no evidence array"),
        };
        assert!(!evidence.is_empty(), "entry {id} cites no evidence");
        for item in evidence {
            let path = item.as_str().unwrap_or_default();
            assert!(!path.trim().is_empty(), "entry {id} has empty evidence");
            if PATH_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) {
                assert!(
                    root().join(path).exists(),
                    "entry {id} cites a missing repository path {path}"
                );
            }
        }
    }
}

#[test]
fn the_registry_does_not_claim_completeness() {
    let registry = registry();
    let status = string(&registry, "claim_status").to_lowercase();
    assert!(
        status.contains("not a proved theorem"),
        "claim_status must state that the claim is not a proved theorem, got {status:?}"
    );

    let mut unmodelled_ids = Vec::new();
    let mut transient_unmodelled = false;
    for entry in entries(&registry) {
        let risk = string(entry, "residual_risk");
        if is_unmodelled(&risk) {
            let id = string(entry, "id");
            if string(entry, "class") == "hardware_transient" {
                transient_unmodelled = true;
            }
            unmodelled_ids.push(id);
        }
    }
    assert!(
        !unmodelled_ids.is_empty(),
        "no entry records an unmodelled residual risk; the registry would claim completeness"
    );
    assert!(
        transient_unmodelled,
        "the hardware_transient entry must record that it is not modelled"
    );
}
