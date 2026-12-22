//! Native Rust port of `tools/sealed_bench.py` (T11.131.6f).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Evaluates a sealed target manifest: validates manifest/preflight digests,
//! enforces construction-path exclusion, runs the frozen engine per target and
//! writes the category-separated CSV/summary. No kernel is run here.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::reuse_guard;
use crate::tools::sealed_common::{
    py_repr_json, py_str_json, read_text, repo_root, root_abs, sha256_bytes, sha256_file,
    write_text,
};

pub const PROTOCOL: &str = "tekmerion-sealed";
pub const VERSION: i64 = 1;
pub const PREFLIGHT_PROTOCOL: &str = "tekmerion-sealed-preflight";
pub const PREFLIGHT_VERSION: i64 = 1;
pub const STATUSES: [&str; 3] = ["valid", "invalid_binary", "invalid_spec"];
pub const OBSERVED_OUTCOMES: [&str; 3] = ["emitted", "refused", "crashed"];
pub const KERNEL_VERDICTS: [&str; 4] = ["not-run", "checked", "residual", "refused"];
pub const DEFAULT_KERNEL_VERDICT: &str = "not-run";
pub const DEFAULT_OUT: &str = "research/axis-a/sealed-results.csv";
pub const DEFAULT_TIMEOUT: i64 = 900;
pub const REFUSAL_EXIT: i32 = 1;

pub const CSV_FIELDS: [&str; 15] = [
    "synthetic",
    "task",
    "arch",
    "status",
    "expected_outcome",
    "observed_outcome",
    "kernel_verdict",
    "correct",
    "exit_code",
    "duration_s",
    "object_sha256",
    "statement_sha256",
    "validation_proof_sha256",
    "answer_sha256",
    "detail",
];

pub const SEALED_GUARD_KEYS: [&str; 3] = ["manifest", "freeze_tag", "freeze_attestation"];

#[derive(Debug, Clone)]
pub struct HarnessError {
    pub code: i32,
    pub message: String,
}

impl HarnessError {
    pub fn new(code: i32, message: impl Into<String>) -> Self {
        HarnessError {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for HarnessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub fn expected_outcome(status: &str) -> &'static str {
    match status {
        "valid" => "emitted",
        "invalid_binary" | "invalid_spec" => "refused",
        _ => "",
    }
}

fn json_is_int_equal(value: Option<&Json>, expected: i64) -> bool {
    match value {
        Some(Json::Int(n)) => *n == expected,
        Some(Json::UInt(n)) => *n as i64 == expected,
        Some(Json::Num(n)) => *n == expected as f64,
        _ => false,
    }
}

fn py_repr_field(value: Option<&Json>) -> String {
    py_repr_json(value.unwrap_or(&Json::Null))
}

fn resolve_manifest_path(base_dir: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    }
}

fn resolve_stamp_path(value: &str, repo: &Path) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    let candidate = repo.join(path);
    if candidate.exists() {
        candidate
    } else {
        path.to_path_buf()
    }
}

pub fn task_parts(task: &str) -> Vec<String> {
    task.split('.')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn upstream_module(task: &str, arch: &str) -> Result<String, HarnessError> {
    let parts = task_parts(task);
    if parts.len() < 3 {
        return Err(HarnessError::new(
            2,
            format!(
                "malformed task id {}: need <arch>.<routine>.<THEOREM>",
                gov_util::py_repr(task)
            ),
        ));
    }
    if parts[0] == "synthetic" {
        if parts.len() < 4 || parts[1] != arch {
            return Err(HarnessError::new(
                2,
                format!(
                    "malformed synthetic task id {} for arch {}",
                    gov_util::py_repr(task),
                    gov_util::py_repr(arch)
                ),
            ));
        }
    } else if parts[0] != arch {
        return Err(HarnessError::new(
            2,
            format!(
                "task {} names arch {}, manifest says {}",
                gov_util::py_repr(task),
                gov_util::py_repr(&parts[0]),
                gov_util::py_repr(arch)
            ),
        ));
    }
    Ok(parts[parts.len() - 2].clone())
}

pub fn safe_slug(text: &str, limit: usize) -> String {
    let mut slug = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || c == '.' || c == '_' || c == '-' {
            slug.push(c);
        } else {
            slug.push('_');
        }
    }
    slug.chars().take(limit).collect()
}

pub fn validate_sealed_guard(guard: Option<&Json>) -> Result<(), HarnessError> {
    let Some(Json::Obj(map)) = guard else {
        return Err(HarnessError::new(2, "sealed_guard must be a JSON object"));
    };
    let mut unknown: Vec<String> = map
        .keys()
        .filter(|key| !SEALED_GUARD_KEYS.contains(&key.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        unknown.sort();
        return Err(HarnessError::new(
            2,
            format!(
                "sealed_guard has unknown keys: {}",
                gov_util::py_list_repr(&unknown)
            ),
        ));
    }
    for key in ["manifest", "freeze_attestation"] {
        match map.get(key) {
            Some(Json::Str(text)) if !text.is_empty() => {}
            _ => {
                return Err(HarnessError::new(
                    2,
                    format!("sealed_guard.{key} must be a non-empty string"),
                ))
            }
        }
    }
    if let Some(tag) = map.get("freeze_tag") {
        if !tag.is_null() {
            match tag {
                Json::Str(text) if !text.is_empty() => {}
                _ => {
                    return Err(HarnessError::new(
                        2,
                        "sealed_guard.freeze_tag must be a non-empty string",
                    ))
                }
            }
        }
    }
    Ok(())
}

pub fn verify_preflight(
    stamp_path: &Path,
    manifest_path: &Path,
    manifest: &Json,
    base_dir: &Path,
    repo_root_dir: &Path,
) -> Result<Json, HarnessError> {
    if !stamp_path.is_file() {
        return Err(HarnessError::new(
            2,
            format!(
                "preflight stamp not found: {}; refusing to run an ungated sealed evaluation",
                stamp_path.display()
            ),
        ));
    }
    let text = fs::read_to_string(stamp_path).map_err(|error| {
        HarnessError::new(2, format!("preflight stamp is not valid JSON: {error}"))
    })?;
    let stamp = json::parse_exact(text.as_bytes()).map_err(|error| {
        HarnessError::new(2, format!("preflight stamp is not valid JSON: {error}"))
    })?;
    reuse_guard::refuse_json("sealed_bench preflight", &stamp)
        .map_err(|message| HarnessError::new(2, message))?;
    if !matches!(stamp, Json::Obj(_)) {
        return Err(HarnessError::new(
            2,
            "preflight stamp must be a JSON object",
        ));
    }
    let protocol_ok = stamp.get_str("protocol") == Some(PREFLIGHT_PROTOCOL);
    let version_ok = json_is_int_equal(stamp.get("version"), PREFLIGHT_VERSION);
    if !protocol_ok || !version_ok {
        return Err(HarnessError::new(
            2,
            "preflight stamp protocol/version does not match this harness",
        ));
    }
    if stamp.get_bool("ok") != Some(true) {
        return Err(HarnessError::new(
            2,
            "preflight stamp records a failed gate; refusing to run",
        ));
    }
    let digests = match stamp.get("digests") {
        Some(Json::Obj(map)) => map,
        _ => return Err(HarnessError::new(2, "preflight stamp records no digests")),
    };
    if let Some(stamp_manifest) = stamp.get_str("manifest") {
        if !stamp_manifest.is_empty() {
            let recorded =
                gov_util::realpath_py(&resolve_stamp_path(stamp_manifest, repo_root_dir));
            let running = gov_util::realpath_py(manifest_path);
            if recorded != running {
                return Err(HarnessError::new(
                    2,
                    format!(
                        "preflight stamp is for a different manifest: {} (running {})",
                        stamp_manifest,
                        manifest_path.display()
                    ),
                ));
            }
        }
    }
    let expected_manifest = digests.get("manifest");
    let actual = sha256_file(manifest_path).map_err(|error| {
        HarnessError::new(2, format!("preflight manifest digest error: {error}"))
    })?;
    let manifest_match = match expected_manifest {
        Some(Json::Str(expected)) => actual == expected.to_lowercase(),
        _ => false,
    };
    if !manifest_match {
        return Err(HarnessError::new(
            2,
            format!(
                "preflight manifest digest is missing or stale: stamp={} actual={actual}",
                py_repr_field(expected_manifest)
            ),
        ));
    }
    if let Some(Json::Obj(guard)) = manifest.get("sealed_guard") {
        let guard_manifest = guard.get("manifest").and_then(Json::as_str).unwrap_or("");
        let guard_attestation = guard
            .get("freeze_attestation")
            .and_then(Json::as_str)
            .unwrap_or("");
        for (label, path, key) in [
            (
                "guard manifest",
                resolve_manifest_path(base_dir, guard_manifest),
                "guard_manifest",
            ),
            (
                "freeze attestation",
                resolve_manifest_path(base_dir, guard_attestation),
                "freeze_attestation",
            ),
        ] {
            let expected = match digests.get(key) {
                Some(Json::Str(text)) => text.clone(),
                _ => {
                    return Err(HarnessError::new(
                        2,
                        format!("preflight stamp does not pin the {label}"),
                    ))
                }
            };
            if !path.is_file() {
                return Err(HarnessError::new(
                    2,
                    format!("preflight {label} not found: {}", path.display()),
                ));
            }
            let actual = sha256_file(&path).map_err(|error| {
                HarnessError::new(2, format!("preflight {label} error: {error}"))
            })?;
            if actual != expected.to_lowercase() {
                return Err(HarnessError::new(
                    2,
                    format!(
                        "preflight {label} digest is stale: stamp={} actual={actual}",
                        expected.to_lowercase()
                    ),
                ));
            }
        }
    }
    let freeze_expected = match digests.get("frozen_json") {
        Some(Json::Str(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    };
    if let Some(expected) = freeze_expected {
        let stamp_freeze = match stamp.get("freeze") {
            Some(Json::Str(text)) if !text.is_empty() => text.clone(),
            _ => {
                return Err(HarnessError::new(
                    2,
                    "preflight stamp records no frozen-engine path",
                ))
            }
        };
        let freeze_path = resolve_stamp_path(&stamp_freeze, repo_root_dir);
        if !freeze_path.is_file() {
            return Err(HarnessError::new(
                2,
                format!(
                    "preflight frozen engine not found: {}",
                    freeze_path.display()
                ),
            ));
        }
        let actual = sha256_file(&freeze_path).map_err(|error| {
            HarnessError::new(2, format!("preflight frozen engine error: {error}"))
        })?;
        if actual != expected.to_lowercase() {
            return Err(HarnessError::new(
                2,
                format!(
                    "preflight frozen-engine digest is stale: stamp={} actual={actual}",
                    expected.to_lowercase()
                ),
            ));
        }
    }
    if let Some(Json::Obj(checks)) = stamp.get("checks") {
        for (name, check) in checks {
            if let Json::Obj(entries) = check {
                if entries.get("ok") == Some(&Json::Bool(false)) {
                    return Err(HarnessError::new(
                        2,
                        format!("preflight stamp records a failed check: {name}"),
                    ));
                }
            }
        }
    }
    Ok(stamp)
}

pub fn load_manifest(path: &Path) -> Result<Json, HarnessError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(HarnessError::new(
                2,
                format!("manifest not found: {}", path.display()),
            ))
        }
        Err(error) => {
            return Err(HarnessError::new(
                2,
                format!("manifest is not valid JSON: {error}"),
            ))
        }
    };
    let data = json::parse_exact(&bytes)
        .map_err(|error| HarnessError::new(2, format!("manifest is not valid JSON: {error}")))?;
    reuse_guard::refuse_json("sealed_bench manifest", &data)
        .map_err(|message| HarnessError::new(2, message))?;
    if !matches!(data, Json::Obj(_)) {
        return Err(HarnessError::new(
            2,
            "manifest is not valid JSON: not an object",
        ));
    }
    if data.get_str("protocol") != Some(PROTOCOL) {
        return Err(HarnessError::new(
            2,
            format!(
                "manifest protocol is {}, expected {}",
                py_repr_field(data.get("protocol")),
                gov_util::py_repr(PROTOCOL)
            ),
        ));
    }
    if !json_is_int_equal(data.get("version"), VERSION) {
        return Err(HarnessError::new(
            2,
            format!(
                "manifest version is {}, expected {VERSION}",
                py_repr_field(data.get("version"))
            ),
        ));
    }
    if !matches!(data.get("synthetic"), Some(Json::Bool(_))) {
        return Err(HarnessError::new(
            2,
            "manifest must declare a boolean 'synthetic'",
        ));
    }
    let tasks = match data.get("tasks") {
        Some(Json::Arr(items)) if !items.is_empty() => items,
        _ => {
            return Err(HarnessError::new(
                2,
                "manifest must contain a non-empty 'tasks' list",
            ))
        }
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, task) in tasks.iter().enumerate() {
        let where_part = format!("tasks[{index}]");
        let Json::Obj(map) = task else {
            return Err(HarnessError::new(
                2,
                format!("{where_part} is not an object"),
            ));
        };
        for field in [
            "task",
            "arch",
            "object_path",
            "object_sha256",
            "statement_path",
            "statement_sha256",
            "status",
        ] {
            match map.get(field) {
                Some(Json::Str(text)) if !text.is_empty() => {}
                _ => {
                    return Err(HarnessError::new(
                        2,
                        format!(
                            "{where_part} is missing string field {}",
                            gov_util::py_repr(field)
                        ),
                    ))
                }
            }
        }
        let status = map.get("status").and_then(Json::as_str).unwrap_or("");
        if !STATUSES.contains(&status) {
            return Err(HarnessError::new(
                2,
                format!(
                    "{where_part} status {} not in ('valid', 'invalid_binary', 'invalid_spec')",
                    gov_util::py_repr(status)
                ),
            ));
        }
        let task_id = map.get("task").and_then(Json::as_str).unwrap_or("");
        if seen.contains(task_id) {
            return Err(HarnessError::new(
                2,
                format!("duplicate task id {}", gov_util::py_repr(task_id)),
            ));
        }
        seen.insert(task_id.to_string());
        let arch = map.get("arch").and_then(Json::as_str).unwrap_or("");
        if arch != "arm" && arch != "x86" {
            return Err(HarnessError::new(
                2,
                format!("{where_part} unsupported arch {}", gov_util::py_repr(arch)),
            ));
        }
        upstream_module(task_id, arch)?;
        let proof = map.get("validation_proof_path");
        if let Some(value) = proof {
            if !value.is_null() && !matches!(value, Json::Str(_)) {
                return Err(HarnessError::new(
                    2,
                    format!("{where_part} validation_proof_path must be a string or null"),
                ));
            }
        }
        let has_proof = matches!(proof, Some(Json::Str(text)) if !text.is_empty());
        if status == "valid" && !has_proof {
            return Err(HarnessError::new(
                2,
                format!("{where_part} status 'valid' requires a validation_proof_path"),
            ));
        }
    }
    if let Some(guard) = data.get("sealed_guard") {
        validate_sealed_guard(Some(guard))?;
    }
    Ok(data)
}

#[derive(Debug, Clone)]
pub struct VerifiedTarget {
    pub object: PathBuf,
    pub statement: PathBuf,
    pub validation_proof: Option<PathBuf>,
    pub object_sha256: String,
    pub statement_sha256: String,
    pub validation_proof_sha256: String,
}

pub fn verify_target(task: &Json, base_dir: &Path) -> Result<VerifiedTarget, HarnessError> {
    let task_id = task.get_str("task").unwrap_or("");
    let object_value = task.get_str("object_path").unwrap_or("");
    let statement_value = task.get_str("statement_path").unwrap_or("");
    let object = resolve_manifest_path(base_dir, object_value);
    let statement = resolve_manifest_path(base_dir, statement_value);
    let validation_proof = match task.get("validation_proof_path") {
        Some(Json::Str(text)) if !text.is_empty() => Some(resolve_manifest_path(base_dir, text)),
        _ => None,
    };
    for (field, path, expected) in [
        (
            "object_path",
            &object,
            task.get_str("object_sha256").unwrap_or(""),
        ),
        (
            "statement_path",
            &statement,
            task.get_str("statement_sha256").unwrap_or(""),
        ),
    ] {
        if !path.is_file() {
            return Err(HarnessError::new(
                2,
                format!(
                    "digest-mismatch task={task_id} {field}: not a file: {}",
                    path.display()
                ),
            ));
        }
        let actual = sha256_file(path).map_err(|error| {
            HarnessError::new(
                2,
                format!("digest-mismatch task={task_id} {field}: {error}"),
            )
        })?;
        if actual != expected.to_lowercase() {
            return Err(HarnessError::new(
                2,
                format!(
                    "digest-mismatch task={task_id} {field} expected={} actual={actual}",
                    expected.to_lowercase()
                ),
            ));
        }
    }
    let proof_sha = match &validation_proof {
        Some(proof) => {
            if !proof.is_file() {
                return Err(HarnessError::new(
                    2,
                    format!(
                        "validation-proof-missing task={task_id}: {}",
                        proof.display()
                    ),
                ));
            }
            sha256_file(proof).map_err(|error| {
                HarnessError::new(
                    2,
                    format!("validation-proof-missing task={task_id}: {error}"),
                )
            })?
        }
        None => String::new(),
    };
    Ok(VerifiedTarget {
        object,
        statement,
        validation_proof,
        object_sha256: task.get_str("object_sha256").unwrap_or("").to_lowercase(),
        statement_sha256: task
            .get_str("statement_sha256")
            .unwrap_or("")
            .to_lowercase(),
        validation_proof_sha256: proof_sha,
    })
}

fn walk_files_sorted(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(root) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            walk_files_sorted(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn py_path_parts(path: &Path) -> Vec<String> {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect()
}

pub fn refuse_if_reachable(
    roots: &[PathBuf],
    arch: &str,
    routine: &str,
    validation_proof: Option<&Path>,
) -> Result<(), HarnessError> {
    let proof_real = validation_proof.map(gov_util::realpath_py);
    let proof_name = validation_proof
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let proof_digest = match validation_proof {
        Some(path) if path.is_file() => sha256_file(path).ok(),
        _ => None,
    };
    let proof_size = match validation_proof {
        Some(path) if path.is_file() => fs::metadata(path).ok().map(|meta| meta.len()),
        _ => None,
    };
    for root in roots {
        if !root.exists() {
            continue;
        }
        let mut files = Vec::new();
        walk_files_sorted(root, &mut files);
        for candidate in files {
            let real = gov_util::realpath_py(&candidate);
            if let Some(proof_real) = &proof_real {
                if &real == proof_real {
                    return Err(HarnessError::new(
                        3,
                        format!(
                            "construction-path: validation proof visible at {}",
                            candidate.display()
                        ),
                    ));
                }
            }
            let candidate_name = candidate
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if let Some(proof_name) = &proof_name {
                if &candidate_name == proof_name {
                    return Err(HarnessError::new(
                        3,
                        format!(
                            "construction-path: validation proof name visible at {}",
                            candidate.display()
                        ),
                    ));
                }
            }
            if candidate.extension().and_then(|ext| ext.to_str()) == Some("ml") {
                let parts = py_path_parts(&candidate);
                let under_proofs =
                    parts.len() > 1 && parts[..parts.len() - 1].iter().any(|p| p == "proofs");
                if candidate_name == format!("{routine}.ml") || under_proofs {
                    return Err(HarnessError::new(
                        3,
                        format!(
                            "construction-path: upstream proof module visible at {}",
                            candidate.display()
                        ),
                    ));
                }
            }
            if let (Some(proof_digest), Some(proof_size)) = (&proof_digest, proof_size) {
                if candidate.is_file() {
                    if let Ok(meta) = candidate.metadata() {
                        if meta.len() == proof_size {
                            if let Ok(digest) = sha256_file(&candidate) {
                                if &digest == proof_digest {
                                    return Err(HarnessError::new(
                                        3,
                                        format!(
                                            "construction-path: validation proof content visible at {}",
                                            candidate.display()
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        for candidate in [
            root.join(format!("{routine}.ml")),
            root.join("proofs").join(format!("{routine}.ml")),
            root.join(arch).join("proofs").join(format!("{routine}.ml")),
        ] {
            if candidate.exists() {
                return Err(HarnessError::new(
                    3,
                    format!(
                        "construction-path: upstream proof module visible at {}",
                        candidate.display()
                    ),
                ));
            }
        }
    }
    Ok(())
}

pub fn classify(exit_code: Option<i32>, has_out: bool, out_path: &Path) -> (String, String) {
    match exit_code {
        None => ("crashed".to_string(), "timeout".to_string()),
        Some(code) if code < 0 => ("crashed".to_string(), format!("signal {}", -code)),
        Some(0) => {
            if has_out {
                let ok = out_path
                    .metadata()
                    .map(|meta| meta.len() > 0)
                    .unwrap_or(false);
                if !ok {
                    return ("crashed".to_string(), "exit-0-without-output".to_string());
                }
            }
            ("emitted".to_string(), String::new())
        }
        Some(code) if code == REFUSAL_EXIT => ("refused".to_string(), String::new()),
        Some(code) => ("crashed".to_string(), format!("exit {code}")),
    }
}

/// POSIX shell-like split (`shlex.split`) without invoking a shell.
pub fn shlex_split(text: &str) -> Result<Vec<String>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
            if started {
                out.push(std::mem::take(&mut current));
                started = false;
            }
            i += 1;
            continue;
        }
        started = true;
        match ch {
            '\'' => {
                i += 1;
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '\'' {
                        closed = true;
                        i += 1;
                        break;
                    }
                    current.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    return Err("No closing quotation".to_string());
                }
            }
            '"' => {
                i += 1;
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '"' {
                        closed = true;
                        i += 1;
                        break;
                    }
                    if chars[i] == '\\' && i + 1 < chars.len() {
                        current.push(chars[i + 1]);
                        i += 2;
                        continue;
                    }
                    current.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    return Err("No closing quotation".to_string());
                }
            }
            '\\' => {
                if i + 1 < chars.len() {
                    current.push(chars[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            other => {
                current.push(other);
                i += 1;
            }
        }
    }
    if started {
        out.push(current);
    }
    Ok(out)
}

/// Emulate `str.format(**substitutions)` for the documented placeholders.
pub fn format_template(
    template: &str,
    substitutions: &BTreeMap<String, String>,
) -> Result<String, String> {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                out.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '}' {
                j += 1;
            }
            if j >= chars.len() {
                return Err("Single '{' encountered in format string".to_string());
            }
            let field: String = chars[i + 1..j].iter().collect();
            let key = field
                .split(':')
                .next()
                .unwrap_or("")
                .split('!')
                .next()
                .unwrap_or("");
            if let Some(value) = substitutions.get(key) {
                out.push_str(value);
            } else {
                return Err(format!("unknown placeholder '{}'", key));
            }
            i = j + 1;
        } else if ch == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                out.push('}');
                i += 2;
                continue;
            }
            return Err("Single '}' encountered in format string".to_string());
        } else {
            out.push(ch);
            i += 1;
        }
    }
    Ok(out)
}

pub fn last_line(text: &str) -> String {
    for line in text.lines().rev() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    String::new()
}

enum CaptureResult {
    Completed { code: i32, stderr: Vec<u8> },
    Timeout,
    SpawnError(String),
}

fn run_capture(
    argv: &[String],
    cwd: &Path,
    timeout_s: Option<u64>,
    env_extra: Option<&BTreeMap<String, String>>,
) -> CaptureResult {
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(env_extra) = env_extra {
        for (key, value) in env_extra {
            command.env(key, value);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: setsid is async-signal-safe and only changes the child session.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return CaptureResult::SpawnError(error.to_string()),
    };
    let pid = child.id();
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let stderr_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let deadline = timeout_s.map(|secs| Instant::now() + Duration::from_secs(secs));
    let mut status = None;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(exited)) => {
                status = Some(exited);
                break;
            }
            Ok(None) => {
                if let Some(deadline) = deadline {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return CaptureResult::SpawnError(error.to_string());
            }
        }
    }
    if timed_out {
        #[cfg(unix)]
        unsafe {
            libc::kill(-(pid as i32), libc::SIGKILL);
        }
        let _ = child.kill();
        let _ = child.wait();
        let _ = stdout_handle.join();
        let _ = stderr_handle.join();
        return CaptureResult::Timeout;
    }
    let _ = stdout_handle.join();
    let stderr = stderr_handle.join().unwrap_or_default();
    let status = status.unwrap();
    #[cfg(unix)]
    let code = {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            -signal
        } else {
            status.code().unwrap_or(1)
        }
    };
    #[cfg(not(unix))]
    let code = status.code().unwrap_or(1);
    CaptureResult::Completed { code, stderr }
}

#[allow(clippy::too_many_arguments)]
pub fn run_engine(
    template: &str,
    substitutions: &BTreeMap<String, String>,
    cwd: &Path,
    timeout: i64,
    cap: Option<&str>,
    cap_sh: &Path,
    env_extra: Option<&BTreeMap<String, String>>,
    tool_root: &Path,
) -> Result<(Option<i32>, String), HarnessError> {
    let parts = shlex_split(template).map_err(|error| {
        HarnessError::new(
            2,
            format!("--compiler template has an unknown placeholder {error}"),
        )
    })?;
    let mut argv: Vec<String> = Vec::new();
    for part in parts {
        let formatted = format_template(&part, substitutions).map_err(|error| {
            if error.starts_with("unknown placeholder ") {
                HarnessError::new(2, format!("--compiler template has an {error}"))
            } else {
                HarnessError::new(2, format!("--compiler template: {error}"))
            }
        })?;
        argv.push(formatted);
    }
    if argv.is_empty() {
        return Err(HarnessError::new(2, "--compiler template is empty"));
    }
    let first = Path::new(&argv[0]);
    if argv[0].contains('/') && !first.is_absolute() {
        let candidate = tool_root.join(&argv[0]);
        if candidate.is_file() {
            argv[0] = candidate.to_string_lossy().into_owned();
        }
    }
    let mut used_cap = false;
    if let Some(cap) = cap {
        if !cap.is_empty() {
            let mut wrapped = vec![
                cap_sh.to_string_lossy().into_owned(),
                "--timeout".to_string(),
                timeout.to_string(),
                cap.to_string(),
                "--".to_string(),
            ];
            wrapped.extend(argv);
            argv = wrapped;
            used_cap = true;
        }
    }
    let effective_timeout = if used_cap { None } else { Some(timeout as u64) };
    match run_capture(&argv, cwd, effective_timeout, env_extra) {
        CaptureResult::Timeout => Ok((None, "timeout".to_string())),
        CaptureResult::SpawnError(error) => Err(HarnessError::new(
            2,
            format!("cannot run the construction engine: {error}"),
        )),
        CaptureResult::Completed { code, stderr } => {
            let stderr_text = String::from_utf8_lossy(&stderr).into_owned();
            if code == 124 && used_cap {
                return Ok((None, "timeout (cap.sh)".to_string()));
            }
            Ok((Some(code), stderr_text))
        }
    }
}

pub struct Row {
    pub values: BTreeMap<String, String>,
}

pub fn print_summary(rows: &[Row], synthetic: bool, csv_path: &Path) {
    let label = if synthetic { "true" } else { "false" };
    println!("SEALED_SUMMARY synthetic={label} tasks={}", rows.len());
    let mut cells: BTreeMap<(String, String, String), i64> = BTreeMap::new();
    let mut observed: BTreeMap<(String, String), i64> = BTreeMap::new();
    let mut kernel_verdicts: BTreeMap<String, i64> = BTreeMap::new();
    let mut correct: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for row in rows {
        let status = row.values.get("status").cloned().unwrap_or_default();
        let expected = row
            .values
            .get("expected_outcome")
            .cloned()
            .unwrap_or_default();
        let observed_outcome = row
            .values
            .get("observed_outcome")
            .cloned()
            .unwrap_or_default();
        *cells
            .entry((status.clone(), expected, observed_outcome.clone()))
            .or_insert(0) += 1;
        *observed
            .entry((status.clone(), observed_outcome))
            .or_insert(0) += 1;
        let verdict = row
            .values
            .get("kernel_verdict")
            .cloned()
            .unwrap_or_else(|| DEFAULT_KERNEL_VERDICT.to_string());
        *kernel_verdicts.entry(verdict).or_insert(0) += 1;
        let entry = correct.entry(status.clone()).or_insert((0, 0));
        if row.values.get("correct").map(String::as_str) == Some("true") {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
    }
    for status in STATUSES {
        let expected = expected_outcome(status);
        for outcome in OBSERVED_OUTCOMES {
            let count = cells
                .get(&(
                    status.to_string(),
                    expected.to_string(),
                    outcome.to_string(),
                ))
                .copied()
                .unwrap_or(0);
            if count != 0 {
                println!(
                    "SEALED_CATEGORY synthetic={label} status={status} expected={expected} observed={outcome} count={count}"
                );
            }
        }
    }
    for status in STATUSES {
        let counts: Vec<String> = OBSERVED_OUTCOMES
            .iter()
            .map(|outcome| {
                let count = observed
                    .get(&(status.to_string(), (*outcome).to_string()))
                    .copied()
                    .unwrap_or(0);
                format!("{outcome}={count}")
            })
            .collect();
        println!(
            "SEALED_OBSERVED synthetic={label} status={status} {}",
            counts.join(" ")
        );
    }
    for verdict in KERNEL_VERDICTS {
        let count = kernel_verdicts.get(verdict).copied().unwrap_or(0);
        if count != 0 {
            println!(
                "SEALED_KERNEL_VERDICT synthetic={label} kernel_verdict={verdict} count={count}"
            );
        }
    }
    for status in STATUSES {
        let (ok, bad) = correct.get(status).copied().unwrap_or((0, 0));
        println!("SEALED_CORRECT synthetic={label} status={status} correct={ok} incorrect={bad}");
    }
    println!("SEALED_CSV {}", csv_path.display());
}

pub fn load_kernel_verdicts(path: &Path) -> Result<BTreeMap<String, String>, HarnessError> {
    let bytes = fs::read(path).map_err(|error| {
        let message = if error.kind() == std::io::ErrorKind::NotFound {
            format!("[Errno 2] No such file or directory: '{}'", path.display())
        } else {
            error.to_string()
        };
        HarnessError::new(2, format!("cannot read --kernel-verdicts file: {message}"))
    })?;
    let data = json::parse_exact(&bytes).map_err(|error| {
        HarnessError::new(2, format!("--kernel-verdicts is not valid JSON: {error}"))
    })?;
    reuse_guard::refuse_json("sealed_bench kernel_verdicts", &data)
        .map_err(|message| HarnessError::new(2, message))?;
    let Json::Obj(map) = data else {
        return Err(HarnessError::new(
            2,
            "--kernel-verdicts must be a JSON object mapping task id to verdict",
        ));
    };
    let mut verdicts = BTreeMap::new();
    for (task_id, verdict) in map {
        if task_id.is_empty() {
            return Err(HarnessError::new(
                2,
                format!(
                    "invalid task id in --kernel-verdicts: {}",
                    gov_util::py_repr(&task_id)
                ),
            ));
        }
        let verdict_str = match &verdict {
            Json::Str(text) if KERNEL_VERDICTS.contains(&text.as_str()) => text.clone(),
            _ => {
                return Err(HarnessError::new(
                    2,
                    format!(
                        "--kernel-verdicts[{}]={} is not one of {}",
                        gov_util::py_repr(&task_id),
                        py_repr_field(Some(&verdict)),
                        KERNEL_VERDICTS.join(", ")
                    ),
                ))
            }
        };
        verdicts.insert(task_id, verdict_str);
    }
    Ok(verdicts)
}

#[derive(Default)]
struct Args {
    manifest: Option<String>,
    compiler: Option<String>,
    jail: bool,
    out: String,
    workdir: Option<String>,
    load_path: Vec<String>,
    timeout: i64,
    preflight: Option<String>,
    require_preflight: bool,
    cap: Option<String>,
    kernel_verdicts: Option<String>,
}

const HELP: &str = "usage: sealed_bench.py [-h] --manifest MANIFEST [--compiler COMPILER]\n\
                     [--jail] [--out OUT] [--workdir WORKDIR]\n\
                     [--load-path LOAD_PATH] [--timeout TIMEOUT]\n\
                     [--preflight PREFLIGHT] [--require-preflight] [--cap CAP] (e.g. 16G)\n\
                     [--kernel-verdicts KERNEL_VERDICTS]\n\
\n\
Tekmerion-Sealed benchmark harness (T11.23.10).";

fn parse_int(value: &str) -> Result<i64, String> {
    value
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("invalid int value: '{value}'"))
}

fn parse_args(argv: &[String]) -> Result<Option<Args>, String> {
    let mut args = Args {
        out: DEFAULT_OUT.to_string(),
        timeout: DEFAULT_TIMEOUT,
        ..Args::default()
    };
    let mut i = 0usize;
    let mut take = |i: usize, argv: &[String], flag: &str| -> Result<String, String> {
        argv.get(i + 1)
            .cloned()
            .ok_or_else(|| format!("argument {flag}: expected one argument"))
    };
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!("{HELP}");
            return Ok(None);
        }
        if arg == "--jail" {
            args.jail = true;
            i += 1;
            continue;
        }
        if arg == "--require-preflight" {
            args.require_preflight = true;
            i += 1;
            continue;
        }
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (arg, None),
        };
        let value = |i: &mut usize, argv: &[String]| -> Result<(String, usize), String> {
            match &inline {
                Some(value) => Ok((value.clone(), 1)),
                None => {
                    let value = take(*i, argv, flag)?;
                    Ok((value, 2))
                }
            }
        };
        match flag {
            "--manifest" => {
                let (value, step) = value(&mut i, argv)?;
                args.manifest = Some(value);
                i += step;
            }
            "--compiler" => {
                let (value, step) = value(&mut i, argv)?;
                args.compiler = Some(value);
                i += step;
            }
            "--out" => {
                let (value, step) = value(&mut i, argv)?;
                args.out = value;
                i += step;
            }
            "--workdir" => {
                let (value, step) = value(&mut i, argv)?;
                args.workdir = Some(value);
                i += step;
            }
            "--load-path" => {
                let (value, step) = value(&mut i, argv)?;
                args.load_path.push(value);
                i += step;
            }
            "--timeout" => {
                let (value, step) = value(&mut i, argv)?;
                let parsed =
                    parse_int(&value).map_err(|error| format!("argument --timeout: {error}"))?;
                args.timeout = parsed;
                i += step;
            }
            "--preflight" => {
                let (value, step) = value(&mut i, argv)?;
                args.preflight = Some(value);
                i += step;
            }
            "--cap" => {
                let (value, step) = value(&mut i, argv)?;
                args.cap = Some(value);
                i += step;
            }
            "--kernel-verdicts" => {
                let (value, step) = value(&mut i, argv)?;
                args.kernel_verdicts = Some(value);
                i += step;
            }
            other => {
                return Err(format!("unrecognized arguments: {other}"));
            }
        }
    }
    if args.manifest.is_none() {
        return Err("the following arguments are required: --manifest".to_string());
    }
    Ok(Some(args))
}

fn temp_workdir() -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|delta| delta.as_nanos())
        .unwrap_or(0);
    for attempt in 0..1000u64 {
        let candidate = std::env::temp_dir().join(format!(
            "sealed-bench-{}-{nanos}-{attempt}",
            std::process::id()
        ));
        if fs::create_dir(&candidate).is_ok() {
            return candidate;
        }
    }
    std::env::temp_dir().join(format!("sealed-bench-{}-{nanos}", std::process::id()))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(Some(args)) => args,
        Ok(None) => return 0,
        Err(error) => {
            eprintln!("sealed_bench: error: {error}");
            return 2;
        }
    };
    match main_impl(args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("SEALED_REFUSED {}", error.message);
            error.code
        }
    }
}

fn main_impl(args: Args) -> Result<i32, HarnessError> {
    let manifest_value = args.manifest.clone().unwrap_or_default();
    let manifest_path = PathBuf::from(&manifest_value);
    let manifest = load_manifest(&manifest_path)?;
    let base_dir = gov_util::realpath_py(&manifest_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let synthetic = manifest.get_bool("synthetic").unwrap_or(false);
    let tasks: Vec<Json> = manifest
        .get("tasks")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let tool_root = root_abs();
    let tool_dir = tool_root.join("tools");
    let compiler_template = if args.jail {
        let jail_sh = tool_dir.join("sealed_jail.sh");
        if !jail_sh.is_file() {
            return Err(HarnessError::new(
                2,
                format!("--jail: jail wrapper not found: {}", jail_sh.display()),
            ));
        }
        format!(
            "{} {{task}} {{arch}} {{object}} {{statement}} {{out}} {{workdir}}",
            jail_sh.display()
        )
    } else if let Some(compiler) = &args.compiler {
        if !compiler.is_empty() {
            compiler.clone()
        } else {
            return Err(HarnessError::new(
                2,
                "--compiler is required unless --jail is given",
            ));
        }
    } else {
        return Err(HarnessError::new(
            2,
            "--compiler is required unless --jail is given",
        ));
    };
    let guard_env = match manifest.get("sealed_guard") {
        None | Some(Json::Null) => None,
        Some(guard) => {
            let guard_manifest_raw = guard.get_str("manifest").unwrap_or("");
            let guard_attestation_raw = guard.get_str("freeze_attestation").unwrap_or("");
            let guard_manifest = resolve_manifest_path(&base_dir, guard_manifest_raw);
            let guard_attestation = resolve_manifest_path(&base_dir, guard_attestation_raw);
            for (name, path) in [
                ("manifest", &guard_manifest),
                ("freeze_attestation", &guard_attestation),
            ] {
                if !path.is_file() {
                    return Err(HarnessError::new(
                        2,
                        format!("sealed_guard.{name} not found: {}", path.display()),
                    ));
                }
            }
            if args.jail {
                println!(
                    "SEALED_GUARD manifest={} attestation={}",
                    guard_manifest.display(),
                    guard_attestation.display()
                );
                let mut env = BTreeMap::new();
                env.insert(
                    "TEKMERION_JAIL_SEALED_MANIFEST".to_string(),
                    guard_manifest.to_string_lossy().into_owned(),
                );
                env.insert(
                    "TEKMERION_JAIL_FREEZE_ATTESTATION".to_string(),
                    guard_attestation.to_string_lossy().into_owned(),
                );
                Some(env)
            } else {
                None
            }
        }
    };
    let repo_root_dir = tool_root.clone();
    let preflight_stamp: Option<PathBuf> = if let Some(path) = &args.preflight {
        if !path.is_empty() {
            Some(PathBuf::from(path))
        } else if args.require_preflight {
            Some(
                gov_util::realpath_py(&manifest_path)
                    .parent()
                    .map(|parent| parent.join("preflight-stamp.json"))
                    .unwrap_or_else(|| PathBuf::from("preflight-stamp.json")),
            )
        } else {
            None
        }
    } else if args.require_preflight {
        Some(
            gov_util::realpath_py(&manifest_path)
                .parent()
                .map(|parent| parent.join("preflight-stamp.json"))
                .unwrap_or_else(|| PathBuf::from("preflight-stamp.json")),
        )
    } else {
        None
    };
    if let Some(stamp) = &preflight_stamp {
        verify_preflight(stamp, &manifest_path, &manifest, &base_dir, &repo_root_dir)?;
        println!("SEALED_PREFLIGHT stamp={} ok=true", stamp.display());
    } else {
        eprintln!(
            "SEALED_PREFLIGHT WARNING: no --preflight/--require-preflight stamp supplied; the blocking preflight gate did NOT run and this run is UNGATED."
        );
    }
    for task in &tasks {
        let task_id = task.get_str("task").unwrap_or("");
        let starts = task_id.starts_with("synthetic.");
        if synthetic && !starts {
            return Err(HarnessError::new(
                2,
                format!(
                    "synthetic manifest names a non-synthetic task {}",
                    gov_util::py_repr(task_id)
                ),
            ));
        }
        if !synthetic && starts {
            return Err(HarnessError::new(
                2,
                format!(
                    "non-synthetic manifest names a synthetic task {}",
                    gov_util::py_repr(task_id)
                ),
            ));
        }
    }
    let mut verified = Vec::with_capacity(tasks.len());
    for task in &tasks {
        verified.push(verify_target(task, &base_dir)?);
    }
    let mut kernel_verdicts: BTreeMap<String, String> = BTreeMap::new();
    if let Some(path) = &args.kernel_verdicts {
        if !path.is_empty() {
            kernel_verdicts = load_kernel_verdicts(Path::new(path))?;
            let manifest_tasks: BTreeSet<String> = tasks
                .iter()
                .filter_map(|task| task.get_str("task").map(str::to_string))
                .collect();
            let unknown: Vec<String> = kernel_verdicts
                .keys()
                .filter(|task| !manifest_tasks.contains(*task))
                .cloned()
                .collect();
            if !unknown.is_empty() {
                return Err(HarnessError::new(
                    2,
                    format!(
                        "--kernel-verdicts names task(s) absent from the manifest: {}",
                        unknown.join(", ")
                    ),
                ));
            }
        }
    }
    let workdir = match &args.workdir {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => temp_workdir(),
    };
    fs::create_dir_all(&workdir).map_err(|error| {
        HarnessError::new(
            2,
            format!("cannot create workdir {}: {error}", workdir.display()),
        )
    })?;
    let mut roots: Vec<PathBuf> = vec![workdir.clone()];
    for path in &args.load_path {
        roots.push(PathBuf::from(path));
    }
    let cap_sh = tool_dir.join("cap.sh");
    let mut rows: Vec<Row> = Vec::new();
    for (index, (task, record)) in tasks.iter().zip(verified.iter()).enumerate() {
        let task_id = task.get_str("task").unwrap_or("").to_string();
        let arch = task.get_str("arch").unwrap_or("").to_string();
        let status = task.get_str("status").unwrap_or("").to_string();
        let routine = upstream_module(&task_id, &arch)?;
        refuse_if_reachable(&roots, &arch, &routine, record.validation_proof.as_deref())?;
        let run_dir = workdir.join(format!("{:02}-{}", index, safe_slug(&task_id, 80)));
        fs::create_dir_all(&run_dir).map_err(|error| {
            HarnessError::new(
                2,
                format!("cannot create run dir {}: {error}", run_dir.display()),
            )
        })?;
        let out_path = run_dir.join("answer.txt");
        if out_path.exists() {
            let _ = fs::remove_file(&out_path);
        }
        let mut substitutions = BTreeMap::new();
        substitutions.insert("task".to_string(), task_id.clone());
        substitutions.insert("arch".to_string(), arch.clone());
        substitutions.insert(
            "object".to_string(),
            record.object.to_string_lossy().into_owned(),
        );
        substitutions.insert(
            "statement".to_string(),
            record.statement.to_string_lossy().into_owned(),
        );
        substitutions.insert("out".to_string(), out_path.to_string_lossy().into_owned());
        substitutions.insert(
            "workdir".to_string(),
            run_dir.to_string_lossy().into_owned(),
        );
        let started = Instant::now();
        let (exit_code, stderr_text) = run_engine(
            &compiler_template,
            &substitutions,
            &run_dir,
            args.timeout,
            args.cap.as_deref(),
            &cap_sh,
            guard_env.as_ref(),
            &tool_root,
        )?;
        let duration = started.elapsed().as_secs_f64();
        let has_out = compiler_template.contains("{out}");
        let (observed, mut note) = classify(exit_code, has_out, &out_path);
        if observed == "refused" {
            let reason = last_line(&stderr_text);
            if !reason.is_empty() {
                note = reason;
            }
        } else if observed == "crashed" && note.is_empty() {
            note = last_line(&stderr_text);
        }
        let expected = expected_outcome(&status);
        let answer_digest = if out_path.is_file() {
            sha256_file(&out_path).unwrap_or_default()
        } else {
            String::new()
        };
        let mut values = BTreeMap::new();
        values.insert(
            "synthetic".into(),
            if synthetic { "true" } else { "false" }.into(),
        );
        values.insert("task".into(), task_id.clone());
        values.insert("arch".into(), arch.clone());
        values.insert("status".into(), status.clone());
        values.insert("expected_outcome".into(), expected.to_string());
        values.insert("observed_outcome".into(), observed.clone());
        values.insert(
            "kernel_verdict".into(),
            kernel_verdicts
                .get(&task_id)
                .cloned()
                .unwrap_or_else(|| DEFAULT_KERNEL_VERDICT.to_string()),
        );
        values.insert(
            "correct".into(),
            if observed == expected {
                "true"
            } else {
                "false"
            }
            .into(),
        );
        values.insert(
            "exit_code".into(),
            exit_code.map(|code| code.to_string()).unwrap_or_default(),
        );
        values.insert("duration_s".into(), format!("{duration:.3}"));
        values.insert("object_sha256".into(), record.object_sha256.clone());
        values.insert("statement_sha256".into(), record.statement_sha256.clone());
        values.insert(
            "validation_proof_sha256".into(),
            record.validation_proof_sha256.clone(),
        );
        values.insert("answer_sha256".into(), answer_digest);
        values.insert("detail".into(), note);
        rows.push(Row { values });
    }
    let csv_path = PathBuf::from(&args.out);
    if let Some(parent) = csv_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|error| {
                HarnessError::new(
                    2,
                    format!(
                        "cannot create output directory {}: {error}",
                        parent.display()
                    ),
                )
            })?;
        }
    }
    let mut csv_rows: Vec<Vec<String>> = Vec::with_capacity(rows.len() + 1);
    csv_rows.push(
        CSV_FIELDS
            .iter()
            .map(|field| (*field).to_string())
            .collect(),
    );
    for row in &rows {
        csv_rows.push(
            CSV_FIELDS
                .iter()
                .map(|field| row.values.get(*field).cloned().unwrap_or_default())
                .collect(),
        );
    }
    let mut csv_text = String::new();
    for row in &csv_rows {
        let escaped: Vec<String> = row.iter().map(|field| csv::escape_field(field)).collect();
        csv_text.push_str(&escaped.join(","));
        csv_text.push_str("\r\n");
    }
    fs::write(&csv_path, csv_text.as_bytes()).map_err(|error| {
        HarnessError::new(
            2,
            format!("cannot write CSV {}: {error}", csv_path.display()),
        )
    })?;
    print_summary(&rows, synthetic, &csv_path);
    Ok(0)
}

pub fn demo_constants_same() -> bool {
    // Cheap internal sanity helper for tests: the Python constants are fixed.
    PROTOCOL == "tekmerion-sealed" && VERSION == 1 && DEFAULT_TIMEOUT == 900
}

#[allow(dead_code)]
fn _unused_helpers() {
    let _ = (read_text, repo_root, sha256_bytes, write_text, py_str_json);
}
