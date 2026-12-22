//! Native port of `tools/math_state_snapshot.py` (T11.131.7d).
//!
//! Layered immutable content-addressed mathematical-state snapshots with a
//! fail-closed trust fence. Preserves the Python prototype's CLI, canonical
//! JSON encoding, refusal reasons/details, content addressing, transition
//! replay, isolation checks, firing control and benchmark report shape.
//! **Not on the verdict path; no Python runtime dependency.**

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::{CStr, CString, OsStr};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::tools::gov_util;
use crate::tools::measurement_regex;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const POLICY_REL: &str = "research/sealed/math-state-snapshot-policy.json";
pub const LAYER_SCHEMA: &str = "tekmerion.math-state-layer/v1";
pub const SNAPSHOT_PROTOCOL: &str = "tekmerion-math-state-snapshot";
pub const SNAPSHOT_VERSION: i64 = 1;
pub const SNAPSHOT_SCHEMA: &str = "tekmerion.math-state-snapshot/v1";
pub const TRANSITION_PROTOCOL: &str = "tekmerion-math-state-transition";
pub const TRANSITION_VERSION: i64 = 1;
pub const TRANSITION_SCHEMA: &str = "tekmerion.math-state-transition/v1";
pub const VERDICT_SCHEMA: &str = "tekmerion.math-state-restore-verdict/v1";
pub const WITNESS_PROTOCOL: &str = "tekmerion-kernel-replay-witness";
pub const WITNESS_VERSION: i64 = 1;
pub const BENCH_SCHEMA: &str = "tekmerion.math-state-snapshot-bench/v1";

pub const EXPECTED_LAYERS: [&str; 9] = [
    "foundational",
    "semantic",
    "structural",
    "relational",
    "algebraic",
    "dsfb",
    "mathematical-knowledge",
    "construction",
    "adjudication",
];

const PROHIBITED_TRUE_KEYS: [&str; 10] = [
    "development_session_deletion",
    "development_session_deleted",
    "target_specific",
    "target_specific_knowledge",
    "prohibited_knowledge",
    "prohibited_knowledge_included",
    "mont_help_loaded",
    "mont_help_image_loaded",
    "target_specific_proofs",
    "preloaded_image",
];

const LAYER_KEYS: [&str; 4] = ["schema", "layer", "entries", "requires"];
const REQUIRES_KEYS: [&str; 2] = ["assumptions", "dependencies"];
const MANIFEST_KEYS: [&str; 11] = [
    "protocol",
    "version",
    "schema",
    "parent",
    "layers",
    "semantic_context",
    "knowledge_policy",
    "tier_scope",
    "assumptions",
    "dependencies",
    "creation",
];
const CREATION_KEYS: [&str; 8] = [
    "source",
    "arch",
    "manifest_sha256",
    "image_freeze_digest",
    "build_inputs_digest",
    "kernel_fingerprint",
    "witness",
    "witness_digest",
];
const TIER_SCOPE_KEYS: [&str; 5] = [
    "tier",
    "trusted_run_id",
    "store_scope",
    "task_id",
    "worker_id",
];
const FINGERPRINT_FIELDS: [&str; 6] = [
    "constants",
    "axioms",
    "definitions",
    "constants_sha256",
    "axioms_sha256",
    "definitions_table_digest",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRefusal {
    pub reason: String,
    pub detail: String,
}

impl SnapshotRefusal {
    pub fn new(reason: impl Into<String>, detail: impl Into<String>) -> Self {
        SnapshotRefusal {
            reason: reason.into(),
            detail: detail.into(),
        }
    }
}

pub type SnapResult<T> = Result<T, SnapshotRefusal>;

pub fn refusal<T>(reason: impl Into<String>, detail: impl Into<String>) -> SnapResult<T> {
    Err(SnapshotRefusal::new(reason, detail))
}

fn require(condition: bool, reason: &str, detail: impl Into<String>) -> SnapResult<()> {
    if condition {
        Ok(())
    } else {
        Err(SnapshotRefusal::new(reason, detail))
    }
}

fn detail_or_repr(detail: &str, value: Option<&J>) -> String {
    if detail.is_empty() {
        value
            .map(|v| v.py_repr())
            .unwrap_or_else(|| "None".to_string())
    } else {
        detail.to_string()
    }
}

fn require_hex64(value: Option<&J>, reason: &str, detail: &str) -> SnapResult<String> {
    let valid = matches!(value, Some(J::Str(text)) if is_hex64(text));
    if valid {
        return Ok(value.unwrap().as_str().unwrap().to_string());
    }
    refusal(reason, detail_or_repr(detail, value))
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn os_error_text(error: &std::io::Error, path: &Path) -> String {
    let code = error.raw_os_error().unwrap_or(0);
    let message = match error.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        _ => error.to_string(),
    };
    format!("[Errno {code}] {message}: '{}'", path.display())
}

pub fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn canonical_json_bytes(value: &J) -> Vec<u8> {
    canonical_json(value).into_bytes()
}

fn j_sha(value: &J) -> String {
    sha256::hex(&canonical_json_bytes(value))
}

pub fn strict_json_loads(text: &str) -> SnapResult<J> {
    let options = ParseOptions {
        reject_duplicates: true,
        reject_floats: false,
        reject_constants: true,
    };
    match py_json::parse(text, options) {
        Ok(value) => Ok(value),
        Err(JsonError::DuplicateKey(key)) => refusal("duplicate-json-key", key),
        Err(JsonError::InvalidConstant(token)) => refusal("non-finite-json", token),
        Err(JsonError::Malformed(message)) => refusal("malformed-json", message),
        Err(JsonError::UnsupportedFloat(message)) => refusal("malformed-json", message),
    }
}

pub fn load_json_file(path: &Path, reason: &str) -> SnapResult<J> {
    require(path.is_file(), reason, path.display().to_string())?;
    let raw = fs::read(path).map_err(|error| {
        SnapshotRefusal::new(
            "json-unreadable",
            format!("{}: {}", path.display(), os_error_text(&error, path)),
        )
    })?;
    let text = std::str::from_utf8(&raw)
        .map_err(|error| SnapshotRefusal::new("json-unreadable", error.to_string()))?;
    strict_json_loads(text)
}

// ---------------------------------------------------------------------------
// JSON helpers (Python dict/list semantics on top of py_json::J)
// ---------------------------------------------------------------------------

fn j_obj(pairs: Vec<(&str, J)>) -> J {
    J::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn j_str(text: impl Into<String>) -> J {
    J::Str(text.into())
}

fn j_opt_str(value: Option<&str>) -> J {
    value.map(|s| J::Str(s.to_string())).unwrap_or(J::Null)
}

fn as_obj(value: &J) -> Option<&[(String, J)]> {
    value.as_obj()
}

fn as_arr(value: &J) -> Option<&[J]> {
    value.as_arr()
}

fn get_key<'a>(value: &'a J, key: &str) -> Option<&'a J> {
    value.get(key)
}

fn is_none_like(value: Option<&J>) -> bool {
    matches!(value, None | Some(J::Null))
}

fn get_str<'a>(value: &'a J, key: &str) -> Option<&'a str> {
    value.get(key).and_then(J::as_str)
}

fn exact_keys(value: &J, keys: &[&str]) -> bool {
    match value {
        J::Obj(members) => {
            members.len() == keys.len()
                && keys.iter().all(|key| members.iter().any(|(k, _)| k == key))
        }
        _ => false,
    }
}

fn keys_set(value: &J) -> Option<BTreeSet<String>> {
    value
        .as_obj()
        .map(|members| members.iter().map(|(k, _)| k.clone()).collect())
}

fn sorted_keys(value: &J) -> Vec<String> {
    match value.as_obj() {
        Some(members) => {
            let set: BTreeSet<String> = members.iter().map(|(k, _)| k.clone()).collect();
            set.into_iter().collect()
        }
        None => Vec::new(),
    }
}

fn sorted_keys_repr(value: &J) -> String {
    gov_util::py_list_repr(&sorted_keys(value))
}

fn truthy(value: &J) -> bool {
    match value {
        J::Null => false,
        J::Bool(b) => *b,
        J::Int(n) => *n != 0,
        J::UInt(n) => *n != 0,
        J::BigInt(text) => text != "0",
        J::Float(f) => *f != 0.0,
        J::Str(s) => !s.is_empty(),
        J::Arr(items) => !items.is_empty(),
        J::Obj(items) => !items.is_empty(),
        J::IntKeyObj(items) => !items.is_empty(),
    }
}

fn numeric_eq(a: &J, b: &J) -> Option<bool> {
    if let (Some(x), Some(y)) = (a.as_bigint(), b.as_bigint()) {
        return Some(x == y);
    }
    if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
        return Some(x == y);
    }
    None
}

/// Python `==` for parsed JSON values: dict equality ignores key order.
pub fn py_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(x, y)| py_eq(x, y))
        }
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(key, value)| {
                    y.iter()
                        .find(|(other_key, _)| other_key == key)
                        .map(|(_, other_value)| py_eq(value, other_value))
                        .unwrap_or(false)
                })
        }
        _ => numeric_eq(a, b).unwrap_or(false),
    }
}

fn is_python_int(value: &J) -> bool {
    matches!(value, J::Int(_) | J::UInt(_) | J::BigInt(_))
}

fn int_nonneg(value: &J) -> bool {
    match value {
        J::Int(v) => *v >= 0,
        J::UInt(_) => true,
        J::BigInt(text) => !text.starts_with('-'),
        _ => false,
    }
}

fn int_ge_i64(value: &J, minimum: i64) -> bool {
    if !is_python_int(value) {
        return false;
    }
    match value {
        J::Int(v) => *v >= minimum,
        J::UInt(v) => (*v as i64) >= minimum && *v <= i64::MAX as u64,
        J::BigInt(_) => value.as_i64().map(|v| v >= minimum).unwrap_or(true),
        _ => false,
    }
}

fn int_as_i64(value: &J) -> Option<i64> {
    if !is_python_int(value) {
        return None;
    }
    value.as_i64()
}

fn string_list(value: Option<&J>) -> Vec<String> {
    match value {
        Some(J::Arr(items)) => items.iter().map(J::py_str).collect(),
        _ => Vec::new(),
    }
}

fn j_string_array(items: &[String]) -> J {
    J::Arr(items.iter().cloned().map(J::Str).collect())
}

fn j_int_array(items: &[i64]) -> J {
    J::Arr(items.iter().map(|v| J::Int(*v)).collect())
}

fn iter_strings(value: &J, path: &str, out: &mut Vec<(String, String)>) {
    match value {
        J::Str(text) => out.push((path.to_string(), text.clone())),
        J::Obj(members) => {
            for (key, item) in members {
                out.push((format!("{path}.<key>"), key.clone()));
                iter_strings(item, &format!("{path}.{key}"), out);
            }
        }
        J::IntKeyObj(members) => {
            for (key, item) in members {
                iter_strings(item, &format!("{path}.{key}"), out);
            }
        }
        J::Arr(items) => {
            for (index, item) in items.iter().enumerate() {
                iter_strings(item, &format!("{path}[{index}]"), out);
            }
        }
        _ => {}
    }
}

fn check_forbidden_flags(value: &J, context: &str) -> SnapResult<()> {
    match value {
        J::Obj(members) => {
            for (key, item) in members {
                if PROHIBITED_TRUE_KEYS.contains(&key.as_str()) && truthy(item) {
                    return refusal("prohibited-creation-flag", format!("{key} in {context}"));
                }
                check_forbidden_flags(item, &format!("{context}.{key}"))?;
            }
            Ok(())
        }
        J::IntKeyObj(members) => {
            for (key, item) in members {
                check_forbidden_flags(item, &format!("{context}.{key}"))?;
            }
            Ok(())
        }
        J::Arr(items) => {
            for (index, item) in items.iter().enumerate() {
                check_forbidden_flags(item, &format!("{context}[{index}]"))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// Prohibited-name scanner
// ---------------------------------------------------------------------------

pub struct Prohibited {
    pub theorem_names: Vec<String>,
    pub module_names: Vec<String>,
    pub file_names: Vec<String>,
    pub tokens: Vec<String>,
    pub provenance_terms: Vec<String>,
}

fn find_theorem_name<'a>(text: &str, names: &'a [String]) -> Option<&'a str> {
    if names.is_empty() {
        return None;
    }
    for (index, ch) in text.char_indices() {
        let preceded_word = if index == 0 {
            false
        } else {
            text[..index]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false)
        };
        if preceded_word {
            continue;
        }
        let _ = ch;
        for name in names {
            if text[index..].starts_with(name.as_str()) {
                let after = index + name.len();
                let after_ok = text[after..]
                    .chars()
                    .next()
                    .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(true);
                if after_ok {
                    return Some(name.as_str());
                }
            }
        }
    }
    None
}

impl Prohibited {
    pub fn new(accel_policy: &J, extra_tokens: &[String]) -> SnapResult<Self> {
        let content = accel_policy.get("cache_content");
        require(
            matches!(content, Some(J::Obj(_))),
            "acceleration-policy-schema",
            "cache_content",
        )?;
        let content = content.unwrap();
        let theorem_names = string_list(content.get("prohibited_theorem_names"));
        let module_names = string_list(content.get("prohibited_module_names"));
        let file_names = string_list(content.get("prohibited_file_names"));
        let mut token_set: BTreeSet<String> = BTreeSet::new();
        for token in string_list(content.get("prohibited_environment_value_tokens")) {
            token_set.insert(token);
        }
        for token in extra_tokens {
            token_set.insert(token.clone());
        }
        for token in [
            "TEKMERION_PRELOADED_IMAGE_MARKER_V1",
            "Marshal.from_string",
            "mont_help.image",
            "mont_help.ml",
            "new_axiom",
            "CHEAT_TAC",
        ] {
            token_set.insert(token.to_string());
        }
        let tokens: Vec<String> = token_set
            .into_iter()
            .filter(|token| !token.is_empty())
            .collect();
        let provenance_terms = string_list(content.get("prohibited_provenance_terms"));
        Ok(Prohibited {
            theorem_names,
            module_names,
            file_names,
            tokens,
            provenance_terms,
        })
    }

    pub fn check_text(&self, text: &str, context: &str, provenance: bool) -> SnapResult<()> {
        if let Some(matched) = find_theorem_name(text, &self.theorem_names) {
            return refusal("prohibited-theorem-name", format!("{matched} in {context}"));
        }
        let lowered = text.to_lowercase();
        for name in &self.module_names {
            if !name.is_empty() && lowered.contains(&name.to_lowercase()) {
                return refusal("prohibited-module-name", format!("{name} in {context}"));
            }
        }
        for name in &self.file_names {
            if !name.is_empty() && lowered.contains(&name.to_lowercase()) {
                return refusal("prohibited-file-name", format!("{name} in {context}"));
            }
        }
        for token in &self.tokens {
            if !token.is_empty() && lowered.contains(&token.to_lowercase()) {
                return refusal("prohibited-token", format!("{token} in {context}"));
            }
        }
        if provenance {
            for term in &self.provenance_terms {
                if !term.is_empty() && lowered.contains(&term.to_lowercase()) {
                    return refusal("prohibited-provenance", format!("{term} in {context}"));
                }
            }
        }
        Ok(())
    }

    pub fn check_object(&self, object: &J, context: &str, provenance: bool) -> SnapResult<()> {
        let mut strings = Vec::new();
        iter_strings(object, "$", &mut strings);
        for (path, text) in strings {
            self.check_text(&text, &format!("{context}:{path}"), provenance)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Fingerprints and state digests
// ---------------------------------------------------------------------------

pub fn validate_fingerprint(fingerprint: &J) -> SnapResult<J> {
    require(
        matches!(fingerprint, J::Obj(_)),
        "kernel-fingerprint-schema",
        "",
    )?;
    let keys = keys_set(fingerprint).unwrap_or_default();
    let expected: BTreeSet<String> = FINGERPRINT_FIELDS.iter().map(|s| s.to_string()).collect();
    require(
        keys == expected,
        "kernel-fingerprint-fields",
        sorted_keys_repr(fingerprint),
    )?;
    for field in ["constants", "axioms", "definitions"] {
        let value = fingerprint.get(field).unwrap_or(&J::Null);
        require(int_nonneg(value), "kernel-fingerprint-count", field)?;
    }
    for field in [
        "constants_sha256",
        "axioms_sha256",
        "definitions_table_digest",
    ] {
        require_hex64(fingerprint.get(field), "kernel-fingerprint-digest", field)?;
    }
    Ok(fingerprint.clone())
}

pub fn fingerprint_digest(fingerprint: &J) -> SnapResult<String> {
    Ok(j_sha(&validate_fingerprint(fingerprint)?))
}

pub fn layers_state_digest(layers: &J) -> SnapResult<String> {
    let mut digests: Vec<(String, J)> = Vec::new();
    let keys = sorted_keys(layers);
    for name in keys {
        let content = layers.get(&name).cloned().unwrap_or(J::Null);
        digests.push((name, J::Str(j_sha(&content))));
    }
    Ok(j_sha(&J::Obj(digests)))
}

pub fn initial_state_digest(layers: &J, assumptions: &J, dependencies: &J) -> SnapResult<String> {
    let norm_assumptions = normalize_assumptions(assumptions)?;
    let norm_dependencies = normalize_dependencies(dependencies)?;
    let mut layer_digests: Vec<(String, J)> = Vec::new();
    for name in sorted_keys(layers) {
        let content = layers.get(&name).cloned().unwrap_or(J::Null);
        layer_digests.push((name, J::Str(j_sha(&content))));
    }
    let body = j_obj(vec![
        ("layers", J::Obj(layer_digests)),
        ("assumptions", norm_assumptions),
        ("dependencies", norm_dependencies),
    ]);
    Ok(j_sha(&body))
}

// ---------------------------------------------------------------------------
// Immutable objects and canonical decoding
// ---------------------------------------------------------------------------

pub fn write_immutable(path: &Path, data: &[u8]) -> SnapResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                SnapshotRefusal::new("io-error", format!("{}: {e}", parent.display()))
            })?;
        }
    }
    let mut options = OpenOptions::new();
    options
        .write(true)
        .create_new(true)
        .mode(0o444)
        .custom_flags(libc::O_NOFOLLOW);
    match options.open(path) {
        Ok(mut file) => {
            file.write_all(data).map_err(|e| {
                SnapshotRefusal::new("io-error", format!("{}: {e}", path.display()))
            })?;
            file.set_permissions(fs::Permissions::from_mode(0o444))
                .map_err(|e| {
                    SnapshotRefusal::new("io-error", format!("{}: {e}", path.display()))
                })?;
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing = fs::read(path).map_err(|e| {
                SnapshotRefusal::new("io-error", format!("{}: {e}", path.display()))
            })?;
            if existing != data {
                return refusal("immutable-object-mismatch", path.display().to_string());
            }
            Ok(())
        }
        Err(error) => Err(SnapshotRefusal::new(
            "io-error",
            format!("{}: {error}", path.display()),
        )),
    }
}

pub fn read_immutable(path: &Path, expected_digest: &str, kind: &str) -> SnapResult<Vec<u8>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return refusal(format!("{kind}-missing"), path.display().to_string());
        }
        Err(error) => {
            return Err(SnapshotRefusal::new(
                "io-error",
                format!("{}: {error}", path.display()),
            ))
        }
    };
    require(
        metadata.file_type().is_file(),
        &format!("{kind}-not-regular"),
        path.display().to_string(),
    )?;
    let mode = metadata.mode() & 0o777;
    require(
        mode & 0o222 == 0,
        &format!("{kind}-writable"),
        format!("{} mode=0o{:o}", path.display(), mode),
    )?;
    let raw = fs::read(path)
        .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", path.display())))?;
    let got = sha256::hex(&raw);
    if got != expected_digest {
        return refusal(
            format!("{kind}-hash-mismatch"),
            format!("{}: got={got}", path.display()),
        );
    }
    Ok(raw)
}

pub fn decode_canonical(raw: &[u8], kind: &str) -> SnapResult<J> {
    let text = std::str::from_utf8(raw)
        .map_err(|error| SnapshotRefusal::new(format!("{kind}-unreadable"), error.to_string()))?;
    let object = strict_json_loads(text)?;
    require(
        canonical_json_bytes(&object) == raw,
        &format!("{kind}-noncanonical"),
        "stored bytes are not canonical JSON",
    )?;
    Ok(object)
}

// ---------------------------------------------------------------------------
// Declarations
// ---------------------------------------------------------------------------

fn normalize_named_list(items: &J, key: &str, reason: &str) -> SnapResult<J> {
    let list = match items {
        J::Arr(items) => items,
        _ => return refusal(reason, "not a list"),
    };
    let mut out: Vec<(String, J)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for item in list {
        if !matches!(item, J::Obj(_)) {
            return refusal(reason, "item not object");
        }
        if !exact_keys(item, &[key, "digest"]) {
            return refusal(reason, format!("item keys {}", sorted_keys_repr(item)));
        }
        let name = match item.get(key) {
            Some(J::Str(name)) if !name.is_empty() => name.clone(),
            _ => return refusal(reason, "empty name"),
        };
        if seen.contains(&name) {
            return refusal(reason, format!("duplicate {name}"));
        }
        seen.insert(name.clone());
        let digest = require_hex64(item.get("digest"), reason, &format!("digest for {name}"))?;
        out.push((
            name.clone(),
            j_obj(vec![(key, j_str(name)), ("digest", j_str(digest))]),
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(J::Arr(out.into_iter().map(|(_, value)| value).collect()))
}

pub fn normalize_assumptions(items: &J) -> SnapResult<J> {
    normalize_named_list(items, "name", "assumption-declaration")
}

pub fn normalize_dependencies(items: &J) -> SnapResult<J> {
    normalize_named_list(items, "id", "dependency-declaration")
}

pub fn assumption_entry(name: &str, value: &J) -> J {
    j_obj(vec![
        ("name", j_str(name)),
        ("digest", J::Str(j_sha(value))),
    ])
}

pub fn dependency_entry(dep_id: &str, value: &J) -> J {
    j_obj(vec![
        ("id", j_str(dep_id)),
        ("digest", J::Str(j_sha(value))),
    ])
}

// ---------------------------------------------------------------------------
// Isolation helpers
// ---------------------------------------------------------------------------

pub fn detect_open_fds() -> Vec<i64> {
    let mut fds = Vec::new();
    let Ok(entries) = fs::read_dir("/proc/self/fd") else {
        return fds;
    };
    let pid = unsafe { libc::getpid() };
    let own = format!("/proc/{pid}/fd");
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else {
            continue;
        };
        let Ok(number) = name.parse::<i64>() else {
            continue;
        };
        let Ok(target) = fs::read_link(format!("/proc/self/fd/{number}")) else {
            continue;
        };
        if target == Path::new(&own) {
            continue;
        }
        fds.push(number);
    }
    fds.sort();
    fds
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut absolute = false;
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => parts.push(prefix.as_os_str().to_os_string()),
            Component::RootDir => absolute = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(last) = parts.last() {
                    if last != ".." {
                        parts.pop();
                    } else if !absolute {
                        parts.push(std::ffi::OsString::from(".."));
                    }
                } else if !absolute {
                    parts.push(std::ffi::OsString::from(".."));
                }
            }
            Component::Normal(part) => parts.push(part.to_os_string()),
        }
    }
    let mut out = PathBuf::new();
    if absolute {
        out.push("/");
    }
    for part in parts {
        out.push(part);
    }
    out
}

fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(resolved) = path.canonicalize() {
        return resolved;
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    lexical_normalize(&absolute)
}

fn path_within(path: &Path, root: &Path) -> bool {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(root);
    resolved.starts_with(&root_resolved)
}

fn scratch_state() -> &'static (Mutex<HashSet<String>>, Mutex<HashMap<String, String>>) {
    static STATE: OnceLock<(Mutex<HashSet<String>>, Mutex<HashMap<String, String>>)> =
        OnceLock::new();
    STATE.get_or_init(|| (Mutex::new(HashSet::new()), Mutex::new(HashMap::new())))
}

fn default_worker_label(worker_id: Option<&str>) -> String {
    match worker_id {
        Some(value) if !value.is_empty() => value.to_string(),
        _ => "default".to_string(),
    }
}

pub fn validate_scratch_dir(
    path: &Path,
    worker_id: Option<&str>,
    frozen_paths: &[PathBuf],
) -> SnapResult<()> {
    let is_symlink = fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false);
    if is_symlink {
        return refusal("scratch-symlink", path.display().to_string());
    }
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return refusal("scratch-missing", path.display().to_string());
        }
        Err(error) => {
            return Err(SnapshotRefusal::new(
                "io-error",
                format!("{}: {error}", path.display()),
            ))
        }
    };
    require(
        metadata.file_type().is_dir(),
        "scratch-not-directory",
        path.display().to_string(),
    )?;
    require(
        metadata.uid() == unsafe { libc::getuid() },
        "scratch-wrong-owner",
        path.display().to_string(),
    )?;
    let mode = metadata.mode() & 0o777;
    require(
        mode == 0o700,
        "scratch-not-0700",
        format!("{} 0o{:o}", path.display(), mode),
    )?;
    let fresh = match fs::read_dir(path) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => false,
    };
    require(fresh, "scratch-not-fresh", path.display().to_string())?;
    for root in frozen_paths {
        if path_within(path, root) {
            return refusal(
                "scratch-inside-frozen-image",
                format!("{} under {}", path.display(), root.display()),
            );
        }
    }
    let resolved = resolve_path(path).display().to_string();
    let (active, owners) = scratch_state();
    let active_guard = active.lock().unwrap();
    if !active_guard.contains(&resolved) {
        let owners_guard = owners.lock().unwrap();
        if let Some(prior) = owners_guard.get(&resolved) {
            if prior != &default_worker_label(worker_id) {
                return refusal(
                    "shared-temp-dir",
                    format!("{} owned by {prior}", path.display()),
                );
            }
        }
    }
    if active_guard.contains(&resolved) {
        return refusal("shared-temp-dir", path.display().to_string());
    }
    Ok(())
}

pub fn create_fresh_scratch(
    parent: &Path,
    worker_id: Option<&str>,
    frozen_paths: &[PathBuf],
) -> SnapResult<PathBuf> {
    for root in frozen_paths {
        if path_within(parent, root) {
            return refusal(
                "temp-inside-frozen-image",
                format!("{} under {}", parent.display(), root.display()),
            );
        }
    }
    fs::create_dir_all(parent)
        .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", parent.display())))?;
    let label = default_worker_label(worker_id)
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect::<String>();
    let template = format!("{}/mathsnap-{label}-XXXXXX", parent.display());
    let c_template =
        CString::new(template).map_err(|e| SnapshotRefusal::new("io-error", e.to_string()))?;
    let raw = c_template.into_bytes_with_nul();
    let mut buffer = raw;
    let ptr = unsafe { libc::mkdtemp(buffer.as_mut_ptr() as *mut libc::c_char) };
    if ptr.is_null() {
        return Err(SnapshotRefusal::new(
            "io-error",
            format!("mkdtemp failed: {}", std::io::Error::last_os_error()),
        ));
    }
    let created = unsafe { CStr::from_ptr(ptr) };
    let path = PathBuf::from(OsStr::from_bytes(created.to_bytes()));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
        .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", path.display())))?;
    validate_scratch_dir(&path, worker_id, frozen_paths)?;
    let resolved = resolve_path(&path).display().to_string();
    let (active, owners) = scratch_state();
    active.lock().unwrap().insert(resolved.clone());
    owners
        .lock()
        .unwrap()
        .insert(resolved, default_worker_label(worker_id));
    Ok(path)
}

pub fn purge_scratch(path: &Path, _worker_id: Option<&str>) {
    let resolved = if path.exists() {
        resolve_path(path).display().to_string()
    } else {
        path.display().to_string()
    };
    let _ = fs::remove_dir_all(path);
    let (active, _) = scratch_state();
    active.lock().unwrap().remove(&resolved);
}

pub fn check_environment(
    env: &[(String, String)],
    prohibited_vars: &[String],
    tokens: &[String],
) -> SnapResult<()> {
    for name in prohibited_vars {
        if let Some(value) = env
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
        {
            if !value.is_empty() {
                return refusal("prohibited-env", name);
            }
        }
    }
    for (name, value) in env {
        let text = value.to_lowercase();
        for token in tokens {
            if !token.is_empty() && text.contains(&token.to_lowercase()) {
                return refusal("prohibited-env-value-token", format!("{name}:{token}"));
            }
        }
    }
    Ok(())
}

pub fn check_open_fd_set(fds: &[i64], allowed: &[i64]) -> SnapResult<()> {
    for fd in fds {
        if !allowed.contains(fd) {
            return refusal("inherited-fd", format!("fd={fd}"));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Snapshot store
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct LoadedSnapshot {
    manifest: J,
    layers: J,
    sidecar: J,
}

pub struct SnapshotStore {
    pub root: PathBuf,
    pub repo_root: PathBuf,
    pub policy_path: PathBuf,
    pub policy: J,
    pub accel_policy: J,
    pub prohibited: Prohibited,
    pub layers: Vec<String>,
    pins_cache: RefCell<HashMap<String, J>>,
    /// Test-only hook mirroring the Python prototype's `_store_fingerprint`
    /// instance monkeypatch. Never set by the CLI or by production callers.
    fingerprint_hook: RefCell<Option<Box<dyn Fn() -> String>>>,
}

pub fn default_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

impl SnapshotStore {
    pub fn new(
        root: &Path,
        policy_path: Option<&Path>,
        repo_root: Option<&Path>,
    ) -> SnapResult<Self> {
        let repo_root = repo_root
            .map(Path::to_path_buf)
            .unwrap_or_else(default_repo_root);
        let policy_path = policy_path
            .map(Path::to_path_buf)
            .unwrap_or_else(|| repo_root.join(POLICY_REL));
        let policy = load_json_file(&policy_path, "policy-missing")?;
        let mut store = SnapshotStore {
            root: root.to_path_buf(),
            repo_root,
            policy_path,
            policy,
            accel_policy: J::Null,
            prohibited: Prohibited {
                theorem_names: Vec::new(),
                module_names: Vec::new(),
                file_names: Vec::new(),
                tokens: Vec::new(),
                provenance_terms: Vec::new(),
            },
            layers: Vec::new(),
            pins_cache: RefCell::new(HashMap::new()),
            fingerprint_hook: RefCell::new(None),
        };
        store.validate_policy()?;
        let sources = store
            .policy
            .get("prohibited_sources")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        let accel_rel = sources
            .get("acceleration_policy")
            .and_then(J::as_str)
            .map(|s| s.to_string());
        require(
            matches!(accel_rel.as_deref(), Some(rel) if !rel.is_empty()),
            "policy-prohibited-source",
            "",
        )?;
        let accel_rel = accel_rel.unwrap();
        let accel_policy = load_json_file(
            &store.repo_root.join(accel_rel),
            "acceleration-policy-missing",
        )?;
        store.accel_policy = accel_policy;
        let extra_tokens: Vec<String> = store
            .policy
            .get("isolation")
            .and_then(|iso| iso.get("extra_prohibited_value_tokens"))
            .and_then(as_arr)
            .map(|items| items.iter().map(J::py_str).collect())
            .unwrap_or_default();
        store.prohibited = Prohibited::new(&store.accel_policy, &extra_tokens)?;
        store.verify_theorem_table(&sources)?;
        let layers = store
            .policy
            .get("layers")
            .and_then(as_arr)
            .map(|items| items.iter().map(J::py_str).collect::<Vec<String>>())
            .unwrap_or_default();
        store.layers = layers;
        Ok(store)
    }

    fn validate_policy(&self) -> SnapResult<()> {
        let policy = &self.policy;
        require(matches!(policy, J::Obj(_)), "policy-schema", "")?;
        require(
            policy.get("protocol").and_then(J::as_str)
                == Some("tekmerion-math-state-snapshot-policy"),
            "policy-protocol",
            "",
        )?;
        require(
            policy
                .get("version")
                .map(|v| py_eq(v, &J::Int(1)))
                .unwrap_or(false),
            "policy-version",
            "",
        )?;
        require(
            policy.get("schema").and_then(J::as_str)
                == Some("tekmerion.math-state-snapshot-policy/v1"),
            "policy-schema-id",
            "",
        )?;
        let layers_ok = match policy.get("layers").and_then(as_arr) {
            Some(items) => {
                items.len() == EXPECTED_LAYERS.len()
                    && items
                        .iter()
                        .zip(EXPECTED_LAYERS.iter())
                        .all(|(item, expected)| item.as_str() == Some(*expected))
            }
            None => false,
        };
        require(layers_ok, "policy-layers", "")?;
        let tiers = policy.get("tier_policy");
        require(matches!(tiers, Some(J::Obj(_))), "policy-tier-policy", "")?;
        let tiers = tiers.unwrap();
        for tier in ["development", "production", "admitted", "reserve", "sealed"] {
            require(
                matches!(tiers.get(tier), Some(J::Obj(_))),
                "policy-tier-missing",
                tier,
            )?;
        }
        let firing_ok = match policy.get("firing_control") {
            Some(J::Obj(_)) => policy
                .get("firing_control")
                .and_then(|fc| fc.get("period_restores"))
                .map(|v| is_python_int(v) && int_ge_i64(v, 1))
                .unwrap_or(false),
            _ => false,
        };
        require(firing_ok, "policy-firing-control", "")?;
        let blob_ok = policy
            .get("max_evidence_blob_bytes")
            .map(|v| py_eq(v, &J::Int(8 * 1024 * 1024)))
            .unwrap_or(false);
        require(blob_ok, "policy-blob-limit", "")?;
        Ok(())
    }

    fn verify_theorem_table(&self, sources: &J) -> SnapResult<()> {
        let rel = sources
            .get("prohibited_theorem_name_source")
            .and_then(J::as_str)
            .map(|s| s.to_string());
        require(
            matches!(rel.as_deref(), Some(text) if !text.is_empty()),
            "policy-theorem-source-missing",
            "",
        )?;
        let path = self.repo_root.join(rel.unwrap());
        require(
            path.is_file(),
            "prohibited-theorem-source-missing",
            path.display().to_string(),
        )?;
        let text = fs::read_to_string(&path)
            .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", path.display())))?;
        let mut names: Vec<String> = Vec::new();
        for line in gov_util::splitlines_py(&text) {
            if let Some(rest) = line.strip_prefix("thm=") {
                let name = rest.split(' ').next().unwrap_or("");
                names.push(name.to_string());
            }
        }
        let mut source_sorted = names.clone();
        source_sorted.sort();
        let mut policy_sorted = self.prohibited.theorem_names.clone();
        policy_sorted.sort();
        let unique: BTreeSet<&String> = names.iter().collect();
        require(
            source_sorted == policy_sorted && names.len() == unique.len(),
            "prohibited-theorem-table-mismatch",
            format!(
                "source={} policy={}",
                names.len(),
                self.prohibited.theorem_names.len()
            ),
        )?;
        Ok(())
    }

    // -- image pins ---------------------------------------------------------

    pub fn image_pins(&self, arch: &str) -> SnapResult<J> {
        require(
            arch == "arm" || arch == "x86",
            "unsupported-arch",
            arch.to_string(),
        )?;
        if let Some(cached) = self.pins_cache.borrow().get(arch) {
            return Ok(cached.clone());
        }
        let sources = self
            .policy
            .get("prohibited_sources")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        let meta_rel = sources
            .get("sealed_clean_meta")
            .map(J::py_str)
            .unwrap_or_default()
            .replace("{arch}", arch);
        let manifest_rel = sources
            .get("sealed_clean_manifest")
            .map(J::py_str)
            .unwrap_or_default()
            .replace("{arch}", arch);
        let meta_path = self.repo_root.join(meta_rel);
        let manifest_path = self.repo_root.join(manifest_rel);
        require(
            meta_path.is_file(),
            "sealed-clean-meta-missing",
            meta_path.display().to_string(),
        )?;
        require(
            manifest_path.is_file(),
            "sealed-clean-manifest-missing",
            manifest_path.display().to_string(),
        )?;
        let meta_text = fs::read_to_string(&meta_path).map_err(|e| {
            SnapshotRefusal::new("io-error", format!("{}: {e}", meta_path.display()))
        })?;
        let manifest_re =
            measurement_regex::Regex::new(r#"expected_manifest_sha256\s*=\s*"([0-9a-f]{64})""#)
                .map_err(|e| SnapshotRefusal::new("image-pin-parse", e))?;
        let freeze_re = measurement_regex::Regex::new(r#"freeze_digest\s*=\s*"([0-9a-f]{64})""#)
            .map_err(|e| SnapshotRefusal::new("image-pin-parse", e))?;
        let manifest_match = manifest_re.find(&meta_text);
        let freeze_match = freeze_re.find(&meta_text);
        require(
            manifest_match.is_some(),
            "image-pin-parse",
            "expected_manifest_sha256",
        )?;
        require(freeze_match.is_some(), "image-pin-parse", "freeze_digest")?;
        let expected_manifest_sha = manifest_match
            .unwrap()
            .group(&meta_text, 1)
            .unwrap_or("")
            .to_string();
        let expected_freeze = freeze_match
            .unwrap()
            .group(&meta_text, 1)
            .unwrap_or("")
            .to_string();
        let raw = fs::read(&manifest_path).map_err(|e| {
            SnapshotRefusal::new("io-error", format!("{}: {e}", manifest_path.display()))
        })?;
        let actual_manifest_sha = sha256::hex(&raw);
        require(
            actual_manifest_sha == expected_manifest_sha,
            "image-manifest-pin-mismatch",
            format!("actual={actual_manifest_sha} pinned={expected_manifest_sha}"),
        )?;
        let manifest_text = std::str::from_utf8(&raw)
            .map_err(|e| SnapshotRefusal::new("malformed-json", e.to_string()))?;
        let manifest = strict_json_loads(manifest_text)?;
        require(matches!(manifest, J::Obj(_)), "manifest-schema", "")?;
        let mut body = manifest.clone();
        if let J::Obj(members) = &mut body {
            members.retain(|(key, _)| key != "freeze_digest");
        }
        let computed_freeze = j_sha(&body);
        let manifest_freeze = manifest.get("freeze_digest");
        require(
            computed_freeze == expected_freeze
                && py_eq(
                    manifest_freeze.unwrap_or(&J::Null),
                    &j_str(expected_freeze.clone()),
                ),
            "image-freeze-pin-mismatch",
            format!("computed={computed_freeze} pinned={expected_freeze}"),
        )?;
        let empty_arr = J::Arr(Vec::new());
        let empty_obj = j_obj(vec![]);
        let external_inputs = manifest.get("external_inputs").unwrap_or(&empty_arr);
        let dependency_closure = manifest.get("dependency_closure").unwrap_or(&empty_obj);
        let construction = manifest
            .get("construction")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        let pinned_build_inputs = j_obj(vec![
            ("arch", j_str(arch)),
            (
                "allowlist_sha256",
                manifest.get("allowlist_sha256").cloned().unwrap_or(J::Null),
            ),
            (
                "toolchain",
                manifest.get("toolchain").cloned().unwrap_or(J::Null),
            ),
            ("external_inputs_sha256", J::Str(j_sha(external_inputs))),
            (
                "dependency_closure_sha256",
                J::Str(j_sha(dependency_closure)),
            ),
            ("construction", construction),
        ]);
        let build_inputs_digest = j_sha(&pinned_build_inputs);
        let meta_rel_out = meta_path
            .strip_prefix(&self.repo_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| meta_path.display().to_string());
        let manifest_rel_out = manifest_path
            .strip_prefix(&self.repo_root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| manifest_path.display().to_string());
        let pins = j_obj(vec![
            ("arch", j_str(arch)),
            ("manifest_sha256", j_str(expected_manifest_sha)),
            ("image_freeze_digest", j_str(expected_freeze)),
            (
                "allowlist_sha256",
                manifest.get("allowlist_sha256").cloned().unwrap_or(J::Null),
            ),
            ("build_inputs", pinned_build_inputs),
            ("build_inputs_digest", J::Str(build_inputs_digest)),
            ("meta_path", J::Str(meta_rel_out)),
            ("manifest_path", J::Str(manifest_rel_out)),
        ]);
        self.pins_cache
            .borrow_mut()
            .insert(arch.to_string(), pins.clone());
        Ok(pins)
    }

    // -- validation helpers -------------------------------------------------

    fn validate_layer_content(&self, layer: &str, content: &J) -> SnapResult<()> {
        require(matches!(content, J::Obj(_)), "layer-schema", layer)?;
        require(
            exact_keys(content, &LAYER_KEYS),
            "layer-keys",
            format!("{layer}: {}", sorted_keys_repr(content)),
        )?;
        require(
            content.get("schema").and_then(J::as_str) == Some(LAYER_SCHEMA),
            "layer-schema-id",
            layer,
        )?;
        require(
            content.get("layer").and_then(J::as_str) == Some(layer),
            "layer-name-mismatch",
            format!(
                "{layer} != {}",
                content
                    .get("layer")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string())
            ),
        )?;
        require(
            matches!(content.get("entries"), Some(J::Obj(_))),
            "layer-entries-schema",
            layer,
        )?;
        let requires = content.get("requires");
        require(
            matches!(requires, Some(J::Obj(_))),
            "layer-requires-schema",
            layer,
        )?;
        let requires = requires.unwrap();
        require(
            exact_keys(requires, &REQUIRES_KEYS),
            "layer-requires-keys",
            layer,
        )?;
        for key in ["assumptions", "dependencies"] {
            let values = requires.get(key);
            let valid = match values {
                Some(J::Arr(items)) => items
                    .iter()
                    .all(|item| matches!(item, J::Str(text) if !text.is_empty())),
                _ => false,
            };
            require(valid, "layer-requires-values", format!("{layer}.{key}"))?;
            if let Some(J::Arr(items)) = values {
                let unique: BTreeSet<&str> = items.iter().filter_map(J::as_str).collect();
                require(
                    items.len() == unique.len(),
                    "layer-requires-duplicate",
                    format!("{layer}.{key}"),
                )?;
            }
        }
        self.prohibited
            .check_object(content, &format!("layer:{layer}"), false)?;
        check_forbidden_flags(content, &format!("layer:{layer}"))?;
        Ok(())
    }

    pub fn normalize_layer_content(
        &self,
        layer: &str,
        content: &J,
        from_entries: bool,
    ) -> SnapResult<J> {
        let mut body = if from_entries {
            require(matches!(content, J::Obj(_)), "layer-input-schema", layer)?;
            if exact_keys(content, &LAYER_KEYS) {
                content.clone()
            } else {
                let keys = keys_set(content).unwrap_or_default();
                let allowed: BTreeSet<String> = ["entries", "requires"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                if keys.is_subset(&allowed) && keys.contains("entries") {
                    let requires = content.get("requires").cloned().unwrap_or_else(|| {
                        j_obj(vec![
                            ("assumptions", J::Arr(Vec::new())),
                            ("dependencies", J::Arr(Vec::new())),
                        ])
                    });
                    j_obj(vec![
                        ("schema", j_str(LAYER_SCHEMA)),
                        ("layer", j_str(layer)),
                        (
                            "entries",
                            content.get("entries").cloned().unwrap_or(J::Null),
                        ),
                        ("requires", requires),
                    ])
                } else {
                    j_obj(vec![
                        ("schema", j_str(LAYER_SCHEMA)),
                        ("layer", j_str(layer)),
                        ("entries", content.clone()),
                        (
                            "requires",
                            j_obj(vec![
                                ("assumptions", J::Arr(Vec::new())),
                                ("dependencies", J::Arr(Vec::new())),
                            ]),
                        ),
                    ])
                }
            }
        } else {
            content.clone()
        };
        require(matches!(body, J::Obj(_)), "layer-schema", layer)?;
        let requires_is_dict = matches!(body.get("requires"), Some(J::Obj(_)));
        if requires_is_dict {
            for key in ["assumptions", "dependencies"] {
                let empty = J::Arr(Vec::new());
                let values = body
                    .get("requires")
                    .and_then(|r| r.get(key))
                    .unwrap_or(&empty);
                let valid = match values {
                    J::Arr(items) => items
                        .iter()
                        .all(|item| matches!(item, J::Str(text) if !text.is_empty())),
                    _ => false,
                };
                require(valid, "layer-requires-values", format!("{layer}.{key}"))?;
                if let J::Arr(items) = values {
                    let unique: BTreeSet<String> = items
                        .iter()
                        .filter_map(J::as_str)
                        .map(|s| s.to_string())
                        .collect();
                    let sorted: Vec<J> = unique.into_iter().map(J::Str).collect();
                    if let Some(requires) = body.get_mut("requires") {
                        requires.insert(key, J::Arr(sorted));
                    }
                }
            }
        }
        self.validate_layer_content(layer, &body)?;
        Ok(body)
    }

    fn validate_semantic_context(&self, value: &J) -> SnapResult<J> {
        require(
            exact_keys(value, &["id", "digest"]),
            "semantic-context-schema",
            "",
        )?;
        require(
            matches!(value.get("id"), Some(J::Str(id)) if !id.is_empty()),
            "semantic-context-id",
            "",
        )?;
        require_hex64(value.get("digest"), "semantic-context-digest", "")?;
        self.prohibited
            .check_object(value, "semantic-context", false)?;
        Ok(value.clone())
    }

    fn validate_knowledge_policy(&self, value: &J) -> SnapResult<J> {
        require(
            exact_keys(value, &["mode", "policy_digest"]),
            "knowledge-policy-schema",
            "",
        )?;
        let mode = value.get("mode").and_then(J::as_str);
        require(
            matches!(mode, Some("development" | "production" | "sealed")),
            "knowledge-policy-mode",
            "",
        )?;
        require_hex64(value.get("policy_digest"), "knowledge-policy-digest", "")?;
        self.prohibited
            .check_object(value, "knowledge-policy", true)?;
        Ok(value.clone())
    }

    fn validate_tier_scope(&self, value: &J, knowledge_policy: &J) -> SnapResult<J> {
        require(exact_keys(value, &TIER_SCOPE_KEYS), "tier-scope-schema", "")?;
        let tier = value.get("tier").and_then(J::as_str);
        let tier_policy = self
            .policy
            .get("tier_policy")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        let tier_name = match tier {
            Some(text) if tier_policy.get(text).is_some() => text.to_string(),
            _ => {
                return refusal(
                    "tier-unknown",
                    value
                        .get("tier")
                        .map(J::py_str)
                        .unwrap_or_else(|| "None".to_string()),
                )
            }
        };
        let tier_spec = tier_policy.get(&tier_name).unwrap();
        let mode = tier_spec.get("knowledge_policy_mode");
        let kp_mode = knowledge_policy.get("mode");
        require(
            py_eq(kp_mode.unwrap_or(&J::Null), mode.unwrap_or(&J::Null)),
            "knowledge-policy-mode-mismatch",
            format!(
                "tier={tier_name} mode={} expected={}",
                kp_mode.map(J::py_str).unwrap_or_else(|| "None".to_string()),
                mode.map(J::py_str).unwrap_or_else(|| "None".to_string())
            ),
        )?;
        let store_scope = value.get("store_scope").and_then(J::as_str);
        require(
            matches!(store_scope, Some("persisted" | "ephemeral-same-run")),
            "tier-store-scope",
            "",
        )?;
        for field in ["trusted_run_id", "task_id", "worker_id"] {
            let item = value.get(field);
            let valid = match item {
                None | Some(J::Null) => true,
                Some(J::Str(text)) => !text.is_empty(),
                _ => false,
            };
            require(valid, "tier-scope-field", field)?;
        }
        if matches!(
            tier_spec.get("require_same_trusted_run"),
            Some(J::Bool(true))
        ) {
            require(
                store_scope == Some("ephemeral-same-run"),
                "persisted-snapshot-refused-for-tier",
                tier_name.clone(),
            )?;
            for field in ["trusted_run_id", "task_id", "worker_id"] {
                require(
                    !is_none_like(value.get(field)),
                    "tier-scope-required",
                    format!("{tier_name}.{field}"),
                )?;
            }
        }
        self.prohibited.check_object(value, "tier-scope", false)?;
        Ok(value.clone())
    }

    fn validate_witness(&self, witness: &J) -> SnapResult<J> {
        require(matches!(witness, J::Obj(_)), "creation-witness-schema", "")?;
        require(
            witness.get("protocol").and_then(J::as_str) == Some(WITNESS_PROTOCOL),
            "creation-witness-protocol",
            "",
        )?;
        require(
            witness
                .get("version")
                .map(|v| py_eq(v, &J::Int(WITNESS_VERSION)))
                .unwrap_or(false),
            "creation-witness-version",
            "",
        )?;
        let creation_policy = self
            .policy
            .get("creation")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        let permitted = creation_policy
            .get("permitted_sources")
            .and_then(as_arr)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let source = witness.get("source").unwrap_or(&J::Null);
        require(
            permitted.iter().any(|item| py_eq(item, source)),
            "creation-source-refused",
            source.py_str(),
        )?;
        let arch = witness.get("arch").and_then(J::as_str);
        require(
            matches!(arch, Some("arm" | "x86")),
            "creation-arch",
            witness
                .get("arch")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string()),
        )?;
        let arch = arch.unwrap();
        let hex_fields = creation_policy
            .get("required_hex_fields")
            .and_then(as_arr)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for field in &hex_fields {
            let field = field.as_str().unwrap_or("");
            require_hex64(witness.get(field), "creation-witness-hex", field)?;
        }
        let flag_fields = creation_policy
            .get("required_forbidden_false_flags")
            .and_then(as_arr)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for flag in &flag_fields {
            let flag = flag.as_str().unwrap_or("");
            require(
                matches!(witness.get(flag), Some(J::Bool(false))),
                "creation-witness-flag",
                flag,
            )?;
        }
        check_forbidden_flags(witness, "creation-witness")?;
        let pins = self.image_pins(arch)?;
        let witness_manifest = witness.get("manifest_sha256").unwrap_or(&J::Null);
        let pinned_manifest = pins.get("manifest_sha256").unwrap_or(&J::Null);
        require(
            py_eq(witness_manifest, pinned_manifest),
            "creation-image-pin-mismatch",
            format!(
                "manifest got={} pinned={}",
                witness_manifest.py_str(),
                pinned_manifest.py_str()
            ),
        )?;
        let witness_freeze = witness.get("image_freeze_digest").unwrap_or(&J::Null);
        let pinned_freeze = pins.get("image_freeze_digest").unwrap_or(&J::Null);
        require(
            py_eq(witness_freeze, pinned_freeze),
            "creation-image-pin-mismatch",
            format!(
                "freeze got={} pinned={}",
                witness_freeze.py_str(),
                pinned_freeze.py_str()
            ),
        )?;
        require(
            witness.get("build_inputs").is_some(),
            "creation-build-inputs-missing",
            "",
        )?;
        let build_inputs = witness.get("build_inputs").unwrap();
        let recomputed = j_sha(build_inputs);
        let declared_digest = witness.get("build_inputs_digest").unwrap_or(&J::Null);
        require(
            py_eq(declared_digest, &j_str(recomputed.clone())),
            "creation-build-inputs-digest-mismatch",
            format!("computed={recomputed}"),
        )?;
        let pinned_inputs = pins.get("build_inputs").unwrap_or(&J::Null);
        let pinned_digest = pins.get("build_inputs_digest").unwrap_or(&J::Null);
        require(
            py_eq(build_inputs, pinned_inputs) && py_eq(declared_digest, pinned_digest),
            "creation-build-inputs-pin-mismatch",
            format!(
                "got={} pinned={}",
                declared_digest.py_str(),
                pinned_digest.py_str()
            ),
        )?;
        validate_fingerprint(witness.get("kernel_fingerprint").unwrap_or(&J::Null))?;
        let mut without_build_inputs = witness.clone();
        if let J::Obj(members) = &mut without_build_inputs {
            members.retain(|(key, _)| key != "build_inputs");
        }
        self.prohibited
            .check_object(&without_build_inputs, "creation-witness", false)?;
        if let Some(bi) = witness.get("build_inputs") {
            check_forbidden_flags(bi, "creation-witness.build_inputs")?;
        }
        Ok(witness.clone())
    }

    fn validate_declarations(
        &self,
        manifest_layers: &J,
        assumptions: &J,
        dependencies: &J,
        layer_contents: &BTreeMap<String, J>,
    ) -> SnapResult<()> {
        let norm_assumptions = normalize_assumptions(assumptions)?;
        let norm_dependencies = normalize_dependencies(dependencies)?;
        require(
            py_eq(&norm_assumptions, assumptions),
            "assumption-order-or-shape",
            "not normalized",
        )?;
        require(
            py_eq(&norm_dependencies, dependencies),
            "dependency-order-or-shape",
            "not normalized",
        )?;
        let assumption_names: BTreeSet<String> = norm_assumptions
            .as_arr()
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| item.get("name").and_then(J::as_str))
            .map(|s| s.to_string())
            .collect();
        let dependency_ids: BTreeSet<String> = norm_dependencies
            .as_arr()
            .unwrap_or(&[])
            .iter()
            .filter_map(|item| item.get("id").and_then(J::as_str))
            .map(|s| s.to_string())
            .collect();
        for layer in &self.layers {
            let Some(content) = layer_contents.get(layer) else {
                return refusal(
                    "layer-set",
                    sorted_keys_repr(&J::Obj(layer_contents.clone().into_iter().collect())),
                );
            };
            let Some(requires) = content.get("requires") else {
                return refusal("layer-set", sorted_keys_repr(manifest_layers));
            };
            for name in requires
                .get("assumptions")
                .and_then(as_arr)
                .unwrap_or(&[])
                .iter()
                .filter_map(J::as_str)
            {
                require(
                    assumption_names.contains(name),
                    "layer-requires-missing-assumption",
                    format!("{layer}:{name}"),
                )?;
            }
            for dep_id in requires
                .get("dependencies")
                .and_then(as_arr)
                .unwrap_or(&[])
                .iter()
                .filter_map(J::as_str)
            {
                require(
                    dependency_ids.contains(dep_id),
                    "layer-requires-missing-dependency",
                    format!("{layer}:{dep_id}"),
                )?;
            }
        }
        let contents_obj = J::Obj(
            layer_contents
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        require(
            keys_set(&contents_obj) == Some(self.layers.iter().cloned().collect()),
            "layer-set",
            sorted_keys_repr(&contents_obj),
        )?;
        require(
            keys_set(manifest_layers) == Some(self.layers.iter().cloned().collect()),
            "layer-set",
            sorted_keys_repr(manifest_layers),
        )?;
        Ok(())
    }

    fn validate_manifest_shape(&self, manifest: &J) -> SnapResult<J> {
        require(matches!(manifest, J::Obj(_)), "snapshot-schema", "")?;
        require(
            exact_keys(manifest, &MANIFEST_KEYS),
            "snapshot-keys",
            sorted_keys_repr(manifest),
        )?;
        require(
            manifest.get("protocol").and_then(J::as_str) == Some(SNAPSHOT_PROTOCOL),
            "snapshot-protocol",
            "",
        )?;
        require(
            manifest
                .get("version")
                .map(|v| py_eq(v, &J::Int(SNAPSHOT_VERSION)))
                .unwrap_or(false),
            "snapshot-version",
            "",
        )?;
        require(
            manifest.get("schema").and_then(J::as_str) == Some(SNAPSHOT_SCHEMA),
            "snapshot-schema-id",
            "",
        )?;
        let parent = manifest.get("parent");
        let parent_ok = match parent {
            None | Some(J::Null) => true,
            Some(J::Str(text)) => is_hex64(text),
            _ => false,
        };
        require(parent_ok, "snapshot-parent", "")?;
        let layers = manifest.get("layers");
        require(
            layers
                .and_then(keys_set)
                .map(|keys| keys == self.layers.iter().cloned().collect())
                .unwrap_or(false),
            "snapshot-layers",
            "",
        )?;
        let layers = layers.unwrap();
        for name in &self.layers {
            let Some(reference) = layers.get(name) else {
                return refusal("snapshot-layers", "");
            };
            require(
                exact_keys(reference, &["digest", "schema", "bytes"]),
                "layer-ref-schema",
                name.clone(),
            )?;
            require(
                reference.get("schema").and_then(J::as_str) == Some(LAYER_SCHEMA),
                "layer-ref-schema-id",
                name.clone(),
            )?;
            require_hex64(reference.get("digest"), "layer-ref-digest", name)?;
            let bytes_ok = match reference.get("bytes") {
                Some(value) => is_python_int(value) && int_ge_i64(value, 2),
                None => false,
            };
            require(bytes_ok, "layer-ref-bytes", name.clone())?;
        }
        let semantic_context =
            self.validate_semantic_context(manifest.get("semantic_context").unwrap_or(&J::Null))?;
        let knowledge_policy =
            self.validate_knowledge_policy(manifest.get("knowledge_policy").unwrap_or(&J::Null))?;
        let _tier_scope = self.validate_tier_scope(
            manifest.get("tier_scope").unwrap_or(&J::Null),
            &knowledge_policy,
        )?;
        let assumptions = normalize_assumptions(manifest.get("assumptions").unwrap_or(&J::Null))?;
        let dependencies =
            normalize_dependencies(manifest.get("dependencies").unwrap_or(&J::Null))?;
        require(
            py_eq(
                &assumptions,
                manifest.get("assumptions").unwrap_or(&J::Null),
            ),
            "assumption-order",
            "not sorted",
        )?;
        require(
            py_eq(
                &dependencies,
                manifest.get("dependencies").unwrap_or(&J::Null),
            ),
            "dependency-order",
            "not sorted",
        )?;
        let creation = manifest.get("creation").unwrap_or(&J::Null);
        require(
            exact_keys(creation, &CREATION_KEYS),
            "creation-record-schema",
            "",
        )?;
        let witness_value = creation.get("witness").unwrap_or(&J::Null);
        let witness = self.validate_witness(witness_value)?;
        require(
            py_eq(
                creation.get("witness_digest").unwrap_or(&J::Null),
                &J::Str(j_sha(&witness)),
            ),
            "creation-witness-digest-mismatch",
            "",
        )?;
        for field in [
            "source",
            "arch",
            "manifest_sha256",
            "image_freeze_digest",
            "build_inputs_digest",
            "kernel_fingerprint",
        ] {
            require(
                py_eq(
                    creation.get(field).unwrap_or(&J::Null),
                    witness.get(field).unwrap_or(&J::Null),
                ),
                "creation-field-mismatch",
                field,
            )?;
        }
        validate_fingerprint(creation.get("kernel_fingerprint").unwrap_or(&J::Null))?;
        let mut scan_creation = creation.clone();
        if let J::Obj(members) = &mut scan_creation {
            members.retain(|(key, _)| key != "witness");
        }
        let mut scan_witness = witness.clone();
        if let J::Obj(members) = &mut scan_witness {
            members.retain(|(key, _)| key != "build_inputs");
        }
        scan_creation.insert("witness", scan_witness);
        self.prohibited
            .check_object(&scan_creation, "creation", false)?;
        check_forbidden_flags(creation, "creation")?;
        let _ = (semantic_context, _tier_scope);
        Ok(manifest.clone())
    }

    // -- object store -------------------------------------------------------

    fn objects_dir(&self) -> PathBuf {
        self.root.join("objects")
    }

    fn snapshots_dir(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    fn transitions_dir(&self) -> PathBuf {
        self.root.join("transitions")
    }

    fn write_layer(&self, layer: &str, content: &J) -> SnapResult<(String, Vec<u8>, J)> {
        let body = self.normalize_layer_content(layer, content, false)?;
        let raw = canonical_json_bytes(&body);
        let digest = sha256::hex(&raw);
        write_immutable(&self.objects_dir().join(format!("{digest}.json")), &raw)?;
        Ok((digest, raw, body))
    }

    fn load_layer_by_digest(&self, digest: &str, layer: Option<&str>) -> SnapResult<(J, Vec<u8>)> {
        require_hex64(Some(&J::Str(digest.to_string())), "layer-digest", "")?;
        let path = self.objects_dir().join(format!("{digest}.json"));
        let raw = read_immutable(&path, digest, "layer-object")?;
        let object = decode_canonical(&raw, "layer-object")?;
        require(matches!(object, J::Obj(_)), "layer-schema", "")?;
        require(
            object.get("schema").and_then(J::as_str) == Some(LAYER_SCHEMA),
            "layer-schema-id",
            "",
        )?;
        let object_layer = object.get("layer").and_then(J::as_str);
        require(
            matches!(object_layer, Some(name) if self.layers.iter().any(|l| l == name)),
            "layer-name",
            object
                .get("layer")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string()),
        )?;
        let object_layer = object_layer.unwrap();
        if let Some(expected) = layer {
            require(
                object_layer == expected,
                "layer-name-mismatch",
                format!("{expected} != {object_layer}"),
            )?;
        }
        self.validate_layer_content(object_layer, &object)?;
        Ok((object, raw))
    }

    fn layer_ref(&self, digest: &str, raw: &[u8]) -> J {
        j_obj(vec![
            ("digest", j_str(digest)),
            ("schema", j_str(LAYER_SCHEMA)),
            ("bytes", J::Int(raw.len() as i64)),
        ])
    }

    fn load_snapshot_manifest(&self, digest: &str) -> SnapResult<J> {
        require_hex64(Some(&J::Str(digest.to_string())), "snapshot-digest", "")?;
        let path = self.snapshots_dir().join(format!("{digest}.json"));
        let raw = read_immutable(&path, digest, "snapshot")?;
        let object = decode_canonical(&raw, "snapshot")?;
        self.validate_manifest_shape(&object)?;
        Ok(object)
    }

    fn load_transition(&self, digest: &str) -> SnapResult<J> {
        let path = self.transitions_dir().join(format!("{digest}.json"));
        require(
            path.is_file(),
            "transition-missing",
            path.display().to_string(),
        )?;
        let metadata = fs::symlink_metadata(&path)
            .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", path.display())))?;
        require(
            metadata.file_type().is_file(),
            "transition-not-regular",
            path.display().to_string(),
        )?;
        require(
            metadata.mode() & 0o222 == 0,
            "transition-writable",
            path.display().to_string(),
        )?;
        let raw = fs::read(&path)
            .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", path.display())))?;
        let object = decode_canonical(&raw, "transition")?;
        require(matches!(object, J::Obj(_)), "transition-schema", "")?;
        require(
            object.get("protocol").and_then(J::as_str) == Some(TRANSITION_PROTOCOL),
            "transition-protocol",
            "",
        )?;
        require(
            object
                .get("version")
                .map(|v| py_eq(v, &J::Int(TRANSITION_VERSION)))
                .unwrap_or(false),
            "transition-version",
            "",
        )?;
        require(
            object.get("schema").and_then(J::as_str) == Some(TRANSITION_SCHEMA),
            "transition-schema-id",
            "",
        )?;
        require(
            object.get("snapshot_digest").and_then(J::as_str) == Some(digest),
            "transition-digest-mismatch",
            "",
        )?;
        let kind = object.get("kind").and_then(J::as_str);
        require(
            matches!(kind, Some("create" | "branch" | "rollback" | "merge")),
            "transition-kind",
            object
                .get("kind")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string()),
        )?;
        let kind = kind.unwrap();
        require(
            matches!(object.get("rule"), Some(J::Str(rule)) if !rule.is_empty()),
            "transition-rule",
            "",
        )?;
        let before_ok = match object.get("before") {
            Some(J::Null) => true,
            Some(J::Str(_)) => true,
            _ => false,
        };
        require(before_ok, "transition-before", "")?;
        let inputs = object.get("inputs").and_then(as_arr);
        let inputs_ok = match inputs {
            Some(items) => items
                .iter()
                .all(|item| matches!(item, J::Str(text) if is_hex64(text))),
            None => false,
        };
        require(inputs_ok, "transition-inputs", "")?;
        let inputs = inputs.unwrap();
        let mut common: BTreeSet<String> = [
            "protocol",
            "version",
            "schema",
            "snapshot_digest",
            "kind",
            "rule",
            "before",
            "inputs",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let keys = keys_set(&object).unwrap_or_default();
        match kind {
            "create" => {
                require(keys == common, "transition-keys", "create")?;
                require(
                    object.get("rule").and_then(J::as_str) == Some("create-root/v1"),
                    "transition-rule-mismatch",
                    "",
                )?;
                require(
                    matches!(object.get("before"), Some(J::Null)) && inputs.is_empty(),
                    "transition-create-shape",
                    "",
                )?;
            }
            "branch" => {
                for extra in ["layer_replaced", "assumptions", "dependencies"] {
                    common.insert(extra.to_string());
                }
                require(keys == common, "transition-keys", "branch")?;
                require(
                    object.get("rule").and_then(J::as_str) == Some("branch-replace-layers/v1"),
                    "transition-rule-mismatch",
                    "",
                )?;
                let replaced = object.get("layer_replaced");
                require(
                    matches!(replaced, Some(J::Obj(m)) if !m.is_empty()),
                    "transition-layer-replaced",
                    "",
                )?;
                let replaced = replaced.unwrap();
                let replaced_keys = keys_set(replaced).unwrap_or_default();
                let layer_set: BTreeSet<String> = self.layers.iter().cloned().collect();
                require(
                    replaced_keys.is_subset(&layer_set),
                    "transition-layer-name",
                    "",
                )?;
                for (name, value) in replaced.as_obj().unwrap_or(&[]) {
                    require_hex64(Some(value), "transition-layer-digest", name)?;
                }
                require(inputs.len() == 1, "transition-branch-inputs", "")?;
                require(
                    object.get("before").and_then(J::as_str) == inputs[0].as_str(),
                    "transition-branch-before",
                    "",
                )?;
                normalize_assumptions(object.get("assumptions").unwrap_or(&J::Null))?;
                normalize_dependencies(object.get("dependencies").unwrap_or(&J::Null))?;
            }
            "rollback" => {
                for extra in ["ancestor", "assumptions", "dependencies"] {
                    common.insert(extra.to_string());
                }
                require(keys == common, "transition-keys", "rollback")?;
                require(
                    object.get("rule").and_then(J::as_str) == Some("rollback-to-ancestor/v1"),
                    "transition-rule-mismatch",
                    "",
                )?;
                let ancestor = require_hex64(object.get("ancestor"), "transition-ancestor", "")?;
                require(
                    inputs.len() == 2 && inputs[1].as_str() == Some(ancestor.as_str()),
                    "transition-rollback-inputs",
                    "",
                )?;
                require(
                    object.get("before").and_then(J::as_str) == inputs[0].as_str(),
                    "transition-rollback-before",
                    "",
                )?;
                normalize_assumptions(object.get("assumptions").unwrap_or(&J::Null))?;
                normalize_dependencies(object.get("dependencies").unwrap_or(&J::Null))?;
            }
            _ => {
                require(keys == common, "transition-keys", "merge")?;
                require(
                    object.get("rule").and_then(J::as_str) == Some("three-way-entry-merge/v1"),
                    "transition-rule-mismatch",
                    "",
                )?;
                require(inputs.len() == 3, "transition-merge-inputs", "")?;
                require(
                    object.get("before").and_then(J::as_str) == inputs[1].as_str(),
                    "transition-merge-before",
                    "",
                )?;
            }
        }
        self.prohibited.check_object(&object, "transition", false)?;
        Ok(object)
    }

    #[allow(clippy::too_many_arguments)]
    fn make_manifest(
        &self,
        parent: Option<&str>,
        layers: &J,
        semantic_context: &J,
        knowledge_policy: &J,
        tier_scope: &J,
        assumptions: &J,
        dependencies: &J,
        creation: &J,
    ) -> J {
        let mut layer_entries: Vec<(String, J)> = Vec::new();
        for name in sorted_keys(layers) {
            if let Some(value) = layers.get(&name) {
                layer_entries.push((name, value.clone()));
            }
        }
        j_obj(vec![
            ("protocol", j_str(SNAPSHOT_PROTOCOL)),
            ("version", J::Int(SNAPSHOT_VERSION)),
            ("schema", j_str(SNAPSHOT_SCHEMA)),
            ("parent", j_opt_str(parent)),
            ("layers", J::Obj(layer_entries)),
            ("semantic_context", semantic_context.clone()),
            ("knowledge_policy", knowledge_policy.clone()),
            ("tier_scope", tier_scope.clone()),
            ("assumptions", assumptions.clone()),
            ("dependencies", dependencies.clone()),
            ("creation", creation.clone()),
        ])
    }

    fn write_snapshot(&self, manifest: &J, transition: &J) -> SnapResult<String> {
        let assumptions = manifest.get("assumptions").unwrap_or(&J::Null);
        let norm_assumptions = normalize_assumptions(assumptions)?;
        require(
            py_eq(assumptions, &norm_assumptions),
            "assumption-normalization",
            "",
        )?;
        let dependencies = manifest.get("dependencies").unwrap_or(&J::Null);
        let norm_dependencies = normalize_dependencies(dependencies)?;
        require(
            py_eq(dependencies, &norm_dependencies),
            "dependency-normalization",
            "",
        )?;
        self.validate_manifest_shape(manifest)?;
        let manifest_digest = j_sha(manifest);
        let bytes = canonical_json_bytes(manifest);
        write_immutable(
            &self.snapshots_dir().join(format!("{manifest_digest}.json")),
            &bytes,
        )?;
        let mut transition_obj = transition.clone();
        transition_obj.insert("snapshot_digest", J::Str(manifest_digest.clone()));
        write_immutable(
            &self
                .transitions_dir()
                .join(format!("{manifest_digest}.json")),
            &canonical_json_bytes(&transition_obj),
        )?;
        Ok(manifest_digest)
    }

    // -- creation / branch / rollback / merge -------------------------------

    pub fn create_snapshot(
        &self,
        layers: &J,
        witness: &J,
        semantic_context: &J,
        knowledge_policy: &J,
        tier_scope: &J,
        assumptions: &J,
        dependencies: &J,
    ) -> SnapResult<J> {
        require(
            keys_set(layers) == Some(self.layers.iter().cloned().collect()),
            "layer-set",
            sorted_keys_repr(layers),
        )?;
        let validated_witness = self.validate_witness(witness)?;
        let semantic_context_v = self.validate_semantic_context(semantic_context)?;
        let knowledge_policy_v = self.validate_knowledge_policy(knowledge_policy)?;
        let tier_scope_v = self.validate_tier_scope(tier_scope, &knowledge_policy_v)?;
        let norm_assumptions = normalize_assumptions(assumptions)?;
        let norm_dependencies = normalize_dependencies(dependencies)?;
        let mut layer_contents: BTreeMap<String, J> = BTreeMap::new();
        let mut layer_raws: HashMap<String, Vec<u8>> = HashMap::new();
        let mut layer_digests: HashMap<String, String> = HashMap::new();
        let mut layer_refs: BTreeMap<String, J> = BTreeMap::new();
        for name in &self.layers {
            let content = layers.get(name).unwrap_or(&J::Null);
            let body = self.normalize_layer_content(name, content, false)?;
            let raw = canonical_json_bytes(&body);
            let digest = sha256::hex(&raw);
            layer_contents.insert(name.clone(), body);
            layer_raws.insert(name.clone(), raw.clone());
            layer_digests.insert(name.clone(), digest.clone());
            layer_refs.insert(name.clone(), self.layer_ref(&digest, &raw));
        }
        let fingerprint = validated_witness
            .get("kernel_fingerprint")
            .cloned()
            .unwrap_or(J::Null);
        let foundational_fp = layer_contents
            .get("foundational")
            .and_then(|layer| layer.get("entries"))
            .and_then(|entries| entries.get("kernel_fingerprint"))
            .cloned();
        require(
            matches!(&foundational_fp, Some(value) if !matches!(value, J::Null)),
            "foundational-fingerprint-missing",
            "foundational layer entries must record kernel_fingerprint",
        )?;
        require(
            py_eq(&foundational_fp.unwrap(), &fingerprint),
            "foundational-fingerprint-mismatch",
            "",
        )?;
        let layers_obj = J::Obj(
            layer_contents
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        let computed_state_digest =
            initial_state_digest(&layers_obj, &norm_assumptions, &norm_dependencies)?;
        let witness_state = validated_witness.get("state_digest").unwrap_or(&J::Null);
        require(
            py_eq(witness_state, &j_str(computed_state_digest.clone())),
            "creation-state-digest-mismatch",
            format!(
                "witness={} computed={computed_state_digest}",
                witness_state.py_str()
            ),
        )?;
        let refs_obj = J::Obj(
            layer_refs
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        self.validate_declarations(
            &refs_obj,
            &norm_assumptions,
            &norm_dependencies,
            &layer_contents,
        )?;
        for name in &self.layers {
            let digest = layer_digests.get(name).unwrap().clone();
            let raw = layer_raws.get(name).unwrap();
            write_immutable(&self.objects_dir().join(format!("{digest}.json")), raw)?;
        }
        let witness_digest = j_sha(&validated_witness);
        let creation = j_obj(vec![
            (
                "source",
                j_str(
                    validated_witness
                        .get("source")
                        .and_then(J::as_str)
                        .unwrap_or(""),
                ),
            ),
            (
                "arch",
                j_str(
                    validated_witness
                        .get("arch")
                        .and_then(J::as_str)
                        .unwrap_or(""),
                ),
            ),
            (
                "manifest_sha256",
                j_str(
                    validated_witness
                        .get("manifest_sha256")
                        .and_then(J::as_str)
                        .unwrap_or(""),
                ),
            ),
            (
                "image_freeze_digest",
                j_str(
                    validated_witness
                        .get("image_freeze_digest")
                        .and_then(J::as_str)
                        .unwrap_or(""),
                ),
            ),
            (
                "build_inputs_digest",
                j_str(
                    validated_witness
                        .get("build_inputs_digest")
                        .and_then(J::as_str)
                        .unwrap_or(""),
                ),
            ),
            ("kernel_fingerprint", fingerprint.clone()),
            ("witness", validated_witness.clone()),
            ("witness_digest", j_str(witness_digest)),
        ]);
        let manifest = self.make_manifest(
            None,
            &refs_obj,
            &semantic_context_v,
            &knowledge_policy_v,
            &tier_scope_v,
            &norm_assumptions,
            &norm_dependencies,
            &creation,
        );
        let transition = j_obj(vec![
            ("protocol", j_str(TRANSITION_PROTOCOL)),
            ("version", J::Int(TRANSITION_VERSION)),
            ("schema", j_str(TRANSITION_SCHEMA)),
            ("kind", j_str("create")),
            ("rule", j_str("create-root/v1")),
            ("before", J::Null),
            ("inputs", J::Arr(Vec::new())),
        ]);
        let digest = self.write_snapshot(&manifest, &transition)?;
        let mut layer_digest_obj = Vec::new();
        for name in &self.layers {
            let digest = layer_refs
                .get(name)
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            layer_digest_obj.push((name.clone(), digest));
        }
        Ok(j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("manifest", manifest),
            ("layer_digests", J::Obj(layer_digest_obj)),
        ]))
    }

    pub fn branch_snapshot(
        &self,
        parent_digest: &str,
        layer_changes: &J,
        assumptions: Option<&J>,
        dependencies: Option<&J>,
    ) -> SnapResult<J> {
        let parent_verified = self.verify_snapshot(parent_digest)?;
        let parent_manifest = parent_verified.get("manifest").cloned().unwrap_or(J::Null);
        let changes_empty = as_obj(layer_changes)
            .map(|members| members.is_empty())
            .unwrap_or(true);
        require(
            !changes_empty,
            "branch-empty-changes",
            "at least one layer must change",
        )?;
        let changes_keys = keys_set(layer_changes).unwrap_or_default();
        let layer_set: BTreeSet<String> = self.layers.iter().cloned().collect();
        require(
            changes_keys.is_subset(&layer_set),
            "branch-layer-name",
            sorted_keys_repr(layer_changes),
        )?;
        let mut layer_refs: BTreeMap<String, J> = BTreeMap::new();
        let mut layer_contents: BTreeMap<String, J> = BTreeMap::new();
        for name in &self.layers {
            let parent_layer_ref = parent_manifest
                .get("layers")
                .and_then(|layers| layers.get(name))
                .cloned()
                .unwrap_or(J::Null);
            layer_refs.insert(name.clone(), parent_layer_ref.clone());
            let digest = parent_layer_ref
                .get("digest")
                .and_then(J::as_str)
                .unwrap_or("");
            let (content, _raw) = self.load_layer_by_digest(digest, Some(name))?;
            layer_contents.insert(name.clone(), content);
        }
        let new_assumptions = match assumptions {
            Some(values) => normalize_assumptions(values)?,
            None => parent_manifest
                .get("assumptions")
                .cloned()
                .unwrap_or(J::Null),
        };
        let new_dependencies = match dependencies {
            Some(values) => normalize_dependencies(values)?,
            None => parent_manifest
                .get("dependencies")
                .cloned()
                .unwrap_or(J::Null),
        };
        let mut layer_replaced: BTreeMap<String, String> = BTreeMap::new();
        for (name, content) in as_obj(layer_changes).unwrap_or(&[]) {
            let body = self.normalize_layer_content(name, content, true)?;
            let (digest, raw, body) = self.write_layer(name, &body)?;
            layer_refs.insert(name.clone(), self.layer_ref(&digest, &raw));
            layer_contents.insert(name.clone(), body);
            layer_replaced.insert(name.clone(), digest);
        }
        require(!layer_replaced.is_empty(), "branch-empty-changes", "")?;
        let refs_obj = J::Obj(
            layer_refs
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        self.validate_declarations(
            &refs_obj,
            &new_assumptions,
            &new_dependencies,
            &layer_contents,
        )?;
        let manifest = self.make_manifest(
            Some(parent_digest),
            &refs_obj,
            parent_manifest.get("semantic_context").unwrap_or(&J::Null),
            parent_manifest.get("knowledge_policy").unwrap_or(&J::Null),
            parent_manifest.get("tier_scope").unwrap_or(&J::Null),
            &new_assumptions,
            &new_dependencies,
            parent_manifest.get("creation").unwrap_or(&J::Null),
        );
        let replaced_obj = J::Obj(
            layer_replaced
                .iter()
                .map(|(k, v)| (k.clone(), j_str(v)))
                .collect(),
        );
        let transition = j_obj(vec![
            ("protocol", j_str(TRANSITION_PROTOCOL)),
            ("version", J::Int(TRANSITION_VERSION)),
            ("schema", j_str(TRANSITION_SCHEMA)),
            ("kind", j_str("branch")),
            ("rule", j_str("branch-replace-layers/v1")),
            ("before", j_str(parent_digest)),
            ("inputs", J::Arr(vec![j_str(parent_digest)])),
            ("layer_replaced", replaced_obj),
            ("assumptions", new_assumptions),
            ("dependencies", new_dependencies),
        ]);
        let digest = self.write_snapshot(&manifest, &transition)?;
        let mut layer_digest_obj = Vec::new();
        for name in &self.layers {
            let value = layer_refs
                .get(name)
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            layer_digest_obj.push((name.clone(), value));
        }
        let changed_layers: Vec<String> = layer_replaced.keys().cloned().collect();
        Ok(j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("manifest", manifest),
            ("layer_digests", J::Obj(layer_digest_obj)),
            ("changed_layers", j_string_array(&changed_layers)),
        ]))
    }

    pub fn branch_or_fork(
        &self,
        parent_digest: &str,
        layer_changes: &J,
        assumptions: Option<&J>,
        dependencies: Option<&J>,
    ) -> SnapResult<J> {
        self.branch_snapshot(parent_digest, layer_changes, assumptions, dependencies)
    }

    pub fn rollback(&self, current_digest: &str, ancestor_digest: &str) -> SnapResult<J> {
        let current = self.verify_snapshot(current_digest)?;
        let ancestor = self.verify_snapshot(ancestor_digest)?;
        let current_manifest = current.get("manifest").cloned().unwrap_or(J::Null);
        let ancestor_manifest = ancestor.get("manifest").cloned().unwrap_or(J::Null);
        require(
            self.is_ancestor_explicit(current_digest, ancestor_digest)?,
            "rollback-not-ancestor",
            format!("{ancestor_digest} is not an ancestor of {current_digest}"),
        )?;
        require(
            py_eq(
                current_manifest.get("creation").unwrap_or(&J::Null),
                ancestor_manifest.get("creation").unwrap_or(&J::Null),
            ),
            "rollback-creation-mismatch",
            "",
        )?;
        let assumptions = ancestor_manifest
            .get("assumptions")
            .cloned()
            .unwrap_or(J::Null);
        let dependencies = ancestor_manifest
            .get("dependencies")
            .cloned()
            .unwrap_or(J::Null);
        let mut layer_refs: BTreeMap<String, J> = BTreeMap::new();
        let mut layer_contents: BTreeMap<String, J> = BTreeMap::new();
        for name in &self.layers {
            let reference = ancestor_manifest
                .get("layers")
                .and_then(|layers| layers.get(name))
                .cloned()
                .unwrap_or(J::Null);
            layer_refs.insert(name.clone(), reference);
            let content = ancestor
                .get("layers")
                .and_then(|layers| layers.get(name))
                .cloned()
                .unwrap_or(J::Null);
            layer_contents.insert(name.clone(), content);
        }
        let refs_obj = J::Obj(
            layer_refs
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        self.validate_declarations(&refs_obj, &assumptions, &dependencies, &layer_contents)?;
        let manifest = self.make_manifest(
            Some(current_digest),
            &refs_obj,
            current_manifest.get("semantic_context").unwrap_or(&J::Null),
            current_manifest.get("knowledge_policy").unwrap_or(&J::Null),
            current_manifest.get("tier_scope").unwrap_or(&J::Null),
            &assumptions,
            &dependencies,
            current_manifest.get("creation").unwrap_or(&J::Null),
        );
        let transition = j_obj(vec![
            ("protocol", j_str(TRANSITION_PROTOCOL)),
            ("version", J::Int(TRANSITION_VERSION)),
            ("schema", j_str(TRANSITION_SCHEMA)),
            ("kind", j_str("rollback")),
            ("rule", j_str("rollback-to-ancestor/v1")),
            ("before", j_str(current_digest)),
            (
                "inputs",
                J::Arr(vec![j_str(current_digest), j_str(ancestor_digest)]),
            ),
            ("ancestor", j_str(ancestor_digest)),
            ("assumptions", assumptions),
            ("dependencies", dependencies),
        ]);
        let digest = self.write_snapshot(&manifest, &transition)?;
        let mut layer_digest_obj = Vec::new();
        for name in &self.layers {
            let value = layer_refs
                .get(name)
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            layer_digest_obj.push((name.clone(), value));
        }
        Ok(j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("manifest", manifest),
            ("layer_digests", J::Obj(layer_digest_obj)),
        ]))
    }

    fn merge_value(
        &self,
        base: Option<&J>,
        left: Option<&J>,
        right: Option<&J>,
        path: &str,
    ) -> SnapResult<Option<J>> {
        let equal_lr = match (left, right) {
            (None, None) => true,
            (Some(l), Some(r)) => py_eq(l, r),
            _ => false,
        };
        if equal_lr {
            return Ok(left.cloned());
        }
        if left.is_none() && base.is_none() {
            return Ok(right.cloned());
        }
        if right.is_none() && base.is_none() {
            return Ok(left.cloned());
        }
        if let (Some(l), Some(b)) = (left, base) {
            if py_eq(l, b) {
                return Ok(right.cloned());
            }
        }
        if let (Some(r), Some(b)) = (right, base) {
            if py_eq(r, b) {
                return Ok(left.cloned());
            }
        }
        let all_objects = matches!(base, Some(J::Obj(_)))
            && matches!(left, Some(J::Obj(_)))
            && matches!(right, Some(J::Obj(_)));
        if all_objects {
            let mut keys: BTreeSet<String> = BTreeSet::new();
            for source in [base.unwrap(), left.unwrap(), right.unwrap()] {
                for key in sorted_keys(source) {
                    keys.insert(key);
                }
            }
            let mut out: Vec<(String, J)> = Vec::new();
            for key in keys {
                let b = base.and_then(|v| v.get(&key));
                let l = left.and_then(|v| v.get(&key));
                let r = right.and_then(|v| v.get(&key));
                if let Some(merged) = self.merge_value(b, l, r, &format!("{path}.{key}"))? {
                    out.push((key, merged));
                }
            }
            return Ok(Some(J::Obj(out)));
        }
        refusal("merge-conflict", path)
    }

    fn merge_string_set(
        &self,
        base_values: &[String],
        left_values: &[String],
        right_values: &[String],
    ) -> SnapResult<Vec<String>> {
        let base: BTreeSet<&String> = base_values.iter().collect();
        let left: BTreeSet<&String> = left_values.iter().collect();
        let right: BTreeSet<&String> = right_values.iter().collect();
        let mut union: BTreeSet<&String> = BTreeSet::new();
        union.extend(base.iter());
        union.extend(left.iter());
        union.extend(right.iter());
        let mut out: Vec<String> = Vec::new();
        for item in union {
            let b = base.contains(item);
            let l = left.contains(item);
            let r = right.contains(item);
            let present = if l == r {
                l
            } else if l == b {
                r
            } else if r == b {
                l
            } else {
                return refusal("merge-requires-conflict", item.clone());
            };
            if present {
                out.push(item.clone());
            }
        }
        Ok(out)
    }

    fn merge_named(
        &self,
        base_items: &J,
        left_items: &J,
        right_items: &J,
        key: &str,
        reason: &str,
    ) -> SnapResult<J> {
        let index = |items: &J| -> BTreeMap<String, J> {
            let mut map = BTreeMap::new();
            if let Some(list) = items.as_arr() {
                for item in list {
                    if let Some(name) = item.get(key).and_then(J::as_str) {
                        map.insert(name.to_string(), item.clone());
                    }
                }
            }
            map
        };
        let base = index(base_items);
        let left = index(left_items);
        let right = index(right_items);
        let mut names: BTreeSet<String> = BTreeSet::new();
        names.extend(base.keys().cloned());
        names.extend(left.keys().cloned());
        names.extend(right.keys().cloned());
        let mut out: Vec<J> = Vec::new();
        for name in names {
            let b = base.get(&name);
            let l = left.get(&name);
            let r = right.get(&name);
            let eq = |a: Option<&J>, b: Option<&J>| match (a, b) {
                (None, None) => true,
                (Some(x), Some(y)) => py_eq(x, y),
                _ => false,
            };
            let chosen: Option<&J> = if eq(l, r) {
                l
            } else if eq(l, b) {
                r
            } else if eq(r, b) {
                l
            } else {
                return refusal(reason, name);
            };
            if let Some(item) = chosen {
                out.push(item.clone());
            }
        }
        Ok(J::Arr(out))
    }

    #[allow(clippy::too_many_arguments)]
    fn merge_states(
        &self,
        _base_digest: &str,
        base_manifest: &J,
        base_layers: &J,
        left_digest: &str,
        left_manifest: &J,
        left_layers: &J,
        _right_digest: &str,
        right_manifest: &J,
        right_layers: &J,
    ) -> SnapResult<(J, BTreeMap<String, J>)> {
        for (field, reason) in [
            ("semantic_context", "merge-cross-policy"),
            ("knowledge_policy", "merge-cross-policy"),
            ("tier_scope", "merge-cross-task"),
            ("creation", "merge-incompatible-creation"),
        ] {
            let base_v = base_manifest.get(field).unwrap_or(&J::Null);
            let left_v = left_manifest.get(field).unwrap_or(&J::Null);
            let right_v = right_manifest.get(field).unwrap_or(&J::Null);
            require(
                py_eq(base_v, left_v) && py_eq(base_v, right_v),
                reason,
                field,
            )?;
        }
        let assumptions = self.merge_named(
            base_manifest.get("assumptions").unwrap_or(&J::Null),
            left_manifest.get("assumptions").unwrap_or(&J::Null),
            right_manifest.get("assumptions").unwrap_or(&J::Null),
            "name",
            "merge-assumption-conflict",
        )?;
        let dependencies = self.merge_named(
            base_manifest.get("dependencies").unwrap_or(&J::Null),
            left_manifest.get("dependencies").unwrap_or(&J::Null),
            right_manifest.get("dependencies").unwrap_or(&J::Null),
            "id",
            "merge-dependency-conflict",
        )?;
        let mut merged_layers: BTreeMap<String, J> = BTreeMap::new();
        let mut layer_refs: BTreeMap<String, J> = BTreeMap::new();
        for layer in &self.layers {
            let base_content = base_layers.get(layer).cloned().unwrap_or(J::Null);
            let left_content = left_layers.get(layer).cloned().unwrap_or(J::Null);
            let right_content = right_layers.get(layer).cloned().unwrap_or(J::Null);
            require(
                base_content.get("layer").and_then(J::as_str) == Some(layer.as_str())
                    && left_content.get("layer").and_then(J::as_str) == Some(layer.as_str())
                    && right_content.get("layer").and_then(J::as_str) == Some(layer.as_str()),
                "merge-layer-name",
                layer.clone(),
            )?;
            let entries = self
                .merge_value(
                    base_content.get("entries"),
                    left_content.get("entries"),
                    right_content.get("entries"),
                    &format!("{layer}.entries"),
                )?
                .unwrap_or(J::Null);
            let mut reqs: Vec<(String, J)> = Vec::new();
            for key in ["assumptions", "dependencies"] {
                let base_vals: Vec<String> =
                    string_list(base_content.get("requires").and_then(|r| r.get(key)));
                let left_vals: Vec<String> =
                    string_list(left_content.get("requires").and_then(|r| r.get(key)));
                let right_vals: Vec<String> =
                    string_list(right_content.get("requires").and_then(|r| r.get(key)));
                let merged = self.merge_string_set(&base_vals, &left_vals, &right_vals)?;
                reqs.push((key.to_string(), j_string_array(&merged)));
            }
            let content = j_obj(vec![
                ("schema", j_str(LAYER_SCHEMA)),
                ("layer", j_str(layer.clone())),
                ("entries", entries),
                ("requires", J::Obj(reqs)),
            ]);
            let merged_content = self.normalize_layer_content(layer, &content, false)?;
            let raw = canonical_json_bytes(&merged_content);
            let digest = sha256::hex(&raw);
            merged_layers.insert(layer.clone(), merged_content);
            layer_refs.insert(layer.clone(), self.layer_ref(&digest, &raw));
        }
        let refs_obj = J::Obj(
            layer_refs
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        self.validate_declarations(&refs_obj, &assumptions, &dependencies, &merged_layers)?;
        let manifest = self.make_manifest(
            Some(left_digest),
            &refs_obj,
            left_manifest.get("semantic_context").unwrap_or(&J::Null),
            left_manifest.get("knowledge_policy").unwrap_or(&J::Null),
            left_manifest.get("tier_scope").unwrap_or(&J::Null),
            &assumptions,
            &dependencies,
            left_manifest.get("creation").unwrap_or(&J::Null),
        );
        Ok((manifest, merged_layers))
    }

    pub fn merge(&self, base_digest: &str, left_digest: &str, right_digest: &str) -> SnapResult<J> {
        let base = self.verify_snapshot(base_digest)?;
        let left = self.verify_snapshot(left_digest)?;
        let right = self.verify_snapshot(right_digest)?;
        require(
            self.is_ancestor_explicit(left_digest, base_digest)?,
            "merge-base-not-ancestor-of-left",
            "",
        )?;
        require(
            self.is_ancestor_explicit(right_digest, base_digest)?,
            "merge-base-not-ancestor-of-right",
            "",
        )?;
        let (manifest, merged_layers) = self.merge_states(
            base_digest,
            base.get("manifest").unwrap_or(&J::Null),
            base.get("layers").unwrap_or(&J::Null),
            left_digest,
            left.get("manifest").unwrap_or(&J::Null),
            left.get("layers").unwrap_or(&J::Null),
            right_digest,
            right.get("manifest").unwrap_or(&J::Null),
            right.get("layers").unwrap_or(&J::Null),
        )?;
        for layer in &self.layers {
            let content = merged_layers.get(layer).cloned().unwrap_or(J::Null);
            let _ = self.write_layer(layer, &content)?;
        }
        let transition = j_obj(vec![
            ("protocol", j_str(TRANSITION_PROTOCOL)),
            ("version", J::Int(TRANSITION_VERSION)),
            ("schema", j_str(TRANSITION_SCHEMA)),
            ("kind", j_str("merge")),
            ("rule", j_str("three-way-entry-merge/v1")),
            ("before", j_str(left_digest)),
            (
                "inputs",
                J::Arr(vec![
                    j_str(base_digest),
                    j_str(left_digest),
                    j_str(right_digest),
                ]),
            ),
        ]);
        let digest = self.write_snapshot(&manifest, &transition)?;
        let mut layer_digest_obj = Vec::new();
        for name in &self.layers {
            let value = manifest
                .get("layers")
                .and_then(|layers| layers.get(name))
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            layer_digest_obj.push((name.clone(), value));
        }
        Ok(j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("manifest", manifest),
            ("layer_digests", J::Obj(layer_digest_obj)),
        ]))
    }

    // -- verification and deterministic replay ------------------------------

    fn verify_loaded_snapshot(&self, digest: &str) -> SnapResult<LoadedSnapshot> {
        let manifest = self.load_snapshot_manifest(digest)?;
        let mut layer_map: Vec<(String, J)> = Vec::new();
        for name in &self.layers {
            let reference = manifest
                .get("layers")
                .and_then(|layers| layers.get(name))
                .cloned()
                .unwrap_or(J::Null);
            let ref_digest = reference.get("digest").and_then(J::as_str).unwrap_or("");
            let (content, raw) = self.load_layer_by_digest(ref_digest, Some(name))?;
            let expected_bytes = reference.get("bytes").and_then(int_as_i64).unwrap_or(-1);
            require(
                raw.len() as i64 == expected_bytes,
                "layer-bytes-mismatch",
                name.clone(),
            )?;
            layer_map.push((name.clone(), content));
        }
        let layers = J::Obj(layer_map);
        let creation = manifest.get("creation").cloned().unwrap_or(J::Null);
        let stored_fp = creation
            .get("kernel_fingerprint")
            .cloned()
            .unwrap_or(J::Null);
        require(
            py_eq(&stored_fp, &validate_fingerprint(&stored_fp)?),
            "kernel-fingerprint-canonical",
            "",
        )?;
        let foundational_fp = layers
            .get("foundational")
            .and_then(|layer| layer.get("entries"))
            .and_then(|entries| entries.get("kernel_fingerprint"))
            .cloned();
        require(
            matches!(&foundational_fp, Some(value) if !matches!(value, J::Null)),
            "foundational-fingerprint-missing",
            "",
        )?;
        require(
            py_eq(&foundational_fp.unwrap(), &stored_fp),
            "foundational-fingerprint-mismatch",
            "",
        )?;
        let layer_contents: BTreeMap<String, J> = layers
            .as_obj()
            .unwrap_or(&[])
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let manifest_layers = manifest.get("layers").cloned().unwrap_or(J::Null);
        let assumptions = manifest.get("assumptions").cloned().unwrap_or(J::Null);
        let dependencies = manifest.get("dependencies").cloned().unwrap_or(J::Null);
        self.validate_declarations(
            &manifest_layers,
            &assumptions,
            &dependencies,
            &layer_contents,
        )?;
        let sidecar = self.load_transition(digest)?;
        Ok(LoadedSnapshot {
            manifest,
            layers,
            sidecar,
        })
    }

    fn replay(
        &self,
        digest: &str,
        cache: &mut BTreeMap<String, LoadedSnapshot>,
        stack: &mut BTreeSet<String>,
    ) -> SnapResult<LoadedSnapshot> {
        if let Some(cached) = cache.get(digest) {
            return Ok(cached.clone());
        }
        if stack.contains(digest) {
            return refusal("transition-cycle", digest);
        }
        let loaded = self.verify_loaded_snapshot(digest)?;
        let manifest = loaded.manifest.clone();
        let layers = loaded.layers.clone();
        let sidecar = loaded.sidecar.clone();
        stack.insert(digest.to_string());
        let outcome: SnapResult<()> = (|| {
            let kind = sidecar.get("kind").and_then(J::as_str).unwrap_or("");
            match kind {
                "create" => {
                    require(
                        matches!(manifest.get("parent"), Some(J::Null)),
                        "transition-parent-mismatch",
                        "",
                    )?;
                    require(
                        j_sha(&manifest) == digest,
                        "snapshot-canonical-hash-mismatch",
                        "",
                    )?;
                    let witness_state = manifest
                        .get("creation")
                        .and_then(|c| c.get("witness"))
                        .and_then(|w| w.get("state_digest"))
                        .cloned()
                        .unwrap_or(J::Null);
                    let computed = initial_state_digest(
                        &layers,
                        manifest.get("assumptions").unwrap_or(&J::Null),
                        manifest.get("dependencies").unwrap_or(&J::Null),
                    )?;
                    require(
                        py_eq(&witness_state, &j_str(computed)),
                        "creation-state-digest-mismatch",
                        "",
                    )?;
                }
                "branch" => {
                    let inputs = sidecar.get("inputs").and_then(as_arr).unwrap_or(&[]);
                    let parent = inputs[0].as_str().unwrap_or("").to_string();
                    require(
                        manifest.get("parent").and_then(J::as_str) == Some(parent.as_str())
                            && sidecar.get("before").and_then(J::as_str) == Some(parent.as_str()),
                        "branch-parent-mismatch",
                        "",
                    )?;
                    let parent_loaded = self.replay(&parent, cache, stack)?;
                    let parent_manifest = parent_loaded.manifest;
                    for field in [
                        "semantic_context",
                        "knowledge_policy",
                        "tier_scope",
                        "creation",
                    ] {
                        require(
                            py_eq(
                                manifest.get(field).unwrap_or(&J::Null),
                                parent_manifest.get(field).unwrap_or(&J::Null),
                            ),
                            "branch-inherited-field-mismatch",
                            field,
                        )?;
                    }
                    let mut expected_layer_map: BTreeMap<String, J> = BTreeMap::new();
                    for name in &self.layers {
                        let value = parent_manifest
                            .get("layers")
                            .and_then(|l| l.get(name))
                            .cloned()
                            .unwrap_or(J::Null);
                        expected_layer_map.insert(name.clone(), value);
                    }
                    let replaced = sidecar
                        .get("layer_replaced")
                        .cloned()
                        .unwrap_or_else(|| j_obj(vec![]));
                    for (name, new_digest) in replaced.as_obj().unwrap_or(&[]) {
                        let new_digest = new_digest.as_str().unwrap_or("");
                        let (_content, raw) = self.load_layer_by_digest(new_digest, Some(name))?;
                        expected_layer_map.insert(name.clone(), self.layer_ref(new_digest, &raw));
                    }
                    let expected_layers = J::Obj(
                        expected_layer_map
                            .iter()
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect(),
                    );
                    require(
                        py_eq(manifest.get("layers").unwrap_or(&J::Null), &expected_layers),
                        "branch-layer-mismatch",
                        "",
                    )?;
                    let expected = self.make_manifest(
                        Some(&parent),
                        &expected_layers,
                        parent_manifest.get("semantic_context").unwrap_or(&J::Null),
                        parent_manifest.get("knowledge_policy").unwrap_or(&J::Null),
                        parent_manifest.get("tier_scope").unwrap_or(&J::Null),
                        &normalize_assumptions(sidecar.get("assumptions").unwrap_or(&J::Null))?,
                        &normalize_dependencies(sidecar.get("dependencies").unwrap_or(&J::Null))?,
                        parent_manifest.get("creation").unwrap_or(&J::Null),
                    );
                    let expected_declarations_layers: BTreeMap<String, J> = layers
                        .as_obj()
                        .unwrap_or(&[])
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    self.validate_declarations(
                        expected.get("layers").unwrap_or(&J::Null),
                        expected.get("assumptions").unwrap_or(&J::Null),
                        expected.get("dependencies").unwrap_or(&J::Null),
                        &expected_declarations_layers,
                    )?;
                    require(
                        py_eq(&expected, &manifest) && j_sha(&expected) == digest,
                        "branch-replay-mismatch",
                        "",
                    )?;
                }
                "rollback" => {
                    let inputs = sidecar.get("inputs").and_then(as_arr).unwrap_or(&[]);
                    let current = inputs[0].as_str().unwrap_or("").to_string();
                    let ancestor = inputs[1].as_str().unwrap_or("").to_string();
                    require(
                        manifest.get("parent").and_then(J::as_str) == Some(current.as_str())
                            && sidecar.get("before").and_then(J::as_str) == Some(current.as_str()),
                        "rollback-parent-mismatch",
                        "",
                    )?;
                    let current_loaded = self.replay(&current, cache, stack)?;
                    let ancestor_loaded = self.replay(&ancestor, cache, stack)?;
                    let current_manifest = current_loaded.manifest;
                    let ancestor_manifest = ancestor_loaded.manifest;
                    require(
                        self.is_ancestor_from_cache(&current, &ancestor, cache)?,
                        "rollback-not-ancestor",
                        "",
                    )?;
                    require(
                        py_eq(
                            manifest.get("creation").unwrap_or(&J::Null),
                            current_manifest.get("creation").unwrap_or(&J::Null),
                        ),
                        "rollback-inherited-field-mismatch",
                        "",
                    )?;
                    for field in ["semantic_context", "knowledge_policy", "tier_scope"] {
                        require(
                            py_eq(
                                manifest.get(field).unwrap_or(&J::Null),
                                current_manifest.get(field).unwrap_or(&J::Null),
                            ),
                            "rollback-inherited-field-mismatch",
                            field,
                        )?;
                    }
                    let mut expected_layer_map: BTreeMap<String, J> = BTreeMap::new();
                    for name in &self.layers {
                        let value = ancestor_manifest
                            .get("layers")
                            .and_then(|l| l.get(name))
                            .cloned()
                            .unwrap_or(J::Null);
                        expected_layer_map.insert(name.clone(), value);
                    }
                    let expected_layers = J::Obj(
                        expected_layer_map
                            .iter()
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect(),
                    );
                    require(
                        py_eq(manifest.get("layers").unwrap_or(&J::Null), &expected_layers),
                        "rollback-layer-mismatch",
                        "",
                    )?;
                    let sidecar_assumptions =
                        normalize_assumptions(sidecar.get("assumptions").unwrap_or(&J::Null))?;
                    let sidecar_dependencies =
                        normalize_dependencies(sidecar.get("dependencies").unwrap_or(&J::Null))?;
                    require(
                        sidecar.get("ancestor").and_then(J::as_str) == Some(ancestor.as_str())
                            && py_eq(
                                &sidecar_assumptions,
                                ancestor_manifest.get("assumptions").unwrap_or(&J::Null),
                            )
                            && py_eq(
                                &sidecar_dependencies,
                                ancestor_manifest.get("dependencies").unwrap_or(&J::Null),
                            ),
                        "rollback-declaration-mismatch",
                        "",
                    )?;
                    let expected = self.make_manifest(
                        Some(&current),
                        &expected_layers,
                        current_manifest.get("semantic_context").unwrap_or(&J::Null),
                        current_manifest.get("knowledge_policy").unwrap_or(&J::Null),
                        current_manifest.get("tier_scope").unwrap_or(&J::Null),
                        ancestor_manifest.get("assumptions").unwrap_or(&J::Null),
                        ancestor_manifest.get("dependencies").unwrap_or(&J::Null),
                        current_manifest.get("creation").unwrap_or(&J::Null),
                    );
                    require(
                        py_eq(&expected, &manifest) && j_sha(&expected) == digest,
                        "rollback-replay-mismatch",
                        "",
                    )?;
                }
                _ => {
                    let inputs = sidecar.get("inputs").and_then(as_arr).unwrap_or(&[]);
                    let base = inputs[0].as_str().unwrap_or("").to_string();
                    let left = inputs[1].as_str().unwrap_or("").to_string();
                    let right = inputs[2].as_str().unwrap_or("").to_string();
                    require(
                        manifest.get("parent").and_then(J::as_str) == Some(left.as_str())
                            && sidecar.get("before").and_then(J::as_str) == Some(left.as_str()),
                        "merge-parent-mismatch",
                        "",
                    )?;
                    let base_loaded = self.replay(&base, cache, stack)?;
                    let left_loaded = self.replay(&left, cache, stack)?;
                    let right_loaded = self.replay(&right, cache, stack)?;
                    require(
                        self.is_ancestor_from_cache(&left, &base, cache)?
                            && self.is_ancestor_from_cache(&right, &base, cache)?,
                        "merge-base-not-ancestor",
                        "",
                    )?;
                    let (expected, _merged_layers) = self.merge_states(
                        &base,
                        &base_loaded.manifest,
                        &base_loaded.layers,
                        &left,
                        &left_loaded.manifest,
                        &left_loaded.layers,
                        &right,
                        &right_loaded.manifest,
                        &right_loaded.layers,
                    )?;
                    require(
                        py_eq(&expected, &manifest) && j_sha(&expected) == digest,
                        "merge-replay-mismatch",
                        "",
                    )?;
                }
            }
            Ok(())
        })();
        stack.remove(digest);
        outcome?;
        let cached = LoadedSnapshot {
            manifest,
            layers,
            sidecar,
        };
        cache.insert(digest.to_string(), cached.clone());
        Ok(cached)
    }

    fn is_ancestor_from_cache(
        &self,
        descendant: &str,
        ancestor: &str,
        cache: &BTreeMap<String, LoadedSnapshot>,
    ) -> SnapResult<bool> {
        let mut current = Some(descendant.to_string());
        let mut seen: BTreeSet<String> = BTreeSet::new();
        while let Some(node) = current {
            if node == ancestor {
                return Ok(true);
            }
            if seen.contains(&node) {
                return refusal("ancestry-cycle", node);
            }
            seen.insert(node.clone());
            let manifest = if let Some(loaded) = cache.get(&node) {
                loaded.manifest.clone()
            } else {
                self.load_snapshot_manifest(&node)?
            };
            current = manifest
                .get("parent")
                .and_then(J::as_str)
                .map(|s| s.to_string());
        }
        Ok(false)
    }

    fn is_ancestor_explicit(&self, descendant: &str, ancestor: &str) -> SnapResult<bool> {
        let mut current = Some(descendant.to_string());
        let mut seen: BTreeSet<String> = BTreeSet::new();
        while let Some(node) = current {
            if node == ancestor {
                return Ok(true);
            }
            if seen.contains(&node) {
                return refusal("ancestry-cycle", node);
            }
            seen.insert(node.clone());
            let manifest = self.load_snapshot_manifest(&node)?;
            current = manifest
                .get("parent")
                .and_then(J::as_str)
                .map(|s| s.to_string());
        }
        Ok(false)
    }

    pub fn verify_snapshot(&self, digest: &str) -> SnapResult<J> {
        let mut cache: BTreeMap<String, LoadedSnapshot> = BTreeMap::new();
        let mut stack: BTreeSet<String> = BTreeSet::new();
        let loaded = self.replay(digest, &mut cache, &mut stack)?;
        require(
            j_sha(&loaded.manifest) == digest,
            "snapshot-canonical-hash-mismatch",
            "",
        )?;
        let creation = loaded.manifest.get("creation").cloned().unwrap_or(J::Null);
        self.validate_witness(creation.get("witness").unwrap_or(&J::Null))?;
        Ok(j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("manifest", loaded.manifest),
            ("layers", loaded.layers),
            ("sidecar", loaded.sidecar),
            ("chain_length", J::Int(cache.len() as i64)),
        ]))
    }

    pub fn deterministic_replay(&self, digest: &str) -> SnapResult<J> {
        let mut cache: BTreeMap<String, LoadedSnapshot> = BTreeMap::new();
        let mut stack: BTreeSet<String> = BTreeSet::new();
        let loaded = self.replay(digest, &mut cache, &mut stack)?;
        let replayed: Vec<String> = cache.keys().cloned().collect();
        Ok(j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("manifest", loaded.manifest),
            ("layers", loaded.layers),
            ("sidecar", loaded.sidecar),
            ("replayed_snapshots", j_string_array(&replayed)),
        ]))
    }

    // -- diff ---------------------------------------------------------------

    fn diff_values(&self, left: &J, right: &J, path: &str) -> Vec<J> {
        if py_eq(left, right) {
            return Vec::new();
        }
        if let (J::Obj(_), J::Obj(_)) = (left, right) {
            let mut keys: BTreeSet<String> = BTreeSet::new();
            for key in sorted_keys(left) {
                keys.insert(key);
            }
            for key in sorted_keys(right) {
                keys.insert(key);
            }
            let mut out = Vec::new();
            for key in keys {
                let child_path = format!("{path}.{key}");
                match (left.get(&key), right.get(&key)) {
                    (None, Some(_)) => out.push(j_obj(vec![
                        ("path", j_str(child_path)),
                        ("kind", j_str("added")),
                    ])),
                    (Some(_), None) => out.push(j_obj(vec![
                        ("path", j_str(child_path)),
                        ("kind", j_str("removed")),
                    ])),
                    (Some(l), Some(r)) => {
                        out.extend(self.diff_values(l, r, &child_path));
                    }
                    (None, None) => {}
                }
            }
            return out;
        }
        vec![j_obj(vec![
            ("path", j_str(path)),
            ("kind", j_str("changed")),
        ])]
    }

    pub fn diff(&self, left_digest: &str, right_digest: &str) -> SnapResult<J> {
        let left = self.verify_snapshot(left_digest)?;
        let right = self.verify_snapshot(right_digest)?;
        let lm = left.get("manifest").cloned().unwrap_or(J::Null);
        let rm = right.get("manifest").cloned().unwrap_or(J::Null);
        let mut layer_diffs: Vec<(String, J)> = Vec::new();
        let mut changed_layers: Vec<String> = Vec::new();
        let left_layers = left.get("layers").cloned().unwrap_or(J::Null);
        let right_layers = right.get("layers").cloned().unwrap_or(J::Null);
        for name in &self.layers {
            let left_digest_layer = lm
                .get("layers")
                .and_then(|l| l.get(name))
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            let right_digest_layer = rm
                .get("layers")
                .and_then(|l| l.get(name))
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            if py_eq(&left_digest_layer, &right_digest_layer) {
                layer_diffs.push((
                    name.clone(),
                    j_obj(vec![
                        ("status", j_str("same")),
                        ("digest", left_digest_layer),
                    ]),
                ));
            } else {
                changed_layers.push(name.clone());
                let changes = self.diff_values(
                    left_layers.get(name).unwrap_or(&J::Null),
                    right_layers.get(name).unwrap_or(&J::Null),
                    name,
                );
                layer_diffs.push((
                    name.clone(),
                    j_obj(vec![
                        ("status", j_str("changed")),
                        ("left_digest", left_digest_layer),
                        ("right_digest", right_digest_layer),
                        ("changes", J::Arr(changes)),
                    ]),
                ));
            }
        }
        let metadata_equal = j_obj(vec![
            (
                "semantic_context",
                J::Bool(py_eq(
                    lm.get("semantic_context").unwrap_or(&J::Null),
                    rm.get("semantic_context").unwrap_or(&J::Null),
                )),
            ),
            (
                "knowledge_policy",
                J::Bool(py_eq(
                    lm.get("knowledge_policy").unwrap_or(&J::Null),
                    rm.get("knowledge_policy").unwrap_or(&J::Null),
                )),
            ),
            (
                "tier_scope",
                J::Bool(py_eq(
                    lm.get("tier_scope").unwrap_or(&J::Null),
                    rm.get("tier_scope").unwrap_or(&J::Null),
                )),
            ),
            (
                "creation",
                J::Bool(py_eq(
                    lm.get("creation").unwrap_or(&J::Null),
                    rm.get("creation").unwrap_or(&J::Null),
                )),
            ),
        ]);
        let assumptions = j_obj(vec![
            ("left", lm.get("assumptions").cloned().unwrap_or(J::Null)),
            ("right", rm.get("assumptions").cloned().unwrap_or(J::Null)),
            (
                "equal",
                J::Bool(py_eq(
                    lm.get("assumptions").unwrap_or(&J::Null),
                    rm.get("assumptions").unwrap_or(&J::Null),
                )),
            ),
        ]);
        let dependencies = j_obj(vec![
            ("left", lm.get("dependencies").cloned().unwrap_or(J::Null)),
            ("right", rm.get("dependencies").cloned().unwrap_or(J::Null)),
            (
                "equal",
                J::Bool(py_eq(
                    lm.get("dependencies").unwrap_or(&J::Null),
                    rm.get("dependencies").unwrap_or(&J::Null),
                )),
            ),
        ]);
        Ok(j_obj(vec![
            ("left", j_str(left_digest)),
            ("right", j_str(right_digest)),
            ("metadata_equal", metadata_equal),
            ("assumptions", assumptions),
            ("dependencies", dependencies),
            ("layers", J::Obj(layer_diffs)),
            ("changed_layers", j_string_array(&changed_layers)),
        ]))
    }

    // -- state fingerprint / firing control ---------------------------------

    pub fn state_record(&self, digest: &str, manifest: &J, layers: &J) -> J {
        let mut layer_digests = Vec::new();
        let mut layer_content_digests = Vec::new();
        for name in &self.layers {
            let digest_value = manifest
                .get("layers")
                .and_then(|l| l.get(name))
                .and_then(|r| r.get("digest"))
                .cloned()
                .unwrap_or(J::Null);
            layer_digests.push((name.clone(), digest_value));
            let content = layers.get(name).cloned().unwrap_or(J::Null);
            layer_content_digests.push((name.clone(), J::Str(j_sha(&content))));
        }
        j_obj(vec![
            ("snapshot_digest", j_str(digest)),
            ("layer_digests", J::Obj(layer_digests)),
            ("layer_content_digests", J::Obj(layer_content_digests)),
            (
                "semantic_context",
                manifest.get("semantic_context").cloned().unwrap_or(J::Null),
            ),
            (
                "knowledge_policy",
                manifest.get("knowledge_policy").cloned().unwrap_or(J::Null),
            ),
            (
                "kernel_fingerprint",
                manifest
                    .get("creation")
                    .and_then(|c| c.get("kernel_fingerprint"))
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            (
                "assumptions",
                manifest.get("assumptions").cloned().unwrap_or(J::Null),
            ),
            (
                "dependencies",
                manifest.get("dependencies").cloned().unwrap_or(J::Null),
            ),
        ])
    }

    pub fn state_digest(&self, digest: &str, manifest: &J, layers: &J) -> String {
        j_sha(&self.state_record(digest, manifest, layers))
    }

    pub fn cold_replay_state(&self, digest: &str) -> SnapResult<J> {
        let replayed = self.deterministic_replay(digest)?;
        Ok(self.state_record(
            digest,
            replayed.get("manifest").unwrap_or(&J::Null),
            replayed.get("layers").unwrap_or(&J::Null),
        ))
    }

    fn store_fingerprint(&self) -> String {
        if let Some(hook) = self.fingerprint_hook.borrow().as_ref() {
            return hook();
        }
        let mut entries: Vec<J> = Vec::new();
        for directory in [
            self.objects_dir(),
            self.snapshots_dir(),
            self.transitions_dir(),
        ] {
            if !directory.is_dir() {
                continue;
            }
            let mut paths: Vec<PathBuf> = match fs::read_dir(&directory) {
                Ok(entries) => entries
                    .filter_map(|entry| entry.ok().map(|e| e.path()))
                    .collect(),
                Err(_) => continue,
            };
            paths.sort_by(|a, b| {
                a.file_name()
                    .unwrap_or_default()
                    .cmp(b.file_name().unwrap_or_default())
            });
            for path in paths {
                let is_file = fs::symlink_metadata(&path)
                    .map(|m| m.file_type().is_file())
                    .unwrap_or(false);
                let is_symlink = fs::symlink_metadata(&path)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false);
                if is_file && !is_symlink {
                    let rel = path
                        .strip_prefix(&self.root)
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|_| path.display().to_string());
                    let digest = sha256::hex_file(&path).unwrap_or_default();
                    entries.push(J::Arr(vec![j_str(rel), j_str(digest)]));
                }
            }
        }
        j_sha(&J::Arr(entries))
    }

    /// Test-only hook equivalent to the Python prototype's `_store_fingerprint`
    /// monkeypatch; used to exercise the parent-state-mutated refusal.
    #[doc(hidden)]
    pub fn set_store_fingerprint_hook_for_test(&self, hook: impl Fn() -> String + 'static) {
        *self.fingerprint_hook.borrow_mut() = Some(Box::new(hook));
    }

    /// Remove the test-only store-fingerprint hook.
    #[doc(hidden)]
    pub fn clear_store_fingerprint_hook_for_test(&self) {
        *self.fingerprint_hook.borrow_mut() = None;
    }

    // -- restore ------------------------------------------------------------

    fn frozen_paths(&self, isolation: &J) -> SnapResult<Vec<PathBuf>> {
        let mut paths: Vec<PathBuf> = Vec::new();
        match isolation.get("frozen_image_paths") {
            None | Some(J::Null) => {}
            Some(J::Arr(items)) => {
                for item in items {
                    match item {
                        J::Str(text) => paths.push(PathBuf::from(text)),
                        other => paths.push(PathBuf::from(other.py_str())),
                    }
                }
            }
            Some(_) => return refusal("isolation-schema", "frozen_image_paths"),
        }
        paths.push(self.repo_root.join(".bench").join("sealed-clean"));
        Ok(paths)
    }

    fn check_restore_isolation(&self, isolation: &J, _worker_id: Option<&str>) -> SnapResult<J> {
        let iso_policy = self
            .policy
            .get("isolation")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        let require_clean = match iso_policy.get("require_clean_env") {
            Some(value) => truthy(value),
            None => true,
        };
        let mut summary = vec![("env_checked".to_string(), J::Bool(require_clean))];
        if require_clean {
            let env: Vec<(String, String)> = match isolation.get("env") {
                None | Some(J::Null) => std::env::vars().collect(),
                Some(J::Obj(members)) => members
                    .iter()
                    .map(|(key, value)| (key.clone(), value.py_str()))
                    .collect(),
                Some(_) => return refusal("isolation-schema", "env"),
            };
            let prohibited_vars: Vec<String> = string_list(iso_policy.get("prohibited_env_vars"));
            check_environment(&env, &prohibited_vars, &self.prohibited.tokens)?;
            summary.push(("environment".to_string(), j_str("clean")));
        }
        let inherited_fds = isolation
            .get("inherited_fds")
            .filter(|value| !matches!(value, J::Null));
        if let Some(value) = inherited_fds {
            let items = match value {
                J::Arr(items) => items,
                _ => return refusal("isolation-schema", "inherited_fds"),
            };
            let mut fds: Vec<i64> = Vec::new();
            for item in items {
                if !is_python_int(item) {
                    return refusal("bad-fd-value", item.py_str());
                }
                match int_as_i64(item) {
                    Some(fd) => fds.push(fd),
                    None => return refusal("bad-fd-value", item.py_str()),
                }
            }
            check_open_fd_set(&fds, &[0, 1, 2])?;
            let mut sorted = fds;
            sorted.sort();
            summary.push(("inherited_fds".to_string(), j_int_array(&sorted)));
            summary.push(("inherited_fds_check".to_string(), j_str("passed")));
        } else if matches!(isolation.get("check_open_fds"), Some(J::Bool(true))) {
            let fds = detect_open_fds();
            check_open_fd_set(&fds, &[0, 1, 2])?;
            summary.push(("inherited_fds".to_string(), j_int_array(&fds)));
            summary.push(("inherited_fds_check".to_string(), j_str("passed")));
        } else {
            summary.push(("inherited_fds_check".to_string(), j_str("not-requested")));
        }
        Ok(J::Obj(summary))
    }

    pub fn restore(&self, request: RestoreRequest<'_>) -> SnapResult<J> {
        let RestoreRequest {
            snapshot_digest,
            current_kernel_fingerprint,
            semantic_context,
            knowledge_policy,
            tier,
            trusted_run_id,
            task_id,
            worker_id,
            isolation,
            mut firing_control,
            mut obligation,
            write_verdict,
            cold_replay,
        } = request;
        let isolation_obj = isolation.cloned().unwrap_or_else(|| j_obj(vec![]));
        let isolation = if matches!(isolation_obj, J::Obj(_)) {
            isolation_obj
        } else {
            j_obj(vec![])
        };
        let tier_policy = self
            .policy
            .get("tier_policy")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        require(
            tier_policy.get(tier).is_some(),
            "tier-unknown",
            tier.to_string(),
        )?;
        let tier_spec = tier_policy.get(tier).cloned().unwrap_or(J::Null);
        if let Some(digest_value) = snapshot_digest {
            require_hex64(
                Some(&J::Str(digest_value.to_string())),
                "snapshot-digest",
                "missing snapshot (cold replay must be explicit)",
            )?;
            if let Some(control) = firing_control.as_ref() {
                if control.failed_closed {
                    return refusal("firing-control-failed-closed", "");
                }
            }
            let snapshot_digest = digest_value;
            let semantic_context_v = self.validate_semantic_context(semantic_context)?;
            let knowledge_policy_v = self.validate_knowledge_policy(knowledge_policy)?;
            let fingerprint_v = validate_fingerprint(current_kernel_fingerprint)?;
            let mut iso_summary = self.check_restore_isolation(&isolation, worker_id)?;
            let frozen_paths = self.frozen_paths(&isolation)?;
            let store_before = self.store_fingerprint();
            let mut scratch: Option<PathBuf> = None;
            let outcome: SnapResult<J> = (|| {
                if let Some(value) = isolation.get("scratch_dir") {
                    if !matches!(value, J::Null) {
                        let candidate = PathBuf::from(value.py_str());
                        validate_scratch_dir(&candidate, worker_id, &frozen_paths)?;
                        let resolved = resolve_path(&candidate).display().to_string();
                        let (active, owners) = scratch_state();
                        active.lock().unwrap().insert(resolved.clone());
                        owners
                            .lock()
                            .unwrap()
                            .insert(resolved, default_worker_label(worker_id));
                        scratch = Some(candidate);
                        if let J::Obj(members) = &mut iso_summary {
                            members.push(("scratch".to_string(), j_str("caller-fresh-0700")));
                        }
                    }
                }
                if scratch.is_none() {
                    let parent = match isolation.get("scratch_parent") {
                        Some(J::Str(text)) => PathBuf::from(text),
                        Some(J::Null) | None => std::env::temp_dir(),
                        Some(other) => PathBuf::from(other.py_str()),
                    };
                    let created = create_fresh_scratch(&parent, worker_id, &frozen_paths)?;
                    if let J::Obj(members) = &mut iso_summary {
                        members.push(("scratch".to_string(), j_str("created-fresh-0700")));
                    }
                    scratch = Some(created);
                }
                let verified = self.verify_snapshot(snapshot_digest)?;
                let manifest = verified.get("manifest").cloned().unwrap_or(J::Null);
                let layers = verified.get("layers").cloned().unwrap_or(J::Null);
                let tier_scope = manifest.get("tier_scope").cloned().unwrap_or(J::Null);
                require(
                    tier_scope.get("tier").and_then(J::as_str) == Some(tier),
                    "tier-mismatch",
                    format!(
                        "snapshot={} current={tier}",
                        tier_scope
                            .get("tier")
                            .map(J::py_str)
                            .unwrap_or_else(|| "None".to_string())
                    ),
                )?;
                let manifest_semantic = manifest.get("semantic_context").unwrap_or(&J::Null);
                require(
                    py_eq(manifest_semantic, &semantic_context_v),
                    "semantic-context-mismatch",
                    canonical_json(manifest_semantic),
                )?;
                let manifest_knowledge = manifest.get("knowledge_policy").unwrap_or(&J::Null);
                require(
                    py_eq(manifest_knowledge, &knowledge_policy_v),
                    "knowledge-policy-mismatch",
                    canonical_json(manifest_knowledge),
                )?;
                let snapshot_task = tier_scope.get("task_id").filter(|value| truthy(value));
                match snapshot_task {
                    Some(value) => {
                        let snapshot_task = value.as_str().unwrap_or("");
                        require(
                            task_id == Some(snapshot_task),
                            "cross-task-restore-refused",
                            format!(
                                "snapshot={snapshot_task} current={}",
                                task_id.unwrap_or("None")
                            ),
                        )?;
                    }
                    None => {
                        if let Some(current_task) = task_id {
                            return refusal(
                                "cross-task-restore-refused",
                                format!("snapshot=None current={current_task}"),
                            );
                        }
                    }
                }
                let snapshot_worker = tier_scope.get("worker_id").filter(|value| truthy(value));
                match snapshot_worker {
                    Some(value) => {
                        let snapshot_worker = value.as_str().unwrap_or("");
                        require(
                            worker_id == Some(snapshot_worker),
                            "cross-worker-restore-refused",
                            format!(
                                "snapshot={snapshot_worker} current={}",
                                worker_id.unwrap_or("None")
                            ),
                        )?;
                    }
                    None => {
                        if let Some(current_worker) = worker_id {
                            return refusal(
                                "cross-worker-restore-refused",
                                format!("snapshot=None current={current_worker}"),
                            );
                        }
                    }
                }
                if matches!(
                    tier_spec.get("require_same_trusted_run"),
                    Some(J::Bool(true))
                ) {
                    require(
                        tier_scope.get("store_scope").and_then(J::as_str)
                            == Some("ephemeral-same-run"),
                        "persisted-earlier-run-snapshot-refused",
                        tier_scope
                            .get("store_scope")
                            .map(J::py_str)
                            .unwrap_or_else(|| "None".to_string()),
                    )?;
                    require(
                        matches!(trusted_run_id, Some(value) if !value.is_empty()),
                        "earlier-run-snapshot-refused",
                        "current trusted_run_id missing",
                    )?;
                    let snapshot_trusted = tier_scope.get("trusted_run_id");
                    require(
                        snapshot_trusted.and_then(J::as_str) == trusted_run_id,
                        "earlier-run-snapshot-refused",
                        format!(
                            "snapshot={} current={}",
                            snapshot_trusted
                                .map(J::py_str)
                                .unwrap_or_else(|| "None".to_string()),
                            trusted_run_id.unwrap_or("None")
                        ),
                    )?;
                } else if let Some(snapshot_trusted) = tier_scope.get("trusted_run_id") {
                    if !matches!(snapshot_trusted, J::Null) {
                        require(
                            snapshot_trusted.as_str() == trusted_run_id,
                            "earlier-run-snapshot-refused",
                            format!(
                                "snapshot={} current={}",
                                snapshot_trusted.py_str(),
                                trusted_run_id.unwrap_or("None")
                            ),
                        )?;
                    }
                }
                let stored_fp = manifest
                    .get("creation")
                    .and_then(|c| c.get("kernel_fingerprint"))
                    .cloned()
                    .unwrap_or(J::Null);
                require(
                    py_eq(&stored_fp, &fingerprint_v),
                    "kernel-fingerprint-mismatch",
                    format!(
                        "stored={} current={}",
                        fingerprint_digest(&stored_fp)?,
                        fingerprint_digest(&fingerprint_v)?
                    ),
                )?;
                let store_after = self.store_fingerprint();
                require(
                    store_before == store_after,
                    "parent-state-mutated",
                    format!("before={store_before} after={store_after}"),
                )?;
                let mut layer_digest_obj = Vec::new();
                for name in &self.layers {
                    let value = manifest
                        .get("layers")
                        .and_then(|l| l.get(name))
                        .and_then(|r| r.get("digest"))
                        .cloned()
                        .unwrap_or(J::Null);
                    layer_digest_obj.push((name.clone(), value));
                }
                let state_digest = self.state_digest(snapshot_digest, &manifest, &layers);
                let creation = manifest.get("creation").cloned().unwrap_or(J::Null);
                let verdict = j_obj(vec![
                    ("schema", j_str(VERDICT_SCHEMA)),
                    ("status", j_str("restored")),
                    ("snapshot_digest", j_str(snapshot_digest)),
                    ("tier", j_str(tier)),
                    ("trusted_run_id", j_opt_str(trusted_run_id)),
                    ("task_id", j_opt_str(task_id)),
                    ("worker_id", j_opt_str(worker_id)),
                    ("semantic_context", semantic_context_v.clone()),
                    ("knowledge_policy", knowledge_policy_v.clone()),
                    ("layer_digests", J::Obj(layer_digest_obj)),
                    ("state_digest", j_str(state_digest)),
                    ("kernel_fingerprint", fingerprint_v.clone()),
                    (
                        "definitions_table_digest",
                        fingerprint_v
                            .get("definitions_table_digest")
                            .cloned()
                            .unwrap_or(J::Null),
                    ),
                    (
                        "kernel_fingerprint_verified_before_obligation",
                        J::Bool(true),
                    ),
                    ("firing_control", j_obj(vec![("fired", J::Bool(false))])),
                    ("isolation", iso_summary.clone()),
                    ("parent_state_unchanged", J::Bool(true)),
                    ("obligation_started", J::Bool(false)),
                    ("manifest_fingerprint", fingerprint_v.clone()),
                    (
                        "creation_source",
                        creation.get("source").cloned().unwrap_or(J::Null),
                    ),
                    (
                        "creation_witness_digest",
                        creation.get("witness_digest").cloned().unwrap_or(J::Null),
                    ),
                    (
                        "image_manifest_sha256",
                        creation.get("manifest_sha256").cloned().unwrap_or(J::Null),
                    ),
                    (
                        "image_freeze_digest",
                        creation
                            .get("image_freeze_digest")
                            .cloned()
                            .unwrap_or(J::Null),
                    ),
                    (
                        "build_inputs_digest",
                        creation
                            .get("build_inputs_digest")
                            .cloned()
                            .unwrap_or(J::Null),
                    ),
                ]);
                let mut verdict = verdict;
                if let Some(control) = firing_control.as_deref_mut() {
                    let report = control.check(self, snapshot_digest, &manifest, &layers, false)?;
                    verdict.insert("firing_control", report);
                }
                if let Some(callback) = obligation.as_deref_mut() {
                    verdict.insert("obligation_started", J::Bool(true));
                    callback(&verdict);
                }
                if let Some(out_path) = write_verdict {
                    write_verdict_file(out_path, &verdict)?;
                }
                Ok(verdict)
            })();
            if let Some(scratch_path) = scratch.take() {
                purge_scratch(&scratch_path, worker_id);
            }
            return outcome;
        }
        require(
            cold_replay,
            "cold-replay-required",
            "snapshot_digest is None",
        )?;
        let mut verdict = self.cold_replay_verdict(
            tier,
            semantic_context,
            knowledge_policy,
            current_kernel_fingerprint,
            task_id,
            worker_id,
        )?;
        if let Some(callback) = obligation.as_deref_mut() {
            verdict.insert("obligation_started", J::Bool(true));
            callback(&verdict);
        }
        if let Some(out_path) = write_verdict {
            write_verdict_file(out_path, &verdict)?;
        }
        Ok(verdict)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cold_replay_verdict(
        &self,
        tier: &str,
        semantic_context: &J,
        knowledge_policy: &J,
        current_kernel_fingerprint: &J,
        task_id: Option<&str>,
        worker_id: Option<&str>,
    ) -> SnapResult<J> {
        let tier_policy = self
            .policy
            .get("tier_policy")
            .cloned()
            .unwrap_or_else(|| j_obj(vec![]));
        require(
            tier_policy.get(tier).is_some(),
            "tier-unknown",
            tier.to_string(),
        )?;
        let tier_spec = tier_policy.get(tier).cloned().unwrap_or(J::Null);
        require(
            !is_none_like(tier_spec.get("cold_replay")),
            "cold-replay-unavailable",
            "",
        )?;
        let semantic_context_v = self.validate_semantic_context(semantic_context)?;
        let knowledge_policy_v = self.validate_knowledge_policy(knowledge_policy)?;
        require(
            py_eq(
                knowledge_policy_v.get("mode").unwrap_or(&J::Null),
                tier_spec.get("knowledge_policy_mode").unwrap_or(&J::Null),
            ),
            "knowledge-policy-mode-mismatch",
            format!(
                "tier={tier} mode={}",
                knowledge_policy_v
                    .get("mode")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string())
            ),
        )?;
        if matches!(
            tier_spec.get("require_same_trusted_run"),
            Some(J::Bool(true))
        ) {
            require(
                matches!(task_id, Some(value) if !value.is_empty()),
                "tier-scope-required",
                format!("{tier}.task_id"),
            )?;
            require(
                matches!(worker_id, Some(value) if !value.is_empty()),
                "tier-scope-required",
                format!("{tier}.worker_id"),
            )?;
        }
        let fingerprint_v = validate_fingerprint(current_kernel_fingerprint)?;
        Ok(j_obj(vec![
            ("schema", j_str(VERDICT_SCHEMA)),
            ("status", j_str("cold_replay")),
            ("tier", j_str(tier)),
            ("snapshot_digest", J::Null),
            ("task_id", j_opt_str(task_id)),
            ("worker_id", j_opt_str(worker_id)),
            ("semantic_context", semantic_context_v),
            ("knowledge_policy", knowledge_policy_v),
            ("kernel_fingerprint", fingerprint_v.clone()),
            (
                "definitions_table_digest",
                fingerprint_v
                    .get("definitions_table_digest")
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            (
                "kernel_fingerprint_verified_before_obligation",
                J::Bool(true),
            ),
            ("persisted_snapshot_used", J::Bool(false)),
            ("obligation_started", J::Bool(false)),
        ]))
    }
}

fn write_verdict_file(path: &Path, verdict: &J) -> SnapResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                SnapshotRefusal::new("io-error", format!("{}: {e}", parent.display()))
            })?;
        }
    }
    let mut text = canonical_json(verdict);
    text.push('\n');
    fs::write(path, text)
        .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", path.display())))
}

pub struct RestoreRequest<'a> {
    pub snapshot_digest: Option<&'a str>,
    pub current_kernel_fingerprint: &'a J,
    pub semantic_context: &'a J,
    pub knowledge_policy: &'a J,
    pub tier: &'a str,
    pub trusted_run_id: Option<&'a str>,
    pub task_id: Option<&'a str>,
    pub worker_id: Option<&'a str>,
    pub isolation: Option<&'a J>,
    pub firing_control: Option<&'a mut FiringControl>,
    pub obligation: Option<&'a mut dyn FnMut(&J)>,
    pub write_verdict: Option<&'a Path>,
    pub cold_replay: bool,
}

// ---------------------------------------------------------------------------
// Firing control
// ---------------------------------------------------------------------------

pub struct FiringControl {
    pub interval: Option<i64>,
    pub count: i64,
    pub failed_closed: bool,
    pub reports: Vec<J>,
    pub cold_provider: Option<Box<dyn Fn(&SnapshotStore, &str) -> SnapResult<J>>>,
}

impl FiringControl {
    pub fn new(interval: Option<i64>) -> Self {
        FiringControl {
            interval,
            count: 0,
            failed_closed: false,
            reports: Vec::new(),
            cold_provider: None,
        }
    }

    pub fn with_provider(
        interval: Option<i64>,
        provider: Box<dyn Fn(&SnapshotStore, &str) -> SnapResult<J>>,
    ) -> Self {
        FiringControl {
            interval,
            count: 0,
            failed_closed: false,
            reports: Vec::new(),
            cold_provider: Some(provider),
        }
    }

    fn effective_interval(&self, store: &SnapshotStore) -> SnapResult<i64> {
        if let Some(interval) = self.interval {
            require(interval >= 1, "firing-control-interval", "")?;
            return Ok(interval);
        }
        let value = store
            .policy
            .get("firing_control")
            .and_then(|fc| fc.get("period_restores"))
            .and_then(int_as_i64);
        match value {
            Some(interval) => Ok(interval),
            None => refusal("firing-control-interval", ""),
        }
    }

    pub fn check(
        &mut self,
        store: &SnapshotStore,
        digest: &str,
        manifest: &J,
        layers: &J,
        force: bool,
    ) -> SnapResult<J> {
        if self.failed_closed {
            return refusal("firing-control-failed-closed", "");
        }
        let interval = self.effective_interval(store)?;
        self.count += 1;
        let fired = force || (self.count % interval == 0);
        if !fired {
            return Ok(j_obj(vec![
                ("fired", J::Bool(false)),
                ("count", J::Int(self.count)),
                ("interval", J::Int(interval)),
            ]));
        }
        let restored_state = store.state_record(digest, manifest, layers);
        let restored_digest = j_sha(&restored_state);
        let cold_state = match &self.cold_provider {
            Some(provider) => match provider(store, digest) {
                Ok(state) => state,
                Err(error) => {
                    self.failed_closed = true;
                    return refusal(
                        "firing-control-cold-failed",
                        format!("{}: {}", error.reason, error.detail),
                    );
                }
            },
            None => match store.cold_replay_state(digest) {
                Ok(state) => state,
                Err(error) => {
                    self.failed_closed = true;
                    return refusal(
                        "firing-control-cold-failed",
                        format!("{}: {}", error.reason, error.detail),
                    );
                }
            },
        };
        if !matches!(cold_state, J::Obj(_)) {
            self.failed_closed = true;
            return refusal(
                "firing-control-mismatch",
                "cold provider returned non-object",
            );
        }
        let cold_digest = j_sha(&cold_state);
        let matched = py_eq(&restored_state, &cold_state);
        let report = j_obj(vec![
            ("fired", J::Bool(true)),
            ("count", J::Int(self.count)),
            ("interval", J::Int(interval)),
            ("match", J::Bool(matched)),
            ("restored_state_digest", j_str(restored_digest.clone())),
            ("cold_state_digest", j_str(cold_digest.clone())),
            ("fail_closed", J::Bool(true)),
        ]);
        self.reports.push(report.clone());
        if !matched {
            self.failed_closed = true;
            return refusal(
                "firing-control-mismatch",
                format!("restored={restored_digest} cold={cold_digest}"),
            );
        }
        Ok(report)
    }
}

// ---------------------------------------------------------------------------
// Demo fixtures, benchmark and CLI
// ---------------------------------------------------------------------------

pub fn demo_fingerprint() -> J {
    j_obj(vec![
        ("constants", J::Int(128)),
        ("axioms", J::Int(3)),
        ("definitions", J::Int(64)),
        (
            "constants_sha256",
            J::Str(sha256::hex(b"synthetic-prototype-constants-table")),
        ),
        (
            "axioms_sha256",
            J::Str(sha256::hex(b"synthetic-prototype-axioms-table")),
        ),
        (
            "definitions_table_digest",
            J::Str(sha256::hex(b"synthetic-prototype-definitions-table")),
        ),
    ])
}

pub fn demo_layers(fingerprint: &J, entries_per_layer: i64) -> J {
    let filler = |prefix: &str, count: i64| -> J {
        let mut entries = Vec::new();
        for index in 0..count {
            let key = format!("{prefix}_{index:04}");
            entries.push((
                key.clone(),
                j_obj(vec![
                    ("index", J::Int(index)),
                    ("value", j_str(format!("{prefix}-synthetic-{index}"))),
                    (
                        "digest",
                        J::Str(sha256::hex(format!("{prefix}:{index}").as_bytes())),
                    ),
                ]),
            ));
        }
        J::Obj(entries)
    };
    let foundation = j_obj(vec![
        ("kernel_fingerprint", fingerprint.clone()),
        (
            "type_operators",
            j_obj(vec![
                ("count", J::Int(24)),
                ("digest", J::Str(sha256::hex(b"synthetic-type-operators"))),
            ]),
        ),
        (
            "definitions",
            j_obj(vec![
                (
                    "count",
                    fingerprint.get("definitions").cloned().unwrap_or(J::Int(0)),
                ),
                (
                    "digest",
                    fingerprint
                        .get("definitions_table_digest")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
            ]),
        ),
    ]);
    let mut layers = Vec::new();
    for name in EXPECTED_LAYERS {
        let entries = if name == "foundational" {
            foundation.clone()
        } else {
            filler(&name.replace('-', "_"), entries_per_layer)
        };
        layers.push((
            name.to_string(),
            j_obj(vec![
                ("schema", j_str(LAYER_SCHEMA)),
                ("layer", j_str(name)),
                ("entries", entries),
                (
                    "requires",
                    j_obj(vec![
                        ("assumptions", J::Arr(Vec::new())),
                        ("dependencies", J::Arr(Vec::new())),
                    ]),
                ),
            ]),
        ));
    }
    J::Obj(layers)
}

pub fn demo_semantic_context() -> J {
    j_obj(vec![
        ("id", j_str("x25-arm-synthetic-v1")),
        (
            "digest",
            J::Str(sha256::hex(b"synthetic-arm-semantic-context")),
        ),
    ])
}

pub fn demo_knowledge_policy_development() -> J {
    j_obj(vec![
        ("mode", j_str("development")),
        (
            "policy_digest",
            J::Str(sha256::hex(b"synthetic-development-knowledge-policy")),
        ),
    ])
}

pub fn demo_knowledge_policy_sealed() -> J {
    j_obj(vec![
        ("mode", j_str("sealed")),
        (
            "policy_digest",
            J::Str(sha256::hex(b"synthetic-sealed-knowledge-policy")),
        ),
    ])
}

pub fn demo_assumptions_and_dependencies() -> (J, J) {
    let assumptions = J::Arr(vec![
        assumption_entry(
            "kernel_fingerprint_binding",
            &j_obj(vec![("foundational", j_str("pinned"))]),
        ),
        assumption_entry(
            "approved_image_freeze",
            &j_obj(vec![("freeze", j_str("pinned"))]),
        ),
    ]);
    let dependencies = J::Arr(vec![
        dependency_entry(
            "approved-sealed-clean-image",
            &j_obj(vec![("manifest", j_str("pinned"))]),
        ),
        dependency_entry(
            "deterministic-replay-rule",
            &j_obj(vec![("rule", j_str("create-root/v1"))]),
        ),
    ]);
    (assumptions, dependencies)
}

pub struct DemoWitnessOptions<'a> {
    pub layers: Option<&'a J>,
    pub fingerprint: Option<&'a J>,
    pub entries_per_layer: i64,
    pub assumptions: Option<&'a J>,
    pub dependencies: Option<&'a J>,
}

pub fn demo_witness(
    store: &SnapshotStore,
    arch: &str,
    options: DemoWitnessOptions<'_>,
) -> SnapResult<(J, J)> {
    let pins = store.image_pins(arch)?;
    let fp = options
        .fingerprint
        .cloned()
        .unwrap_or_else(demo_fingerprint);
    let layers_owned;
    let layers: &J = match options.layers {
        Some(layers) => layers,
        None => {
            layers_owned = demo_layers(&fp, options.entries_per_layer);
            &layers_owned
        }
    };
    let defaults = if options.assumptions.is_none() || options.dependencies.is_none() {
        Some(demo_assumptions_and_dependencies())
    } else {
        None
    };
    let assumptions_owned;
    let assumptions: &J = match options.assumptions {
        Some(values) => values,
        None => {
            assumptions_owned = defaults.as_ref().unwrap().0.clone();
            &assumptions_owned
        }
    };
    let dependencies_owned;
    let dependencies: &J = match options.dependencies {
        Some(values) => values,
        None => {
            dependencies_owned = defaults.as_ref().unwrap().1.clone();
            &dependencies_owned
        }
    };
    let state_digest = initial_state_digest(layers, assumptions, dependencies)?;
    let build_inputs = pins.get("build_inputs").cloned().unwrap_or(J::Null);
    let witness = j_obj(vec![
        ("protocol", j_str(WITNESS_PROTOCOL)),
        ("version", J::Int(WITNESS_VERSION)),
        ("source", j_str("kernel_replay")),
        ("arch", j_str(arch)),
        (
            "manifest_sha256",
            pins.get("manifest_sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "image_freeze_digest",
            pins.get("image_freeze_digest").cloned().unwrap_or(J::Null),
        ),
        (
            "build_inputs_digest",
            pins.get("build_inputs_digest").cloned().unwrap_or(J::Null),
        ),
        ("build_inputs", build_inputs),
        ("kernel_fingerprint", fp),
        ("state_digest", j_str(state_digest)),
        ("development_session_deletion", J::Bool(false)),
        ("target_specific_knowledge", J::Bool(false)),
        ("prohibited_knowledge_included", J::Bool(false)),
        (
            "note",
            j_str("synthetic-prototype-fixture-not-a-hol-kernel-run"),
        ),
    ]);
    Ok((witness, layers.clone()))
}

pub fn make_demo_fixture(
    store: &SnapshotStore,
    arch: &str,
    entries_per_layer: i64,
) -> SnapResult<(J, J)> {
    let fingerprint = demo_fingerprint();
    let layers = demo_layers(&fingerprint, entries_per_layer);
    let (assumptions, dependencies) = demo_assumptions_and_dependencies();
    let (witness, layers) = demo_witness(
        store,
        arch,
        DemoWitnessOptions {
            layers: Some(&layers),
            fingerprint: Some(&fingerprint),
            entries_per_layer,
            assumptions: Some(&assumptions),
            dependencies: Some(&dependencies),
        },
    )?;
    Ok((witness, layers))
}

fn median(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    }
}

fn time_ms<F>(function: &mut F, iterations: i64) -> SnapResult<J>
where
    F: FnMut() -> SnapResult<J>,
{
    let mut samples: Vec<f64> = Vec::new();
    let mut last_result: Option<J> = None;
    for _ in 0..iterations {
        let start = Instant::now();
        let result = function()?;
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        samples.push(elapsed_ms);
        last_result = Some(result);
    }
    let mean = if samples.is_empty() {
        0.0
    } else {
        samples.iter().sum::<f64>() / samples.len() as f64
    };
    let min = samples.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = samples.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let last_digest = last_result
        .as_ref()
        .and_then(|result| result.get("snapshot_digest"))
        .cloned()
        .unwrap_or(J::Null);
    Ok(j_obj(vec![
        ("iterations", J::Int(iterations)),
        ("median_ms", J::Float(py_round(median(&samples), 6))),
        ("mean_ms", J::Float(py_round(mean, 6))),
        ("min_ms", J::Float(py_round(min, 6))),
        ("max_ms", J::Float(py_round(max, 6))),
        ("last_result_digest", last_digest),
    ]))
}

fn timing_median(timing: &J) -> f64 {
    timing.get("median_ms").and_then(J::as_f64).unwrap_or(0.0)
}

pub fn run_benchmark(workdir: &Path, iterations: i64, entries_per_layer: i64) -> SnapResult<J> {
    if workdir.exists() {
        let nonempty = fs::read_dir(workdir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false);
        if nonempty {
            return refusal("bench-workdir-not-fresh", workdir.display().to_string());
        }
    }
    fs::create_dir_all(workdir)
        .map_err(|e| SnapshotRefusal::new("io-error", format!("{}: {e}", workdir.display())))?;
    let store_root = workdir.join("store");
    let store = SnapshotStore::new(&store_root, None, None)?;
    let (witness, layers) = make_demo_fixture(&store, "arm", entries_per_layer)?;
    let (assumptions, dependencies) = demo_assumptions_and_dependencies();
    let semantic_context = demo_semantic_context();
    let knowledge_policy = demo_knowledge_policy_development();
    let tier_scope = j_obj(vec![
        ("tier", j_str("development")),
        ("trusted_run_id", j_str("bench-run-1")),
        ("store_scope", j_str("persisted")),
        ("task_id", j_str("t1111810-bench")),
        ("worker_id", j_str("worker-1")),
    ]);
    let created = store.create_snapshot(
        &layers,
        &witness,
        &semantic_context,
        &knowledge_policy,
        &tier_scope,
        &assumptions,
        &dependencies,
    )?;
    let snapshot_digest = created
        .get("snapshot_digest")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    let scratch_parent = workdir.join("scratch");
    let fingerprint = witness
        .get("kernel_fingerprint")
        .cloned()
        .unwrap_or(J::Null);
    let restore_iso = j_obj(vec![(
        "scratch_parent",
        j_str(scratch_parent.display().to_string()),
    )]);
    let mut do_restore = || -> SnapResult<J> {
        store.restore(RestoreRequest {
            snapshot_digest: Some(&snapshot_digest),
            current_kernel_fingerprint: &fingerprint,
            semantic_context: &semantic_context,
            knowledge_policy: &knowledge_policy,
            tier: "development",
            trusted_run_id: Some("bench-run-1"),
            task_id: Some("t1111810-bench"),
            worker_id: Some("worker-1"),
            isolation: Some(&restore_iso),
            firing_control: None,
            obligation: None,
            write_verdict: None,
            cold_replay: false,
        })
    };
    let restore_timing = time_ms(&mut do_restore, iterations)?;
    let startup_timing = {
        let mut function = || -> SnapResult<J> {
            let fresh = SnapshotStore::new(&store_root, None, None)?;
            let pins = fresh.image_pins("arm")?;
            Ok(j_obj(vec![(
                "snapshot_digest",
                pins.get("manifest_sha256").cloned().unwrap_or(J::Null),
            )]))
        };
        time_ms(
            &mut function,
            std::cmp::max(2, std::cmp::min(iterations, 30)),
        )?
    };
    let cold_root = workdir.join("cold_store");
    let cold_timing = {
        let mut function = || -> SnapResult<J> {
            if cold_root.exists() {
                let _ = fs::remove_dir_all(&cold_root);
            }
            let cold_store = SnapshotStore::new(&cold_root, None, None)?;
            cold_store.create_snapshot(
                &layers,
                &witness,
                &semantic_context,
                &knowledge_policy,
                &tier_scope,
                &assumptions,
                &dependencies,
            )
        };
        time_ms(&mut function, iterations)?
    };
    if cold_root.exists() {
        let _ = fs::remove_dir_all(&cold_root);
    }
    let base_layer = "construction";
    let verified = store.verify_snapshot(&snapshot_digest)?;
    let base_content = verified
        .get("layers")
        .and_then(|l| l.get(base_layer))
        .cloned()
        .unwrap_or(J::Null);
    let base_entries = base_content
        .get("entries")
        .cloned()
        .unwrap_or_else(|| j_obj(vec![]));
    let base_requires = base_content.get("requires").cloned().unwrap_or_else(|| {
        j_obj(vec![
            ("assumptions", J::Arr(Vec::new())),
            ("dependencies", J::Arr(Vec::new())),
        ])
    });
    let mut branch_counter: i64 = 0;
    let branch_timing = {
        let mut function = || -> SnapResult<J> {
            branch_counter += 1;
            let mut changed = match base_entries.clone() {
                J::Obj(members) => members,
                _ => Vec::new(),
            };
            changed.push((
                "branch_marker".to_string(),
                j_obj(vec![("iteration", J::Int(branch_counter))]),
            ));
            let change = j_obj(vec![
                ("entries", J::Obj(changed)),
                ("requires", base_requires.clone()),
            ]);
            let changes = j_obj(vec![(base_layer, change)]);
            store.branch_snapshot(&snapshot_digest, &changes, None, None)
        };
        time_ms(
            &mut function,
            std::cmp::max(2, std::cmp::min(iterations, 30)),
        )?
    };
    let make_branch_with = |key: &str, value: J| -> SnapResult<String> {
        let mut entries = match base_entries.clone() {
            J::Obj(members) => members,
            _ => Vec::new(),
        };
        entries.push((key.to_string(), value));
        let change = j_obj(vec![
            ("entries", J::Obj(entries)),
            ("requires", base_requires.clone()),
        ]);
        let changes = j_obj(vec![(base_layer, change)]);
        let created = store.branch_snapshot(&snapshot_digest, &changes, None, None)?;
        Ok(created
            .get("snapshot_digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string())
    };
    let left_branch = make_branch_with("left_change", j_obj(vec![("side", j_str("left"))]))?;
    let right_branch = make_branch_with("right_change", j_obj(vec![("side", j_str("right"))]))?;
    let diff_timing = {
        let mut function = || -> SnapResult<J> { store.diff(&snapshot_digest, &left_branch) };
        time_ms(
            &mut function,
            std::cmp::max(2, std::cmp::min(iterations, 30)),
        )?
    };
    let mut merge_counter: i64 = 0;
    let merge_timing = {
        let mut function = || -> SnapResult<J> {
            merge_counter += 1;
            let left_iter = make_branch_with(
                "left_marker",
                j_obj(vec![("iteration", J::Int(merge_counter))]),
            )?;
            let right_iter = make_branch_with(
                "right_marker",
                j_obj(vec![("iteration", J::Int(merge_counter))]),
            )?;
            store.merge(&snapshot_digest, &left_iter, &right_iter)
        };
        time_ms(
            &mut function,
            std::cmp::max(2, std::cmp::min(iterations, 20)),
        )?
    };
    let replay_timing = {
        let mut function = || -> SnapResult<J> { store.deterministic_replay(&snapshot_digest) };
        time_ms(
            &mut function,
            std::cmp::max(2, std::cmp::min(iterations, 30)),
        )?
    };
    let verify_timing = {
        let mut function = || -> SnapResult<J> { store.verify_snapshot(&snapshot_digest) };
        time_ms(
            &mut function,
            std::cmp::max(2, std::cmp::min(iterations, 30)),
        )?
    };
    let mut firing = FiringControl::new(Some(1));
    let verify_manifest = store.verify_snapshot(&snapshot_digest)?;
    let verify_layers = store.verify_snapshot(&snapshot_digest)?;
    let firing_report = firing.check(
        &store,
        &snapshot_digest,
        verify_manifest.get("manifest").unwrap_or(&J::Null),
        verify_layers.get("layers").unwrap_or(&J::Null),
        true,
    )?;
    let restore_median = timing_median(&restore_timing);
    let cold_median = timing_median(&cold_timing);
    let speedup = if restore_median > 0.0 {
        J::Float(py_round(cold_median / restore_median, 4))
    } else {
        J::Null
    };
    let overhead_ratio = if cold_median > 0.0 {
        J::Float(py_round(restore_median / cold_median, 4))
    } else {
        J::Null
    };
    let verdict = do_restore()?;
    let layer_count = match layers {
        J::Obj(ref members) => members.len() as i64,
        _ => 0,
    };
    let report = j_obj(vec![
        ("schema", j_str(BENCH_SCHEMA)),
        ("protocol", j_str("tekmerion-math-state-snapshot-bench")),
        ("version", J::Int(1)),
        (
            "fixture",
            j_obj(vec![
                ("entries_per_layer", J::Int(entries_per_layer)),
                ("layers", J::Int(layer_count)),
                ("snapshot_digest", j_str(snapshot_digest.clone())),
                (
                    "kernel_fingerprint_origin",
                    j_str("synthetic-prototype-fixture-not-a-hol-kernel-run"),
                ),
                (
                    "image_pins_used",
                    j_obj(vec![
                        ("arch", j_str("arm")),
                        (
                            "manifest_sha256",
                            witness
                                .get("manifest_sha256")
                                .cloned()
                                .unwrap_or(J::Null),
                        ),
                        (
                            "image_freeze_digest",
                            witness
                                .get("image_freeze_digest")
                                .cloned()
                                .unwrap_or(J::Null),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "timings_ms",
            j_obj(vec![
                ("restore_full_fence", restore_timing),
                ("store_startup:image_pin_verify", startup_timing),
                ("cold_rebuild_create", cold_timing),
                ("branch", branch_timing),
                ("diff", diff_timing),
                ("merge", merge_timing),
                ("deterministic_replay", replay_timing),
                ("verify_snapshot", verify_timing),
            ]),
        ),
        (
            "restoration_overhead",
            j_obj(vec![
                ("cold_vs_restored_speedup_multiplier", speedup),
                ("restore_over_cold_ratio", overhead_ratio),
                (
                    "matched_scope",
                    j_str("same synthetic 9-layer state; cold = create fresh content-addressed store from scratch; restored = full trust-fence restore (hashes, witness pins, transition replay, fingerprint, isolation)"),
                ),
            ]),
        ),
        ("firing_control", firing_report),
        (
            "restore_verdict_summary",
            j_obj(vec![
                (
                    "status",
                    verdict.get("status").cloned().unwrap_or(J::Null),
                ),
                (
                    "snapshot_digest",
                    verdict.get("snapshot_digest").cloned().unwrap_or(J::Null),
                ),
                (
                    "state_digest",
                    verdict.get("state_digest").cloned().unwrap_or(J::Null),
                ),
                (
                    "definitions_table_digest",
                    verdict
                        .get("definitions_table_digest")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "kernel_fingerprint",
                    verdict
                        .get("kernel_fingerprint")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "parent_state_unchanged",
                    verdict
                        .get("parent_state_unchanged")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "kernel_fingerprint_verified_before_obligation",
                    verdict
                        .get("kernel_fingerprint_verified_before_obligation")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
            ]),
        ),
        (
            "honest_scope",
            j_obj(vec![
                ("hol_kernel_speedup_claimed", J::Bool(false)),
                ("coverage_reserve_admission_claimed", J::Bool(false)),
                ("kernel_state_serialization_implemented", J::Bool(false)),
                ("kernel_fingerprint_is_synthetic_fixture", J::Bool(true)),
                (
                    "note",
                    j_str("Measurements cover the standalone Python prototype's restore/startup verification and cold rebuild on a synthetic layered fixture. No theorem value is marshaled; the kernel-state fingerprint is supplied by a trusted replay witness and verified for equality. A real HOL end-to-end restoration multiplier is not claimed; kernel-level restore is blocked because marshaling theorem values is forbidden and cold kernel replay remains the only approved source of a kernel fingerprint."),
                ),
            ]),
        ),
    ]);
    Ok(report)
}

pub fn validate_policy_summary(repo_root: &Path) -> SnapResult<J> {
    let store = SnapshotStore::new(
        &repo_root
            .join(".bench")
            .join("t11_118_10")
            .join("policy_check_store"),
        None,
        Some(repo_root),
    )?;
    let tiers = sorted_keys(store.policy.get("tier_policy").unwrap_or(&J::Null));
    let arm_pins = store.image_pins("arm")?;
    let x86_pins = store.image_pins("x86")?;
    Ok(j_obj(vec![
        ("ok", J::Bool(true)),
        ("layers", j_string_array(&store.layers)),
        ("layer_count", J::Int(store.layers.len() as i64)),
        ("tiers", j_string_array(&tiers)),
        (
            "prohibited_theorem_names",
            J::Int(store.prohibited.theorem_names.len() as i64),
        ),
        (
            "image_pins",
            j_obj(vec![
                (
                    "arm",
                    j_obj(vec![
                        (
                            "manifest_sha256",
                            arm_pins.get("manifest_sha256").cloned().unwrap_or(J::Null),
                        ),
                        (
                            "image_freeze_digest",
                            arm_pins
                                .get("image_freeze_digest")
                                .cloned()
                                .unwrap_or(J::Null),
                        ),
                    ]),
                ),
                (
                    "x86",
                    j_obj(vec![
                        (
                            "manifest_sha256",
                            x86_pins.get("manifest_sha256").cloned().unwrap_or(J::Null),
                        ),
                        (
                            "image_freeze_digest",
                            x86_pins
                                .get("image_freeze_digest")
                                .cloned()
                                .unwrap_or(J::Null),
                        ),
                    ]),
                ),
            ]),
        ),
    ]))
}

pub fn validate_policy_cli() -> SnapResult<J> {
    validate_policy_summary(&default_repo_root())
}

fn parse_i64_arg(text: &str) -> Option<i64> {
    text.parse::<i64>().ok()
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.is_empty() {
        eprintln!("math_state_snapshot: error: the following arguments are required: command");
        return 2;
    }
    match argv[0].as_str() {
        "validate-policy" => {
            if argv.len() > 1 {
                eprintln!(
                    "math_state_snapshot: error: unrecognized arguments: {}",
                    argv[1..].join(" ")
                );
                return 2;
            }
            match validate_policy_cli() {
                Ok(result) => {
                    let layers = result.get("layer_count").map(J::py_str).unwrap_or_default();
                    let tiers = result
                        .get("tiers")
                        .and_then(as_arr)
                        .map(|items| items.iter().map(J::py_str).collect::<Vec<_>>().join(","))
                        .unwrap_or_default();
                    let prohibited = result
                        .get("prohibited_theorem_names")
                        .map(J::py_str)
                        .unwrap_or_default();
                    let arm_manifest = result
                        .get("image_pins")
                        .and_then(|p| p.get("arm"))
                        .and_then(|p| p.get("manifest_sha256"))
                        .map(J::py_str)
                        .unwrap_or_default();
                    let arm_freeze = result
                        .get("image_pins")
                        .and_then(|p| p.get("arm"))
                        .and_then(|p| p.get("image_freeze_digest"))
                        .map(J::py_str)
                        .unwrap_or_default();
                    println!(
                        "math_state_snapshot: OK layers={layers} tiers={tiers} prohibited_theorem_names={prohibited} arm_manifest={arm_manifest} arm_freeze={arm_freeze}"
                    );
                    0
                }
                Err(error) => {
                    eprintln!(
                        "math_state_snapshot: REFUSED reason={} detail={}",
                        error.reason, error.detail
                    );
                    3
                }
            }
        }
        "bench" => {
            let mut workdir: Option<String> = None;
            let mut iterations: i64 = 50;
            let mut entries: i64 = 8;
            let mut out: Option<String> = None;
            let mut index = 1usize;
            while index < argv.len() {
                let argument = &argv[index];
                let (flag, inline_value) = match argument.split_once('=') {
                    Some((flag, value)) => (flag, Some(value.to_string())),
                    None => (argument.as_str(), None),
                };
                let mut take_value = |name: &str| -> Option<String> {
                    if let Some(value) = inline_value.clone() {
                        return Some(value);
                    }
                    if index + 1 < argv.len() {
                        index += 1;
                        Some(argv[index].clone())
                    } else {
                        eprintln!(
                            "math_state_snapshot: error: argument {name}: expected one argument"
                        );
                        None
                    }
                };
                match flag {
                    "--workdir" => {
                        let Some(value) = take_value("--workdir") else {
                            return 2;
                        };
                        workdir = Some(value);
                    }
                    "--iterations" => {
                        let Some(value) = take_value("--iterations") else {
                            return 2;
                        };
                        let Some(parsed) = parse_i64_arg(&value) else {
                            eprintln!(
                                "math_state_snapshot: error: argument --iterations: invalid int value: '{value}'"
                            );
                            return 2;
                        };
                        iterations = parsed;
                    }
                    "--entries" => {
                        let Some(value) = take_value("--entries") else {
                            return 2;
                        };
                        let Some(parsed) = parse_i64_arg(&value) else {
                            eprintln!(
                                "math_state_snapshot: error: argument --entries: invalid int value: '{value}'"
                            );
                            return 2;
                        };
                        entries = parsed;
                    }
                    "--out" => {
                        let Some(value) = take_value("--out") else {
                            return 2;
                        };
                        out = Some(value);
                    }
                    other => {
                        eprintln!("math_state_snapshot: error: unrecognized arguments: {other}");
                        return 2;
                    }
                }
                index += 1;
            }
            let Some(workdir) = workdir else {
                eprintln!(
                    "math_state_snapshot: error: the following arguments are required: --workdir"
                );
                return 2;
            };
            let outcome: SnapResult<()> = (|| {
                if iterations < 1 || entries < 1 {
                    return refusal("bad-argument", "iterations and entries must be >= 1");
                }
                let report = run_benchmark(Path::new(&workdir), iterations, entries)?;
                let text = canonical_json(&report);
                if let Some(out_path) = &out {
                    let path = Path::new(out_path);
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            fs::create_dir_all(parent).map_err(|e| {
                                SnapshotRefusal::new(
                                    "io-error",
                                    format!("{}: {e}", parent.display()),
                                )
                            })?;
                        }
                    }
                    let mut file_text = text.clone();
                    file_text.push('\n');
                    fs::write(path, file_text).map_err(|e| {
                        SnapshotRefusal::new("io-error", format!("{}: {e}", path.display()))
                    })?;
                }
                let report = report;
                let fixture = report.get("fixture").unwrap_or(&J::Null);
                let timings = report.get("timings_ms").unwrap_or(&J::Null);
                let overhead = report.get("restoration_overhead").unwrap_or(&J::Null);
                let firing = report.get("firing_control").unwrap_or(&J::Null);
                let summary = report.get("restore_verdict_summary").unwrap_or(&J::Null);
                let t = |key: &str| -> String {
                    timings
                        .get(key)
                        .and_then(|v| v.get("median_ms"))
                        .map(J::py_str)
                        .unwrap_or_default()
                };
                println!(
                    "math_state_snapshot bench: snapshot={} restore_median_ms={} startup_pin_verify_median_ms={} cold_rebuild_median_ms={} speedup_multiplier={} restore_over_cold_ratio={} branch_median_ms={} diff_median_ms={} merge_median_ms={} replay_median_ms={} verify_median_ms={} firing_match={} state_digest={}",
                    fixture
                        .get("snapshot_digest")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    t("restore_full_fence"),
                    t("store_startup:image_pin_verify"),
                    t("cold_rebuild_create"),
                    overhead
                        .get("cold_vs_restored_speedup_multiplier")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    overhead
                        .get("restore_over_cold_ratio")
                        .map(J::py_str)
                        .unwrap_or_default(),
                    t("branch"),
                    t("diff"),
                    t("merge"),
                    t("deterministic_replay"),
                    t("verify_snapshot"),
                    firing.get("match").map(J::py_str).unwrap_or_default(),
                    summary
                        .get("state_digest")
                        .map(J::py_str)
                        .unwrap_or_default(),
                );
                Ok(())
            })();
            match outcome {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!(
                        "math_state_snapshot: REFUSED reason={} detail={}",
                        error.reason, error.detail
                    );
                    3
                }
            }
        }
        other => {
            eprintln!(
                "math_state_snapshot: error: argument command: invalid choice: '{other}' (choose from 'validate-policy', 'bench')"
            );
            2
        }
    }
}
