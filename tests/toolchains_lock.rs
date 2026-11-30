//! APO.3: the dependency lock manifest is well formed and agrees with the doctor.
//!
//! The lock records one measured entry per laboratory tool (name, version, path,
//! SHA-256) and an explicit `missing` list. The inventory written by
//! `tools/lab_doctor.sh --json=research/toolchains.json` is the runtime witness.
//!
//! These tests deliberately do **not** require a `.bench` path to exist: the lock is
//! portable evidence, and a CI host need not carry the pinned trees. What they do
//! require is that nothing is silently dropped: every tool the doctor reports as
//! missing must be named in the lock's `missing` list, and every locked tool must
//! carry a canonical 64-hex digest.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::json::{parse, Json};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load(name: &str) -> Json {
    let path = root().join(name);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {name}: {e}"));
    parse(&bytes).unwrap_or_else(|e| panic!("{name} is valid JSON: {e:?}"))
}

fn arr<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    match v.get(key) {
        Some(Json::Arr(values)) => values,
        _ => panic!("missing array field `{key}`"),
    }
}

fn s<'a>(v: &'a Json, key: &str) -> &'a str {
    v.get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("missing string field `{key}`"))
}

#[test]
fn every_locked_tool_has_a_canonical_digest() {
    let lock = load("research/toolchains.lock.json");
    let tools = arr(&lock, "tools");
    assert!(!tools.is_empty(), "lock is empty");
    let mut seen = BTreeSet::new();
    for tool in tools {
        let name = s(tool, "name");
        assert!(seen.insert(name.to_string()), "duplicate lock entry {name}");
        let digest = s(tool, "sha256");
        assert_eq!(digest.len(), 64, "{name}: digest is not 64 hex chars");
        assert!(
            digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "{name}: digest must be lowercase hex"
        );
        assert!(!s(tool, "version").is_empty(), "{name}: no version");
        assert!(!s(tool, "probe").is_empty(), "{name}: no probe recorded");
    }
}

#[test]
fn the_missing_list_names_a_blocker_and_an_acquisition_route() {
    let lock = load("research/toolchains.lock.json");
    let missing = arr(&lock, "missing");
    // A fully provisioned laboratory is the goal, so an empty list is legal. What is
    // not legal is an entry with no route or no blocked obligation.
    for tool in missing {
        let name = s(tool, "name");
        assert!(
            !s(tool, "acquisition").is_empty(),
            "{name}: no acquisition route"
        );
        assert!(
            !s(tool, "blocks").is_empty(),
            "{name}: does not say what it blocks"
        );
    }
}

#[test]
fn the_doctor_inventory_agrees_with_the_lock() {
    let lock = load("research/toolchains.lock.json");
    let inventory = load("research/toolchains.json");

    let locked: BTreeSet<&str> = arr(&lock, "tools").iter().map(|t| s(t, "name")).collect();
    let declared_missing: BTreeSet<&str> =
        arr(&lock, "missing").iter().map(|t| s(t, "name")).collect();

    for tool in arr(&inventory, "tools") {
        let name = s(tool, "name");
        let state = s(tool, "state");
        if state == "missing" {
            assert!(
                declared_missing.contains(name),
                "{name} is missing according to the doctor but absent from the lock's `missing` list"
            );
        } else {
            assert!(
                locked.contains(name),
                "{name} is present according to the doctor but has no locked digest"
            );
        }
    }
}
