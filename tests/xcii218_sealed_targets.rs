//! XCII.218 (T11.42.3) — the sealed target list is committed and reproducible.
//!
//! These tests pin the 12-target sealed pilot selected by
//! `tools/select_sealed_targets.py`:
//!
//! 1. the manifest parses and has 12 targets (6 ARM + 6 x86, ≥6 distinct ops,
//!    no duplicate `(op, family)` pair);
//! 2. no sealed target is one of the 279 retrospective `official_accepted`
//!    answers (the 266 prior rows plus the six XCII.594 group-moduli closes,
//!    the XCII.636 cmadd close and the XCII.649 demont_p256 close);
//! 3. every selected op is outside the receipt-derived touched set (and `madd`
//!    is inside it);
//! 4. the selector is deterministic: two runs into temp paths are byte-identical
//!    to each other and to the committed manifest;
//! 5. every hashed object exists and rehashes to the recorded SHA-256, and every
//!    spec digest agrees with the committed snapshot
//!    `research/sealed/proof-spec-digests.json` (digests only; no proof read).
//!
//! Fixture-only: the tests never open or unlock the human proof tree.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

fn exposure_log_text() -> String {
    fs::read_to_string(repo().join("research/axis-a/proof-consultations.jsonl")).unwrap_or_default()
}

fn assert_locked() {
    let status = Command::new(env!("CARGO_BIN_EXE_proof_access"))
        .arg("status")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running proof_access status: {e}"));
    assert!(status.status.success(), "proof_access status failed");
    assert!(
        String::from_utf8_lossy(&status.stdout).contains("\"locked\": true"),
        "the proof tree must be locked; status: {}",
        String::from_utf8_lossy(&status.stdout)
    );
}

/// Run the selector directly (no proof-access unlock).  When the live specs are
/// locked/unavailable the selector uses the committed digest snapshot.
fn run_selector(out: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_select_sealed_targets"))
        .arg("--out")
        .arg(out)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running selector: {e}"))
}
use tekmerion::tools::json::{parse, Json};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn manifest_bytes() -> Vec<u8> {
    fs::read(repo().join("research/sealed/targets.json")).expect("read sealed targets.json")
}

fn manifest() -> Json {
    parse(&manifest_bytes()).expect("targets.json parses as strict JSON")
}

fn as_array<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value
        .get(key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("manifest field {key:?} is not an array"))
}

fn as_str<'a>(value: &'a Json, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("manifest field {key:?} is not a string"))
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit())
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

/// Minimal quote-aware CSV reader: the ledger quotes every field.
fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted => {
                if chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            }
            '"' => quoted = true,
            ',' if !quoted => fields.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    fields.push(current);
    fields
}

fn coverage() -> Vec<Vec<String>> {
    let text =
        fs::read_to_string(repo().join("research/axis-a/coverage.csv")).expect("read coverage.csv");
    text.lines().map(csv_fields).collect()
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-xcii218-{}-{tag}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn the_manifest_parses_and_has_twelve_targets() {
    let manifest = manifest();
    assert_eq!(
        as_str(&manifest, "generated_by"),
        "tools/select_sealed_targets.py",
        "the manifest names the selector that produced it"
    );

    let targets = as_array(&manifest, "targets");
    assert_eq!(targets.len(), 12, "exactly 12 sealed targets");

    let arm = targets
        .iter()
        .filter(|t| as_str(t, "arch") == "arm")
        .count();
    let x86 = targets
        .iter()
        .filter(|t| as_str(t, "arch") == "x86")
        .count();
    assert_eq!((arm, x86), (6, 6), "6 ARM + 6 x86");

    let mut ops = BTreeSet::new();
    let mut families = HashSet::new();
    for target in targets {
        let op = as_str(target, "op");
        let family = as_str(target, "family");
        let task = as_str(target, "task");
        assert!(!op.is_empty(), "{task}: op is non-empty");
        assert!(
            families.insert((op.to_string(), family.to_string())),
            "{task}: duplicate (op, family) pair ({op}, {family})"
        );
        ops.insert(op.to_string());

        assert!(
            is_hex64(as_str(target, "object_sha256")),
            "{task}: object_sha256 is a 64-hex digest"
        );
        assert!(!as_str(target, "object").is_empty(), "{task}: object path");
        match target.get("spec") {
            Some(Json::Null) => {}
            Some(Json::Str(spec)) => {
                assert!(!spec.is_empty(), "{task}: spec path");
                assert!(
                    is_hex64(as_str(target, "spec_sha256")),
                    "{task}: spec_sha256 is a 64-hex digest"
                );
            }
            _ => panic!("{task}: spec must be a string or null"),
        }
    }
    assert!(
        ops.len() >= 6,
        "at least 6 distinct ops, got {}: {ops:?}",
        ops.len()
    );

    let touched = as_array(&manifest, "touched_ops");
    assert!(
        touched.iter().any(|op| op.as_str() == Some("madd")),
        "the contaminated madd pilot is in the touched set"
    );
    let candidates = manifest
        .get("candidate_count")
        .and_then(|value| match value {
            Json::Num(n) => Some(*n),
            _ => None,
        })
        .expect("candidate_count is a number");
    assert!(candidates >= 12.0, "candidate_count {candidates} covers 12");
}

#[test]
fn no_sealed_target_is_in_the_256() {
    let rows = coverage();
    let header = &rows[0];
    let task_col = header
        .iter()
        .position(|h| h == "task")
        .expect("coverage has task");
    let status_col = header
        .iter()
        .position(|h| h == "status")
        .expect("coverage has status");

    let mut status = HashMap::new();
    let mut accepted = 0usize;
    for row in rows.iter().skip(1) {
        let task = &row[task_col];
        let state = &row[status_col];
        if state == "official_accepted" {
            accepted += 1;
        }
        status.insert(task.clone(), state.clone());
    }
    // 293 = the 279 prior rows plus the fourteen decision-0042/0043-era admitted
    // rows (including the T11.140.1 x86.bignum_cmul_p384_alt admission, the
    // T11.142.5 x86.bignum_tomont_p384 admission, the two T11.145, the T11.146,
    // the T11.149 and the T11.151.9 admissions); the
    // 256th was x86.bignum_madd, reinstated by the sealed CheckedVerdict in
    // research/receipts/xcii403-madd-closure.md.
    assert_eq!(accepted, 293, "the retrospective official set is 293 rows");

    for target in as_array(&manifest(), "targets") {
        let task = as_str(target, "task");
        let state = status
            .get(task)
            .unwrap_or_else(|| panic!("sealed target {task} is not a coverage.csv row"));
        assert_ne!(
            state, "official_accepted",
            "sealed target {task} is one of the 293 retrospective answers"
        );
    }
}

#[test]
fn the_selected_ops_are_outside_the_touched_set() {
    let manifest = manifest();
    let touched: HashSet<String> = as_array(&manifest, "touched_ops")
        .iter()
        .map(|op| {
            op.as_str()
                .expect("touched_ops entries are strings")
                .to_string()
        })
        .collect();

    assert!(
        touched.contains("madd"),
        "the receipt-derived touched set must include madd"
    );

    for target in as_array(&manifest, "targets") {
        let op = as_str(target, "op");
        assert!(
            !touched.contains(op),
            "sealed target {} uses touched op {op}",
            as_str(target, "task")
        );
    }
}

#[test]
fn the_script_is_deterministic() {
    let dir = temp_dir("determinism");
    let first = dir.join("first.json");
    let second = dir.join("second.json");
    let log_before = exposure_log_text();

    for out in [&first, &second] {
        let output = run_selector(out);
        assert!(
            output.status.success(),
            "selector failed: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(
        exposure_log_text(),
        log_before,
        "no exposure record may be added"
    );
    assert!(!exposure_log_text().contains("\"operator\":\"test-suite\""));
    assert_locked();

    let first_bytes = fs::read(&first).expect("first manifest");
    let second_bytes = fs::read(&second).expect("second manifest");
    assert_eq!(first_bytes, second_bytes, "two runs must be byte-identical");
    assert_eq!(
        first_bytes,
        manifest_bytes(),
        "the selector must reproduce the committed manifest byte for byte"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn every_hashed_object_rehashes_and_specs_match_the_committed_snapshot() {
    let manifest = manifest();
    let targets = as_array(&manifest, "targets");
    let snapshot_bytes = fs::read(repo().join("research/sealed/proof-spec-digests.json"))
        .expect("read research/sealed/proof-spec-digests.json");
    let snapshot_doc = parse(&snapshot_bytes).expect("snapshot parses as strict JSON");
    let snapshot = snapshot_doc
        .as_obj()
        .expect("snapshot is a path -> sha256 object");
    let mut specs: Vec<(String, String, String)> = Vec::new();
    for target in targets {
        let task = as_str(target, "task").to_string();
        let object = repo().join(as_str(target, "object"));
        assert!(
            object.is_file(),
            "{task}: object {} is absent",
            object.display()
        );
        assert_eq!(
            sha256(&object),
            as_str(target, "object_sha256"),
            "{task}: object digest"
        );
        match target.get("spec") {
            Some(Json::Str(spec)) => specs.push((
                task,
                spec.clone(),
                as_str(target, "spec_sha256").to_string(),
            )),
            Some(Json::Null) => {}
            _ => panic!("{task}: spec must be a string or null"),
        }
    }
    assert_eq!(
        snapshot.len(),
        specs.len(),
        "the snapshot must cover exactly the frozen target specs"
    );
    for (task, spec, expected) in specs {
        let recorded = snapshot
            .get(&spec)
            .and_then(Json::as_str)
            .unwrap_or_else(|| panic!("{task}: spec {spec} is absent from the snapshot"));
        assert!(is_hex64(recorded), "{task}: snapshot digest is 64 hex");
        assert_eq!(
            recorded, expected,
            "{task}: spec digest disagrees with manifest"
        );
    }
    assert_locked();
}
