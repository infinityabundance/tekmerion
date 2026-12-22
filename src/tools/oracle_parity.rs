//! Frozen Python reference-oracle manifest, freeze guard and exhaustive
//! recorded-input differential replay harness (T11.132.1-T11.132.3).
//! **Not on the verdict path.**
//!
//! Differential/back-to-back testing (McKeeman 1998) compares two
//! implementations on the same inputs and flags discrepancies. N-version
//! programming (Chen & Avizienis 1978) motivates independent implementations,
//! while Knight & Leveson (1986) warn that same-team versions are not
//! statistically independent: agreement catches porting bugs, not proof of
//! correctness. This harness therefore treats the frozen Python files as
//! reference oracles, compares them byte-for-byte with the native Rust
//! implementations on recorded inputs, and fails closed on any unexpected
//! difference. It never normalizes a mismatch away.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const MANIFEST_SCHEMA: &str = "tekmerion.rust-oracle-parity/1";
pub const MANIFEST_REL: &str = "research/rust-oracle-manifest.json";
pub const RETENTION_PERMANENT: &str = "frozen-oracle-permanent";
pub const REPORT_SCHEMA: &str = "tekmerion.oracle-parity-replay/1";
pub const LEDGER_SCHEMA: &str = "tekmerion.oracle-parity-ledger/1";
pub const TASK_ID: &str = "T11.132.2";

/// Frozen oracle paths that the committed manifest must list.
pub const REQUIRED_ORACLES: &[&str] = &[
    "tools/select_sealed_targets.py",
    "tools/classify_sealed_targets.py",
    "tools/reserve_populations.py",
    "tools/reserve_scope.py",
    "tools/reserve_v4_metadata.py",
    "tools/self_containment_status.py",
    "tools/proof_access.py",
    "tools/redteam_corpus.py",
    "tools/redteam_pipeline.py",
    "tools/sealed_report.py",
    "tools/answer_self_containment.py",
    "tools/self_containment_replay.py",
];

const RESERVE_SNAPSHOTS: &[Option<&str>] = &[
    None,
    Some("research/axis-a/sealed-reserve-v1.json"),
    Some("research/axis-a/sealed-reserve-v2.json"),
    Some("research/axis-a/sealed-reserve-v3.json"),
    Some("research/axis-a/sealed-reserve-v4.json"),
    Some("research/axis-a/sealed-reserve-v5.json"),
    Some("research/axis-a/sealed-reserve.json"),
];

const SPENT_SNAPSHOTS: &[Option<&str>] = &[
    None,
    Some("research/axis-a/sealed-reserve-spent-pre-reserve3.json"),
    Some("research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json"),
    Some("research/axis-a/sealed-reserve-spent-reserve3-attempt1.json"),
    Some("research/axis-a/sealed-reserve-spent.json"),
];

const HONEST_LIMITS: &[&str] = &[
    "No kernel, HOL Light proof, cargo proof, live compiler or full sealed capture was run; classify_sealed_targets only runs llvm-objdump on the committed objects named by the frozen manifest.",
    "tools/answer_self_containment.py and tools/self_containment_replay.py are listed as frozen oracles but are not replayed against the real repository because they read answer text (answer.fed).",
    "proof_access is replayed only as status on bounded synthetic unlocked/locked temporary roots; the harness never locks, unlocks, lists or opens the real proof tree or .bench/ml_files.",
    "The real .bench/s2n-bignum proof trees and answer text are never opened by the harness; reserve_scope/reserve_v4_metadata/reserve_populations read only committed metadata and receipts. The harness does not hash or walk the object tree.",
    "redteam_corpus and redteam_pipeline raw outputs differ only in command-surface strings and one documented exception excerpt per suite; canonical decision records are compared byte-for-byte and the exact raw diff ledger is stored, not silently normalized.",
    "Processes are run sequentially (one at a time), without network access, under bounded subprocess timeouts; no shell is used to launch the implementations.",
];

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OracleEntry {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub role: String,
    pub native_module: String,
    pub native_binary: String,
    pub retention: String,
    pub real_repo_replay: bool,
    pub support_module: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub schema: String,
    pub task: String,
    pub title: String,
    pub retention_policy: String,
    pub oracles: Vec<OracleEntry>,
}

impl Manifest {
    pub fn find(&self, path: &str) -> Option<&OracleEntry> {
        self.oracles.iter().find(|entry| entry.path == path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeProblem {
    pub code: String,
    pub path: String,
    pub message: String,
}

impl FreezeProblem {
    pub fn render(&self) -> String {
        format!("{} {}: {}", self.code, self.path, self.message)
    }
}

#[derive(Debug, Clone)]
pub struct OracleFreezeDetail {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub retention: String,
}

#[derive(Debug, Clone, Default)]
pub struct FreezeReport {
    pub manifest_path: String,
    pub manifest_sha256: String,
    pub manifest_bytes: u64,
    pub oracle_count: usize,
    pub total_bytes: u64,
    pub entries: Vec<OracleFreezeDetail>,
    pub problems: Vec<FreezeProblem>,
}

impl FreezeReport {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_rel_path(value: &str) -> bool {
    if value.is_empty() || value.contains('\\') {
        return false;
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return false;
    }
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                if part.is_empty() {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

fn reject_unknown_keys(
    obj: &[(String, J)],
    allowed: &[&str],
    context: &str,
    errors: &mut Vec<String>,
) {
    for (key, _) in obj {
        if !allowed.contains(&key.as_str()) {
            errors.push(format!("{context}: unknown key {key:?}"));
        }
    }
}

fn require_string(
    obj: &[(String, J)],
    key: &str,
    context: &str,
    errors: &mut Vec<String>,
) -> String {
    match obj
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
    {
        Some(J::Str(text)) if !text.is_empty() => text.clone(),
        Some(J::Str(_)) => {
            errors.push(format!("{context}: {key} is empty"));
            String::new()
        }
        Some(_) => {
            errors.push(format!("{context}: {key} must be a string"));
            String::new()
        }
        None => {
            errors.push(format!("{context}: missing required key {key}"));
            String::new()
        }
    }
}

/// Parse and validate manifest text. Refuses malformed manifests fail closed.
pub fn parse_manifest_text(text: &str) -> Result<Manifest, Vec<String>> {
    let value = py_json::parse(text, ParseOptions::strict_duplicates_only())
        .map_err(|err| vec![format!("manifest-invalid-json: {err:?}")])?;
    let Some(members) = value.as_obj() else {
        return Err(vec![
            "manifest-malformed: top-level value is not an object".to_string()
        ]);
    };
    let mut errors: Vec<String> = Vec::new();
    reject_unknown_keys(
        members,
        &["schema", "task", "title", "retention_policy", "oracles"],
        "manifest",
        &mut errors,
    );
    let schema = require_string(members, "schema", "manifest", &mut errors);
    if !schema.is_empty() && schema != MANIFEST_SCHEMA {
        errors.push(format!(
            "manifest-schema: schema {schema:?} != {MANIFEST_SCHEMA:?}"
        ));
    }
    let task = require_string(members, "task", "manifest", &mut errors);
    let title = require_string(members, "title", "manifest", &mut errors);
    let retention_policy = require_string(members, "retention_policy", "manifest", &mut errors);
    let mut oracles: Vec<OracleEntry> = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    match members
        .iter()
        .find(|(key, _)| key == "oracles")
        .map(|(_, value)| value)
    {
        Some(J::Arr(items)) if !items.is_empty() => {
            for (index, item) in items.iter().enumerate() {
                let context = format!("oracles[{index}]");
                let Some(entry_members) = item.as_obj() else {
                    errors.push(format!("{context}: entry is not an object"));
                    continue;
                };
                reject_unknown_keys(
                    entry_members,
                    &[
                        "path",
                        "sha256",
                        "bytes",
                        "role",
                        "native_counterpart",
                        "retention",
                        "real_repo_replay",
                        "support_module",
                        "notes",
                    ],
                    &context,
                    &mut errors,
                );
                let path = require_string(entry_members, "path", &context, &mut errors);
                if !path.is_empty() {
                    if !validate_rel_path(&path)
                        || !path.starts_with("tools/")
                        || !path.ends_with(".py")
                    {
                        errors.push(format!(
                            "manifest-path: {context}: unsafe or non-oracle path {path:?}"
                        ));
                    }
                    if let Some(previous) = seen.insert(path.clone(), index) {
                        errors.push(format!(
                            "manifest-duplicate-path: {path} listed at oracles[{previous}] and oracles[{index}]"
                        ));
                    }
                }
                let sha = require_string(entry_members, "sha256", &context, &mut errors);
                if !sha.is_empty() && !is_lower_hex64(&sha) {
                    errors.push(format!(
                        "manifest-sha256: {context}: {sha:?} is not 64 lowercase hex characters"
                    ));
                }
                let bytes = match entry_members
                    .iter()
                    .find(|(key, _)| key == "bytes")
                    .map(|(_, value)| value)
                {
                    Some(value) => match value.as_u64() {
                        Some(n) if n > 0 => n,
                        _ => {
                            errors.push(format!(
                                "manifest-bytes: {context}: bytes must be a positive integer"
                            ));
                            0
                        }
                    },
                    None => {
                        errors.push(format!("{context}: missing required key bytes"));
                        0
                    }
                };
                let role = require_string(entry_members, "role", &context, &mut errors);
                let retention = require_string(entry_members, "retention", &context, &mut errors);
                if !retention.is_empty() && retention != RETENTION_PERMANENT {
                    errors.push(format!(
                        "manifest-retention: {context}: retention {retention:?} != {RETENTION_PERMANENT:?}"
                    ));
                }
                let (native_module, native_binary) = match entry_members
                    .iter()
                    .find(|(key, _)| key == "native_counterpart")
                    .map(|(_, value)| value)
                {
                    Some(J::Obj(parts)) => {
                        let mut nested_errors = Vec::new();
                        reject_unknown_keys(
                            parts,
                            &["module", "binary"],
                            &format!("{context}.native_counterpart"),
                            &mut nested_errors,
                        );
                        let module = require_string(
                            parts,
                            "module",
                            &format!("{context}.native_counterpart"),
                            &mut errors,
                        );
                        let binary = require_string(
                            parts,
                            "binary",
                            &format!("{context}.native_counterpart"),
                            &mut errors,
                        );
                        errors.extend(nested_errors);
                        if !module.is_empty()
                            && (!validate_rel_path(&module)
                                || !module.starts_with("src/tools/")
                                || !module.ends_with(".rs"))
                        {
                            errors.push(format!(
                                "manifest-native-counterpart: {context}: unsafe module path {module:?}"
                            ));
                        }
                        if !binary.is_empty()
                            && (!validate_rel_path(&binary)
                                || !binary.starts_with("src/bin/")
                                || !binary.ends_with(".rs"))
                        {
                            errors.push(format!(
                                "manifest-native-counterpart: {context}: unsafe binary path {binary:?}"
                            ));
                        }
                        (module, binary)
                    }
                    Some(_) => {
                        errors.push(format!(
                            "manifest-native-counterpart: {context}: native_counterpart must be an object"
                        ));
                        (String::new(), String::new())
                    }
                    None => {
                        errors.push(format!(
                            "{context}: missing required key native_counterpart"
                        ));
                        (String::new(), String::new())
                    }
                };
                let real_repo_replay = match entry_members
                    .iter()
                    .find(|(key, _)| key == "real_repo_replay")
                    .map(|(_, value)| value)
                {
                    Some(J::Bool(value)) => *value,
                    Some(_) => {
                        errors.push(format!(
                            "manifest-real-repo-replay: {context}: real_repo_replay must be boolean"
                        ));
                        false
                    }
                    None => true,
                };
                let support_module = match entry_members
                    .iter()
                    .find(|(key, _)| key == "support_module")
                    .map(|(_, value)| value)
                {
                    Some(J::Bool(value)) => *value,
                    Some(_) => {
                        errors.push(format!(
                            "manifest-support-module: {context}: support_module must be boolean"
                        ));
                        false
                    }
                    None => false,
                };
                if support_module && real_repo_replay {
                    errors.push(format!(
                        "manifest-support-module: {context}: support_module entries must set real_repo_replay=false"
                    ));
                }
                let notes = match entry_members
                    .iter()
                    .find(|(key, _)| key == "notes")
                    .map(|(_, value)| value)
                {
                    Some(J::Str(text)) => text.clone(),
                    Some(_) => {
                        errors.push(format!("manifest-notes: {context}: notes must be a string"));
                        String::new()
                    }
                    None => String::new(),
                };
                oracles.push(OracleEntry {
                    path,
                    sha256: sha,
                    bytes,
                    role,
                    native_module,
                    native_binary,
                    retention,
                    real_repo_replay,
                    support_module,
                    notes,
                });
            }
        }
        Some(J::Arr(_)) => errors.push("manifest-oracles: oracles is empty".to_string()),
        Some(_) => errors.push("manifest-oracles: oracles must be an array".to_string()),
        None => errors.push("manifest: missing required key oracles".to_string()),
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Manifest {
        schema,
        task,
        title,
        retention_policy,
        oracles,
    })
}

pub fn load_manifest(path: &Path) -> Result<Manifest, Vec<String>> {
    let text = fs::read_to_string(path)
        .map_err(|err| vec![format!("manifest-unreadable {}: {err}", path.display())])?;
    parse_manifest_text(&text)
}

/// Verify every manifest oracle exists and matches its recorded SHA-256 and
/// byte count, and that native counterpart source paths exist.
pub fn verify_freeze(root: &Path, manifest: &Path) -> FreezeReport {
    let resolved = if manifest.is_absolute() {
        manifest.to_path_buf()
    } else {
        root.join(manifest)
    };
    let display = manifest.to_string_lossy().replace('\\', "/");
    let mut report = FreezeReport {
        manifest_path: display.clone(),
        ..FreezeReport::default()
    };
    let raw = match fs::read(&resolved) {
        Ok(raw) => raw,
        Err(err) => {
            report.problems.push(FreezeProblem {
                code: "manifest-unreadable".to_string(),
                path: display,
                message: format!("{}: {err}", resolved.display()),
            });
            return report;
        }
    };
    report.manifest_bytes = raw.len() as u64;
    report.manifest_sha256 = sha256::hex(&raw);
    let text = match std::str::from_utf8(&raw) {
        Ok(text) => text,
        Err(err) => {
            report.problems.push(FreezeProblem {
                code: "manifest-not-utf8".to_string(),
                path: display,
                message: err.to_string(),
            });
            return report;
        }
    };
    let manifest = match parse_manifest_text(text) {
        Ok(manifest) => manifest,
        Err(errors) => {
            for message in errors {
                report.problems.push(FreezeProblem {
                    code: "manifest-malformed".to_string(),
                    path: display.clone(),
                    message,
                });
            }
            return report;
        }
    };
    report.oracle_count = manifest.oracles.len();
    for entry in &manifest.oracles {
        let oracle_path = root.join(&entry.path);
        match fs::read(&oracle_path) {
            Ok(bytes) => {
                let actual_bytes = bytes.len() as u64;
                let actual_sha = sha256::hex(&bytes);
                let mut ok = true;
                if actual_bytes != entry.bytes {
                    report.problems.push(FreezeProblem {
                        code: "oracle-bytes-mismatch".to_string(),
                        path: entry.path.clone(),
                        message: format!(
                            "recorded {} bytes, actual {} bytes",
                            entry.bytes, actual_bytes
                        ),
                    });
                    ok = false;
                }
                if actual_sha != entry.sha256 {
                    report.problems.push(FreezeProblem {
                        code: "oracle-sha256-mismatch".to_string(),
                        path: entry.path.clone(),
                        message: format!("recorded {}, actual {}", entry.sha256, actual_sha),
                    });
                    ok = false;
                }
                report.total_bytes = report.total_bytes.saturating_add(actual_bytes);
                if ok {
                    report.entries.push(OracleFreezeDetail {
                        path: entry.path.clone(),
                        sha256: actual_sha,
                        bytes: actual_bytes,
                        retention: entry.retention.clone(),
                    });
                }
            }
            Err(err) => {
                report.problems.push(FreezeProblem {
                    code: "oracle-missing".to_string(),
                    path: entry.path.clone(),
                    message: format!("{}: {err}", oracle_path.display()),
                });
            }
        }
        for (label, rel) in [
            ("native-module-missing", &entry.native_module),
            ("native-binary-missing", &entry.native_binary),
        ] {
            let full = root.join(rel);
            if !full.is_file() {
                report.problems.push(FreezeProblem {
                    code: label.to_string(),
                    path: entry.path.clone(),
                    message: format!("native counterpart missing: {rel}"),
                });
            }
        }
    }
    report
}

// ---------------------------------------------------------------------------
// Red-team decision-canonical comparison
// ---------------------------------------------------------------------------

pub const DECISION_FIELDS: &[&str] = &[
    "id",
    "category",
    "target",
    "attack",
    "expected_refusal",
    "actual_rc",
    "actual_outcome",
    "refused",
];

pub struct RedteamExcerptException {
    pub id: &'static str,
    pub native_required: &'static [&'static str],
    pub python_required: &'static [&'static str],
    pub native_forbidden: &'static [&'static str],
    pub note: &'static str,
}

/// Documented raw-output excerpts from T11.131.6g. Anything else fails closed.
pub const REDTEAM_EXCERPT_EXCEPTIONS: &[RedteamExcerptException] = &[
    RedteamExcerptException {
        id: "rx-cap-memory-exhaustion",
        native_required: &["MemoryError: unable to allocate"],
        python_required: &["Traceback", "MemoryError"],
        native_forbidden: &["Traceback"],
        note: "native concise MemoryError allocation line vs Python memory-exhaustion traceback (T11.131.6g receipt)",
    },
    RedteamExcerptException {
        id: "ch-malicious-extra-argument",
        native_required: &["sealed_clean_capture: error: unrecognized arguments"],
        python_required: &["sealed_clean_capture.py: error: unrecognized arguments"],
        native_forbidden: &["Traceback"],
        note: "native concise unrecognized-arguments error vs Python argparse prose (T11.131.6g receipt)",
    },
];

#[derive(Debug, Clone)]
pub struct RedteamDiffEntry {
    pub attack_id: String,
    pub field: String,
    pub classification: String,
    pub python_sha256: String,
    pub native_sha256: String,
    pub python_value: String,
    pub native_value: String,
    pub note: String,
}

#[derive(Debug, Clone, Default)]
pub struct RedteamComparison {
    pub suite: String,
    pub attacks_total: usize,
    pub attack_order_equal: bool,
    pub top_level_equal: bool,
    pub counts_equal: bool,
    pub canonical_equal: bool,
    pub python_decision_sha256: String,
    pub native_decision_sha256: String,
    pub command_diffs: usize,
    pub excerpt_exact: usize,
    pub excerpt_documented: usize,
    pub evidence_sha_diffs: usize,
    pub attacks_refused: usize,
    pub attacks_not_refused: usize,
    pub categories_covered: Option<i64>,
    pub categories_required: Option<i64>,
    pub diffs: Vec<RedteamDiffEntry>,
    pub mismatches: Vec<String>,
}

/// Canonical byte representation of the substantive decision record of one
/// attack. Used for byte-identical comparison of decision fields.
pub fn canonical_decision_record(attack: &J) -> Option<String> {
    let mut members: Vec<(String, J)> = Vec::with_capacity(DECISION_FIELDS.len());
    for field in DECISION_FIELDS {
        let value = attack.get(field)?;
        members.push(((*field).to_string(), value.clone()));
    }
    Some(J::Obj(members).dumps_canonical(true))
}

fn decision_records_sha(attacks: &[J]) -> Option<String> {
    let mut material = String::new();
    for attack in attacks {
        material.push_str(&canonical_decision_record(attack)?);
        material.push('\n');
    }
    Some(sha256::hex(material.as_bytes()))
}

fn attack_ids(attacks: &[J]) -> Vec<Option<String>> {
    attacks
        .iter()
        .map(|attack| attack.get("id").and_then(J::as_str).map(str::to_string))
        .collect()
}

fn raw_diff(
    attack_id: &str,
    field: &str,
    classification: &str,
    python_value: &str,
    native_value: &str,
    note: &str,
) -> RedteamDiffEntry {
    RedteamDiffEntry {
        attack_id: attack_id.to_string(),
        field: field.to_string(),
        classification: classification.to_string(),
        python_sha256: sha256::hex(python_value.as_bytes()),
        native_sha256: sha256::hex(native_value.as_bytes()),
        python_value: python_value.to_string(),
        native_value: native_value.to_string(),
        note: note.to_string(),
    }
}

fn find_exception(id: &str) -> Option<&'static RedteamExcerptException> {
    REDTEAM_EXCERPT_EXCEPTIONS
        .iter()
        .find(|entry| entry.id == id)
}

fn compare_top_level(python: &J, native: &J, result: &mut RedteamComparison) {
    let Some(py_members) = python.as_obj() else {
        result
            .mismatches
            .push("python report is not a JSON object".to_string());
        return;
    };
    let Some(rs_members) = native.as_obj() else {
        result
            .mismatches
            .push("native report is not a JSON object".to_string());
        return;
    };
    let mut top_equal = true;
    let mut counts_equal = true;
    let mut py_keys: Vec<&str> = py_members
        .iter()
        .map(|(key, _)| key.as_str())
        .filter(|key| *key != "attacks")
        .collect();
    let mut rs_keys: Vec<&str> = rs_members
        .iter()
        .map(|(key, _)| key.as_str())
        .filter(|key| *key != "attacks")
        .collect();
    py_keys.sort_unstable();
    rs_keys.sort_unstable();
    if py_keys != rs_keys {
        top_equal = false;
        result.mismatches.push(format!(
            "top-level key set differs: python={py_keys:?} native={rs_keys:?}"
        ));
    }
    for key in py_keys.iter().filter(|key| rs_keys.contains(key)) {
        let py_val = py_members.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        let rs_val = rs_members.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        let equal =
            py_val.map(|v| v.dumps_canonical(true)) == rs_val.map(|v| v.dumps_canonical(true));
        if *key == "counts" && !equal {
            counts_equal = false;
        }
        if !equal {
            top_equal = false;
            result.mismatches.push(format!(
                "top-level field {key} differs: python={} native={}",
                py_val
                    .map(|v| v.dumps_canonical(true))
                    .unwrap_or_else(|| "<missing>".into()),
                rs_val
                    .map(|v| v.dumps_canonical(true))
                    .unwrap_or_else(|| "<missing>".into()),
            ));
        }
    }
    result.top_level_equal = top_equal;
    result.counts_equal = counts_equal;
}

fn compare_attack_raw_fields(
    attack_id: &str,
    py_attack: &J,
    rs_attack: &J,
    result: &mut RedteamComparison,
) {
    // Command surface differences are expected and ledgered, never normalized.
    let py_command = py_attack.get("command").and_then(J::as_str);
    let rs_command = rs_attack.get("command").and_then(J::as_str);
    match (py_command, rs_command) {
        (Some(py), Some(rs)) => {
            if py != rs {
                if rs.contains("python3") {
                    result.mismatches.push(format!(
                        "attack {attack_id} native command invokes python3: {rs}"
                    ));
                }
                result.command_diffs += 1;
                result.diffs.push(raw_diff(
                    attack_id,
                    "command",
                    "documented-command-surface",
                    py,
                    rs,
                    "native binary command surface vs Python oracle command surface",
                ));
            }
        }
        (None, None) => {}
        _ => result.mismatches.push(format!(
            "attack {attack_id} command field missing or non-string on one side"
        )),
    }

    let py_excerpt = py_attack.get("evidence_excerpt").and_then(J::as_str);
    let rs_excerpt = rs_attack.get("evidence_excerpt").and_then(J::as_str);
    let py_sha = py_attack.get("evidence_sha256").and_then(J::as_str);
    let rs_sha = rs_attack.get("evidence_sha256").and_then(J::as_str);
    if let (Some(py_excerpt), Some(rs_excerpt)) = (py_excerpt, rs_excerpt) {
        let py_hash_ok = py_sha.map(|sha| sha == sha256::hex(py_excerpt.as_bytes()));
        let rs_hash_ok = rs_sha.map(|sha| sha == sha256::hex(rs_excerpt.as_bytes()));
        if py_hash_ok != Some(true) {
            result.mismatches.push(format!(
                "attack {attack_id} python evidence_sha256 does not hash its evidence_excerpt"
            ));
        }
        if rs_hash_ok != Some(true) {
            result.mismatches.push(format!(
                "attack {attack_id} native evidence_sha256 does not hash its evidence_excerpt"
            ));
        }
        if py_excerpt == rs_excerpt {
            result.excerpt_exact += 1;
        } else {
            let allowed = match find_exception(attack_id) {
                Some(exception) => {
                    let native_ok = exception
                        .native_required
                        .iter()
                        .all(|token| rs_excerpt.contains(token))
                        && exception
                            .native_forbidden
                            .iter()
                            .all(|token| !rs_excerpt.contains(token));
                    let python_ok = exception
                        .python_required
                        .iter()
                        .all(|token| py_excerpt.contains(token));
                    if native_ok && python_ok {
                        Some(exception)
                    } else {
                        None
                    }
                }
                None => None,
            };
            match allowed {
                Some(exception) => {
                    result.excerpt_documented += 1;
                    result.diffs.push(raw_diff(
                        attack_id,
                        "evidence_excerpt",
                        "documented-exception",
                        py_excerpt,
                        rs_excerpt,
                        exception.note,
                    ));
                }
                None => {
                    result.mismatches.push(format!(
                        "attack {attack_id} unexpected evidence_excerpt difference: python={py_excerpt:?} native={rs_excerpt:?}"
                    ));
                    result.diffs.push(raw_diff(
                        attack_id,
                        "evidence_excerpt",
                        "unexpected-excerpt",
                        py_excerpt,
                        rs_excerpt,
                        "unexpected difference; fail closed",
                    ));
                }
            }
        }
        if let (Some(py_sha), Some(rs_sha)) = (py_sha, rs_sha) {
            if py_sha != rs_sha {
                result.evidence_sha_diffs += 1;
                let classification = if py_excerpt != rs_excerpt
                    && find_exception(attack_id).is_some()
                    && result.diffs.iter().any(|d| {
                        d.attack_id == attack_id
                            && d.field == "evidence_excerpt"
                            && d.classification == "documented-exception"
                    }) {
                    "documented-exception-sha256"
                } else {
                    "unexpected-sha256"
                };
                result.diffs.push(raw_diff(
                    attack_id,
                    "evidence_sha256",
                    classification,
                    py_sha,
                    rs_sha,
                    "evidence_sha256 follows the evidence_excerpt bytes",
                ));
                if classification == "unexpected-sha256" {
                    result.mismatches.push(format!(
                        "attack {attack_id} unexpected evidence_sha256 difference: python={py_sha} native={rs_sha}"
                    ));
                }
            }
        } else if py_sha.is_some() != rs_sha.is_some() {
            result.mismatches.push(format!(
                "attack {attack_id} evidence_sha256 present on only one side"
            ));
        }
    } else if py_excerpt.is_some() || rs_excerpt.is_some() {
        result.mismatches.push(format!(
            "attack {attack_id} evidence_excerpt missing or non-string on one side"
        ));
    }
}

/// Compare two red-team report documents: decision records canonically and
/// byte-identically; raw outputs only via the exact diff ledger and the
/// documented exceptions. Any new difference is a fail-closed mismatch.
pub fn compare_redteam_documents(python: &J, native: &J, suite: &str) -> RedteamComparison {
    let mut result = RedteamComparison {
        suite: suite.to_string(),
        attack_order_equal: true,
        top_level_equal: true,
        counts_equal: true,
        canonical_equal: true,
        ..RedteamComparison::default()
    };
    compare_top_level(python, native, &mut result);
    let py_attacks = python.get("attacks").and_then(J::as_arr).unwrap_or(&[]);
    let rs_attacks = native.get("attacks").and_then(J::as_arr).unwrap_or(&[]);
    result.attacks_total = rs_attacks.len();
    if python.get("attacks").and_then(J::as_arr).is_none() {
        result
            .mismatches
            .push("python attacks is not an array".to_string());
        result.canonical_equal = false;
    }
    if native.get("attacks").and_then(J::as_arr).is_none() {
        result
            .mismatches
            .push("native attacks is not an array".to_string());
        result.canonical_equal = false;
    }
    if py_attacks.len() != rs_attacks.len() {
        result.canonical_equal = false;
        result.attack_order_equal = false;
        result.mismatches.push(format!(
            "attack count differs: python={} native={}",
            py_attacks.len(),
            rs_attacks.len()
        ));
    } else {
        if attack_ids(py_attacks) != attack_ids(rs_attacks) {
            result.attack_order_equal = false;
            result.canonical_equal = false;
            result
                .mismatches
                .push("attack id order differs".to_string());
        }
        if !result.attack_order_equal {
            result
                .mismatches
                .push(format!("python attack ids: {:?}", attack_ids(py_attacks)));
        }
    }
    let py_decision_sha = decision_records_sha(py_attacks);
    let rs_decision_sha = decision_records_sha(rs_attacks);
    result.python_decision_sha256 = py_decision_sha.clone().unwrap_or_default();
    result.native_decision_sha256 = rs_decision_sha.clone().unwrap_or_default();
    if py_decision_sha.is_none() || rs_decision_sha.is_none() {
        result.canonical_equal = false;
        if py_decision_sha.is_none() {
            result
                .mismatches
                .push("python attack missing a required decision field".to_string());
        }
        if rs_decision_sha.is_none() {
            result
                .mismatches
                .push("native attack missing a required decision field".to_string());
        }
    }
    for (py_attack, rs_attack) in py_attacks.iter().zip(rs_attacks.iter()) {
        let py_id = py_attack
            .get("id")
            .and_then(J::as_str)
            .unwrap_or("<unknown>");
        let rs_id = rs_attack
            .get("id")
            .and_then(J::as_str)
            .unwrap_or("<unknown>");
        let attack_id = if py_id == rs_id { py_id } else { py_id };
        let Some(py_members) = py_attack.as_obj() else {
            result.canonical_equal = false;
            result
                .mismatches
                .push(format!("attack {attack_id}: python entry is not an object"));
            continue;
        };
        let Some(rs_members) = rs_attack.as_obj() else {
            result.canonical_equal = false;
            result
                .mismatches
                .push(format!("attack {attack_id}: native entry is not an object"));
            continue;
        };
        let mut py_keys: Vec<&str> = py_members.iter().map(|(k, _)| k.as_str()).collect();
        let mut rs_keys: Vec<&str> = rs_members.iter().map(|(k, _)| k.as_str()).collect();
        py_keys.sort_unstable();
        rs_keys.sort_unstable();
        if py_keys != rs_keys {
            result.canonical_equal = false;
            result.mismatches.push(format!(
                "attack {attack_id} field set differs: python={py_keys:?} native={rs_keys:?}"
            ));
        }
        match (
            canonical_decision_record(py_attack),
            canonical_decision_record(rs_attack),
        ) {
            (Some(py_record), Some(rs_record)) => {
                if py_record != rs_record {
                    result.canonical_equal = false;
                    let mut differing: Vec<&str> = Vec::new();
                    for field in DECISION_FIELDS {
                        let py_field = py_attack.get(field).map(|v| v.dumps_canonical(true));
                        let rs_field = rs_attack.get(field).map(|v| v.dumps_canonical(true));
                        if py_field != rs_field {
                            differing.push(field);
                        }
                    }
                    result.mismatches.push(format!(
                        "attack {attack_id} decision record differs in fields: {}",
                        differing.join(",")
                    ));
                }
            }
            _ => {
                result.canonical_equal = false;
            }
        }
        let refused = py_attack
            .get("refused")
            .and_then(J::as_bool)
            .unwrap_or(false);
        if refused {
            result.attacks_refused += 1;
        } else {
            result.attacks_not_refused += 1;
        }
        compare_attack_raw_fields(attack_id, py_attack, rs_attack, &mut result);
    }
    // Refused counts from the native side as well, fail closed on disagreement.
    let native_refused = rs_attacks
        .iter()
        .filter(|a| a.get("refused").and_then(J::as_bool) == Some(true))
        .count();
    if native_refused != result.attacks_refused {
        result.mismatches.push(format!(
            "refused count differs: python={} native={native_refused}",
            result.attacks_refused
        ));
        result.canonical_equal = false;
    }
    let py_counts = python.get("counts");
    result.categories_covered = py_counts
        .and_then(|c| c.get("categories_covered"))
        .and_then(J::as_i64);
    result.categories_required = py_counts
        .and_then(|c| c.get("categories_required"))
        .and_then(J::as_i64);
    result
}

fn redteam_diff_j(entry: &RedteamDiffEntry, suite: &str) -> J {
    J::obj(vec![
        ("suite", J::str(suite)),
        ("attack_id", J::str(entry.attack_id.clone())),
        ("field", J::str(entry.field.clone())),
        ("classification", J::str(entry.classification.clone())),
        ("python_sha256", J::str(entry.python_sha256.clone())),
        ("native_sha256", J::str(entry.native_sha256.clone())),
        ("python_value", J::str(entry.python_value.clone())),
        ("native_value", J::str(entry.native_value.clone())),
        ("note", J::str(entry.note.clone())),
    ])
}

// ---------------------------------------------------------------------------
// Replay execution
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ReplayOptions {
    pub root: PathBuf,
    pub manifest: PathBuf,
    pub out_json: PathBuf,
    pub out_md: PathBuf,
    pub raw_dir: PathBuf,
    pub ledger_path: PathBuf,
    pub python: String,
    pub native_bin_dir: PathBuf,
    pub work_dir: PathBuf,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone)]
struct ExecOutcome {
    rc: i64,
    timed_out: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

#[derive(Debug, Clone)]
struct ExecData {
    outcome: ExecOutcome,
    stdout_raw: String,
    stderr_raw: String,
}

#[derive(Debug, Clone)]
struct ArtifactData {
    label: String,
    path_display: String,
    python_exists: bool,
    native_exists: bool,
    python_data: Option<Vec<u8>>,
    native_data: Option<Vec<u8>>,
    python_raw: Option<String>,
    native_raw: Option<String>,
}

struct BytePairData {
    python: ExecData,
    native: ExecData,
    artifacts: Vec<ArtifactData>,
}

fn default_repo_root() -> PathBuf {
    if let Ok(value) = std::env::var("TEKMERION_REPO_ROOT") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest.is_dir() {
        manifest
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

fn arg_path(root: &Path, path: &Path) -> String {
    let root_real = gov_util::realpath_py(root);
    let path_real = gov_util::realpath_py(path);
    match path_real.strip_prefix(&root_real) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn run_command(
    exe: &str,
    args: &[String],
    cwd: &Path,
    envs: &[(String, String)],
    timeout_ms: u64,
) -> Result<ExecOutcome, String> {
    let mut argv = vec![exe.to_string()];
    argv.extend(args.iter().cloned());
    let options = SubprocessOptions {
        cwd: Some(cwd.to_path_buf()),
        timeout_ms: Some(timeout_ms),
        max_output_bytes: 16 * 1024 * 1024,
        new_process_group: true,
        stdin_null: true,
        env_clear: false,
        envs: envs.to_vec(),
        kill_grace_ms: 500,
    };
    let output = subprocess::run(&argv, &options).map_err(|err| err.message)?;
    if output.stdout_truncated || output.stderr_truncated {
        return Err(format!(
            "subprocess output exceeded 16 MiB bound: {}",
            argv.join(" ")
        ));
    }
    Ok(ExecOutcome {
        rc: output.exit_code.unwrap_or(-1) as i64,
        timed_out: output.timed_out,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn save_raw(
    raw_dir: &Path,
    case: &str,
    label: &str,
    suffix: &str,
    bytes: &[u8],
) -> Result<String, String> {
    let rel = format!("{case}/{label}.{suffix}");
    let path = raw_dir.join(&rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    fs::write(&path, bytes).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(rel)
}

fn python_env() -> Vec<(String, String)> {
    vec![("PYTHONDONTWRITEBYTECODE".to_string(), "1".to_string())]
}

fn native_env(root: &Path, native_bin_dir: &Path) -> Vec<(String, String)> {
    vec![
        (
            "TEKMERION_REPO_ROOT".to_string(),
            root.to_string_lossy().into_owned(),
        ),
        (
            "TEKMERION_BIN_DIR".to_string(),
            native_bin_dir.to_string_lossy().into_owned(),
        ),
    ]
}

fn file_record(root: &Path, rel: &str) -> J {
    let full = root.join(rel);
    match fs::read(&full) {
        Ok(bytes) => J::obj(vec![
            ("path", J::str(rel)),
            ("exists", J::bool(true)),
            ("bytes", J::int(bytes.len() as i64)),
            ("sha256", J::str(sha256::hex(&bytes))),
        ]),
        Err(_) => J::obj(vec![("path", J::str(rel)), ("exists", J::bool(false))]),
    }
}

fn hash_inputs(root: &Path, paths: &[String]) -> J {
    let mut seen = BTreeMap::new();
    let mut out = Vec::new();
    for path in paths {
        if seen.insert(path.clone(), ()).is_none() {
            out.push(file_record(root, path));
        }
    }
    J::Arr(out)
}

fn oracle_j(entry: Option<&OracleEntry>) -> J {
    match entry {
        Some(entry) => J::obj(vec![
            ("path", J::str(entry.path.clone())),
            ("sha256", J::str(entry.sha256.clone())),
            ("bytes", J::int(entry.bytes as i64)),
            ("retention", J::str(entry.retention.clone())),
        ]),
        None => J::Null,
    }
}

fn exec_j(data: &ExecData) -> J {
    J::obj(vec![
        ("rc", J::int(data.outcome.rc)),
        ("timed_out", J::bool(data.outcome.timed_out)),
        ("stdout_bytes", J::int(data.outcome.stdout.len() as i64)),
        ("stdout_sha256", J::str(sha256::hex(&data.outcome.stdout))),
        ("stderr_bytes", J::int(data.outcome.stderr.len() as i64)),
        ("stderr_sha256", J::str(sha256::hex(&data.outcome.stderr))),
        ("stdout_raw", J::str(data.stdout_raw.clone())),
        ("stderr_raw", J::str(data.stderr_raw.clone())),
    ])
}

fn artifact_j(artifact: &ArtifactData) -> J {
    let equal = artifact.python_exists == artifact.native_exists
        && artifact.python_data == artifact.native_data;
    let opt_bytes = |data: &Option<Vec<u8>>| match data {
        Some(bytes) => J::int(bytes.len() as i64),
        None => J::Null,
    };
    let opt_sha = |data: &Option<Vec<u8>>| match data {
        Some(bytes) => J::str(sha256::hex(bytes)),
        None => J::Null,
    };
    let opt_raw = |raw: &Option<String>| match raw {
        Some(text) => J::str(text.clone()),
        None => J::Null,
    };
    J::obj(vec![
        ("label", J::str(artifact.label.clone())),
        ("path", J::str(artifact.path_display.clone())),
        ("python_exists", J::bool(artifact.python_exists)),
        ("native_exists", J::bool(artifact.native_exists)),
        ("python_bytes", opt_bytes(&artifact.python_data)),
        ("native_bytes", opt_bytes(&artifact.native_data)),
        ("python_sha256", opt_sha(&artifact.python_data)),
        ("native_sha256", opt_sha(&artifact.native_data)),
        ("equal", J::bool(equal)),
        ("python_raw", opt_raw(&artifact.python_raw)),
        ("native_raw", opt_raw(&artifact.native_raw)),
    ])
}

fn mismatch_j(case: &str, field: &str, detail: String) -> J {
    J::obj(vec![
        ("case", J::str(case)),
        ("field", J::str(field)),
        ("detail", J::str(detail)),
    ])
}

fn parse_json_bytes(bytes: &[u8], label: &str) -> Result<J, String> {
    let text = std::str::from_utf8(bytes).map_err(|err| format!("{label}: not UTF-8: {err}"))?;
    py_json::parse(text, ParseOptions::strict_duplicates_only())
        .map_err(|err| format!("{label}: invalid JSON: {err:?}"))
}

fn artifact_python_data<'a>(data: &'a BytePairData, label: &str) -> Option<&'a [u8]> {
    data.artifacts
        .iter()
        .find(|artifact| artifact.label == label)
        .and_then(|artifact| artifact.python_data.as_deref())
}

fn counts_summary(counts: &J) -> String {
    let Some(members) = counts.as_obj() else {
        return counts.dumps_canonical(true);
    };
    let mut parts = Vec::new();
    for (key, value) in members {
        let rendered = match value {
            J::Str(text) => format!("{key}={text}"),
            J::Bool(value) => format!("{key}={}", if *value { "true" } else { "false" }),
            J::Int(value) => format!("{key}={value}"),
            J::UInt(value) => format!("{key}={value}"),
            J::Null => format!("{key}=null"),
            J::Arr(items) => format!("{key}=[{}]", items.len()),
            J::Obj(items) => format!("{key}={{{}}}", items.len()),
            J::BigInt(text) => format!("{key}={text}"),
            J::Float(value) => format!("{key}={value}"),
            J::IntKeyObj(items) => format!("{key}={{{}}}", items.len()),
        };
        parts.push(rendered);
    }
    let joined = parts.join(" ");
    if joined.len() > 220 {
        format!("{}...", &joined[..220])
    } else {
        joined
    }
}

type CountsFn = fn(&Path, &BytePairData) -> Result<J, String>;

#[allow(clippy::too_many_arguments)]
fn run_byte_case(
    root: &Path,
    raw_dir: &Path,
    python: &str,
    native_bin_dir: &Path,
    timeout_ms: u64,
    name: &str,
    tool: &str,
    args: &[String],
    artifact_specs: &[(String, PathBuf)],
    input_paths: &[String],
    oracle: Option<&OracleEntry>,
    counts_fn: CountsFn,
    notes: &str,
) -> Result<(J, Vec<J>), String> {
    let mut mismatches: Vec<J> = Vec::new();
    let mut python_args = vec![format!("tools/{tool}.py")];
    python_args.extend(args.iter().cloned());
    let py_env = python_env();
    let rs_env = native_env(root, native_bin_dir);
    let mut py_outcome: Option<ExecData> = None;
    let mut rs_outcome: Option<ExecData> = None;
    let mut artifacts: Vec<ArtifactData> = Vec::new();
    let mut pipeline_error: Option<String> = None;

    for (_, path) in artifact_specs {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
        }
        if path.exists() {
            fs::remove_file(path).map_err(|err| format!("{}: {err}", path.display()))?;
        }
    }

    match run_command(python, &python_args, root, &py_env, timeout_ms) {
        Ok(outcome) => {
            let stdout_raw = save_raw(raw_dir, name, "python", "stdout", &outcome.stdout)?;
            let stderr_raw = save_raw(raw_dir, name, "python", "stderr", &outcome.stderr)?;
            py_outcome = Some(ExecData {
                outcome,
                stdout_raw,
                stderr_raw,
            });
        }
        Err(err) => pipeline_error = Some(format!("python oracle launch failed: {err}")),
    }
    for (label, path) in artifact_specs {
        let exists = path.is_file();
        let data = if exists {
            Some(fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?)
        } else {
            None
        };
        let raw = match &data {
            Some(bytes) => Some(save_raw(raw_dir, name, "python", label, bytes)?),
            None => None,
        };
        if path.exists() {
            fs::remove_file(path).map_err(|err| format!("{}: {err}", path.display()))?;
        }
        artifacts.push(ArtifactData {
            label: label.clone(),
            path_display: arg_path(root, path),
            python_exists: exists,
            native_exists: false,
            python_data: data,
            native_data: None,
            python_raw: raw,
            native_raw: None,
        });
    }

    if pipeline_error.is_none() {
        let native_exe = native_bin_dir.join(tool).to_string_lossy().into_owned();
        match run_command(&native_exe, args, root, &rs_env, timeout_ms) {
            Ok(outcome) => {
                let stdout_raw = save_raw(raw_dir, name, "native", "stdout", &outcome.stdout)?;
                let stderr_raw = save_raw(raw_dir, name, "native", "stderr", &outcome.stderr)?;
                rs_outcome = Some(ExecData {
                    outcome,
                    stdout_raw,
                    stderr_raw,
                });
            }
            Err(err) => pipeline_error = Some(format!("native binary launch failed: {err}")),
        }
        for artifact in artifacts.iter_mut() {
            let path = artifact_specs
                .iter()
                .find(|(label, _)| *label == artifact.label)
                .map(|(_, path)| path.clone())
                .unwrap_or_default();
            let exists = path.is_file();
            let data = if exists {
                Some(fs::read(&path).map_err(|err| format!("{}: {err}", path.display()))?)
            } else {
                None
            };
            let raw = match &data {
                Some(bytes) => Some(save_raw(raw_dir, name, "native", &artifact.label, bytes)?),
                None => None,
            };
            artifact.native_exists = exists;
            artifact.native_data = data;
            artifact.native_raw = raw;
        }
    }

    let Some(py) = py_outcome else {
        let error =
            pipeline_error.unwrap_or_else(|| "python oracle produced no output".to_string());
        mismatches.push(mismatch_j(name, "pipeline", error.clone()));
        let case = byte_case_j(
            name,
            tool,
            args,
            root,
            input_paths,
            oracle,
            None,
            None,
            &artifacts,
            J::obj(vec![("error", J::str(error))]),
            false,
            &mismatches,
            notes,
        );
        return Ok((case, mismatches));
    };
    let Some(rs) = rs_outcome else {
        let error =
            pipeline_error.unwrap_or_else(|| "native binary produced no output".to_string());
        mismatches.push(mismatch_j(name, "pipeline", error.clone()));
        let case = byte_case_j(
            name,
            tool,
            args,
            root,
            input_paths,
            oracle,
            Some(&py),
            None,
            &artifacts,
            J::obj(vec![("error", J::str(error))]),
            false,
            &mismatches,
            notes,
        );
        return Ok((case, mismatches));
    };

    let rc_equal = py.outcome.rc == rs.outcome.rc;
    let stdout_equal = py.outcome.stdout == rs.outcome.stdout;
    let stderr_equal = py.outcome.stderr == rs.outcome.stderr;
    let timed_out = py.outcome.timed_out || rs.outcome.timed_out;
    let artifacts_equal = artifacts
        .iter()
        .all(|a| a.python_exists == a.native_exists && a.python_data == a.native_data);
    if !rc_equal {
        mismatches.push(mismatch_j(
            name,
            "rc",
            format!("python={} native={}", py.outcome.rc, rs.outcome.rc),
        ));
    }
    if !stdout_equal {
        mismatches.push(mismatch_j(
            name,
            "stdout",
            format!(
                "python_bytes={} python_sha256={} native_bytes={} native_sha256={}",
                py.outcome.stdout.len(),
                sha256::hex(&py.outcome.stdout),
                rs.outcome.stdout.len(),
                sha256::hex(&rs.outcome.stdout)
            ),
        ));
    }
    if !stderr_equal {
        mismatches.push(mismatch_j(
            name,
            "stderr",
            format!(
                "python_bytes={} python_sha256={} native_bytes={} native_sha256={}",
                py.outcome.stderr.len(),
                sha256::hex(&py.outcome.stderr),
                rs.outcome.stderr.len(),
                sha256::hex(&rs.outcome.stderr)
            ),
        ));
    }
    if !artifacts_equal {
        for artifact in &artifacts {
            if artifact.python_exists != artifact.native_exists
                || artifact.python_data != artifact.native_data
            {
                mismatches.push(mismatch_j(
                    name,
                    &format!("artifact:{}", artifact.label),
                    format!(
                        "python_exists={} native_exists={} python_bytes={:?} native_bytes={:?} python_sha256={:?} native_sha256={:?}",
                        artifact.python_exists,
                        artifact.native_exists,
                        artifact.python_data.as_ref().map(|d| d.len()),
                        artifact.native_data.as_ref().map(|d| d.len()),
                        artifact.python_data.as_ref().map(|d| sha256::hex(d)),
                        artifact.native_data.as_ref().map(|d| sha256::hex(d)),
                    ),
                ));
            }
        }
    }
    if timed_out {
        mismatches.push(mismatch_j(
            name,
            "timeout",
            format!("bounded timeout {} ms exceeded", timeout_ms),
        ));
    }
    let data = BytePairData {
        python: py,
        native: rs,
        artifacts,
    };
    let mut counts_ok = true;
    let counts = match counts_fn(root, &data) {
        Ok(counts) => counts,
        Err(error) => {
            counts_ok = false;
            mismatches.push(mismatch_j(name, "counts", error.clone()));
            J::obj(vec![("error", J::str(error))])
        }
    };
    let cmp_ok = rc_equal && stdout_equal && stderr_equal && artifacts_equal && !timed_out;
    let case = byte_case_j(
        name,
        tool,
        args,
        root,
        input_paths,
        oracle,
        Some(&data.python),
        Some(&data.native),
        &data.artifacts,
        counts,
        cmp_ok && counts_ok,
        &mismatches,
        notes,
    );
    Ok((case, mismatches))
}

#[allow(clippy::too_many_arguments)]
fn byte_case_j(
    name: &str,
    tool: &str,
    args: &[String],
    root: &Path,
    input_paths: &[String],
    oracle: Option<&OracleEntry>,
    python: Option<&ExecData>,
    native: Option<&ExecData>,
    artifacts: &[ArtifactData],
    counts: J,
    passed: bool,
    mismatches: &[J],
    notes: &str,
) -> J {
    let (rc_equal, stdout_equal, stderr_equal, timed_out, artifacts_equal) = match (python, native)
    {
        (Some(py), Some(rs)) => (
            py.outcome.rc == rs.outcome.rc,
            py.outcome.stdout == rs.outcome.stdout,
            py.outcome.stderr == rs.outcome.stderr,
            py.outcome.timed_out || rs.outcome.timed_out,
            artifacts
                .iter()
                .all(|a| a.python_exists == a.native_exists && a.python_data == a.native_data),
        ),
        _ => (false, false, false, false, false),
    };
    let byte_identical = rc_equal && stdout_equal && stderr_equal && artifacts_equal && !timed_out;
    let case_mismatches: Vec<J> = mismatches
        .iter()
        .filter(|m| m.get("case").and_then(J::as_str) == Some(name))
        .cloned()
        .collect();
    let _ = root;
    J::obj(vec![
        ("name", J::str(name)),
        ("kind", J::str("byte-identical")),
        ("tool", J::str(tool)),
        ("status", J::str(if passed { "pass" } else { "fail" })),
        ("notes", J::str(notes)),
        (
            "argv",
            J::Arr(args.iter().map(|a| J::str(a.clone())).collect()),
        ),
        ("oracle", oracle_j(oracle)),
        ("inputs", hash_inputs(root, input_paths)),
        ("python", python.map(exec_j).unwrap_or(J::Null)),
        ("native", native.map(exec_j).unwrap_or(J::Null)),
        (
            "artifacts",
            J::Arr(artifacts.iter().map(artifact_j).collect()),
        ),
        ("counts", counts.clone()),
        ("counts_summary", J::str(counts_summary(&counts))),
        (
            "comparison",
            J::obj(vec![
                ("rc_equal", J::bool(rc_equal)),
                ("stdout_equal", J::bool(stdout_equal)),
                ("stderr_equal", J::bool(stderr_equal)),
                ("artifacts_equal", J::bool(artifacts_equal)),
                ("timed_out", J::bool(timed_out)),
                ("byte_identical", J::bool(byte_identical)),
            ]),
        ),
        ("mismatches", J::Arr(case_mismatches)),
    ])
}

// ---- per-case counts extractors -------------------------------------------

fn extract_i64_after(text: &str, needle: &str) -> Option<i64> {
    let start = text.find(needle)? + needle.len();
    let digits: String = text[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse::<i64>().ok()
}

fn counts_sealed_report(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let bytes = artifact_python_data(data, "json")
        .ok_or_else(|| "sealed_report JSON artifact missing".to_string())?;
    let doc = parse_json_bytes(bytes, "sealed_report JSON")?;
    let total = doc
        .get("total")
        .ok_or_else(|| "sealed_report total missing".to_string())?;
    let targets = total
        .get("targets")
        .and_then(J::as_i64)
        .ok_or("total.targets missing")?;
    let populations = doc
        .get("populations")
        .and_then(J::as_obj)
        .map(|p| p.len() as i64)
        .unwrap_or(0);
    Ok(J::obj(vec![
        ("rows", J::int(targets)),
        ("targets", J::int(targets)),
        ("populations", J::int(populations)),
        (
            "emitted",
            J::int(total.get("emitted").and_then(J::as_i64).unwrap_or(0)),
        ),
        (
            "refused",
            J::int(total.get("refused").and_then(J::as_i64).unwrap_or(0)),
        ),
        (
            "crashed",
            J::int(total.get("crashed").and_then(J::as_i64).unwrap_or(0)),
        ),
        (
            "expectation_correct",
            J::int(
                total
                    .get("expectation_correct")
                    .and_then(J::as_i64)
                    .unwrap_or(0),
            ),
        ),
        (
            "sources",
            J::int(
                doc.get("sources")
                    .and_then(J::as_arr)
                    .map(|a| a.len() as i64)
                    .unwrap_or(0),
            ),
        ),
    ]))
}

fn counts_self_status(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let text = String::from_utf8_lossy(&data.python.outcome.stdout).into_owned();
    let official = extract_i64_after(&text, "official_accepted=")
        .ok_or_else(|| "official_accepted count missing".to_string())?;
    let mut members = vec![
        ("official_accepted", J::int(official)),
        (
            "self_contained_accepted",
            J::int(extract_i64_after(&text, "self_contained_accepted=").unwrap_or(-1)),
        ),
        (
            "pending_repair_unbound",
            J::int(extract_i64_after(&text, "pending_repair_unbound=").unwrap_or(-1)),
        ),
    ];
    if let Some(value) = extract_i64_after(&text, "distinct_unbound_identifiers=") {
        members.push(("distinct_unbound_identifiers", J::int(value)));
    }
    if let Some(value) = extract_i64_after(&text, "unbound_identifier_occurrences=") {
        members.push(("unbound_identifier_occurrences", J::int(value)));
    }
    if let Some(bytes) = artifact_python_data(data, "json") {
        let doc = parse_json_bytes(bytes, "self_containment_status JSON")?;
        let rows = doc
            .get("rows")
            .and_then(J::as_arr)
            .map(|rows| rows.len() as i64)
            .unwrap_or(0);
        members.push(("rows", J::int(rows)));
    }
    Ok(J::obj(members))
}

fn counts_select(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let bytes = artifact_python_data(data, "manifest")
        .ok_or_else(|| "select_sealed_targets artifact missing".to_string())?;
    let doc = parse_json_bytes(bytes, "select_sealed_targets JSON")?;
    let candidate_count = doc
        .get("candidate_count")
        .and_then(J::as_i64)
        .ok_or("candidate_count missing")?;
    let targets = doc
        .get("targets")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .ok_or("targets missing")?;
    let touched = doc
        .get("touched_ops")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let exclusions = doc
        .get("exclusions")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    Ok(J::obj(vec![
        ("candidate_count", J::int(candidate_count)),
        ("selected", J::int(targets)),
        ("targets", J::int(targets)),
        ("touched_ops", J::int(touched)),
        ("exclusions", J::int(exclusions)),
    ]))
}

fn counts_classify(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let bytes = artifact_python_data(data, "strata")
        .ok_or_else(|| "classify_sealed_targets artifact missing".to_string())?;
    let doc = parse_json_bytes(bytes, "classify_sealed_targets JSON")?;
    let targets = doc
        .get("targets")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .ok_or("targets missing")?;
    let mut out = vec![("targets".to_string(), J::int(targets))];
    if let Some(counts) = doc.get("stratum_counts").and_then(J::as_obj) {
        for (name, value) in counts {
            if let Some(n) = value.as_i64() {
                out.push((format!("stratum_{name}"), J::int(n)));
            }
        }
    }
    if let Some(sha) = doc.get("manifest_sha256").and_then(J::as_str) {
        out.push(("manifest_sha256".to_string(), J::str(sha)));
    }
    Ok(J::Obj(out))
}

fn counts_reserve_pair(_root: &Path, data: &BytePairData) -> Result<J, String> {
    if data.python.outcome.rc != 0 {
        return Ok(J::obj(vec![
            ("pair_valid", J::bool(false)),
            ("refused", J::bool(true)),
            ("rows", J::int(0)),
        ]));
    }
    let doc = parse_json_bytes(&data.python.outcome.stdout, "reserve_populations stdout")?;
    let rows = doc
        .get("rows")
        .and_then(J::as_arr)
        .ok_or("reserve_populations rows missing")?;
    let counts = doc.get("counts").cloned().unwrap_or(J::Null);
    let mut state_counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        let state = row
            .get("eligibility_state")
            .and_then(J::as_str)
            .unwrap_or("<missing>")
            .to_string();
        *state_counts.entry(state).or_insert(0) += 1;
    }
    let states = J::Obj(
        state_counts
            .into_iter()
            .map(|(k, v)| (k, J::int(v)))
            .collect(),
    );
    let c = |key: &str| counts.get(key).and_then(J::as_i64).unwrap_or(-1);
    Ok(J::obj(vec![
        ("pair_valid", J::bool(true)),
        ("refused", J::bool(false)),
        ("rows", J::int(rows.len() as i64)),
        ("total", J::int(c("total"))),
        ("v4_eligible", J::int(c("v4_eligible"))),
        ("v4_ineligible", J::int(c("v4_ineligible"))),
        ("v4_witness_eligible", J::int(c("v4_witness_eligible"))),
        (
            "eligible_in_active_reserve",
            J::int(c("eligible_in_active_reserve")),
        ),
        ("spent_excluded", J::int(c("spent_excluded"))),
        ("voided_but_restored", J::int(c("voided_but_restored"))),
        ("states", states),
    ]))
}

fn counts_reserve_scope_default(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let doc = parse_json_bytes(&data.python.outcome.stdout, "reserve_scope stdout")?;
    let members = doc
        .as_obj()
        .ok_or_else(|| "reserve_scope summary is not an object".to_string())?;
    let mut with_witness = 0i64;
    let mut valid_total = 0i64;
    for (_, info) in members {
        if info.get("witness_present").and_then(J::as_bool) == Some(true) {
            with_witness += 1;
        }
        valid_total += info
            .get("valid_witness_count")
            .and_then(J::as_i64)
            .unwrap_or(0);
    }
    Ok(J::obj(vec![
        ("classes", J::int(members.len() as i64)),
        ("classes_with_witness", J::int(with_witness)),
        ("valid_witnesses", J::int(valid_total)),
    ]))
}

fn counts_reserve_scope_v4(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let doc = parse_json_bytes(&data.python.outcome.stdout, "reserve_scope v4 stdout")?;
    let rows = doc
        .get("rows")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let counts = doc.get("counts").cloned().unwrap_or(J::Null);
    Ok(J::obj(vec![
        ("rows", J::int(rows)),
        (
            "total",
            J::int(counts.get("total").and_then(J::as_i64).unwrap_or(-1)),
        ),
        (
            "eligible",
            J::int(counts.get("eligible").and_then(J::as_i64).unwrap_or(-1)),
        ),
        (
            "eligible_ids",
            J::int(
                doc.get("eligible_ids_sorted")
                    .and_then(J::as_arr)
                    .map(|a| a.len() as i64)
                    .unwrap_or(0),
            ),
        ),
    ]))
}

fn counts_reserve_v4_metadata(root: &Path, data: &BytePairData) -> Result<J, String> {
    let text = String::from_utf8_lossy(&data.python.outcome.stdout);
    let check_ok = text.contains("check: OK");
    let contracts =
        fs::read_to_string(root.join("research/axis-a/reserve-target-contracts-v4.json"))
            .map_err(|err| format!("contracts: {err}"))?;
    let contracts_doc = parse_json_bytes(contracts.as_bytes(), "contracts")?;
    let contract_rows = contracts_doc
        .get("rows")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let witnesses_text =
        fs::read_to_string(root.join("research/axis-a/reserve-shape-witnesses.json"))
            .map_err(|err| format!("witnesses: {err}"))?;
    let witnesses_doc = parse_json_bytes(witnesses_text.as_bytes(), "witnesses")?;
    let classes = witnesses_doc
        .get("classes")
        .and_then(J::as_obj)
        .map(|c| c.len() as i64)
        .unwrap_or(0);
    let mut annotated = 0i64;
    if let Some(classes_obj) = witnesses_doc.get("classes").and_then(J::as_obj) {
        for (_, entry) in classes_obj {
            if let Some(items) = entry.get("witnesses").and_then(J::as_arr) {
                for witness in items {
                    if witness.get("v4_metadata").map(|v| matches!(v, J::Obj(_))) == Some(true) {
                        annotated += 1;
                    }
                }
            }
        }
    }
    Ok(J::obj(vec![
        ("check_ok", J::bool(check_ok)),
        ("contracts_rows", J::int(contract_rows)),
        ("witness_classes", J::int(classes)),
        ("witnesses_annotated", J::int(annotated)),
    ]))
}

fn counts_proof_access(_root: &Path, data: &BytePairData) -> Result<J, String> {
    let doc = parse_json_bytes(&data.python.outcome.stdout, "proof_access status stdout")?;
    let roots = doc
        .get("roots")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let counts = doc.get("counts").cloned().unwrap_or(J::Null);
    let files = counts.get("files").cloned().unwrap_or(J::Null);
    let dirs = counts.get("dirs").cloned().unwrap_or(J::Null);
    Ok(J::obj(vec![
        (
            "locked",
            J::bool(doc.get("locked").and_then(J::as_bool).unwrap_or(false)),
        ),
        ("roots", J::int(roots)),
        ("files", files),
        ("dirs", dirs),
        ("status_rc", J::int(data.python.outcome.rc)),
        (
            "content_read",
            J::bool(doc.get("content_read").and_then(J::as_bool).unwrap_or(true)),
        ),
        (
            "state_manifest_used_for_locked",
            J::bool(
                doc.get("state_manifest_used_for_locked")
                    .and_then(J::as_bool)
                    .unwrap_or(true),
            ),
        ),
    ]))
}

// ---- proof-access synthetic fixtures --------------------------------------

fn chmod_mode(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|err| format!("chmod {:o} {}: {err}", mode, path.display()))
}

fn collect_tree(
    root: &Path,
    files: &mut Vec<PathBuf>,
    dirs: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|err| err.to_string())?.path();
            let meta =
                fs::symlink_metadata(&path).map_err(|err| format!("{}: {err}", path.display()))?;
            if meta.is_dir() {
                dirs.push(path.clone());
                stack.push(path);
            } else {
                files.push(path);
            }
        }
    }
    Ok(())
}

fn lock_fixture_tree(root: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect_tree(root, &mut files, &mut dirs)?;
    for file in &files {
        chmod_mode(file, 0o000)?;
    }
    dirs.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
    for dir in &dirs {
        chmod_mode(dir, 0o000)?;
    }
    chmod_mode(root, 0o000)
}

fn restore_fixture_tree(root: &Path) {
    fn restore_dir(dir: &Path) {
        let _ = chmod_mode(dir, 0o755);
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_dir() => restore_dir(&path),
                Ok(_) => {
                    let _ = chmod_mode(&path, 0o644);
                }
                Err(_) => {}
            }
        }
    }
    restore_dir(root);
}

fn fixture_file_record(root: &Path, path: &Path, role: &str, data: &[u8]) -> J {
    J::obj(vec![
        ("path", J::str(arg_path(root, path))),
        ("role", J::str(role)),
        ("sha256", J::str(sha256::hex(data))),
        ("bytes", J::int(data.len() as i64)),
    ])
}

fn setup_proof_fixture(
    root: &Path,
    work_dir: &Path,
    case_name: &str,
) -> Result<(PathBuf, PathBuf, Vec<J>), String> {
    let fixture_dir = work_dir.join(case_name);
    let repo = fixture_dir.join("repo");
    let proofs = repo.join(".bench/s2n-bignum/arm/proofs");
    let nested = proofs.join("sub");
    let ml = repo.join(".bench/ml_files");
    fs::create_dir_all(&nested).map_err(|err| format!("{}: {err}", nested.display()))?;
    fs::create_dir_all(&ml).map_err(|err| format!("{}: {err}", ml.display()))?;
    let top = proofs.join("top.ml");
    let inner = nested.join("inner.ml");
    let note = ml.join("note.txt");
    let payloads = [
        (
            &top,
            "(* synthetic proof-access fixture; not a real proof *)\n",
        ),
        (
            &inner,
            "(* synthetic nested proof-access fixture; not a real proof *)\n",
        ),
        (&note, "synthetic ml_files fixture; not a real proof\n"),
    ];
    let mut inputs = Vec::new();
    for (path, content) in &payloads {
        fs::write(path, content).map_err(|err| format!("{}: {err}", path.display()))?;
        inputs.push(fixture_file_record(
            root,
            path,
            "synthetic-fixture",
            content.as_bytes(),
        ));
    }
    Ok((fixture_dir, repo, inputs))
}

fn run_proof_access_case(
    root: &Path,
    raw_dir: &Path,
    work_dir: &Path,
    python: &str,
    native_bin_dir: &Path,
    timeout_ms: u64,
    case_name: &str,
    locked: bool,
    oracle: Option<&OracleEntry>,
) -> Result<(J, Vec<J>), String> {
    let (fixture_dir, repo, fixture_inputs) = setup_proof_fixture(root, work_dir, case_name)?;
    let repo_arg = arg_path(root, &repo);
    let args = vec!["--repo".to_string(), repo_arg, "status".to_string()];
    let run_result = (|| -> Result<(J, Vec<J>), String> {
        if locked {
            let proofs = repo.join(".bench/s2n-bignum/arm/proofs");
            let ml = repo.join(".bench/ml_files");
            lock_fixture_tree(&proofs)?;
            lock_fixture_tree(&ml)?;
        }
        run_byte_case(
            root,
            raw_dir,
            python,
            native_bin_dir,
            timeout_ms,
            case_name,
            "proof_access",
            &args,
            &[],
            &[],
            oracle,
            counts_proof_access,
            if locked {
                "synthetic locked proof-root fixture; status only, modes restored and fixture removed after replay"
            } else {
                "synthetic unlocked proof-root fixture; status only, fixture removed after replay"
            },
        )
    })();
    // Always restore modes before cleanup, including after launch failures.
    for dir in [
        repo.join(".bench/s2n-bignum/arm/proofs"),
        repo.join(".bench/ml_files"),
    ] {
        if dir.exists() {
            restore_fixture_tree(&dir);
        }
    }
    let (mut case, mismatches) = run_result?;
    case.insert("inputs", J::Arr(fixture_inputs));
    let _ = fs::remove_dir_all(&fixture_dir);
    Ok((case, mismatches))
}

// ---- red-team cases -------------------------------------------------------

fn run_redteam_case(
    root: &Path,
    raw_dir: &Path,
    python: &str,
    native_bin_dir: &Path,
    timeout_ms: u64,
    tool: &str,
    oracle: Option<&OracleEntry>,
) -> Result<(J, Vec<J>, Vec<J>), String> {
    let case_name = tool;
    let args = vec!["--json".to_string()];
    let mut python_args = vec![format!("tools/{tool}.py")];
    python_args.extend(args.iter().cloned());
    let py_env = python_env();
    let rs_env = native_env(root, native_bin_dir);
    let py_outcome = run_command(python, &python_args, root, &py_env, timeout_ms)?;
    let py_stdout_raw = save_raw(raw_dir, case_name, "python", "stdout", &py_outcome.stdout)?;
    let py_stderr_raw = save_raw(raw_dir, case_name, "python", "stderr", &py_outcome.stderr)?;
    let py = ExecData {
        outcome: py_outcome,
        stdout_raw: py_stdout_raw,
        stderr_raw: py_stderr_raw,
    };
    let native_exe = native_bin_dir.join(tool).to_string_lossy().into_owned();
    let rs_outcome = run_command(&native_exe, &args, root, &rs_env, timeout_ms)?;
    let rs_stdout_raw = save_raw(raw_dir, case_name, "native", "stdout", &rs_outcome.stdout)?;
    let rs_stderr_raw = save_raw(raw_dir, case_name, "native", "stderr", &rs_outcome.stderr)?;
    let rs = ExecData {
        outcome: rs_outcome,
        stdout_raw: rs_stdout_raw,
        stderr_raw: rs_stderr_raw,
    };
    let mut mismatches: Vec<J> = Vec::new();
    let rc_equal = py.outcome.rc == rs.outcome.rc;
    let stderr_equal = py.outcome.stderr == rs.outcome.stderr;
    let stdout_equal = py.outcome.stdout == rs.outcome.stdout;
    let timed_out = py.outcome.timed_out || rs.outcome.timed_out;
    if !rc_equal {
        mismatches.push(mismatch_j(
            case_name,
            "rc",
            format!("python={} native={}", py.outcome.rc, rs.outcome.rc),
        ));
    }
    if !stderr_equal {
        mismatches.push(mismatch_j(
            case_name,
            "stderr",
            format!(
                "python_sha256={} native_sha256={}",
                sha256::hex(&py.outcome.stderr),
                sha256::hex(&rs.outcome.stderr)
            ),
        ));
    }
    if timed_out {
        mismatches.push(mismatch_j(
            case_name,
            "timeout",
            format!("bounded timeout {timeout_ms} ms exceeded"),
        ));
    }
    let py_doc = parse_json_bytes(&py.outcome.stdout, "python redteam report");
    let rs_doc = parse_json_bytes(&rs.outcome.stdout, "native redteam report");
    let (comparison, py_doc) = match (py_doc, rs_doc) {
        (Ok(py_doc), Ok(rs_doc)) => {
            let comparison = compare_redteam_documents(&py_doc, &rs_doc, tool);
            (comparison, Some(py_doc))
        }
        (py_res, rs_res) => {
            let mut messages = Vec::new();
            match py_res {
                Ok(doc) => {
                    let _ = doc;
                }
                Err(err) => messages.push(format!("python report parse failed: {err}")),
            }
            match rs_res {
                Ok(doc) => {
                    let _ = doc;
                }
                Err(err) => messages.push(format!("native report parse failed: {err}")),
            }
            for message in &messages {
                mismatches.push(mismatch_j(case_name, "report-json", message.clone()));
            }
            (RedteamComparison::default(), None)
        }
    };
    for message in &comparison.mismatches {
        mismatches.push(mismatch_j(case_name, "redteam-decision", message.clone()));
    }
    let mut ledger_entries = Vec::new();
    for entry in &comparison.diffs {
        let j = redteam_diff_j(entry, tool);
        ledger_entries.push(j.clone());
    }
    let canonical_ok = comparison.canonical_equal
        && comparison.attack_order_equal
        && comparison.top_level_equal
        && comparison.counts_equal
        && comparison.mismatches.is_empty();
    let passed = rc_equal && stderr_equal && !timed_out && canonical_ok;
    let mut counts_members = vec![
        ("attacks", J::int(comparison.attacks_total as i64)),
        ("refused", J::int(comparison.attacks_refused as i64)),
        ("not_refused", J::int(comparison.attacks_not_refused as i64)),
        ("command_diffs", J::int(comparison.command_diffs as i64)),
        ("excerpt_exact", J::int(comparison.excerpt_exact as i64)),
        (
            "excerpt_documented",
            J::int(comparison.excerpt_documented as i64),
        ),
        (
            "evidence_sha256_diffs",
            J::int(comparison.evidence_sha_diffs as i64),
        ),
        ("diff_entries", J::int(comparison.diffs.len() as i64)),
    ];
    if let Some(value) = comparison.categories_covered {
        counts_members.push(("categories_covered", J::int(value)));
    }
    if let Some(value) = comparison.categories_required {
        counts_members.push(("categories_required", J::int(value)));
    }
    if let Some(doc) = &py_doc {
        if let Some(total) = doc
            .get("counts")
            .and_then(|c| c.get("total"))
            .and_then(J::as_i64)
        {
            counts_members.push(("reported_total", J::int(total)));
        }
    }
    let counts = J::obj(counts_members);
    let case_mismatches: Vec<J> = mismatches
        .iter()
        .filter(|m| m.get("case").and_then(J::as_str) == Some(case_name))
        .cloned()
        .collect();
    let mut documented_exceptions = Vec::new();
    for entry in &comparison.diffs {
        if entry.field == "evidence_excerpt" && entry.classification == "documented-exception" {
            documented_exceptions.push(J::str(entry.attack_id.clone()));
        }
    }
    let case = J::obj(vec![
        ("name", J::str(case_name)),
        ("kind", J::str("redteam-decision-canonical")),
        ("tool", J::str(tool)),
        (
            "status",
            J::str(if passed { "pass" } else { "fail" }),
        ),
        (
            "notes",
            J::str("canonical decision records compared byte-for-byte; raw differences recorded exactly in the diff ledger"),
        ),
        ("argv", J::Arr(args.iter().map(|a| J::str(a.clone())).collect())),
        ("oracle", oracle_j(oracle)),
        (
            "inputs",
            J::Arr(vec![file_record(root, &format!("tools/{tool}.py"))]),
        ),
        ("python", exec_j(&py)),
        ("native", exec_j(&rs)),
        ("counts", counts.clone()),
        ("counts_summary", J::str(counts_summary(&counts))),
        (
            "comparison",
            J::obj(vec![
                ("rc_equal", J::bool(rc_equal)),
                ("stdout_equal", J::bool(stdout_equal)),
                ("stderr_equal", J::bool(stderr_equal)),
                ("timed_out", J::bool(timed_out)),
                ("raw_byte_identical", J::bool(stdout_equal && rc_equal && stderr_equal)),
                ("decision_canonical_equal", J::bool(comparison.canonical_equal)),
                ("decision_fields", J::Arr(DECISION_FIELDS.iter().map(|f| J::str(*f)).collect())),
                ("python_decision_sha256", J::str(comparison.python_decision_sha256.clone())),
                ("native_decision_sha256", J::str(comparison.native_decision_sha256.clone())),
                ("attack_order_equal", J::bool(comparison.attack_order_equal)),
                ("top_level_equal", J::bool(comparison.top_level_equal)),
                ("counts_equal", J::bool(comparison.counts_equal)),
                ("command_diffs", J::int(comparison.command_diffs as i64)),
                ("excerpt_exact", J::int(comparison.excerpt_exact as i64)),
                ("excerpt_documented", J::int(comparison.excerpt_documented as i64)),
                ("evidence_sha256_diffs", J::int(comparison.evidence_sha_diffs as i64)),
                ("diff_entries", J::int(comparison.diffs.len() as i64)),
                ("documented_exception_ids", J::Arr(documented_exceptions)),
            ]),
        ),
        ("mismatches", J::Arr(case_mismatches)),
    ]);
    Ok((case, mismatches, ledger_entries))
}

// ---- report rendering -----------------------------------------------------

fn j_str(value: &J, key: &str) -> String {
    value.get(key).and_then(J::as_str).unwrap_or("").to_string()
}

fn j_bool(value: &J, key: &str) -> bool {
    value.get(key).and_then(J::as_bool).unwrap_or(false)
}

fn j_int(value: &J, key: &str) -> i64 {
    value.get(key).and_then(J::as_i64).unwrap_or(-1)
}

fn render_replay_md(report: &J) -> String {
    let mut out = String::new();
    out.push_str("# Oracle parity replay\n\n");
    out.push_str(&format!(
        "- task: `{TASK_ID}`\n- schema: `{}`\n",
        j_str(report, "schema")
    ));
    if let Some(manifest) = report.get("manifest") {
        out.push_str(&format!(
            "- manifest: `{}` (sha256 `{}`, {} bytes, {} oracles)\n",
            j_str(manifest, "path"),
            j_str(manifest, "sha256"),
            j_int(manifest, "bytes"),
            j_int(manifest, "oracles")
        ));
    }
    if let Some(summary) = report.get("summary") {
        out.push_str(&format!(
            "- cases: {} total, {} passed, {} failed\n",
            j_int(summary, "cases_total"),
            j_int(summary, "cases_passed"),
            j_int(summary, "cases_failed")
        ));
        out.push_str(&format!(
            "- comparisons: {} byte-identical, {} red-team decision-canonical, {} reserve pair cases ({} valid, {} refused identically)\n",
            j_int(summary, "byte_identical_cases"),
            j_int(summary, "decision_canonical_cases"),
            j_int(summary, "reserve_pair_cases"),
            j_int(summary, "reserve_pair_valid"),
            j_int(summary, "reserve_pair_refused"),
        ));
        out.push_str(&format!(
            "- mismatches: {}; red-team raw diff ledger entries: {}\n\n",
            j_int(summary, "mismatches"),
            j_int(summary, "redteam_diff_entries")
        ));
    }
    out.push_str(&format!(
        "- raw outputs: `{}`\n- exact diff ledger: `{}`\n\n",
        j_str(report, "raw_dir"),
        j_str(report, "ledger_path")
    ));
    out.push_str("## Per-case matrix\n\n");
    out.push_str("| case | kind | py rc | native rc | comparison | counts | status |\n");
    out.push_str("|---|---|---:|---:|---|---|---|\n");
    if let Some(cases) = report.get("cases").and_then(J::as_arr) {
        for case in cases {
            let kind = j_str(case, "kind");
            let py_rc = case.get("python").map(|v| j_int(v, "rc")).unwrap_or(-1);
            let rs_rc = case.get("native").map(|v| j_int(v, "rc")).unwrap_or(-1);
            let comparison = if kind == "byte-identical" {
                let cmp = case.get("comparison");
                let exact = cmp.map(|c| j_bool(c, "byte_identical")).unwrap_or(false);
                if exact {
                    "byte-identical".to_string()
                } else {
                    let mut parts = Vec::new();
                    if let Some(c) = cmp {
                        for (key, label) in [
                            ("rc_equal", "rc"),
                            ("stdout_equal", "stdout"),
                            ("stderr_equal", "stderr"),
                            ("artifacts_equal", "artifacts"),
                        ] {
                            if !j_bool(c, key) {
                                parts.push(format!("{label} differs"));
                            }
                        }
                    }
                    if parts.is_empty() {
                        "MISMATCH".to_string()
                    } else {
                        format!("MISMATCH: {}", parts.join(", "))
                    }
                }
            } else {
                let cmp = case.get("comparison");
                let canonical = cmp
                    .map(|c| j_bool(c, "decision_canonical_equal"))
                    .unwrap_or(false);
                let raw_eq = cmp
                    .map(|c| j_bool(c, "raw_byte_identical"))
                    .unwrap_or(false);
                let diffs = cmp.map(|c| j_int(c, "diff_entries")).unwrap_or(0);
                if canonical && raw_eq {
                    "decision-canonical (raw byte-identical)".to_string()
                } else if canonical {
                    format!("decision-canonical; documented raw diffs={diffs}")
                } else {
                    "MISMATCH: decision canonical differs".to_string()
                }
            };
            let counts = j_str(case, "counts_summary").replace('|', "\\|");
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {} | {} |\n",
                j_str(case, "name"),
                kind,
                py_rc,
                rs_rc,
                comparison,
                counts,
                j_str(case, "status")
            ));
        }
    }
    out.push_str("\n## Red-team raw difference ledger\n\n");
    out.push_str("Decision fields compared canonically and byte-identically: `");
    out.push_str(&DECISION_FIELDS.join("`, `"));
    out.push_str("`.\n\n");
    if let Some(cases) = report.get("cases").and_then(J::as_arr) {
        for case in cases {
            if j_str(case, "kind") != "redteam-decision-canonical" {
                continue;
            }
            if let Some(cmp) = case.get("comparison") {
                out.push_str(&format!(
                    "- `{}`: attacks={} decision_sha256={} command_diffs={} excerpt_exact={} excerpt_documented={} evidence_sha256_diffs={} documented_exception_ids={}\n",
                    j_str(case, "name"),
                    case.get("counts").map(|c| j_int(c, "attacks")).unwrap_or(-1),
                    j_str(cmp, "python_decision_sha256"),
                    j_int(cmp, "command_diffs"),
                    j_int(cmp, "excerpt_exact"),
                    j_int(cmp, "excerpt_documented"),
                    j_int(cmp, "evidence_sha256_diffs"),
                    cmp.get("documented_exception_ids")
                        .map(|v| v.dumps_default(false))
                        .unwrap_or_else(|| "[]".into())
                ));
            }
        }
    }
    out.push_str("\nThe full exact per-attack raw diff ledger (python/native values and SHA-256 digests) is written to the ledger JSON named above; no raw field is normalized away.\n\n");
    out.push_str("## Mismatch ledger\n\n");
    if let Some(mismatches) = report.get("mismatch_ledger").and_then(J::as_arr) {
        if mismatches.is_empty() {
            out.push_str("None. Every replay case passed.\n\n");
        } else {
            out.push_str("| case | field | detail |\n|---|---|---|\n");
            for entry in mismatches {
                out.push_str(&format!(
                    "| `{}` | {} | {} |\n",
                    j_str(entry, "case"),
                    j_str(entry, "field"),
                    j_str(entry, "detail").replace('|', "\\|")
                ));
            }
            out.push('\n');
        }
    }
    out.push_str("## Honest limits\n\n");
    if let Some(limits) = report.get("honest_limits").and_then(J::as_arr) {
        for limit in limits {
            if let Some(text) = limit.as_str() {
                out.push_str(&format!("- {text}\n"));
            }
        }
    }
    out
}

fn write_report_files(options: &ReplayOptions, report: &J, ledger: &J) -> Result<(), String> {
    for path in [&options.out_json, &options.out_md, &options.ledger_path] {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
            }
        }
    }
    let json_text = format!("{}\n", report.dumps_pretty(2, true, false));
    fs::write(&options.out_json, json_text)
        .map_err(|err| format!("{}: {err}", options.out_json.display()))?;
    let md_text = render_replay_md(report);
    fs::write(&options.out_md, md_text)
        .map_err(|err| format!("{}: {err}", options.out_md.display()))?;
    let ledger_text = format!("{}\n", ledger.dumps_pretty(2, true, false));
    fs::write(&options.ledger_path, ledger_text)
        .map_err(|err| format!("{}: {err}", options.ledger_path.display()))?;
    Ok(())
}

/// Run the exhaustive recorded-input replay. Returns 0 when every case passes
/// and 1 when any mismatch was recorded (the ledger is still written).
pub fn replay(options: &ReplayOptions) -> Result<i32, String> {
    let root = gov_util::realpath_py(&options.root);
    let manifest_path = if options.manifest.is_absolute() {
        options.manifest.clone()
    } else {
        root.join(&options.manifest)
    };
    let freeze = verify_freeze(&root, &options.manifest);
    if !freeze.ok() {
        let mut message = String::from("frozen oracle manifest verification failed:\n");
        for problem in &freeze.problems {
            message.push_str(&format!("  {}\n", problem.render()));
        }
        return Err(message.trim_end().to_string());
    }
    let manifest = load_manifest(&manifest_path)
        .map_err(|errors| format!("manifest re-load failed: {}", errors.join("; ")))?;
    let raw_dir = options.raw_dir.clone();
    if raw_dir.exists() {
        fs::remove_dir_all(&raw_dir).map_err(|err| format!("{}: {err}", raw_dir.display()))?;
    }
    fs::create_dir_all(&raw_dir).map_err(|err| format!("{}: {err}", raw_dir.display()))?;
    let work_dir = options.work_dir.clone();
    if work_dir.exists() {
        // Restore any fixture modes left from an interrupted run before removal.
        for name in ["proof_access_status_unlocked", "proof_access_status_locked"] {
            let repo = work_dir.join(name).join("repo");
            for dir in [
                repo.join(".bench/s2n-bignum/arm/proofs"),
                repo.join(".bench/ml_files"),
            ] {
                if dir.exists() {
                    restore_fixture_tree(&dir);
                }
            }
        }
        fs::remove_dir_all(&work_dir).map_err(|err| format!("{}: {err}", work_dir.display()))?;
    }
    fs::create_dir_all(&work_dir).map_err(|err| format!("{}: {err}", work_dir.display()))?;

    let native_bin_dir = gov_util::realpath_py(&options.native_bin_dir);
    let python = options.python.clone();
    let timeout_ms = options.timeout_ms;
    let mut cases: Vec<J> = Vec::new();
    let mut mismatches: Vec<J> = Vec::new();
    let mut redteam_ledger: Vec<J> = Vec::new();

    // 1. sealed_report (JSON + Markdown artifacts, same paths sequentially)
    {
        let case_name = "sealed_report";
        let out_json = work_dir.join("sealed_report/out.json");
        let out_md = work_dir.join("sealed_report/out.md");
        let args = vec![
            "--root".to_string(),
            ".".to_string(),
            "--json-out".to_string(),
            arg_path(&root, &out_json),
            "--md-out".to_string(),
            arg_path(&root, &out_md),
        ];
        let inputs = vec![
            "research/axis-a/sealed-results.csv".to_string(),
            "research/axis-a/sealed-results-population2.csv".to_string(),
            "research/axis-a/sealed-results-population2-sealedguard2.csv".to_string(),
            "research/axis-a/sealed-refusals.json".to_string(),
            "research/sealed/population2/sealed-refusals-sealedguard2.json".to_string(),
            "research/receipts/xcii481-sealed-pilot.md".to_string(),
            "research/receipts/xcii486-sealed-refusals.md".to_string(),
            "research/receipts/xcii527-sealed-population2-run.md".to_string(),
            "research/receipts/xcii529-guard-grammar.md".to_string(),
            "research/sealed/population2/harness-manifest.json".to_string(),
            "research/axis-a/coverage.csv".to_string(),
        ];
        let result = run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            case_name,
            "sealed_report",
            &args,
            &[("json".to_string(), out_json), ("md".to_string(), out_md)],
            &inputs,
            manifest.find("tools/sealed_report.py"),
            counts_sealed_report,
            "generated JSON and Markdown compared byte-for-byte at identical output paths",
        );
        match result {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => {
                mismatches.push(mismatch_j(case_name, "pipeline", err));
            }
        }
    }

    // 2. self_containment_status default summary + write artifacts (279 rows)
    {
        let inputs = vec![
            "research/axis-a/coverage.csv".to_string(),
            "research/axis-a/answer-self-containment.json".to_string(),
            "tools/answer_self_containment_allowlist.json".to_string(),
        ];
        let summary_args = vec!["--root".to_string(), ".".to_string()];
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            "self_containment_status_summary",
            "self_containment_status",
            &summary_args,
            &[],
            &inputs,
            manifest.find("tools/self_containment_status.py"),
            counts_self_status,
            "default summary over all 279 official_accepted rows; reads no answer text",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j(
                "self_containment_status_summary",
                "pipeline",
                err,
            )),
        }
        let out_json = work_dir.join("self_containment_status_write/status.json");
        let out_md = work_dir.join("self_containment_status_write/status.md");
        let write_args = vec![
            "--root".to_string(),
            ".".to_string(),
            "--write".to_string(),
            "--json".to_string(),
            arg_path(&root, &out_json),
            "--md".to_string(),
            arg_path(&root, &out_md),
        ];
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            "self_containment_status_write",
            "self_containment_status",
            &write_args,
            &[
                ("json".to_string(), out_json),
                ("md".to_string(), out_md),
            ],
            &inputs,
            manifest.find("tools/self_containment_status.py"),
            counts_self_status,
            "full 279-row status JSON and Markdown compared byte-for-byte at identical output paths",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j(
                "self_containment_status_write",
                "pipeline",
                err,
            )),
        }
    }

    // 3. select_sealed_targets (candidate pool + selected targets artifact)
    {
        let case_name = "select_sealed_targets";
        let out = work_dir.join("select_sealed_targets/targets.json");
        let args = vec!["--out".to_string(), arg_path(&root, &out)];
        let inputs = vec![
            "research/axis-a/coverage.csv".to_string(),
            "research/sealed/coverage-at-freeze.csv".to_string(),
            "research/sealed/freeze-epoch-evidence.json".to_string(),
            "research/sealed/proof-spec-digests.json".to_string(),
            "research/sealed/targets.json".to_string(),
        ];
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            case_name,
            "select_sealed_targets",
            &args,
            &[("manifest".to_string(), out)],
            &inputs,
            manifest.find("tools/select_sealed_targets.py"),
            counts_select,
            "deterministic selection artifact compared byte-for-byte; committed objects read only",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j(case_name, "pipeline", err)),
        }
    }

    // 4. classify_sealed_targets (12 targets, object code only)
    {
        let case_name = "classify_sealed_targets";
        let out = work_dir.join("classify_sealed_targets/strata.json");
        let args = vec!["--out".to_string(), arg_path(&root, &out)];
        let inputs = vec!["research/sealed/targets.json".to_string()];
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            case_name,
            "classify_sealed_targets",
            &args,
            &[("strata".to_string(), out)],
            &inputs,
            manifest.find("tools/classify_sealed_targets.py"),
            counts_classify,
            "llvm-objdump runs on committed objects named by the frozen manifest; never proof files",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j(case_name, "pipeline", err)),
        }
    }

    // 5. reserve_populations: current + all documented snapshot pair combinations
    for reserve_snapshot in RESERVE_SNAPSHOTS {
        for spent_snapshot in SPENT_SNAPSHOTS {
            let reserve_label = reserve_snapshot
                .and_then(|path| Path::new(path).file_stem().and_then(|s| s.to_str()))
                .unwrap_or("live");
            let spent_label = spent_snapshot
                .and_then(|path| Path::new(path).file_stem().and_then(|s| s.to_str()))
                .unwrap_or("live");
            let case_name = format!("reserve_populations__{reserve_label}__{spent_label}");
            let mut args = vec![
                "--root".to_string(),
                ".".to_string(),
                "--rederive-v4-report".to_string(),
                "-".to_string(),
            ];
            let mut inputs = vec![
                "research/axis-a/reserve-shape-witnesses.json".to_string(),
                "research/axis-a/reserve-target-contracts-v4.json".to_string(),
                "research/sealed/reserve-populations-v4.json".to_string(),
                "research/experiments/xcii678/reserve-classification.json".to_string(),
            ];
            if let Some(snapshot) = reserve_snapshot {
                args.push("--reserve-snapshot".to_string());
                args.push((*snapshot).to_string());
                inputs.push((*snapshot).to_string());
            } else {
                inputs.push("research/axis-a/sealed-reserve.json".to_string());
            }
            if let Some(snapshot) = spent_snapshot {
                args.push("--spent-snapshot".to_string());
                args.push((*snapshot).to_string());
                inputs.push((*snapshot).to_string());
            } else {
                inputs.push("research/axis-a/sealed-reserve-spent.json".to_string());
            }
            let notes = if reserve_snapshot.is_none() && spent_snapshot.is_none() {
                "live reserve/spent state"
            } else {
                "recorded reserve/spent snapshot pair; both success and identical refusal are replayed"
            };
            match run_byte_case(
                &root,
                &raw_dir,
                &python,
                &native_bin_dir,
                timeout_ms,
                &case_name,
                "reserve_populations",
                &args,
                &[],
                &inputs,
                manifest.find("tools/reserve_populations.py"),
                counts_reserve_pair,
                notes,
            ) {
                Ok((mut case, mut new_mismatches)) => {
                    case.insert(
                        "reserve_snapshot",
                        reserve_snapshot
                            .map(|s| J::str(s.to_string()))
                            .unwrap_or(J::Null),
                    );
                    case.insert(
                        "spent_snapshot",
                        spent_snapshot
                            .map(|s| J::str(s.to_string()))
                            .unwrap_or(J::Null),
                    );
                    cases.push(case);
                    mismatches.append(&mut new_mismatches);
                }
                Err(err) => mismatches.push(mismatch_j(&case_name, "pipeline", err)),
            }
        }
    }

    // 6. reserve_scope (default and v4 eligibility)
    {
        let inputs = vec![
            "research/axis-a/reserve-shape-witnesses.json".to_string(),
            "research/axis-a/reserve-target-contracts-v4.json".to_string(),
            "research/axis-a/public-modulus-definitions.json".to_string(),
        ];
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            "reserve_scope",
            "reserve_scope",
            &[],
            &[],
            &inputs,
            manifest.find("tools/reserve_scope.py"),
            counts_reserve_scope_default,
            "default witness-scope class summary",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j("reserve_scope", "pipeline", err)),
        }
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            "reserve_scope_v4",
            "reserve_scope",
            &["--schema-version".to_string(), "v4".to_string()],
            &[],
            &inputs,
            manifest.find("tools/reserve_scope.py"),
            counts_reserve_scope_v4,
            "v4 eligibility over the 33-id contract universe",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j("reserve_scope_v4", "pipeline", err)),
        }
    }

    // 7. reserve_v4_metadata --check
    {
        let inputs = vec![
            "research/axis-a/sealed-reserve.json".to_string(),
            "research/axis-a/reserve-shape-witnesses.json".to_string(),
            "research/axis-a/reserve-target-contracts-v4.json".to_string(),
            "research/axis-a/public-modulus-definitions.json".to_string(),
            "research/experiments/xcii678/reserve-classification.json".to_string(),
            ".bench/problems.json".to_string(),
        ];
        match run_byte_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            "reserve_v4_metadata_check",
            "reserve_v4_metadata",
            &["--check".to_string()],
            &[],
            &inputs,
            manifest.find("tools/reserve_v4_metadata.py"),
            counts_reserve_v4_metadata,
            "deterministic contracts/witness metadata check; no proof paths opened",
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j("reserve_v4_metadata_check", "pipeline", err)),
        }
    }

    // 8. proof_access status synthetic unlocked/locked fixtures
    for (case_name, locked) in [
        ("proof_access_status_unlocked", false),
        ("proof_access_status_locked", true),
    ] {
        match run_proof_access_case(
            &root,
            &raw_dir,
            &work_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            case_name,
            locked,
            manifest.find("tools/proof_access.py"),
        ) {
            Ok((case, mut new_mismatches)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
            }
            Err(err) => mismatches.push(mismatch_j(case_name, "pipeline", err)),
        }
    }

    // 9. red-team corpus and pipeline (decision-canonical + exact raw diff ledger)
    for tool in ["redteam_corpus", "redteam_pipeline"] {
        let oracle_path = format!("tools/{tool}.py");
        match run_redteam_case(
            &root,
            &raw_dir,
            &python,
            &native_bin_dir,
            timeout_ms,
            tool,
            manifest.find(&oracle_path),
        ) {
            Ok((case, mut new_mismatches, ledger_entries)) => {
                cases.push(case);
                mismatches.append(&mut new_mismatches);
                redteam_ledger.extend(ledger_entries);
            }
            Err(err) => mismatches.push(mismatch_j(tool, "pipeline", err)),
        }
    }

    // Summary derived from the actual cases.
    let mut byte_identical_cases = 0i64;
    let mut decision_canonical_cases = 0i64;
    let mut reserve_pair_cases = 0i64;
    let mut reserve_pair_valid = 0i64;
    let mut reserve_pair_refused = 0i64;
    let mut cases_passed = 0i64;
    let mut cases_failed = 0i64;
    for case in &cases {
        match j_str(case, "status").as_str() {
            "pass" => cases_passed += 1,
            _ => cases_failed += 1,
        }
        let kind = j_str(case, "kind");
        if kind == "byte-identical" {
            if j_bool(case.get("comparison").unwrap_or(&J::Null), "byte_identical") {
                byte_identical_cases += 1;
            }
        } else if kind == "redteam-decision-canonical" {
            if j_bool(
                case.get("comparison").unwrap_or(&J::Null),
                "decision_canonical_equal",
            ) {
                decision_canonical_cases += 1;
            }
        }
        if j_str(case, "name").starts_with("reserve_populations__") {
            reserve_pair_cases += 1;
            let counts = case.get("counts").unwrap_or(&J::Null);
            if j_bool(counts, "pair_valid") {
                reserve_pair_valid += 1;
            }
            if j_bool(counts, "refused") {
                reserve_pair_refused += 1;
            }
        }
    }
    let summary = J::obj(vec![
        ("cases_total", J::int(cases.len() as i64)),
        ("cases_passed", J::int(cases_passed)),
        ("cases_failed", J::int(cases_failed)),
        ("byte_identical_cases", J::int(byte_identical_cases)),
        ("decision_canonical_cases", J::int(decision_canonical_cases)),
        ("reserve_pair_cases", J::int(reserve_pair_cases)),
        ("reserve_pair_valid", J::int(reserve_pair_valid)),
        ("reserve_pair_refused", J::int(reserve_pair_refused)),
        ("mismatches", J::int(mismatches.len() as i64)),
        ("redteam_diff_entries", J::int(redteam_ledger.len() as i64)),
    ]);
    let any_mismatches = !mismatches.is_empty();
    let ledger = J::obj(vec![
        ("schema", J::str(LEDGER_SCHEMA)),
        ("task", J::str(TASK_ID)),
        ("mismatch_count", J::int(mismatches.len() as i64)),
        ("redteam_diff_count", J::int(redteam_ledger.len() as i64)),
        ("mismatches", J::Arr(mismatches.clone())),
        ("redteam_diff_ledger", J::Arr(redteam_ledger)),
    ]);
    let report = J::obj(vec![
        ("schema", J::str(REPORT_SCHEMA)),
        ("task", J::str(TASK_ID)),
        (
            "manifest",
            J::obj(vec![
                (
                    "path",
                    J::str(options.manifest.to_string_lossy().replace('\\', "/")),
                ),
                ("sha256", J::str(freeze.manifest_sha256.clone())),
                ("bytes", J::int(freeze.manifest_bytes as i64)),
                ("oracles", J::int(freeze.oracle_count as i64)),
            ]),
        ),
        (
            "raw_dir",
            J::str(options.raw_dir.to_string_lossy().replace('\\', "/")),
        ),
        (
            "ledger_path",
            J::str(options.ledger_path.to_string_lossy().replace('\\', "/")),
        ),
        ("summary", summary),
        ("cases", J::Arr(cases)),
        ("mismatch_ledger", J::Arr(mismatches)),
        (
            "honest_limits",
            J::Arr(HONEST_LIMITS.iter().map(|s| J::str(*s)).collect()),
        ),
    ]);
    write_report_files(options, &report, &ledger)?;
    let _ = fs::remove_dir_all(&work_dir);
    Ok(if !any_mismatches && cases_failed == 0 {
        0
    } else {
        1
    })
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

const USAGE: &str = "usage:\n  oracle_parity --verify-freeze [--root DIR] [--manifest PATH]\n  oracle_parity --replay --out-json PATH --out-md PATH [--root DIR] [--manifest PATH] [--raw-dir DIR] [--ledger PATH] [--python BIN] [--native-bin-dir DIR] [--work-dir DIR] [--timeout SECS]";

fn resolve_from_cwd(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()
            .map_err(|err| format!("current dir: {err}"))?
            .join(path))
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut mode_verify = false;
    let mut mode_replay = false;
    let mut root_arg: Option<PathBuf> = None;
    let mut manifest_arg: Option<PathBuf> = None;
    let mut out_json: Option<PathBuf> = None;
    let mut out_md: Option<PathBuf> = None;
    let mut raw_dir: Option<PathBuf> = None;
    let mut ledger: Option<PathBuf> = None;
    let mut python = "python3".to_string();
    let mut native_bin_dir: Option<PathBuf> = None;
    let mut work_dir: Option<PathBuf> = None;
    let mut timeout_secs: u64 = 300;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--verify-freeze" => mode_verify = true,
            "--replay" => mode_replay = true,
            "--root" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --root needs a directory");
                    return 2;
                };
                root_arg = Some(PathBuf::from(value));
            }
            "--manifest" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --manifest needs a path");
                    return 2;
                };
                manifest_arg = Some(PathBuf::from(value));
            }
            "--out-json" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --out-json needs a path");
                    return 2;
                };
                out_json = Some(PathBuf::from(value));
            }
            "--out-md" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --out-md needs a path");
                    return 2;
                };
                out_md = Some(PathBuf::from(value));
            }
            "--raw-dir" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --raw-dir needs a directory");
                    return 2;
                };
                raw_dir = Some(PathBuf::from(value));
            }
            "--ledger" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --ledger needs a path");
                    return 2;
                };
                ledger = Some(PathBuf::from(value));
            }
            "--python" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --python needs a binary");
                    return 2;
                };
                python = value.clone();
            }
            "--native-bin-dir" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --native-bin-dir needs a directory");
                    return 2;
                };
                native_bin_dir = Some(PathBuf::from(value));
            }
            "--work-dir" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --work-dir needs a directory");
                    return 2;
                };
                work_dir = Some(PathBuf::from(value));
            }
            "--timeout" => {
                i += 1;
                let Some(value) = argv.get(i) else {
                    eprintln!("oracle_parity: --timeout needs seconds");
                    return 2;
                };
                match value.parse::<u64>() {
                    Ok(secs) if secs > 0 => timeout_secs = secs,
                    _ => {
                        eprintln!("oracle_parity: --timeout must be a positive integer");
                        return 2;
                    }
                }
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("oracle_parity: unknown argument {other}");
                eprintln!("{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    if mode_verify == mode_replay {
        eprintln!("oracle_parity: choose exactly one of --verify-freeze or --replay");
        eprintln!("{USAGE}");
        return 2;
    }
    let root = root_arg
        .as_deref()
        .map(resolve_from_cwd)
        .unwrap_or_else(|| Ok(default_repo_root()));
    let root = match root {
        Ok(root) => gov_util::realpath_py(&root),
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let manifest = manifest_arg.unwrap_or_else(|| PathBuf::from(MANIFEST_REL));
    if mode_verify {
        let report = verify_freeze(&root, &manifest);
        if report.ok() {
            for entry in &report.entries {
                println!(
                    "ORACLE_FREEZE_OK path={} sha256={} bytes={} retention={}",
                    entry.path, entry.sha256, entry.bytes, entry.retention
                );
            }
            println!(
                "ORACLE_PARITY_FREEZE_OK manifest={} manifest_sha256={} manifest_bytes={} oracles={} bytes={}",
                report.manifest_path,
                report.manifest_sha256,
                report.manifest_bytes,
                report.oracle_count,
                report.total_bytes
            );
            return 0;
        }
        for problem in &report.problems {
            eprintln!("ORACLE_PARITY_FREEZE_ERROR {}", problem.render());
        }
        eprintln!(
            "ORACLE_PARITY_FREEZE_FAIL manifest={} problems={}",
            report.manifest_path,
            report.problems.len()
        );
        return 1;
    }
    let Some(out_json) = out_json else {
        eprintln!("oracle_parity: --replay requires --out-json");
        return 2;
    };
    let Some(out_md) = out_md else {
        eprintln!("oracle_parity: --replay requires --out-md");
        return 2;
    };
    let out_json = match resolve_from_cwd(&out_json) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let out_md = match resolve_from_cwd(&out_md) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let raw_dir = match raw_dir {
        Some(path) => resolve_from_cwd(&path),
        None => {
            let stem = out_json
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("oracle_parity");
            Ok(out_json
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(format!("{stem}-raw")))
        }
    };
    let raw_dir = match raw_dir {
        Ok(path) => path,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let ledger_path = match ledger {
        Some(path) => resolve_from_cwd(&path),
        None => {
            let stem = out_json
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("oracle_parity");
            Ok(out_json
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(format!("{stem}-ledger.json")))
        }
    };
    let ledger_path = match ledger_path {
        Ok(path) => path,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let native_bin_dir = match native_bin_dir {
        Some(path) => resolve_from_cwd(&path),
        None => std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
            .ok_or_else(|| "cannot determine native binary directory".to_string())
            .and_then(|p| resolve_from_cwd(&p)),
    };
    let native_bin_dir = match native_bin_dir {
        Ok(path) => path,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let work_dir = match work_dir {
        Some(path) => resolve_from_cwd(&path),
        None => Ok(root.join(".bench/oracle_parity_replay_work")),
    };
    let work_dir = match work_dir {
        Ok(path) => path,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            return 2;
        }
    };
    let options = ReplayOptions {
        root,
        manifest,
        out_json,
        out_md,
        raw_dir,
        ledger_path,
        python,
        native_bin_dir,
        work_dir,
        timeout_ms: timeout_secs.saturating_mul(1000),
    };
    match replay(&options) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("oracle_parity: {err}");
            1
        }
    }
}
