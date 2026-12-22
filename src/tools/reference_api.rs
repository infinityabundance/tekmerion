//! Scoped, model-agnostic reference API (T11.131.2a port of
//! `tools/tekmerion_api.py`). **Not on the verdict path.**
//!
//! Read-only local wrapper over the shipped assurance tools: typed claim
//! assessment, the failure-evidence store, machine-readable supersession, the
//! coverage census, and the shipped `target/debug` binaries (`refcheck`,
//! `adjudicate`, `cegis`, `obligations`). Every response is one canonical JSON
//! envelope (`tekmerion.api-response/1`) with stable exit codes and errors; a
//! suggestion is explicitly non-evidential and never `admitted` or `checked`.
//!
//! All operations are native: `capabilities`, `claim.assess`, `evidence.status`,
//! `failure.list`, `failure.show`, `failure.graph`, `failure.negative`,
//! `coverage.summary`, `proof.check`, `proof.adjudicate`,
//! `certificate.synthesize`, `obstruction.analyze`, `verification.diagnostics`
//! and `withholding.status` (native validator, T11.131.2b). The API never
//! invokes Python and never accepts unvalidated evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use crate::tools::claim_assessment;
use crate::tools::csv;
use crate::tools::failure_store::{self, FailureStore};
use crate::tools::json::{self, Json};
use crate::tools::schema_validate;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};
use crate::tools::supersession;

pub const API_VERSION: &str = "1.2.0";
pub const RESPONSE_SCHEMA: &str = "tekmerion.api-response/1";

pub const EXIT_OK: i32 = 0;
pub const EXIT_NOT_ESTABLISHED: i32 = 1;
pub const EXIT_INVALID: i32 = 2;
pub const EXIT_NOT_FOUND: i32 = 3;
pub const EXIT_UNKNOWN_OPERATION: i32 = 4;
pub const EXIT_REFUSED: i32 = 5;
pub const EXIT_INTERNAL: i32 = 70;

pub const CLAIM_STATUSES: &[&str] = &["ESTABLISHED", "UNRESOLVED", "REFUTED", "STALE"];

pub const VALUE_FLAGS: &[&str] = &[
    "--task",
    "--claim",
    "--id",
    "--cert",
    "--answer",
    "--transcript",
    "--exit-code",
    "--theorem",
    "--conclusion-sha256",
    "--object-sha256",
    "--answer-digest",
    "--source",
];

pub const MAX_BINARY_OUTPUT: usize = 32768;
pub const REFCHECK_TIMEOUT: u64 = 300;
pub const ADJUDICATE_TIMEOUT: u64 = 120;
pub const CEGIS_TIMEOUT: u64 = 120;
pub const OBLIGATIONS_TIMEOUT: u64 = 120;

pub const BINARY_ENV: &[(&str, &str)] = &[
    ("refcheck", "TEKMERION_REFCHECK"),
    ("adjudicate", "TEKMERION_ADJUDICATE"),
    ("cegis", "TEKMERION_CEGIS"),
    ("obligations", "TEKMERION_OBLIGATIONS"),
];

pub const OBSTRUCTION_LIMITS: &[&str] = &[
    "read-only local reference interface; no new authority is introduced",
    "suggestions are not evidence and are never admitted or checked",
    "obstruction items are direct mappings from shipped claim residuals, failure-store records and obligations summaries; no new inference is performed",
    "a failure event or negative-knowledge record retains its own authority and epistemic category",
];

/// `(key, path, schema text)` for the embedded canonical schemas. The files
/// under `schemas/` remain the authoritative copies; `capabilities` reports
/// each file's presence, digest and whether it matches this embedded copy.
pub const SCHEMA_FILES: &[(&str, &str, &str)] = &[
    (
        "api-response",
        "schemas/tekmerion.api-response.v1.json",
        include_str!("../../schemas/tekmerion.api-response.v1.json"),
    ),
    (
        "request",
        "schemas/tekmerion.api-request.v1.json",
        include_str!("../../schemas/tekmerion.api-request.v1.json"),
    ),
    (
        "capabilities-result",
        "schemas/tekmerion.capabilities-result.v1.json",
        include_str!("../../schemas/tekmerion.capabilities-result.v1.json"),
    ),
    (
        "claim-assessment-result",
        "schemas/tekmerion.claim-assessment-result.v1.json",
        include_str!("../../schemas/tekmerion.claim-assessment-result.v1.json"),
    ),
    (
        "evidence-status-result",
        "schemas/tekmerion.evidence-status-result.v1.json",
        include_str!("../../schemas/tekmerion.evidence-status-result.v1.json"),
    ),
    (
        "failure-result",
        "schemas/tekmerion.failure-result.v1.json",
        include_str!("../../schemas/tekmerion.failure-result.v1.json"),
    ),
    (
        "withholding-status-result",
        "schemas/tekmerion.withholding-status-result.v1.json",
        include_str!("../../schemas/tekmerion.withholding-status-result.v1.json"),
    ),
    (
        "coverage-summary-result",
        "schemas/tekmerion.coverage-summary-result.v1.json",
        include_str!("../../schemas/tekmerion.coverage-summary-result.v1.json"),
    ),
    (
        "proof-check-result",
        "schemas/tekmerion.proof-check-result.v1.json",
        include_str!("../../schemas/tekmerion.proof-check-result.v1.json"),
    ),
    (
        "proof-adjudicate-result",
        "schemas/tekmerion.proof-adjudicate-result.v1.json",
        include_str!("../../schemas/tekmerion.proof-adjudicate-result.v1.json"),
    ),
    (
        "certificate-synthesis-result",
        "schemas/tekmerion.certificate-synthesis-result.v1.json",
        include_str!("../../schemas/tekmerion.certificate-synthesis-result.v1.json"),
    ),
    (
        "obstruction-analysis-result",
        "schemas/tekmerion.obstruction-analysis-result.v1.json",
        include_str!("../../schemas/tekmerion.obstruction-analysis-result.v1.json"),
    ),
    (
        "verification-diagnostics-result",
        "schemas/tekmerion.verification-diagnostics-result.v1.json",
        include_str!("../../schemas/tekmerion.verification-diagnostics-result.v1.json"),
    ),
];

pub fn embedded_schema(key: &str) -> Option<Json> {
    SCHEMA_FILES
        .iter()
        .find(|(name, _, _)| *name == key)
        .and_then(|(_, _, text)| json::parse_exact(text.as_bytes()).ok())
}

pub fn schema_path(key: &str) -> Option<&'static str> {
    SCHEMA_FILES
        .iter()
        .find(|(name, _, _)| *name == key)
        .map(|(_, path, _)| *path)
}

/// Operations in the reference API (name, arguments, summary), alphabetical.
pub const OPERATIONS: &[(&str, &[&str], &str)] = &[
    (
        "capabilities",
        &[],
        "List operations, schemas, error classes and exit codes.",
    ),
    (
        "claim.assess",
        &["--claim FILE"],
        "Assess one typed claim and return its residual and suggestions.",
    ),
    (
        "coverage.summary",
        &[],
        "Return the read-only Axis A coverage summary and consistency checks.",
    ),
    (
        "evidence.status",
        &["--task TASK"],
        "Aggregate coverage, claims, bundle presence, failures and machine-readable supersessions for one task.",
    ),
    (
        "failure.graph",
        &[],
        "Return the sorted failure link graph.",
    ),
    (
        "failure.list",
        &[],
        "Return every failure event in deterministic id order.",
    ),
    (
        "failure.negative",
        &[],
        "Return negative knowledge with its exclusion authority.",
    ),
    (
        "failure.show",
        &["--id ID"],
        "Return one failure event with diagnoses, links and negative knowledge.",
    ),
    (
        "withholding.status",
        &[],
        "Return the withholding protocol status and validator output.",
    ),
    (
        "proof.check",
        &["--cert FILE"],
        "Run the shipped refcheck binary on one repository-relative certificate and return the parsed stage diagnostic table and verdict.",
    ),
    (
        "proof.adjudicate",
        &[
            "--answer FILE",
            "--transcript FILE",
            "--exit-code N",
            "--theorem NAME",
            "--conclusion-sha256 HEX",
            "--object-sha256 HEX",
            "[--answer-digest HEX]",
            "[--source TASK]",
        ],
        "Run the shipped adjudicate binary on validated repository-relative answer and transcript files and return the structured verdict or refusal.",
    ),
    (
        "certificate.synthesize",
        &[],
        "Run the shipped N2 CEGIS pilot: exact certificate synthesis over fixed submitted helper-lemma goals; not arbitrary theorem proving.",
    ),
    (
        "obstruction.analyze",
        &["--claim FILE | --task TASK"],
        "Expose existing obstruction/residual analysis from typed claim residuals, failure-store events/negative knowledge and obligations context.",
    ),
    (
        "verification.diagnostics",
        &[],
        "Return structured obligations counts/actionable ids and selected consistency diagnostics from shipped read-only tools.",
    ),
];

pub fn trust_boundary() -> Json {
    Json::object([
        ("kind", Json::Str("reference-cli".into())),
        ("production_service", Json::Bool(false)),
        ("live_reasoning_service", Json::Bool(false)),
        ("network", Json::Bool(false)),
        ("mutates_repository", Json::Bool(false)),
        ("authority", Json::Str("existing-tools-only".into())),
        ("suggestions_are_evidence", Json::Bool(false)),
        ("promotion", Json::Str("none".into())),
        (
            "synthesis_scope",
            Json::Str(
                "existing N2 CEGIS pilot over fixed submitted goals; not arbitrary theorem proving"
                    .into(),
            ),
        ),
        (
            "note",
            Json::Str(
                "Read-only local reference CLI. It reuses tools/claim_assessment.py, \
                 tools/evidence_dimensions.py, dev/failure_store/store.py and the \
                 shipped target/debug binaries refcheck, adjudicate, cegis and \
                 obligations as thin structured wrappers. A suggestion returned by \
                 this API is never admitted or checked evidence, and this is not a \
                 live mathematical reasoning service."
                    .into(),
            ),
        ),
    ])
}

pub fn error_exit(code: &str) -> Option<i32> {
    Some(match code {
        "invalid-input" => EXIT_INVALID,
        "not-found" => EXIT_NOT_FOUND,
        "unknown-operation" => EXIT_UNKNOWN_OPERATION,
        "refused" => EXIT_REFUSED,
        "internal" => EXIT_INTERNAL,
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub detail: Option<Json>,
    pub result: Option<Json>,
    pub status: String,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        let code = if error_exit(code).is_some() {
            code.to_string()
        } else {
            "internal".to_string()
        };
        ApiError {
            code,
            message: message.into(),
            detail: None,
            result: None,
            status: "error".into(),
        }
    }

    pub fn with_detail(mut self, detail: Json) -> Self {
        self.detail = Some(detail);
        self
    }

    pub fn with_status(mut self, status: &str) -> Self {
        self.status = status.to_string();
        self
    }

    pub fn exit_code(&self) -> i32 {
        error_exit(&self.code).unwrap_or(EXIT_INTERNAL)
    }

    fn to_error_object(&self) -> Json {
        Json::object([
            ("code", Json::Str(self.code.clone())),
            ("message", Json::Str(self.message.clone())),
            ("detail", self.detail.clone().unwrap_or(Json::Null)),
            ("retryable", Json::Bool(false)),
        ])
    }
}

fn err<T>(code: &str, message: impl Into<String>) -> Result<T, ApiError> {
    Err(ApiError::new(code, message))
}

fn py_repr(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn py_str(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Bool(true)) => "True".into(),
        Some(Json::Bool(false)) => "False".into(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::UInt(n)) => n.to_string(),
        Some(Json::Num(n)) => n.to_string(),
        Some(other) => json::encode(other),
    }
}

fn py_or_empty(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Bool(false)) => String::new(),
        Some(Json::Str(s)) if s.is_empty() => String::new(),
        Some(Json::Num(n)) if *n == 0.0 => String::new(),
        Some(Json::Int(n)) if *n == 0 => String::new(),
        Some(Json::Arr(items)) if items.is_empty() => String::new(),
        Some(Json::Obj(map)) if map.is_empty() => String::new(),
        other => py_str(other),
    }
}

fn py_int(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(n)) => *n,
        Some(Json::UInt(n)) => *n as i64,
        Some(Json::Num(n)) => *n as i64,
        Some(Json::Str(s)) => s.trim().parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// Path safety and repository helpers
// ---------------------------------------------------------------------------

pub fn resolve_repo(raw: Option<&str>) -> Result<PathBuf, ApiError> {
    let raw_path = match raw {
        Some(value) => PathBuf::from(expand_user(value)),
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    let resolved = match fs::canonicalize(&raw_path) {
        Ok(path) => path,
        Err(error) => {
            return err(
                "invalid-input",
                format!("cannot resolve the repository root: {error}"),
            )
        }
    };
    if !resolved.is_dir() {
        return Err(
            ApiError::new("invalid-input", "--repo is not a directory").with_detail(Json::object(
                [("repo", Json::Str(raw_path.to_string_lossy().into_owned()))],
            )),
        );
    }
    Ok(resolved)
}

fn expand_user(raw: &str) -> String {
    if raw == "~" {
        std::env::var("HOME").unwrap_or_else(|_| raw.to_string())
    } else if let Some(rest) = raw.strip_prefix("~/") {
        match std::env::var("HOME") {
            Ok(home) => format!("{home}/{rest}"),
            Err(_) => raw.to_string(),
        }
    } else {
        raw.to_string()
    }
}

fn lexical_resolve(path: &Path) -> PathBuf {
    // Canonicalise the deepest existing ancestor and append the remaining
    // components, matching Python `Path.resolve(strict=False)`.
    let mut existing = path.to_path_buf();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(canonical) = fs::canonicalize(&existing) {
            let mut out = canonical;
            for part in tail.iter().rev() {
                out.push(part);
            }
            return out;
        }
        let Some(parent) = existing.parent() else {
            return path.to_path_buf();
        };
        let Some(name) = existing.file_name() else {
            return path.to_path_buf();
        };
        tail.push(name.to_os_string());
        existing = parent.to_path_buf();
    }
}

pub fn safe_repo_path(raw: Option<&Json>, repo: &Path, what: &str) -> Result<PathBuf, ApiError> {
    let Some(Json::Str(raw_text)) = raw else {
        return err("invalid-input", format!("{what} path is required"));
    };
    if raw_text.trim().is_empty() {
        return err("invalid-input", format!("{what} path is required"));
    }
    if raw_text.contains('\0') {
        return err("invalid-input", format!("{what} path contains a NUL byte"));
    }
    let candidate = Path::new(raw_text);
    if candidate.is_absolute() {
        return Err(ApiError::new(
            "refused",
            format!("{what} path must be repository-relative"),
        )
        .with_detail(Json::object([
            ("path", Json::Str(raw_text.clone())),
            ("reason", Json::Str("absolute-path".into())),
        ])));
    }
    if candidate
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(
            ApiError::new("refused", format!("{what} path must not contain '..'")).with_detail(
                Json::object([
                    ("path", Json::Str(raw_text.clone())),
                    ("reason", Json::Str("parent-traversal".into())),
                ]),
            ),
        );
    }
    let root = fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let joined = root.join(candidate);
    let resolved = match fs::canonicalize(&joined) {
        Ok(path) => path,
        Err(_) => lexical_resolve(&joined),
    };
    if !resolved.starts_with(&root) {
        return Err(ApiError::new(
            "refused",
            format!("{what} path escapes the repository root"),
        )
        .with_detail(Json::object([
            ("path", Json::Str(raw_text.clone())),
            ("reason", Json::Str("outside-repository".into())),
        ])));
    }
    Ok(resolved)
}

fn safe_repo_path_str(raw: &str, repo: &Path, what: &str) -> Result<PathBuf, ApiError> {
    safe_repo_path(Some(&Json::Str(raw.to_string())), repo, what)
}

fn relative_to(repo: &Path, path: &Path) -> String {
    let root = fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    match canonical.strip_prefix(&root) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn task_pattern_ok(task: &str) -> bool {
    let parts: Vec<&str> = task.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    parts.iter().all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    })
}

pub fn validate_task_value(task: Option<&Json>) -> Result<String, ApiError> {
    let Some(Json::Str(raw)) = task else {
        return err("invalid-input", "--task must be a non-empty string");
    };
    if raw.trim().is_empty() {
        return err("invalid-input", "--task must be a non-empty string");
    }
    let task = raw.trim().to_string();
    if task.contains('/') || task.contains('\\') || task.contains("..") {
        return Err(
            ApiError::new("refused", "--task must not contain path separators or '..'")
                .with_detail(Json::object([("task", Json::Str(task))])),
        );
    }
    if !task_pattern_ok(&task) {
        return Err(
            ApiError::new("invalid-input", "--task must look like 'arch.op.THEOREM'")
                .with_detail(Json::object([("task", Json::Str(task))])),
        );
    }
    Ok(task)
}

fn validate_task_str(task: &str) -> Result<String, ApiError> {
    validate_task_value(Some(&Json::Str(task.to_string())))
}

fn require_repo_file(raw: Option<&Json>, repo: &Path, what: &str) -> Result<PathBuf, ApiError> {
    let path = safe_repo_path(raw, repo, what)?;
    if !path.exists() {
        return Err(
            ApiError::new("not-found", format!("{what} file not found")).with_detail(Json::object(
                [("path", Json::Str(relative_to(repo, &path)))],
            )),
        );
    }
    if !path.is_file() {
        return Err(
            ApiError::new("invalid-input", format!("{what} must name a regular file")).with_detail(
                Json::object([("path", Json::Str(relative_to(repo, &path)))]),
            ),
        );
    }
    Ok(path)
}

fn require_repo_file_str(raw: &str, repo: &Path, what: &str) -> Result<PathBuf, ApiError> {
    require_repo_file(Some(&Json::Str(raw.to_string())), repo, what)
}

fn bound_text(text: &str) -> (String, bool) {
    let count = text.chars().count();
    if count <= MAX_BINARY_OUTPUT {
        (text.to_string(), false)
    } else {
        (text.chars().take(MAX_BINARY_OUTPUT).collect(), true)
    }
}

fn resolve_binary(repo: &Path, name: &str) -> Result<(PathBuf, Option<String>), ApiError> {
    let env_name = BINARY_ENV
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
        .unwrap_or("");
    let raw = std::env::var(env_name)
        .unwrap_or_default()
        .trim()
        .to_string();
    let (candidate, override_value) = if !raw.is_empty() {
        let candidate = PathBuf::from(expand_user(&raw));
        let candidate = if candidate.is_absolute() {
            candidate
        } else {
            repo.join(candidate)
        };
        (candidate, Some(raw))
    } else {
        (repo.join("target").join("debug").join(name), None)
    };
    let candidate = lexical_resolve(&candidate);
    if !candidate.is_file() {
        return Err(ApiError::new(
            "not-found",
            format!("the shipped {name} binary is unavailable"),
        )
        .with_detail(Json::object([
            ("binary", Json::Str(name.into())),
            ("path", Json::Str(relative_to(repo, &candidate))),
            ("env_override", Json::Str(env_name.into())),
        ])));
    }
    match fs::metadata(&candidate) {
        Ok(metadata) if metadata.permissions().mode() & 0o111 != 0 => {}
        _ => {
            return Err(ApiError::new(
                "not-found",
                format!("the shipped {name} binary is not executable"),
            )
            .with_detail(Json::object([
                ("binary", Json::Str(name.into())),
                ("path", Json::Str(relative_to(repo, &candidate))),
                ("env_override", Json::Str(env_name.into())),
            ])))
        }
    }
    Ok((candidate, override_value))
}

struct BinaryOutput {
    returncode: i32,
    stdout: String,
    stderr: String,
}

fn run_binary(argv: &[String], repo: &Path, timeout: u64) -> Result<BinaryOutput, ApiError> {
    let options = SubprocessOptions {
        cwd: Some(repo.to_path_buf()),
        timeout_ms: Some(timeout * 1000),
        max_output_bytes: 16 * 1024 * 1024,
        new_process_group: true,
        stdin_null: true,
        env_clear: false,
        envs: Vec::new(),
        kill_grace_ms: 500,
    };
    let output = match subprocess::run(argv, &options) {
        Ok(output) => output,
        Err(error) => {
            return Err(
                ApiError::new("refused", "the shipped binary could not be started").with_detail(
                    Json::object([
                        (
                            "binary",
                            Json::Str(
                                Path::new(&argv[0])
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("")
                                    .to_string(),
                            ),
                        ),
                        ("error", Json::Str(error.message)),
                    ]),
                ),
            )
        }
    };
    if output.timed_out {
        return Err(
            ApiError::new("refused", "the shipped binary exceeded the bounded timeout")
                .with_detail(Json::object([
                    (
                        "binary",
                        Json::Str(
                            Path::new(&argv[0])
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("")
                                .to_string(),
                        ),
                    ),
                    ("timeout_seconds", Json::Int(timeout as i64)),
                ])),
        );
    }
    Ok(BinaryOutput {
        returncode: output.exit_code.unwrap_or(-1),
        stdout: output.stdout_lossy(),
        stderr: output.stderr_lossy(),
    })
}

fn tool_record(repo: &Path, name: &str, path: &Path, override_value: Option<&str>) -> Json {
    Json::object([
        ("name", Json::Str(name.into())),
        ("path", Json::Str(relative_to(repo, path))),
        (
            "env_override",
            override_value
                .map(|value| Json::Str(value.to_string()))
                .unwrap_or(Json::Null),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Output parsers
// ---------------------------------------------------------------------------

fn is_only_dashes(text: &str) -> bool {
    text.chars().all(|c| c == '-')
}

fn parse_float(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok()
}

pub fn parse_refcheck_output(stdout: &str) -> Json {
    let mut verdict: Option<String> = None;
    let mut stages: Vec<Json> = Vec::new();
    let mut blobs: Vec<Json> = Vec::new();
    let mut annotated: Option<i64> = None;
    let mut in_table = false;
    let mut in_blobs = false;
    for raw in stdout.lines() {
        let stripped = raw.trim();
        if stripped.is_empty() {
            continue;
        }
        if let Some(rest) = stripped.strip_prefix("verdict:") {
            verdict = Some(rest.trim().to_string());
            in_table = false;
            in_blobs = false;
            continue;
        }
        if let Some(rest) = stripped.strip_prefix("annotated_deletions:") {
            let value = rest.trim();
            annotated = if value.chars().all(|c| c.is_ascii_digit()) && !value.is_empty() {
                value.parse::<i64>().ok()
            } else {
                None
            };
            in_blobs = false;
            continue;
        }
        if stripped == "blobs: none" {
            in_blobs = false;
            in_table = false;
            continue;
        }
        if stripped == "blobs:" {
            in_blobs = true;
            in_table = false;
            continue;
        }
        if raw.contains(" | ") {
            let cells: Vec<String> = raw
                .split(" | ")
                .map(|cell| cell.trim().to_string())
                .collect();
            if cells.len() >= 6 && cells[0] == "stage" && cells[2] == "measure" {
                in_table = true;
                in_blobs = false;
                continue;
            }
            if in_table {
                if cells
                    .iter()
                    .filter(|cell| !cell.is_empty())
                    .all(|cell| is_only_dashes(cell))
                {
                    continue;
                }
                if cells.len() >= 6 && !cells[0].is_empty() && !is_only_dashes(&cells[0]) {
                    let ms = parse_float(cells.last().unwrap());
                    stages.push(Json::object([
                        ("stage", Json::Str(cells[0].clone())),
                        ("step", Json::Str(cells[1].clone())),
                        ("measure", Json::Str(cells[2].clone())),
                        ("outcome", Json::Str(cells[3].clone())),
                        ("detail", Json::Str(cells[4..cells.len() - 1].join(" | "))),
                        ("ms", ms.map(Json::Num).unwrap_or(Json::Null)),
                    ]));
                }
                continue;
            }
        }
        if in_blobs {
            if let Some(blob) = parse_blob_line(stripped) {
                blobs.push(blob);
            }
            continue;
        }
    }
    Json::object([
        ("verdict", verdict.map(Json::Str).unwrap_or(Json::Null)),
        ("stages", Json::Arr(stages)),
        ("blobs", Json::Arr(blobs)),
        (
            "annotated_deletions",
            annotated.map(Json::Int).unwrap_or(Json::Null),
        ),
    ])
}

fn parse_blob_line(line: &str) -> Option<Json> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() != 5 {
        return None;
    }
    let kind = tokens[0];
    let declared = tokens[1].strip_prefix("declared=")?;
    let computed = tokens[2].strip_prefix("computed=")?;
    let length = tokens[3].strip_prefix("length=")?;
    let (declared_len, actual_len) = length.split_once('/')?;
    if !declared_len.chars().all(|c| c.is_ascii_digit())
        || !actual_len.chars().all(|c| c.is_ascii_digit())
        || declared_len.is_empty()
        || actual_len.is_empty()
    {
        return None;
    }
    let ok = match tokens[4] {
        "ok" => true,
        "REFUSED" => false,
        _ => return None,
    };
    Some(Json::object([
        ("kind", Json::Str(kind.into())),
        ("declared", Json::Str(declared.into())),
        ("computed", Json::Str(computed.into())),
        ("declared_len", Json::Int(declared_len.parse::<i64>().ok()?)),
        ("actual_len", Json::Int(actual_len.parse::<i64>().ok()?)),
        ("ok", Json::Bool(ok)),
    ]))
}

fn is_hex64_text(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Search for `CheckedVerdict theorem=... ... source=...` in `stdout`.
pub fn parse_checked_verdict(stdout: &str) -> Option<Json> {
    let mut search_from = 0usize;
    while let Some(relative) = stdout[search_from..].find("CheckedVerdict") {
        let start = search_from + relative;
        if let Some(verdict) = parse_checked_verdict_at(&stdout[start..]) {
            return Some(verdict);
        }
        search_from = start + "CheckedVerdict".len();
    }
    None
}

fn consume_ws(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    index
}

fn consume_prefix<'a>(text: &'a str, index: usize, prefix: &str) -> Option<&'a str> {
    let bytes = text.as_bytes();
    let index = consume_ws(bytes, index);
    if !text[index..].starts_with(prefix) {
        return None;
    }
    let start = index + prefix.len();
    let mut end = start;
    let rest = &bytes[start..];
    while end < bytes.len() && !bytes[end].is_ascii_whitespace() && bytes[end] != b']' {
        end += 1;
    }
    let _ = rest;
    if end == start {
        return None;
    }
    Some(&text[start..end])
}

fn parse_checked_verdict_at(text: &str) -> Option<Json> {
    let bytes = text.as_bytes();
    let mut index = "CheckedVerdict".len();
    if index >= bytes.len() || !bytes[index].is_ascii_whitespace() {
        // `\s+` after CheckedVerdict
        return None;
    }
    index = consume_ws(bytes, index);
    let mut take_field = |name: &str| -> Option<String> {
        let value = consume_prefix(text, index, name)?;
        index = consume_ws(bytes, index + name.len() + value.len());
        Some(value.to_string())
    };
    let theorem = take_field("theorem=")?;
    let conclusion = take_field("conclusion_sha256=")?;
    if !is_hex64_text(&conclusion) {
        return None;
    }
    let answer = take_field("answer_sha256=")?;
    if !is_hex64_text(&answer) {
        return None;
    }
    let object = take_field("object_sha256=")?;
    if !is_hex64_text(&object) {
        return None;
    }
    let hyp_raw = take_field("hyp=")?;
    if !hyp_raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let frees_raw = take_field("frees=")?;
    if !frees_raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    index = consume_ws(bytes, index);
    if !text[index..].starts_with("mask=[") {
        return None;
    }
    let mask_start = index + "mask=[".len();
    let mask_end = text[mask_start..].find(']')? + mask_start;
    let mask_content = &text[mask_start..mask_end];
    if !mask_content
        .chars()
        .all(|c| c.is_ascii_digit() || c == ',' || c.is_ascii_whitespace())
    {
        return None;
    }
    let mask: Vec<i64> = mask_content
        .split(',')
        .filter_map(|part| {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<i64>().ok()
            }
        })
        .collect();
    index = consume_ws(bytes, mask_end + 1);
    if !text[index..].starts_with("source=") {
        return None;
    }
    let source_start = index + "source=".len();
    let mut source_end = source_start;
    while source_end < bytes.len() && !bytes[source_end].is_ascii_whitespace() {
        source_end += 1;
    }
    if source_end == source_start {
        return None;
    }
    let source = &text[source_start..source_end];
    Some(Json::object([
        ("theorem", Json::Str(theorem)),
        (
            "conclusion_sha256",
            Json::Str(conclusion.to_ascii_lowercase()),
        ),
        ("answer_sha256", Json::Str(answer.to_ascii_lowercase())),
        ("object_sha256", Json::Str(object.to_ascii_lowercase())),
        ("hyp", Json::Int(hyp_raw.parse().ok()?)),
        ("frees", Json::Int(frees_raw.parse().ok()?)),
        ("mask", Json::array(mask.into_iter().map(Json::Int))),
        (
            "source",
            if source == "-" {
                Json::Null
            } else {
                Json::Str(source.to_string())
            },
        ),
    ]))
}

pub fn parse_cegis_output(stdout: &str) -> Option<Json> {
    let mut cadical: Option<String> = None;
    let mut goals: Vec<Json> = Vec::new();
    let mut reuse: Vec<Json> = Vec::new();
    let mut solver_calls: Option<i64> = None;
    let mut budget: Option<i64> = None;
    let mut exhausted: Option<bool> = None;
    let mut reused: Option<i64> = None;
    let mut section: Option<&str> = None;
    for raw in stdout.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            let body = line[1..].trim();
            if let Some(rest) = body.strip_prefix("cadical:") {
                let value = rest.trim();
                if !value.is_empty() {
                    cadical = Some(value.to_string());
                }
            }
            let tokens: Vec<&str> = body.split_whitespace().collect();
            if tokens.len() == 4
                && tokens[0].starts_with("solver_calls=")
                && tokens[1].starts_with("budget=")
                && tokens[2].starts_with("exhausted=")
                && tokens[3].starts_with("reused=")
            {
                let sc = tokens[0]["solver_calls=".len()..].parse::<i64>().ok();
                let bu = tokens[1]["budget=".len()..].parse::<i64>().ok();
                let ex = match &tokens[2]["exhausted=".len()..] {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                };
                let re = tokens[3]["reused=".len()..].parse::<i64>().ok();
                if let (Some(sc), Some(bu), Some(ex), Some(re)) = (sc, bu, ex, re) {
                    solver_calls = Some(sc);
                    budget = Some(bu);
                    exhausted = Some(ex);
                    reused = Some(re);
                }
            }
            continue;
        }
        if line == "goal proved lemmas_used certificate_digest checker_accept" {
            section = Some("goals");
            continue;
        }
        if line == "reuse lemma times_used goals" {
            section = Some("reuse");
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if section == Some("goals") {
            if tokens.len() != 5 {
                return None;
            }
            let (name, proved, lemmas, digest, accept) =
                (tokens[0], tokens[1], tokens[2], tokens[3], tokens[4]);
            if !matches!(proved, "true" | "false") || !matches!(accept, "true" | "false") {
                return None;
            }
            goals.push(Json::object([
                ("name", Json::Str(name.into())),
                ("proved", Json::Bool(proved == "true")),
                (
                    "lemmas_used",
                    if lemmas == "-" {
                        Json::array([])
                    } else {
                        Json::array(
                            lemmas
                                .split(',')
                                .filter(|item| !item.is_empty())
                                .map(|item| Json::Str(item.into())),
                        )
                    },
                ),
                (
                    "certificate_digest",
                    if digest == "-" {
                        Json::Null
                    } else {
                        Json::Str(digest.into())
                    },
                ),
                ("checker_accept", Json::Bool(accept == "true")),
            ]));
        } else if section == Some("reuse") {
            if tokens.len() != 4 || tokens[0] != "reuse" {
                return None;
            }
            let times_used = tokens[2].parse::<i64>().ok()?;
            reuse.push(Json::object([
                ("lemma", Json::Str(tokens[1].into())),
                ("times_used", Json::Int(times_used)),
                (
                    "goals",
                    if tokens[3] == "-" {
                        Json::array([])
                    } else {
                        Json::array(
                            tokens[3]
                                .split(',')
                                .filter(|item| !item.is_empty())
                                .map(|item| Json::Str(item.into())),
                        )
                    },
                ),
            ]));
        }
    }
    let (Some(solver_calls), Some(budget), Some(exhausted), Some(reused)) =
        (solver_calls, budget, exhausted, reused)
    else {
        return None;
    };
    if goals.is_empty() {
        return None;
    }
    Some(Json::object([
        ("cadical", cadical.map(Json::Str).unwrap_or(Json::Null)),
        ("goals", Json::Arr(goals)),
        ("reuse", Json::Arr(reuse)),
        ("solver_calls", Json::Int(solver_calls)),
        ("budget", Json::Int(budget)),
        ("exhausted", Json::Bool(exhausted)),
        ("reused", Json::Int(reused)),
    ]))
}

// ---------------------------------------------------------------------------
// Authority wrappers (native Rust ports; no Python subprocess)
// ---------------------------------------------------------------------------

fn assess_claim_file(repo: &Path, claim_path: &Path) -> Result<(i32, Json), ApiError> {
    let data = fs::read(claim_path).map_err(|error| {
        ApiError::new("invalid-input", "the claim file was rejected")
            .with_detail(Json::object([("reason", Json::Str(error.to_string()))]))
    })?;
    let raw = json::parse_exact(&data).map_err(|error| {
        ApiError::new("invalid-input", "the claim file was rejected")
            .with_detail(Json::object([("reason", Json::Str(error))]))
    })?;
    if !matches!(raw, Json::Obj(_)) {
        return Err(
            ApiError::new("invalid-input", "the claim file was rejected").with_detail(
                Json::object([("reason", Json::Str("claim must be a JSON object".into()))]),
            ),
        );
    }
    let validated = claim_assessment::validate_claim_schema(&raw).map_err(|error| {
        ApiError::new("invalid-input", "the claim file was rejected")
            .with_detail(Json::object([("reason", Json::Str(error.0))]))
    })?;
    let assessment = claim_assessment::assess_claim(&validated, repo);
    let status = assessment.get_str("status").unwrap_or("");
    if !CLAIM_STATUSES.contains(&status) {
        return err(
            "internal",
            "the claim assessment result is missing its typed status",
        );
    }
    if assessment.get_bool("statement_is_authority") != Some(false) {
        return err(
            "internal",
            "the claim assessment did not mark prose as non-authority",
        );
    }
    let code = if status == "ESTABLISHED" { 0 } else { 1 };
    Ok((code, assessment))
}

fn load_failure_store(repo: &Path) -> Result<FailureStore, ApiError> {
    let module_path = repo.join("src").join("tools").join("failure_store.rs");
    if !module_path.is_file() {
        return Err(
            ApiError::new("not-found", "failure store native module is absent").with_detail(
                Json::object([("path", Json::Str(relative_to(repo, &module_path)))]),
            ),
        );
    }
    let root = repo.join("research").join("failures");
    if !root.is_dir() {
        return Err(
            ApiError::new("not-found", "failure store directory is absent").with_detail(
                Json::object([("path", Json::Str(relative_to(repo, &root)))]),
            ),
        );
    }
    Ok(FailureStore::new(root, Some(repo.to_path_buf())))
}

fn store_read(store: &FailureStore, kind: &str) -> Result<BTreeMap<String, Json>, ApiError> {
    store.records(kind).map_err(|error| {
        ApiError::new("internal", "the failure store does not validate")
            .with_detail(Json::Str(error.0))
    })
}

fn load_supersession_status(repo: &Path, task: &str) -> Result<Option<Json>, ApiError> {
    let registry_path = repo
        .join("research")
        .join("axis-a")
        .join("supersessions.json");
    if !registry_path.is_file() {
        return Ok(None);
    }
    let registry = supersession::load_registry(repo, None).map_err(|error| {
        ApiError::new("internal", "the supersession registry cannot be read")
            .with_detail(Json::Str(error.0))
    })?;
    let problems = supersession::validate_registry(&registry, repo);
    if !problems.is_empty() {
        return Err(
            ApiError::new("internal", "the supersession registry does not validate")
                .with_detail(Json::array(problems.into_iter().map(Json::Str))),
        );
    }
    Ok(Some(supersession::status_for_task(&registry, task)))
}

// ---------------------------------------------------------------------------
// Suggestions (never evidence)
// ---------------------------------------------------------------------------

fn suggestion(kind: &str, action: &str, basis: &str, role: &str, capability: &str) -> Json {
    Json::object([
        ("label", Json::Str("suggestion".into())),
        ("status", Json::Str("suggestion".into())),
        ("kind", Json::Str(kind.into())),
        ("role", Json::Str(role.into())),
        ("capability", Json::Str(capability.into())),
        ("action", Json::Str(action.into())),
        ("basis", Json::Str(basis.into())),
        ("is_evidence", Json::Bool(false)),
        ("admitted", Json::Bool(false)),
        ("checked", Json::Bool(false)),
    ])
}

fn suggestion_from_residual(index: usize, item: &Json) -> Option<Json> {
    if !matches!(item, Json::Obj(_)) {
        return None;
    }
    let class = py_str(item.get("class"));
    let role = py_str(item.get("role"));
    let kind = py_str(item.get("kind"));
    let basis = format!("residual[{index}]:{class}");
    match class.as_str() {
        "MissingEvidence" => {
            let action = format!(
                "obtain and bind a validated {} record for role {}; the role is not evidence until it validates",
                if kind.is_empty() { "required" } else { &kind },
                if role.is_empty() { "<unnamed>" } else { &role }
            );
            Some(suggestion("obtain-evidence", &action, &basis, &role, ""))
        }
        "MissingMechanism" => {
            let transition = py_str(item.get("transition"));
            let action = format!(
                "a validated record must support transition {}; prose and a declared chain are not authority",
                py_repr(&transition)
            );
            Some(suggestion("supply-mechanism", &action, &basis, "", ""))
        }
        "MissingCapability" => {
            let capability = py_str(item.get("capability"));
            let action = format!(
                "declare and implement capability {}, or remove the role; an unimplemented capability cannot establish anything",
                py_repr(&capability)
            );
            Some(suggestion(
                "implement-capability",
                &action,
                &basis,
                &role,
                &capability,
            ))
        }
        _ => None,
    }
}

fn suggestions_from_residual(residual: &[Json]) -> Vec<Json> {
    residual
        .iter()
        .enumerate()
        .filter_map(|(index, item)| suggestion_from_residual(index, item))
        .collect()
}

fn promotion_record(suggestions: &[Json]) -> Json {
    let admitted = suggestions
        .iter()
        .filter(|item| item.get_bool("admitted") == Some(true))
        .count();
    let checked = suggestions
        .iter()
        .filter(|item| item.get_bool("checked") == Some(true))
        .count();
    Json::object([
        ("suggestions_total", Json::Int(suggestions.len() as i64)),
        ("suggestions_admitted", Json::Int(admitted as i64)),
        ("suggestions_checked", Json::Int(checked as i64)),
        ("evidence_from_suggestions", Json::Bool(false)),
    ])
}

// ---------------------------------------------------------------------------
// Outcome envelope
// ---------------------------------------------------------------------------

pub struct Outcome {
    pub result: Option<Json>,
    pub status: String,
    pub ok: bool,
    pub schema_key: Option<&'static str>,
    pub exit_code: i32,
    pub error: Option<Json>,
}

fn success(result: Json, schema_key: &'static str) -> Result<Outcome, ApiError> {
    Ok(Outcome {
        result: Some(result),
        status: "ok".into(),
        ok: true,
        schema_key: Some(schema_key),
        exit_code: EXIT_OK,
        error: None,
    })
}

fn make_envelope(
    operation: &str,
    ok: bool,
    status: &str,
    result: Option<Json>,
    error: Option<Json>,
) -> Json {
    Json::object([
        ("schema", Json::Str(RESPONSE_SCHEMA.into())),
        ("api_version", Json::Str(API_VERSION.into())),
        ("operation", Json::Str(operation.into())),
        ("ok", Json::Bool(ok)),
        ("status", Json::Str(status.into())),
        ("result", result.unwrap_or(Json::Null)),
        ("error", error.unwrap_or(Json::Null)),
        ("trust_boundary", trust_boundary()),
    ])
}

// ---------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------

fn op_capabilities(repo: &Path) -> Result<Json, ApiError> {
    let mut operations_sorted: Vec<&(&str, &[&str], &str)> = OPERATIONS.iter().collect();
    operations_sorted.sort_by_key(|(name, _, _)| *name);
    let operations: Vec<Json> = operations_sorted
        .into_iter()
        .map(|(name, arguments, summary)| {
            Json::object([
                ("name", Json::Str((*name).into())),
                (
                    "arguments",
                    Json::array(arguments.iter().map(|a| Json::Str((*a).into()))),
                ),
                ("summary", Json::Str((*summary).into())),
                ("mutating", Json::Bool(false)),
                ("idempotent", Json::Bool(true)),
            ])
        })
        .collect();
    let mut schema_rows: Vec<Json> = Vec::new();
    let mut schema_files_sorted: Vec<&(&str, &str, &str)> = SCHEMA_FILES.iter().collect();
    schema_files_sorted.sort_by_key(|(key, _, _)| *key);
    for (key, relative, embedded_text) in schema_files_sorted {
        let embedded = json::parse_exact(embedded_text.as_bytes()).ok();
        let path = repo.join(relative);
        let present = path.is_file();
        let mut digest: Option<String> = None;
        let mut matches = false;
        if present {
            if let Ok(bytes) = fs::read(&path) {
                digest = Some(sha256::hex(&bytes));
                if let (Ok(parsed), Some(schema)) = (json::parse_exact(&bytes), &embedded) {
                    matches = &parsed == schema;
                }
            }
        }
        let id = embedded
            .as_ref()
            .and_then(|schema| schema.get_str("$id"))
            .map(str::to_string)
            .unwrap_or_else(|| (*key).to_string());
        schema_rows.push(Json::object([
            ("id", Json::Str(id)),
            ("key", Json::Str((*key).into())),
            ("path", Json::Str((*relative).into())),
            ("present", Json::Bool(present)),
            ("sha256", digest.map(Json::Str).unwrap_or(Json::Null)),
            ("matches_canonical", Json::Bool(matches)),
        ]));
    }
    let error_codes: Vec<String> = [
        "internal",
        "invalid-input",
        "not-found",
        "refused",
        "unknown-operation",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let authority = Json::object([
        (
            "claim_assessment",
            Json::Str("tools/claim_assessment.py (subprocess, --json)".into()),
        ),
        (
            "withholding",
            Json::Str("tools/evidence_dimensions.py --check-withholding".into()),
        ),
        (
            "failure_store",
            Json::Str("dev/failure_store/store.py (imported, read-only)".into()),
        ),
        (
            "coverage",
            Json::Str("research/axis-a/coverage-summary.json (read-only)".into()),
        ),
        (
            "proof_check",
            Json::Str("target/debug/refcheck (subprocess, thin structured wrapper)".into()),
        ),
        (
            "adjudicate",
            Json::Str("target/debug/adjudicate (subprocess, thin structured wrapper)".into()),
        ),
        (
            "certificate_synthesis",
            Json::Str(
                "target/debug/cegis (subprocess, deterministic N2 CEGIS pilot over fixed submitted goals)"
                    .into(),
            ),
        ),
        (
            "obligations",
            Json::Str("target/debug/obligations (subprocess, --json and --dashboard --json)".into()),
        ),
        (
            "reuse",
            Json::Str("these authorities are reused, not duplicated".into()),
        ),
    ]);
    Ok(Json::object([
        ("api_version", Json::Str(API_VERSION.into())),
        ("operations", Json::Arr(operations)),
        (
            "error_codes",
            Json::array(error_codes.into_iter().map(Json::Str)),
        ),
        (
            "exit_codes",
            Json::object([
                ("0", Json::Str("success".into())),
                ("1", Json::Str("claim not established".into())),
                ("2", Json::Str("invalid-input".into())),
                ("3", Json::Str("not-found".into())),
                ("4", Json::Str("unknown-operation".into())),
                ("5", Json::Str("refused".into())),
                ("70", Json::Str("internal".into())),
            ]),
        ),
        ("authority", authority),
        ("schemas", Json::Arr(schema_rows)),
        ("trust_boundary", trust_boundary()),
    ]))
}

fn op_claim_assess(repo: &Path, claim: &str) -> Result<Outcome, ApiError> {
    let claim_path = safe_repo_path_str(claim, repo, "--claim")?;
    if !claim_path.exists() {
        return Err(
            ApiError::new("not-found", "claim file not found").with_detail(Json::object([(
                "path",
                Json::Str(relative_to(repo, &claim_path)),
            )])),
        );
    }
    if !claim_path.is_file() {
        return Err(
            ApiError::new("invalid-input", "--claim must name a regular file").with_detail(
                Json::object([("path", Json::Str(relative_to(repo, &claim_path)))]),
            ),
        );
    }
    let read_text = fs::read(&claim_path)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    let raw = match read_text {
        Some(text) => match json::parse_exact(text.as_bytes()) {
            Ok(value) => value,
            Err(error) => {
                return Err(
                    ApiError::new("invalid-input", "claim file is not readable JSON").with_detail(
                        Json::object([
                            ("path", Json::Str(relative_to(repo, &claim_path))),
                            ("reason", Json::Str(error)),
                        ]),
                    ),
                )
            }
        },
        None => {
            return Err(
                ApiError::new("invalid-input", "claim file is not readable JSON").with_detail(
                    Json::object([
                        ("path", Json::Str(relative_to(repo, &claim_path))),
                        (
                            "reason",
                            Json::Str("claim file is unreadable or not UTF-8".into()),
                        ),
                    ]),
                ),
            )
        }
    };
    if !matches!(raw, Json::Obj(_)) {
        return Err(
            ApiError::new("invalid-input", "claim file must contain a JSON object").with_detail(
                Json::object([("path", Json::Str(relative_to(repo, &claim_path)))]),
            ),
        );
    }
    let (_, assessment) = assess_claim_file(repo, &claim_path)?;
    let residual = assessment
        .get("residual")
        .and_then(Json::as_array)
        .map(|items| items.to_vec());
    let validated_roles = assessment
        .get("validated_roles")
        .and_then(Json::as_array)
        .map(|items| items.to_vec());
    let (Some(residual), Some(validated_roles)) = (residual, validated_roles) else {
        return err(
            "internal",
            "the claim assessment result is missing its residual or validated roles",
        );
    };
    let suggestions = suggestions_from_residual(&residual);
    let target = raw
        .get("target")
        .filter(|value| matches!(value, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let id = {
        let raw_id = py_or_empty(raw.get("id"));
        if raw_id.is_empty() {
            py_or_empty(assessment.get("id"))
        } else {
            raw_id
        }
    };
    let transition = {
        let raw_transition = py_or_empty(raw.get("transition"));
        if raw_transition.is_empty() {
            py_or_empty(assessment.get("transition"))
        } else {
            raw_transition
        }
    };
    let status = assessment.get_str("status").unwrap_or("").to_string();
    let result = Json::object([
        (
            "claim",
            Json::object([
                ("id", Json::Str(id)),
                ("path", Json::Str(relative_to(repo, &claim_path))),
                (
                    "sha256",
                    Json::Str(sha256::hex(&fs::read(&claim_path).unwrap_or_default())),
                ),
                ("transition", Json::Str(transition)),
                ("target", target),
            ]),
        ),
        ("status", Json::Str(status.clone())),
        ("assessment", assessment),
        ("validated_roles", Json::Arr(validated_roles)),
        ("residual", Json::Arr(residual)),
        ("suggestions", Json::Arr(suggestions.clone())),
        ("promotion", promotion_record(&suggestions)),
    ]);
    let established = status == "ESTABLISHED";
    Ok(Outcome {
        result: Some(result),
        status: if established { "ok" } else { "not-established" }.into(),
        ok: true,
        schema_key: Some("claim-assessment-result"),
        exit_code: if established {
            EXIT_OK
        } else {
            EXIT_NOT_ESTABLISHED
        },
        error: None,
    })
}

fn read_coverage_row(repo: &Path, task: &str) -> (Option<Json>, bool) {
    let path = repo.join("research").join("axis-a").join("coverage.csv");
    if !path.is_file() {
        return (None, false);
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return (None, true);
    };
    let Ok(rows) = csv::parse(&text) else {
        return (None, true);
    };
    let Some((header, body)) = rows.split_first() else {
        return (None, true);
    };
    let task_index = header.iter().position(|name| name == "task");
    let Some(task_index) = task_index else {
        return (None, true);
    };
    for row in body {
        if row.get(task_index).map(String::as_str) == Some(task) {
            let mut map = BTreeMap::new();
            for (index, name) in header.iter().enumerate() {
                map.insert(name.clone(), row.get(index).cloned().unwrap_or_default());
            }
            return (
                Some(Json::Obj(
                    map.into_iter().map(|(k, v)| (k, Json::Str(v))).collect(),
                )),
                true,
            );
        }
    }
    (None, true)
}

fn evidence_bundle(repo: &Path, task: &str) -> Option<Json> {
    let parts: Vec<&str> = task.split('.').collect();
    if parts.len() < 3 {
        return None;
    }
    let directory = repo
        .join("research")
        .join("evidence")
        .join(format!("{}.{}", parts[0], parts[1]));
    let manifest = directory.join("MANIFEST.json");
    if !manifest.is_file() {
        return None;
    }
    let mut record = BTreeMap::new();
    record.insert("path".to_string(), Json::Str(relative_to(repo, &directory)));
    record.insert(
        "manifest_path".to_string(),
        Json::Str(relative_to(repo, &manifest)),
    );
    record.insert("present".to_string(), Json::Bool(true));
    record.insert(
        "sha256".to_string(),
        Json::Str(sha256::hex(&fs::read(&manifest).ok()?)),
    );
    record.insert("verdict_status".to_string(), Json::Null);
    record.insert("admitted".to_string(), Json::Null);
    let Ok(bytes) = fs::read(&manifest) else {
        return Some(Json::Obj(record));
    };
    let Ok(body) = json::parse_exact(&bytes) else {
        return Some(Json::Obj(record));
    };
    if let Some(verdict) = body
        .get("verdict")
        .filter(|value| matches!(value, Json::Obj(_)))
    {
        record.insert(
            "verdict_status".to_string(),
            verdict.get("status").cloned().unwrap_or(Json::Null),
        );
        record.insert(
            "admitted".to_string(),
            verdict.get("admitted").cloned().unwrap_or(Json::Null),
        );
    }
    Some(Json::Obj(record))
}

fn path_stem(path: &Path) -> String {
    path.file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_string()
}

fn claims_for_task(repo: &Path, task: &str) -> Result<(Vec<Json>, Vec<Json>), ApiError> {
    let claims_dir = repo.join("research").join("assessments").join("claims");
    let mut rows: Vec<Json> = Vec::new();
    let mut errors: Vec<Json> = Vec::new();
    if !claims_dir.is_dir() {
        return Ok((rows, errors));
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(&claims_dir).map_err(|error| {
        ApiError::new("internal", format!("cannot read claims directory: {error}"))
    })? {
        let entry = entry.map_err(|error| {
            ApiError::new("internal", format!("cannot read claims directory: {error}"))
        })?;
        let path = entry.path();
        if path.is_file() && path.to_string_lossy().ends_with(".claim.json") {
            paths.push(path);
        }
    }
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    for path in paths {
        let path_rel = relative_to(repo, &path);
        let text = match fs::read(&path)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
        {
            Some(text) => text,
            None => {
                errors.push(Json::object([
                    ("path", Json::Str(path_rel)),
                    ("error", Json::Str("unreadable-claim".into())),
                    (
                        "detail",
                        Json::Str("claim file is unreadable or not UTF-8".into()),
                    ),
                ]));
                continue;
            }
        };
        let raw = match json::parse_exact(text.as_bytes()) {
            Ok(value) => value,
            Err(error) => {
                errors.push(Json::object([
                    ("path", Json::Str(path_rel)),
                    ("error", Json::Str("unreadable-claim".into())),
                    ("detail", Json::Str(error)),
                ]));
                continue;
            }
        };
        if !matches!(raw, Json::Obj(_)) {
            errors.push(Json::object([
                ("path", Json::Str(path_rel)),
                ("error", Json::Str("claim-not-an-object".into())),
            ]));
            continue;
        }
        let target = raw
            .get("target")
            .filter(|value| matches!(value, Json::Obj(_)))
            .cloned()
            .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
        if target.get_str("task") != Some(task) {
            continue;
        }
        match assess_claim_file(repo, &path) {
            Err(error) => {
                let id = {
                    let raw_id = py_or_empty(raw.get("id"));
                    if raw_id.is_empty() {
                        path_stem(&path)
                    } else {
                        raw_id
                    }
                };
                rows.push(Json::object([
                    ("id", Json::Str(id)),
                    ("path", Json::Str(path_rel)),
                    ("status", Json::Str("error".into())),
                    ("transition", Json::Str(py_or_empty(raw.get("transition")))),
                    ("validated_roles", Json::array([])),
                    ("residual_count", Json::Int(0)),
                    (
                        "error",
                        Json::object([
                            ("code", Json::Str(error.code)),
                            ("message", Json::Str(error.message)),
                        ]),
                    ),
                ]));
            }
            Ok((_, assessment)) => {
                let id = {
                    let raw_id = py_or_empty(raw.get("id"));
                    if !raw_id.is_empty() {
                        raw_id
                    } else {
                        let assessment_id = py_or_empty(assessment.get("id"));
                        if !assessment_id.is_empty() {
                            assessment_id
                        } else {
                            path_stem(&path)
                        }
                    }
                };
                let validated_roles = assessment
                    .get("validated_roles")
                    .and_then(Json::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                let residual_count = assessment
                    .get("residual")
                    .and_then(Json::as_array)
                    .map(|items| items.len() as i64)
                    .unwrap_or(0);
                let mechanism_supported = assessment
                    .get("mechanism")
                    .and_then(|mechanism| mechanism.get("supported"))
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                rows.push(Json::object([
                    ("id", Json::Str(id)),
                    ("path", Json::Str(path_rel)),
                    (
                        "status",
                        Json::Str(assessment.get_str("status").unwrap_or("").to_string()),
                    ),
                    (
                        "transition",
                        assessment.get("transition").cloned().unwrap_or(Json::Null),
                    ),
                    ("validated_roles", Json::Arr(validated_roles)),
                    ("residual_count", Json::Int(residual_count)),
                    ("mechanism_supported", Json::Bool(mechanism_supported)),
                ]));
            }
        }
    }
    rows.sort_by(|a, b| {
        (py_str(a.get("id")), py_str(a.get("path")))
            .cmp(&(py_str(b.get("id")), py_str(b.get("path"))))
    });
    errors.sort_by(|a, b| py_str(a.get("path")).cmp(&py_str(b.get("path"))));
    Ok((rows, errors))
}

fn mentioning_events(
    store: &FailureStore,
    task: &str,
    superseded: &[Json],
) -> Result<Vec<Json>, ApiError> {
    let events = store_read(store, "event")?;
    let mut superseded_index: BTreeMap<(String, String), Json> = BTreeMap::new();
    for record in superseded {
        let path = py_or_empty(record.get("path"));
        let digest = py_or_empty(record.get("sha256"));
        if !path.is_empty() && !digest.is_empty() {
            superseded_index.insert((path, digest), record.clone());
        }
    }
    let mut rows = Vec::new();
    for (event_id, event) in &events {
        let haystack = format!(
            "{} {} {}",
            py_or_empty(event.get("attempt")),
            py_or_empty(event.get("obligation")),
            py_or_empty(event.get("context"))
        );
        if !haystack.contains(task) {
            continue;
        }
        let outcome = event.get("outcome").cloned().unwrap_or(Json::Null);
        let derived = failure_store::classify(&outcome).map_err(|error| {
            ApiError::new("internal", "the failure store does not validate")
                .with_detail(Json::Str(error.0))
        })?;
        let mut matched_ids: BTreeSet<String> = BTreeSet::new();
        let mut matched_paths: BTreeSet<String> = BTreeSet::new();
        let mut matched_reasons: BTreeSet<String> = BTreeSet::new();
        if let Some(provenance) = event.get("provenance").and_then(Json::as_array) {
            for source in provenance {
                let key = (
                    py_or_empty(source.get("path")),
                    py_or_empty(source.get("sha256")),
                );
                let Some(record) = superseded_index.get(&key) else {
                    continue;
                };
                if let Some(ids) = record.get("supersession_ids").and_then(Json::as_array) {
                    for id in ids {
                        if let Some(id) = id.as_str() {
                            matched_ids.insert(id.to_string());
                        }
                    }
                }
                matched_paths.insert(py_or_empty(record.get("path")));
                if let Some(reasons) = record.get("reasons").and_then(Json::as_array) {
                    for reason in reasons {
                        if let Some(reason) = reason.as_str() {
                            matched_reasons.insert(reason.to_string());
                        }
                    }
                }
            }
        }
        let effective_status = if matched_ids.is_empty() {
            "current"
        } else {
            "superseded"
        };
        rows.push(Json::object([
            ("id", Json::Str(event_id.clone())),
            ("outcome_type", Json::Str(py_str(outcome.get("type")))),
            ("kind", Json::Str(derived.kind.into())),
            ("epistemic_category", Json::Str(derived.category.into())),
            ("logical_invalidity", Json::Bool(derived.logical_invalidity)),
            (
                "obligation",
                event.get("obligation").cloned().unwrap_or(Json::Null),
            ),
            (
                "attempt",
                event.get("attempt").cloned().unwrap_or(Json::Null),
            ),
            ("effective_status", Json::Str(effective_status.into())),
            (
                "superseded_by",
                Json::array(matched_ids.into_iter().map(Json::Str)),
            ),
            (
                "superseded_paths",
                Json::array(matched_paths.into_iter().map(Json::Str)),
            ),
            (
                "superseded_reasons",
                Json::array(matched_reasons.into_iter().map(Json::Str)),
            ),
        ]));
    }
    Ok(rows)
}

fn op_evidence_status(repo: &Path, task: &str) -> Result<Outcome, ApiError> {
    let task = validate_task_str(task)?;
    let (coverage, coverage_present) = read_coverage_row(repo, &task);
    let (claims, claim_errors) = claims_for_task(repo, &task)?;
    let bundle = evidence_bundle(repo, &task);
    let mut notes: Vec<String> = Vec::new();
    let supersession_status = load_supersession_status(repo, &task)?;
    let (supersessions, superseded, current_effective);
    if let Some(status) = supersession_status {
        supersessions = status
            .get("supersessions")
            .and_then(Json::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        superseded = status
            .get("superseded")
            .and_then(Json::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        current_effective = status
            .get("current_effective")
            .and_then(Json::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for record in &superseded {
            let paths: Vec<String> = record
                .get("superseded_by")
                .and_then(Json::as_array)
                .map(|items| items.iter().map(|item| py_str(item.get("path"))).collect())
                .unwrap_or_default();
            notes.push(format!(
                "{} is superseded and is not the current effective record; it is superseded by {}",
                py_str(record.get("path")),
                paths.join(", ")
            ));
        }
    } else {
        supersessions = Vec::new();
        superseded = Vec::new();
        current_effective = Vec::new();
        notes.push("no supersession registry is present".into());
    }
    let failures = match load_failure_store(repo) {
        Ok(store) => mentioning_events(&store, &task, &superseded)?,
        Err(error) if error.code == "not-found" => {
            notes.push("the failure store is unavailable; no failure events were read".into());
            Vec::new()
        }
        Err(error) => return Err(error),
    };
    let established: Vec<String> = claims
        .iter()
        .filter(|row| row.get_str("status") == Some("ESTABLISHED"))
        .map(|row| py_str(row.get("id")))
        .collect();
    let unresolved: Vec<String> = claims
        .iter()
        .filter(|row| {
            matches!(
                row.get_str("status"),
                Some("UNRESOLVED" | "REFUTED" | "STALE" | "error")
            )
        })
        .map(|row| py_str(row.get("id")))
        .collect();
    let status = if claims.is_empty() {
        "uncovered"
    } else if established.len() == claims.len() {
        "established"
    } else if !established.is_empty() {
        "mixed"
    } else {
        "unresolved"
    };
    if !coverage_present {
        notes.push("research/axis-a/coverage.csv is absent".into());
    } else if coverage.is_none() {
        notes.push("the task has no coverage row".into());
    }
    if !claim_errors.is_empty() {
        notes.push(format!(
            "{} claim file(s) could not be read",
            claim_errors.len()
        ));
    }
    if claims.is_empty() {
        notes.push("no claim in research/assessments/claims targets this task".into());
    }
    if bundle.is_none() {
        notes.push("no evidence bundle directory was found for this task".into());
    }
    if status == "mixed" {
        notes.push(
            "at least one claim is established and at least one is not; the aggregate status never hides the unresolved claim"
                .into(),
        );
    }
    let result = Json::object([
        ("task", Json::Str(task)),
        ("status", Json::Str(status.into())),
        ("coverage", coverage.unwrap_or(Json::Null)),
        ("claims", Json::Arr(claims)),
        ("claim_errors", Json::Arr(claim_errors)),
        (
            "established_claims",
            Json::array(established.into_iter().map(Json::Str)),
        ),
        (
            "unresolved_claims",
            Json::array(unresolved.into_iter().map(Json::Str)),
        ),
        ("evidence_bundle", bundle.unwrap_or(Json::Null)),
        ("failures", Json::Arr(failures)),
        ("supersessions", Json::Arr(supersessions)),
        ("superseded", Json::Arr(superseded)),
        ("current_effective", Json::Arr(current_effective)),
        ("notes", Json::array(notes.into_iter().map(Json::Str))),
    ]);
    success(result, "evidence-status-result")
}

fn failure_counts(
    events: &BTreeMap<String, Json>,
    links: &BTreeMap<String, Json>,
    diagnoses: &BTreeMap<String, Json>,
    negative: &BTreeMap<String, Json>,
) -> Json {
    let established = links
        .values()
        .filter(|link| link.get_str("status") == Some("established"))
        .count() as i64;
    let certified = negative
        .values()
        .filter(|entry| entry.get_str("authority") == Some("certified_impossibility"))
        .count() as i64;
    let mut logical = 0i64;
    for event in events.values() {
        let outcome = event.get("outcome").cloned().unwrap_or(Json::Null);
        if let Ok(derived) = failure_store::classify(&outcome) {
            if derived.logical_invalidity {
                logical += 1;
            }
        }
    }
    Json::object([
        ("events", Json::Int(events.len() as i64)),
        ("diagnoses", Json::Int(diagnoses.len() as i64)),
        ("links", Json::Int(links.len() as i64)),
        ("links_established", Json::Int(established)),
        (
            "links_hypothesis",
            Json::Int(links.len() as i64 - established),
        ),
        ("negative_knowledge", Json::Int(negative.len() as i64)),
        ("certified_impossibilities", Json::Int(certified)),
        (
            "empirical_strategy_failures",
            Json::Int(negative.len() as i64 - certified),
        ),
        ("logical_refutations", Json::Int(logical)),
    ])
}

fn op_failure_list(repo: &Path) -> Result<Outcome, ApiError> {
    let store = load_failure_store(repo)?;
    let events = store_read(&store, "event")?;
    let diagnoses = store_read(&store, "diagnosis")?;
    let links = store_read(&store, "link")?;
    let negative = store_read(&store, "negative")?;
    let mut rows = Vec::new();
    for (event_id, event) in &events {
        let outcome = event.get("outcome").cloned().unwrap_or(Json::Null);
        let derived = failure_store::classify(&outcome).map_err(|error| {
            ApiError::new("internal", "the failure store does not validate")
                .with_detail(Json::Str(error.0))
        })?;
        rows.push(Json::object([
            ("id", Json::Str(event_id.clone())),
            ("outcome_type", Json::Str(py_str(outcome.get("type")))),
            ("kind", Json::Str(derived.kind.into())),
            ("epistemic_category", Json::Str(derived.category.into())),
            ("logical_invalidity", Json::Bool(derived.logical_invalidity)),
            (
                "retention_tier",
                event
                    .get("retention")
                    .and_then(|r| r.get("tier"))
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "attempt",
                event.get("attempt").cloned().unwrap_or(Json::Null),
            ),
            (
                "obligation",
                event.get("obligation").cloned().unwrap_or(Json::Null),
            ),
            (
                "effective_status",
                event
                    .get("effective_status")
                    .cloned()
                    .unwrap_or_else(|| Json::Str("current".into())),
            ),
            (
                "superseded_by",
                event
                    .get("superseded_by")
                    .cloned()
                    .filter(|v| !v.is_null())
                    .unwrap_or_else(|| Json::array([])),
            ),
        ]));
    }
    let result = Json::object([
        ("view", Json::Str("list".into())),
        ("events", Json::Arr(rows)),
        (
            "counts",
            failure_counts(&events, &links, &diagnoses, &negative),
        ),
    ]);
    success(result, "failure-result")
}

fn resolve_event(events: &BTreeMap<String, Json>, prefix: &str) -> Result<String, ApiError> {
    if prefix.trim().is_empty() {
        return err(
            "invalid-input",
            "--id must be a non-empty event id or prefix",
        );
    }
    let prefix = prefix.trim();
    if events.contains_key(prefix) {
        return Ok(prefix.to_string());
    }
    let matches: Vec<String> = events
        .keys()
        .filter(|id| id.starts_with(prefix))
        .cloned()
        .collect();
    if matches.is_empty() {
        return Err(
            ApiError::new("not-found", "no failure event matches the id or prefix")
                .with_detail(Json::object([("id", Json::Str(prefix.to_string()))])),
        );
    }
    if matches.len() > 1 {
        return Err(
            ApiError::new("invalid-input", "the id prefix is ambiguous").with_detail(Json::object(
                [
                    ("id", Json::Str(prefix.to_string())),
                    (
                        "matches",
                        Json::array(matches.iter().map(|m| Json::Str(m.clone()))),
                    ),
                ],
            )),
        );
    }
    Ok(matches[0].clone())
}

fn failure_next_actions(event: &Json, links: &[Json]) -> Vec<Json> {
    let mut actions = Vec::new();
    let outcome = event
        .get("outcome")
        .filter(|value| matches!(value, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let epistemic = event
        .get("epistemic")
        .filter(|value| matches!(value, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    if outcome.get_str("type") == Some("backend_exception") {
        actions.push(suggestion(
            "rerun-sealed-close",
            "a sealed kernel verdict is absent; a future sealed close is a suggestion, not evidence established by this observation",
            "event.outcome.type=backend_exception",
            "",
            "",
        ));
    }
    if epistemic.get_bool("logical_invalidity") == Some(false) {
        actions.push(suggestion(
            "do-not-refute",
            "do not treat this observation as a refutation or exclude its domain; logical_invalidity is false",
            "event.epistemic.logical_invalidity=false",
            "",
            "",
        ));
    }
    for link in links {
        if link.get_str("kind") == Some("resolved_by")
            && link.get_str("status") == Some("hypothesis")
        {
            actions.push(suggestion(
                "treat-resolution-as-hypothesis",
                "the resolved_by link is a hypothesis; the resolution is not independently established",
                &format!("link:{}", py_str(link.get("id"))),
                "",
                "",
            ));
        }
    }
    let replay = event
        .get("replay")
        .filter(|value| matches!(value, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    if replay.get_str("status") == Some("command-recorded-not-run") {
        actions.push(suggestion(
            "replay-is-recorded-not-run",
            "the replay command is recorded but was not run for this item; re-running it is a suggestion and produces no evidence by itself",
            "event.replay.status=command-recorded-not-run",
            "",
            "",
        ));
    }
    actions
}

fn op_failure_show(repo: &Path, event_id: &str) -> Result<Outcome, ApiError> {
    let store = load_failure_store(repo)?;
    let events = store_read(&store, "event")?;
    let resolved = resolve_event(&events, event_id)?;
    let event = events.get(&resolved).cloned().unwrap_or(Json::Null);
    let diagnoses_all = store_read(&store, "diagnosis")?;
    let diagnoses: Vec<Json> = diagnoses_all
        .values()
        .filter(|diagnosis| diagnosis.get_str("of") == Some(resolved.as_str()))
        .cloned()
        .collect();
    let mut links: Vec<Json> = store_read(&store, "link")?
        .values()
        .filter(|link| {
            link.get_str("from") == Some(resolved.as_str())
                || link.get_str("to") == Some(resolved.as_str())
        })
        .cloned()
        .collect();
    links.sort_by(|a, b| {
        (
            py_str(a.get("from")),
            py_str(a.get("kind")),
            py_str(a.get("to")),
        )
            .cmp(&(
                py_str(b.get("from")),
                py_str(b.get("kind")),
                py_str(b.get("to")),
            ))
    });
    let negative: Vec<Json> = store_read(&store, "negative")?
        .values()
        .filter(|entry| {
            entry
                .get("events")
                .and_then(Json::as_array)
                .map(|items| items.iter().any(|v| v.as_str() == Some(resolved.as_str())))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let next_actions = failure_next_actions(&event, &links);
    let result = Json::object([
        ("view", Json::Str("show".into())),
        ("id", Json::Str(resolved)),
        ("event", event),
        ("diagnoses", Json::Arr(diagnoses.clone())),
        ("links", Json::Arr(links.clone())),
        ("negative_knowledge", Json::Arr(negative.clone())),
        ("next_actions", Json::Arr(next_actions)),
        (
            "counts",
            Json::object([
                ("diagnoses", Json::Int(diagnoses.len() as i64)),
                ("links", Json::Int(links.len() as i64)),
                ("negative_knowledge", Json::Int(negative.len() as i64)),
            ]),
        ),
    ]);
    success(result, "failure-result")
}

fn op_failure_graph(repo: &Path) -> Result<Outcome, ApiError> {
    let store = load_failure_store(repo)?;
    let links = store_read(&store, "link")?;
    let mut link_ids: Vec<&String> = links.keys().collect();
    link_ids.sort_by(|a, b| {
        let la = &links[*a];
        let lb = &links[*b];
        (
            py_str(la.get("from")),
            py_str(la.get("kind")),
            py_str(la.get("to")),
            (*a).clone(),
        )
            .cmp(&(
                py_str(lb.get("from")),
                py_str(lb.get("kind")),
                py_str(lb.get("to")),
                (*b).clone(),
            ))
    });
    let mut edges = Vec::new();
    for link_id in &link_ids {
        let link = &links[*link_id];
        let kind = py_str(link.get("kind"));
        edges.push(Json::object([
            ("id", Json::Str((*link_id).clone())),
            ("from", link.get("from").cloned().unwrap_or(Json::Null)),
            ("to", link.get("to").cloned().unwrap_or(Json::Null)),
            ("kind", link.get("kind").cloned().unwrap_or(Json::Null)),
            ("status", link.get("status").cloned().unwrap_or(Json::Null)),
            (
                "meaning",
                Json::Str(failure_store::edge_meaning(&kind).unwrap_or("").into()),
            ),
            (
                "evidence",
                link.get("evidence")
                    .cloned()
                    .filter(|v| !v.is_null())
                    .unwrap_or_else(|| Json::array([])),
            ),
        ]));
    }
    let established = edges
        .iter()
        .filter(|edge| edge.get_str("status") == Some("established"))
        .count() as i64;
    let result = Json::object([
        ("view", Json::Str("graph".into())),
        ("edges", Json::Arr(edges.clone())),
        (
            "counts",
            Json::object([
                ("links", Json::Int(edges.len() as i64)),
                ("links_established", Json::Int(established)),
                (
                    "links_hypothesis",
                    Json::Int(edges.len() as i64 - established),
                ),
            ]),
        ),
    ]);
    success(result, "failure-result")
}

fn negative_row(store: &FailureStore, entry_id: &str, entry: &Json) -> Result<Json, ApiError> {
    let (may_exclude, excluding) =
        store
            .may_exclude(&py_str(entry.get("domain")))
            .map_err(|error| {
                ApiError::new("internal", "the failure store does not validate")
                    .with_detail(Json::Str(error.0))
            })?;
    Ok(Json::object([
        ("id", Json::Str(entry_id.into())),
        ("kind", entry.get("kind").cloned().unwrap_or(Json::Null)),
        (
            "authority",
            entry.get("authority").cloned().unwrap_or(Json::Null),
        ),
        ("domain", entry.get("domain").cloned().unwrap_or(Json::Null)),
        (
            "statement",
            entry.get("statement").cloned().unwrap_or(Json::Null),
        ),
        (
            "attempts",
            entry.get("attempts").cloned().unwrap_or(Json::Null),
        ),
        (
            "scheduling_weight",
            entry
                .get("scheduling_weight")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        ("events", entry.get("events").cloned().unwrap_or(Json::Null)),
        ("may_exclude", Json::Bool(may_exclude)),
        (
            "excluding_entry",
            excluding.map(Json::Str).unwrap_or(Json::Null),
        ),
    ]))
}

fn op_failure_negative(repo: &Path) -> Result<Outcome, ApiError> {
    let store = load_failure_store(repo)?;
    let entries = store_read(&store, "negative")?;
    let mut rows = Vec::new();
    for (entry_id, entry) in &entries {
        rows.push(negative_row(&store, entry_id, entry)?);
    }
    let certified = rows
        .iter()
        .filter(|row| row.get_str("authority") == Some("certified_impossibility"))
        .count() as i64;
    let result = Json::object([
        ("view", Json::Str("negative".into())),
        ("negative_knowledge", Json::Arr(rows.clone())),
        (
            "counts",
            Json::object([
                ("negative_knowledge", Json::Int(rows.len() as i64)),
                ("certified_impossibilities", Json::Int(certified)),
                (
                    "empirical_strategy_failures",
                    Json::Int(rows.len() as i64 - certified),
                ),
            ]),
        ),
    ]);
    success(result, "failure-result")
}

fn op_withholding_status(repo: &Path) -> Result<Outcome, ApiError> {
    let relative = "research/protocols/withholding.json";
    let path = repo.join(relative);
    if !path.is_file() {
        return Err(ApiError::new("not-found", "withholding protocol is absent")
            .with_detail(Json::object([("path", Json::Str(relative.into()))])));
    }
    let bytes = fs::read(&path).map_err(|error| {
        ApiError::new("internal", "the withholding protocol is not readable JSON").with_detail(
            Json::object([
                ("path", Json::Str(relative.into())),
                ("reason", Json::Str(error.to_string())),
            ]),
        )
    })?;
    let protocol = json::parse_exact(&bytes).map_err(|error| {
        ApiError::new("internal", "the withholding protocol is not readable JSON").with_detail(
            Json::object([
                ("path", Json::Str(relative.into())),
                ("reason", Json::Str(error)),
            ]),
        )
    })?;
    if !matches!(protocol, Json::Obj(_)) {
        return err("internal", "the withholding protocol is not a JSON object");
    }
    let record_count = protocol
        .get("records")
        .filter(|value| matches!(value, Json::Obj(_)))
        .and_then(Json::as_obj)
        .map(|map| map.len() as i64)
        .unwrap_or(0);
    let version = match protocol.get("version") {
        Some(Json::Int(value)) => *value,
        Some(Json::UInt(value)) => i64::try_from(*value).unwrap_or(0),
        _ => 0,
    };
    let context = crate::tools::evidence_util::EvidenceContext::new(repo.to_path_buf());
    let (rc, lines) = crate::tools::evidence_withholding::check_withholding_lines(
        &context,
        &path.to_string_lossy(),
    );
    let accepted = lines.iter().find_map(|line| {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let label = parts.next()?;
        if label != "accepted" {
            return None;
        }
        let value = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        value.parse::<i64>().ok()
    });
    let validator = Json::object([
        (
            "command",
            Json::Str(format!(
                "python3 tools/evidence_dimensions.py --check-withholding {relative}"
            )),
        ),
        ("exit", Json::Int(rc as i64)),
        ("ok", Json::Bool(rc == 0)),
        (
            "output",
            Json::Arr(lines.iter().cloned().map(Json::Str).collect()),
        ),
    ]);
    let detail_base = |interpretation: &str| {
        Json::object([
            ("protocol_path", Json::Str(relative.into())),
            ("sha256", Json::Str(sha256::hex(&bytes))),
            ("protocol", Json::Str(py_or_empty(protocol.get("protocol")))),
            ("version", Json::Int(version)),
            (
                "declared_status",
                Json::Str(py_or_empty(protocol.get("status"))),
            ),
            ("record_count", Json::Int(record_count)),
            ("accepted", accepted.map(Json::Int).unwrap_or(Json::Null)),
            ("validator", validator.clone()),
            ("interpretation", Json::Str(interpretation.to_string())),
        ])
    };
    if rc != 0 {
        let detail = detail_base("the validator refused the withholding protocol");
        let error = Json::object([
            ("code", Json::Str("refused".into())),
            (
                "message",
                Json::Str("the withholding validator refused the protocol".into()),
            ),
            (
                "detail",
                validator.get("output").cloned().unwrap_or(Json::Null),
            ),
            ("retryable", Json::Bool(false)),
        ]);
        return Ok(Outcome {
            result: Some(detail),
            status: "refused".into(),
            ok: false,
            schema_key: Some("withholding-status-result"),
            exit_code: EXIT_REFUSED,
            error: Some(error),
        });
    }
    let interpretation = if record_count == 0 {
        "the protocol is defined but has no runs; independent construction is unknown, not established"
    } else if accepted == Some(record_count) {
        "every withholding record was accepted by the validator"
    } else {
        "one or more withholding records were not accepted"
    };
    let detail = detail_base(interpretation);
    Ok(Outcome {
        result: Some(detail),
        status: "ok".into(),
        ok: true,
        schema_key: Some("withholding-status-result"),
        exit_code: EXIT_OK,
        error: None,
    })
}

fn op_coverage_summary(repo: &Path) -> Result<Outcome, ApiError> {
    let relative = "research/axis-a/coverage-summary.json";
    let path = repo.join(relative);
    if !path.is_file() {
        return Err(ApiError::new("not-found", "coverage summary is absent")
            .with_detail(Json::object([("path", Json::Str(relative.into()))])));
    }
    let bytes = fs::read(&path).map_err(|error| {
        ApiError::new("internal", "the coverage summary is not readable JSON").with_detail(
            Json::object([
                ("path", Json::Str(relative.into())),
                ("reason", Json::Str(error.to_string())),
            ]),
        )
    })?;
    let summary = json::parse_exact(&bytes).map_err(|error| {
        ApiError::new("internal", "the coverage summary is not readable JSON").with_detail(
            Json::object([
                ("path", Json::Str(relative.into())),
                ("reason", Json::Str(error)),
            ]),
        )
    })?;
    if !matches!(summary, Json::Obj(_)) {
        return err("internal", "the coverage summary is not a JSON object");
    }
    let required = [
        "total",
        "arm",
        "x86",
        "official_accepted",
        "official_failure",
        "superseded",
        "unsupported",
        "by_arch",
    ];
    let missing: Vec<String> = required
        .iter()
        .filter(|key| summary.get(key).is_none())
        .map(|key| (*key).to_string())
        .collect();
    if !missing.is_empty() {
        return Err(ApiError::new(
            "internal",
            "the coverage summary is missing required fields",
        )
        .with_detail(Json::object([(
            "missing",
            Json::array(missing.into_iter().map(Json::Str)),
        )])));
    }
    let Some(by_arch) = summary.get("by_arch").and_then(Json::as_obj) else {
        return err("internal", "coverage summary by_arch is not an object");
    };
    let arch_total = |field: &str| -> i64 {
        by_arch
            .values()
            .filter(|value| matches!(value, Json::Obj(_)))
            .map(|value| py_int(value.get(field)))
            .sum()
    };
    let total = py_int(summary.get("total"));
    let consistency = Json::object([
        (
            "total_is_sum_of_arch",
            Json::Bool(total == py_int(summary.get("arm")) + py_int(summary.get("x86"))),
        ),
        (
            "accepted_is_sum_of_arch",
            Json::Bool(py_int(summary.get("official_accepted")) == arch_total("accepted")),
        ),
        (
            "failures_are_sum_of_arch",
            Json::Bool(py_int(summary.get("official_failure")) == arch_total("official_failure")),
        ),
        (
            "superseded_is_sum_of_arch",
            Json::Bool(py_int(summary.get("superseded")) == arch_total("superseded")),
        ),
        (
            "unsupported_is_sum_of_arch",
            Json::Bool(py_int(summary.get("unsupported")) == arch_total("unsupported")),
        ),
        (
            "statuses_partition_total",
            Json::Bool(
                py_int(summary.get("official_accepted"))
                    + py_int(summary.get("official_failure"))
                    + py_int(summary.get("superseded"))
                    + py_int(summary.get("unsupported"))
                    == total,
            ),
        ),
    ]);
    let consistent = consistency
        .as_obj()
        .map(|map| map.values().all(|v| v.as_bool() == Some(true)))
        .unwrap_or(false);
    let result = Json::object([
        ("path", Json::Str(relative.into())),
        ("sha256", Json::Str(sha256::hex(&bytes))),
        ("summary", summary),
        ("consistency", consistency),
        (
            "status",
            Json::Str(
                if consistent {
                    "consistent"
                } else {
                    "inconsistent"
                }
                .into(),
            ),
        ),
    ]);
    success(result, "coverage-summary-result")
}

fn file_identity(repo: &Path, path: &Path, what: &str) -> Result<Json, ApiError> {
    let bytes = fs::read(path).map_err(|error| {
        ApiError::new("invalid-input", format!("{what} file is not readable")).with_detail(
            Json::object([
                ("path", Json::Str(relative_to(repo, path))),
                ("reason", Json::Str(error.to_string())),
            ]),
        )
    })?;
    let size = fs::metadata(path)
        .map_err(|error| {
            ApiError::new("invalid-input", format!("{what} file is not readable")).with_detail(
                Json::object([
                    ("path", Json::Str(relative_to(repo, path))),
                    ("reason", Json::Str(error.to_string())),
                ]),
            )
        })?
        .len() as i64;
    Ok(Json::object([
        ("path", Json::Str(relative_to(repo, path))),
        ("sha256", Json::Str(sha256::hex(&bytes))),
        ("size", Json::Int(size)),
    ]))
}

fn parse_hex64(raw: Option<&Json>, what: &str) -> Result<String, ApiError> {
    let Some(Json::Str(text)) = raw else {
        return Err(ApiError::new(
            "invalid-input",
            format!("{what} must be a 64-character hexadecimal SHA-256 digest"),
        )
        .with_detail(Json::object([(
            "value",
            raw.cloned().unwrap_or(Json::Null),
        )])));
    };
    let trimmed = text.trim();
    if !is_hex64_text(trimmed) {
        return Err(ApiError::new(
            "invalid-input",
            format!("{what} must be a 64-character hexadecimal SHA-256 digest"),
        )
        .with_detail(Json::object([("value", Json::Str(text.clone()))])));
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn validate_theorem(raw: Option<&Json>) -> Result<String, ApiError> {
    let Some(Json::Str(text)) = raw else {
        return err(
            "invalid-input",
            "--theorem must be a non-empty theorem name",
        );
    };
    if text.trim().is_empty() {
        return err(
            "invalid-input",
            "--theorem must be a non-empty theorem name",
        );
    }
    let value = text.trim().to_string();
    let mut chars = value.chars();
    let first_ok = chars
        .next()
        .map(|c| c.is_ascii_alphanumeric() || c == '_')
        .unwrap_or(false);
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if !first_ok || !rest_ok {
        return Err(
            ApiError::new("invalid-input", "--theorem contains unsupported characters")
                .with_detail(Json::object([("value", Json::Str(text.clone()))])),
        );
    }
    Ok(value)
}

fn validate_exit_code(raw: Option<&Json>) -> Result<i32, ApiError> {
    let Some(Json::Str(text)) = raw else {
        return err("invalid-input", "--exit-code must be an integer");
    };
    let trimmed = text.trim();
    let digits = trimmed.strip_prefix('-').unwrap_or(trimmed);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return err("invalid-input", "--exit-code must be an integer");
    }
    let Ok(value) = trimmed.parse::<i64>() else {
        return err(
            "invalid-input",
            "--exit-code is outside the 32-bit signed range",
        );
    };
    if value < i32::MIN as i64 || value > i32::MAX as i64 {
        return err(
            "invalid-input",
            "--exit-code is outside the 32-bit signed range",
        );
    }
    Ok(value as i32)
}

fn op_proof_check(repo: &Path, cert: &str) -> Result<Outcome, ApiError> {
    let cert_path = require_repo_file_str(cert, repo, "--cert")?;
    let (binary, override_value) = resolve_binary(repo, "refcheck")?;
    let argv = vec![
        binary.to_string_lossy().into_owned(),
        cert_path.to_string_lossy().into_owned(),
    ];
    let proc = run_binary(&argv, repo, REFCHECK_TIMEOUT)?;
    let (stdout, out_truncated) = bound_text(&proc.stdout);
    let (stderr, err_truncated) = bound_text(&proc.stderr);
    let truncated = out_truncated || err_truncated;
    if proc.returncode != 0 && proc.returncode != 1 {
        let detail = Json::object([
            ("returncode", Json::Int(proc.returncode as i64)),
            ("stdout", Json::Str(stdout)),
            ("stderr", Json::Str(stderr)),
            ("truncated", Json::Bool(truncated)),
        ]);
        if proc.returncode == 2 {
            return Err(
                ApiError::new("invalid-input", "refcheck rejected the invocation")
                    .with_detail(detail),
            );
        }
        return Err(ApiError::new("refused", "refcheck did not complete").with_detail(detail));
    }
    let parsed = parse_refcheck_output(&proc.stdout);
    let verdict_missing = parsed.get("verdict").map(Json::is_null).unwrap_or(true);
    let stages_empty = parsed
        .get("stages")
        .and_then(Json::as_array)
        .map(|items| items.is_empty())
        .unwrap_or(true);
    if verdict_missing || stages_empty {
        return Err(ApiError::new(
            "refused",
            "refcheck output could not be parsed into the structured stage table",
        )
        .with_detail(Json::object([
            ("returncode", Json::Int(proc.returncode as i64)),
            ("stdout", Json::Str(stdout)),
            ("stderr", Json::Str(stderr)),
            ("truncated", Json::Bool(truncated)),
        ])));
    }
    let verdict = parsed.get_str("verdict").unwrap_or("").to_string();
    let accepted = proc.returncode == 0 && verdict == "ACCEPTED";
    let result = Json::object([
        ("certificate", file_identity(repo, &cert_path, "--cert")?),
        (
            "tool",
            tool_record(repo, "refcheck", &binary, override_value.as_deref()),
        ),
        ("verdict", Json::Str(verdict)),
        ("accepted", Json::Bool(accepted)),
        ("returncode", Json::Int(proc.returncode as i64)),
        (
            "stages",
            parsed.get("stages").cloned().unwrap_or(Json::array([])),
        ),
        (
            "blobs",
            parsed.get("blobs").cloned().unwrap_or(Json::array([])),
        ),
        (
            "annotated_deletions",
            parsed
                .get("annotated_deletions")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        ("stdout", Json::Str(stdout)),
        ("stderr", Json::Str(stderr)),
        ("truncated", Json::Bool(truncated)),
    ]);
    Ok(Outcome {
        result: Some(result),
        status: if accepted { "ok" } else { "not-established" }.into(),
        ok: true,
        schema_key: Some("proof-check-result"),
        exit_code: if accepted {
            EXIT_OK
        } else {
            EXIT_NOT_ESTABLISHED
        },
        error: None,
    })
}

fn op_proof_adjudicate(
    repo: &Path,
    values: &BTreeMap<String, String>,
) -> Result<Outcome, ApiError> {
    if let Some(transcript) = values.get("transcript") {
        if transcript.trim() == "-" {
            return err(
                "invalid-input",
                "--transcript must name a repository-relative file; stdin is not supported",
            );
        }
    }
    let answer_path = require_repo_file(
        values.get("answer").map(|v| Json::Str(v.clone())).as_ref(),
        repo,
        "--answer",
    )?;
    let transcript_path = require_repo_file(
        values
            .get("transcript")
            .map(|v| Json::Str(v.clone()))
            .as_ref(),
        repo,
        "--transcript",
    )?;
    let theorem = validate_theorem(values.get("theorem").map(|v| Json::Str(v.clone())).as_ref())?;
    let conclusion = parse_hex64(
        values
            .get("conclusion-sha256")
            .map(|v| Json::Str(v.clone()))
            .as_ref(),
        "--conclusion-sha256",
    )?;
    let object_sha = parse_hex64(
        values
            .get("object-sha256")
            .map(|v| Json::Str(v.clone()))
            .as_ref(),
        "--object-sha256",
    )?;
    let answer_digest = match values.get("answer-digest") {
        Some(raw) => Some(parse_hex64(
            Some(&Json::Str(raw.clone())),
            "--answer-digest",
        )?),
        None => None,
    };
    let source = match values.get("source") {
        Some(raw) => Some(validate_task_str(raw)?),
        None => None,
    };
    let exit_code = validate_exit_code(
        values
            .get("exit-code")
            .map(|v| Json::Str(v.clone()))
            .as_ref(),
    )?;
    let (binary, override_value) = resolve_binary(repo, "adjudicate")?;
    let mut argv = vec![
        binary.to_string_lossy().into_owned(),
        "--theorem".into(),
        theorem.clone(),
        "--conclusion-sha256".into(),
        conclusion.clone(),
        "--object-sha256".into(),
        object_sha.clone(),
        "--answer".into(),
        answer_path.to_string_lossy().into_owned(),
        "--transcript".into(),
        transcript_path.to_string_lossy().into_owned(),
        "--exit-code".into(),
        exit_code.to_string(),
    ];
    if let Some(digest) = &answer_digest {
        argv.push("--answer-digest".into());
        argv.push(digest.clone());
    }
    if let Some(source) = &source {
        argv.push("--source".into());
        argv.push(source.clone());
    }
    let proc = run_binary(&argv, repo, ADJUDICATE_TIMEOUT)?;
    let (stdout, out_truncated) = bound_text(&proc.stdout);
    let (stderr, err_truncated) = bound_text(&proc.stderr);
    let truncated = out_truncated || err_truncated;
    if proc.returncode != 0 && proc.returncode != 1 {
        let detail = Json::object([
            ("returncode", Json::Int(proc.returncode as i64)),
            ("stdout", Json::Str(stdout)),
            ("stderr", Json::Str(stderr)),
            ("truncated", Json::Bool(truncated)),
        ]);
        if proc.returncode == 2 {
            return Err(
                ApiError::new("invalid-input", "adjudicate rejected the invocation")
                    .with_detail(detail),
            );
        }
        return Err(ApiError::new("refused", "adjudicate did not complete").with_detail(detail));
    }
    let mut verdict_obj: Option<Json> = None;
    let mut rejection: Option<String> = None;
    if proc.returncode == 0 {
        verdict_obj = parse_checked_verdict(&proc.stdout);
        if verdict_obj.is_none() {
            return Err(ApiError::new(
                "refused",
                "adjudicate output could not be parsed into a structured verdict",
            )
            .with_detail(Json::object([
                ("returncode", Json::Int(proc.returncode as i64)),
                ("stdout", Json::Str(stdout)),
                ("stderr", Json::Str(stderr)),
                ("truncated", Json::Bool(truncated)),
            ])));
        }
    } else {
        let lines: Vec<String> = proc
            .stderr
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        let rejection_lines: Vec<String> = lines
            .iter()
            .filter(|line| line.starts_with("Rejection:"))
            .map(|line| line["Rejection:".len()..].trim().to_string())
            .collect();
        rejection = Some(if let Some(first) = rejection_lines.first() {
            first.clone()
        } else if let Some(first) = lines.first() {
            first.clone()
        } else {
            "rejected".to_string()
        });
    }
    let admitted = proc.returncode == 0 && verdict_obj.is_some();
    let result = Json::object([
        (
            "inputs",
            Json::object([
                ("answer", file_identity(repo, &answer_path, "--answer")?),
                (
                    "transcript",
                    file_identity(repo, &transcript_path, "--transcript")?,
                ),
                ("theorem", Json::Str(theorem)),
                ("conclusion_sha256", Json::Str(conclusion)),
                ("object_sha256", Json::Str(object_sha)),
                ("exit_code", Json::Int(exit_code as i64)),
                (
                    "answer_digest",
                    answer_digest.map(Json::Str).unwrap_or(Json::Null),
                ),
                ("source", source.map(Json::Str).unwrap_or(Json::Null)),
            ]),
        ),
        (
            "tool",
            tool_record(repo, "adjudicate", &binary, override_value.as_deref()),
        ),
        ("returncode", Json::Int(proc.returncode as i64)),
        ("admitted", Json::Bool(admitted)),
        ("verdict", verdict_obj.unwrap_or(Json::Null)),
        ("rejection", rejection.map(Json::Str).unwrap_or(Json::Null)),
        ("stdout", Json::Str(stdout)),
        ("stderr", Json::Str(stderr)),
        ("truncated", Json::Bool(truncated)),
    ]);
    Ok(Outcome {
        result: Some(result),
        status: if admitted { "ok" } else { "not-established" }.into(),
        ok: true,
        schema_key: Some("proof-adjudicate-result"),
        exit_code: if admitted {
            EXIT_OK
        } else {
            EXIT_NOT_ESTABLISHED
        },
        error: None,
    })
}

fn op_certificate_synthesize(repo: &Path) -> Result<Outcome, ApiError> {
    let (binary, override_value) = resolve_binary(repo, "cegis")?;
    let argv = vec![binary.to_string_lossy().into_owned()];
    let proc = run_binary(&argv, repo, CEGIS_TIMEOUT)?;
    let (stdout, out_truncated) = bound_text(&proc.stdout);
    let (stderr, err_truncated) = bound_text(&proc.stderr);
    let truncated = out_truncated || err_truncated;
    if proc.returncode != 0 {
        let detail = Json::object([
            ("returncode", Json::Int(proc.returncode as i64)),
            ("stdout", Json::Str(stdout)),
            ("stderr", Json::Str(stderr)),
            ("truncated", Json::Bool(truncated)),
        ]);
        if proc.stderr.to_ascii_lowercase().contains("cadical") {
            return Err(ApiError::new(
                "not-found",
                "the CEGIS pilot backend (cadical) is unavailable",
            )
            .with_detail(detail));
        }
        return Err(ApiError::new(
            "refused",
            "the certificate synthesis pilot did not complete",
        )
        .with_detail(detail));
    }
    let Some(parsed) = parse_cegis_output(&proc.stdout) else {
        return Err(ApiError::new(
            "refused",
            "the certificate synthesis pilot output could not be parsed",
        )
        .with_detail(Json::object([
            ("returncode", Json::Int(proc.returncode as i64)),
            ("stdout", Json::Str(stdout)),
            ("stderr", Json::Str(stderr)),
            ("truncated", Json::Bool(truncated)),
        ])));
    };
    let result = Json::object([
        ("capability", Json::Str("exact-certificate-synthesis".into())),
        (
            "scope",
            Json::Str(
                "existing N2 CEGIS pilot: exact certificate synthesis over fixed submitted helper-lemma goals only; not arbitrary theorem proving and not a new authority"
                    .into(),
            ),
        ),
        (
            "tool",
            tool_record(repo, "cegis", &binary, override_value.as_deref()),
        ),
        ("goals", parsed.get("goals").cloned().unwrap_or(Json::array([]))),
        ("reuse", parsed.get("reuse").cloned().unwrap_or(Json::array([]))),
        (
            "solver_calls",
            parsed.get("solver_calls").cloned().unwrap_or(Json::Int(0)),
        ),
        (
            "budget",
            parsed.get("budget").cloned().unwrap_or(Json::Int(0)),
        ),
        (
            "exhausted",
            parsed.get("exhausted").cloned().unwrap_or(Json::Bool(false)),
        ),
        (
            "reused",
            parsed.get("reused").cloned().unwrap_or(Json::Int(0)),
        ),
        (
            "cadical",
            parsed.get("cadical").cloned().unwrap_or(Json::Null),
        ),
        ("returncode", Json::Int(proc.returncode as i64)),
        ("stdout", Json::Str(stdout)),
        ("stderr", Json::Str(stderr)),
        ("truncated", Json::Bool(truncated)),
    ]);
    success(result, "certificate-synthesis-result")
}

fn negative_rows_matching(
    store: &FailureStore,
    task: Option<&str>,
    event_ids: &BTreeSet<String>,
) -> Result<Vec<Json>, ApiError> {
    let entries = store_read(store, "negative")?;
    let mut rows = Vec::new();
    for (entry_id, entry) in &entries {
        let text = format!(
            "{} {}",
            py_or_empty(entry.get("domain")),
            py_or_empty(entry.get("statement"))
        );
        let text_match = task.map(|task| text.contains(task)).unwrap_or(false);
        let event_match = entry
            .get("events")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .any(|id| event_ids.contains(id))
            })
            .unwrap_or(false);
        if !(text_match || event_match) {
            continue;
        }
        rows.push(negative_row(store, entry_id, entry)?);
    }
    Ok(rows)
}

fn claim_obstructions(
    repo: &Path,
    claim_path: &Path,
) -> Result<(Json, Vec<Json>, Vec<Json>), ApiError> {
    let text = fs::read(claim_path)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    let Some(text) = text else {
        return Err(
            ApiError::new("invalid-input", "claim file is not readable JSON").with_detail(
                Json::object([
                    ("path", Json::Str(relative_to(repo, claim_path))),
                    (
                        "reason",
                        Json::Str("claim file is unreadable or not UTF-8".into()),
                    ),
                ]),
            ),
        );
    };
    let raw = match json::parse_exact(text.as_bytes()) {
        Ok(value) => value,
        Err(error) => {
            return Err(
                ApiError::new("invalid-input", "claim file is not readable JSON").with_detail(
                    Json::object([
                        ("path", Json::Str(relative_to(repo, claim_path))),
                        ("reason", Json::Str(error)),
                    ]),
                ),
            )
        }
    };
    if !matches!(raw, Json::Obj(_)) {
        return Err(
            ApiError::new("invalid-input", "claim file must contain a JSON object").with_detail(
                Json::object([("path", Json::Str(relative_to(repo, claim_path)))]),
            ),
        );
    }
    let (_, assessment) = assess_claim_file(repo, claim_path)?;
    let Some(residual) = assessment
        .get("residual")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
    else {
        return err(
            "internal",
            "the claim assessment result is missing its residual",
        );
    };
    let mut obstructions = Vec::new();
    let mut suggestions = Vec::new();
    for (index, item) in residual.iter().enumerate() {
        let built = suggestion_from_residual(index, item);
        if let Some(built) = &built {
            suggestions.push(built.clone());
        }
        let class = if matches!(item, Json::Obj(_)) {
            let value = py_or_empty(item.get("class"));
            if value.is_empty() {
                "Unknown".to_string()
            } else {
                value
            }
        } else {
            "Unknown".to_string()
        };
        let detail = if matches!(item, Json::Obj(_)) {
            py_or_empty(item.get("detail"))
        } else {
            py_str(Some(item))
        };
        obstructions.push(Json::object([
            ("class", Json::Str(class)),
            ("detail", Json::Str(detail)),
            (
                "source",
                Json::Str(format!(
                    "claim:{}#residual[{index}]",
                    relative_to(repo, claim_path)
                )),
            ),
            ("suggestion", built.unwrap_or(Json::Null)),
        ]));
    }
    let id = {
        let raw_id = py_or_empty(raw.get("id"));
        if raw_id.is_empty() {
            py_or_empty(assessment.get("id"))
        } else {
            raw_id
        }
    };
    let transition = {
        let raw_transition = py_or_empty(raw.get("transition"));
        if raw_transition.is_empty() {
            py_or_empty(assessment.get("transition"))
        } else {
            raw_transition
        }
    };
    let subject = Json::object([
        ("id", Json::Str(id)),
        ("path", Json::Str(relative_to(repo, claim_path))),
        (
            "sha256",
            Json::Str(sha256::hex(&fs::read(claim_path).unwrap_or_default())),
        ),
        (
            "status",
            Json::Str(assessment.get_str("status").unwrap_or("").into()),
        ),
        ("transition", Json::Str(transition)),
        (
            "target",
            raw.get("target")
                .filter(|value| matches!(value, Json::Obj(_)))
                .cloned()
                .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new())),
        ),
    ]);
    Ok((subject, obstructions, suggestions))
}

fn obligation_summary(repo: &Path) -> Result<(Json, String, Json), ApiError> {
    let (binary, override_value) = resolve_binary(repo, "obligations")?;
    let argv = vec![binary.to_string_lossy().into_owned(), "--json".into()];
    let proc = run_binary(&argv, repo, OBLIGATIONS_TIMEOUT)?;
    let (stdout, out_truncated) = bound_text(&proc.stdout);
    let (stderr, err_truncated) = bound_text(&proc.stderr);
    let truncated = out_truncated || err_truncated;
    if proc.returncode != 0 {
        return Err(
            ApiError::new("refused", "obligations --json did not complete").with_detail(
                Json::object([
                    ("returncode", Json::Int(proc.returncode as i64)),
                    ("stdout", Json::Str(stdout)),
                    ("stderr", Json::Str(stderr)),
                    ("truncated", Json::Bool(truncated)),
                ]),
            ),
        );
    }
    let summary = match json::parse_exact(proc.stdout.as_bytes()) {
        Ok(value) => value,
        Err(error) => {
            return Err(
                ApiError::new("refused", "obligations --json output was not JSON").with_detail(
                    Json::object([
                        ("error", Json::Str(error)),
                        ("stdout", Json::Str(stdout)),
                        ("stderr", Json::Str(stderr)),
                        ("truncated", Json::Bool(truncated)),
                    ]),
                ),
            )
        }
    };
    let required = ["counts", "actionable", "blocked_by", "satisfied"];
    let missing: Vec<&str> = required
        .iter()
        .filter(|key| summary.get(key).is_none())
        .copied()
        .collect();
    if !matches!(summary, Json::Obj(_)) || !missing.is_empty() {
        return Err(ApiError::new(
            "refused",
            "obligations --json result is missing required fields",
        )
        .with_detail(Json::object([
            (
                "missing",
                Json::array(missing.into_iter().map(|m| Json::Str(m.into()))),
            ),
            ("stdout", Json::Str(stdout)),
            ("stderr", Json::Str(stderr)),
            ("truncated", Json::Bool(truncated)),
        ])));
    }
    let tool = tool_record(repo, "obligations", &binary, override_value.as_deref());
    Ok((summary, proc.stderr, tool))
}

fn op_obstruction_analyze(
    repo: &Path,
    claim: Option<&str>,
    task: Option<&str>,
) -> Result<Outcome, ApiError> {
    if claim.is_none() == task.is_none() {
        return err(
            "invalid-input",
            "obstruction.analyze requires exactly one of --claim or --task",
        );
    }
    let mut notes: Vec<String> = Vec::new();
    if let Some(claim) = claim {
        let claim_path = require_repo_file_str(claim, repo, "--claim")?;
        let (claim_subject, obstructions, suggestions) = claim_obstructions(repo, &claim_path)?;
        let target = claim_subject
            .get("target")
            .cloned()
            .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
        let target_task = {
            let value = py_or_empty(target.get("task"));
            if value.is_empty() {
                None
            } else {
                Some(value)
            }
        };
        let mut negative_rows: Vec<Json> = Vec::new();
        match load_failure_store(repo) {
            Ok(store) => {
                let mut event_ids: BTreeSet<String> = BTreeSet::new();
                if let Some(target_task) = &target_task {
                    if task_pattern_ok(target_task) {
                        let mut superseded: Vec<Json> = Vec::new();
                        if let Some(status) = load_supersession_status(repo, target_task)? {
                            superseded = status
                                .get("superseded")
                                .and_then(Json::as_array)
                                .map(|items| items.to_vec())
                                .unwrap_or_default();
                        }
                        let matched = mentioning_events(&store, target_task, &superseded)?;
                        for row in matched {
                            event_ids.insert(py_str(row.get("id")));
                        }
                    }
                }
                negative_rows = negative_rows_matching(&store, target_task.as_deref(), &event_ids)?;
            }
            Err(error) if error.code == "not-found" => {
                notes.push(
                    "the failure store is unavailable; no negative knowledge was read".into(),
                );
            }
            Err(error) => return Err(error),
        }
        if claim_subject.get_str("status") != Some("ESTABLISHED") {
            notes.push(format!(
                "claim {} has status {}",
                py_str(claim_subject.get("id")),
                py_str(claim_subject.get("status"))
            ));
        }
        let result = Json::object([
            ("mode", Json::Str("claim".into())),
            (
                "subject",
                Json::object([
                    ("claim", claim_subject),
                    ("task", target_task.map(Json::Str).unwrap_or(Json::Null)),
                ]),
            ),
            (
                "status",
                Json::Str(
                    if obstructions.is_empty() {
                        "clear"
                    } else {
                        "obstructed"
                    }
                    .into(),
                ),
            ),
            ("obstructions", Json::Arr(obstructions)),
            ("suggestions", Json::Arr(suggestions.clone())),
            ("negative_knowledge", Json::Arr(negative_rows)),
            ("promotion", promotion_record(&suggestions)),
            (
                "limits",
                Json::array(OBSTRUCTION_LIMITS.iter().map(|s| Json::Str((*s).into()))),
            ),
            ("notes", Json::array(notes.into_iter().map(Json::Str))),
        ]);
        return success(result, "obstruction-analysis-result");
    }
    let task_name = validate_task_str(task.unwrap_or(""))?;
    let (claims, claim_errors) = claims_for_task(repo, &task_name)?;
    let (coverage, coverage_present) = read_coverage_row(repo, &task_name);
    let mut obstructions: Vec<Json> = Vec::new();
    let mut suggestions: Vec<Json> = Vec::new();
    for error in &claim_errors {
        let kind = py_or_empty(error.get("error"));
        let mut detail = if kind.is_empty() {
            "unreadable-claim".to_string()
        } else {
            kind
        };
        let extra = py_or_empty(error.get("detail"));
        if !extra.is_empty() {
            detail.push_str(&format!(": {extra}"));
        }
        obstructions.push(Json::object([
            ("class", Json::Str("ClaimFileError".into())),
            ("detail", Json::Str(detail)),
            (
                "source",
                Json::Str(format!("claim:{}", py_or_empty(error.get("path")))),
            ),
            ("suggestion", Json::Null),
        ]));
    }
    for row in &claims {
        if row.get_str("status") == Some("ESTABLISHED") {
            continue;
        }
        let row_path = py_str(row.get("path"));
        let claim_path = repo.join(&row_path);
        match claim_obstructions(repo, &claim_path) {
            Ok((_, items, suggs)) => {
                if items.is_empty() {
                    obstructions.push(Json::object([
                        ("class", Json::Str("UnresolvedClaim".into())),
                        (
                            "detail",
                            Json::Str(format!(
                                "claim {} has status {}",
                                py_str(row.get("id")),
                                py_str(row.get("status"))
                            )),
                        ),
                        ("source", Json::Str(format!("claim:{row_path}"))),
                        ("suggestion", Json::Null),
                    ]));
                }
                obstructions.extend(items);
                suggestions.extend(suggs);
            }
            Err(error) => {
                obstructions.push(Json::object([
                    ("class", Json::Str("ClaimAssessmentError".into())),
                    ("detail", Json::Str(error.message)),
                    ("source", Json::Str(format!("claim:{row_path}"))),
                    ("suggestion", Json::Null),
                ]));
            }
        }
    }
    let mut negative_rows: Vec<Json> = Vec::new();
    let mut matched_events: Vec<Json> = Vec::new();
    match load_failure_store(repo) {
        Ok(store) => {
            let mut superseded: Vec<Json> = Vec::new();
            if let Some(status) = load_supersession_status(repo, &task_name)? {
                superseded = status
                    .get("superseded")
                    .and_then(Json::as_array)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
            }
            matched_events = mentioning_events(&store, &task_name, &superseded)?;
            let event_ids: BTreeSet<String> = matched_events
                .iter()
                .map(|row| py_str(row.get("id")))
                .collect();
            negative_rows = negative_rows_matching(&store, Some(&task_name), &event_ids)?;
        }
        Err(error) if error.code == "not-found" => {
            notes.push(
                "the failure store is unavailable; no failure events or negative knowledge were read"
                    .into(),
            );
        }
        Err(error) => return Err(error),
    }
    for row in &matched_events {
        if row.get_str("effective_status") == Some("superseded") {
            continue;
        }
        let kind = py_or_empty(row.get("kind"));
        obstructions.push(Json::object([
            (
                "class",
                Json::Str(if kind.is_empty() {
                    "failure_event".to_string()
                } else {
                    kind
                }),
            ),
            (
                "detail",
                Json::Str(format!(
                    "{}: {} (outcome={}, epistemic_category={}, logical_invalidity={})",
                    py_str(row.get("attempt")),
                    py_str(row.get("obligation")),
                    py_str(row.get("outcome_type")),
                    py_str(row.get("epistemic_category")),
                    if row.get_bool("logical_invalidity") == Some(true) {
                        "True"
                    } else {
                        "False"
                    }
                )),
            ),
            (
                "source",
                Json::Str(format!("failure_store.event:{}", py_str(row.get("id")))),
            ),
            ("suggestion", Json::Null),
        ]));
    }
    for entry in &negative_rows {
        let kind = py_or_empty(entry.get("kind"));
        obstructions.push(Json::object([
            (
                "class",
                Json::Str(if kind.is_empty() {
                    "negative_knowledge".to_string()
                } else {
                    kind
                }),
            ),
            ("detail", Json::Str(py_or_empty(entry.get("statement")))),
            (
                "source",
                Json::Str(format!(
                    "failure_store.negative:{}",
                    py_str(entry.get("id"))
                )),
            ),
            ("suggestion", Json::Null),
        ]));
    }
    let mut obligation_context: Option<Json> = None;
    match obligation_summary(repo) {
        Ok((summary, _stderr, tool)) => {
            let actionable_count = summary
                .get("actionable")
                .and_then(Json::as_array)
                .map(|items| items.len() as i64)
                .unwrap_or(0);
            let blocked_by_count = summary
                .get("blocked_by")
                .and_then(Json::as_obj)
                .map(|map| map.len() as i64)
                .unwrap_or(0);
            let satisfied_count = summary
                .get("satisfied")
                .and_then(Json::as_array)
                .map(|items| items.len() as i64)
                .unwrap_or(0);
            obligation_context = Some(Json::object([
                ("available", Json::Bool(true)),
                ("registry", Json::Str("research/obligations.json".into())),
                ("tool", tool),
                ("counts", summary.get("counts").cloned().unwrap_or(Json::Null)),
                ("actionable_count", Json::Int(actionable_count)),
                ("blocked_by_count", Json::Int(blocked_by_count)),
                ("satisfied_count", Json::Int(satisfied_count)),
                (
                    "mapping_note",
                    Json::Str(
                        "the obligations registry is global and has no task-keyed entries; no task-level obligation mapping is inferred"
                            .into(),
                    ),
                ),
            ]));
        }
        Err(error) if error.code == "not-found" => {
            notes.push(
                "the shipped obligations binary is unavailable; obligation_context is null".into(),
            );
        }
        Err(error) => return Err(error),
    }
    if !coverage_present {
        notes.push("research/axis-a/coverage.csv is absent".into());
    } else if coverage.is_none() {
        notes.push("the task has no coverage row".into());
    }
    let unresolved: Vec<String> = claims
        .iter()
        .filter(|row| row.get_str("status") != Some("ESTABLISHED"))
        .map(|row| py_str(row.get("id")))
        .collect();
    let superseded_events: Vec<String> = matched_events
        .iter()
        .filter(|row| row.get_str("effective_status") == Some("superseded"))
        .map(|row| py_str(row.get("id")))
        .collect();
    if !unresolved.is_empty() {
        notes.push(format!(
            "{} claim(s) are not ESTABLISHED: {}",
            unresolved.len(),
            unresolved.join(", ")
        ));
    }
    if !superseded_events.is_empty() {
        notes.push(format!(
            "{} matching failure event(s) are superseded and are not listed as current obstructions",
            superseded_events.len()
        ));
    }
    let status = if claims.is_empty() && obstructions.is_empty() {
        "uncovered"
    } else if !obstructions.is_empty() {
        "obstructed"
    } else {
        "clear"
    };
    let result = Json::object([
        ("mode", Json::Str("task".into())),
        (
            "subject",
            Json::object([
                ("task", Json::Str(task_name)),
                ("claims", Json::Arr(claims)),
                ("coverage", coverage.unwrap_or(Json::Null)),
                (
                    "obligation_context",
                    obligation_context.unwrap_or(Json::Null),
                ),
            ]),
        ),
        ("status", Json::Str(status.into())),
        ("obstructions", Json::Arr(obstructions)),
        ("suggestions", Json::Arr(suggestions.clone())),
        ("negative_knowledge", Json::Arr(negative_rows)),
        ("promotion", promotion_record(&suggestions)),
        (
            "limits",
            Json::array(OBSTRUCTION_LIMITS.iter().map(|s| Json::Str((*s).into()))),
        ),
        ("notes", Json::array(notes.into_iter().map(Json::Str))),
    ]);
    success(result, "obstruction-analysis-result")
}

fn op_verification_diagnostics(repo: &Path) -> Result<Outcome, ApiError> {
    let (binary, override_value) = resolve_binary(repo, "obligations")?;
    let summary_argv = vec![binary.to_string_lossy().into_owned(), "--json".into()];
    let summary_proc = run_binary(&summary_argv, repo, OBLIGATIONS_TIMEOUT)?;
    let (s_out, s_out_truncated) = bound_text(&summary_proc.stdout);
    let (s_err, s_err_truncated) = bound_text(&summary_proc.stderr);
    let s_truncated = s_out_truncated || s_err_truncated;
    if summary_proc.returncode != 0 {
        return Err(
            ApiError::new("refused", "obligations --json did not complete").with_detail(
                Json::object([
                    ("returncode", Json::Int(summary_proc.returncode as i64)),
                    ("stdout", Json::Str(s_out)),
                    ("stderr", Json::Str(s_err)),
                    ("truncated", Json::Bool(s_truncated)),
                ]),
            ),
        );
    }
    let summary = match json::parse_exact(summary_proc.stdout.as_bytes()) {
        Ok(value) => value,
        Err(error) => {
            return Err(
                ApiError::new("refused", "obligations --json output was not JSON").with_detail(
                    Json::object([
                        ("error", Json::Str(error)),
                        ("stdout", Json::Str(s_out)),
                        ("stderr", Json::Str(s_err)),
                        ("truncated", Json::Bool(s_truncated)),
                    ]),
                ),
            )
        }
    };
    let summary_shape = matches!(summary, Json::Obj(_))
        && summary
            .get("counts")
            .map(|v| matches!(v, Json::Obj(_)))
            .unwrap_or(false)
        && summary
            .get("actionable")
            .map(|v| matches!(v, Json::Arr(_)))
            .unwrap_or(false)
        && summary
            .get("blocked_by")
            .map(|v| matches!(v, Json::Obj(_)))
            .unwrap_or(false)
        && summary
            .get("satisfied")
            .map(|v| matches!(v, Json::Arr(_)))
            .unwrap_or(false);
    if !summary_shape {
        return Err(ApiError::new(
            "refused",
            "obligations --json result does not have the expected shape",
        )
        .with_detail(Json::object([
            ("stdout", Json::Str(s_out)),
            ("stderr", Json::Str(s_err)),
            ("truncated", Json::Bool(s_truncated)),
        ])));
    }
    let dashboard_argv = vec![
        binary.to_string_lossy().into_owned(),
        "--dashboard".into(),
        "--json".into(),
    ];
    let dashboard_proc = run_binary(&dashboard_argv, repo, OBLIGATIONS_TIMEOUT)?;
    let (d_out, d_out_truncated) = bound_text(&dashboard_proc.stdout);
    let (d_err, d_err_truncated) = bound_text(&dashboard_proc.stderr);
    let d_truncated = d_out_truncated || d_err_truncated;
    if dashboard_proc.returncode != 0 {
        return Err(
            ApiError::new("refused", "obligations --dashboard --json did not complete")
                .with_detail(Json::object([
                    ("returncode", Json::Int(dashboard_proc.returncode as i64)),
                    ("stdout", Json::Str(d_out)),
                    ("stderr", Json::Str(d_err)),
                    ("truncated", Json::Bool(d_truncated)),
                ])),
        );
    }
    let dashboard = match json::parse_exact(dashboard_proc.stdout.as_bytes()) {
        Ok(value) => value,
        Err(error) => {
            return Err(ApiError::new(
                "refused",
                "obligations --dashboard --json output was not JSON",
            )
            .with_detail(Json::object([
                ("error", Json::Str(error)),
                ("stdout", Json::Str(d_out)),
                ("stderr", Json::Str(d_err)),
                ("truncated", Json::Bool(d_truncated)),
            ])))
        }
    };
    let dashboard_shape = matches!(dashboard, Json::Obj(_))
        && dashboard
            .get("counts")
            .map(|v| matches!(v, Json::Obj(_)))
            .unwrap_or(false)
        && dashboard
            .get("actionable")
            .map(|v| matches!(v, Json::Arr(_)))
            .unwrap_or(false)
        && dashboard
            .get("critical")
            .map(|v| matches!(v, Json::Arr(_)))
            .unwrap_or(false)
        && dashboard
            .get("blockers")
            .map(|v| matches!(v, Json::Obj(_)))
            .unwrap_or(false);
    if !dashboard_shape {
        return Err(ApiError::new(
            "refused",
            "obligations --dashboard --json result does not have the expected shape",
        )
        .with_detail(Json::object([
            ("stdout", Json::Str(d_out)),
            ("stderr", Json::Str(d_err)),
            ("truncated", Json::Bool(d_truncated)),
        ])));
    }
    let coverage_outcome = op_coverage_summary(repo)?;
    let coverage_result = coverage_outcome.result.unwrap_or(Json::Null);
    let coverage_consistent = coverage_result.get_str("status") == Some("consistent")
        && coverage_result
            .get("consistency")
            .and_then(Json::as_obj)
            .map(|map| map.values().all(|v| matches!(v, Json::Bool(true))))
            .unwrap_or(true);
    let actionable_matches = summary.get("actionable") == dashboard.get("actionable");
    let counts_match = summary.get("counts") == dashboard.get("counts");
    let checks = Json::object([
        ("obligations_summary_shape", Json::Bool(summary_shape)),
        ("dashboard_shape", Json::Bool(dashboard_shape)),
        (
            "actionable_matches_dashboard",
            Json::Bool(actionable_matches),
        ),
        ("counts_match_dashboard", Json::Bool(counts_match)),
        ("coverage_consistent", Json::Bool(coverage_consistent)),
    ]);
    let consistent = summary_shape
        && dashboard_shape
        && actionable_matches
        && counts_match
        && coverage_consistent;
    let required_summary = ["counts", "actionable", "blocked_by", "satisfied"];
    let required_dashboard = ["counts", "actionable", "critical", "blockers"];
    let result = Json::object([
        (
            "obligations",
            Json::object([
                ("registry", Json::Str("research/obligations.json".into())),
                (
                    "tool",
                    tool_record(repo, "obligations", &binary, override_value.as_deref()),
                ),
                ("returncode", Json::Int(summary_proc.returncode as i64)),
                (
                    "dashboard_returncode",
                    Json::Int(dashboard_proc.returncode as i64),
                ),
                (
                    "summary",
                    Json::object(
                        required_summary
                            .iter()
                            .map(|key| {
                                (
                                    (*key).to_string(),
                                    summary.get(*key).cloned().unwrap_or(Json::Null),
                                )
                            })
                            .collect::<Vec<_>>(),
                    ),
                ),
                (
                    "dashboard",
                    Json::object(
                        required_dashboard
                            .iter()
                            .map(|key| {
                                (
                                    (*key).to_string(),
                                    dashboard.get(*key).cloned().unwrap_or(Json::Null),
                                )
                            })
                            .collect::<Vec<_>>(),
                    ),
                ),
                ("stderr", Json::Str(d_err)),
            ]),
        ),
        ("coverage", coverage_result),
        ("checks", checks),
        (
            "status",
            Json::Str(if consistent { "consistent" } else { "inconsistent" }.into()),
        ),
        (
            "limits",
            Json::array([
                Json::Str("read-only local diagnostics; no ledger, registry or coverage file is written".into()),
                Json::Str("obligations data is the shipped target/debug/obligations JSON output; no new inference is added".into()),
                Json::Str("coverage consistency is the existing coverage.summary check over research/axis-a/coverage-summary.json".into()),
            ]),
        ),
    ]);
    success(result, "verification-diagnostics-result")
}

// ---------------------------------------------------------------------------
// CLI and dispatch
// ---------------------------------------------------------------------------

struct ParsedCli {
    operation: String,
    values: BTreeMap<String, String>,
    repo: PathBuf,
    pretty: bool,
}

fn parse_cli(argv: &[String]) -> Result<ParsedCli, ApiError> {
    let mut repo_raw: Option<String> = None;
    let mut pretty = false;
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut operation: Option<String> = None;
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        if token == "--repo" {
            index += 1;
            if index >= argv.len() {
                return err("invalid-input", "--repo requires a directory");
            }
            repo_raw = Some(argv[index].clone());
        } else if token == "--pretty" {
            pretty = true;
        } else if token == "--json" {
            // no-op: output is always JSON
        } else if VALUE_FLAGS.contains(&token.as_str()) {
            let key = token[2..].to_string();
            index += 1;
            if index >= argv.len() {
                return err("invalid-input", format!("{token} requires a value"));
            }
            if values.contains_key(&key) {
                return err("invalid-input", format!("{token} was given more than once"));
            }
            values.insert(key, argv[index].clone());
        } else if token.starts_with("--") {
            return err(
                "invalid-input",
                format!("unknown option {}", py_repr(token)),
            );
        } else if operation.is_none() {
            operation = Some(token.clone());
        } else if operation.as_deref() == Some("failure.show") && !values.contains_key("id") {
            values.insert("id".to_string(), token.clone());
        } else {
            return err(
                "invalid-input",
                format!("unexpected argument {}", py_repr(token)),
            );
        }
        index += 1;
    }
    let Some(operation) = operation else {
        return Err(
            ApiError::new("invalid-input", "an operation is required").with_detail(Json::object([
                (
                    "known_operations",
                    Json::array(
                        OPERATIONS
                            .iter()
                            .map(|(name, _, _)| Json::Str((*name).into())),
                    ),
                ),
            ])),
        );
    };
    if !OPERATIONS.iter().any(|(name, _, _)| *name == operation) {
        return Err(ApiError::new(
            "unknown-operation",
            format!("unknown operation {}", py_repr(&operation)),
        )
        .with_detail(Json::object([(
            "known_operations",
            Json::array(
                OPERATIONS
                    .iter()
                    .map(|(name, _, _)| Json::Str((*name).into())),
            ),
        )])));
    }
    let required: &[&str] = match operation.as_str() {
        "evidence.status" => &["task"],
        "claim.assess" => &["claim"],
        "failure.show" => &["id"],
        "proof.check" => &["cert"],
        "proof.adjudicate" => &[
            "answer",
            "transcript",
            "exit-code",
            "theorem",
            "conclusion-sha256",
            "object-sha256",
        ],
        "obstruction.analyze" => &[],
        _ => &[],
    };
    for key in required {
        if !values.contains_key(*key) {
            return err("invalid-input", format!("{operation} requires --{key}"));
        }
    }
    let allowed: &[&str] = match operation.as_str() {
        "evidence.status" => &["task"],
        "claim.assess" => &["claim"],
        "failure.show" => &["id"],
        "proof.check" => &["cert"],
        "proof.adjudicate" => &[
            "answer",
            "transcript",
            "exit-code",
            "theorem",
            "conclusion-sha256",
            "object-sha256",
            "answer-digest",
            "source",
        ],
        "obstruction.analyze" => &["claim", "task"],
        _ => &[],
    };
    let mut unexpected: Vec<String> = values
        .keys()
        .filter(|key| !allowed.contains(&key.as_str()))
        .map(|key| format!("--{key}"))
        .collect();
    unexpected.sort();
    if !unexpected.is_empty() {
        return err(
            "invalid-input",
            format!("{operation} does not accept {}", unexpected.join(", ")),
        );
    }
    if operation == "obstruction.analyze"
        && (values.contains_key("claim") == values.contains_key("task"))
    {
        return err(
            "invalid-input",
            "obstruction.analyze requires exactly one of --claim or --task",
        );
    }
    let repo = resolve_repo(repo_raw.as_deref())?;
    Ok(ParsedCli {
        operation,
        values,
        repo,
        pretty,
    })
}

fn dispatch(
    operation: &str,
    values: &BTreeMap<String, String>,
    repo: &Path,
) -> Result<Outcome, ApiError> {
    match operation {
        "capabilities" => success(op_capabilities(repo)?, "capabilities-result"),
        "claim.assess" => {
            op_claim_assess(repo, values.get("claim").map(String::as_str).unwrap_or(""))
        }
        "evidence.status" => {
            op_evidence_status(repo, values.get("task").map(String::as_str).unwrap_or(""))
        }
        "failure.list" => op_failure_list(repo),
        "failure.show" => op_failure_show(repo, values.get("id").map(String::as_str).unwrap_or("")),
        "failure.graph" => op_failure_graph(repo),
        "failure.negative" => op_failure_negative(repo),
        "withholding.status" => op_withholding_status(repo),
        "coverage.summary" => op_coverage_summary(repo),
        "proof.check" => op_proof_check(repo, values.get("cert").map(String::as_str).unwrap_or("")),
        "proof.adjudicate" => op_proof_adjudicate(repo, values),
        "certificate.synthesize" => op_certificate_synthesize(repo),
        "obstruction.analyze" => op_obstruction_analyze(
            repo,
            values.get("claim").map(String::as_str),
            values.get("task").map(String::as_str),
        ),
        "verification.diagnostics" => op_verification_diagnostics(repo),
        other => Err(ApiError::new(
            "unknown-operation",
            format!("unknown operation {}", py_repr(other)),
        )
        .with_detail(Json::object([(
            "known_operations",
            Json::array(
                OPERATIONS
                    .iter()
                    .map(|(name, _, _)| Json::Str((*name).into())),
            ),
        )]))),
    }
}

fn operation_hint(argv: &[String]) -> String {
    let takes_value = |token: &str| token == "--repo" || VALUE_FLAGS.contains(&token);
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        if takes_value(token) {
            index += 2;
            continue;
        }
        if token.starts_with("--") {
            index += 1;
            continue;
        }
        return token.clone();
    }
    "unknown".to_string()
}

fn emit(body: &Json, pretty: bool) {
    let text = if pretty {
        json::encode_pretty(body, 2)
    } else {
        json::encode(body)
    };
    println!("{text}");
}

pub fn main_cli(argv: &[String]) -> i32 {
    let operation = operation_hint(argv);
    let pretty = argv.iter().any(|token| token == "--pretty");
    let parsed = match parse_cli(argv) {
        Ok(parsed) => parsed,
        Err(error) => {
            let body = make_envelope(
                &operation,
                false,
                &error.status,
                error.result.clone(),
                Some(error.to_error_object()),
            );
            emit(&body, pretty);
            return error.exit_code();
        }
    };
    let operation = parsed.operation.clone();
    let pretty = parsed.pretty;
    match dispatch(&operation, &parsed.values, &parsed.repo) {
        Ok(mut outcome) => {
            let schema_key = outcome.schema_key.take();
            let result = outcome.result.clone();
            let mut problems: Vec<String> = Vec::new();
            if let (Some(key), Some(result)) = (schema_key, result.as_ref()) {
                if let Some(schema) = embedded_schema(key) {
                    problems = schema_validate::validate(&schema, result);
                }
            }
            if !problems.is_empty() {
                let body = make_envelope(
                    &operation,
                    false,
                    "error",
                    None,
                    Some(Json::object([
                        ("code", Json::Str("internal".into())),
                        (
                            "message",
                            Json::Str("the response failed schema validation".into()),
                        ),
                        ("detail", Json::array(problems.into_iter().map(Json::Str))),
                        ("retryable", Json::Bool(false)),
                    ])),
                );
                emit(&body, pretty);
                return EXIT_INTERNAL;
            }
            let body = make_envelope(
                &operation,
                outcome.ok,
                &outcome.status,
                result,
                outcome.error.clone(),
            );
            if let Some(schema) = embedded_schema("api-response") {
                let envelope_problems = schema_validate::validate(&schema, &body);
                if !envelope_problems.is_empty() {
                    let body = make_envelope(
                        &operation,
                        false,
                        "error",
                        None,
                        Some(Json::object([
                            ("code", Json::Str("internal".into())),
                            (
                                "message",
                                Json::Str("the response envelope failed schema validation".into()),
                            ),
                            (
                                "detail",
                                Json::array(envelope_problems.into_iter().map(Json::Str)),
                            ),
                            ("retryable", Json::Bool(false)),
                        ])),
                    );
                    emit(&body, pretty);
                    return EXIT_INTERNAL;
                }
            }
            emit(&body, pretty);
            outcome.exit_code
        }
        Err(error) => {
            let body = make_envelope(
                &operation,
                false,
                &error.status,
                error.result.clone(),
                Some(error.to_error_object()),
            );
            emit(&body, pretty);
            error.exit_code()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refcheck_and_adjudicate_parsers() {
        let refcheck = "stage | step | measure | outcome | detail | ms\n\
                        type | check | count | pass | all good | 1.25\n\
                        verdict: ACCEPTED\n\
                        annotated_deletions: 0\n\
                        blobs:\n\
                        cert declared=aaaa computed=aaaa length=4/4 ok\n";
        let parsed = parse_refcheck_output(refcheck);
        assert_eq!(parsed.get_str("verdict"), Some("ACCEPTED"));
        assert_eq!(parsed.get_array("stages").unwrap().len(), 1);
        assert_eq!(parsed.get_i64("annotated_deletions"), Some(0));
        assert_eq!(parsed.get_array("blobs").unwrap().len(), 1);

        let verdict = parse_checked_verdict(
            "CheckedVerdict theorem=T conclusion_sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa answer_sha256=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb object_sha256=cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc hyp=0 frees=0 mask=[1, 2, 3] source=x86.T",
        )
        .unwrap();
        assert_eq!(verdict.get_str("theorem"), Some("T"));
        assert_eq!(verdict.get_array("mask").unwrap().len(), 3);
        assert_eq!(verdict.get_str("source"), Some("x86.T"));
        let cegis = parse_cegis_output(
            "# cadical: 2.1.0\n\
             # solver_calls=1 budget=4 exhausted=false reused=0\n\
             goal proved lemmas_used certificate_digest checker_accept\n\
             goal1 true - - true\n",
        )
        .unwrap();
        assert_eq!(cegis.get_str("cadical"), Some("2.1.0"));
        assert_eq!(cegis.get_i64("budget"), Some(4));
        assert_eq!(cegis.get_array("goals").unwrap().len(), 1);
    }

    #[test]
    fn path_rules_refuse_absolute_parent_and_nul() {
        let root = std::env::current_dir().unwrap();
        let error =
            safe_repo_path(Some(&Json::Str("/etc/passwd".into())), &root, "--claim").unwrap_err();
        assert_eq!(error.code, "refused");
        assert_eq!(error.exit_code(), EXIT_REFUSED);
        let error = safe_repo_path(Some(&Json::Str("../x".into())), &root, "--claim").unwrap_err();
        assert_eq!(error.code, "refused");
        let error = safe_repo_path(Some(&Json::Str("a\0b".into())), &root, "--claim").unwrap_err();
        assert_eq!(error.code, "invalid-input");
        let ok = safe_repo_path(
            Some(&Json::Str("schemas/tekmerion.api-response.v1.json".into())),
            &root,
            "--claim",
        )
        .unwrap();
        assert!(ok.is_file());
    }

    #[test]
    fn suggestion_helpers_never_mark_evidence() {
        let residual = Json::object([
            ("class", Json::Str("MissingCapability".into())),
            ("role", Json::Str("r".into())),
            ("capability", Json::Str("c".into())),
        ]);
        let item = suggestion_from_residual(0, &residual).unwrap();
        assert_eq!(item.get_str("label"), Some("suggestion"));
        assert_eq!(item.get_bool("is_evidence"), Some(false));
        assert_eq!(item.get_bool("admitted"), Some(false));
        assert_eq!(item.get_bool("checked"), Some(false));
        assert_eq!(item.get_str("basis"), Some("residual[0]:MissingCapability"));
        let promo = promotion_record(&[item]);
        assert_eq!(promo.get_i64("suggestions_total"), Some(1));
        assert_eq!(promo.get_bool("evidence_from_suggestions"), Some(false));
    }
}
