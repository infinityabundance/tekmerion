//! XCII.228 (T11.43.7) — the sealed pilot freezes its engine and separates the
//! query from the proof.
//!
//! These tests pin three new artefacts:
//!
//! 1. `research/sealed/frozen.json` — the engine binaries, `Cargo.lock` and its
//!    declared dependency closure, the kernel library scripts, the stamped HOL
//!    image entry point and library, and the compiler versions. Two runs of
//!    `tools/freeze_sealed_engine.py` must be byte-identical, and both must
//!    reproduce the committed file.
//! 2. `research/sealed/queries.json` — per-target query status. A query is never
//!    taken from the proof; an unretrieved query stays `absent`.
//! 3. `tools/sealed_guard.sh` — refuses a proof as the object and an upstream
//!    proof passed as `--lemmas` (checked through `--self-test`).
//!
//! The tests read `targets.json`/`frozen.json`/`queries.json` and run the guard.
//! They never open an upstream `.ml` proof.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use tekmerion::tools::json::{parse, Json};

const FROZEN_MANIFEST_SHA256: &str =
    "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605";
const KERNEL_SCRIPTS: [&str; 3] = [
    "tools/madd_prelude_check.ml",
    "tools/mul_forms_check.ml",
    "tools/telescope_check.ml",
];
const ABSENT_REASON: &str =
    "not retrieved locally; requires the benchmark retrieval step, not the upstream .ml";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn frozen_bytes() -> Vec<u8> {
    fs::read(repo().join("research/sealed/frozen.json")).expect("read frozen.json")
}

fn queries_bytes() -> Vec<u8> {
    fs::read(repo().join("research/sealed/queries.json")).expect("read queries.json")
}

fn frozen() -> Json {
    parse(&frozen_bytes()).expect("frozen.json parses as strict JSON")
}

fn queries() -> Json {
    parse(&queries_bytes()).expect("queries.json parses as strict JSON")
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

fn number(value: &Json, key: &str) -> f64 {
    match value.get(key) {
        Some(Json::Num(n)) => *n,
        other => panic!("field {key:?} is not a number: {other:?}"),
    }
}

fn boolean(value: &Json, key: &str) -> bool {
    match value.get(key) {
        Some(Json::Bool(flag)) => *flag,
        other => panic!("field {key:?} is not a bool: {other:?}"),
    }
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

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-xcii228-{}-{tag}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn combined(out: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

// Expected-red (2026-12-14): research/sealed/frozen.json pins the 0.5.1 release
// engine and Cargo.lock, so regenerating at the current tree necessarily differs.
// Waits on the next release/freeze refresh (tools/freeze_sealed_engine.py plus
// the artifact store) to re-mint the descriptor as a recorded decision.
#[test]
#[ignore = "expected-red until the next release/freeze refresh (2026-12-14): frozen.json pins the 0.5.1 engine and Cargo.lock"]
fn the_freeze_is_deterministic() {
    let dir = temp_dir("determinism");
    let script = repo().join("tools/freeze_sealed_engine.py");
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
            "freeze failed: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let first_bytes = fs::read(&first).expect("first freeze");
    let second_bytes = fs::read(&second).expect("second freeze");
    assert_eq!(first_bytes, second_bytes, "two runs must be byte-identical");
    assert_eq!(
        first_bytes,
        frozen_bytes(),
        "the freezer must reproduce the committed frozen.json byte for byte"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_freeze_names_the_engine_and_the_dependency_closure() {
    let document = frozen();

    // The manifest binding.
    let manifest = string(&document, "manifest_sha256");
    assert_eq!(manifest, FROZEN_MANIFEST_SHA256, "manifest digest");
    assert!(
        manifest.starts_with("4437f90f"),
        "manifest digest carries the frozen prefix, got {manifest}"
    );

    // The engine binaries: both emitted executables, hashed, in a build profile.
    let binaries = array(&document, "engine_binaries");
    assert!(binaries.len() >= 2, "at least emit and emit_x86");
    let mut names = Vec::new();
    for binary in binaries {
        let name = string(binary, "name");
        names.push(name.to_string());
        let path = string(binary, "path");
        assert!(
            path.starts_with("target/"),
            "{name}: engine lives under target/, got {path}"
        );
        assert!(boolean(binary, "present"), "{name}: engine is present");
        assert!(
            is_hex64(string(binary, "sha256")),
            "{name}: engine digest is 64-hex"
        );
        assert!(
            number(binary, "bytes") > 0.0,
            "{name}: engine has a positive length"
        );
        assert!(
            ["release", "debug"].contains(&string(binary, "profile")),
            "{name}: profile is release or debug"
        );
    }
    assert!(names.iter().any(|name| name == "emit"), "names emit");
    assert!(
        names.iter().any(|name| name == "emit_x86"),
        "names emit_x86"
    );
    let profile = string(&document, "engine_profile");
    assert!(
        profile == "release" || profile == "debug" || profile.starts_with("mixed"),
        "engine_profile is recorded, got {profile}"
    );

    // Cargo.lock and the parsed dependency closure.
    let cargo = document.get("cargo_lock").expect("cargo_lock is present");
    assert_eq!(string(cargo, "path"), "Cargo.lock", "Cargo.lock path");
    assert!(boolean(cargo, "present"), "Cargo.lock is present");
    assert!(
        is_hex64(string(cargo, "sha256")),
        "Cargo.lock digest is 64-hex"
    );

    let closure = array(&document, "dependency_closure");
    assert!(!closure.is_empty(), "dependency closure is non-empty");
    let mut saw_sha2 = false;
    for package in closure {
        let name = string(package, "name");
        assert!(!name.is_empty(), "package name is non-empty");
        assert!(
            !string(package, "version").is_empty(),
            "{name}: package version is non-empty"
        );
        if name == "sha2" {
            saw_sha2 = true;
        }
    }
    assert!(saw_sha2, "the closure names the sha2 dependency");
    assert_eq!(
        number(&document, "dependency_count") as usize,
        closure.len(),
        "dependency_count matches the closure length"
    );

    // The kernel library scripts.
    let kernel: Vec<&str> = array(&document, "kernel_library")
        .iter()
        .map(|entry| string(entry, "path"))
        .collect();
    for script in KERNEL_SCRIPTS {
        assert!(
            kernel.contains(&script),
            "kernel_library lists {script}, got {kernel:?}"
        );
    }

    // The stamped HOL entry point and library.
    let hol = document.get("hol").expect("hol is present");
    let entry = hol.get("entry_point").expect("hol.entry_point is present");
    assert_eq!(
        string(entry, "path"),
        ".bench/hol-light-stamp3/hol.sh",
        "HOL entry point"
    );
    assert!(boolean(entry, "present"), "HOL entry point is present");

    let library: Vec<&str> = array(hol, "library")
        .iter()
        .map(|item| string(item, "path"))
        .collect();
    assert!(
        library.contains(&".bench/hol-light-stamp3/hol_lib.cmxa"),
        "HOL library lists hol_lib.cmxa"
    );
    assert!(
        library.iter().any(|path| path.contains("x25_prelude_")),
        "HOL library lists a x25 prelude object"
    );
    assert!(
        library.iter().any(|path| path.contains("x25_defs.")),
        "HOL library lists x25_defs"
    );

    // The compiler versions.
    let toolchain = document.get("toolchain").expect("toolchain is present");
    assert!(
        string(toolchain, "rustc").contains("rustc"),
        "toolchain records rustc"
    );
    assert!(
        !string(toolchain, "ocaml").trim().is_empty(),
        "toolchain records the OCaml version from the stamp"
    );

    assert_eq!(
        string(&document, "egress"),
        "unverified",
        "egress is honestly marked unverified"
    );
}

#[test]
fn queries_are_never_taken_from_the_proof() {
    let document = queries();

    let rule = string(&document, "rule");
    assert!(
        rule.to_lowercase().contains("never taken from the proof"),
        "the rule states the query is never taken from the proof, got {rule:?}"
    );

    assert_eq!(
        string(&document, "manifest_sha256"),
        FROZEN_MANIFEST_SHA256,
        "queries.json binds the frozen manifest"
    );

    let targets = array(&document, "targets");
    assert_eq!(targets.len(), 12, "exactly 12 sealed targets");

    let mut extracted = 0usize;
    let mut absent = 0usize;
    for target in targets {
        let task = string(target, "task");
        let status = string(target, "status");
        match status {
            "extracted" => {
                extracted += 1;
                let source = string(target, "source");
                assert!(
                    !source.to_lowercase().ends_with(".ml"),
                    "{task}: an extracted query must not point at a .ml proof, got {source}"
                );
                assert!(
                    source.contains("query.txt"),
                    "{task}: an extracted query comes from a retrieved query.txt, got {source}"
                );

                let digest = string(target, "sha256");
                assert!(is_hex64(digest), "{task}: extracted query digest is 64-hex");

                // The committed copy must rehash to the recorded digest.
                let copy = repo().join(string(target, "query"));
                assert!(
                    copy.is_file(),
                    "{task}: the extracted query is committed at {}",
                    copy.display()
                );
                assert_eq!(
                    sha256(&copy),
                    digest,
                    "{task}: the committed query copy matches its digest"
                );
            }
            "absent" => {
                absent += 1;
                assert_eq!(
                    string(target, "reason"),
                    ABSENT_REASON,
                    "{task}: an absent query carries the exact retrieval reason"
                );
                assert!(
                    matches!(target.get("source"), Some(Json::Null)),
                    "{task}: an absent query has no source"
                );
            }
            other => panic!("{task}: unexpected status {other:?}"),
        }
    }

    let counts = document.get("counts").expect("counts is present");
    assert_eq!(
        number(counts, "targets") as usize,
        targets.len(),
        "counts.targets"
    );
    assert_eq!(
        number(counts, "extracted") as usize,
        extracted,
        "counts.extracted"
    );
    assert_eq!(number(counts, "absent") as usize, absent, "counts.absent");
}

// Expected-red (2026-12-14): the content-addressed store holds the digests from
// an earlier freeze, not the 0.5.1 descriptor's engine digests. Waits on the
// next release/freeze refresh, when the new engine artifacts are stored.
#[test]
#[ignore = "expected-red until the next release/freeze refresh (2026-12-14): artifact store lacks the current descriptor's engine digests"]
fn the_frozen_artifacts_are_preserved_by_content_id() {
    // T11.65.15: a digest pins bytes, but only the content-addressed store under
    // research/sealed/artifacts/ keeps them runnable across a rebuild. The check
    // is offline: it reads frozen.json and the store, decompresses each expected
    // artifact and compares the result with the descriptor's digest.
    let script = repo().join("tools/frozen_artifact.py");
    let output = Command::new("python3")
        .arg(&script)
        .arg("verify")
        .arg("--manifest")
        .arg("research/sealed/frozen.json")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", script.display()));
    let text = combined(&output);
    assert!(
        output.status.success(),
        "the frozen artifact store must verify; output:\n{text}"
    );
    assert!(
        text.contains("verify=ok"),
        "the store reports verify=ok; output:\n{text}"
    );
}

#[test]
fn the_guard_refuses_a_proof_as_the_object() {
    // The self-test internally checks: object ok -> allow, .ml as object ->
    // refuse, upstream proof in --lemmas -> refuse. Exit 0 means all three held.
    let script = repo().join("tools/sealed_guard.sh");
    let selftest = Command::new("sh")
        .arg(&script)
        .arg("--self-test")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("run {} --self-test: {e}", script.display()));
    assert!(
        selftest.status.success(),
        "the guard self-test must pass; output:\n{}",
        combined(&selftest)
    );
    assert!(
        combined(&selftest).contains("self-test verdict=pass"),
        "the self-test reports a pass; output:\n{}",
        combined(&selftest)
    );

    // And a proof supplied as the object is refused directly.
    let task = "arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT";
    let proof = ".bench/s2n-bignum/arm/proofs/bignum_amontredc.ml";
    let refused = Command::new("sh")
        .arg(&script)
        .arg("--task")
        .arg(task)
        .arg("--object")
        .arg(proof)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", script.display()));
    assert!(
        !refused.status.success(),
        "a .ml object must be refused; output:\n{}",
        combined(&refused)
    );
    assert!(
        combined(&refused).contains("verdict=refuse"),
        "the guard reports refusal; output:\n{}",
        combined(&refused)
    );
}
