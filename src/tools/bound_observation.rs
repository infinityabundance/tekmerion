//! Forensic rebuild of a `bound-observation/v1` record from a sealed capture
//! (T11.131.2a port of `tools/bound_observation_from_capture.py`).
//! **Not on the verdict path.**
//!
//! This is a forensic evidence-binding tool: it never runs HOL and never
//! re-runs the capture. The pure helpers (manifest parsing, digest extraction,
//! SHA-256 cross-checks, exposure → identity mapping, bounded peak-line
//! parsing) are native here.
//!
//! **Deferred (T11.131.2b) structured blocker:** the full `build` requires
//! (1) gzip compression/decompression parity with Python's `gzip.compress(raw, 9)`
//! (no gzip crate is vendored; the crate dependency set is frozen), (2)
//! `tools/evidence_dimensions.py` `adjudication_event_entry` and
//! `parse_verdict_line` plus the admission/key checks, and (3)
//! `tools/re_adjudicate.py` `load_exec_ctor` (attempt-ledger validation) and
//! artifact-entry shapes. The port performs the preflight checks and then
//! returns an explicit `BoundObservationBlocker`; it never writes a partial
//! record, never accepts, and never invokes Python.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::sha256;

pub const EXPOSURE_VALUES: &[&str] = &["development-exposed", "clean-object", "unknown"];

pub const BOUND_OBSERVATION_SCHEMA: &str = "bound-observation/v1";

pub fn identity_by_exposure(exposure: &str) -> Option<&'static str> {
    Some(match exposure {
        "clean-object" => "sealed-capture-adjudication",
        "development-exposed" => "sealed-capture-adjudication/dev-exposed",
        "unknown" => "sealed-capture-adjudication/unknown",
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    pub missing: Vec<&'static str>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildError {
    Refused(String),
    Blocked(Blocker),
}

/// Read `manifest.txt` as the last `name=value` per key.
pub fn parse_manifest(workdir: &Path) -> Result<BTreeMap<String, String>, String> {
    let path = workdir.join("manifest.txt");
    let bytes = fs::read(&path)
        .map_err(|error| format!("refusing: cannot read {}: {error}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let mut values = BTreeMap::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some((name, value)) = line.split_once('=') {
            values.insert(name.to_string(), value.trim().to_string());
        }
    }
    Ok(values)
}

/// Extract the first `sha256=<64 hex>` token (first match on the line).
pub fn digest_of(value: &str) -> String {
    let bytes = value.as_bytes();
    let needle = b"sha256=";
    let mut index = 0usize;
    while index + needle.len() + 64 <= bytes.len() {
        if &bytes[index..index + needle.len()] == needle {
            let hex = &value[index + needle.len()..index + needle.len() + 64];
            if hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                let after = bytes.get(index + needle.len() + 64).copied();
                let word_boundary = after
                    .map(|b| !b.is_ascii_alphanumeric() && b != b'_')
                    .unwrap_or(true);
                if word_boundary {
                    return hex.to_string();
                }
            }
        }
        index += 1;
    }
    String::new()
}

pub fn assert_hash(path: &Path, expected: &str, label: &str) -> Result<String, String> {
    let actual =
        sha256::hex_file(path).map_err(|error| format!("refusing: {label} unreadable: {error}"))?;
    if !expected.is_empty() && actual != expected {
        return Err(format!(
            "refusing: {label} sha256 mismatch: expected={expected} actual={actual} path={}",
            path.display()
        ));
    }
    Ok(actual)
}

/// Parse `cap.sh: group=… rc=… sampled_group_peak_rss_kb=N max_process_vmhwm_kb=M` lines.
pub fn parse_peak_lines(text: &str) -> Vec<(i64, i64)> {
    let mut peaks = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.find("cap.sh: group=") else {
            continue;
        };
        let tail = &line[rest..];
        if !tail.contains(" rc=") {
            continue;
        }
        let sampled = tail
            .split("sampled_group_peak_rss_kb=")
            .nth(1)
            .and_then(|part| part.split_whitespace().next())
            .and_then(|value| value.parse::<i64>().ok());
        let vmhwm = tail
            .split("max_process_vmhwm_kb=")
            .nth(1)
            .and_then(|part| part.split_whitespace().next())
            .and_then(|value| value.parse::<i64>().ok());
        if let (Some(sampled), Some(vmhwm)) = (sampled, vmhwm) {
            peaks.push((sampled, vmhwm));
        }
    }
    peaks
}

#[derive(Debug, Clone)]
pub struct BuildRequest {
    pub task: String,
    pub capture_workdir: String,
    pub capture_log: String,
    pub capture_log_sha256: String,
    pub observation_dir: String,
    pub adjudicator: String,
    pub object: String,
    pub statement: String,
    pub answer: String,
    pub exposure: String,
    pub record_name: String,
}

impl BuildRequest {
    fn arch(&self) -> &str {
        self.task.split('.').next().unwrap_or("")
    }
}

/// Preflight checks shared with the capture rebuild, then the explicit blocker.
///
/// Nothing is written to `observation_dir` when blocked.
pub fn build(request: &BuildRequest) -> Result<(), BuildError> {
    if !EXPOSURE_VALUES.contains(&request.exposure.as_str()) {
        return Err(BuildError::Refused(format!(
            "refusing: --exposure must be one of {}",
            EXPOSURE_VALUES.join(", ")
        )));
    }
    let workdir = Path::new(&request.capture_workdir);
    let manifest = parse_manifest(workdir).map_err(BuildError::Refused)?;
    if manifest.get("task").map(String::as_str) != Some(request.task.as_str()) {
        return Err(BuildError::Refused(format!(
            "refusing: manifest task={:?} is not {:?}",
            manifest.get("task").map(String::as_str).unwrap_or("None"),
            request.task
        )));
    }
    if manifest.get("arch").map(String::as_str) != Some(request.arch()) {
        return Err(BuildError::Refused(format!(
            "refusing: manifest arch={:?} is not {:?}",
            manifest.get("arch").map(String::as_str).unwrap_or("None"),
            request.arch()
        )));
    }
    let raw = fs::read(&request.capture_log)
        .map_err(|error| BuildError::Refused(format!("refusing: {error}")))?;
    if !request.capture_log_sha256.is_empty() {
        assert_hash(
            Path::new(&request.capture_log),
            &request.capture_log_sha256,
            "capture log",
        )
        .map_err(BuildError::Refused)?;
    }
    if std::str::from_utf8(&raw).is_err() {
        return Err(BuildError::Refused(
            "refusing: capture log is not clean UTF-8".into(),
        ));
    }
    assert_hash(
        Path::new(&request.object),
        &digest_of(manifest.get("object").map(String::as_str).unwrap_or("")),
        "object",
    )
    .map_err(BuildError::Refused)?;
    assert_hash(
        Path::new(&request.statement),
        &digest_of(manifest.get("statement").map(String::as_str).unwrap_or("")),
        "statement",
    )
    .map_err(BuildError::Refused)?;
    let answer_sha = assert_hash(
        Path::new(&request.answer),
        &digest_of(manifest.get("answer_fed").map(String::as_str).unwrap_or("")),
        "answer.fed",
    )
    .map_err(BuildError::Refused)?;
    assert_hash(
        Path::new(&request.adjudicator),
        &digest_of(
            manifest
                .get("adjudicator")
                .map(String::as_str)
                .unwrap_or(""),
        ),
        "adjudicator",
    )
    .map_err(BuildError::Refused)?;
    if answer_sha != digest_of(manifest.get("answer").map(String::as_str).unwrap_or("")) {
        return Err(BuildError::Refused(
            "refusing: answer.fed and answer= manifest digests disagree".into(),
        ));
    }
    // Everything after this point requires the deferred dependencies.
    Err(BuildError::Blocked(Blocker {
        missing: vec![
            "evidence_dimensions.adjudication_event_entry",
            "evidence_dimensions.parse_verdict_line",
            "re_adjudicate.load_exec_ctor (attempt-ledger validation)",
            "gzip.compress(raw, 9) parity (no gzip crate vendored)",
            "current_evidence identity helpers over the capture document",
        ],
        detail: format!(
            "BLOCKED deferred-bound-observation: preflight passed for task {} \
             (capture log bytes={}); rebuilding the bound-observation record requires \
             tools/evidence_dimensions.py admission/identity code and Python gzip \
             parity deferred to T11.131.2b; no observation directory was written and \
             no record was accepted",
            request.task,
            raw.len()
        ),
    }))
}

/// Minimal CLI mirroring `tools/bound_observation_from_capture.py`.
///
/// `repo_root` is the repository root (the Python tool derives it from its
/// own path). The command performs the preflight checks and then reports the
/// explicit structured blocker with exit code 2; it never writes a record.
pub fn run_cli(argv: &[String], repo_root: &Path) -> i32 {
    let mut values: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut also = false;
    let mut index = 0;
    let value_flags = [
        "--task",
        "--capture-workdir",
        "--capture-log",
        "--capture-log-sha256",
        "--observation-dir",
        "--adjudicator",
        "--object",
        "--statement",
        "--answer",
        "--exposure",
        "--exposure-record",
        "--record-name",
        "--hol-dir",
        "--library-dir",
        "--semantics-root",
        "--target-manifest",
        "--frozen",
        "--cap",
        "--timeout",
    ];
    while index < argv.len() {
        let token = &argv[index];
        if token == "--also-observation-json" {
            also = true;
        } else if value_flags.contains(&token.as_str()) {
            index += 1;
            if index >= argv.len() {
                eprintln!("bound_observation: {token} requires a value");
                return 2;
            }
            values.insert(token.clone(), argv[index].clone());
        } else {
            eprintln!("bound_observation: unrecognized argument {token}");
            return 2;
        }
        index += 1;
    }
    let required = [
        "--task",
        "--capture-workdir",
        "--capture-log",
        "--observation-dir",
        "--adjudicator",
        "--object",
        "--statement",
        "--answer",
        "--exposure",
    ];
    for flag in required {
        if !values.contains_key(flag) {
            eprintln!("bound_observation: {flag} is required");
            return 2;
        }
    }
    let _ = (repo_root, also);
    let request = BuildRequest {
        task: values["--task"].clone(),
        capture_workdir: values["--capture-workdir"].clone(),
        capture_log: values["--capture-log"].clone(),
        capture_log_sha256: values
            .get("--capture-log-sha256")
            .cloned()
            .unwrap_or_default(),
        observation_dir: values["--observation-dir"].clone(),
        adjudicator: values["--adjudicator"].clone(),
        object: values["--object"].clone(),
        statement: values["--statement"].clone(),
        answer: values["--answer"].clone(),
        exposure: values["--exposure"].clone(),
        record_name: values
            .get("--record-name")
            .cloned()
            .unwrap_or_else(|| "bound-observation.json".into()),
    };
    match build(&request) {
        Ok(()) => 0,
        Err(BuildError::Refused(message)) => {
            eprintln!("{message}");
            2
        }
        Err(BuildError::Blocked(blocker)) => {
            println!("BLOCKED {}", blocker.detail);
            println!("missing {}", blocker.missing.join(","));
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_digest_and_exposure_helpers() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-bound-obs-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("manifest.txt"),
            "task=x86.a.T\narch=x86\nobject=foo.o sha256=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nobject=final.o\n",
        )
        .unwrap();
        let manifest = parse_manifest(&dir).unwrap();
        assert_eq!(manifest.get("task").map(String::as_str), Some("x86.a.T"));
        assert_eq!(manifest.get("object").map(String::as_str), Some("final.o"));
        assert_eq!(
            digest_of(
                "foo sha256=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            ),
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
        assert_eq!(digest_of("no digest"), "");
        assert_eq!(
            identity_by_exposure("clean-object"),
            Some("sealed-capture-adjudication")
        );
        assert_eq!(
            identity_by_exposure("development-exposed"),
            Some("sealed-capture-adjudication/dev-exposed")
        );
        assert_eq!(identity_by_exposure("bogus"), None);
        let peaks = parse_peak_lines(
            "cap.sh: group=123 rc=0 sampled_group_peak_rss_kb=456 max_process_vmhwm_kb=789\n",
        );
        assert_eq!(peaks, vec![(456, 789)]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_returns_explicit_blocker_after_preflight() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-bound-build-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("manifest.txt"), "task=x86.a.T\narch=x86\n").unwrap();
        let log = dir.join("capture.log");
        fs::write(&log, "log").unwrap();
        let request = BuildRequest {
            task: "x86.a.T".into(),
            capture_workdir: dir.to_string_lossy().into_owned(),
            capture_log: log.to_string_lossy().into_owned(),
            capture_log_sha256: String::new(),
            observation_dir: dir.join("obs").to_string_lossy().into_owned(),
            adjudicator: dir.to_string_lossy().into_owned(),
            object: dir.to_string_lossy().into_owned(),
            statement: dir.to_string_lossy().into_owned(),
            answer: dir.to_string_lossy().into_owned(),
            exposure: "unknown".into(),
            record_name: "bound-observation.json".into(),
        };
        // The preflight fails on the missing files, which is a refusal, not a
        // blocker; construct one with real files to see the blocker.
        let file = dir.join("file");
        fs::write(&file, b"x").unwrap();
        let sha = sha256::hex(b"x");
        fs::write(
            dir.join("manifest.txt"),
            format!(
                "task=x86.a.T\narch=x86\nobject=file sha256={sha}\nstatement=file sha256={sha}\nanswer_fed=file sha256={sha}\nanswer=file sha256={sha}\nadjudicator=file sha256={sha}\n"
            ),
        )
        .unwrap();
        let request = BuildRequest {
            object: file.to_string_lossy().into_owned(),
            statement: file.to_string_lossy().into_owned(),
            answer: file.to_string_lossy().into_owned(),
            adjudicator: file.to_string_lossy().into_owned(),
            ..request
        };
        match build(&request) {
            Err(BuildError::Blocked(blocker)) => {
                assert!(blocker
                    .missing
                    .iter()
                    .any(|item| item.contains("adjudication_event_entry")));
                assert!(blocker.detail.contains("deferred to T11.131.2b"));
                assert!(!dir.join("obs").exists());
            }
            other => panic!("expected structured blocker, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
