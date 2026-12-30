//! Evidence-record completeness audit (T11.131.2a port of
//! `tools/dependency_closure.py`). **Not on the verdict path.**
//!
//! `--audit` joins the authoritative accepted-evidence table with the recorded
//! component keys and writes `evidence-record-completeness.{csv,md,json}`;
//! `--self-test` checks determinism and reconciliation without writing. The
//! small shared key primitives (`K_proof`, `K_construction`, `K_observation`,
//! canonical dependency digest) are native in `evidence_keys.rs`.
//!
//! `--substitution-control` writes a structurally self-consistent tampered
//! copy under `/tmp/tekmerion-substitution-control/` and runs it through the
//! native admission path (`evidence_bound::check_bound_observation_lines`,
//! equivalent to `--admit-observation`); the control passes only when the
//! admission path refuses on the adjudication-event binding.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::current_evidence;
use crate::tools::evidence_bound;
use crate::tools::evidence_keys;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const ACCEPTED_ROWS: usize = 288;
pub const METRIC: &str = "evidence-record completeness";
pub const METRIC_SLUG: &str = "evidence-record-completeness";

pub const CLASS_RECOVERABLE: &str = "recoverable-from-stored-bytes";
pub const CLASS_PERMANENT: &str = "permanently-unrecorded";
pub const CLASS_POLICY: &str = "policy-superseded";
pub const CLASSES: &[&str] = &[CLASS_RECOVERABLE, CLASS_PERMANENT, CLASS_POLICY];

pub const BOUNDARY_ESTABLISHES: &[&str] = &[
    "that every recorded component is present as a 64-hex digest, or is a named gap with the reason the authoritative table records",
    "that each row's own recorded cells are internally consistent (the admission conjunction, the canonical dependency digest, and the recomputed K_proof/K_construction/K_observation)",
];
pub const BOUNDARY_DOES_NOT_ESTABLISH: &[&str] = &[
    "replay of every theorem",
    "verification of every referenced artifact",
    "logical dependency closure",
];

pub const COMPONENTS: &[(&str, Option<&str>)] = &[
    ("task", None),
    ("artifact", Some("artifact")),
    ("statement", Some("statement")),
    ("certificate", Some("certificate")),
    ("semantics", Some("semantics")),
    ("dependencies", Some("dependencies")),
    ("target_manifest", Some("target_manifest")),
    ("kernel", Some("kernel")),
    ("engine", Some("engine")),
    ("configuration", Some("configuration")),
    ("ledger", Some("ledger")),
    ("observation", Some("observation_sha256")),
    ("transcript", Some("transcript_sha256")),
    ("verdict", Some("verdict")),
    ("proof_key", Some("proof_key")),
    ("construction_key", Some("construction_key")),
    ("observation_key", Some("observation_key")),
];

pub const CSV_COLUMNS: &[&str] = &[
    "task",
    "component",
    "state",
    "present",
    "sha256",
    "reason",
    "classification",
    "recovery_source",
    "action",
];

fn py_repr(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn is_hex64_any(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn cell<'a>(row: &'a BTreeMap<String, String>, name: &str) -> &'a str {
    row.get(name).map(String::as_str).unwrap_or("")
}

fn cell_trim(row: &BTreeMap<String, String>, name: &str) -> String {
    cell(row, name).trim().to_string()
}

fn csv_rows(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let rows = csv::parse(&text)?;
    let Some((header, body)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(body.len());
    for row in body {
        let mut map = BTreeMap::new();
        for (index, name) in header.iter().enumerate() {
            if let Some(value) = row.get(index) {
                map.insert(name.clone(), value.clone());
            }
        }
        out.push(map);
    }
    Ok(out)
}

fn rel(root: &Path, path: &Path) -> String {
    let root_abs = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root_abs.join(path)
    };
    match candidate.strip_prefix(&root_abs) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn reason_map(key_row: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut reasons = BTreeMap::new();
    for column in [
        "evidence_key_reason",
        "construction_key_reason",
        "observation_key_reason",
    ] {
        let mut body = cell_trim(key_row, column);
        for prefix in ["unavailable-components:", "unavailable-inputs:"] {
            if let Some(rest) = body.strip_prefix(prefix) {
                body = rest.to_string();
                break;
            }
        }
        for part in body.split(',') {
            let Some((name, value)) = part.split_once('=') else {
                continue;
            };
            let name = name.trim();
            let value = value.trim();
            if !name.is_empty() && !value.is_empty() && !reasons.contains_key(name) {
                reasons.insert(name.to_string(), value.to_string());
            }
        }
    }
    reasons
}

fn gap_reason(
    component: &str,
    marker: &str,
    key_row: &BTreeMap<String, String>,
    dim_row: &BTreeMap<String, String>,
    reasons: &BTreeMap<String, String>,
) -> String {
    let recorded = || {
        format!(
            "recorded-{}",
            if marker.is_empty() { "empty" } else { marker }
        )
    };
    if component == "certificate" {
        if let Some(value) = reasons.get("certificate") {
            if !value.is_empty() {
                return value.clone();
            }
        }
        let recorded_reason = cell_trim(dim_row, "currently_reproducible_reason");
        if !recorded_reason.is_empty() {
            return recorded_reason;
        }
        return recorded();
    }
    if component == "transcript" {
        if reasons.get("kernel").map(String::as_str) == Some("not-recorded-at-adjudication") {
            return "not-recorded-at-adjudication".to_string();
        }
        return recorded();
    }
    if matches!(
        component,
        "proof_key" | "construction_key" | "observation_key"
    ) {
        let column = match component {
            "proof_key" => "evidence_key_reason",
            "construction_key" => "construction_key_reason",
            _ => "observation_key_reason",
        };
        let text = cell_trim(key_row, column);
        return if text.is_empty() { recorded() } else { text };
    }
    if let Some(value) = reasons.get(component) {
        return value.clone();
    }
    recorded()
}

fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => false,
        Some(Json::Bool(b)) => *b,
        Some(Json::Str(s)) => !s.is_empty(),
        Some(Json::Arr(items)) => !items.is_empty(),
        Some(Json::Obj(map)) => !map.is_empty(),
        Some(Json::Num(n)) => *n != 0.0,
        Some(Json::Int(n)) => *n != 0,
        Some(Json::UInt(n)) => *n != 0,
    }
}

struct Paths {
    dimensions: PathBuf,
    evidence_keys: PathBuf,
    out: PathBuf,
    observations: PathBuf,
    construction_records: PathBuf,
    current_emission: PathBuf,
    capture_root: PathBuf,
}

impl Paths {
    fn new(root: &Path) -> Self {
        Paths {
            dimensions: root.join("research/axis-a/evidence-dimensions.csv"),
            evidence_keys: root.join("research/axis-a/evidence-keys.csv"),
            out: root.join("research/axis-a/evidence-record-completeness.csv"),
            observations: root.join("research/axis-a/observations"),
            construction_records: root.join("research/axis-a/construction-records"),
            current_emission: root.join("research/axis-a/current-emission.csv"),
            capture_root: root.join(".bench/x364/capture"),
        }
    }
}

fn load_census(paths: &Paths) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    if !paths.current_emission.is_file() {
        return out;
    }
    let Ok(rows) = csv_rows(&paths.current_emission) else {
        return out;
    };
    for row in rows {
        let task = cell_trim(&row, "task");
        out.insert(task, row);
    }
    out
}

fn stored_sources(paths: &Paths, task: &str) -> BTreeMap<String, PathBuf> {
    let observation_dir = paths.observations.join(task.replace('.', "__"));
    let mut sources = BTreeMap::new();
    for (role, filename) in [
        ("observation_json", "observation.json"),
        ("transcript", "verdict.transcript.gz"),
        ("answer", "answer.fed"),
        ("emitted", "emitted.answer"),
        ("statement", "statement.txt"),
        ("refusal", "refusal.json"),
    ] {
        let path = observation_dir.join(filename);
        if path.is_file() {
            sources.insert(role.to_string(), path);
        }
    }
    let run_dir = observation_dir.join("run");
    if run_dir.is_dir() {
        sources.insert("run".to_string(), run_dir);
    }
    let capture_dir = paths.capture_root.join(task);
    if capture_dir.is_dir() {
        sources.insert("capture".to_string(), capture_dir);
    }
    sources
}

fn load_observation(sources: &BTreeMap<String, PathBuf>) -> Option<Json> {
    let path = sources.get("observation_json")?;
    let bytes = fs::read(path).ok()?;
    json::parse_exact(&bytes).ok()
}

fn classify_gap(
    root: &Path,
    paths: &Paths,
    component: &str,
    census_row: Option<&BTreeMap<String, String>>,
    sources: &BTreeMap<String, PathBuf>,
    observation: Option<&Json>,
) -> (String, String, String) {
    if component == "certificate" {
        let emitted = sources.get("emitted");
        let empty = BTreeMap::new();
        let census = census_row.unwrap_or(&empty);
        let emitted_sha = cell(census, "emitted_sha256").trim().to_ascii_lowercase();
        let audit_sha = cell(census, "audit_sha256").trim().to_ascii_lowercase();
        let matches = cell(census, "matches").trim().to_ascii_lowercase();
        if matches == "no" && emitted.is_some() && is_hex64_any(&emitted_sha) {
            if let Some(emitted_path) = emitted {
                if let Ok(actual) = sha256::hex_file(emitted_path) {
                    if actual == emitted_sha {
                        return (
                            CLASS_POLICY.to_string(),
                            format!(
                                "{}:{}",
                                rel(root, &paths.current_emission),
                                emitted_sha
                            ),
                            format!(
                                "accept-current-emission: current emission {} supersedes audit {}; the historical certificate is not recovered",
                                &emitted_sha[..emitted_sha.len().min(12)],
                                &audit_sha[..audit_sha.len().min(12)]
                            ),
                        );
                    }
                }
            }
        }
        let source = sources.get("answer").or_else(|| sources.get("emitted"));
        if let Some(source) = source {
            let source_rel = rel(root, source);
            return (
                CLASS_RECOVERABLE.to_string(),
                source_rel.clone(),
                format!("fold-from:{source_rel}"),
            );
        }
        return (
            CLASS_PERMANENT.to_string(),
            String::new(),
            "record-permanently-unrecorded: no stored certificate bytes".to_string(),
        );
    }
    if let Some(observation) = observation {
        let present = match component {
            "kernel" => truthy(observation.get("kernel")),
            "engine" => truthy(observation.get("engine")),
            "configuration" => truthy(observation.get("configuration")),
            "transcript" => truthy(observation.get("transcript")),
            "proof_key" => truthy(observation.get("keys").and_then(|keys| keys.get("K_proof"))),
            "construction_key" => truthy(
                observation
                    .get("keys")
                    .and_then(|keys| keys.get("K_construction")),
            ),
            "observation_key" => truthy(
                observation
                    .get("keys")
                    .and_then(|keys| keys.get("K_observation")),
            ),
            _ => false,
        };
        if present {
            if let Some(source) = sources.get("observation_json") {
                let source_rel = rel(root, source);
                return (
                    CLASS_RECOVERABLE.to_string(),
                    source_rel.clone(),
                    format!("fold-from:{source_rel}"),
                );
            }
        }
    }
    if component == "transcript" {
        if let Some(source) = sources.get("transcript") {
            let source_rel = rel(root, source);
            return (
                CLASS_RECOVERABLE.to_string(),
                source_rel.clone(),
                format!("fold-from:{source_rel}"),
            );
        }
    }
    if component == "kernel" {
        if let Some(run) = sources.get("run") {
            let source = run.join("sealed.ml");
            if source.is_file() {
                let source_rel = rel(root, &source);
                return (
                    CLASS_RECOVERABLE.to_string(),
                    source_rel.clone(),
                    format!("recompute-kernel-from-run:{source_rel}"),
                );
            }
        }
    }
    if component == "engine" {
        if let Some(capture) = sources.get("capture") {
            let source = capture.join("sealed.exe");
            if source.is_file() {
                let source_rel = rel(root, &source);
                return (
                    CLASS_RECOVERABLE.to_string(),
                    source_rel.clone(),
                    format!("recompute-engine-from-capture:{source_rel}"),
                );
            }
        }
    }
    // The task-specific configuration record lookup is handled by
    // `classify_gap_for_task` before this fallback.
    let note = match component {
        "transcript" => "re-capture: no verdict.transcript.gz (capture refused)",
        "kernel" => "re-capture: no run/ or observation.json (capture refused)",
        "engine" => "re-capture: no observation.json or per-task capture directory",
        "configuration" => "re-capture: the historical row records no construction configuration",
        "proof_key" => "re-capture: the K_proof inputs are unrecorded",
        "construction_key" => "re-capture: the K_construction inputs are unrecorded",
        "observation_key" => "re-capture: the K_observation inputs are unrecorded",
        _ => "re-capture",
    };
    (CLASS_PERMANENT.to_string(), String::new(), note.to_string())
}

fn classify_gap_for_task(
    root: &Path,
    paths: &Paths,
    task: &str,
    component: &str,
    census_row: Option<&BTreeMap<String, String>>,
    sources: &BTreeMap<String, PathBuf>,
    observation: Option<&Json>,
) -> (String, String, String) {
    if component == "configuration" {
        let source = paths
            .construction_records
            .join(format!("{task}.construction.json"));
        if source.is_file() {
            let source_rel = rel(root, &source);
            return (
                CLASS_RECOVERABLE.to_string(),
                source_rel.clone(),
                format!("fold-from-construction-record:{source_rel}"),
            );
        }
    }
    classify_gap(root, paths, component, census_row, sources, observation)
}

fn row_consistency(
    task: &str,
    dim_row: &BTreeMap<String, String>,
    key_row: &BTreeMap<String, String>,
    reasons: &BTreeMap<String, String>,
    canonical_dependency: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    let admissible = cell_trim(dim_row, "currently_admissible");
    if !["yes", "no", "unknown"].contains(&admissible.as_str()) {
        problems.push(format!(
            "{task}:currently_admissible-invalid:{}",
            py_repr(&admissible)
        ));
    }
    if admissible == "yes" {
        for name in [
            "valid_proof",
            "dependency_closed",
            "artifact_bound",
            "statement_bound",
        ] {
            let value = cell_trim(dim_row, name);
            if value != "yes" {
                problems.push(format!(
                    "{task}:currently_admissible=yes-but-{name}={}",
                    py_repr(&value)
                ));
            }
        }
        let revoked = cell_trim(dim_row, "revoked");
        if revoked != "no" {
            problems.push(format!(
                "{task}:currently_admissible=yes-but-revoked={}",
                py_repr(&revoked)
            ));
        }
        let historical = cell_trim(dim_row, "historically_accepted");
        if historical != "yes" {
            problems.push(format!(
                "{task}:currently_admissible=yes-but-historically_accepted={}",
                py_repr(&historical)
            ));
        }
    }
    let certificate = cell_trim(key_row, "certificate");
    let reproducible = cell_trim(dim_row, "currently_reproducible");
    if reproducible == "yes" && !is_hex64_any(&certificate) {
        problems.push(format!(
            "{task}:currently_reproducible=yes-but-certificate={}",
            py_repr(if certificate.is_empty() {
                "empty"
            } else {
                &certificate
            })
        ));
    }
    if admissible == "yes" && !is_hex64_any(&certificate) {
        let recorded = reasons.get("certificate").cloned().unwrap_or_default();
        let recorded = if !recorded.is_empty() {
            recorded
        } else {
            cell_trim(dim_row, "currently_reproducible_reason")
        };
        if recorded.is_empty() {
            problems.push(format!(
                "{task}:currently_admissible=yes-with-no-certificate-and-no-recorded-reason"
            ));
        }
    }
    let dependency_closed = cell_trim(dim_row, "dependency_closed");
    let dependency_digest = cell_trim(key_row, "dependencies").to_ascii_lowercase();
    if dependency_closed == "yes" && dependency_digest != canonical_dependency {
        problems.push(format!(
            "{task}:dependency_closed=yes-but-dependencies-digest={dependency_digest}:canonical={canonical_dependency}"
        ));
    }
    let cell_hex = |name: &str| -> Option<String> {
        let value = cell_trim(key_row, name).to_ascii_lowercase();
        if is_hex64_any(&value) {
            Some(value)
        } else {
            None
        }
    };
    let proof_components = Json::object([
        (
            "artifact",
            cell_hex("artifact").map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "statement",
            cell_hex("statement").map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "certificate",
            cell_hex("certificate").map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "semantics",
            cell_hex("semantics").map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "dependencies",
            cell_hex("dependencies")
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "target_manifest",
            cell_hex("target_manifest")
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "kernel",
            cell_hex("kernel").map(Json::Str).unwrap_or(Json::Null),
        ),
    ]);
    let proof_non_null = evidence_keys::PROOF_KEY_COMPONENTS
        .iter()
        .all(|name| proof_components.get(name).and_then(Json::as_str).is_some());
    if proof_non_null {
        let (proof_key, _reason) = evidence_keys::compute_evidence_key(&proof_components, None);
        let recorded = cell_trim(key_row, "proof_key").to_ascii_lowercase();
        if proof_key != recorded {
            problems.push(format!(
                "{task}:proof_key-mismatch:recorded={recorded}:recomputed={proof_key}"
            ));
        }
    }
    let construction_inputs = Json::object([
        (
            "engine",
            cell_hex("engine").map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "configuration",
            cell_hex("configuration")
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
    ]);
    if ["engine", "configuration"].iter().all(|name| {
        construction_inputs
            .get(name)
            .and_then(Json::as_str)
            .is_some()
    }) {
        let (construction_key, _reason) =
            evidence_keys::compute_construction_key(&construction_inputs, None);
        let recorded = cell_trim(key_row, "construction_key").to_ascii_lowercase();
        if construction_key != recorded {
            problems.push(format!(
                "{task}:construction_key-mismatch:recorded={recorded}:recomputed={construction_key}"
            ));
        }
    }
    let observation_inputs = Json::object([
        (
            "proof_key",
            cell_hex("proof_key").map(Json::Str).unwrap_or(Json::Null),
        ),
        (
            "construction_key",
            cell_hex("construction_key")
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "observation_sha256",
            cell_hex("observation_sha256")
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "transcript_sha256",
            cell_hex("transcript_sha256")
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "verdict",
            cell_hex("verdict").map(Json::Str).unwrap_or(Json::Null),
        ),
    ]);
    if [
        "proof_key",
        "construction_key",
        "observation_sha256",
        "transcript_sha256",
        "verdict",
    ]
    .iter()
    .all(|name| {
        observation_inputs
            .get(name)
            .and_then(Json::as_str)
            .is_some()
    }) {
        let (observation_key, _reason) =
            evidence_keys::compute_observation_key(&observation_inputs, None);
        let recorded = cell_trim(key_row, "observation_key").to_ascii_lowercase();
        if observation_key != recorded {
            problems.push(format!(
                "{task}:observation_key-mismatch:recorded={recorded}:recomputed={observation_key}"
            ));
        }
    }
    problems
}

fn csv_record(
    task: &str,
    component: &str,
    state: &str,
    present: &str,
    sha: &str,
    reason: &str,
    classification: &str,
    recovery_source: &str,
    action: &str,
) -> BTreeMap<String, String> {
    let mut record = BTreeMap::new();
    record.insert("task".into(), task.into());
    record.insert("component".into(), component.into());
    record.insert("state".into(), state.into());
    record.insert("present".into(), present.into());
    record.insert("sha256".into(), sha.into());
    record.insert("reason".into(), reason.into());
    record.insert("classification".into(), classification.into());
    record.insert("recovery_source".into(), recovery_source.into());
    record.insert("action".into(), action.into());
    record
}

#[derive(Debug, Clone)]
pub struct GapPlanItem {
    pub task: String,
    pub components: Vec<Json>,
    pub actions: Vec<String>,
    pub schedule_batch: i64,
    pub schedule_order: i64,
}

#[derive(Debug, Clone)]
pub struct AuditStats {
    pub rows: usize,
    pub components: usize,
    pub fully_closed: usize,
    pub gap_rows: usize,
    pub gaps: usize,
    pub csv_rows: usize,
    pub class_counts: BTreeMap<String, usize>,
    pub gap_plan: Vec<GapPlanItem>,
}

pub fn audit_rows(
    root: &Path,
    dim_rows: &[BTreeMap<String, String>],
    key_rows: &[BTreeMap<String, String>],
) -> (Vec<BTreeMap<String, String>>, AuditStats, Vec<String>) {
    let mut problems = Vec::new();
    let dim_tasks: Vec<String> = dim_rows.iter().map(|row| cell_trim(row, "task")).collect();
    let key_tasks: Vec<String> = key_rows.iter().map(|row| cell_trim(row, "task")).collect();
    if dim_tasks.iter().any(|task| task.is_empty()) {
        problems.push("authoritative-table:empty-task".to_string());
    }
    if key_tasks.iter().any(|task| task.is_empty()) {
        problems.push("evidence-keys:empty-task".to_string());
    }
    let mut dim_dups: BTreeSet<String> = BTreeSet::new();
    let mut dim_seen: BTreeSet<String> = BTreeSet::new();
    for task in &dim_tasks {
        if !dim_seen.insert(task.clone()) {
            dim_dups.insert(task.clone());
        }
    }
    if !dim_dups.is_empty() {
        problems.push(format!(
            "authoritative-table:duplicate-tasks:{}",
            dim_dups.into_iter().collect::<Vec<_>>().join(",")
        ));
    }
    let mut key_dups: BTreeSet<String> = BTreeSet::new();
    let mut key_seen: BTreeSet<String> = BTreeSet::new();
    for task in &key_tasks {
        if !key_seen.insert(task.clone()) {
            key_dups.insert(task.clone());
        }
    }
    if !key_dups.is_empty() {
        problems.push(format!(
            "evidence-keys:duplicate-tasks:{}",
            key_dups.into_iter().collect::<Vec<_>>().join(",")
        ));
    }
    let dim_set: BTreeSet<String> = dim_tasks.iter().cloned().collect();
    let key_set: BTreeSet<String> = key_tasks.iter().cloned().collect();
    if dim_set != key_set {
        let missing_keys: Vec<String> = dim_set.difference(&key_set).cloned().collect();
        let missing_dims: Vec<String> = key_set.difference(&dim_set).cloned().collect();
        problems.push(format!(
            "task-set-mismatch:missing-keys={}:missing-dimensions={}",
            missing_keys.join(","),
            missing_dims.join(",")
        ));
    }
    let mut key_by_task: BTreeMap<String, &BTreeMap<String, String>> = BTreeMap::new();
    for (task, row) in key_tasks.iter().zip(key_rows.iter()) {
        key_by_task.insert(task.clone(), row);
    }
    let paths = Paths::new(root);
    let canonical_dependency = evidence_keys::foundational_dependency_digest();
    let census = load_census(&paths);
    let mut records = Vec::new();
    let mut fully_closed = 0usize;
    let mut gap_rows = 0usize;
    let mut gaps = 0usize;
    let mut class_counts: BTreeMap<String, usize> = CLASSES
        .iter()
        .map(|name| ((*name).to_string(), 0))
        .collect();
    let mut gap_plan: Vec<GapPlanItem> = Vec::new();
    for dim_row in dim_rows {
        let task = cell_trim(dim_row, "task");
        let Some(key_row) = key_by_task.get(&task).copied() else {
            continue;
        };
        let reasons = reason_map(key_row);
        let sources = stored_sources(&paths, &task);
        let observation = load_observation(&sources);
        let census_row = census.get(&task);
        let mut row_gaps = 0usize;
        let mut row_components: Vec<Json> = Vec::new();
        for (component, column) in COMPONENTS {
            let Some(column) = column else {
                records.push(csv_record(
                    &task,
                    component,
                    "closed",
                    "1",
                    "",
                    "row-identity",
                    "",
                    "",
                    "",
                ));
                continue;
            };
            let raw = cell_trim(key_row, column);
            if is_hex64_any(&raw) {
                records.push(csv_record(
                    &task,
                    component,
                    "closed",
                    "1",
                    &raw.to_ascii_lowercase(),
                    "",
                    "",
                    "",
                    "",
                ));
                continue;
            }
            let lowered = raw.to_ascii_lowercase();
            if lowered == "unknown" || lowered == "unavailable" || lowered.is_empty() {
                let (classification, recovery_source, action) = classify_gap_for_task(
                    root,
                    &paths,
                    &task,
                    component,
                    census_row,
                    &sources,
                    observation.as_ref(),
                );
                *class_counts.entry(classification.clone()).or_insert(0) += 1;
                records.push(csv_record(
                    &task,
                    component,
                    "gap",
                    "0",
                    "",
                    &gap_reason(component, &raw, key_row, dim_row, &reasons),
                    &classification,
                    &recovery_source,
                    &action,
                ));
                row_components.push(Json::object([
                    ("component", Json::Str((*component).to_string())),
                    ("classification", Json::Str(classification)),
                    ("recovery_source", Json::Str(recovery_source)),
                    ("action", Json::Str(action)),
                ]));
                row_gaps += 1;
                continue;
            }
            problems.push(format!(
                "{task}:{component}:digest-neither-64-hex-nor-unknown-unavailable:{}",
                py_repr(&raw)
            ));
        }
        if row_gaps > 0 {
            gap_rows += 1;
            gaps += row_gaps;
            let has_policy = row_components
                .iter()
                .any(|item| item.get_str("classification") == Some(CLASS_POLICY));
            let has_recoverable = row_components
                .iter()
                .any(|item| item.get_str("classification") == Some(CLASS_RECOVERABLE));
            let mut actions: Vec<String> = Vec::new();
            if has_recoverable {
                actions.push("fold-recoverable-components".to_string());
            }
            if has_policy {
                actions.push("accept-current-emission-certificate".to_string());
            }
            if row_components
                .iter()
                .any(|item| item.get_str("classification") == Some(CLASS_PERMANENT))
            {
                actions.push("re-capture-bound-observation".to_string());
            }
            gap_plan.push(GapPlanItem {
                task: task.clone(),
                components: row_components,
                actions,
                schedule_batch: if has_policy { 1 } else { 2 },
                schedule_order: 0,
            });
        } else {
            fully_closed += 1;
        }
        problems.extend(row_consistency(
            &task,
            dim_row,
            key_row,
            &reasons,
            &canonical_dependency,
        ));
    }
    gap_plan.sort_by(|a, b| (a.schedule_batch, &a.task).cmp(&(b.schedule_batch, &b.task)));
    for (index, item) in gap_plan.iter_mut().enumerate() {
        item.schedule_order = index as i64 + 1;
    }
    let csv_rows = records.len();
    let stats = AuditStats {
        rows: dim_rows.len(),
        components: COMPONENTS.len(),
        fully_closed,
        gap_rows,
        gaps,
        csv_rows,
        class_counts,
        gap_plan,
    };
    (records, stats, problems)
}

fn component_gap_counts(records: &[BTreeMap<String, String>]) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = COMPONENTS
        .iter()
        .map(|(component, _)| ((*component).to_string(), 0))
        .collect();
    for record in records {
        if cell(record, "state") == "gap" {
            let component = cell(record, "component");
            *counts.entry(component.to_string()).or_insert(0) += 1;
        }
    }
    counts
}

fn document(stats: &AuditStats, records: &[BTreeMap<String, String>], root: &Path) -> Json {
    let paths = Paths::new(root);
    let mut batch_counts: BTreeMap<String, i64> = BTreeMap::new();
    for item in &stats.gap_plan {
        let key = item.schedule_batch.to_string();
        *batch_counts.entry(key).or_insert(0) += 1;
    }
    let plan: Vec<Json> = stats
        .gap_plan
        .iter()
        .map(|item| {
            Json::object([
                ("task", Json::Str(item.task.clone())),
                ("components", Json::Arr(item.components.clone())),
                (
                    "actions",
                    Json::array(item.actions.iter().map(|a| Json::Str(a.clone()))),
                ),
                ("schedule_batch", Json::Int(item.schedule_batch)),
                ("schedule_order", Json::Int(item.schedule_order)),
            ])
        })
        .collect();
    let class_counts = Json::object(
        CLASSES
            .iter()
            .map(|name| {
                (
                    (*name).to_string(),
                    Json::Int(*stats.class_counts.get(*name).unwrap_or(&0) as i64),
                )
            })
            .collect::<Vec<_>>(),
    );
    Json::object([
        ("schema", Json::Str("tekmerion.evidence-record-completeness/1".into())),
        ("metric", Json::Str(METRIC.into())),
        ("branch", Json::Str("staging".into())),
        (
            "boundary",
            Json::object([
                (
                    "establishes",
                    Json::array(BOUNDARY_ESTABLISHES.iter().map(|s| Json::Str((*s).into()))),
                ),
                (
                    "does_not_establish",
                    Json::array(
                        BOUNDARY_DOES_NOT_ESTABLISH
                            .iter()
                            .map(|s| Json::Str((*s).into())),
                    ),
                ),
            ]),
        ),
        (
            "inputs",
            Json::object([
                ("dimensions", Json::Str(rel(root, &paths.dimensions))),
                ("keys", Json::Str(rel(root, &paths.evidence_keys))),
                (
                    "current_emission",
                    Json::Str(rel(root, &paths.current_emission)),
                ),
                ("observations", Json::Str(rel(root, &paths.observations))),
            ]),
        ),
        (
            "summary",
            Json::object([
                ("rows", Json::Int(stats.rows as i64)),
                ("components", Json::Int(stats.components as i64)),
                ("fully_complete_rows", Json::Int(stats.fully_closed as i64)),
                ("gaps", Json::Int(stats.gaps as i64)),
                ("gap_rows", Json::Int(stats.gap_rows as i64)),
                ("class_counts", class_counts),
                (
                    "gap_rows_by_schedule_batch",
                    Json::object(
                        batch_counts
                            .into_iter()
                            .map(|(k, v)| (k, Json::Int(v))),
                    ),
                ),
                (
                    "gap_counts_by_component",
                    Json::object(
                        component_gap_counts(records)
                            .into_iter()
                            .map(|(k, v)| (k, Json::Int(v as i64))),
                    ),
                ),
            ]),
        ),
        ("gap_plan", Json::Arr(plan)),
        (
            "substitution_control",
            Json::object([
                ("mode", Json::Str("--substitution-control TASK".into())),
                (
                    "requirement",
                    Json::Str(
                        "required negative control: an admitted row with a substituted certificate must be refused by the adjudication-event binding"
                            .into(),
                    ),
                ),
                (
                    "expected_refusal",
                    Json::Str("adjudication:answer_sha256-mismatch".into()),
                ),
                (
                    "skip_contract",
                    Json::Str(
                        "skipped only when research/axis-a/observations is absent; the skip is loud"
                            .into(),
                    ),
                ),
            ]),
        ),
    ])
}

fn write_csv_records(path: &Path, records: &[BTreeMap<String, String>]) -> Result<(), String> {
    let mut out = String::new();
    for (index, column) in CSV_COLUMNS.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&csv::escape_field(column));
    }
    out.push('\n');
    for record in records {
        for (index, column) in CSV_COLUMNS.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&csv::escape_field(cell(record, column)));
        }
        out.push('\n');
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, out).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn write_md(
    path: &Path,
    stats: &AuditStats,
    records: &[BTreeMap<String, String>],
    root: &Path,
) -> Result<(), String> {
    let mut lines: Vec<String> = Vec::new();
    lines.push(
        "# Evidence-record completeness audit of the accepted evidence table (T11.91.8)"
            .to_string(),
    );
    lines.push(String::new());
    let basename = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Tekmerion");
    lines.push(format!(
        "- **Repository / branch:** `{basename}` (paths below are repository-relative), `staging` (not switched)."
    ));
    lines.push("- **Tool:** `tools/dependency_closure.py` (stdlib plus the project's existing `tools/evidence_dimensions.py`; no admission logic is reimplemented).".to_string());
    lines.push("- **Metric:** **evidence-record completeness** (renamed from *dependency closure* by T11.91.8).".to_string());
    lines.push("- **Output tables:** `research/axis-a/evidence-record-completeness.csv`, `.json` and this report.".to_string());
    lines.push(String::new());
    lines.push("## 1. What this metric establishes, and what it does not".to_string());
    lines.push(String::new());
    lines.push("It checks the recorded component presence and internal consistency:".to_string());
    lines.push(String::new());
    for item in BOUNDARY_ESTABLISHES {
        lines.push(format!("- {item}."));
    }
    lines.push(String::new());
    lines.push("It does **not** establish:".to_string());
    lines.push(String::new());
    for item in BOUNDARY_DOES_NOT_ESTABLISH {
        lines.push(format!("- {item}."));
    }
    lines.push(String::new());
    lines.push("A `closed` component is a recorded digest. It is not a re-executed theorem, a re-hashed artifact or a logical dependency claim.".to_string());
    lines.push(String::new());
    lines.push("## 2. Inputs and component source".to_string());
    lines.push(String::new());
    lines.push(format!(
        "The authoritative table is `research/axis-a/evidence-dimensions.csv` ({ACCEPTED_ROWS} accepted rows). The per-row component values are the same task's row in `research/axis-a/evidence-keys.csv`. Nothing is borrowed from a sibling row or a different table."
    ));
    lines.push(String::new());
    lines.push("| completeness component | source column in `evidence-keys.csv` |".to_string());
    lines.push("|---|---|".to_string());
    for (component, column) in COMPONENTS {
        let source = match column {
            None => "`task` (row identity)".to_string(),
            Some(column) => format!("`{column}`"),
        };
        lines.push(format!("| `{component}` | {source} |"));
    }
    lines.push(String::new());
    lines.push("## 3. Rule".to_string());
    lines.push(String::new());
    lines.push("A component is **closed** when the row records a 64-hex digest. It is a **named gap** when the row records `unknown`, `unavailable` or nothing. A gap keeps the reason the table records and is never filled from another row. Every gap is then classified from stored bytes only:".to_string());
    lines.push(String::new());
    lines.push("- `recoverable-from-stored-bytes` - a stored file supplies it; the file is named in the CSV `recovery_source`.".to_string());
    lines.push("- `permanently-unrecorded` - the historical capture never recorded it and no stored bytes can supply it.".to_string());
    lines.push("- `policy-superseded` - the certificate was superseded by a current-artifact observation (the current-emission census row and the stored emission).".to_string());
    lines.push(String::new());
    lines.push("## 4. Result".to_string());
    lines.push(String::new());
    lines.push("```".to_string());
    lines.push(format!(
        "evidence_record_complete {}/{}",
        stats.fully_closed, stats.rows
    ));
    lines.push(format!("gaps {}", stats.gaps));
    lines.push(format!("gap_rows {}", stats.gap_rows));
    for name in CLASSES {
        lines.push(format!(
            "class {name} {}",
            stats.class_counts.get(*name).copied().unwrap_or(0)
        ));
    }
    lines.push("```".to_string());
    lines.push(String::new());
    lines.push(format!(
        "{} tasks x {} components = {} cells: {} closed, {} gaps; {} rows fully complete and {} rows with at least one gap.",
        stats.rows,
        stats.components,
        stats.csv_rows,
        stats.csv_rows - stats.gaps,
        stats.gaps,
        stats.fully_closed,
        stats.gap_rows
    ));
    lines.push(String::new());
    lines.push("Per-component gap counts:".to_string());
    lines.push(String::new());
    let component_counts = component_gap_counts(records);
    for (component, _column) in COMPONENTS {
        let count = component_counts.get(*component).copied().unwrap_or(0);
        if count > 0 {
            lines.push(format!("- `{component} {count}`"));
        }
    }
    lines.push(String::new());
    lines.push("## 5. Per-row gap classification and action plan".to_string());
    lines.push(String::new());
    lines.push("Every gap row is scheduled. Batch 1 resolves the certificate policy (current emission) and then re-captures; batch 2 is re-capture only. A re-capture is a new capped sealed adjudication - the stored bytes cannot supply it - and is not performed by this audit.".to_string());
    lines.push(String::new());
    lines.push("| # | batch | task | gaps by class | actions |".to_string());
    lines.push("|---|---|---|---|---|".to_string());
    for item in &stats.gap_plan {
        let mut grouped: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for component in &item.components {
            if let (Some(classification), Some(name)) = (
                component.get_str("classification"),
                component.get_str("component"),
            ) {
                grouped.entry(classification).or_default().push(name);
            }
        }
        let gap_text = CLASSES
            .iter()
            .filter_map(|name| {
                grouped
                    .get(*name)
                    .map(|names| format!("{name}: {}", names.join(", ")))
            })
            .collect::<Vec<_>>()
            .join("; ");
        let action_text = item.actions.join(", ");
        lines.push(format!(
            "| {} | {} | `{}` | {gap_text} | {action_text} |",
            item.schedule_order, item.schedule_batch, item.task
        ));
    }
    lines.push(String::new());
    lines.push("## 6. Certificate-substitution control (required negative control)".to_string());
    lines.push(String::new());
    lines.push("```".to_string());
    lines.push("python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT".to_string());
    lines.push("```".to_string());
    lines.push(String::new());
    lines.push("The control copies the row's evidence to a per-invocation directory under `/tmp/tekmerion-substitution-control/`, substitutes the certificate bytes and digest, updates every hash that is mechanically recomputable from the record, and runs the result through the existing `tools/evidence_dimensions.py --admit-observation` path. It is a **required** control: the test asserts `accepted=false` and that the refusal is the adjudication-event mismatch (`adjudication:answer_sha256-mismatch`), not a record-local checksum. The test skips only when `research/axis-a/observations` is absent, and the skip is loud.".to_string());
    lines.push(String::new());
    lines.push("## 7. Boundary".to_string());
    lines.push(String::new());
    lines.push("- This is an evidence audit. It changes no proof, no kernel verdict, no coverage row and no admissible-state cell.".to_string());
    lines.push(format!(
        "- `evidence_record_complete {}/{}` is not a regression: the gaps are the rows for which the committed table records no validated bound-observation components. The per-row gaps and their scheduled actions are listed above.",
        stats.fully_closed, stats.rows
    ));
    lines.push("- The audit does not claim the fully complete rows are reproducible today; `currently_reproducible` is a separate, recorded dimension. It claims only that the recorded components are present and internally consistent.".to_string());
    lines.push("- No gap is repaired by this audit. A `permanently-unrecorded` gap is reported as permanent; the scheduled re-capture is a new observation, not a back-fill.".to_string());
    lines.push("- The substituted copy is under `/tmp`; it is never written into `research/axis-a/observations/`.".to_string());
    lines.push(String::new());
    lines.push("## 8. Reproduction".to_string());
    lines.push(String::new());
    lines.push("```".to_string());
    lines.push("python3 tools/dependency_closure.py --audit".to_string());
    lines.push("python3 tools/dependency_closure.py --self-test".to_string());
    lines.push("python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT".to_string());
    lines.push("python3 -m unittest tests.test_dependency_closure -v".to_string());
    lines.push("```".to_string());
    lines.push(String::new());
    let text = lines.join("\n");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn sibling(out: &Path, suffix: &str) -> PathBuf {
    let mut text = out.to_string_lossy().into_owned();
    if let Some(index) = text.rfind('.') {
        if !text[index..].contains('/') {
            text.truncate(index);
        }
    }
    text.push_str(suffix);
    PathBuf::from(text)
}

fn write_legacy_pointers(root: &Path) -> Result<(), String> {
    let csv_pointer = "deprecated,replacement,note\nresearch/axis-a/dependency-closure.csv,research/axis-a/evidence-record-completeness.csv,\"the metric was renamed to evidence-record completeness by T11.91.8\"\n";
    fs::write(
        root.join("research/axis-a/dependency-closure.csv"),
        csv_pointer,
    )
    .map_err(|error| error.to_string())?;
    let md_pointer = "# Deprecated: dependency-closure audit\n\nThis file is a deprecation pointer. The metric was renamed to\n**evidence-record completeness**. See\n`research/axis-a/evidence-record-completeness.md` (and `.csv` / `.json`).\n";
    fs::write(
        root.join("research/axis-a/dependency-closure.md"),
        md_pointer,
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn run_audit(root: &Path, dimensions: &Path, keys: &Path, out: &Path) -> Result<i32, String> {
    let dim_rows = csv_rows(dimensions)?;
    let key_rows = csv_rows(keys)?;
    let (records, stats, mut problems) = audit_rows(root, &dim_rows, &key_rows);
    if dim_rows.len() != ACCEPTED_ROWS {
        problems.push(format!(
            "authoritative-table:rows={}:expected={ACCEPTED_ROWS}",
            dim_rows.len()
        ));
    }
    if !problems.is_empty() {
        println!("refusing: {} internal inconsistencies", problems.len());
        for problem in &problems {
            println!("  refuse {problem}");
        }
        return Ok(2);
    }
    write_csv_records(out, &records)?;
    let out_md = sibling(out, ".md");
    let out_json = sibling(out, ".json");
    write_md(&out_md, &stats, &records, root)?;
    let doc = document(&stats, &records, root);
    let json_text = format!("{}\n", json::encode_pretty(&doc, 1));
    if let Some(parent) = out_json.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::write(&out_json, json_text).map_err(|error| error.to_string())?;
    let default_out = root.join("research/axis-a/evidence-record-completeness.csv");
    if fs::canonicalize(out).ok() == fs::canonicalize(&default_out).ok() {
        write_legacy_pointers(root)?;
    }
    println!("wrote {}", rel(root, out));
    println!("wrote {}", rel(root, &out_md));
    println!("wrote {}", rel(root, &out_json));
    println!("rows {}", stats.rows);
    println!("components {}", stats.components);
    println!(
        "evidence_record_complete {}/{}",
        stats.fully_closed, stats.rows
    );
    println!("gaps {}", stats.gaps);
    println!("gap_rows {}", stats.gap_rows);
    for name in CLASSES {
        println!(
            "class {name} {}",
            stats.class_counts.get(*name).copied().unwrap_or(0)
        );
    }
    Ok(0)
}

pub fn run_self_test(root: &Path) -> i32 {
    let paths = Paths::new(root);
    let mut failures: Vec<String> = Vec::new();
    let Ok(dim_rows) = csv_rows(&paths.dimensions) else {
        println!("self_test failed: 1");
        println!(
            "  fail cannot read {} dimensions",
            rel(root, &paths.dimensions)
        );
        return 1;
    };
    let Ok(key_rows) = csv_rows(&paths.evidence_keys) else {
        println!("self_test failed: 1");
        println!(
            "  fail cannot read {} keys",
            rel(root, &paths.evidence_keys)
        );
        return 1;
    };
    let (records_one, stats_one, problems_one) = audit_rows(root, &dim_rows, &key_rows);
    let (records_two, stats_two, problems_two) = audit_rows(root, &dim_rows, &key_rows);
    if !problems_one.is_empty() {
        failures.push(format!(
            "audit problems: {}",
            problems_one
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    if problems_one != problems_two {
        failures.push("audit problems are not deterministic".into());
    }
    if records_one != records_two {
        failures.push("records are not deterministic".into());
    }
    if stats_one.gap_plan.len() != stats_two.gap_plan.len()
        || stats_one.gaps != stats_two.gaps
        || stats_one.fully_closed != stats_two.fully_closed
    {
        failures.push("stats are not deterministic".into());
    }
    if stats_one.rows != ACCEPTED_ROWS {
        failures.push(format!("rows={} expected={ACCEPTED_ROWS}", stats_one.rows));
    }
    if stats_one.csv_rows != stats_one.rows * stats_one.components {
        failures.push("csv_rows does not reconcile with rows x components".into());
    }
    let gap_records: Vec<&BTreeMap<String, String>> = records_one
        .iter()
        .filter(|record| cell(record, "state") == "gap")
        .collect();
    if stats_one.gaps != gap_records.len() {
        failures.push("gaps does not equal the gap records".into());
    }
    if stats_one.class_counts.values().sum::<usize>() != gap_records.len() {
        failures.push("class counts do not sum to the gap records".into());
    }
    for record in &gap_records {
        let classification = cell(record, "classification");
        if !CLASSES.contains(&classification) {
            failures.push(format!(
                "{}:{}:bad-classification",
                cell(record, "task"),
                cell(record, "component")
            ));
        }
        if cell(record, "action").is_empty() {
            failures.push(format!(
                "{}:{}:no-action",
                cell(record, "task"),
                cell(record, "component")
            ));
        }
        if classification == CLASS_RECOVERABLE && cell(record, "recovery_source").is_empty() {
            failures.push(format!(
                "{}:{}:recoverable-without-source",
                cell(record, "task"),
                cell(record, "component")
            ));
        }
    }
    let gap_tasks: BTreeSet<String> = gap_records
        .iter()
        .map(|record| cell(record, "task").to_string())
        .collect();
    let plan_tasks: BTreeSet<String> = stats_one
        .gap_plan
        .iter()
        .map(|item| item.task.clone())
        .collect();
    if gap_tasks != plan_tasks {
        failures.push("the gap plan does not cover exactly the gap rows".into());
    }
    let orders: Vec<i64> = stats_one
        .gap_plan
        .iter()
        .map(|item| item.schedule_order)
        .collect();
    if orders != (1..=stats_one.gap_plan.len() as i64).collect::<Vec<_>>() {
        failures.push("schedule orders are not a contiguous deterministic sequence".into());
    }
    let doc_one = json::encode(&document(&stats_one, &records_one, root));
    let doc_two = json::encode(&document(&stats_two, &records_two, root));
    if doc_one != doc_two {
        failures.push("the JSON document is not deterministic".into());
    }
    if !failures.is_empty() {
        println!("self_test failed: {}", failures.len());
        for failure in &failures {
            println!("  fail {failure}");
        }
        return 1;
    }
    println!(
        "self_test ok rows={} evidence_record_complete={}/{} gaps={} gap_rows={} {}",
        stats_one.rows,
        stats_one.fully_closed,
        stats_one.rows,
        stats_one.gaps,
        stats_one.gap_rows,
        CLASSES
            .iter()
            .map(|name| format!(
                "{name}={}",
                stats_one.class_counts.get(*name).copied().unwrap_or(0)
            ))
            .collect::<Vec<_>>()
            .join(" ")
    );
    0
}

pub fn substitution_control(
    root: &Path,
    task: &str,
    dimensions: &Path,
    keys: &Path,
    observations: &Path,
) -> i32 {
    let Ok(dim_rows) = csv_rows(dimensions) else {
        println!("refusing: cannot read {}", rel(root, dimensions));
        return 2;
    };
    let Ok(key_rows) = csv_rows(keys) else {
        println!("refusing: cannot read {}", rel(root, keys));
        return 2;
    };
    let dim_row = dim_rows.iter().find(|row| cell_trim(row, "task") == task);
    let Some(dim_row) = dim_row else {
        println!("refusing: {task} is not a row in {}", rel(root, dimensions));
        return 2;
    };
    if cell_trim(dim_row, "currently_admissible") != "yes" {
        println!("refusing: {task} is not currently_admissible=yes");
        return 2;
    }
    if !key_rows.iter().any(|row| cell_trim(row, "task") == task) {
        println!("refusing: {task} has no evidence-keys row");
        return 2;
    }
    let observation_path = observations
        .join(task.replace('.', "__"))
        .join("observation.json");
    if !observation_path.is_file() {
        println!(
            "refusing: {task} has no validated bound observation at {}",
            rel(root, &observation_path)
        );
        return 2;
    }
    let Ok(bytes) = fs::read(&observation_path) else {
        println!("refusing: cannot read {}", rel(root, &observation_path));
        return 2;
    };
    let record = match json::parse_exact(&bytes) {
        Ok(record) => record,
        Err(_) => {
            println!(
                "refusing: cannot read {}: invalid json",
                rel(root, &observation_path)
            );
            return 2;
        }
    };

    let ctx = eu::EvidenceContext::new(root.to_path_buf());
    let baseline = evidence_bound::recompute_bound_observation(&ctx, &record, true, None);
    if !baseline.problems.is_empty() {
        println!(
            "refusing: baseline record is not admitted: {}",
            baseline
                .problems
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        );
        return 2;
    }

    let substitution_root = Path::new("/tmp/tekmerion-substitution-control");
    if fs::create_dir_all(substitution_root).is_err() {
        println!("refusing: cannot create the substitution-control directory");
        return 2;
    }
    let target = match make_temp_dir(substitution_root, &safe_name(task)) {
        Ok(path) => path,
        Err(error) => {
            println!("refusing: cannot create the tampered copy directory: {error}");
            return 2;
        }
    };
    let new_bytes = format!("tekmerion-substitution-control/v1\n{task}\n").into_bytes();
    let new_sha = sha256::hex(&new_bytes);
    let answer_path = target.join("answer.fed");
    let emitted_path = target.join("emitted.answer");
    if fs::write(&answer_path, &new_bytes).is_err() || fs::write(&emitted_path, &new_bytes).is_err()
    {
        println!("refusing: cannot write the tampered certificate copy");
        return 2;
    }

    let original_certificate = record
        .get("certificate")
        .and_then(|c| c.get("sha256"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let mut tampered = record.clone();
    let certificate = ensure_object(&mut tampered, "certificate");
    certificate.insert(
        "path".into(),
        Json::Str(answer_path.to_string_lossy().into_owned()),
    );
    certificate.insert("sha256".into(), Json::Str(new_sha.clone()));
    certificate.insert("bytes".into(), Json::Int(new_bytes.len() as i64));
    certificate.insert("present".into(), Json::Bool(true));
    let emitted = ensure_child_object(certificate, "emitted");
    emitted.insert(
        "path".into(),
        Json::Str(emitted_path.to_string_lossy().into_owned()),
    );
    emitted.insert("sha256".into(), Json::Str(new_sha.clone()));
    emitted.insert("bytes".into(), Json::Int(new_bytes.len() as i64));
    emitted.insert("present".into(), Json::Bool(true));
    let observation = ensure_object(&mut tampered, "observation");
    observation.insert("answer_sha256".into(), Json::Str(new_sha.clone()));
    let observation_sha = current_evidence::observation_identity(&Json::Obj(observation.clone()))
        .map(Json::Str)
        .unwrap_or(Json::Null);
    observation.insert("sha256".into(), observation_sha);
    let adjudication = ensure_object(&mut tampered, "adjudication");
    adjudication.insert("answer_sha256".into(), Json::Str(new_sha.clone()));

    let recomputed_result =
        evidence_bound::recompute_bound_observation(&ctx, &tampered, false, None);
    let recomputed = &recomputed_result.recomputed;
    let keys = Json::object([
        (
            "K_proof",
            recomputed.get("K_proof").cloned().unwrap_or(Json::Null),
        ),
        (
            "K_construction",
            recomputed
                .get("K_construction")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "K_observation",
            recomputed
                .get("K_observation")
                .cloned()
                .unwrap_or(Json::Null),
        ),
    ]);
    if let Some(map) = tampered.as_obj_mut() {
        map.insert("keys".into(), keys);
    }
    let tampered_path = target.join("observation.json");
    let tampered_text = format!("{}\n", gov_util::encode_pretty_sorted(&tampered, 1, true));
    if fs::write(&tampered_path, &tampered_text).is_err() {
        println!("refusing: cannot write the tampered copy");
        return 2;
    }

    let native_binary = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "evidence_dimensions".to_string());
    let admission_command = vec![
        native_binary,
        "--admit-observation".to_string(),
        tampered_path.to_string_lossy().into_owned(),
    ];
    let (admission_exit, lines) =
        evidence_bound::check_bound_observation_lines(&ctx, &tampered_path.to_string_lossy());
    let mut stdout = lines.join("\n");
    if !stdout.is_empty() {
        stdout.push('\n');
    }
    let stderr = String::new();
    let admitted = stdout.contains("admitted 1");
    let refused = stdout.contains("refused 1");
    if !admitted && !refused {
        println!("refusing: the admission path returned no verdict");
        print!("{stdout}");
        return 2;
    }
    if admission_exit == 2 && stdout.contains("unreadable") {
        println!("refusing: the admission path could not read the tampered copy");
        print!("{stdout}");
        return 2;
    }
    let accepted = admitted && !refused && admission_exit == 0;
    let refusal_lines: Vec<String> = stdout
        .lines()
        .filter(|line| line.starts_with("  refuse "))
        .map(str::to_string)
        .collect();
    let result = Json::object([
        (
            "schema",
            Json::Str("tekmerion.dependency-closure-substitution/1".into()),
        ),
        ("task", Json::Str(task.to_string())),
        (
            "original_certificate_sha256",
            Json::Str(original_certificate.clone()),
        ),
        ("substituted_certificate_sha256", Json::Str(new_sha.clone())),
        (
            "tampered_copy",
            Json::Str(tampered_path.to_string_lossy().into_owned()),
        ),
        (
            "admission_command",
            Json::Arr(
                admission_command
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect::<Vec<Json>>(),
            ),
        ),
        ("admission_exit", Json::Int(admission_exit as i64)),
        ("accepted", Json::Bool(accepted)),
        (
            "refusal",
            Json::Arr(
                refusal_lines
                    .iter()
                    .map(|s| Json::Str(s.clone()))
                    .collect::<Vec<Json>>(),
            ),
        ),
        ("stdout", Json::Str(stdout.clone())),
        ("stderr", Json::Str(stderr.clone())),
    ]);
    let result_text = format!("{}\n", gov_util::encode_pretty_sorted(&result, 1, true));
    let _ = fs::write(target.join("result.json"), result_text);

    println!("substitution_control task={task}");
    println!("baseline admitted 1");
    println!("tampered_copy {}", tampered_path.display());
    println!("original_certificate_sha256 {original_certificate}");
    println!("substituted_certificate_sha256 {new_sha}");
    println!("admission_exit {admission_exit}");
    println!(
        "substitution_control accepted={}",
        if accepted { "true" } else { "false" }
    );
    if accepted {
        println!(
            "missing_binding: the existing admission path accepted a substituted certificate; the adjudication event's certificate binding was not enforced."
        );
    } else {
        println!("refusal:");
        for line in &refusal_lines {
            println!("{line}");
        }
    }
    if accepted {
        1
    } else {
        0
    }
}

fn safe_name(task: &str) -> String {
    let mut out = String::new();
    for ch in task.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-' {
            out.push(ch);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}

fn make_temp_dir(root: &Path, prefix: &str) -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for attempt in 0..100u32 {
        let candidate = root.join(format!(
            "{prefix}{:x}{:x}{attempt}",
            std::process::id(),
            nanos
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("could not create a unique temporary directory".into())
}

fn ensure_object<'a>(value: &'a mut Json, key: &str) -> &'a mut BTreeMap<String, Json> {
    let needs_insert = !matches!(value.get(key), Some(Json::Obj(_)));
    if needs_insert {
        if let Some(map) = value.as_obj_mut() {
            map.insert(key.to_string(), Json::Obj(BTreeMap::new()));
        }
    }
    value
        .get_mut(key)
        .and_then(Json::as_obj_mut)
        .expect("object inserted")
}

fn ensure_child_object<'a>(
    value: &'a mut BTreeMap<String, Json>,
    key: &str,
) -> &'a mut BTreeMap<String, Json> {
    if !matches!(value.get(key), Some(Json::Obj(_))) {
        value.insert(key.to_string(), Json::Obj(BTreeMap::new()));
    }
    value
        .get_mut(key)
        .and_then(Json::as_obj_mut)
        .expect("object inserted")
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let paths = Paths::new(root);
    let mut mode: Option<String> = None;
    let mut substitution_task: Option<String> = None;
    let mut dimensions = paths.dimensions.clone();
    let mut keys = paths.evidence_keys.clone();
    let mut observations = paths.observations.clone();
    let mut out = paths.out.clone();
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        let mut take = |name: &str| -> Option<String> {
            index += 1;
            if index < argv.len() {
                Some(argv[index].clone())
            } else {
                eprintln!("dependency_closure: {name} requires a value");
                None
            }
        };
        match token.as_str() {
            "--audit" => mode = Some("audit".into()),
            "--self-test" => mode = Some("self-test".into()),
            "--substitution-control" => match take("--substitution-control") {
                Some(value) => {
                    mode = Some("substitution".into());
                    substitution_task = Some(value);
                }
                None => return 2,
            },
            "--dimensions" => match take("--dimensions") {
                Some(value) => dimensions = PathBuf::from(value),
                None => return 2,
            },
            "--keys" => match take("--keys") {
                Some(value) => keys = PathBuf::from(value),
                None => return 2,
            },
            "--observations" => match take("--observations") {
                Some(value) => observations = PathBuf::from(value),
                None => return 2,
            },
            "--out" => match take("--out") {
                Some(value) => out = PathBuf::from(value),
                None => return 2,
            },
            other => {
                eprintln!("dependency_closure: unrecognized argument {other}");
                return 2;
            }
        }
        index += 1;
    }
    match mode.as_deref() {
        Some("audit") => match run_audit(root, &dimensions, &keys, &out) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("dependency_closure: {error}");
                2
            }
        },
        Some("self-test") => run_self_test(root),
        Some("substitution") => substitution_control(
            root,
            substitution_task.as_deref().unwrap_or(""),
            &dimensions,
            &keys,
            &observations,
        ),
        _ => {
            eprintln!("dependency_closure: one of --audit, --self-test or --substitution-control TASK is required");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_map_and_gap_reason_preserve_recorded_reasons() {
        let mut key_row = BTreeMap::new();
        key_row.insert(
            "evidence_key_reason".into(),
            "unavailable-components:kernel=not-recorded-at-adjudication,engine=unavailable".into(),
        );
        let reasons = reason_map(&key_row);
        assert_eq!(
            reasons.get("kernel").map(String::as_str),
            Some("not-recorded-at-adjudication")
        );
        assert_eq!(
            gap_reason(
                "transcript",
                "unknown",
                &key_row,
                &BTreeMap::new(),
                &reasons
            ),
            "not-recorded-at-adjudication"
        );
        assert_eq!(
            gap_reason("kernel", "unknown", &key_row, &BTreeMap::new(), &reasons),
            "not-recorded-at-adjudication"
        );
        assert_eq!(
            gap_reason("other", "", &key_row, &BTreeMap::new(), &reasons),
            "recorded-empty"
        );
    }
}
