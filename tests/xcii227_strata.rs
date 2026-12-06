//! XCII.227 (T11.43.3) — the pilot's difficulty strata are pre-registered.
//!
//! These tests pin the classification in `research/sealed/strata.json`:
//!
//! 1. every one of the 12 frozen targets in `targets.json` has a stratum, and
//!    the two task-id sets are equal;
//! 2. the recorded manifest hash matches the frozen manifest (`4437f90f…`);
//! 3. the classifier is deterministic: two runs are byte-identical to each
//!    other and to the committed `strata.json`;
//! 4. every expected outcome carries a non-empty rationale (so no target is
//!    expected to close without a stated reason);
//! 5. the attestation is present and says object code only, proofs not opened.
//!
//! The classifier reads object files only. These tests never open an upstream
//! `.ml` proof; they hash `targets.json` and parse `strata.json`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use tekmerion::tools::json::{parse, Json};

const FROZEN_MANIFEST_SHA256: &str =
    "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605";
const OUTCOMES: [&str; 3] = ["Close", "Residual", "Refuse"];
const STRATA: [&str; 4] = ["S1", "S2", "S3", "S4"];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn targets_bytes() -> Vec<u8> {
    fs::read(repo().join("research/sealed/targets.json")).expect("read targets.json")
}

fn strata_bytes() -> Vec<u8> {
    fs::read(repo().join("research/sealed/strata.json")).expect("read strata.json")
}

fn targets() -> Json {
    parse(&targets_bytes()).expect("targets.json parses as strict JSON")
}

fn strata() -> Json {
    parse(&strata_bytes()).expect("strata.json parses as strict JSON")
}

fn array<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value
        .get(key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("field {key:?} is not an array"))
}

fn string<'a>(value: &'a Json, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("field {key:?} is not a string"))
}

fn boolean(value: &Json, key: &str) -> bool {
    match value.get(key) {
        Some(Json::Bool(flag)) => *flag,
        other => panic!("field {key:?} is not a bool: {other:?}"),
    }
}

fn task_ids(document: &Json) -> BTreeSet<String> {
    array(document, "targets")
        .iter()
        .map(|target| string(target, "task").to_string())
        .collect()
}

fn sha256(path: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())));
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-xcii227-{}-{tag}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn every_frozen_target_has_a_stratum() {
    let frozen = task_ids(&targets());
    let record = strata();
    let classified = task_ids(&record);

    assert_eq!(frozen.len(), 12, "the manifest has exactly 12 targets");
    assert_eq!(classified.len(), 12, "strata.json has exactly 12 targets");
    assert_eq!(
        classified, frozen,
        "strata.json must cover exactly the frozen task ids"
    );

    let mut counts = [0usize; 4];
    for target in array(&record, "targets") {
        let task = string(target, "task");
        let stratum = string(target, "stratum");
        let position = STRATA
            .iter()
            .position(|name| *name == stratum)
            .unwrap_or_else(|| panic!("{task}: unknown stratum {stratum:?}"));
        counts[position] += 1;
        assert!(
            !string(target, "stratum_name").trim().is_empty(),
            "{task}: stratum_name is non-empty"
        );
        assert!(
            OUTCOMES.contains(&string(target, "expected_outcome")),
            "{task}: expected_outcome is one of {OUTCOMES:?}"
        );
    }

    let recorded = record
        .get("stratum_counts")
        .and_then(Json::as_obj)
        .expect("stratum_counts is an object");
    for (index, name) in STRATA.iter().enumerate() {
        let value = recorded
            .get(*name)
            .and_then(|value| match value {
                Json::Num(number) => Some(*number),
                _ => None,
            })
            .unwrap_or_else(|| panic!("stratum_counts[{name:?}] is a number"));
        assert_eq!(
            value as usize, counts[index],
            "stratum_counts[{name}] matches the classified targets"
        );
    }
}

#[test]
fn the_manifest_hash_matches() {
    let record = strata();
    let recorded = string(&record, "manifest_sha256");
    let actual = sha256(&repo().join("research/sealed/targets.json"));

    assert_eq!(
        recorded, FROZEN_MANIFEST_SHA256,
        "strata.json records the frozen manifest digest"
    );
    assert_eq!(
        recorded, actual,
        "the recorded digest matches the current targets.json bytes"
    );
    assert!(
        recorded.starts_with("4437f90f"),
        "the freeze prefix is 4437f90f, got {recorded}"
    );
}

#[test]
fn the_classification_is_deterministic() {
    let dir = temp_dir("determinism");
    let script = repo().join("tools/classify_sealed_targets.py");
    let first = dir.join("first.json");
    let second = dir.join("second.json");

    for out in [&first, &second] {
        let output = Command::new("python3")
            .arg(&script)
            .arg("--out")
            .arg(out)
            .current_dir(repo())
            .output()
            .unwrap_or_else(|e| panic!("run {}: {e}", script.display()));
        assert!(
            output.status.success(),
            "classifier failed: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let first_bytes = fs::read(&first).expect("first strata");
    let second_bytes = fs::read(&second).expect("second strata");
    assert_eq!(first_bytes, second_bytes, "two runs must be byte-identical");
    assert_eq!(
        first_bytes,
        strata_bytes(),
        "the classifier must reproduce the committed strata.json byte for byte"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn no_target_is_expected_to_close_unconditionally_without_a_rationale() {
    for target in array(&strata(), "targets") {
        let task = string(target, "task");
        let expected = string(target, "expected_outcome");
        let rationale = string(target, "rationale").trim();

        assert!(
            !rationale.is_empty(),
            "{task}: every expected outcome needs a rationale"
        );
        assert!(
            rationale.len() >= 20,
            "{task}: the rationale must state a reason, got {rationale:?}"
        );
        if expected == "Close" {
            assert!(
                rationale.to_lowercase().contains("straight")
                    || rationale.to_lowercase().contains("no backward")
                    || rationale.to_lowercase().contains("no loop"),
                "{task}: a Close prediction must name the structural reason, got {rationale:?}"
            );
        }
    }
}

#[test]
fn the_attestation_is_present() {
    let record = strata();
    let attestation = record
        .get("attestation")
        .unwrap_or_else(|| panic!("strata.json has an attestation object"));

    assert_eq!(
        string(attestation, "disassembler"),
        "llvm-objdump",
        "the attestation names the disassembler"
    );
    assert!(
        boolean(attestation, "object_code_only"),
        "the attestation states object-code-only classification"
    );
    assert!(
        !boolean(attestation, "upstream_proofs_opened"),
        "the attestation states no upstream proof was opened"
    );
    assert!(
        !boolean(attestation, "upstream_spec_content_read"),
        "the attestation states no upstream spec content was read"
    );

    let statement = string(attestation, "statement").to_lowercase();
    assert!(
        statement.contains("object code"),
        "the attestation statement names object code"
    );
    assert!(
        statement.contains(".ml") && statement.contains("not opened"),
        "the attestation statement says the .ml proofs were not opened, got {statement:?}"
    );
}
