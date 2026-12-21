//! Native verification orchestration and observability engine (T11.130.1–.12).
//!
//! Verification work runs in a worker thread while the main thread owns the
//! journal, renderer, estimator and the budget/signal monitor. Events are
//! emitted only from executed stages/roles and real measurements. The
//! certificate verdict is the independent native checker's accepted/refused
//! result; renderers and telemetry never participate in it.
//!
//! **Budget mechanism (chosen, documented):** `--timeout` and `--memory-limit`
//! are cooperative: the main loop samples `/proc/self/status` `VmRSS` at 10 Hz
//! and checks the deadline and SIGINT/SIGTERM flag. The worker stops at the next
//! consistent stage/role boundary AND at bounded cooperative checkpoints inside
//! the long native certificate stages (CNF parse/canonical render, bit-blast
//! encoding, LRAT parse+replay, root checker replay). Interruption yields an
//! explicit `interrupted`/`resource-exhausted` outcome and never a verdict.
//! No `RLIMIT_AS` wrapper is installed (the repository policy forbids silently
//! reintroducing unsafe address-space wrappers). If a remaining atomic stage
//! (for example whole-file read/SHA-256 or a single blob digest) exceeds a short
//! grace window after a budget/signal request, the main loop emits a
//! `resource-exhausted`/`interrupted` report and returns; the CLI process then
//! exits (terminating the worker thread), so the budget is still fail-closed
//! without pretending the in-progress stage completed.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::tools::claim::{
    assemble_assessment, load_claim, validate_claim_role, Claim, ClaimValidationError, RoleResult,
};
use crate::tools::coverage;
use crate::tools::estimator::{
    evaluate_heldout, explain_eta_change, Estimate, PathSegmentSpec, ProfileStore,
    RemainingDependency, Sample,
};
use crate::tools::execution_event::{
    derive_run_id, now_unix_ms, BoundedEventQueue, Determinacy, Eta, ExecutionEvent,
    MathematicalProgress, Phase, Progress, Resources, RunMeta, RunPaths, RunStore,
    EVENT_QUEUE_CAPACITY,
};
use crate::tools::execution_plan;
use crate::tools::flight_recorder;
use crate::tools::json::{self, Json};
use crate::tools::observability::{
    make_renderer_with_writers, replay_events, CacheReuse, CertificateIntegrity, CheckerReport,
    CompletionReport, EvidencePersistence, ObligationsReport, OutputFormat, Presentation,
    RenderOptions, RendererReport, SafeRenderer, StructuredError, Telemetry, Theme, Verdict,
};
use crate::tools::proc;
use crate::tools::refcheck::{self, Outcome, Report as RefcheckReport, Stage};
use crate::tools::sha256;

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PLAN_SCHEMA: &str = execution_plan::VERIFICATION_PLAN_SCHEMA;
pub const PAUSE_SCHEMA: &str = "tekmerion.run-pause/1";
pub const RUN_META_SCHEMA: &str = "tekmerion.run-meta/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    Certificate,
    Claim,
    Task,
    EvidenceBundle,
}

impl TargetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            TargetKind::Certificate => "certificate",
            TargetKind::Claim => "claim",
            TargetKind::Task => "task",
            TargetKind::EvidenceBundle => "evidence-bundle",
        }
    }

    pub fn parse(value: &str) -> Option<TargetKind> {
        match value.trim().to_ascii_lowercase().as_str() {
            "certificate" | "cert" | "native-certificate" => Some(TargetKind::Certificate),
            "claim" => Some(TargetKind::Claim),
            "task" => Some(TargetKind::Task),
            "evidence-bundle" | "bundle" => Some(TargetKind::EvidenceBundle),
            _ => None,
        }
    }

    pub fn target_class(self) -> &'static str {
        self.as_str()
    }
}

#[derive(Clone, Debug)]
pub struct VerifyOptions {
    pub repo_root: PathBuf,
    pub state_dir: PathBuf,
    pub kind: Option<String>,
    pub format: OutputFormat,
    pub verbose: bool,
    pub quiet: bool,
    pub color_override: Option<bool>,
    pub ascii: bool,
    pub reduced_motion: bool,
    pub timeout_ms: Option<u64>,
    pub memory_limit_bytes: Option<u64>,
    pub cpu_limit_ms: Option<u64>,
    pub pause_after: Option<String>,
    pub dry_run: bool,
    pub plan: bool,
    pub cache_explain: bool,
    pub detach: bool,
    pub notify: bool,
    pub stall_ms: Option<u64>,
    pub injected_delay_ms: Option<u64>,
    pub run_id_override: Option<String>,
    pub resume_run: Option<String>,
    /// Explicit recomputation request (`--recompute`/`--force`): bypass
    /// equivalent verified-evidence reuse and record why.
    pub recompute: bool,
    /// Explicit presentation view (`--presentation compact|detailed|interactive`).
    /// Presentation is a view of the same events/report and never changes the
    /// verdict, event semantics or verification request fingerprint.
    pub presentation: Option<Presentation>,
    pub theme: Theme,
    pub contract: crate::tools::cli_contract::OutputControl,
}

impl VerifyOptions {
    pub fn new(repo_root: impl Into<PathBuf>, state_dir: impl Into<PathBuf>) -> Self {
        VerifyOptions {
            repo_root: repo_root.into(),
            state_dir: state_dir.into(),
            kind: None,
            format: OutputFormat::Human,
            verbose: false,
            quiet: false,
            color_override: None,
            ascii: false,
            reduced_motion: false,
            timeout_ms: None,
            memory_limit_bytes: None,
            cpu_limit_ms: None,
            pause_after: None,
            dry_run: false,
            plan: false,
            cache_explain: false,
            detach: false,
            notify: false,
            stall_ms: None,
            injected_delay_ms: None,
            run_id_override: None,
            resume_run: None,
            recompute: false,
            presentation: None,
            theme: Theme::Default,
            contract: crate::tools::cli_contract::OutputControl::default(),
        }
    }

    fn render_options(&self) -> RenderOptions {
        let verbose = self.verbose || self.contract.detail_full;
        let presentation = self.presentation.unwrap_or(if verbose {
            Presentation::Detailed
        } else {
            Presentation::Compact
        });
        let mut opts = RenderOptions::detect_for(
            self.format,
            verbose,
            self.quiet,
            self.color_override,
            self.ascii || self.contract.reproducible,
            self.reduced_motion || self.contract.non_interactive || self.contract.reproducible,
            presentation,
            self.contract.non_interactive,
            self.contract.reproducible,
        )
        .with_theme(self.theme);
        if self.contract.non_interactive || self.contract.reproducible {
            opts.interactive = false;
            opts.reduced_motion = true;
            opts.sparkline = false;
        }
        if self.contract.reproducible {
            opts.color = false;
            opts.ascii = true;
        }
        opts
    }
}

#[derive(Clone, Debug)]
pub struct DetectedTarget {
    pub kind: TargetKind,
    pub target: String,
    pub path: Option<PathBuf>,
    pub input_bytes: u64,
    pub input_digest: String,
    pub claim: Option<Claim>,
    pub dependencies: Vec<Dependency>,
}

#[derive(Clone, Debug)]
pub struct Dependency {
    pub path: String,
    pub role: String,
    pub expected_sha256: Option<String>,
    pub actual_sha256: Option<String>,
    pub exists: bool,
    pub bytes: Option<u64>,
    pub note: Option<String>,
}

impl Dependency {
    pub fn to_json(&self) -> Json {
        let mut map = BTreeMap::new();
        map.insert("path".into(), Json::Str(self.path.clone()));
        map.insert("role".into(), Json::Str(self.role.clone()));
        map.insert(
            "expected_sha256".into(),
            self.expected_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert(
            "actual_sha256".into(),
            self.actual_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        map.insert("exists".into(), Json::Bool(self.exists));
        map.insert(
            "bytes".into(),
            self.bytes
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "note".into(),
            self.note.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        Json::Obj(map)
    }
}

enum WorkerMsg {
    CertStage(refcheck::StageResult),
    ClaimRole {
        index: usize,
        total: usize,
        result: RoleResult,
        from_cache: bool,
        elapsed_ms: f64,
    },
    PhaseNote {
        phase: Phase,
        event: String,
        detail: String,
        obligation_id: Option<String>,
        progress: Progress,
        extra_metrics: BTreeMap<String, Json>,
    },
    Done(WorkerOutcome),
    Failed(String),
}

enum WorkerOutcome {
    Certificate(RefcheckReport),
    Claim {
        claim: Claim,
        results: Vec<RoleResult>,
    },
    Task(Json),
    EvidenceBundle(Json),
}

struct Control {
    cancel: AtomicBool,
    reason: Mutex<Option<String>>,
}

impl Control {
    fn new() -> Self {
        Control {
            cancel: AtomicBool::new(false),
            reason: Mutex::new(None),
        }
    }

    fn cancel(&self, reason: &str) {
        let mut guard = self.reason.lock().unwrap();
        if guard.is_none() {
            *guard = Some(reason.to_string());
        }
        self.cancel.store(true, Ordering::SeqCst);
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn reason(&self) -> Option<String> {
        self.cancel
            .load(Ordering::SeqCst)
            .then(|| self.reason.lock().unwrap().clone())
            .flatten()
    }
}

// ---------------------------------------------------------------------------
// Target detection
// ---------------------------------------------------------------------------

pub fn detect_target(
    repo_root: &Path,
    input: &str,
    kind_override: Option<&str>,
) -> Result<DetectedTarget, StructuredError> {
    let forced_kind = match kind_override {
        Some(value) if !value.eq_ignore_ascii_case("auto") => Some(
            TargetKind::parse(value).ok_or_else(|| {
                StructuredError::new(
                    crate::tools::observability::ErrorClass::InvalidInput,
                    format!("unknown target kind {value:?}; expected auto|certificate|claim|task|evidence-bundle"),
                )
                .with_recovery("use --kind certificate|claim|task|evidence-bundle")
            })?,
        ),
        _ => None,
    };
    let path = resolve_input_path(repo_root, input);
    if path.is_file() {
        let bytes = fs::read(&path).map_err(|error| {
            StructuredError::new(
                crate::tools::observability::ErrorClass::Refused,
                format!("cannot read target {}: {error}", path.display()),
            )
            .with_recovery("check file permissions and the repository root (--repo)")
        })?;
        let digest = sha256::hex(&bytes);
        let target = input.trim().to_string();
        let deps = vec![Dependency {
            path: input.trim().to_string(),
            role: "target".to_string(),
            expected_sha256: None,
            actual_sha256: Some(digest.clone()),
            exists: true,
            bytes: Some(bytes.len() as u64),
            note: None,
        }];
        let inferred = infer_file_kind(&path, &bytes).map_err(|reason| {
            StructuredError::new(
                crate::tools::observability::ErrorClass::InvalidInput,
                format!("{reason}: {}", path.display()),
            )
            .with_recovery(
                "pass --kind certificate|claim|evidence-bundle or point at a supported file",
            )
        })?;
        let kind = forced_kind.unwrap_or(inferred);
        if kind != inferred {
            return Err(StructuredError::new(
                crate::tools::observability::ErrorClass::InvalidInput,
                format!(
                    "--kind {} does not match detected target type {} for {}",
                    kind.as_str(),
                    inferred.as_str(),
                    path.display()
                ),
            )
            .with_recovery("omit --kind or pass the detected kind"));
        }
        match kind {
            TargetKind::Certificate => Ok(DetectedTarget {
                kind,
                target,
                path: Some(path),
                input_bytes: bytes.len() as u64,
                input_digest: digest,
                claim: None,
                dependencies: deps,
            }),
            TargetKind::Claim => {
                let claim = load_claim(&path).map_err(|ClaimValidationError(message)| {
                    StructuredError::new(
                        crate::tools::observability::ErrorClass::InvalidInput,
                        format!("invalid claim: {message}"),
                    )
                })?;
                let mut dependencies = deps;
                for role in &claim.required {
                    let resolved = crate::tools::claim::resolve_confined(repo_root, &role.path);
                    match resolved {
                        Ok(role_path) => match fs::read(&role_path) {
                            Ok(data) => dependencies.push(Dependency {
                                path: role.path.clone(),
                                role: role.role.clone(),
                                expected_sha256: Some(role.sha256.clone()),
                                actual_sha256: Some(sha256::hex(&data)),
                                exists: true,
                                bytes: Some(data.len() as u64),
                                note: Some(format!("kind={}", role.kind)),
                            }),
                            Err(_) => dependencies.push(Dependency {
                                path: role.path.clone(),
                                role: role.role.clone(),
                                expected_sha256: Some(role.sha256.clone()),
                                actual_sha256: None,
                                exists: false,
                                bytes: None,
                                note: Some(format!("kind={}", role.kind)),
                            }),
                        },
                        Err(reason) => dependencies.push(Dependency {
                            path: role.path.clone(),
                            role: role.role.clone(),
                            expected_sha256: Some(role.sha256.clone()),
                            actual_sha256: None,
                            exists: false,
                            bytes: None,
                            note: Some(format!("refused-path: {reason}")),
                        }),
                    }
                }
                Ok(DetectedTarget {
                    kind,
                    target,
                    path: Some(path),
                    input_bytes: bytes.len() as u64,
                    input_digest: digest,
                    claim: Some(claim),
                    dependencies,
                })
            }
            TargetKind::EvidenceBundle => {
                let mut dependencies = deps;
                if let Ok(manifest) = json::parse(&bytes) {
                    let bundle_root = path.parent().unwrap_or_else(|| Path::new("."));
                    if let Some(files) = manifest.get("files").and_then(Json::as_array) {
                        for item in files {
                            let name = item.get("name").and_then(Json::as_str).unwrap_or("");
                            if name.is_empty()
                                || name.contains("..")
                                || Path::new(name).is_absolute()
                            {
                                continue;
                            }
                            let expected_sha256 = item
                                .get("sha256")
                                .and_then(Json::as_str)
                                .map(str::to_string);
                            let member = bundle_root.join(name);
                            let (exists, actual_sha256, member_bytes) = match fs::read(&member) {
                                Ok(payload) => (
                                    true,
                                    Some(sha256::hex(&payload)),
                                    Some(payload.len() as u64),
                                ),
                                Err(_) => (false, None, None),
                            };
                            dependencies.push(Dependency {
                                path: format!("{}#{name}", target),
                                role: "bundle-member".to_string(),
                                expected_sha256,
                                actual_sha256,
                                exists,
                                bytes: member_bytes,
                                note: Some(
                                    "evidence-bundle member file from MANIFEST.json files[]"
                                        .to_string(),
                                ),
                            });
                        }
                    }
                }
                Ok(DetectedTarget {
                    kind,
                    target,
                    path: Some(path),
                    input_bytes: bytes.len() as u64,
                    input_digest: digest,
                    claim: None,
                    dependencies,
                })
            }
            TargetKind::Task => Err(StructuredError::new(
                crate::tools::observability::ErrorClass::InvalidInput,
                "a task target is an id, not a file path",
            )),
        }
    } else {
        // Not a file: only a task id is meaningful.
        if path.exists() {
            return Err(StructuredError::new(
                crate::tools::observability::ErrorClass::InvalidInput,
                format!(
                    "target {} is a directory, not a certificate/claim/task",
                    input
                ),
            ));
        }
        if forced_kind.is_some() && forced_kind != Some(TargetKind::Task) {
            return Err(StructuredError::new(
                crate::tools::observability::ErrorClass::NotFound,
                format!("target file not found: {input}"),
            )
            .with_recovery("check the repository root (--repo) and the path")
            .with_detail(Json::Str(input.to_string())));
        }
        if !looks_like_task_id(input) {
            return Err(StructuredError::new(
                crate::tools::observability::ErrorClass::NotFound,
                format!("target not found as a file or task id: {input}"),
            )
            .with_recovery("verify takes a repository-relative certificate/claim file or a dotted task id (e.g. arm.bignum_add.BIGNUM_ADD_CORRECT)"));
        }
        let rows = coverage::load_rows(repo_root).map_err(|error| {
            StructuredError::new(
                crate::tools::observability::ErrorClass::NotFound,
                format!("cannot read coverage ledger: {error}"),
            )
            .with_recovery("run from the repository root or pass --repo <repo>")
        })?;
        if !rows.iter().any(|row| row.task == input.trim()) {
            return Err(StructuredError::new(
                crate::tools::observability::ErrorClass::NotFound,
                format!("task id not found in {}", coverage::COVERAGE_CSV),
            )
            .with_recovery("list or search tasks with `tekmerion coverage --search <text> --rows`")
            .with_detail(Json::Str(input.trim().to_string())));
        }
        let (deps, digest) = task_dependencies(repo_root)?;
        Ok(DetectedTarget {
            kind: TargetKind::Task,
            target: input.trim().to_string(),
            path: None,
            input_bytes: 0,
            input_digest: digest,
            claim: None,
            dependencies: deps,
        })
    }
}

fn resolve_input_path(repo_root: &Path, input: &str) -> PathBuf {
    let candidate = Path::new(input.trim());
    if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        repo_root.join(candidate)
    }
}

fn infer_file_kind(path: &Path, bytes: &[u8]) -> Result<TargetKind, String> {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
    if head.starts_with("tekmerion-native-cert v1")
        || head.trim_start().starts_with("tekmerion-native-cert v1")
    {
        return Ok(TargetKind::Certificate);
    }
    if path.extension().and_then(|ext| ext.to_str()) == Some("cert")
        && head.contains("tekmerion-native-cert")
    {
        return Ok(TargetKind::Certificate);
    }
    if path.extension().and_then(|ext| ext.to_str()) == Some("cert") {
        // A truncated/corrupt certificate is still a certificate target: the
        // native diagnostic harness should report the parse refusal.
        return Ok(TargetKind::Certificate);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        if let Ok(value) = json::parse(text.as_bytes()) {
            let schema = value.get("schema").and_then(Json::as_str).unwrap_or("");
            if schema == crate::tools::claim::CLAIM_SCHEMA {
                return Ok(TargetKind::Claim);
            }
            if schema == "tekmerion.evidence-bundle/1" {
                return Ok(TargetKind::EvidenceBundle);
            }
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".claim.json"))
            {
                return Err(format!(
                    "claim file schema must be {:?}, got {schema:?}",
                    crate::tools::claim::CLAIM_SCHEMA
                ));
            }
        }
    }
    Err("unrecognized target file (expected native certificate, tekmerion.claim/1 JSON, or tekmerion.evidence-bundle/1 manifest)".to_string())
}

fn looks_like_task_id(input: &str) -> bool {
    let text = input.trim();
    if text.len() < 3 || !text.contains('.') {
        return false;
    }
    text.chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        && text.split('.').filter(|part| !part.is_empty()).count() >= 2
}

fn task_dependencies(repo_root: &Path) -> Result<(Vec<Dependency>, String), StructuredError> {
    let candidates = [
        ("research/axis-a/coverage.csv", "coverage-csv"),
        ("research/axis-a/coverage-summary.json", "coverage-summary"),
        ("research/axis-a/artifact-bindings.csv", "artifact-bindings"),
        ("research/failures/index.json", "failure-index"),
    ];
    let mut dependencies = Vec::new();
    let mut material = String::new();
    for (relative, role) in candidates {
        let path = repo_root.join(relative);
        match fs::read(&path) {
            Ok(bytes) => {
                let digest = sha256::hex(&bytes);
                material.push_str(&format!("{relative}:{digest}\n"));
                dependencies.push(Dependency {
                    path: relative.to_string(),
                    role: role.to_string(),
                    expected_sha256: None,
                    actual_sha256: Some(digest),
                    exists: true,
                    bytes: Some(bytes.len() as u64),
                    note: None,
                });
            }
            Err(_) => {
                dependencies.push(Dependency {
                    path: relative.to_string(),
                    role: role.to_string(),
                    expected_sha256: None,
                    actual_sha256: None,
                    exists: false,
                    bytes: None,
                    note: Some("absent or unreadable".to_string()),
                });
            }
        }
    }
    if !dependencies
        .iter()
        .any(|dep| dep.path == "research/axis-a/coverage.csv" && dep.exists)
    {
        return Err(StructuredError::new(
            crate::tools::observability::ErrorClass::NotFound,
            format!(
                "coverage data {} not found under repository root {}",
                coverage::COVERAGE_CSV,
                repo_root.display()
            ),
        )
        .with_recovery("run from the repository root or pass --repo <repo>"));
    }
    for directory in [
        "research/assessments/claims",
        "research/evidence",
        "research/axis-a/construction-records",
    ] {
        let dir = repo_root.join(directory);
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut files: Vec<PathBuf> = entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| {
                    path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json")
                })
                .collect();
            files.sort();
            for path in files {
                if let Ok(bytes) = fs::read(&path) {
                    material.push_str(&format!("{}:{}\n", path.display(), sha256::hex(&bytes)));
                }
            }
        }
    }
    let digest = sha256::hex(material.as_bytes());
    Ok((dependencies, digest))
}

// ---------------------------------------------------------------------------
// Spec and plan
// ---------------------------------------------------------------------------

fn dependencies_digest(target: &DetectedTarget) -> String {
    let mut items: Vec<Json> = target
        .dependencies
        .iter()
        .map(Dependency::to_json)
        .collect();
    items.sort_by_key(|item| json::encode(item));
    let mut material = String::new();
    for item in items {
        material.push_str(&json::encode(&item));
        material.push('\n');
    }
    sha256::hex(material.as_bytes())
}

fn assumptions_fingerprint(target: &DetectedTarget) -> Json {
    if let Some(claim) = &target.claim {
        let roles: Vec<Json> = claim
            .required
            .iter()
            .map(|role| {
                Json::object([
                    ("role", Json::Str(role.role.clone())),
                    ("kind", Json::Str(role.kind.clone())),
                    ("path", Json::Str(role.path.clone())),
                    ("sha256", Json::Str(role.sha256.clone())),
                ])
            })
            .collect();
        let material = json::encode(&Json::object([
            ("claim_id", Json::Str(claim.id.clone())),
            ("transition", Json::Str(claim.transition.clone())),
            (
                "chain",
                Json::Arr(claim.chain.iter().cloned().map(Json::Str).collect()),
            ),
            ("required", Json::Arr(roles)),
        ]));
        Json::object([
            ("available", Json::Bool(true)),
            (
                "source",
                Json::Str("claim.required roles + transition/chain".to_string()),
            ),
            ("count", Json::Num(claim.required.len() as f64)),
            ("digest", Json::Str(sha256::hex(material.as_bytes()))),
            (
                "note",
                Json::Str(
                    "claim assumptions/roles are fingerprinted; any change forces recomputation"
                        .to_string(),
                ),
            ),
        ])
    } else {
        Json::object([
            ("available", Json::Bool(false)),
            ("source", Json::Str("none".to_string())),
            ("count", Json::Num(0.0)),
            ("digest", Json::Null),
            (
                "note",
                Json::Str(
                    "this target kind exposes no assumption ledger in the native verifier; absence is recorded explicitly"
                        .to_string(),
                ),
            ),
        ])
    }
}

fn policy_fingerprint(opts: &VerifyOptions, bindings: &ReuseBindings) -> Json {
    Json::object([
        ("verification_policy", Json::Str("native-checker-v1".to_string())),
        ("reuse_policy", Json::Str("verified-evidence-v1".to_string())),
        ("independent_checker_required", Json::Bool(true)),
        ("allow_partial_verification", Json::Bool(false)),
        ("jobs", Json::Num(opts.contract.jobs.unwrap_or(1) as f64)),
        ("max_attempts", Json::Num(opts.contract.max_attempts.unwrap_or(1) as f64)),
        (
            "checker_binary_sha256",
            bindings
                .checker_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "image_freeze_digest_combined",
            bindings.image_freeze_combined()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "kernel_state_fingerprint_digest",
            bindings.kernel_state_digest()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        ("reuse_identity_eligible", Json::Bool(bindings.eligible())),
        (
            "config_identity",
            Json::Str(
                "effective options capture verification-relevant config; no hidden config keys affect verification"
                    .to_string(),
            ),
        ),
    ])
}

/// Actual reuse bindings: checker executable bytes, committed image freeze
/// digest(s) and committed kernel-state identity (T11.134.3). Missing or
/// unreadable identity disables reuse fail-closed.
struct ReuseBindings {
    checker_sha256: Option<String>,
    checker_note: Option<String>,
    image_freeze: Json,
    kernel_state: Json,
    reasons: Vec<String>,
}

fn check_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn manifest_freeze_digest(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("unreadable: {error}"))?;
    let doc = json::parse(&bytes).map_err(|error| format!("invalid JSON: {error}"))?;
    let digest = doc
        .get("freeze_digest")
        .and_then(Json::as_str)
        .ok_or_else(|| "missing string freeze_digest".to_string())?;
    if !check_hex64(digest) {
        return Err(format!("freeze_digest is not a 64-hex digest: {digest:?}"));
    }
    Ok(digest.to_ascii_lowercase())
}

fn kernel_state_identity(repo_root: &Path) -> Result<(String, String), String> {
    let relative = "research/sealed/frozen.json";
    let path = repo_root.join(relative);
    let bytes = fs::read(&path).map_err(|error| format!("unreadable {relative}: {error}"))?;
    let doc = json::parse(&bytes).map_err(|error| format!("invalid JSON {relative}: {error}"))?;
    let hol = doc
        .get("hol")
        .filter(|value| !value.is_null())
        .cloned()
        .ok_or_else(|| format!("{relative} has no hol identity"))?;
    let kernel_library = doc
        .get("kernel_library")
        .filter(|value| matches!(value, Json::Arr(_)))
        .cloned()
        .ok_or_else(|| format!("{relative} has no kernel_library list"))?;
    let manifest_sha256 = doc
        .get("manifest_sha256")
        .and_then(Json::as_str)
        .ok_or_else(|| format!("{relative} has no manifest_sha256"))?
        .to_string();
    let canonical = Json::object([
        ("hol", hol),
        ("kernel_library", kernel_library),
        ("manifest_sha256", Json::Str(manifest_sha256)),
    ]);
    let digest = sha256::hex(json::encode(&canonical).as_bytes());
    Ok((digest, relative.to_string()))
}

impl ReuseBindings {
    fn collect(repo_root: &Path) -> Self {
        let mut reasons = Vec::new();
        let (checker_sha256, checker_note) = match std::env::current_exe() {
            Ok(path) => match fs::read(&path) {
                Ok(bytes) => (Some(sha256::hex(&bytes)), None),
                Err(error) => {
                    let note = format!("cannot read checker binary {}: {error}", path.display());
                    reasons.push(format!("checker binary identity unavailable: {note}"));
                    (None, Some(note))
                }
            },
            Err(error) => {
                let note = format!("cannot locate checker binary via current_exe: {error}");
                reasons.push(format!("checker binary identity unavailable: {note}"));
                (None, Some(note))
            }
        };
        let arm_rel = "research/sealed/sealed-clean/manifest.arm.json";
        let x86_rel = "research/sealed/sealed-clean/manifest.x86.json";
        let arm = manifest_freeze_digest(&repo_root.join(arm_rel));
        let x86 = manifest_freeze_digest(&repo_root.join(x86_rel));
        let (image_freeze, image_combined) = match (&arm, &x86) {
            (Ok(arm), Ok(x86)) => {
                let combined = sha256::hex(format!("arm:{arm}\nx86:{x86}\n").as_bytes());
                (
                    Json::object([
                        ("available", Json::Bool(true)),
                        ("arm", Json::Str(arm.clone())),
                        ("x86", Json::Str(x86.clone())),
                        ("combined", Json::Str(combined.clone())),
                        (
                            "source_paths",
                            Json::Arr(vec![
                                Json::Str(arm_rel.to_string()),
                                Json::Str(x86_rel.to_string()),
                            ]),
                        ),
                        (
                            "note",
                            Json::Str(
                                "freeze_digest values from the committed sealed-clean image manifests; combined is sha256 over arm/x86 pairs"
                                    .to_string(),
                            ),
                        ),
                    ]),
                    Some(combined),
                )
            }
            _ => {
                if let Err(error) = &arm {
                    reasons.push(format!(
                        "image freeze identity unavailable ({arm_rel}): {error}"
                    ));
                }
                if let Err(error) = &x86 {
                    reasons.push(format!(
                        "image freeze identity unavailable ({x86_rel}): {error}"
                    ));
                }
                (
                    Json::object([
                        ("available", Json::Bool(false)),
                        ("arm", arm.clone().map(Json::Str).unwrap_or(Json::Null)),
                        ("x86", x86.clone().map(Json::Str).unwrap_or(Json::Null)),
                        ("combined", Json::Null),
                        (
                            "source_paths",
                            Json::Arr(vec![
                                Json::Str(arm_rel.to_string()),
                                Json::Str(x86_rel.to_string()),
                            ]),
                        ),
                        (
                            "note",
                            Json::Str(
                                "image freeze identity unavailable; reuse is disabled fail-closed"
                                    .to_string(),
                            ),
                        ),
                    ]),
                    None,
                )
            }
        };
        let (kernel_state, kernel_digest) = match kernel_state_identity(repo_root) {
            Ok((digest, source_path)) => (
                Json::object([
                    ("available", Json::Bool(true)),
                    ("digest", Json::Str(digest.clone())),
                    ("source_path", Json::Str(source_path)),
                    (
                        "components",
                        Json::Arr(vec![
                            Json::Str("hol".to_string()),
                            Json::Str("kernel_library".to_string()),
                            Json::Str("manifest_sha256".to_string()),
                        ]),
                    ),
                    (
                        "note",
                        Json::Str(
                            "sha256 of the canonical {hol, kernel_library, manifest_sha256} subset of research/sealed/frozen.json"
                                .to_string(),
                        ),
                    ),
                ]),
                Some(digest),
            ),
            Err(error) => {
                reasons.push(format!("kernel state identity unavailable: {error}"));
                (
                    Json::object([
                        ("available", Json::Bool(false)),
                        ("digest", Json::Null),
                        ("source_path", Json::Str("research/sealed/frozen.json".to_string())),
                        (
                            "components",
                            Json::Arr(vec![
                                Json::Str("hol".to_string()),
                                Json::Str("kernel_library".to_string()),
                                Json::Str("manifest_sha256".to_string()),
                            ]),
                        ),
                        (
                            "note",
                            Json::Str(
                                "kernel state identity unavailable; reuse is disabled fail-closed"
                                    .to_string(),
                            ),
                        ),
                    ]),
                    None,
                )
            }
        };
        let _ = image_combined;
        let _ = kernel_digest;
        ReuseBindings {
            checker_sha256,
            checker_note,
            image_freeze,
            kernel_state,
            reasons,
        }
    }

    fn eligible(&self) -> bool {
        self.reasons.is_empty()
    }

    fn image_freeze_combined(&self) -> Option<String> {
        self.image_freeze
            .get("combined")
            .and_then(Json::as_str)
            .map(str::to_string)
    }

    fn kernel_state_digest(&self) -> Option<String> {
        self.kernel_state
            .get("digest")
            .and_then(Json::as_str)
            .map(str::to_string)
    }
}

fn semantics_fingerprint(bindings: &ReuseBindings) -> Json {
    Json::object([
        (
            "schema",
            Json::Str(flight_recorder::REQUEST_FINGERPRINT_SCHEMA.to_string()),
        ),
        ("tool_version", Json::Str(TOOL_VERSION.to_string())),
        (
            "event_schema",
            Json::Str(crate::tools::execution_event::EXECUTION_EVENT_SCHEMA.to_string()),
        ),
        (
            "report_schema",
            Json::Str(crate::tools::observability::REPORT_SCHEMA.to_string()),
        ),
        (
            "checker_authority",
            Json::Str(
                "crate::native::check and crate::native::lrat::check (independent Rust proof-object checker)"
                    .to_string(),
            ),
        ),
        (
            "checker_binary_sha256",
            bindings
                .checker_sha256
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
        (
            "checker_binary_identity",
            Json::object([
                (
                    "available",
                    Json::Bool(bindings.checker_sha256.is_some()),
                ),
                (
                    "sha256",
                    bindings
                        .checker_sha256
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                (
                    "source",
                    Json::Str("std::env::current_exe() executable bytes".to_string()),
                ),
                (
                    "note",
                    bindings
                        .checker_note
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
            ]),
        ),
        ("image_freeze_digest", bindings.image_freeze.clone()),
        ("kernel_state_fingerprint", bindings.kernel_state.clone()),
        ("reuse_eligible", Json::Bool(bindings.eligible())),
        (
            "reuse_unavailable_reasons",
            Json::Arr(
                bindings
                    .reasons
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
    ])
}

fn spec_json(opts: &VerifyOptions, target: &DetectedTarget) -> Json {
    let bindings = ReuseBindings::collect(&opts.repo_root);
    let mut map: BTreeMap<String, Json> = BTreeMap::new();
    map.insert(
        "schema".to_string(),
        Json::Str(flight_recorder::REQUEST_FINGERPRINT_SCHEMA.to_string()),
    );
    map.insert("operation".into(), Json::Str("verify".to_string()));
    map.insert("kind".into(), Json::Str(target.kind.as_str().to_string()));
    map.insert("target".into(), Json::Str(target.target.clone()));
    map.insert(
        "input_digest".into(),
        Json::Str(target.input_digest.clone()),
    );
    map.insert(
        "timeout_ms".into(),
        opts.timeout_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "memory_limit_bytes".into(),
        opts.memory_limit_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "cpu_limit_ms".into(),
        opts.cpu_limit_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "stall_ms".into(),
        opts.stall_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert("cache_explain".into(), Json::Bool(opts.cache_explain));
    map.insert("semantics".into(), semantics_fingerprint(&bindings));
    map.insert("policy".into(), policy_fingerprint(opts, &bindings));
    map.insert(
        "dependencies".into(),
        Json::object([
            ("available", Json::Bool(true)),
            ("count", Json::Num(target.dependencies.len() as f64)),
            ("digest", Json::Str(dependencies_digest(target))),
            (
                "note",
                Json::Str(
                    "sha256 over canonical recorded dependency entries (path, role, expected/actual digests, existence, bytes)"
                        .to_string(),
                ),
            ),
        ]),
    );
    map.insert("assumptions".into(), assumptions_fingerprint(target));
    Json::Obj(map)
}

fn prior_obstruction_pattern_json(
    profiles: &ProfileStore,
    operation: &str,
    target_class: &str,
    committed_failure_records: Json,
) -> Json {
    let profile_part = profiles.profile_outcomes_json(operation, target_class);
    let profile_available = profile_part
        .get("available")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let committed_available = committed_failure_records
        .get("available")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    let mut map = match profile_part {
        Json::Obj(map) => map,
        _ => BTreeMap::new(),
    };
    map.insert("profile_available".into(), Json::Bool(profile_available));
    map.insert(
        "committed_failure_records".into(),
        committed_failure_records,
    );
    map.insert(
        "available".into(),
        Json::Bool(profile_available || committed_available),
    );
    if profile_available || committed_available {
        map.remove("reason");
    } else if !map.contains_key("reason") {
        map.insert(
            "reason".into(),
            Json::Str(
                "no persisted profile outcomes and no committed failure record mentions this target"
                    .to_string(),
            ),
        );
    }
    if !profile_available {
        map.entry("error_counts".into())
            .or_insert_with(|| Json::Obj(BTreeMap::new()));
    }
    Json::Obj(map)
}

pub fn build_plan(opts: &VerifyOptions, input: &str) -> Result<Json, StructuredError> {
    let target = detect_target(&opts.repo_root, input, opts.kind.as_deref())?;
    let spec = spec_json(opts, &target);
    let digest = sha256::hex(json::encode(&spec).as_bytes());
    let store = RunStore::new(&opts.state_dir);
    let profiles = ProfileStore::load(&store.profiles_path()).unwrap_or_default();
    let target_class = target.kind.target_class();
    let profile_present = profiles.profile("verify", target_class).is_some();

    let mut phases = Vec::new();
    match target.kind {
        TargetKind::Certificate => {
            for stage in Stage::ALL {
                let mut item = BTreeMap::new();
                item.insert("stage".into(), Json::Str(stage.name().to_string()));
                item.insert(
                    "phase".into(),
                    Json::Str(stage_phase(stage).as_str().to_string()),
                );
                item.insert("measure".into(), Json::Str(stage.measurement().to_string()));
                phases.push(Json::Obj(item));
            }
        }
        TargetKind::Claim => {
            if let Some(claim) = &target.claim {
                for role in &claim.required {
                    let mut item = BTreeMap::new();
                    item.insert(
                        "phase".into(),
                        Json::Str(Phase::DischargeObligations.as_str().to_string()),
                    );
                    item.insert("obligation_id".into(), Json::Str(role.role.clone()));
                    item.insert("kind".into(), Json::Str(role.kind.clone()));
                    item.insert("path".into(), Json::Str(role.path.clone()));
                    phases.push(Json::Obj(item));
                }
            }
        }
        TargetKind::Task => {
            for dep in &target.dependencies {
                let mut item = BTreeMap::new();
                item.insert(
                    "phase".into(),
                    Json::Str(Phase::ResolveDependencies.as_str().to_string()),
                );
                item.insert("obligation_id".into(), Json::Str(dep.role.clone()));
                item.insert("path".into(), Json::Str(dep.path.clone()));
                item.insert("exists".into(), Json::Bool(dep.exists));
                phases.push(Json::Obj(item));
            }
        }
        TargetKind::EvidenceBundle => {
            let mut item = BTreeMap::new();
            item.insert(
                "phase".into(),
                Json::Str(Phase::ResolveDependencies.as_str().to_string()),
            );
            item.insert(
                "detail".into(),
                Json::Str("verify manifest member files and digests".to_string()),
            );
            phases.push(Json::Obj(item));
        }
    }

    let mut expected_phases: Vec<String> = Vec::new();
    for phase in &phases {
        if let Some(name) = phase.get("phase").and_then(Json::as_str) {
            if !expected_phases.iter().any(|existing| existing == name) {
                expected_phases.push(name.to_string());
            }
        }
    }
    let phase_refs: Vec<&str> = expected_phases.iter().map(String::as_str).collect();
    let prediction = profiles.predict_plan(
        "verify",
        target_class,
        target.input_bytes,
        &phase_refs,
        opts.timeout_ms,
        opts.memory_limit_bytes,
        opts.cpu_limit_ms,
    );
    let estimate = prediction.estimate.clone();
    let multi_phase_estimate = profiles.estimate_phase_plan(
        "verify",
        target_class,
        target.input_bytes,
        &prediction.phase_costs,
    );
    let multi_phase_json = multi_phase_estimate.to_json();

    // Critical-path path specification: use per-dependency history when every
    // obligation/dependency step has recorded dependency durations; otherwise
    // use the recorded per-phase history for the ordered phases. Parallelism is
    // honestly bounded at the single native verification worker (--jobs > 1 is
    // refused).
    let mut unique_phase_specs: Vec<PathSegmentSpec> = Vec::new();
    for phase_name in &expected_phases {
        unique_phase_specs.push(PathSegmentSpec {
            id: phase_name.clone(),
            phase: Some(phase_name.clone()),
            dependency: None,
        });
    }
    let mut dependency_specs: Vec<PathSegmentSpec> = Vec::new();
    for item in &phases {
        let phase_name = item.get("phase").and_then(Json::as_str);
        let dependency_id = item.get("obligation_id").and_then(Json::as_str);
        if let (Some(phase_name), Some(dependency_id)) = (phase_name, dependency_id) {
            if !dependency_specs.iter().any(|spec| spec.id == dependency_id) {
                dependency_specs.push(PathSegmentSpec {
                    id: dependency_id.to_string(),
                    phase: Some(phase_name.to_string()),
                    dependency: Some(dependency_id.to_string()),
                });
            }
        }
    }
    let dependency_keys: Vec<&str> = dependency_specs
        .iter()
        .filter_map(|spec| spec.dependency.as_deref())
        .collect();
    let path_specs = if !dependency_specs.is_empty()
        && profiles.has_dependency_history("verify", target_class, &dependency_keys)
    {
        dependency_specs
    } else {
        unique_phase_specs
    };
    let parallelism = 1u64;
    let permitted_jobs = 1u64;
    let critical_path = profiles.predict_critical_path(
        "verify",
        target_class,
        target.input_bytes,
        &path_specs,
        parallelism,
        permitted_jobs,
    );

    // Deterministic ETA-change explanation against the immediately prior
    // profile-history state (history without the deterministically latest
    // sample). No prior state or unavailable current/prior point yields an
    // explicit unavailable object with a reason.
    let current_snapshot = profiles.eta_snapshot(
        "verify",
        target_class,
        &prediction,
        &critical_path,
        parallelism,
        permitted_jobs,
        opts.timeout_ms,
        opts.memory_limit_bytes,
        opts.cpu_limit_ms,
        "current_profile_history",
    );
    let prior_snapshot = profiles
        .prior_store_without_latest("verify", target_class)
        .map(|prior_store| {
            let prior_prediction = prior_store.predict_plan(
                "verify",
                target_class,
                target.input_bytes,
                &phase_refs,
                opts.timeout_ms,
                opts.memory_limit_bytes,
                opts.cpu_limit_ms,
            );
            let prior_critical_path = prior_store.predict_critical_path(
                "verify",
                target_class,
                target.input_bytes,
                &path_specs,
                parallelism,
                permitted_jobs,
            );
            prior_store.eta_snapshot(
                "verify",
                target_class,
                &prior_prediction,
                &prior_critical_path,
                parallelism,
                permitted_jobs,
                opts.timeout_ms,
                opts.memory_limit_bytes,
                opts.cpu_limit_ms,
                "profile_history_excluding_latest_sample",
            )
        });
    let eta_change = explain_eta_change(prior_snapshot.as_ref(), &current_snapshot);

    // Dependency summary: real counts over the detected dependency list; a
    // dependency is reusable only when present and its digest matches when an
    // expected digest is recorded.
    let mut dependency_items = Vec::new();
    let mut available_count = 0u64;
    let mut missing_count = 0u64;
    let mut stale_count = 0u64;
    let mut remaining_count = 0u64;
    let mut most_expensive_remaining: Option<(u64, Json)> = None;
    let mut remaining_dependencies: Vec<RemainingDependency> = Vec::new();
    let mut largest_overall: Option<(u64, String, String)> = None;
    for dep in &target.dependencies {
        let digest_matches = match (&dep.expected_sha256, &dep.actual_sha256) {
            (Some(expected), Some(actual)) => expected == actual,
            _ => true,
        };
        let reusable = dep.exists && digest_matches;
        if reusable {
            available_count += 1;
        }
        if !dep.exists {
            missing_count += 1;
        } else if !digest_matches {
            stale_count += 1;
        }
        if let Some(bytes) = dep.bytes {
            if largest_overall
                .as_ref()
                .is_none_or(|(best, _, _)| bytes > *best)
            {
                largest_overall = Some((bytes, dep.path.clone(), dep.role.clone()));
            }
        }
        if !reusable {
            remaining_count += 1;
            let bytes = dep.bytes.unwrap_or(0);
            let candidate = Json::object([
                ("path", Json::Str(dep.path.clone())),
                ("role", Json::Str(dep.role.clone())),
                ("exists", Json::Bool(dep.exists)),
                (
                    "bytes",
                    dep.bytes.map(|n| Json::Num(n as f64)).unwrap_or(Json::Null),
                ),
                (
                    "expected_sha256",
                    dep.expected_sha256
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                (
                    "actual_sha256",
                    dep.actual_sha256
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                (
                    "reason",
                    Json::Str(if !dep.exists {
                        "dependency is missing".to_string()
                    } else {
                        "dependency digest does not match its expected digest".to_string()
                    }),
                ),
            ]);
            if most_expensive_remaining
                .as_ref()
                .is_none_or(|(best, _)| bytes > *best)
            {
                most_expensive_remaining = Some((bytes, candidate));
            }
            remaining_dependencies.push(RemainingDependency {
                path: dep.path.clone(),
                role: dep.role.clone(),
                exists: dep.exists,
                bytes: dep.bytes,
                reason: if !dep.exists {
                    "dependency is missing".to_string()
                } else {
                    "dependency digest does not match its expected digest".to_string()
                },
            });
        }
        dependency_items.push(dep.to_json());
    }

    let task_row = if target.kind == TargetKind::Task {
        coverage::load_rows(&opts.repo_root)
            .ok()
            .and_then(|rows| rows.into_iter().find(|row| row.task == target.target))
    } else {
        None
    };
    let new_constructions: u64 = match target.kind {
        TargetKind::Certificate | TargetKind::EvidenceBundle => 0,
        TargetKind::Claim => target
            .dependencies
            .iter()
            .filter(|dep| dep.role != "target")
            .filter(|dep| {
                !dep.exists
                    || matches!(
                        (&dep.expected_sha256, &dep.actual_sha256),
                        (Some(expected), Some(actual)) if expected != actual
                    )
            })
            .count() as u64,
        TargetKind::Task => match &task_row {
            Some(row) if row.status == "official_accepted" => 0,
            Some(_) => 1,
            None => 0,
        },
    };
    let existing_evidence_available = match target.kind {
        TargetKind::Certificate | TargetKind::EvidenceBundle => target
            .dependencies
            .iter()
            .any(|dep| dep.role == "target" && dep.exists),
        TargetKind::Claim => {
            target
                .claim
                .as_ref()
                .is_some_and(|claim| !claim.required.is_empty())
                && target
                    .dependencies
                    .iter()
                    .filter(|dep| dep.role != "target")
                    .all(|dep| {
                        dep.exists
                            && match (&dep.expected_sha256, &dep.actual_sha256) {
                                (Some(expected), Some(actual)) => expected == actual,
                                _ => true,
                            }
                    })
        }
        TargetKind::Task => target
            .dependencies
            .iter()
            .any(|dep| dep.path == "research/axis-a/coverage.csv" && dep.exists),
    };
    let independent_checker_available = true;
    let checker_note = match target.kind {
        TargetKind::Certificate => {
            "native independent checker crate::native::check / crate::native::lrat::check via refcheck"
        }
        TargetKind::Claim => "native claim assessment (crate::tools::claim; all seven role kinds native)",
        TargetKind::Task => {
            "task summary reads the committed coverage ledger; it does not re-execute the certificate checker"
        }
        TargetKind::EvidenceBundle => "native evidence-bundle integrity checker (crate::tools::verify)",
    };
    let construction_method = execution_plan::construction_method_json(
        &opts.repo_root,
        target.kind.as_str(),
        &target.target,
    );
    let construction_throughput = execution_plan::construction_throughput_json(
        &opts.repo_root,
        target.kind.as_str(),
        &target.target,
    );
    let committed_failure_records = execution_plan::committed_failure_records_json(
        &opts.repo_root,
        target.kind.as_str(),
        &target.target,
    );

    let estimator_json = estimate.to_json();
    let dominant_dependency = profiles.dominant_remaining_dependency_json(
        "verify",
        target_class,
        target.input_bytes,
        &remaining_dependencies,
        &critical_path,
    );
    let duration_json = Json::object([
        ("available", Json::Bool(estimate.point_ms.is_some())),
        (
            "total",
            estimate.point_ms.map(Json::Num).unwrap_or(Json::Null),
        ),
        (
            "remaining",
            prediction.remaining_ms.map(Json::Num).unwrap_or(Json::Null),
        ),
        (
            "total_ms",
            estimate.point_ms.map(Json::Num).unwrap_or(Json::Null),
        ),
        (
            "remaining_ms",
            prediction.remaining_ms.map(Json::Num).unwrap_or(Json::Null),
        ),
        (
            "lower_ms",
            estimate.lower_ms.map(Json::Num).unwrap_or(Json::Null),
        ),
        (
            "upper_ms",
            estimate.upper_ms.map(Json::Num).unwrap_or(Json::Null),
        ),
        (
            "confidence",
            Json::Str(estimate.confidence.as_str().to_string()),
        ),
        ("basis", Json::Str(estimate.basis.clone())),
        (
            "note",
            estimate.note.clone().map(Json::Str).unwrap_or(Json::Null),
        ),
        ("sample_count", Json::Num(estimate.sample_count as f64)),
        (
            "history_samples",
            Json::Num(estimate.history_samples as f64),
        ),
        ("successes", Json::Num(estimate.successes as f64)),
        ("failures", Json::Num(estimate.failures as f64)),
        ("interrupted", Json::Num(estimate.interrupted as f64)),
        (
            "resource_exhausted",
            Json::Num(estimate.resource_exhausted as f64),
        ),
        (
            "resource_exhausted_rate",
            estimate
                .resource_exhausted_rate
                .map(Json::Num)
                .unwrap_or(Json::Null),
        ),
        (
            "remaining_basis",
            Json::Str(
                "pre-execution plan: 0 phases completed, so remaining equals the predicted total"
                    .to_string(),
            ),
        ),
        (
            "method",
            Json::Str(
                "total/remaining are the whole-run historical empirical estimate; critical_path_eta combines per-phase or per-dependency profile history along the serial critical path with bounded parallelism=1 and propagated quantile uncertainty"
                    .to_string(),
            ),
        ),
        ("parallelism", critical_path.parallelism_json()),
        ("critical_path_eta", critical_path.to_json()),
    ]);
    let mut memory_json = prediction.peak_memory.to_json();
    if let Some(map) = memory_json.as_obj_mut() {
        map.insert(
            "budget".into(),
            Json::object([
                (
                    "configured",
                    Json::Bool(prediction.budget_exceed.memory.configured),
                ),
                (
                    "limit_bytes",
                    prediction
                        .budget_exceed
                        .memory
                        .configured_value
                        .map(|n| Json::Num(n as f64))
                        .unwrap_or(Json::Null),
                ),
                (
                    "available",
                    Json::Bool(prediction.budget_exceed.memory.available),
                ),
                (
                    "exceed_likelihood",
                    prediction
                        .budget_exceed
                        .memory
                        .exceed_likelihood
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "basis",
                    Json::Str(prediction.budget_exceed.memory.basis.clone()),
                ),
                (
                    "combined_budget_exceed_available",
                    Json::Bool(prediction.budget_exceed.available),
                ),
                (
                    "combined_budget_exceed_probability",
                    prediction
                        .budget_exceed
                        .probability
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "combined_method",
                    Json::Str(prediction.budget_exceed.method.clone()),
                ),
            ]),
        );
    }

    let mut budget_likelihood = prediction.budget_exceed.to_json();
    if let Json::Obj(map) = &mut budget_likelihood {
        map.insert(
            "configured_budgets".to_string(),
            Json::object([
                (
                    "timeout_ms",
                    opts.timeout_ms
                        .map(|n| Json::Num(n as f64))
                        .unwrap_or(Json::Null),
                ),
                (
                    "memory_limit_bytes",
                    opts.memory_limit_bytes
                        .map(|n| Json::Num(n as f64))
                        .unwrap_or(Json::Null),
                ),
                (
                    "cpu_limit_ms",
                    opts.cpu_limit_ms
                        .map(|n| Json::Num(n as f64))
                        .unwrap_or(Json::Null),
                ),
            ]),
        );
    }

    let phase_cost_items: Vec<Json> = prediction
        .phase_costs
        .iter()
        .map(|cost| cost.to_json())
        .collect();
    let any_phase_cost = prediction.phase_costs.iter().any(|cost| cost.available);
    let per_phase_cost = Json::object([
        ("available", Json::Bool(any_phase_cost)),
        ("phases", Json::Arr(phase_cost_items)),
        (
            "basis",
            Json::Str(if any_phase_cost {
                "median elapsed_ms per phase from recorded profile samples; share = phase median / sum of available phase medians"
                    .to_string()
            } else {
                "no historical per-phase timing is recorded; per-phase values are withheld"
                    .to_string()
            }),
        ),
        (
            "reason",
            if any_phase_cost {
                Json::Null
            } else {
                Json::Str(
                    "profile history has no phase_durations_ms measurements for this operation/target class"
                        .to_string(),
                )
            },
        ),
    ]);

    let cache_profile_observed = prediction.cache_benefit.sample_count > 0;
    let cache_source = if cache_profile_observed {
        "profile_cache_observations"
    } else if prediction.cache_benefit.available {
        "engine_cache_policy"
    } else {
        "none"
    };
    let cache_availability = Json::object([
        ("available", Json::Bool(prediction.cache_benefit.available)),
        ("source", Json::Str(cache_source.to_string())),
        ("profile_observed", Json::Bool(cache_profile_observed)),
        (
            "sample_count",
            Json::Num(prediction.cache_benefit.sample_count as f64),
        ),
        (
            "existing_evidence_available",
            Json::Bool(existing_evidence_available),
        ),
        (
            "expected_hit_rate",
            prediction
                .cache_benefit
                .expected_hit_rate
                .map(Json::Num)
                .unwrap_or(Json::Null),
        ),
        (
            "expected_saved_ms",
            prediction
                .cache_benefit
                .expected_saved_ms
                .map(Json::Num)
                .unwrap_or(Json::Null),
        ),
        (
            "confidence",
            Json::Str(prediction.cache_benefit.confidence.as_str().to_string()),
        ),
        (
            "policy_derived",
            Json::Bool(!cache_profile_observed && prediction.cache_benefit.available),
        ),
        ("basis", Json::Str(prediction.cache_benefit.basis.clone())),
        (
            "note",
            prediction
                .cache_benefit
                .note
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        ),
    ]);
    let signals = Json::object([
        (
            "dependency_graph",
            Json::object([
                ("available", Json::Bool(!target.dependencies.is_empty())),
                ("nodes", Json::Num(target.dependencies.len() as f64)),
                (
                    "edges",
                    Json::Num(
                        target
                            .claim
                            .as_ref()
                            .map(|claim| claim.chain.len().saturating_sub(1) as f64)
                            .unwrap_or(0.0),
                    ),
                ),
                (
                    "edges_basis",
                    Json::Str(
                        "claim chain transitions (chain length - 1); other target kinds have no explicit edge list"
                            .to_string(),
                    ),
                ),
                (
                    "critical_path_durations_available",
                    Json::Bool(critical_path.available),
                ),
                (
                    "critical_path_point_ms",
                    critical_path
                        .point_ms
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "critical_path_lower_ms",
                    critical_path
                        .lower_ms
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "critical_path_upper_ms",
                    critical_path
                        .upper_ms
                        .map(Json::Num)
                        .unwrap_or(Json::Null),
                ),
                (
                    "critical_path_confidence",
                    Json::Str(critical_path.confidence.as_str().to_string()),
                ),
                (
                    "critical_path_segments",
                    Json::Num(critical_path.segments.len() as f64),
                ),
                (
                    "critical_path_segment_ids",
                    Json::Arr(
                        critical_path
                            .segments
                            .iter()
                            .map(|segment| Json::Str(segment.id.clone()))
                            .collect(),
                    ),
                ),
                (
                    "critical_path_calibration_factor",
                    Json::Num(critical_path.calibration_factor),
                ),
                ("parallelism", critical_path.parallelism_json()),
                (
                    "reason",
                    Json::Str(match &critical_path.reason {
                        Some(reason) => reason.clone(),
                        None => format!(
                            "critical-path durations derived from persisted profile history; {}",
                            critical_path.basis
                        ),
                    }),
                ),
            ]),
        ),
        (
            "parallelism",
            Json::object([
                ("available", Json::Bool(true)),
                ("workers", Json::Num(critical_path.parallelism as f64)),
                (
                    "permitted_jobs",
                    Json::Num(critical_path.permitted_jobs as f64),
                ),
                ("bounded", Json::Bool(true)),
                (
                    "basis",
                    Json::Str(critical_path.parallelism_basis.clone()),
                ),
            ]),
        ),
        ("construction_throughput", construction_throughput),
        ("cache_availability", cache_availability),
        (
            "resource_contention",
            Json::object([
                ("available", Json::Bool(false)),
                ("value", Json::Null),
                ("deterministic_plan", Json::Bool(true)),
                ("live_sampled", Json::Bool(false)),
                (
                    "reason",
                    Json::Str(
                        "live host contention is not sampled: the pre-execution plan is a deterministic pure function of inputs and persisted profiles, so wall-clock host load is excluded by design"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "search_space_evolution",
            Json::object([
                ("available", Json::Bool(false)),
                ("value", Json::Null),
                ("engine_exposes_state", Json::Bool(false)),
                (
                    "reason",
                    Json::Str(
                        "the native certificate checker exposes no search-space state (consistent with the execution-event telemetry)"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "prior_obstruction_pattern",
            prior_obstruction_pattern_json(
                &profiles,
                "verify",
                target_class,
                committed_failure_records,
            ),
        ),
        (
            "new_constructions",
            Json::object([
                ("available", Json::Bool(true)),
                ("count", Json::Num(new_constructions as f64)),
                (
                    "basis",
                    Json::Str(match target.kind {
                        TargetKind::Certificate | TargetKind::EvidenceBundle => {
                            "verification only; no new proof construction is performed".to_string()
                        }
                        TargetKind::Claim => {
                            "count of required claim roles that are missing or digest-mismatched and would need new/regenerated evidence"
                                .to_string()
                        }
                        TargetKind::Task => match &task_row {
                            Some(row) if row.status == "official_accepted" => {
                                format!("coverage ledger status {} requires no new construction", row.status)
                            }
                            Some(row) => format!(
                                "coverage ledger status {} is not official_accepted; one construction is needed to reach acceptance",
                                row.status
                            ),
                            None => "task row absent from coverage ledger".to_string(),
                        },
                    }),
                ),
            ]),
        ),
        (
            "existing_evidence",
            Json::object([
                ("available", Json::Bool(existing_evidence_available)),
                (
                    "role_target_exists",
                    Json::Bool(
                        target
                            .dependencies
                            .iter()
                            .any(|dep| dep.role == "target" && dep.exists),
                    ),
                ),
                ("missing_dependencies", Json::Num(missing_count as f64)),
                ("stale_dependencies", Json::Num(stale_count as f64)),
                (
                    "basis",
                    Json::Str(
                        "detected target/dependency existence and recorded digest comparison; no evidence is assumed"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "independent_checker",
            Json::object([
                ("available", Json::Bool(independent_checker_available)),
                ("name", Json::Str(target.kind.as_str().to_string())),
                ("basis", Json::Str(checker_note.to_string())),
            ]),
        ),
        (
            "largest_dependency_overall",
            match largest_overall {
                Some((bytes, path, role)) => Json::object([
                    ("path", Json::Str(path)),
                    ("role", Json::Str(role)),
                    ("bytes", Json::Num(bytes as f64)),
                ]),
                None => Json::Null,
            },
        ),
        ("construction_method", construction_method),
    ]);

    let calibration = Json::object([
        ("available", Json::Bool(profile_present)),
        ("factor", Json::Num(estimate.calibration_factor)),
        (
            "observations",
            Json::Num(estimate.calibration_observations as f64),
        ),
        (
            "mean_abs_relative_error",
            profiles
                .profile("verify", target_class)
                .and_then(|profile| profile.calibration.mean_abs_relative_error)
                .map(Json::Num)
                .unwrap_or(Json::Null),
        ),
        (
            "outcome_counts",
            profiles.profile_outcomes_json("verify", target_class),
        ),
        ("heldout_evaluation", evaluate_heldout(&profiles)),
    ]);

    let resource_contract = execution_plan::resource_contract_json(
        opts.timeout_ms,
        opts.memory_limit_bytes,
        opts.cpu_limit_ms,
        opts.contract.jobs,
        opts.contract.max_attempts,
    );

    let schema = if opts.plan {
        execution_plan::EXECUTION_PLAN_SCHEMA
    } else {
        PLAN_SCHEMA
    };
    let mut plan = BTreeMap::new();
    plan.insert("schema".into(), Json::Str(schema.to_string()));
    plan.insert("protocol_version".into(), Json::Num(1.0));
    plan.insert("operation".into(), Json::Str("verify".to_string()));
    plan.insert(
        "mode".into(),
        Json::Str(if opts.plan { "plan" } else { "dry-run" }.to_string()),
    );
    plan.insert("dry_run".into(), Json::Bool(true));
    plan.insert("read_only".into(), Json::Bool(true));
    plan.insert("executed".into(), Json::Bool(false));
    plan.insert("target".into(), Json::Str(target.target.clone()));
    plan.insert(
        "target_kind".into(),
        Json::Str(target.kind.as_str().to_string()),
    );
    plan.insert(
        "input_digest".into(),
        Json::Str(target.input_digest.clone()),
    );
    plan.insert("spec_digest".into(), Json::Str(digest));
    plan.insert("spec".into(), spec);
    plan.insert("phases".into(), Json::Arr(phases));
    plan.insert(
        "dependencies".into(),
        Json::object([
            ("available", Json::Bool(true)),
            ("total", Json::Num(target.dependencies.len() as f64)),
            ("available_count", Json::Num(available_count as f64)),
            ("missing", Json::Num(missing_count as f64)),
            ("stale", Json::Num(stale_count as f64)),
            ("expensive_remaining", Json::Num(remaining_count as f64)),
            ("items", Json::Arr(dependency_items)),
            (
                "definition",
                Json::Str(
                    "available_count = present with recorded digest match; expensive_remaining = dependencies still missing or digest-mismatched"
                        .to_string(),
                ),
            ),
        ]),
    );
    plan.insert("estimated_duration".into(), duration_json);
    plan.insert("expected_peak_memory".into(), memory_json);
    plan.insert("budget_exceed_likelihood".into(), budget_likelihood);
    plan.insert("cache_benefit".into(), prediction.cache_benefit.to_json());
    plan.insert(
        "most_expensive_remaining_dependency".into(),
        most_expensive_remaining
            .map(|(_, value)| value)
            .unwrap_or(Json::Null),
    );
    plan.insert("dominant_remaining_dependency".into(), dominant_dependency);
    plan.insert("eta_change".into(), eta_change);
    plan.insert("multi_phase_estimate".into(), multi_phase_json);
    plan.insert(
        "new_constructions".into(),
        Json::Num(new_constructions as f64),
    );
    plan.insert(
        "existing_evidence_available".into(),
        Json::Bool(existing_evidence_available),
    );
    plan.insert(
        "independent_checker_available".into(),
        Json::Bool(independent_checker_available),
    );
    plan.insert("per_phase_cost".into(), per_phase_cost);
    plan.insert("resource_contract".into(), resource_contract);
    plan.insert("signals".into(), signals);
    plan.insert("calibration".into(), calibration);
    plan.insert("estimator".into(), estimator_json);
    let mut budgets = BTreeMap::new();
    budgets.insert(
        "timeout_ms".into(),
        opts.timeout_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    budgets.insert(
        "memory_limit_bytes".into(),
        opts.memory_limit_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    budgets.insert(
        "cpu_limit_ms".into(),
        opts.cpu_limit_ms
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    budgets.insert(
        "jobs".into(),
        Json::Num(opts.contract.jobs.unwrap_or(1) as f64),
    );
    budgets.insert(
        "max_attempts".into(),
        Json::Num(opts.contract.max_attempts.unwrap_or(1) as f64),
    );
    budgets.insert(
        "mechanism".into(),
        Json::Str(
            "cooperative /proc/self/status VmRSS monitoring at 10 Hz; stage/role boundary checks and bounded within-stage checkpoints for CNF/encoding/LRAT/root; \
             no RLIMIT_AS wrapper"
                .to_string(),
        ),
    );
    plan.insert("budgets".into(), Json::Obj(budgets));
    plan.insert(
        "state_dir".into(),
        Json::Str(opts.state_dir.to_string_lossy().into_owned()),
    );
    let mut cache = BTreeMap::new();
    cache.insert("profile_present".into(), Json::Bool(profile_present));
    cache.insert("samples".into(), Json::Num(estimate.sample_count as f64));
    cache.insert(
        "calibration_factor".into(),
        Json::Num(estimate.calibration_factor),
    );
    cache.insert(
        "explanation".into(),
        Json::Str(if profile_present {
            format!(
                "{} historical sample(s) for verify/{}; calibration factor {:.3} ({} observation(s))",
                estimate.sample_count,
                target_class,
                estimate.calibration_factor,
                estimate.calibration_observations
            )
        } else {
            "no local profile history for this target class; estimator is unavailable (no fabricated ETA)"
                .to_string()
        }),
    );
    plan.insert("cache".into(), Json::Obj(cache));
    plan.insert(
        "note".into(),
        Json::Str(if opts.plan {
            "plan: no verification stage was executed and no run journal was created".to_string()
        } else {
            "dry-run: no verification stage was executed and no run journal was created".to_string()
        }),
    );
    Ok(Json::Obj(plan))
}

// ---------------------------------------------------------------------------
// Session / event emission
// ---------------------------------------------------------------------------

struct Session {
    opts: VerifyOptions,
    store: RunStore,
    paths: RunPaths,
    meta: RunMeta,
    sequence: u64,
    queue: BoundedEventQueue,
    telemetry: Telemetry,
    started: Instant,
    last_event_at: Instant,
    last_event_unix_ms: u64,
    last_phase: Phase,
    renderer: SafeRenderer,
    render_options: RenderOptions,
    target_label: String,
    target_kind: String,
    initial_estimate: Option<Estimate>,
    resource_sampler: crate::tools::proc::ResourceSampler,
    stall_announced: bool,
    attribution_phases: BTreeMap<String, Vec<Json>>,
    attribution_source: Option<String>,
    math_current_operation: Option<String>,
    math_why_needed: Option<String>,
    math_latest_achievement: Option<String>,
    math_determinacy: Determinacy,
    math_unavailable_reason: Option<String>,
    math_source: String,
    math_last_meaningful_at: Instant,
    math_last_meaningful_ms: f64,
    math_stall_threshold_ms: Option<u64>,
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    fn new(
        opts: VerifyOptions,
        store: RunStore,
        paths: RunPaths,
        meta: RunMeta,
        sequence: u64,
        renderer: SafeRenderer,
        initial_estimate: Option<Estimate>,
    ) -> Self {
        let render_options = opts.render_options();
        let telemetry = Telemetry::default();
        let mut meta = meta;
        meta.pid = std::process::id();
        meta.status = "running".to_string();
        let now = Instant::now();
        Session {
            opts,
            store,
            paths,
            meta,
            sequence,
            queue: BoundedEventQueue::new(EVENT_QUEUE_CAPACITY),
            telemetry,
            started: now,
            last_event_at: now,
            last_event_unix_ms: now_unix_ms(),
            last_phase: Phase::LoadSemantics,
            renderer,
            render_options,
            target_label: String::new(),
            target_kind: String::new(),
            initial_estimate,
            resource_sampler: crate::tools::proc::ResourceSampler::new(),
            stall_announced: false,
            attribution_phases: BTreeMap::new(),
            attribution_source: None,
            math_current_operation: None,
            math_why_needed: None,
            math_latest_achievement: None,
            math_determinacy: Determinacy::Unavailable,
            math_unavailable_reason: Some("not initialized".to_string()),
            math_source: "verify session".to_string(),
            math_last_meaningful_at: now,
            math_last_meaningful_ms: 0.0,
            math_stall_threshold_ms: None,
        }
    }

    fn set_math_context(
        &mut self,
        operation: Option<&str>,
        why_needed: Option<&str>,
        determinacy: Determinacy,
        source: &str,
    ) {
        self.math_current_operation = operation.map(str::to_string);
        self.math_why_needed = why_needed.map(str::to_string);
        self.math_determinacy = determinacy;
        self.math_unavailable_reason = if determinacy == Determinacy::Unavailable
            && operation.is_none()
            && self.math_latest_achievement.is_none()
        {
            self.math_unavailable_reason.clone()
        } else if operation.is_some() || self.math_latest_achievement.is_some() {
            None
        } else {
            Some("no mathematical operation is exposed for this event".to_string())
        };
        self.math_source = source.to_string();
    }

    fn set_math_unavailable(&mut self, reason: &str, source: &str) {
        self.math_current_operation = None;
        self.math_why_needed = None;
        self.math_determinacy = Determinacy::Unavailable;
        self.math_unavailable_reason = Some(reason.to_string());
        self.math_source = source.to_string();
    }

    fn record_math_achievement(&mut self, achievement: String) {
        self.math_latest_achievement = Some(achievement);
        self.math_last_meaningful_at = Instant::now();
        self.math_last_meaningful_ms = self.elapsed_ms();
    }

    fn current_mathematical_progress(&self, event_kind: &str) -> MathematicalProgress {
        let available =
            self.math_current_operation.is_some() || self.math_latest_achievement.is_some();
        let stopped = event_kind == "stall";
        let now_ms = self.elapsed_ms();
        MathematicalProgress {
            available,
            current_operation: self.math_current_operation.clone(),
            why_needed: self.math_why_needed.clone(),
            latest_achievement: self.math_latest_achievement.clone(),
            determinacy: self.math_determinacy,
            unavailable_reason: if available {
                None
            } else {
                Some(
                    self.math_unavailable_reason
                        .clone()
                        .unwrap_or_else(|| "not recorded".to_string()),
                )
            },
            progress_stopped: stopped,
            time_since_meaningful_progress_ms: if stopped {
                Some(round3((now_ms - self.math_last_meaningful_ms).max(0.0)))
            } else {
                None
            },
            stall_threshold_ms: if stopped {
                self.math_stall_threshold_ms
            } else {
                None
            },
            stall_note: if stopped {
                Some(format!(
                    "no execution event for {:.0} ms; meaningful progress last recorded at {:.3} ms",
                    self.math_stall_threshold_ms.unwrap_or(0),
                    self.math_last_meaningful_ms
                ))
            } else {
                None
            },
            source: self.math_source.clone(),
        }
    }

    fn attribution_phase_durations(&self) -> BTreeMap<String, f64> {
        let mut durations = BTreeMap::new();
        for (phase, entries) in &self.attribution_phases {
            let total: f64 = entries
                .iter()
                .filter_map(|entry| entry.get("elapsed_ms").and_then(Json::as_f64))
                .sum();
            if total > 0.0 {
                durations.insert(phase.clone(), round3(total));
            }
        }
        durations
    }

    fn attribution_dependency_durations(&self) -> BTreeMap<String, f64> {
        let mut durations: BTreeMap<String, f64> = BTreeMap::new();
        for entries in self.attribution_phases.values() {
            for entry in entries {
                let Some(stage) = entry.get("stage").and_then(Json::as_str) else {
                    continue;
                };
                let is_dependency = entry.get("kind").is_some()
                    || entry.get("dependency").and_then(Json::as_bool) == Some(true);
                if !is_dependency {
                    continue;
                }
                if let Some(elapsed) = entry.get("elapsed_ms").and_then(Json::as_f64) {
                    *durations.entry(stage.to_string()).or_insert(0.0) += elapsed;
                }
            }
        }
        for value in durations.values_mut() {
            *value = round3(*value);
        }
        durations
    }

    fn record_attribution_entry(&mut self, phase: Phase, entry: Json, source: &str) {
        self.attribution_phases
            .entry(phase.as_str().to_string())
            .or_default()
            .push(entry);
        self.attribution_source = Some(source.to_string());
    }

    fn elapsed_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    fn live_eta(&self, progress: &Progress) -> Eta {
        let Some(estimate) = &self.initial_estimate else {
            return Eta::unavailable("no historical profile samples; ETA withheld");
        };
        if estimate.lower_ms.is_none() && estimate.upper_ms.is_none() && estimate.point_ms.is_none()
        {
            return Eta::unavailable(estimate.basis.clone());
        }
        let elapsed = self.elapsed_ms();
        let decrement = |value: Option<f64>| value.map(|v| (v - elapsed).max(0.0));
        let (_completed_fraction, basis) = match (progress.completed, progress.total) {
            (Some(done), Some(total)) if total > 0 => (
                done as f64 / total as f64,
                format!("profile estimate less elapsed_ms (progress {done}/{total})"),
            ),
            _ => (0.0, "profile estimate less elapsed_ms".to_string()),
        };
        Eta {
            lower_ms: decrement(estimate.lower_ms),
            upper_ms: decrement(estimate.upper_ms),
            point_ms: decrement(estimate.point_ms),
            confidence: estimate.confidence,
            basis,
        }
    }

    fn current_metrics(&self, extra: BTreeMap<String, Json>) -> BTreeMap<String, Json> {
        let mut metrics = self.telemetry.to_event_metrics();
        for (key, value) in extra {
            metrics.insert(key, value);
        }
        metrics
    }

    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        event: &str,
        phase: Phase,
        obligation_id: Option<String>,
        detail: Option<String>,
        progress: Progress,
        eta: Eta,
        error: Option<crate::tools::execution_event::EventError>,
        extra_metrics: BTreeMap<String, Json>,
    ) -> ExecutionEvent {
        let sequence = self.sequence;
        self.sequence += 1;
        self.telemetry.journal_events = self.sequence;
        self.last_phase = phase;
        self.last_event_at = Instant::now();
        if event != "stall" {
            self.stall_announced = false;
        }
        self.last_event_unix_ms = now_unix_ms();
        let (sample, age_ms) = self.resource_sampler.sample();
        let resources = crate::tools::execution_event::Resources::from_sample(sample, age_ms);
        let math_progress = self.current_mathematical_progress(event);
        let mut metrics = self.current_metrics(extra_metrics);
        metrics.insert("mathematical_progress".to_string(), math_progress.to_json());
        let event_struct = ExecutionEvent {
            schema_version: crate::tools::execution_event::EXECUTION_EVENT_SCHEMA_VERSION,
            event: event.to_string(),
            run_id: self.meta.run_id.clone(),
            correlation_id: self.meta.correlation_id.clone(),
            sequence,
            phase: phase.as_str().to_string(),
            obligation_id,
            target: Some(self.target_label.clone()),
            elapsed_ms: round3(self.elapsed_ms()),
            progress,
            eta,
            resources,
            metrics,
            error,
            detail,
        };
        let write_result = self.store.append_event(&self.paths, &event_struct);
        if let Err(error) = write_result {
            self.renderer
                .on_diagnostic("error", &format!("journal append failed: {error}"));
        }
        self.queue.push(event_struct.clone());
        self.telemetry.event_queue_dropped = self.queue.dropped;
        self.renderer.on_event(&event_struct);
        event_struct
    }

    fn emit_diagnostic(&mut self, code: &str, message: &str, recovery: Option<String>) {
        let progress = Progress::unavailable("diagnostic");
        let eta = Eta::unavailable("diagnostic event");
        let error = crate::tools::execution_event::EventError {
            code: code.to_string(),
            message: message.to_string(),
            recovery,
            retryable: code == "stalled",
        };
        let phase = self.last_phase;
        self.emit(
            "diagnostic",
            phase,
            None,
            Some(message.to_string()),
            progress,
            eta,
            Some(error),
            BTreeMap::new(),
        );
    }

    fn check_stall(&mut self, threshold_ms: u64) {
        if threshold_ms == 0 {
            return;
        }
        let now = self.started.elapsed().as_secs_f64() * 1000.0;
        let last_event_ms = self
            .last_event_at
            .duration_since(self.started)
            .as_secs_f64()
            * 1000.0;
        if !self.stall_announced && now - last_event_ms >= threshold_ms as f64 {
            self.stall_announced = true;
            self.math_stall_threshold_ms = Some(threshold_ms);
            let phase = self.last_phase;
            let progress = Progress::unavailable("stall detection");
            let eta = Eta::unavailable("no event progress");
            let error = crate::tools::execution_event::EventError {
                code: "stalled".to_string(),
                message: format!(
                    "no execution event for {:.0} ms (threshold {} ms)",
                    now - last_event_ms,
                    threshold_ms
                ),
                recovery: Some(
                    "inspect the run journal with `tekmerion runs inspect <run-id>`; check --timeout/--memory-limit budgets or pass --verbose"
                        .to_string(),
                ),
                retryable: true,
            };
            self.emit(
                "stall",
                phase,
                None,
                Some(error.message.clone()),
                progress,
                eta,
                Some(error.clone()),
                BTreeMap::new(),
            );
            self.renderer.on_diagnostic("stall", &error.message);
        }
    }
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn stage_phase(stage: Stage) -> Phase {
    match stage {
        Stage::Read | Stage::Parse => Phase::LoadSemantics,
        Stage::Digests => Phase::ResolveDependencies,
        Stage::Cnf | Stage::Encoding => Phase::ConstructCertificate,
        Stage::LratGrammar | Stage::LratAccept => Phase::DischargeObligations,
        Stage::Root | Stage::Result => Phase::IndependentVerification,
    }
}

fn stage_math(stage: Stage) -> (&'static str, &'static str) {
    match stage {
        Stage::Read => (
            "read certificate bytes",
            "the checker must read the exact certificate bytes before any structural claim",
        ),
        Stage::Parse => (
            "parse certificate structure",
            "the certificate text must decode into a valid proof object",
        ),
        Stage::Digests => (
            "verify blob digests and lengths",
            "declared CNF/LRAT payload identities must match recomputed digests and lengths",
        ),
        Stage::Cnf => (
            "parse CNF formula",
            "the bitblast CNF must parse before proof replay",
        ),
        Stage::Encoding => (
            "re-bitblast encoding and compare",
            "the certificate encoding must match the independently recomputed bitblast",
        ),
        Stage::LratGrammar => (
            "parse and replay LRAT proof",
            "the proof replay must accept every LRAT step",
        ),
        Stage::LratAccept => (
            "accept LRAT logical verdict",
            "the replayed proof determines the logical check outcome",
        ),
        Stage::Root => (
            "check root theorem step",
            "the root step must be one of the checked bitblast steps",
        ),
        Stage::Result => (
            "compute proposition digest",
            "the checked proposition and its digest are the final evidence",
        ),
    }
}

fn truncate_math(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|ch| if ch == '\n' || ch == '\r' { ' ' } else { ch })
        .collect();
    if flat.chars().count() <= 120 {
        flat
    } else {
        let mut out: String = flat.chars().take(117).collect();
        out.push_str("...");
        out
    }
}

fn initialize_math_context(session: &mut Session, target: &DetectedTarget, resumed: bool) {
    match target.kind {
        TargetKind::Certificate => session.set_math_context(
            Some(if resumed {
                "resume certificate verification"
            } else {
                "initialize certificate verification"
            }),
            Some(if resumed {
                "continue the recorded certificate run with a finite nine-stage checker plan"
            } else {
                "establish the target and the finite nine-stage native checker plan"
            }),
            Determinacy::Determinate,
            "verify session plan (refcheck::diagnose_with_control 9-stage checker)",
        ),
        TargetKind::Claim => {
            let total = target
                .claim
                .as_ref()
                .map(|claim| claim.required.len())
                .unwrap_or(0);
            if total > 0 {
                session.set_math_context(
                    Some(if resumed {
                        "resume claim verification"
                    } else {
                        "initialize claim verification"
                    }),
                    Some("validate every required evidence role for the declared claim transition"),
                    Determinacy::Determinate,
                    "claim required-role obligations",
                );
            } else {
                session.set_math_unavailable(
                    "claim target exposes no required roles to validate",
                    "claim required-role obligations",
                );
            }
        }
        TargetKind::Task => session.set_math_unavailable(
            "task metadata summary reads committed records and discharges no proof obligations",
            "verify target kind task",
        ),
        TargetKind::EvidenceBundle => session.set_math_context(
            Some(if resumed {
                "resume evidence bundle integrity check"
            } else {
                "initialize evidence bundle integrity check"
            }),
            Some("bundle member digests must be verified before evidence can be reused"),
            Determinacy::Determinate,
            "native evidence bundle integrity check",
        ),
    }
}

// ---------------------------------------------------------------------------
// Worker
// ---------------------------------------------------------------------------

fn matches_pause(pause_after: &Option<String>, names: &[&str]) -> bool {
    let Some(target) = pause_after else {
        return false;
    };
    let target = target.trim();
    if target.is_empty() {
        return false;
    }
    names.iter().any(|name| name.eq_ignore_ascii_case(target))
}

struct WorkerConfig {
    target: DetectedTarget,
    opts: VerifyOptions,
    control: Arc<Control>,
    tx: mpsc::Sender<WorkerMsg>,
    resume_cache: BTreeMap<String, RoleResult>,
}

fn spawn_worker(config: WorkerConfig) -> thread::JoinHandle<()> {
    thread::Builder::new()
        .name("tekmerion-verify-worker".to_string())
        .spawn(move || {
            let WorkerConfig {
                target,
                opts,
                control,
                tx,
                resume_cache,
            } = config;
            let delay = opts.injected_delay_ms.unwrap_or(0);
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match target.kind {
                    TargetKind::Certificate => {
                        run_certificate_worker(&target, &opts, &control, &tx, delay)
                    }
                    TargetKind::Claim => {
                        run_claim_worker(&target, &opts, &control, &tx, delay, &resume_cache)
                    }
                    TargetKind::Task => run_task_worker(&target, &opts, &control, &tx, delay),
                    TargetKind::EvidenceBundle => {
                        run_bundle_worker(&target, &opts, &control, &tx, delay)
                    }
                }));
            if result.is_err() {
                let _ = tx.send(WorkerMsg::Failed("worker panicked".to_string()));
            }
        })
        .expect("spawn worker thread")
}

fn run_certificate_worker(
    target: &DetectedTarget,
    opts: &VerifyOptions,
    control: &Arc<Control>,
    tx: &mpsc::Sender<WorkerMsg>,
    delay_ms: u64,
) {
    let Some(path) = &target.path else {
        let _ = tx.send(WorkerMsg::Failed(
            "certificate target has no path".to_string(),
        ));
        return;
    };
    let report = refcheck::diagnose_with_control_and_cancel(
        path,
        |stage_result| {
            let _ = tx.send(WorkerMsg::CertStage(stage_result.clone()));
            if delay_ms > 0 {
                // Test fault-injection hook: a deliberate delay between actual
                // stages so timeout/interrupt/stall paths can be exercised.
                thread::sleep(Duration::from_millis(delay_ms));
            }
            let phase = stage_phase(stage_result.stage);
            if matches_pause(
                &opts.pause_after,
                &[stage_result.stage.name(), phase.as_str(), "phase"],
            ) {
                control.cancel("paused");
                return false;
            }
            !control.cancelled()
        },
        || control.cancelled(),
    );
    let _ = tx.send(WorkerMsg::Done(WorkerOutcome::Certificate(report)));
}

fn cached_role_still_valid(
    role: &crate::tools::claim::ClaimRole,
    repo_root: &Path,
    cached: &RoleResult,
) -> bool {
    if cached.expected_sha256 != role.sha256 {
        return false;
    }
    if let Ok(path) = crate::tools::claim::resolve_confined(repo_root, &role.path) {
        if let Ok(bytes) = fs::read(&path) {
            return sha256::hex(&bytes) == role.sha256;
        }
    }
    false
}

fn run_claim_worker(
    target: &DetectedTarget,
    opts: &VerifyOptions,
    control: &Arc<Control>,
    tx: &mpsc::Sender<WorkerMsg>,
    delay_ms: u64,
    resume_cache: &BTreeMap<String, RoleResult>,
) {
    let Some(claim) = target.claim.clone() else {
        let _ = tx.send(WorkerMsg::Failed(
            "claim target has no loaded claim".to_string(),
        ));
        return;
    };
    let total = claim.required.len();
    let mut results = Vec::new();
    for (index, role) in claim.required.iter().enumerate() {
        if control.cancelled() {
            break;
        }
        let mut from_cache = false;
        let started = Instant::now();
        let result = if let Some(cached) = resume_cache.get(&role.role) {
            if cached_role_still_valid(role, &opts.repo_root, cached) {
                from_cache = true;
                cached.clone()
            } else {
                validate_claim_role(&claim, role, &opts.repo_root)
            }
        } else {
            validate_claim_role(&claim, role, &opts.repo_root)
        };
        let role_elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        let _ = tx.send(WorkerMsg::ClaimRole {
            index,
            total,
            result: result.clone(),
            from_cache,
            elapsed_ms: role_elapsed_ms,
        });
        results.push(result);
        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
        if matches_pause(
            &opts.pause_after,
            &[
                role.role.as_str(),
                Phase::DischargeObligations.as_str(),
                "phase",
            ],
        ) {
            control.cancel("paused");
            break;
        }
        if control.cancelled() {
            break;
        }
    }
    let _ = tx.send(WorkerMsg::Done(WorkerOutcome::Claim { claim, results }));
}

fn run_task_worker(
    target: &DetectedTarget,
    opts: &VerifyOptions,
    control: &Arc<Control>,
    tx: &mpsc::Sender<WorkerMsg>,
    delay_ms: u64,
) {
    let phases: [(&str, &str); 5] = [
        (
            "read-coverage-row",
            "read the coverage ledger row for this task",
        ),
        ("read-artifact-binding", "read the artifact binding row"),
        ("scan-evidence-bundles", "scan evidence bundle manifests"),
        ("scan-construction-records", "scan construction records"),
        (
            "scan-claims-and-failures",
            "scan claims and failure-store events",
        ),
    ];
    let total = phases.len() as u64;
    let mut completed = 0u64;
    let mut last_mark = Instant::now();
    // The summary function performs the real reads; phase notes are emitted
    // around each actual data-source step inside task_summary. Elapsed time is
    // measured between real step callbacks.
    let summary = task_summary_with_observer(
        &opts.repo_root,
        &target.target,
        &mut |step_index, detail, mut extra| {
            completed = step_index as u64;
            let now = Instant::now();
            let elapsed_ms = now.duration_since(last_mark).as_secs_f64() * 1000.0;
            last_mark = now;
            extra.insert("elapsed_ms".to_string(), Json::Num(round3(elapsed_ms)));
            let _ = tx.send(WorkerMsg::PhaseNote {
                phase: if step_index <= 1 {
                    Phase::LoadSemantics
                } else {
                    Phase::ResolveDependencies
                },
                event: "phase.completed".to_string(),
                detail: detail.to_string(),
                obligation_id: Some(phases[step_index].0.to_string()),
                progress: Progress::measured(completed, total, "data-source", "task-summary"),
                extra_metrics: extra,
            });
            if delay_ms > 0 {
                thread::sleep(Duration::from_millis(delay_ms));
            }
            !control.cancelled()
        },
    );
    match summary {
        Ok(value) => {
            let _ = tx.send(WorkerMsg::Done(WorkerOutcome::Task(value)));
        }
        Err(error) => {
            let _ = tx.send(WorkerMsg::Failed(error));
        }
    }
}

fn run_bundle_worker(
    target: &DetectedTarget,
    opts: &VerifyOptions,
    control: &Arc<Control>,
    tx: &mpsc::Sender<WorkerMsg>,
    delay_ms: u64,
) {
    let Some(path) = &target.path else {
        let _ = tx.send(WorkerMsg::Failed("bundle target has no path".to_string()));
        return;
    };
    let started = Instant::now();
    let check = check_evidence_bundle(opts.repo_root.as_path(), path);
    let bundle_elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let _ = tx.send(WorkerMsg::PhaseNote {
        phase: Phase::ResolveDependencies,
        event: "phase.completed".to_string(),
        detail: check
            .get("summary")
            .and_then(Json::as_str)
            .unwrap_or("bundle check completed")
            .to_string(),
        obligation_id: Some("bundle-members".to_string()),
        progress: Progress::measured(1, 1, "bundle-check", "native-bundle-integrity"),
        extra_metrics: {
            let mut metrics = BTreeMap::new();
            metrics.insert("bundle_check".to_string(), check.clone());
            metrics.insert(
                "elapsed_ms".to_string(),
                Json::Num(round3(bundle_elapsed_ms)),
            );
            metrics
        },
    });
    if delay_ms > 0 {
        thread::sleep(Duration::from_millis(delay_ms));
    }
    if control.cancelled() {
        return;
    }
    let _ = tx.send(WorkerMsg::Done(WorkerOutcome::EvidenceBundle(check)));
}

// ---------------------------------------------------------------------------
// Task summary
// ---------------------------------------------------------------------------

pub fn task_summary_json(repo: &Path, task: &str) -> Result<Json, String> {
    task_summary_with_observer(repo, task, &mut |_, _, _| true)
}

fn task_summary_with_observer<F>(repo: &Path, task: &str, observer: &mut F) -> Result<Json, String>
where
    F: FnMut(usize, &str, BTreeMap<String, Json>) -> bool,
{
    let rows = coverage::load_rows(repo)?;
    let row = rows
        .iter()
        .find(|row| row.task == task)
        .ok_or_else(|| format!("task-not-found:{task}"))?;
    let mut row_json = row.to_json();
    if !observer(
        0,
        &format!("coverage row found: status={}", row.status),
        BTreeMap::new(),
    ) {
        // still return partial? observer cancel is handled by caller via control
    }

    // 2. artifact binding
    let bindings_path = repo.join("research/axis-a/artifact-bindings.csv");
    let binding = fs::read_to_string(&bindings_path)
        .ok()
        .and_then(|text| coverage::parse_csv(&text).ok())
        .and_then(|table| {
            let header = table.first()?.clone();
            let task_col = header.iter().position(|c| c == "task")?;
            table
                .iter()
                .skip(1)
                .find(|cells| cells.get(task_col).map(String::as_str) == Some(task))
                .map(|cells| {
                    let mut map = BTreeMap::new();
                    for (index, name) in header.iter().enumerate() {
                        map.insert(
                            name.clone(),
                            Json::Str(cells.get(index).cloned().unwrap_or_default()),
                        );
                    }
                    Json::Obj(map)
                })
        });
    let mut bind_metrics = BTreeMap::new();
    if let Some(binding) = &binding {
        bind_metrics.insert("artifact_binding".to_string(), binding.clone());
    }
    let _ = observer(
        1,
        if binding.is_some() {
            "artifact binding row found"
        } else {
            "artifact binding row absent"
        },
        bind_metrics,
    );

    // 3. evidence bundles
    let mut bundles = Vec::new();
    let evidence_dir = repo.join("research/evidence");
    if let Ok(entries) = fs::read_dir(&evidence_dir) {
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            let manifest_path = dir.join("MANIFEST.json");
            if let Ok(bytes) = fs::read(&manifest_path) {
                if let Ok(value) = json::parse(&bytes) {
                    if value.get("task").and_then(Json::as_str) == Some(task) {
                        let mut item = BTreeMap::new();
                        item.insert(
                            "manifest_path".into(),
                            Json::Str(relative_display(repo, &manifest_path)),
                        );
                        item.insert("manifest_sha256".into(), Json::Str(sha256::hex(&bytes)));
                        if let Some(verdict) = value.get("verdict") {
                            item.insert("verdict".into(), verdict.clone());
                        }
                        if let Some(Json::Arr(files)) = value.get("files") {
                            item.insert("file_count".into(), Json::Num(files.len() as f64));
                        }
                        bundles.push(Json::Obj(item));
                    }
                }
            }
        }
    }
    let _ = observer(
        2,
        &format!("evidence bundle manifests matching task: {}", bundles.len()),
        {
            let mut metrics = BTreeMap::new();
            metrics.insert("evidence_bundles".into(), Json::Arr(bundles.clone()));
            metrics
        },
    );

    // 4. construction records
    let mut constructions = Vec::new();
    let construction_dir = repo.join("research/axis-a/construction-records");
    if let Ok(entries) = fs::read_dir(&construction_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(".json") && name != "schema.json")
            })
            .collect();
        files.sort();
        for path in files {
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(value) = json::parse(&bytes) {
                    if value.get("task").and_then(Json::as_str) == Some(task) {
                        let mut item = BTreeMap::new();
                        item.insert("path".into(), Json::Str(relative_display(repo, &path)));
                        item.insert("sha256".into(), Json::Str(sha256::hex(&bytes)));
                        if let Some(method) = value.get("method") {
                            item.insert("method".into(), method.clone());
                        }
                        if let Some(sealed) = value.get("sealed_verdict") {
                            item.insert("sealed_verdict".into(), sealed.clone());
                        }
                        constructions.push(Json::Obj(item));
                    }
                }
            }
        }
    }
    let _ = observer(
        3,
        &format!(
            "construction records matching task: {}",
            constructions.len()
        ),
        {
            let mut metrics = BTreeMap::new();
            metrics.insert(
                "construction_records".into(),
                Json::Arr(constructions.clone()),
            );
            metrics
        },
    );

    // 5. claims + failure events
    let mut claims = Vec::new();
    let claims_dir = repo.join("research/assessments/claims");
    if let Ok(entries) = fs::read_dir(&claims_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(value) = json::parse(&bytes) {
                    let target_task = value
                        .get("target")
                        .and_then(Json::as_obj)
                        .and_then(|map| map.get("task"))
                        .and_then(Json::as_str);
                    if target_task == Some(task) {
                        let mut item = BTreeMap::new();
                        for key in ["id", "transition", "statement"] {
                            if let Some(v) = value.get(key) {
                                item.insert(key.to_string(), v.clone());
                            }
                        }
                        item.insert("path".into(), Json::Str(relative_display(repo, &path)));
                        item.insert("sha256".into(), Json::Str(sha256::hex(&bytes)));
                        claims.push(Json::Obj(item));
                    }
                }
            }
        }
    }
    let mut failure_matches = Vec::new();
    let failures_dir = repo.join("research/failures/events");
    if let Ok(entries) = fs::read_dir(&failures_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        files.sort();
        for path in files {
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(value) = json::parse(&bytes) {
                    let text = json::encode(&value).to_ascii_lowercase();
                    if text.contains(&task.to_ascii_lowercase()) {
                        let mut item = BTreeMap::new();
                        item.insert(
                            "id".into(),
                            Json::Str(
                                path.file_stem()
                                    .and_then(|stem| stem.to_str())
                                    .unwrap_or("")
                                    .to_string(),
                            ),
                        );
                        for key in [
                            "outcome_type",
                            "kind",
                            "epistemic_category",
                            "attempt",
                            "obligation",
                        ] {
                            if let Some(v) = value.get(key) {
                                item.insert(key.to_string(), v.clone());
                            }
                        }
                        failure_matches.push(Json::Obj(item));
                    }
                }
            }
        }
    }
    let _ = observer(
        4,
        &format!(
            "claims matching task: {}; failure events mentioning task: {}",
            claims.len(),
            failure_matches.len()
        ),
        BTreeMap::new(),
    );

    let status = row.status.trim().to_ascii_lowercase();
    let (verdict, reason_code, reason_message, failure_kind) = match status.as_str() {
        "official_accepted" => (
            "verified",
            "recorded_official_acceptance",
            "recorded as official_accepted in the read-only Axis A coverage ledger; the native certificate checker was not re-executed by this task summary",
            None,
        ),
        "unsupported" => (
            "unsupported",
            "recorded_unsupported",
            "recorded as unsupported in the read-only Axis A coverage ledger",
            Some("unsupported-row"),
        ),
        other => (
            "inconclusive",
            "recorded_status_not_accepted",
            "recorded coverage status is not official_accepted",
            Some(if other.is_empty() { "missing-status" } else { other }),
        ),
    };
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.task-summary/1".to_string()),
    );
    map.insert("task".into(), Json::Str(task.to_string()));
    map.insert("coverage_row".into(), row_json.clone());
    map.insert("coverage_status".into(), Json::Str(status.clone()));
    map.insert("artifact_binding".into(), binding.unwrap_or(Json::Null));
    map.insert("evidence_bundles".into(), Json::Arr(bundles));
    map.insert("construction_records".into(), Json::Arr(constructions));
    map.insert("claims".into(), Json::Arr(claims));
    map.insert("failure_events".into(), Json::Arr(failure_matches));
    map.insert("verdict".into(), Json::Str(verdict.to_string()));
    map.insert("reason_code".into(), Json::Str(reason_code.to_string()));
    map.insert(
        "reason_message".into(),
        Json::Str(reason_message.to_string()),
    );
    map.insert(
        "failure_kind".into(),
        failure_kind
            .map(|s| Json::Str(s.to_string()))
            .unwrap_or(Json::Null),
    );
    map.insert(
        "basis".into(),
        Json::Str(
            "recorded repository ledger/metadata; independent checker not re-executed".to_string(),
        ),
    );
    row_json = Json::Obj(map);
    Ok(row_json)
}

fn relative_display(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

// ---------------------------------------------------------------------------
// Evidence bundle native check
// ---------------------------------------------------------------------------

fn check_evidence_bundle(repo: &Path, manifest_path: &Path) -> Json {
    let mut result = BTreeMap::new();
    let bytes = match fs::read(manifest_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            result.insert("ok".into(), Json::Bool(false));
            result.insert(
                "summary".into(),
                Json::Str(format!("manifest unreadable: {error}")),
            );
            return Json::Obj(result);
        }
    };
    result.insert(
        "manifest".into(),
        Json::Str(relative_display(repo, manifest_path)),
    );
    result.insert("manifest_sha256".into(), Json::Str(sha256::hex(&bytes)));
    let value = match json::parse(&bytes) {
        Ok(value) => value,
        Err(error) => {
            result.insert("ok".into(), Json::Bool(false));
            result.insert(
                "summary".into(),
                Json::Str(format!("manifest invalid JSON: {error}")),
            );
            return Json::Obj(result);
        }
    };
    let Some(manifest) = value.as_obj() else {
        result.insert("ok".into(), Json::Bool(false));
        result.insert(
            "summary".into(),
            Json::Str("manifest is not an object".to_string()),
        );
        return Json::Obj(result);
    };
    let bundle_root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let mut problems = Vec::new();
    let mut checked_files = 0u64;
    let mut files_json = Vec::new();
    if let Some(Json::Arr(files)) = manifest.get("files") {
        for item in files {
            let Some(obj) = item.as_obj() else {
                problems.push("file-entry-not-an-object".to_string());
                continue;
            };
            let name = obj.get("name").and_then(Json::as_str).unwrap_or("");
            let expected_sha = obj
                .get("sha256")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let expected_bytes = match obj.get("bytes") {
                Some(Json::Num(n)) => *n as u64,
                _ => {
                    problems.push(format!("file-bytes-missing:{name}"));
                    continue;
                }
            };
            if name.is_empty() || name.contains("..") || Path::new(name).is_absolute() {
                problems.push(format!("file-path-escape:{name}"));
                continue;
            }
            let candidate = bundle_root.join(name);
            match fs::read(&candidate) {
                Ok(payload) => {
                    let actual_sha = sha256::hex(&payload);
                    if actual_sha != expected_sha {
                        problems.push(format!(
                            "file-sha256-mismatch:{name}:manifest={expected_sha}:actual={actual_sha}"
                        ));
                    }
                    if payload.len() as u64 != expected_bytes {
                        problems.push(format!(
                            "file-bytes-mismatch:{name}:manifest={expected_bytes}:actual={}",
                            payload.len()
                        ));
                    }
                    checked_files += 1;
                    let mut entry = BTreeMap::new();
                    entry.insert("name".into(), Json::Str(name.to_string()));
                    entry.insert("sha256".into(), Json::Str(actual_sha));
                    entry.insert("bytes".into(), Json::Num(payload.len() as f64));
                    files_json.push(Json::Obj(entry));
                }
                Err(_) => problems.push(format!("file-missing:{name}")),
            }
        }
    } else {
        problems.push("files-array-missing".to_string());
    }
    let raw_status = manifest
        .get("verdict")
        .and_then(|v| v.get("status"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let transcript_raw = manifest
        .get("transcript")
        .and_then(|t| t.get("raw_sha256"))
        .and_then(Json::as_str)
        .unwrap_or("");
    let transcript_requires_xz =
        !transcript_raw.is_empty() && bundle_root.join("sealed.transcript.xz").exists();
    let ok = problems.is_empty() && !transcript_requires_xz;
    result.insert("ok".into(), Json::Bool(ok));
    result.insert("partial_ok".into(), Json::Bool(problems.is_empty()));
    result.insert("verdict_status".into(), Json::Str(raw_status));
    result.insert("checked_files".into(), Json::Num(checked_files as f64));
    result.insert("files".into(), Json::Arr(files_json));
    result.insert(
        "problems".into(),
        Json::Arr(problems.iter().cloned().map(Json::Str).collect()),
    );
    if transcript_requires_xz {
        result.insert(
            "porting_blocker".into(),
            Json::Str(
                "sealed.transcript.xz raw_sha256 verification requires an xz decoder not present in the Rust tree (T11.131); no Python is invoked"
                    .to_string(),
            ),
        );
    }
    let summary = if !problems.is_empty() {
        format!("bundle integrity failed: {}", problems[0])
    } else if transcript_requires_xz {
        "bundle member file digests/sizes verified; transcript decompression unavailable"
            .to_string()
    } else {
        format!("bundle member file digests/sizes verified ({checked_files} file(s))")
    };
    result.insert("summary".into(), Json::Str(summary));
    Json::Obj(result)
}

// ---------------------------------------------------------------------------
// Main execution entry
// ---------------------------------------------------------------------------

pub enum RunOutcome {
    Completed(CompletionReport),
    Paused(Json),
}

/// CLI entry point: builds the renderer, runs verification, returns the stable
/// exit code. Errors are rendered as structured JSON on stdout (and a concise
/// line on stderr) with their stable exit code.
fn build_verify_renderer(renderer_opts: RenderOptions, opts: &VerifyOptions) -> SafeRenderer {
    if opts.contract.needs_contract_renderer() {
        SafeRenderer::new(Box::new(crate::tools::cli_contract::ContractRenderer::new(
            renderer_opts,
            opts.contract.clone(),
            opts.state_dir.clone(),
        )))
    } else {
        SafeRenderer::new(make_renderer_with_writers(
            renderer_opts,
            Box::new(std::io::stdout()),
            Box::new(std::io::stderr()),
        ))
    }
}

pub fn verify_cli(opts: VerifyOptions, input: &str) -> i32 {
    let renderer_opts = opts.render_options();
    if opts.dry_run || opts.plan {
        let mut renderer = build_verify_renderer(renderer_opts, &opts);
        match build_plan(&opts, input) {
            Ok(plan) => {
                renderer.on_json_document(&plan);
                0
            }
            Err(error) => {
                render_error(&mut renderer, &error);
                error.class.exit_code()
            }
        }
    } else if let Some(selector) = opts.resume_run.clone() {
        resume_cli(opts, &selector)
    } else {
        let contract = opts.contract.clone();
        let state_dir = opts.state_dir.clone();
        let renderer = build_verify_renderer(renderer_opts.clone(), &opts);
        match execute_verification(opts, input, renderer) {
            Ok(outcome) => outcome_exit_code(&outcome),
            Err(error) => {
                let contract_opts = VerifyOptions {
                    contract: contract.clone(),
                    state_dir: state_dir.clone(),
                    ..VerifyOptions::new("", "")
                };
                let mut renderer = build_verify_renderer(renderer_opts, &contract_opts);
                render_error(&mut renderer, &error);
                error.class.exit_code()
            }
        }
    }
}

fn outcome_exit_code(outcome: &RunOutcome) -> i32 {
    match outcome {
        RunOutcome::Completed(report) => report.verdict.exit_code(),
        RunOutcome::Paused(_) => 0,
    }
}

fn render_error(renderer: &mut SafeRenderer, error: &StructuredError) {
    let doc = error.to_json();
    renderer.on_json_document(&doc);
    renderer.on_diagnostic("error", &error.render_human());
}

fn dependency_event_parts(
    target: &DetectedTarget,
) -> (String, String, BTreeMap<String, Json>, Progress) {
    let total = target.dependencies.len() as u64;
    let mut available = 0u64;
    let mut missing = 0u64;
    let mut stale = 0u64;
    let mut changed: Vec<Json> = Vec::new();
    for dep in &target.dependencies {
        let digest_matches = match (&dep.expected_sha256, &dep.actual_sha256) {
            (Some(expected), Some(actual)) => expected == actual,
            _ => true,
        };
        if dep.exists && digest_matches {
            available += 1;
        } else {
            if !dep.exists {
                missing += 1;
            } else if !digest_matches {
                stale += 1;
            }
            changed.push(Json::object([
                ("path", Json::Str(dep.path.clone())),
                ("role", Json::Str(dep.role.clone())),
                ("exists", Json::Bool(dep.exists)),
                (
                    "expected_sha256",
                    dep.expected_sha256
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                (
                    "actual_sha256",
                    dep.actual_sha256
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                (
                    "reason",
                    Json::Str(if !dep.exists {
                        "dependency is missing".to_string()
                    } else {
                        "dependency digest does not match its expected digest".to_string()
                    }),
                ),
            ]));
        }
    }
    let event = if changed.is_empty() {
        "dependency.resolved"
    } else {
        "dependency.changed"
    };
    let detail = format!(
        "dependencies total={total} available={available} missing={missing} stale={stale} changed={}",
        changed.len()
    );
    let mut metrics = BTreeMap::new();
    metrics.insert(
        "dependencies".into(),
        Json::Arr(
            target
                .dependencies
                .iter()
                .map(Dependency::to_json)
                .collect(),
        ),
    );
    metrics.insert(
        "dependencies_digest".into(),
        Json::Str(dependencies_digest(target)),
    );
    metrics.insert("available_count".into(), Json::Num(available as f64));
    metrics.insert("missing".into(), Json::Num(missing as f64));
    metrics.insert("stale".into(), Json::Num(stale as f64));
    metrics.insert("changed".into(), Json::Arr(changed));
    let progress = Progress::measured(available, total.max(1), "dependency", "detect_target");
    (event.to_string(), detail, metrics, progress)
}

/// Execute an equivalent request by reusing verified evidence from a source
/// run. A new durable run id/journal is created so the flight recorder stays
/// append-only and the report/explanation identify the source evidence.
fn execute_reuse_path(
    opts: &VerifyOptions,
    store: &RunStore,
    target: &DetectedTarget,
    spec: &Json,
    spec_digest: &str,
    evidence: flight_recorder::ReusableEvidence,
    mut renderer: SafeRenderer,
) -> Result<RunOutcome, StructuredError> {
    let reuse_started = Instant::now();
    let now_ms = now_unix_ms();
    let run_id = opts
        .run_id_override
        .clone()
        .unwrap_or_else(|| derive_run_id(spec_digest, now_ms, std::process::id()));
    let correlation_id = format!(
        "corr-{}",
        &sha256::hex(format!("{run_id}:{spec_digest}").as_bytes())[..16]
    );
    let meta = RunMeta {
        schema: RUN_META_SCHEMA.to_string(),
        run_id: run_id.clone(),
        correlation_id: correlation_id.clone(),
        operation: "verify".to_string(),
        target: target.target.clone(),
        target_kind: target.kind.as_str().to_string(),
        input_digest: Some(target.input_digest.clone()),
        spec_digest: spec_digest.to_string(),
        started_unix_ms: now_ms,
        updated_unix_ms: now_ms,
        status: "running".to_string(),
        verdict: None,
        exit_code: None,
        pid: std::process::id(),
        tool_version: TOOL_VERSION.to_string(),
        spec: Some(spec.clone()),
        reused_from: Some(evidence.source_run_id.clone()),
    };
    let paths = store.create_run(&meta).map_err(|message| {
        StructuredError::new(
            crate::tools::observability::ErrorClass::Internal,
            format!("cannot create run journal: {message}"),
        )
    })?;
    let mut report = crate::tools::observability::CompletionReport::from_json(&evidence.result)
        .map_err(|message| {
            StructuredError::new(
                crate::tools::observability::ErrorClass::Internal,
                format!("source evidence report cannot be reconstructed: {message}"),
            )
        })?;
    report.run_id = run_id.clone();
    report.correlation_id = correlation_id.clone();
    report.operation = "verify".to_string();
    report.target = target.target.clone();
    report.target_kind = target.kind.as_str().to_string();
    report.reused_from = Some(evidence.source_run_id.clone());
    report.reason_code = "reused-verified-evidence".to_string();
    report.reason_message = format!(
        "reused verified evidence from run {}; no independent checker executed this run",
        evidence.source_run_id
    );
    report.independent_checker.detail = Some(format!(
        "inherited from reused run {}; the source checker verdict is carried only as labelled reused evidence and no checker executed this run",
        evidence.source_run_id
    ));
    report.evidence_persistence = EvidencePersistence {
        state_dir: opts.state_dir.to_string_lossy().into_owned(),
        journal_path: Some(paths.events.to_string_lossy().into_owned()),
        journal_sha256: None,
        result_path: Some(paths.result.to_string_lossy().into_owned()),
        persisted: true,
        note: Some(format!(
            "reused verified evidence from run {}; events.ndjson records the reuse decision and result.json carries the source evidence digests",
            evidence.source_run_id
        )),
    };
    report.include_explanation = opts.contract.explain;
    report.include_artifact_refs = opts.contract.artifact_ref;
    report.budget.timeout_ms = opts.timeout_ms;
    report.budget.memory_limit_bytes = opts.memory_limit_bytes;
    report.budget.cpu_limit_ms = opts.cpu_limit_ms;
    report.budget.cpu_time_ms = proc::process_cpu_time_ms();
    report.budget.time_exceeded = false;
    report.budget.memory_exceeded = false;
    report.budget.cpu_exceeded = false;
    report.budget.mechanism =
        "reused verified evidence; no verification worker or checker stage executed".to_string();
    report.renderer = RendererReport {
        mode: opts.render_options().mode_name().to_string(),
        degraded: false,
        detail: None,
    };
    let reuse_bindings = ReuseBindings::collect(&opts.repo_root);
    let reuse_info =
        flight_recorder::reused_reuse_json(&evidence, policy_fingerprint(opts, &reuse_bindings));
    report.execution_reuse = reuse_info.clone();
    report.mathematical_progress = MathematicalProgress::unavailable(
        "reused verified evidence; no new mathematical operation was executed",
        "execute_reuse_path",
    );
    report.field_notes.insert(
        "execution_reuse".to_string(),
        format!(
            "reused verified evidence from run {}; source receipt_hash={}",
            evidence.source_run_id,
            evidence
                .result
                .get("receipt_hash")
                .and_then(Json::as_str)
                .unwrap_or("unavailable")
        ),
    );
    report.field_notes.insert(
        "reused_from".to_string(),
        format!(
            "outcome_class is REUSED because no independent checker executed this run; evidence is carried forward from run {}",
            evidence.source_run_id
        ),
    );
    if opts.contract.offline {
        report.field_notes.insert(
            "offline".to_string(),
            "--offline requested: the CLI performs no network I/O and has no network-dependent operation; this flag is an assertion, not a network control"
                .to_string(),
        );
    }
    if opts.contract.reproducible {
        report.field_notes.insert(
            "reproducible".to_string(),
            "--reproducible fixed env/locale/ordering and disabled interactive/color/animation output; measured fields (run_id, duration_ms, peak_memory_bytes, timestamps) remain real measurements and are not fabricated or zeroed"
                .to_string(),
        );
    }
    if opts.contract.non_interactive {
        report.field_notes.insert(
            "non_interactive".to_string(),
            "--non-interactive requested: no prompts or animations are emitted; no command path requires terminal input"
                .to_string(),
        );
    }
    if opts.contract.jobs.is_some() {
        report.field_notes.insert(
            "jobs".to_string(),
            "--jobs 1: single sequential verification worker".to_string(),
        );
    }
    if opts.contract.max_attempts.is_some() {
        report.field_notes.insert(
            "max_attempts".to_string(),
            "--max-attempts 1: one authoritative attempt; no hidden retry loop".to_string(),
        );
    }
    let pre_elapsed = round3(reuse_started.elapsed().as_secs_f64() * 1000.0);
    let pre_peak = proc::sample_self_memory().peak_rss_bytes;
    report.duration_ms = pre_elapsed;
    report.peak_memory_bytes = pre_peak;
    report.budget.elapsed_ms = pre_elapsed;
    report.telemetry.journal_events = 4;
    report.telemetry.event_queue_capacity = EVENT_QUEUE_CAPACITY;
    report.telemetry.event_queue_dropped = 0;
    report.telemetry.unavailable.insert(
        "execution_reuse".to_string(),
        format!(
            "telemetry obligations/checker fields are the source run's recorded measurements reused from run {}; no new verification worker executed",
            evidence.source_run_id
        ),
    );

    let mut verdict_summary = BTreeMap::new();
    verdict_summary.insert(
        "verdict".into(),
        Json::Str(report.verdict.as_str().to_string()),
    );
    verdict_summary.insert(
        "exit_code".into(),
        Json::Num(report.verdict.exit_code() as f64),
    );
    verdict_summary.insert("reason_code".into(), Json::Str(report.reason_code.clone()));
    verdict_summary.insert(
        "mathematical_disproof".into(),
        Json::Bool(report.verdict.is_mathematical_disproof()),
    );
    verdict_summary.insert("duration_ms".into(), Json::Num(report.duration_ms));
    verdict_summary.insert(
        "peak_memory_bytes".into(),
        report
            .peak_memory_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    verdict_summary.insert(
        "independent_checker_verdict".into(),
        report
            .independent_checker
            .verdict
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    verdict_summary.insert("obligations".into(), {
        let mut obligations = BTreeMap::new();
        obligations.insert(
            "required".into(),
            report
                .obligations
                .required
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert(
            "discharged".into(),
            report
                .obligations
                .discharged
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert("unit".into(), Json::Str(report.obligations.unit.clone()));
        Json::Obj(obligations)
    });
    verdict_summary.insert(
        "reused_from".into(),
        Json::Str(evidence.source_run_id.clone()),
    );
    verdict_summary.insert("outcome_class".into(), Json::Str("REUSED".to_string()));
    let mut base_metrics = report.telemetry.to_event_metrics();
    base_metrics.insert("execution_reuse".into(), reuse_info.clone());
    base_metrics.insert(
        "reused_from".into(),
        Json::Str(evidence.source_run_id.clone()),
    );
    let mut verdict_metrics = base_metrics.clone();
    verdict_metrics.insert("verdict".into(), Json::Obj(verdict_summary));
    verdict_metrics.insert(
        "resource_attribution".into(),
        report.resource_attribution.clone(),
    );

    let target_label = Some(target.target.clone());
    let mut events: Vec<ExecutionEvent> = Vec::new();
    let mut started_metrics = base_metrics.clone();
    started_metrics.insert(
        "input_digest".into(),
        Json::Str(target.input_digest.clone()),
    );
    started_metrics.insert("spec".into(), spec.clone());
    events.push(flight_recorder::make_event(
        &run_id,
        &correlation_id,
        0,
        "run.started",
        Phase::LoadSemantics,
        target_label.clone(),
        pre_elapsed,
        Some(format!(
            "verify {} target {} ({}); equivalent verified evidence found in run {}",
            target.kind.as_str(),
            target.target,
            target.kind.as_str(),
            evidence.source_run_id
        )),
        started_metrics,
        None,
        Resources::sample(),
    ));
    events.push(flight_recorder::make_event(
        &run_id,
        &correlation_id,
        1,
        "evidence.reused",
        Phase::IndependentVerification,
        target_label.clone(),
        pre_elapsed,
        Some(format!(
            "reused verified evidence from run {} (receipt_hash={})",
            evidence.source_run_id,
            evidence
                .result
                .get("receipt_hash")
                .and_then(Json::as_str)
                .unwrap_or("unavailable")
        )),
        base_metrics.clone(),
        None,
        Resources::sample(),
    ));
    events.push(flight_recorder::make_event(
        &run_id,
        &correlation_id,
        2,
        "phase.completed",
        Phase::CommitEvidence,
        target_label.clone(),
        pre_elapsed,
        Some(format!(
            "persist reuse journal and result for run {run_id} (4 event(s))"
        )),
        verdict_metrics.clone(),
        None,
        Resources::sample(),
    ));
    events.push(flight_recorder::make_event(
        &run_id,
        &correlation_id,
        3,
        "verdict",
        Phase::Finalize,
        target_label,
        pre_elapsed,
        Some(format!(
            "{}: {}",
            report.verdict.as_str(),
            report.reason_message
        )),
        verdict_metrics,
        None,
        Resources::sample(),
    ));
    let reuse_math = MathematicalProgress::unavailable(
        "reused verified evidence; no new mathematical operation was executed",
        "execute_reuse_path",
    );
    for event in &mut events {
        event.set_mathematical_progress(&reuse_math);
    }
    for event in &events {
        if let Err(error) = store.append_event(&paths, event) {
            renderer.on_diagnostic("error", &format!("journal append failed: {error}"));
        }
        let _ = renderer.on_event(event);
    }
    let journal_sha = store.journal_sha256(&paths).unwrap_or_default();
    report.evidence_persistence.journal_sha256 = if journal_sha.is_empty() {
        None
    } else {
        Some(journal_sha)
    };
    report.duration_ms = round3(reuse_started.elapsed().as_secs_f64() * 1000.0);
    report.budget.elapsed_ms = report.duration_ms;
    report.peak_memory_bytes = proc::sample_self_memory().peak_rss_bytes;
    report.finalize_hash();
    let report_json = report.to_json();
    if let Err(error) = store.write_result(&paths, &report_json) {
        renderer.on_diagnostic("error", &format!("result.json write failed: {error}"));
    }
    let mut final_meta = meta;
    final_meta.status = "completed".to_string();
    final_meta.updated_unix_ms = now_unix_ms();
    final_meta.verdict = Some(report.verdict.as_str().to_string());
    final_meta.exit_code = Some(report.verdict.exit_code());
    let _ = store.update_meta(&paths, &final_meta);
    let _ = renderer.on_report(&report);
    if opts.notify {
        let note = format!(
            "{{\"run_id\":\"{}\",\"verdict\":\"{}\",\"unix_ms\":{}}}\n",
            final_meta.run_id,
            report.verdict.as_str(),
            now_unix_ms()
        );
        let _ = fs::create_dir_all(&opts.state_dir);
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(opts.state_dir.join("notifications.log"))
        {
            let _ = file.write_all(note.as_bytes());
        }
    }
    Ok(RunOutcome::Completed(report))
}

/// Resource preflight for `--memory-limit`: returns every reason the budget
/// cannot be satisfied or enforced. Missing process memory sampling fails
/// closed rather than silently disabling the budget (for example on a
/// non-Unix platform without `/proc/self/status`).
fn memory_budget_preflight_reasons(
    sample: &proc::MemSample,
    system: &proc::SystemMemory,
    limit: u64,
) -> Vec<String> {
    let mut reasons = Vec::new();
    match sample.rss_bytes {
        Some(rss) => {
            if rss > limit {
                reasons.push(format!(
                    "current process RSS {} bytes already exceeds --memory-limit {} bytes",
                    rss, limit
                ));
            }
        }
        None => reasons.push(
            "memory budget cannot be enforced: process memory sampling is unavailable on this platform (no readable /proc/self/status); refusing fail-closed"
                .to_string(),
        ),
    }
    if let Some(available) = system.available_bytes {
        if limit > available {
            reasons.push(format!(
                "--memory-limit {} bytes exceeds available system memory {} bytes",
                limit, available
            ));
        }
    }
    reasons
}

/// Resource preflight for `--cpu-limit`: a missing CPU-time reading fails
/// closed rather than silently skipping the budget check.
fn cpu_budget_preflight_problem(cpu_ms: Option<u64>, limit: u64) -> Option<String> {
    match cpu_ms {
        Some(cpu_ms) if cpu_ms >= limit => Some(format!(
            "current process CPU time {} ms already reaches --cpu-limit {} ms",
            cpu_ms, limit
        )),
        Some(_) => None,
        None => Some(
            "CPU budget cannot be enforced: process CPU-time sampling (/proc/self/stat) is unavailable on this platform; refusing fail-closed"
                .to_string(),
        ),
    }
}

/// Main verification entry used by tests with custom writers. `input` is the
/// CLI target argument. Returns the outcome or a structured error.
pub fn execute_verification(
    opts: VerifyOptions,
    input: &str,
    renderer: SafeRenderer,
) -> Result<RunOutcome, StructuredError> {
    let target = detect_target(&opts.repo_root, input, opts.kind.as_deref())?;
    let store = RunStore::new(&opts.state_dir);
    let spec = spec_json(&opts, &target);
    let spec_digest = sha256::hex(json::encode(&spec).as_bytes());
    let bindings = ReuseBindings::collect(&opts.repo_root);
    let policy_identity = policy_fingerprint(&opts, &bindings);

    // Idempotent equivalent-request handling (T11.133.8). Explicit resume and
    // paused execution keep their existing semantics and never reuse. An
    // equivalent running request is never duplicated; equivalent verified
    // evidence is reused only when integrity/policy checks pass AND the actual
    // checker/freeze/kernel identity bindings are all available.
    let mut recompute_info: Option<Json> = None;
    let reuse_permitted = bindings.eligible();
    let eligibility_reasons: Vec<String> = bindings
        .reasons
        .iter()
        .map(|reason| format!("reuse disabled fail-closed: {reason}"))
        .collect();
    if opts.resume_run.is_none() && opts.pause_after.is_none() {
        let request = flight_recorder::ReuseRequest {
            operation: "verify",
            target: &target.target,
            target_kind: target.kind.as_str(),
            input_digest: &target.input_digest,
            spec: &spec,
            spec_digest: &spec_digest,
        };
        match flight_recorder::lookup_reuse(&store, &request) {
            flight_recorder::ReuseLookup::Running {
                run_id,
                pid,
                status,
                started_unix_ms,
            } => {
                let error = StructuredError::new(
                    crate::tools::observability::ErrorClass::Refused,
                    format!(
                        "equivalent verification request is already running (run_id={run_id}, pid={pid}, status={status}); refusing to start a duplicate"
                    ),
                )
                .with_recovery(format!(
                    "wait with `tekmerion runs wait {run_id} --timeout 30s` or inspect with `tekmerion runs status {run_id}`"
                ))
                .with_detail(Json::object([
                    ("reason_code", Json::Str("equivalent-run-in-progress".to_string())),
                    ("existing_run_id", Json::Str(run_id)),
                    ("pid", Json::Num(pid as f64)),
                    ("status", Json::Str(status)),
                    ("started_unix_ms", Json::Num(started_unix_ms as f64)),
                    ("spec_digest", Json::Str(spec_digest.clone())),
                ]));
                return Err(error);
            }
            flight_recorder::ReuseLookup::Reusable(evidence)
                if reuse_permitted && !opts.recompute =>
            {
                return execute_reuse_path(
                    &opts,
                    &store,
                    &target,
                    &spec,
                    &spec_digest,
                    evidence,
                    renderer,
                );
            }
            flight_recorder::ReuseLookup::Reusable(evidence) => {
                let mut reasons = Vec::new();
                if !reuse_permitted {
                    reasons.extend(eligibility_reasons.iter().cloned());
                }
                reasons.push(format!(
                    "equivalent verified evidence from run {} exists but {}",
                    evidence.source_run_id,
                    if reuse_permitted {
                        "explicit recomputation was requested"
                    } else {
                        "reuse identity bindings are unavailable"
                    }
                ));
                let plan = flight_recorder::RecomputePlan {
                    reasons,
                    differences: Vec::new(),
                    considered_run_id: Some(evidence.source_run_id),
                    equivalent_evidence_available: true,
                };
                recompute_info = Some(flight_recorder::recomputed_reuse_json(
                    &plan,
                    opts.recompute,
                    policy_identity.clone(),
                ));
            }
            flight_recorder::ReuseLookup::Recompute(mut plan) => {
                if !reuse_permitted {
                    for reason in eligibility_reasons.iter().rev() {
                        plan.reasons.insert(0, reason.clone());
                    }
                }
                if opts.recompute
                    && !plan
                        .reasons
                        .iter()
                        .any(|reason| reason.contains("recompute/--force"))
                {
                    plan.reasons
                        .insert(0, "explicit --recompute/--force requested".to_string());
                }
                recompute_info = Some(flight_recorder::recomputed_reuse_json(
                    &plan,
                    opts.recompute,
                    policy_identity.clone(),
                ));
            }
        }
    }

    // Resume handling: reuse the existing run only when spec and input digests
    // match; otherwise restart safely in a new run directory.
    let mut resume_existing: Option<(RunMeta, RunPaths, Vec<ExecutionEvent>)> = None;
    let mut restart_note: Option<String> = None;
    let mut restarted_from: Option<String> = None;
    if let Some(selector) = &opts.resume_run {
        let (meta, paths) = flight_recorder::resolve_selector(&store, selector)?;
        let input_matches = meta.input_digest.as_deref() == Some(target.input_digest.as_str());
        let spec_matches = meta.spec_digest == spec_digest;
        if !input_matches || !spec_matches {
            restarted_from = Some(meta.run_id.clone());
            restart_note = Some(format!(
                "resume refused: spec/input digests changed (spec_match={spec_matches}, input_match={input_matches}); restarting safely in a new run"
            ));
        } else {
            let events = store.read_events(&paths).unwrap_or_else(|_| Vec::new());
            resume_existing = Some((meta, paths, events));
        }
    }

    let profiles_path = store.profiles_path();
    let mut profiles = ProfileStore::load(&profiles_path).unwrap_or_default();
    let initial_estimate =
        profiles.estimate("verify", target.kind.target_class(), target.input_bytes);

    // Run identity and journal creation.
    let now_ms = now_unix_ms();
    let run_id = if let Some((meta, _, _)) = &resume_existing {
        meta.run_id.clone()
    } else {
        opts.run_id_override
            .clone()
            .unwrap_or_else(|| derive_run_id(&spec_digest, now_ms, std::process::id()))
    };
    let mut meta = RunMeta {
        schema: RUN_META_SCHEMA.to_string(),
        run_id: run_id.clone(),
        correlation_id: format!(
            "corr-{}",
            &sha256::hex(format!("{run_id}:{spec_digest}").as_bytes())[..16]
        ),
        operation: "verify".to_string(),
        target: target.target.clone(),
        target_kind: target.kind.as_str().to_string(),
        input_digest: Some(target.input_digest.clone()),
        spec_digest: spec_digest.clone(),
        started_unix_ms: now_ms,
        updated_unix_ms: now_ms,
        status: "running".to_string(),
        verdict: None,
        exit_code: None,
        pid: std::process::id(),
        tool_version: TOOL_VERSION.to_string(),
        spec: Some(spec.clone()),
        reused_from: None,
    };
    let (paths, prior_events, resumed) =
        if let Some((existing_meta, existing_paths, events)) = resume_existing {
            meta.started_unix_ms = existing_meta.started_unix_ms;
            (existing_paths, events, true)
        } else {
            match store.create_run(&meta) {
                Ok(paths) => (paths, Vec::new(), false),
                Err(message) => {
                    return Err(StructuredError::new(
                        crate::tools::observability::ErrorClass::Internal,
                        format!("cannot create run journal: {message}"),
                    ));
                }
            }
        };
    if let Some(old) = &restarted_from {
        let mut new_spec = match meta.spec.clone() {
            Some(Json::Obj(map)) => map,
            _ => BTreeMap::new(),
        };
        new_spec.insert("restarted_from".into(), Json::Str(old.clone()));
        meta.spec = Some(Json::Obj(new_spec));
        let _ = store.update_meta(&paths, &meta);
    }
    let start_sequence = prior_events
        .iter()
        .map(|event| event.sequence + 1)
        .max()
        .unwrap_or(0);

    // Resume cache: role results recorded in prior events, keyed by role name.
    let mut resume_cache: BTreeMap<String, RoleResult> = BTreeMap::new();
    let mut prior_completed_roles = 0u64;
    for event in &prior_events {
        if event.event == "obligation.completed" {
            if let (Some(name), Some(value)) = (
                event.obligation_id.clone(),
                event.metrics.get("role_result"),
            ) {
                if let Some(result) = RoleResult::from_json(value) {
                    resume_cache.insert(name, result);
                    prior_completed_roles += 1;
                }
            }
        }
    }

    let mut session = Session::new(
        opts.clone(),
        store.clone(),
        paths.clone(),
        meta.clone(),
        start_sequence,
        renderer,
        Some(initial_estimate.clone()),
    );
    session.target_label = target.target.clone();
    session.target_kind = target.kind.as_str().to_string();

    // Load render options inside session; safe-render diagnostics are emitted
    // after the run.started event exists in the journal.
    if resumed {
        initialize_math_context(&mut session, &target, true);
        let progress = Progress::unavailable("resume");
        let eta = Eta::unavailable("no historical progress for resume");
        let prior_text = format!(
            "resumed run {} ({} prior event(s), {} cached role result(s)); spec/input digests match",
            meta.run_id,
            prior_events.len(),
            prior_completed_roles
        );
        session.emit(
            "run.resumed",
            Phase::Resume,
            None,
            Some(prior_text),
            progress,
            eta,
            None,
            BTreeMap::new(),
        );
    } else {
        if let Some(note) = &restart_note {
            session.emit(
                "diagnostic",
                Phase::LoadSemantics,
                None,
                Some(note.clone()),
                Progress::unavailable("resume-check"),
                Eta::unavailable("resume-check"),
                Some(crate::tools::execution_event::EventError {
                    code: "resume-restarted".to_string(),
                    message: note.clone(),
                    recovery: Some(
                        "a fresh run directory was created; old journal left intact".to_string(),
                    ),
                    retryable: true,
                }),
                BTreeMap::new(),
            );
        }
        initialize_math_context(&mut session, &target, false);
        let estimate_eta = initial_estimate.to_event_eta();
        let start_progress = Progress::measured(
            0,
            match target.kind {
                TargetKind::Certificate => Stage::ALL.len() as u64,
                TargetKind::Claim => target
                    .claim
                    .as_ref()
                    .map(|claim| claim.required.len() as u64)
                    .unwrap_or(0),
                TargetKind::Task => 5,
                TargetKind::EvidenceBundle => 1,
            },
            match target.kind {
                TargetKind::Certificate => "stage",
                TargetKind::Claim => "role",
                TargetKind::Task => "data-source",
                TargetKind::EvidenceBundle => "bundle-check",
            },
            "engine:plan",
        );
        let mut extra = BTreeMap::new();
        extra.insert(
            "input_digest".into(),
            Json::Str(target.input_digest.clone()),
        );
        extra.insert("spec".into(), spec.clone());
        if let Some(old) = &restarted_from {
            extra.insert("restarted_from".into(), Json::Str(old.clone()));
        }
        session.emit(
            "run.started",
            Phase::LoadSemantics,
            None,
            Some(format!(
                "verify {} target {} ({})",
                target.kind.as_str(),
                target.target,
                target.kind.as_str()
            )),
            start_progress,
            estimate_eta,
            None,
            extra,
        );
    }
    // Record the dependency snapshot/change as a real journal event so
    // `runs explain --critical-path` has recorded data even for running runs.
    let (dep_event, dep_detail, dep_metrics, dep_progress) = dependency_event_parts(&target);
    if target.kind != TargetKind::Task {
        session.set_math_context(
            Some("snapshot target dependencies"),
            Some("verification consumes content-addressed evidence and dependencies"),
            Determinacy::Determinate,
            "detect_target dependency scan",
        );
        if dep_event == "dependency.resolved" {
            session.record_math_achievement(format!(
                "dependency snapshot resolved: {}",
                truncate_math(&dep_detail)
            ));
        }
    }
    session.emit(
        &dep_event,
        Phase::ResolveDependencies,
        None,
        Some(dep_detail),
        dep_progress,
        Eta::unavailable("dependency snapshot recorded from detect_target"),
        None,
        dep_metrics,
    );
    let _ = session.renderer.on_diagnostic(
        "info",
        &format!(
            "run_id={} target={} kind={} renderer={}",
            meta.run_id,
            target.target,
            target.kind.as_str(),
            session.render_options.mode_name()
        ),
    );
    if let Some(note) = &restart_note {
        session.renderer.on_diagnostic("warning", note);
    }
    if session.opts.cache_explain {
        match profiles.profile("verify", target.kind.target_class()) {
            Some(profile) => {
                let note = format!(
                    "cache explanation: profile verify/{} has {} sample(s), {} success(es), {} failure(s), calibration factor {:.3} ({} observation(s)); resumed roles cached: {}",
                    target.kind.target_class(),
                    profile.samples.len(),
                    profile.successes,
                    profile.failures,
                    profile.calibration.factor,
                    profile.calibration.observations,
                    prior_completed_roles
                );
                session.renderer.on_diagnostic("info", &note);
                session
                    .telemetry
                    .unavailable
                    .insert("cache_explanation".to_string(), note);
            }
            None => {
                let note = "cache explanation: no local profile exists for this operation/target class; first run will be learning".to_string();
                session.renderer.on_diagnostic("info", &note);
            }
        }
    }

    // Budget preflight before spawning work (memory and CPU budgets).
    let memory_limit = opts.memory_limit_bytes;
    let cpu_limit = opts.cpu_limit_ms;
    let mut preflight_exhausted = false;
    let mut preflight_reason: Option<String> = None;
    if let Some(limit) = memory_limit {
        let sample = proc::sample_self_memory();
        let system = proc::system_memory();
        let reasons = memory_budget_preflight_reasons(&sample, &system, limit);
        if !reasons.is_empty() {
            preflight_exhausted = true;
            preflight_reason = Some("memory-limit".to_string());
            let message = reasons.join("; ");
            session.emit_diagnostic(
                "resource-exhausted",
                &message,
                Some("choose a larger --memory-limit (the mechanism is cooperative RSS monitoring; no RLIMIT_AS)".to_string()),
            );
            session.renderer.on_diagnostic("error", &message);
        }
    }
    if let Some(limit) = cpu_limit {
        if let Some(message) = cpu_budget_preflight_problem(proc::process_cpu_time_ms(), limit) {
            preflight_exhausted = true;
            if preflight_reason.is_none() {
                preflight_reason = Some("cpu-limit".to_string());
            }
            session.emit_diagnostic(
                "resource-exhausted",
                &message,
                Some("choose a larger --cpu-limit (the mechanism is cooperative /proc/self/stat CPU-time monitoring)".to_string()),
            );
            session.renderer.on_diagnostic("error", &message);
        }
    }

    let control = Arc::new(Control::new());
    if preflight_exhausted {
        if let Some(reason) = &preflight_reason {
            control.cancel(reason);
        }
    }
    let mut worker_outcome: Option<WorkerOutcome> = None;
    let mut worker_failure: Option<String> = None;
    let mut hard_deadline: Option<Instant> = None;
    let mut last_memory_poll = Instant::now();
    let mut hard_stop = false;
    let mut cert_stage_index = 0u64;
    let cert_total = Stage::ALL.len() as u64;
    let mut claim_processed = 0u64;
    let mut claim_total = target
        .claim
        .as_ref()
        .map(|claim| claim.required.len() as u64)
        .unwrap_or(0);
    let mut cache_hits = 0u64;
    let mut cache_misses = 0u64;
    let mut task_steps_done = 0u64;
    let mut claim_results: Vec<RoleResult> = Vec::new();
    let grace = Duration::from_millis(
        std::env::var("TEKMERION_CANCEL_GRACE_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(750),
    );

    if !preflight_exhausted {
        let (tx, rx) = mpsc::channel::<WorkerMsg>();
        let worker = spawn_worker(WorkerConfig {
            target: target.clone(),
            opts: opts.clone(),
            control: control.clone(),
            tx,
            resume_cache,
        });
        let stall_ms = opts.stall_ms.unwrap_or(30_000);
        loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(WorkerMsg::CertStage(stage_result)) => {
                    cert_stage_index += 1;
                    let phase = stage_phase(stage_result.stage);
                    let outcome_label = stage_result.outcome.label();
                    let detail = format!(
                        "stage {} step={} outcome={} detail={} ({}ms, measure={})",
                        stage_result.stage.name(),
                        stage_result
                            .step_id
                            .map(|id| id.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                        outcome_label,
                        stage_result.detail,
                        format!("{:.3}", stage_result.millis()),
                        stage_result.stage.measurement()
                    );
                    let mut attribution_entry = BTreeMap::new();
                    attribution_entry.insert(
                        "stage".into(),
                        Json::Str(stage_result.stage.name().to_string()),
                    );
                    attribution_entry.insert(
                        "elapsed_ms".into(),
                        Json::Num(round3(stage_result.millis())),
                    );
                    attribution_entry
                        .insert("outcome".into(), Json::Str(outcome_label.to_string()));
                    attribution_entry.insert(
                        "measure".into(),
                        Json::Str(stage_result.stage.measurement().to_string()),
                    );
                    session.record_attribution_entry(
                        phase,
                        Json::Obj(attribution_entry),
                        "refcheck::diagnose_with_control stage elapsed_ms",
                    );
                    let mut extra = BTreeMap::new();
                    extra.insert(
                        "stage".into(),
                        Json::Str(stage_result.stage.name().to_string()),
                    );
                    extra.insert("outcome".into(), Json::Str(outcome_label.to_string()));
                    extra.insert(
                        "stage_detail".into(),
                        Json::Str(stage_result.detail.clone()),
                    );
                    extra.insert(
                        "stage_elapsed_ms".into(),
                        Json::Num(round3(stage_result.millis())),
                    );
                    if let Some(step_id) = stage_result.step_id {
                        extra.insert("step_id".into(), Json::Num(step_id as f64));
                    }
                    extra.insert(
                        "measure".into(),
                        Json::Str(stage_result.stage.measurement().to_string()),
                    );
                    if let Some(steps) = extract_steps_detail(&stage_result.detail) {
                        extra.insert("certificate_steps".into(), Json::Num(steps as f64));
                    }
                    let (stage_op, stage_why) = stage_math(stage_result.stage);
                    let operation = format!(
                        "{stage_op} (stage {}, outcome={})",
                        stage_result.stage.name(),
                        outcome_label
                    );
                    session.set_math_context(
                        Some(operation.as_str()),
                        Some(stage_why),
                        Determinacy::Determinate,
                        "refcheck::diagnose_with_control stage results",
                    );
                    if matches!(stage_result.outcome, Outcome::Ok) {
                        session.record_math_achievement(format!(
                            "checker stage {} accepted: {}",
                            stage_result.stage.name(),
                            truncate_math(&stage_result.detail)
                        ));
                    }
                    session.telemetry.obligations_required = Some(cert_total);
                    let discharged_so_far = session.telemetry.obligations_discharged.unwrap_or(0)
                        + if matches!(stage_result.outcome, Outcome::Ok) {
                            1
                        } else {
                            0
                        };
                    session.telemetry.obligations_discharged = Some(discharged_so_far);
                    session.telemetry.set_available("obligations_required");
                    session.telemetry.set_available("obligations_discharged");
                    let completed = cert_stage_index.min(cert_total);
                    let progress = Progress::measured(
                        completed,
                        cert_total,
                        "stage",
                        "refcheck::diagnose_with_control",
                    );
                    let eta = session.live_eta(&progress);
                    let obligation = stage_result
                        .step_id
                        .map(|id| format!("stage:{}:step:{id}", stage_result.stage.name()));
                    session.emit(
                        "phase.completed",
                        phase,
                        obligation,
                        Some(detail),
                        progress,
                        eta,
                        None,
                        extra,
                    );
                }
                Ok(WorkerMsg::ClaimRole {
                    index,
                    total,
                    result,
                    from_cache,
                    elapsed_ms,
                }) => {
                    claim_total = total as u64;
                    claim_processed += 1;
                    if from_cache {
                        cache_hits += 1;
                    } else {
                        cache_misses += 1;
                    }
                    let state = result.state.clone();
                    let role_phase = if index == 0 && claim_total > 1 {
                        Phase::ResolveDependencies
                    } else {
                        Phase::DischargeObligations
                    };
                    session.record_attribution_entry(
                        role_phase,
                        Json::object([
                            ("stage", Json::Str(result.role.clone())),
                            ("kind", Json::Str(result.kind.clone())),
                            ("elapsed_ms", Json::Num(round3(elapsed_ms))),
                            ("state", Json::Str(state.clone())),
                            ("from_cache", Json::Bool(from_cache)),
                            ("measure", Json::Str("claim-role-validator".to_string())),
                        ]),
                        "claim role validation wall time",
                    );
                    let detail = format!(
                        "role {} kind={} state={} {}",
                        result.role,
                        result.kind,
                        result.state,
                        if from_cache {
                            "(reused cached role result)"
                        } else {
                            ""
                        }
                    );
                    let mut extra = BTreeMap::new();
                    extra.insert("role_result".into(), result.to_json());
                    extra.insert("role".into(), Json::Str(result.role.clone()));
                    extra.insert("role_state".into(), Json::Str(state.clone()));
                    extra.insert("from_cache".into(), Json::Bool(from_cache));
                    extra.insert("role_elapsed_ms".into(), Json::Num(round3(elapsed_ms)));
                    let progress = Progress::measured(
                        claim_processed.min(claim_total),
                        claim_total,
                        "role",
                        "claim-role-validator",
                    );
                    let eta = session.live_eta(&progress);
                    let event_kind = if state == "validated" {
                        "obligation.completed"
                    } else {
                        "obligation.checked"
                    };
                    let operation = format!(
                        "validate claim role {} (kind={}, state={})",
                        result.role, result.kind, state
                    );
                    session.set_math_context(
                        Some(operation.as_str()),
                        Some("required evidence role for the declared claim transition"),
                        if claim_total > 0 {
                            Determinacy::Determinate
                        } else {
                            Determinacy::Indeterminate
                        },
                        "claim-role-validator",
                    );
                    if state == "validated" {
                        session.record_math_achievement(format!(
                            "claim role {} validated (kind={})",
                            result.role, result.kind
                        ));
                    }
                    let phase = role_phase;
                    session.emit(
                        event_kind,
                        phase,
                        Some(result.role.clone()),
                        Some(detail),
                        progress,
                        eta,
                        None,
                        extra,
                    );
                    if let Some(claim) = &target.claim {
                        session.telemetry.obligations_required = Some(claim.required.len() as u64);
                    }
                    session.telemetry.obligations_discharged = Some(
                        claim_results
                            .iter()
                            .filter(|item| item.state == "validated")
                            .count() as u64,
                    );
                    session.telemetry.set_available("obligations_required");
                    session.telemetry.set_available("obligations_discharged");
                    session.telemetry.set_cache(cache_hits, cache_misses);
                    claim_results.push(result);
                }
                Ok(WorkerMsg::PhaseNote {
                    phase,
                    event,
                    detail,
                    obligation_id,
                    progress,
                    extra_metrics,
                }) => {
                    if let Some(Json::Num(elapsed_ms)) = extra_metrics.get("elapsed_ms") {
                        session.record_attribution_entry(
                            phase,
                            Json::object([
                                (
                                    "stage",
                                    Json::Str(
                                        obligation_id
                                            .clone()
                                            .unwrap_or_else(|| "phase-step".to_string()),
                                    ),
                                ),
                                ("elapsed_ms", Json::Num(round3(*elapsed_ms))),
                                ("detail", Json::Str(detail.clone())),
                                ("dependency", Json::Bool(obligation_id.is_some())),
                            ]),
                            "worker observed phase-step wall time",
                        );
                    }
                    task_steps_done = task_steps_done.max(progress.completed.unwrap_or(0));
                    if target.kind == TargetKind::EvidenceBundle {
                        session.set_math_context(
                            Some("verify evidence bundle member digests"),
                            Some("bundle member digests must be verified before evidence can be reused"),
                            Determinacy::Determinate,
                            "native evidence bundle integrity check",
                        );
                        let bundle_ok = extra_metrics
                            .get("bundle_check")
                            .and_then(|value| value.get("ok"))
                            .and_then(Json::as_bool)
                            .unwrap_or(false);
                        if bundle_ok {
                            let summary = extra_metrics
                                .get("bundle_check")
                                .and_then(|value| value.get("summary"))
                                .and_then(Json::as_str)
                                .unwrap_or("member digests verified");
                            session.record_math_achievement(format!(
                                "evidence bundle member digests verified: {}",
                                truncate_math(summary)
                            ));
                        }
                    }
                    let eta = session.live_eta(&progress);
                    session.emit(
                        &event,
                        phase,
                        obligation_id,
                        Some(detail),
                        progress,
                        eta,
                        None,
                        extra_metrics,
                    );
                }
                Ok(WorkerMsg::Done(outcome)) => {
                    worker_outcome = Some(outcome);
                    // Drain any queued messages that preceded Done.
                    while let Ok(message) = rx.try_recv() {
                        if let WorkerMsg::Failed(error) = message {
                            worker_failure = Some(error);
                        }
                    }
                    break;
                }
                Ok(WorkerMsg::Failed(error)) => {
                    worker_failure = Some(error);
                    break;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }

            // Control / budget / signal checks on the main thread.
            if control.reason().is_none() {
                if proc::interrupt_requested() {
                    let (sigint, sigterm) = proc::interrupt_or_terminate_distinguished();
                    let reason = if sigint {
                        "interrupted"
                    } else if sigterm {
                        "terminated"
                    } else {
                        "interrupted"
                    };
                    control.cancel(reason);
                } else if let Some(timeout_ms) = opts.timeout_ms {
                    if session.elapsed_ms() >= timeout_ms as f64 {
                        control.cancel("timeout");
                    }
                }
            }
            if control.reason().is_none() {
                if last_memory_poll.elapsed() >= Duration::from_millis(100) {
                    last_memory_poll = Instant::now();
                    if let Some(limit) = memory_limit {
                        match proc::sample_self_memory().rss_bytes {
                            Some(rss) if rss > limit => control.cancel("memory-limit"),
                            // Fail closed if monitoring becomes unavailable.
                            None => control.cancel("memory-limit"),
                            Some(_) => {}
                        }
                    }
                    if let Some(limit) = cpu_limit {
                        match proc::process_cpu_time_ms() {
                            Some(cpu_ms) if cpu_ms >= limit => control.cancel("cpu-limit"),
                            None => control.cancel("cpu-limit"),
                            Some(_) => {}
                        }
                    }
                }
            }
            if control.reason().is_some() && hard_deadline.is_none() {
                hard_deadline = Some(Instant::now() + grace);
            }
            if let Some(deadline) = hard_deadline {
                if Instant::now() >= deadline {
                    hard_stop = true;
                    break;
                }
            }
            session.check_stall(stall_ms);
        }
        // If we exited due to hard stop, the worker is detached and will die
        // with the CLI process; the report below records the fail-closed
        // budget outcome rather than pretending completion.
        if !hard_stop {
            let _ = worker.join();
        }
    }

    let reason = control.reason();
    let elapsed_ms = round3(session.elapsed_ms());
    let duration_ms = elapsed_ms;
    let peak_memory_bytes = proc::sample_self_memory().peak_rss_bytes;
    let mut field_notes: BTreeMap<String, String> = BTreeMap::new();
    field_notes.insert(
        "null_fields".to_string(),
        "null means unavailable for this operation; no value is fabricated".to_string(),
    );
    field_notes.insert(
        "concurrency".to_string(),
        "1 worker thread; native stages/roles are checked sequentially (no parallel workers or fabricated concurrency indicators)"
            .to_string(),
    );
    if let Some(note) = &restart_note {
        field_notes.insert("resume".to_string(), note.clone());
    }
    if let Some(old) = &restarted_from {
        field_notes.insert("restarted_from".to_string(), old.clone());
    }

    // Delegate to target-kind report construction, then finalize journal hash.
    let mut report = match target.kind {
        TargetKind::Certificate => build_certificate_report(
            &mut session,
            &target,
            worker_outcome,
            worker_failure,
            reason.clone(),
            hard_stop,
            elapsed_ms,
            peak_memory_bytes,
            &mut field_notes,
        ),
        TargetKind::Claim => build_claim_report(
            &mut session,
            &target,
            worker_outcome,
            worker_failure,
            reason.clone(),
            hard_stop,
            elapsed_ms,
            peak_memory_bytes,
            claim_results,
            cache_hits,
            cache_misses,
            &mut field_notes,
        ),
        TargetKind::Task => build_task_report(
            &mut session,
            &target,
            worker_outcome,
            worker_failure,
            reason.clone(),
            hard_stop,
            elapsed_ms,
            peak_memory_bytes,
            &mut field_notes,
        ),
        TargetKind::EvidenceBundle => build_bundle_report(
            &mut session,
            &target,
            worker_outcome,
            worker_failure,
            reason.clone(),
            hard_stop,
            elapsed_ms,
            peak_memory_bytes,
            &mut field_notes,
        ),
    };

    // Pause path: a paused run writes a pause document, keeps the journal, and
    // exits 0. Resume continues in the same run id.
    if reason.as_deref() == Some("paused") {
        let paused_after = opts
            .pause_after
            .clone()
            .unwrap_or_else(|| session.last_phase.as_str().to_string());
        let pause_doc = build_pause_doc(
            &session,
            &target,
            &paused_after,
            elapsed_ms,
            peak_memory_bytes,
        );
        session.meta.status = "paused".to_string();
        session.meta.updated_unix_ms = now_unix_ms();
        session.meta.verdict = None;
        session.meta.exit_code = None;
        let _ = session.store.update_meta(&session.paths, &session.meta);
        let _ = session.store.write_result(&session.paths, &pause_doc);
        session.renderer.on_pause(&pause_doc);
        let phase_durations = session.attribution_phase_durations();
        let dependency_durations = session.attribution_dependency_durations();
        record_profile(
            &mut profiles,
            &profiles_path,
            &target,
            duration_ms,
            false,
            Some("paused"),
            initial_estimate.point_ms,
            peak_memory_bytes,
            phase_durations,
            dependency_durations,
            Some(cache_hits),
            Some(cache_misses),
        );
        return Ok(RunOutcome::Paused(pause_doc));
    }

    // Record whether this run reused equivalent evidence or recomputed, and
    // why, before the final verdict event so the journal carries the decision.
    let reuse_json = recompute_info.clone().unwrap_or_else(|| {
        let reason = if opts.resume_run.is_some() {
            "explicit `runs resume`: equivalent-request reuse is not applied to explicit resume"
        } else {
            "paused execution requested: equivalent-request reuse is not applied"
        };
        let plan = flight_recorder::RecomputePlan {
            reasons: vec![reason.to_string()],
            differences: Vec::new(),
            considered_run_id: None,
            equivalent_evidence_available: false,
        };
        flight_recorder::recomputed_reuse_json(&plan, opts.recompute, policy_identity.clone())
    });
    report.execution_reuse = reuse_json.clone();

    // Align the session telemetry with the report telemetry before emitting
    // the final events so replay reconstructs the exact reported state.
    session.telemetry = report.telemetry.clone();
    session.telemetry.event_queue_capacity = session.queue.capacity();
    session.telemetry.event_queue_dropped = session.queue.dropped;
    session.telemetry.journal_events = session.sequence;
    let renderer_degraded = session.renderer.degraded().map(str::to_string);
    report.renderer = RendererReport {
        mode: session.render_options.mode_name().to_string(),
        degraded: renderer_degraded.is_some(),
        detail: renderer_degraded.clone(),
    };
    report.field_notes = field_notes;
    report.field_notes.insert(
        "execution_reuse".to_string(),
        reuse_json
            .get("reason")
            .and_then(Json::as_str)
            .unwrap_or("recorded")
            .to_string(),
    );
    report.duration_ms = elapsed_ms;
    report.peak_memory_bytes = peak_memory_bytes;
    report.budget.elapsed_ms = elapsed_ms;
    report.budget.timeout_ms = opts.timeout_ms;
    report.budget.memory_limit_bytes = opts.memory_limit_bytes;
    report.budget.cpu_limit_ms = opts.cpu_limit_ms;
    report.budget.cpu_time_ms = proc::process_cpu_time_ms();
    report.budget.time_exceeded = reason.as_deref() == Some("timeout");
    report.budget.memory_exceeded = reason.as_deref() == Some("memory-limit");
    report.budget.cpu_exceeded = reason.as_deref() == Some("cpu-limit");
    if report.verdict == Verdict::ResourceExhausted {
        if reason.as_deref() == Some("timeout") {
            report.budget.time_exceeded = true;
        }
        if reason.as_deref() == Some("memory-limit") {
            report.budget.memory_exceeded = true;
        }
        if reason.as_deref() == Some("cpu-limit") {
            report.budget.cpu_exceeded = true;
        }
    }
    if let Some(error) = &renderer_degraded {
        session
            .renderer
            .on_diagnostic("error", &format!("renderer degraded: {error}"));
    }
    let construction_method = execution_plan::construction_method_json(
        &opts.repo_root,
        target.kind.as_str(),
        &target.target,
    );
    let resource_attribution = execution_plan::attribution_json(
        &session.attribution_phases,
        session.attribution_source.as_deref(),
        construction_method,
        peak_memory_bytes,
    );
    report.resource_attribution = resource_attribution.clone();

    // Emit the final verdict event, then close and hash the journal. The
    // event's top-level metrics carry the telemetry snapshot; replay uses it
    // directly so it matches report.telemetry exactly.
    let mut verdict_metrics = BTreeMap::new();
    let mut verdict_summary = BTreeMap::new();
    verdict_summary.insert(
        "verdict".into(),
        Json::Str(report.verdict.as_str().to_string()),
    );
    verdict_summary.insert(
        "exit_code".into(),
        Json::Num(report.verdict.exit_code() as f64),
    );
    verdict_summary.insert("reason_code".into(), Json::Str(report.reason_code.clone()));
    verdict_summary.insert(
        "mathematical_disproof".into(),
        Json::Bool(report.verdict.is_mathematical_disproof()),
    );
    verdict_summary.insert("duration_ms".into(), Json::Num(report.duration_ms));
    verdict_summary.insert(
        "peak_memory_bytes".into(),
        report
            .peak_memory_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    verdict_summary.insert(
        "independent_checker_verdict".into(),
        report
            .independent_checker
            .verdict
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    verdict_summary.insert("obligations".into(), {
        let mut obligations = BTreeMap::new();
        obligations.insert(
            "required".into(),
            report
                .obligations
                .required
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert(
            "discharged".into(),
            report
                .obligations
                .discharged
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        obligations.insert("unit".into(), Json::Str(report.obligations.unit.clone()));
        Json::Obj(obligations)
    });
    verdict_metrics.insert("verdict".into(), Json::Obj(verdict_summary));
    verdict_metrics.insert("resource_attribution".into(), resource_attribution);
    verdict_metrics.insert("execution_reuse".into(), reuse_json.clone());
    let final_progress = Progress::measured(
        match target.kind {
            TargetKind::Certificate => cert_stage_index.min(cert_total),
            TargetKind::Claim => claim_processed,
            TargetKind::Task => task_steps_done,
            TargetKind::EvidenceBundle => 1,
        },
        match target.kind {
            TargetKind::Certificate => cert_total,
            TargetKind::Claim => claim_total,
            TargetKind::Task => 5,
            TargetKind::EvidenceBundle => 1,
        },
        match target.kind {
            TargetKind::Certificate => "stage",
            TargetKind::Claim => "role",
            TargetKind::Task => "data-source",
            TargetKind::EvidenceBundle => "bundle-check",
        },
        "engine:final",
    );
    // Record an explicit mathematical discovery or obstruction event derived
    // from the authoritative result before finalization.
    let mut outcome_metrics = BTreeMap::new();
    outcome_metrics.insert(
        "verdict".into(),
        Json::Str(report.verdict.as_str().to_string()),
    );
    outcome_metrics.insert("reason_code".into(), Json::Str(report.reason_code.clone()));
    outcome_metrics.insert(
        "obligations_required".into(),
        report
            .obligations
            .required
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    outcome_metrics.insert(
        "obligations_discharged".into(),
        report
            .obligations
            .discharged
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    if target.kind != TargetKind::Task {
        let determinacy = session.math_determinacy;
        session.set_math_context(
            Some("record authoritative verification outcome"),
            Some("emit a discovery or obstruction derived from the authoritative result"),
            determinacy,
            "authoritative completion result",
        );
        if report.verdict == Verdict::Verified {
            session.record_math_achievement(format!(
                "authoritative verdict verified: {}",
                truncate_math(&format!(
                    "{} - {}",
                    report.reason_code, report.reason_message
                ))
            ));
        }
    }
    if report.verdict == Verdict::Verified {
        session.emit(
            "discovery",
            Phase::IndependentVerification,
            None,
            Some(format!("established: {}", report.reason_message)),
            final_progress.clone(),
            Eta::unavailable("discovery recorded from the authoritative result"),
            None,
            outcome_metrics,
        );
    } else {
        session.emit(
            "obstruction",
            Phase::IndependentVerification,
            None,
            Some(format!(
                "{}: {}",
                report.verdict.as_str(),
                report.reason_message
            )),
            final_progress.clone(),
            Eta::unavailable("obstruction recorded from the authoritative result"),
            Some(crate::tools::execution_event::EventError {
                code: report.reason_code.clone(),
                message: report.reason_message.clone(),
                recovery: Some(
                    "inspect the recorded diagnostic and next_actions with `tekmerion runs explain <run-id>`"
                        .to_string(),
                ),
                retryable: false,
            }),
            outcome_metrics,
        );
    }
    // commit_evidence phase event before the final verdict.
    if target.kind != TargetKind::Task {
        let determinacy = session.math_determinacy;
        session.set_math_context(
            Some("persist evidence and finalize verdict"),
            Some("close the journal with the authoritative result"),
            determinacy,
            "verify finalization",
        );
    }
    let commit_detail = format!(
        "persist journal and result for run {} ({} event(s))",
        session.meta.run_id,
        session.sequence + 1
    );
    let progress_for_commit = final_progress.clone();
    let eta_for_commit = Eta::unavailable("finalizing evidence");
    session.emit(
        "phase.completed",
        Phase::CommitEvidence,
        None,
        Some(commit_detail),
        progress_for_commit,
        eta_for_commit,
        None,
        verdict_metrics.clone(),
    );
    let verdict_error = if report.verdict == Verdict::InternalError {
        Some(crate::tools::execution_event::EventError {
            code: "internal-error".to_string(),
            message: report.reason_message.clone(),
            recovery: Some(
                "rerun with --verbose and inspect `tekmerion runs inspect <run-id>`".to_string(),
            ),
            retryable: false,
        })
    } else {
        None
    };
    session.emit(
        "verdict",
        Phase::Finalize,
        None,
        Some(format!(
            "{}: {}",
            report.verdict.as_str(),
            report.reason_message
        )),
        final_progress,
        Eta::unavailable("verdict finalized"),
        verdict_error,
        verdict_metrics,
    );
    let journal_sha = session
        .store
        .journal_sha256(&session.paths)
        .unwrap_or_else(|_| String::new());
    report.evidence_persistence = EvidencePersistence {
        state_dir: opts.state_dir.to_string_lossy().into_owned(),
        journal_path: Some(session.paths.events.to_string_lossy().into_owned()),
        journal_sha256: if journal_sha.is_empty() {
            None
        } else {
            Some(journal_sha)
        },
        result_path: Some(session.paths.result.to_string_lossy().into_owned()),
        persisted: true,
        note: Some("events.ndjson lines are canonical execution events; result.json is the completion report".to_string()),
    };
    report.telemetry = session.telemetry.clone();
    report.telemetry.event_queue_capacity = session.queue.capacity();
    report.telemetry.event_queue_dropped = session.queue.dropped;
    report.telemetry.journal_events = session.sequence;
    report.dependencies = Some(
        target
            .dependencies
            .iter()
            .map(|dependency| dependency.to_json())
            .collect(),
    );
    if opts.contract.offline {
        report.field_notes.insert(
            "offline".to_string(),
            "--offline requested: the CLI performs no network I/O and has no network-dependent operation; this flag is an assertion, not a network control"
                .to_string(),
        );
    }
    if opts.contract.reproducible {
        report.field_notes.insert(
            "reproducible".to_string(),
            "--reproducible fixed env/locale/ordering and disabled interactive/color/animation output; measured fields (run_id, duration_ms, peak_memory_bytes, timestamps) remain real measurements and are not fabricated or zeroed"
                .to_string(),
        );
    }
    if opts.contract.non_interactive {
        report.field_notes.insert(
            "non_interactive".to_string(),
            "--non-interactive requested: no prompts or animations are emitted; no command path requires terminal input"
                .to_string(),
        );
    }
    if opts.contract.jobs.is_some() {
        report.field_notes.insert(
            "jobs".to_string(),
            "--jobs 1: single sequential verification worker".to_string(),
        );
    }
    if opts.contract.max_attempts.is_some() {
        report.field_notes.insert(
            "max_attempts".to_string(),
            "--max-attempts 1: one authoritative attempt; no hidden retry loop".to_string(),
        );
    }
    report.include_explanation = opts.contract.explain;
    report.include_artifact_refs = opts.contract.artifact_ref;
    report.mathematical_progress = session.current_mathematical_progress("report");
    report.finalize_hash();
    let report_json = report.to_json();
    if let Err(error) = session.store.write_result(&session.paths, &report_json) {
        session
            .renderer
            .on_diagnostic("error", &format!("result.json write failed: {error}"));
    }
    session.meta.status = "completed".to_string();
    session.meta.updated_unix_ms = now_unix_ms();
    session.meta.verdict = Some(report.verdict.as_str().to_string());
    session.meta.exit_code = Some(report.verdict.exit_code());
    let _ = session.store.update_meta(&session.paths, &session.meta);
    session.renderer.on_report(&report);

    // Optional completion notification: append a local record; bell only on an
    // interactive TTY and never on stdout.
    if opts.notify {
        let note = format!(
            "{{\"run_id\":\"{}\",\"verdict\":\"{}\",\"unix_ms\":{}}}\n",
            session.meta.run_id,
            report.verdict.as_str(),
            now_unix_ms()
        );
        let _ = fs::create_dir_all(&opts.state_dir);
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(opts.state_dir.join("notifications.log"))
        {
            use std::io::Write;
            let _ = file.write_all(note.as_bytes());
        }
        if proc::stderr_is_terminal() && !proc::ci_detected() {
            eprint!("\x07");
        }
    }

    let success = report.verdict == Verdict::Verified;
    let error_code = if success {
        None
    } else {
        Some(report.reason_code.clone())
    };
    record_profile(
        &mut profiles,
        &profiles_path,
        &target,
        duration_ms,
        success,
        error_code.as_deref(),
        initial_estimate.point_ms,
        report.peak_memory_bytes,
        session.attribution_phase_durations(),
        session.attribution_dependency_durations(),
        Some(report.cache_reuse.hits),
        Some(report.cache_reuse.misses),
    );
    Ok(RunOutcome::Completed(report))
}

#[allow(clippy::too_many_arguments)]
fn record_profile(
    profiles: &mut ProfileStore,
    path: &Path,
    target: &DetectedTarget,
    duration_ms: f64,
    success: bool,
    error_code: Option<&str>,
    predicted_ms: Option<f64>,
    peak_memory_bytes: Option<u64>,
    phase_durations_ms: BTreeMap<String, f64>,
    dependency_durations_ms: BTreeMap<String, f64>,
    cache_hits: Option<u64>,
    cache_misses: Option<u64>,
) {
    profiles.record_outcome(
        "verify",
        target.kind.target_class(),
        Sample {
            duration_ms,
            input_bytes: target.input_bytes,
            success,
            error_code: error_code.map(str::to_string),
            recorded_unix_ms: now_unix_ms(),
            predicted_ms,
            peak_memory_bytes,
            phase_durations_ms,
            dependency_durations_ms,
            cache_hits,
            cache_misses,
        },
    );
    let _ = profiles.save(path);
}

fn extract_steps_detail(detail: &str) -> Option<u64> {
    // Parse the parse-stage detail "theorem step X, N step(s), M blob(s)".
    let needle = " step(s)";
    let index = detail.find(needle)?;
    let prefix = &detail[..index];
    let digits: String = prefix
        .chars()
        .rev()
        .take_while(|ch| ch.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse::<u64>().ok()
}

#[allow(clippy::too_many_arguments)]
fn build_certificate_report(
    session: &mut Session,
    target: &DetectedTarget,
    worker_outcome: Option<WorkerOutcome>,
    worker_failure: Option<String>,
    reason: Option<String>,
    hard_stop: bool,
    elapsed_ms: f64,
    peak_memory_bytes: Option<u64>,
    field_notes: &mut BTreeMap<String, String>,
) -> CompletionReport {
    let report = match worker_outcome {
        Some(WorkerOutcome::Certificate(report)) => Some(report),
        _ => None,
    };
    let failure_message = worker_failure;
    let mut completion = CompletionReport::new(
        session.meta.run_id.clone(),
        session.meta.correlation_id.clone(),
        "verify",
        target.target.clone(),
        target.kind.as_str(),
        Verdict::InternalError,
        "internal-error",
        "worker failed to return a certificate result",
    );
    completion.obligations = ObligationsReport {
        required: Some(Stage::ALL.len() as u64),
        discharged: report.as_ref().map(|r| {
            r.stages
                .iter()
                .filter(|stage| matches!(stage.outcome, Outcome::Ok))
                .count() as u64
        }),
        unresolved: report.as_ref().map(|r| {
            r.stages
                .iter()
                .filter(|stage| !matches!(stage.outcome, Outcome::Ok))
                .count() as u64
        }),
        unit: "checker-stage".to_string(),
        note: Some(
            "nine native checker stages (read, parse, digests, cnf, encoding, lrat_grammar, lrat_accept, root, result); stage outcomes are the independent checker's own results"
                .to_string(),
        ),
    };
    completion.telemetry.obligations_required = completion.obligations.required;
    completion.telemetry.obligations_discharged = completion.obligations.discharged;
    completion.telemetry.set_available("obligations_required");
    completion.telemetry.set_available("obligations_discharged");
    completion.unresolved_assumptions = None;
    field_notes.insert(
        "unresolved_assumptions".to_string(),
        "null: the native certificate diagnostic report exposes no assumption ledger; no assumptions are fabricated"
            .to_string(),
    );
    completion.defeaters = None;
    field_notes.insert(
        "defeaters".to_string(),
        "null: no defeaters apply to a native certificate check".to_string(),
    );
    completion.independent_checker = CheckerReport {
        name: "native-lrat-checker (refcheck::diagnose)".to_string(),
        verdict: report.as_ref().map(|report| {
            if report.accepted() {
                "accepted".to_string()
            } else if let Some(stage) = interrupted_stage_name(report) {
                format!("interrupted-at:{stage}")
            } else {
                format!("refused-at:{}", refusal_stage_name(report))
            }
        }),
        detail: report
            .as_ref()
            .map(|report| report.verdict()),
        authority: "crate::native::check and crate::native::lrat::check (independent Rust proof-object checker)"
            .to_string(),
    };
    if let Some(report) = &report {
        completion.telemetry.independent_checker_verdict =
            completion.independent_checker.verdict.clone();
        let blobs: Vec<Json> = report
            .blobs
            .iter()
            .map(|blob| {
                let mut map = BTreeMap::new();
                map.insert("kind".into(), Json::Str(blob.kind.clone()));
                map.insert(
                    "declared_digest".into(),
                    Json::Str(blob.declared_digest.clone()),
                );
                map.insert(
                    "computed_digest".into(),
                    Json::Str(blob.computed_digest.clone()),
                );
                map.insert("declared_len".into(), Json::Num(blob.declared_len as f64));
                map.insert("actual_len".into(), Json::Num(blob.actual_len as f64));
                map.insert("ok".into(), Json::Bool(blob.ok()));
                Json::Obj(map)
            })
            .collect();
        let stages: Vec<Json> = report
            .stages
            .iter()
            .map(|stage| {
                let mut map = BTreeMap::new();
                map.insert("stage".into(), Json::Str(stage.stage.name().to_string()));
                map.insert(
                    "step_id".into(),
                    stage
                        .step_id
                        .map(|id| Json::Num(id as f64))
                        .unwrap_or(Json::Null),
                );
                map.insert(
                    "measure".into(),
                    Json::Str(stage.stage.measurement().to_string()),
                );
                map.insert(
                    "outcome".into(),
                    Json::Str(stage.outcome.label().to_string()),
                );
                map.insert("detail".into(), Json::Str(stage.detail.clone()));
                map.insert("elapsed_ms".into(), Json::Num(round3(stage.millis())));
                Json::Obj(map)
            })
            .collect();
        completion.certificate_integrity = CertificateIntegrity {
            file_sha256: report.file_digest.clone(),
            intact: Some(
                matches!(report.outcome(Stage::Digests), Outcome::Ok)
                    && report.blobs.iter().all(|blob| blob.ok()),
            ),
            blobs: Some(blobs),
            stages: Some(stages),
            note: Some(format!(
                "certificate integrity is the digests-stage result over {} blob(s) and the whole-file sha256",
                report.blobs.len()
            )),
        };
        if let Some(deletions) = report.annotated_deletions {
            field_notes.insert("annotated_deletions".to_string(), deletions.to_string());
        }
        if let Some(prop) = &report.proposition {
            field_notes.insert(
                "proposition_digest".to_string(),
                report.proposition_digest.clone().unwrap_or_default(),
            );
            let _ = prop;
        }
    } else {
        completion.certificate_integrity = CertificateIntegrity {
            file_sha256: Some(target.input_digest.clone()),
            intact: None,
            blobs: None,
            stages: None,
            note: Some("checker report unavailable because execution did not complete".to_string()),
        };
    }

    let reason_allows_result = reason.is_none();
    let accepted = report.as_ref().is_some_and(|report| report.accepted());
    if let Some(failure) = failure_message {
        completion.verdict = Verdict::InternalError;
        completion.reason_code = "worker-failed".to_string();
        completion.reason_message = failure;
        completion.failure_kind = Some("internal-error".to_string());
        completion.telemetry.independent_checker_verdict = Some("not-completed".to_string());
        completion.independent_checker.verdict = Some("not-completed".to_string());
    } else if accepted && !hard_stop {
        completion.verdict = Verdict::Verified;
        completion.reason_code = "certificate-accepted".to_string();
        completion.reason_message =
            "all native checker stages accepted the certificate".to_string();
    } else if let Some(reason) = reason.as_deref() {
        if hard_stop {
            field_notes.insert(
                "hard_stop".to_string(),
                format!(
                    "worker did not reach a boundary within the grace window after {reason}; report is fail-closed and the CLI process exits to stop it"
                ),
            );
        }
        match reason {
            "paused" => {
                completion.verdict = Verdict::Interrupted;
                completion.reason_code = "paused".to_string();
                completion.reason_message = "paused at a consistent stage boundary".to_string();
            }
            "timeout" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-timeout".to_string();
                completion.reason_message = format!(
                    "time budget of {} ms exhausted; stopped at a consistent boundary or fail-closed watchdog",
                    session.opts.timeout_ms.unwrap_or(0)
                );
                completion.failure_kind = Some("timeout".to_string());
                completion.telemetry.independent_checker_verdict =
                    Some("not-completed".to_string());
                completion.independent_checker.verdict = Some("not-completed".to_string());
            }
            "memory-limit" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-memory".to_string();
                completion.reason_message = format!(
                    "memory budget of {} bytes exceeded (VmRSS monitoring; no RLIMIT_AS); stopped at a consistent boundary or fail-closed watchdog",
                    session.opts.memory_limit_bytes.unwrap_or(0)
                );
                completion.failure_kind = Some("memory-limit".to_string());
                completion.telemetry.independent_checker_verdict =
                    Some("not-completed".to_string());
                completion.independent_checker.verdict = Some("not-completed".to_string());
            }
            "cpu-limit" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-cpu".to_string();
                completion.reason_message = format!(
                    "CPU time budget of {} ms exceeded (/proc/self/stat utime+stime monitoring); stopped at a consistent boundary or fail-closed watchdog",
                    session.opts.cpu_limit_ms.unwrap_or(0)
                );
                completion.failure_kind = Some("cpu-limit".to_string());
                completion.telemetry.independent_checker_verdict =
                    Some("not-completed".to_string());
                completion.independent_checker.verdict = Some("not-completed".to_string());
            }
            _ => {
                completion.verdict = Verdict::Interrupted;
                completion.reason_code = "interrupted".to_string();
                completion.reason_message =
                    "interrupted by signal at a consistent boundary".to_string();
                completion.failure_kind = Some("interrupted".to_string());
                completion.telemetry.independent_checker_verdict =
                    Some("not-completed".to_string());
                completion.independent_checker.verdict = Some("not-completed".to_string());
            }
        }
    } else if accepted {
        completion.verdict = Verdict::Verified;
        completion.reason_code = "certificate-accepted".to_string();
        completion.reason_message =
            "all native checker stages accepted the certificate".to_string();
    } else if let Some(stage_name) = report.as_ref().and_then(interrupted_stage_name) {
        completion.verdict = Verdict::Interrupted;
        completion.reason_code = "interrupted".to_string();
        completion.reason_message = format!(
            "checker interrupted within stage {stage_name} at a bounded cooperative checkpoint; no acceptance or refusal verdict is reported"
        );
        completion.failure_kind = Some("interrupted".to_string());
        completion.telemetry.independent_checker_verdict = Some("not-completed".to_string());
        completion.independent_checker.verdict = Some("not-completed".to_string());
    } else if reason_allows_result && report.is_some() {
        // A rejected certificate is a proof-construction/validation failure,
        // never a mathematical disproof.
        let report = report.as_ref().unwrap();
        let refusal_stage = refusal_stage_name(report);
        let refusal_detail = report
            .stages
            .iter()
            .find(|stage| matches!(stage.outcome, Outcome::Refused(_)))
            .map(|stage| stage.detail.clone())
            .unwrap_or_else(|| "no refusal detail".to_string());
        completion.verdict = Verdict::Inconclusive;
        completion.reason_code = "certificate-refused".to_string();
        completion.reason_message = format!(
            "native checker {} ({}): {} — certificate/proof validation failed; this is not a mathematical disproof",
            report.verdict(),
            refusal_stage,
            refusal_detail
        );
        completion.failure_kind = Some("certificate-rejected".to_string());
        completion.telemetry.independent_checker_verdict =
            Some(format!("refused-at:{refusal_stage}"));
        completion.independent_checker.verdict = Some(format!("refused-at:{refusal_stage}"));
    } else {
        completion.verdict = Verdict::InternalError;
        completion.reason_code = "missing-worker-result".to_string();
        completion.reason_message =
            "verification worker returned no certificate report".to_string();
        completion.failure_kind = Some("internal-error".to_string());
    }
    completion.cache_reuse = CacheReuse {
        hit: false,
        hits: 0,
        misses: 0,
        hit_rate: None,
        note: "certificate verification is a single native kernel pass; resumed certificate runs re-execute from read and reuse no partial verdict or partial stage state (decision 0032: no unverified tree/stage cache; no cache hit is claimed)"
            .to_string(),
    };
    completion.telemetry.set_cache(0, 0);
    completion.estimate = Some(initial_estimate_json(session));
    completion.duration_ms = elapsed_ms;
    completion.peak_memory_bytes = peak_memory_bytes;
    completion.budget.mechanism =
        "cooperative /proc/self/status VmRSS monitoring at 10 Hz + stage-boundary and bounded within-stage cooperative checkpoint cancellation; no RLIMIT_AS"
            .to_string();
    completion
}

fn refusal_stage_name(report: &RefcheckReport) -> String {
    for stage in &report.stages {
        if matches!(stage.outcome, Outcome::Refused(_)) {
            return stage.stage.name().to_string();
        }
    }
    "none".to_string()
}

fn interrupted_stage_name(report: &RefcheckReport) -> Option<String> {
    report.stages.iter().find_map(|stage| {
        matches!(stage.outcome, Outcome::Interrupted(_)).then(|| stage.stage.name().to_string())
    })
}

#[allow(clippy::too_many_arguments)]
fn build_claim_report(
    session: &mut Session,
    target: &DetectedTarget,
    worker_outcome: Option<WorkerOutcome>,
    worker_failure: Option<String>,
    reason: Option<String>,
    hard_stop: bool,
    elapsed_ms: f64,
    peak_memory_bytes: Option<u64>,
    mut results: Vec<RoleResult>,
    cache_hits: u64,
    cache_misses: u64,
    field_notes: &mut BTreeMap<String, String>,
) -> CompletionReport {
    let (claim, complete_results) = match worker_outcome {
        Some(WorkerOutcome::Claim {
            claim,
            results: outcome_results,
        }) => {
            if results.is_empty() {
                (Some(claim), outcome_results)
            } else {
                (Some(claim), results)
            }
        }
        _ => (target.claim.clone(), std::mem::take(&mut results)),
    };
    let required_total = claim
        .as_ref()
        .map(|claim| claim.required.len() as u64)
        .unwrap_or(0);
    let validated_count = complete_results
        .iter()
        .filter(|result| result.state == "validated")
        .count() as u64;
    let processed = complete_results.len() as u64;
    let complete = processed == required_total && claim.is_some() && reason.is_none();
    let assessment = match (&claim, complete) {
        (Some(claim), true) => Some(assemble_assessment(claim, complete_results.clone())),
        _ => None,
    };
    let mut completion = CompletionReport::new(
        session.meta.run_id.clone(),
        session.meta.correlation_id.clone(),
        "verify",
        target.target.clone(),
        "claim",
        Verdict::Inconclusive,
        "claim-pending",
        "claim assessment did not complete",
    );
    completion.obligations = ObligationsReport {
        required: Some(required_total),
        discharged: Some(validated_count),
        unresolved: Some(required_total.saturating_sub(validated_count)),
        unit: "required-role".to_string(),
        note: Some("each required evidence role is one claim obligation".to_string()),
    };
    completion.telemetry.obligations_required = Some(required_total);
    completion.telemetry.obligations_discharged = Some(validated_count);
    completion.telemetry.set_available("obligations_required");
    completion.telemetry.set_available("obligations_discharged");
    completion.cache_reuse = CacheReuse {
        hit: cache_hits > 0,
        hits: cache_hits,
        misses: cache_misses,
        hit_rate: if cache_hits + cache_misses > 0 {
            Some(
                ((cache_hits as f64 / (cache_hits + cache_misses) as f64) * 10000.0).round()
                    / 10000.0,
            )
        } else {
            None
        },
        note: if cache_hits > 0 {
            format!(
                "{} validated role result(s) reused from the paused run journal after confirming the evidence file still matches its recorded digest; {} role(s) re-checked",
                cache_hits, cache_misses
            )
        } else {
            "no cached role results reused; every required role was checked in this run".to_string()
        },
    };
    completion.telemetry.set_cache(cache_hits, cache_misses);

    if let Some(failure) = worker_failure {
        completion.verdict = Verdict::InternalError;
        completion.reason_code = "worker-failed".to_string();
        completion.reason_message = failure;
        completion.failure_kind = Some("internal-error".to_string());
        completion.independent_checker = CheckerReport {
            name: "native-claim-assessment (rust)".to_string(),
            verdict: Some("not-completed".to_string()),
            detail: None,
            authority: "crates::tools::claim (native Rust assessment; no Python)".to_string(),
        };
    } else if let Some(reason) = reason.as_deref() {
        match reason {
            "timeout" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-timeout".to_string();
                completion.reason_message = format!(
                    "time budget of {} ms exhausted during claim role processing",
                    session.opts.timeout_ms.unwrap_or(0)
                );
                completion.failure_kind = Some("timeout".to_string());
            }
            "memory-limit" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-memory".to_string();
                completion.reason_message = format!(
                    "memory budget of {} bytes exceeded during claim role processing",
                    session.opts.memory_limit_bytes.unwrap_or(0)
                );
                completion.failure_kind = Some("memory-limit".to_string());
            }
            "cpu-limit" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-cpu".to_string();
                completion.reason_message = format!(
                    "CPU time budget of {} ms exceeded during claim role processing",
                    session.opts.cpu_limit_ms.unwrap_or(0)
                );
                completion.failure_kind = Some("cpu-limit".to_string());
            }
            _ => {
                completion.verdict = Verdict::Interrupted;
                completion.reason_code = "interrupted".to_string();
                completion.reason_message =
                    "interrupted by signal at a consistent role boundary".to_string();
                completion.failure_kind = Some("interrupted".to_string());
            }
        }
        completion.independent_checker = CheckerReport {
            name: "native-claim-assessment (rust)".to_string(),
            verdict: Some("not-completed".to_string()),
            detail: Some(format!(
                "{} of {} roles processed before stop",
                processed, required_total
            )),
            authority: "crates::tools::claim (native Rust assessment; no Python)".to_string(),
        };
        completion.unresolved_assumptions = Some(vec![format!(
            "assessment incomplete: {} of {} required role(s) processed",
            processed, required_total
        )]);
        if hard_stop {
            field_notes.insert(
                "hard_stop".to_string(),
                "worker did not reach a role boundary within the grace window; report is fail-closed"
                    .to_string(),
            );
        }
    } else if let Some(assessment) = &assessment {
        let residual_lines: Vec<String> = assessment
            .residual
            .iter()
            .map(|item| {
                let mut parts = vec![item.class.clone()];
                if !item.role.is_empty() {
                    parts.push(format!("role={}", item.role));
                }
                if !item.reason.is_empty() {
                    parts.push(format!("reason={}", item.reason));
                }
                if !item.capability.is_empty() {
                    parts.push(format!("capability={}", item.capability));
                }
                if !item.detail.is_empty() {
                    parts.push(format!("detail={}", item.detail));
                }
                parts.join(" ")
            })
            .collect();
        let has_missing_capability = assessment
            .residual
            .iter()
            .any(|item| item.class == "MissingCapability");
        completion.independent_checker = CheckerReport {
            name: "native-claim-assessment (rust)".to_string(),
            verdict: Some(assessment.status.to_ascii_lowercase()),
            detail: Some(format!(
                "validated {}/{} role(s); mechanism supported={}; residual={}",
                assessment.validated_roles.len(),
                assessment.claim.required.len(),
                assessment.mechanism_supported,
                assessment.residual.len()
            )),
            authority: "committed evidence bytes and recorded digests; tools/claim_assessment.py semantics ported to Rust; no Python invoked"
                .to_string(),
        };
        completion.telemetry.independent_checker_verdict =
            completion.independent_checker.verdict.clone();
        completion.unresolved_assumptions = Some(residual_lines.clone());
        completion.defeaters = None;
        field_notes.insert(
            "defeaters".to_string(),
            "null: the native claim assessment does not consult a defeaters ledger".to_string(),
        );
        completion.certificate_integrity = CertificateIntegrity {
            file_sha256: Some(target.input_digest.clone()),
            intact: None,
            blobs: None,
            stages: None,
            note: Some(
                "claim target: no certificate bytes; role digests are in the claim assessment"
                    .to_string(),
            ),
        };
        match assessment.status.as_str() {
            "ESTABLISHED" => {
                completion.verdict = Verdict::Verified;
                completion.reason_code = "claim-established".to_string();
                completion.reason_message =
                    "every required role validated and the declared transition is supported"
                        .to_string();
                completion.obligations.discharged = Some(required_total);
                completion.obligations.unresolved = Some(0);
            }
            "REFUTED" => {
                completion.verdict = Verdict::Disproved;
                completion.reason_code = "claim-refuted".to_string();
                completion.reason_message = format!(
                    "validated refusal record refutes the claim transition: {}",
                    assessment
                        .refutation
                        .as_ref()
                        .map(|(role, reason)| format!("role={role} reason={reason}"))
                        .unwrap_or_else(|| "unknown".to_string())
                );
                completion.failure_kind = Some("claim-refuted-by-recorded-refusal".to_string());
                field_notes.insert(
                    "mathematical_disproof".to_string(),
                    "disproved refers to the recorded claim transition being refuted by a validated refusal record; it is not a kernel proof of falsity of an arbitrary statement".to_string(),
                );
            }
            "STALE" => {
                completion.verdict = Verdict::Inconclusive;
                completion.reason_code = "stale-evidence".to_string();
                completion.reason_message =
                    "at least one required role file no longer matches its recorded digest; evidence is stale"
                        .to_string();
                completion.failure_kind = Some("stale-evidence".to_string());
            }
            _ => {
                if has_missing_capability {
                    completion.verdict = Verdict::Unsupported;
                    completion.reason_code = "missing-capability".to_string();
                    completion.reason_message = format!(
                        "claim assessment requires evidence kinds whose full validator is not yet ported natively (see residual MissingCapability; {:?})",
                        assessment
                            .residual
                            .iter()
                            .filter(|item| item.class == "MissingCapability")
                            .map(|item| item.capability.clone())
                            .collect::<Vec<_>>()
                    );
                    completion.failure_kind = Some("capability-not-ported".to_string());
                } else {
                    completion.verdict = Verdict::Inconclusive;
                    completion.reason_code = "claim-unresolved".to_string();
                    completion.reason_message =
                        "not all required roles validated or the declared transition is unsupported by validated evidence"
                            .to_string();
                    completion.failure_kind = Some("missing-evidence-or-mechanism".to_string());
                }
            }
        }
    } else {
        completion.verdict = Verdict::Inconclusive;
        completion.reason_code = "claim-incomplete".to_string();
        completion.reason_message = format!(
            "claim assessment incomplete ({} of {} roles processed)",
            processed, required_total
        );
        completion.independent_checker = CheckerReport {
            name: "native-claim-assessment (rust)".to_string(),
            verdict: Some("not-completed".to_string()),
            detail: None,
            authority: "crates::tools::claim (native Rust assessment; no Python)".to_string(),
        };
    }
    completion.estimate = Some(initial_estimate_json(session));
    completion.duration_ms = elapsed_ms;
    completion.peak_memory_bytes = peak_memory_bytes;
    completion.budget.mechanism =
        "cooperative /proc/self/status VmRSS monitoring at 10 Hz + role-boundary cancellation; no RLIMIT_AS"
            .to_string();
    completion
}

#[allow(clippy::too_many_arguments)]
fn build_task_report(
    session: &mut Session,
    target: &DetectedTarget,
    worker_outcome: Option<WorkerOutcome>,
    worker_failure: Option<String>,
    reason: Option<String>,
    hard_stop: bool,
    elapsed_ms: f64,
    peak_memory_bytes: Option<u64>,
    field_notes: &mut BTreeMap<String, String>,
) -> CompletionReport {
    let summary = match worker_outcome {
        Some(WorkerOutcome::Task(value)) => Some(value),
        _ => None,
    };
    let mut completion = CompletionReport::new(
        session.meta.run_id.clone(),
        session.meta.correlation_id.clone(),
        "verify",
        target.target.clone(),
        "task",
        Verdict::Inconclusive,
        "task-summary-incomplete",
        "task metadata summary did not complete",
    );
    completion.obligations = ObligationsReport {
        required: None,
        discharged: None,
        unresolved: None,
        unit: "unavailable".to_string(),
        note: Some(
            "task verification summarizes committed metadata; it does not discharge proof obligations"
                .to_string(),
        ),
    };
    field_notes.insert(
        "obligations".to_string(),
        "null: a task metadata summary is not a proof-obligation run".to_string(),
    );
    completion.certificate_integrity = CertificateIntegrity {
        file_sha256: None,
        intact: None,
        blobs: None,
        stages: None,
        note: Some(
            "task target: certificate bytes are not inspected by the task summary".to_string(),
        ),
    };
    completion.cache_reuse = CacheReuse {
        hit: false,
        hits: 0,
        misses: 0,
        hit_rate: None,
        note: "task summary reads committed files directly; no cache lookup".to_string(),
    };
    if let Some(failure) = worker_failure {
        if failure.starts_with("task-not-found:") {
            completion.verdict = Verdict::Unsupported;
            completion.reason_code = "task-not-found".to_string();
            completion.reason_message = format!(
                "task {} is not present in the coverage ledger",
                target.target
            );
            completion.failure_kind = Some("not-found".to_string());
        } else {
            completion.verdict = Verdict::InternalError;
            completion.reason_code = "task-summary-failed".to_string();
            completion.reason_message = failure;
            completion.failure_kind = Some("internal-error".to_string());
        }
        completion.independent_checker = CheckerReport {
            name: "task-metadata-summary (rust)".to_string(),
            verdict: Some("not-completed".to_string()),
            detail: None,
            authority: "committed repository files".to_string(),
        };
    } else if let Some(reason) = reason.as_deref() {
        match reason {
            "timeout" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-timeout".to_string();
                completion.reason_message = "time budget exhausted during task summary".to_string();
            }
            "memory-limit" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-memory".to_string();
                completion.reason_message =
                    "memory budget exceeded during task summary".to_string();
            }
            "cpu-limit" => {
                completion.verdict = Verdict::ResourceExhausted;
                completion.reason_code = "resource-exhausted-cpu".to_string();
                completion.reason_message =
                    "CPU time budget exceeded during task summary".to_string();
            }
            _ => {
                completion.verdict = Verdict::Interrupted;
                completion.reason_code = "interrupted".to_string();
                completion.reason_message = "interrupted during task summary".to_string();
            }
        }
        completion.failure_kind = Some(reason.to_string());
        if hard_stop {
            field_notes.insert(
                "hard_stop".to_string(),
                "fail-closed watchdog stopped the run".to_string(),
            );
        }
    } else if let Some(summary) = summary {
        let verdict = match summary.get("verdict").and_then(Json::as_str) {
            Some("verified") => Verdict::Verified,
            Some("unsupported") => Verdict::Unsupported,
            _ => Verdict::Inconclusive,
        };
        completion.verdict = verdict;
        completion.reason_code = summary
            .get("reason_code")
            .and_then(Json::as_str)
            .unwrap_or("task-summary")
            .to_string();
        completion.reason_message = summary
            .get("reason_message")
            .and_then(Json::as_str)
            .unwrap_or("task metadata summary")
            .to_string();
        completion.failure_kind = summary
            .get("failure_kind")
            .and_then(Json::as_str)
            .map(str::to_string);
        completion.independent_checker = CheckerReport {
            name: "recorded-coverage-ledger (not re-executed)".to_string(),
            verdict: Some(match verdict {
                Verdict::Verified => "recorded-official-accepted".to_string(),
                Verdict::Unsupported => "recorded-unsupported".to_string(),
                _ => "recorded-not-accepted".to_string(),
            }),
            detail: Some(
                "task summary reads research/axis-a/coverage.csv and related metadata; it does not re-run the certificate checker"
                    .to_string(),
            ),
            authority: "research/axis-a/coverage.csv, coverage-summary.json, artifact-bindings.csv, evidence/construction/claims/failure records"
                .to_string(),
        };
        completion.telemetry.independent_checker_verdict =
            completion.independent_checker.verdict.clone();
        completion.unresolved_assumptions = Some(vec![
            "task summary is recorded-ledger metadata; the native certificate checker was not re-executed"
                .to_string(),
        ]);
        completion.defeaters = None;
        field_notes.insert("summary".to_string(), json::encode(&summary));
        // Attach the summary data as a structured field note is too large for
        // the report hash? Keep it in the journal event instead; the summary
        // was already emitted as phase metrics by the worker notes. Add a
        // compact reference only.
        field_notes.remove("summary");
        completion.certificate_integrity.note = Some(
            "task metadata summary; artifact binding and evidence manifests are summarized in the journal phase events"
                .to_string(),
        );
        completion.obligations.note = Some(format!(
            "coverage_status={}",
            summary
                .get("coverage_status")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
    } else {
        completion.verdict = Verdict::InternalError;
        completion.reason_code = "missing-worker-result".to_string();
        completion.reason_message = "task worker returned no summary".to_string();
        completion.failure_kind = Some("internal-error".to_string());
    }
    completion.estimate = Some(initial_estimate_json(session));
    completion.duration_ms = elapsed_ms;
    completion.peak_memory_bytes = peak_memory_bytes;
    completion.budget.mechanism =
        "cooperative /proc/self/status VmRSS monitoring at 10 Hz; no RLIMIT_AS".to_string();
    completion
}

#[allow(clippy::too_many_arguments)]
fn build_bundle_report(
    session: &mut Session,
    target: &DetectedTarget,
    worker_outcome: Option<WorkerOutcome>,
    worker_failure: Option<String>,
    reason: Option<String>,
    hard_stop: bool,
    elapsed_ms: f64,
    peak_memory_bytes: Option<u64>,
    field_notes: &mut BTreeMap<String, String>,
) -> CompletionReport {
    let bundle = match worker_outcome {
        Some(WorkerOutcome::EvidenceBundle(value)) => Some(value),
        _ => None,
    };
    let mut completion = CompletionReport::new(
        session.meta.run_id.clone(),
        session.meta.correlation_id.clone(),
        "verify",
        target.target.clone(),
        "evidence-bundle",
        Verdict::Inconclusive,
        "bundle-incomplete",
        "evidence bundle check did not complete",
    );
    completion.obligations = ObligationsReport {
        required: None,
        discharged: None,
        unresolved: None,
        unit: "unavailable".to_string(),
        note: Some("evidence bundle member check is not a proof-obligation run".to_string()),
    };
    completion.certificate_integrity = CertificateIntegrity {
        file_sha256: Some(target.input_digest.clone()),
        intact: None,
        blobs: None,
        stages: None,
        note: Some("evidence bundle manifest integrity; no certificate bytes".to_string()),
    };
    completion.cache_reuse = CacheReuse {
        hit: false,
        hits: 0,
        misses: 0,
        hit_rate: None,
        note: "evidence bundle member check reads files directly; no cache lookup".to_string(),
    };
    if let Some(failure) = worker_failure {
        completion.verdict = Verdict::InternalError;
        completion.reason_code = "worker-failed".to_string();
        completion.reason_message = failure;
        completion.failure_kind = Some("internal-error".to_string());
    } else if let Some(reason) = reason.as_deref() {
        completion.verdict = match reason {
            "timeout" | "memory-limit" | "cpu-limit" => Verdict::ResourceExhausted,
            _ => Verdict::Interrupted,
        };
        completion.reason_code = format!("{reason}");
        completion.reason_message = format!("stopped before bundle check completed: {reason}");
        completion.failure_kind = Some(reason.to_string());
        if hard_stop {
            field_notes.insert(
                "hard_stop".to_string(),
                "fail-closed watchdog stopped the run".to_string(),
            );
        }
    } else if let Some(bundle) = bundle {
        let ok = matches!(bundle.get("ok"), Some(Json::Bool(true)));
        let partial_ok = matches!(bundle.get("partial_ok"), Some(Json::Bool(true)));
        let blocker = bundle.get("porting_blocker").and_then(Json::as_str);
        let problems = bundle
            .get("problems")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        completion.independent_checker = CheckerReport {
            name: "native-bundle-integrity-checker (rust)".to_string(),
            verdict: Some(if ok {
                "accepted".to_string()
            } else if partial_ok {
                "partial-blocker".to_string()
            } else {
                "refused".to_string()
            }),
            detail: bundle
                .get("summary")
                .and_then(Json::as_str)
                .map(str::to_string),
            authority: "committed manifest + member bytes re-hashed natively; no Python"
                .to_string(),
        };
        completion.telemetry.independent_checker_verdict =
            completion.independent_checker.verdict.clone();
        completion.certificate_integrity.intact = Some(partial_ok);
        completion.unresolved_assumptions = if ok {
            Some(Vec::new())
        } else if partial_ok {
            Some(vec![blocker.unwrap_or("unavailable checks").to_string()])
        } else {
            Some(problems.clone())
        };
        completion.defeaters = None;
        field_notes.insert("bundle_check".to_string(), json::encode(&bundle));
        if ok {
            completion.verdict = Verdict::Verified;
            completion.reason_code = "bundle-integrity-verified".to_string();
            completion.reason_message =
                "every manifest member file re-hashed and matched its recorded size/digest"
                    .to_string();
        } else if partial_ok {
            completion.verdict = Verdict::Unsupported;
            completion.reason_code = "transcript-decompression-unavailable".to_string();
            completion.reason_message = blocker
                .unwrap_or("bundle member files verified, but transcript decompression is not available natively")
                .to_string();
            completion.failure_kind = Some("capability-not-ported".to_string());
        } else {
            completion.verdict = Verdict::Inconclusive;
            completion.reason_code = "bundle-integrity-refused".to_string();
            completion.reason_message = format!(
                "evidence bundle member check refused: {}",
                problems
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "unknown problem".to_string())
            );
            completion.failure_kind = Some("bundle-integrity-failure".to_string());
        }
    } else {
        completion.verdict = Verdict::InternalError;
        completion.reason_code = "missing-worker-result".to_string();
        completion.reason_message = "bundle worker returned no check result".to_string();
        completion.failure_kind = Some("internal-error".to_string());
    }
    completion.estimate = Some(initial_estimate_json(session));
    completion.duration_ms = elapsed_ms;
    completion.peak_memory_bytes = peak_memory_bytes;
    completion.budget.mechanism =
        "cooperative /proc/self/status VmRSS monitoring at 10 Hz; no RLIMIT_AS".to_string();
    completion
}

fn initial_estimate_json(session: &Session) -> Json {
    match &session.initial_estimate {
        Some(estimate) => estimate.to_json(),
        None => Json::Null,
    }
}

fn build_pause_doc(
    session: &Session,
    target: &DetectedTarget,
    paused_after: &str,
    elapsed_ms: f64,
    peak_memory_bytes: Option<u64>,
) -> Json {
    let mut map = BTreeMap::new();
    map.insert("schema".into(), Json::Str(PAUSE_SCHEMA.to_string()));
    map.insert("status".into(), Json::Str("paused".to_string()));
    map.insert("run_id".into(), Json::Str(session.meta.run_id.clone()));
    map.insert(
        "correlation_id".into(),
        Json::Str(session.meta.correlation_id.clone()),
    );
    map.insert("target".into(), Json::Str(target.target.clone()));
    map.insert(
        "target_kind".into(),
        Json::Str(target.kind.as_str().to_string()),
    );
    map.insert("paused_after".into(), Json::Str(paused_after.to_string()));
    map.insert("elapsed_ms".into(), Json::Num(elapsed_ms));
    map.insert(
        "peak_memory_bytes".into(),
        peak_memory_bytes
            .map(|n| Json::Num(n as f64))
            .unwrap_or(Json::Null),
    );
    map.insert("event_count".into(), Json::Num(session.sequence as f64));
    map.insert(
        "journal_path".into(),
        Json::Str(session.paths.events.to_string_lossy().into_owned()),
    );
    map.insert(
        "resume_command".into(),
        Json::Str(format!("tekmerion runs resume {}", session.meta.run_id)),
    );
    map.insert(
        "note".into(),
        Json::Str(
            "paused at a consistent stage/role boundary; resume verifies spec/input digests first and re-executes certificate stages (no partial verdict or unverified stage state is cached)"
                .to_string(),
        ),
    );
    Json::Obj(map)
}

// ---------------------------------------------------------------------------
// Resume / runs commands
// ---------------------------------------------------------------------------

pub fn resume_cli(opts: VerifyOptions, selector: &str) -> i32 {
    let store = RunStore::new(&opts.state_dir);
    let renderer_opts = opts.render_options();
    let mut renderer = build_verify_renderer(renderer_opts, &opts);
    let (meta, paths) = match flight_recorder::resolve_selector(&store, selector) {
        Ok(found) => found,
        Err(error) => {
            render_error(&mut renderer, &error);
            return error.class.exit_code();
        }
    };
    if meta.status == "completed" {
        match store.read_result(&paths) {
            Ok(Some(result)) => {
                let exit_code = result
                    .get("exit_code")
                    .and_then(|v| match v {
                        Json::Num(n) => Some(*n as i32),
                        _ => None,
                    })
                    .unwrap_or(0);
                renderer.on_json_document(&result);
                return exit_code;
            }
            _ => {
                let error = StructuredError::new(
                    crate::tools::observability::ErrorClass::Internal,
                    format!("completed run {} has no readable result.json", meta.run_id),
                );
                render_error(&mut renderer, &error);
                return error.class.exit_code();
            }
        }
    }
    // Reconstruct options from the stored spec so spec_digest matches.
    let mut resumed_opts = opts.clone();
    resumed_opts.resume_run = Some(meta.run_id.clone());
    resumed_opts.pause_after = None;
    if let Some(Json::Obj(spec)) = &meta.spec {
        resumed_opts.timeout_ms = spec.get("timeout_ms").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        });
        resumed_opts.memory_limit_bytes = spec.get("memory_limit_bytes").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        });
        resumed_opts.cpu_limit_ms = spec.get("cpu_limit_ms").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        });
        resumed_opts.stall_ms = spec.get("stall_ms").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        });
        resumed_opts.kind = Some(meta.target_kind.clone());
    }
    let target_input = meta.target.clone();
    let render_opts = resumed_opts.render_options();
    let fallback_opts = resumed_opts.clone();
    let renderer = build_verify_renderer(render_opts, &resumed_opts);
    match execute_verification(resumed_opts, &target_input, renderer) {
        Ok(outcome) => outcome_exit_code(&outcome),
        Err(error) => {
            let mut renderer = build_verify_renderer(
                RenderOptions::detect(OutputFormat::Human, false, false, None, false, false),
                &fallback_opts,
            );
            render_error(&mut renderer, &error);
            error.class.exit_code()
        }
    }
}

pub fn list_runs_json(store: &RunStore) -> Result<Json, StructuredError> {
    let runs = store.list_runs().map_err(|message| {
        StructuredError::new(crate::tools::observability::ErrorClass::Internal, message)
    })?;
    let mut items = Vec::new();
    for (meta, paths) in runs {
        let mut map = BTreeMap::new();
        map.insert("run_id".into(), Json::Str(meta.run_id.clone()));
        map.insert(
            "correlation_id".into(),
            Json::Str(meta.correlation_id.clone()),
        );
        map.insert("operation".into(), Json::Str(meta.operation.clone()));
        map.insert("target".into(), Json::Str(meta.target.clone()));
        map.insert("target_kind".into(), Json::Str(meta.target_kind.clone()));
        map.insert("status".into(), Json::Str(meta.status.clone()));
        map.insert(
            "verdict".into(),
            meta.verdict.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        map.insert(
            "exit_code".into(),
            meta.exit_code
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        map.insert(
            "started_unix_ms".into(),
            Json::Num(meta.started_unix_ms as f64),
        );
        map.insert(
            "updated_unix_ms".into(),
            Json::Num(meta.updated_unix_ms as f64),
        );
        map.insert("spec_digest".into(), Json::Str(meta.spec_digest.clone()));
        map.insert(
            "input_digest".into(),
            meta.input_digest
                .clone()
                .map(Json::Str)
                .unwrap_or(Json::Null),
        );
        if let Ok(events) = store.read_events(&paths) {
            map.insert("event_count".into(), Json::Num(events.len() as f64));
            map.insert(
                "last_event".into(),
                events
                    .last()
                    .map(|event| Json::Str(event.event.clone()))
                    .unwrap_or(Json::Null),
            );
        }
        map.insert(
            "journal_path".into(),
            Json::Str(paths.events.to_string_lossy().into_owned()),
        );
        items.push(Json::Obj(map));
    }
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.runs-list/1".to_string()),
    );
    map.insert(
        "state_dir".into(),
        Json::Str(store.root.to_string_lossy().into_owned()),
    );
    map.insert("runs".into(), Json::Arr(items));
    Ok(Json::Obj(map))
}

pub fn inspect_run_json(
    store: &RunStore,
    selector: &str,
    include_events: bool,
    replay: bool,
    repo_root: &Path,
    include_critical_path: bool,
) -> Result<Json, StructuredError> {
    let resolved = flight_recorder::resolve_selector_lenient(store, selector)?;
    let meta = resolved.meta;
    let paths = resolved.paths;
    let report = store.journal_report(&paths);
    let events = report.events.clone();
    let result = store.read_result(&paths).ok().flatten();
    let authoritative = report.is_authoritative();
    let replay_doc = match replay_events(&events) {
        Ok(doc) => doc,
        Err(error) => Json::object([
            ("schema", Json::Str("tekmerion.run-replay/1".to_string())),
            ("available", Json::Bool(false)),
            ("reason", Json::Str(error)),
        ]),
    };
    let replay_matches = if authoritative {
        compare_replay_with_result(&replay_doc, result.as_ref())
    } else {
        Json::object([
            ("match", Json::Bool(false)),
            (
                "reason",
                Json::Str(format!(
                    "journal status is {}; replay is not authoritative evidence",
                    report.status.as_str()
                )),
            ),
        ])
    };
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.run-inspect/1".to_string()),
    );
    map.insert("meta".into(), meta.to_json());
    map.insert(
        "meta_status".into(),
        Json::Str(resolved.meta_status.clone()),
    );
    map.insert(
        "meta_error".into(),
        resolved
            .meta_error
            .clone()
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    map.insert(
        "journal_status".into(),
        Json::Str(report.status.as_str().to_string()),
    );
    map.insert("journal_complete".into(), Json::Bool(report.is_complete()));
    map.insert("authoritative".into(), Json::Bool(authoritative));
    map.insert(
        "journal_issues".into(),
        Json::Arr(report.issues.iter().cloned().map(Json::Str).collect()),
    );
    map.insert(
        "journal_path".into(),
        Json::Str(paths.events.to_string_lossy().into_owned()),
    );
    map.insert(
        "journal_sha256".into(),
        store
            .journal_sha256(&paths)
            .map(Json::Str)
            .unwrap_or(Json::Null),
    );
    map.insert("event_count".into(), Json::Num(events.len() as f64));
    map.insert(
        "complete_line_count".into(),
        Json::Num(report.complete_line_count as f64),
    );
    if include_events {
        map.insert(
            "events".into(),
            Json::Arr(events.iter().map(ExecutionEvent::to_json).collect()),
        );
    }
    if replay {
        map.insert("replay".into(), replay_doc);
        map.insert("replay_matches_result".into(), replay_matches);
    }
    if include_critical_path {
        let critical = flight_recorder::build_critical_path(
            repo_root,
            &meta,
            &paths,
            &events,
            if authoritative { result.as_ref() } else { None },
        );
        map.insert("critical_path".into(), critical);
    }
    let reused_from = result
        .as_ref()
        .and_then(|r| r.get("reused_from"))
        .cloned()
        .or_else(|| meta.reused_from.clone().map(Json::Str))
        .unwrap_or(Json::Null);
    map.insert("reused_from".into(), reused_from);
    map.insert(
        "verdict".into(),
        if authoritative {
            result
                .as_ref()
                .and_then(|r| r.get("verdict"))
                .cloned()
                .unwrap_or(Json::Null)
        } else {
            Json::Null
        },
    );
    map.insert(
        "recorded_verdict".into(),
        result
            .as_ref()
            .and_then(|r| r.get("verdict"))
            .cloned()
            .unwrap_or(Json::Null),
    );
    map.insert(
        "reconstructed".into(),
        flight_recorder::reconstruct_summary(&events, result.as_ref(), authoritative),
    );
    map.insert("result".into(), result.unwrap_or(Json::Null));
    Ok(Json::Obj(map))
}

fn compare_replay_with_result(replay: &Json, result: Option<&Json>) -> Json {
    let Some(result) = result else {
        let mut map = BTreeMap::new();
        map.insert("match".into(), Json::Bool(false));
        map.insert(
            "reason".into(),
            Json::Str("no result.json for this run yet".to_string()),
        );
        return Json::Obj(map);
    };
    if result.get("schema").and_then(Json::as_str) == Some(PAUSE_SCHEMA) {
        let pause_events = result.get("event_count").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        });
        let replay_events_count = replay.get("event_count").and_then(|v| match v {
            Json::Num(n) => Some(*n as u64),
            _ => None,
        });
        let run_id_match = result.get("run_id").and_then(Json::as_str)
            == replay.get("run_id").and_then(Json::as_str);
        let match_value =
            pause_events.is_some() && pause_events == replay_events_count && run_id_match;
        let mut checks = BTreeMap::new();
        checks.insert("run_id".into(), Json::Bool(run_id_match));
        checks.insert(
            "pause_event_count".into(),
            Json::Bool(pause_events.is_some() && pause_events == replay_events_count),
        );
        let mut map = BTreeMap::new();
        map.insert("match".into(), Json::Bool(match_value));
        map.insert("checks".into(), Json::Obj(checks));
        if !match_value {
            map.insert(
                "reason".into(),
                Json::Str(
                    "paused run replay did not reconstruct the recorded pause state".to_string(),
                ),
            );
        }
        return Json::Obj(map);
    }
    let Some(verdict_event) = replay.get("verdict_event") else {
        let mut map = BTreeMap::new();
        map.insert("match".into(), Json::Bool(false));
        map.insert(
            "reason".into(),
            Json::Str("journal has no verdict event".to_string()),
        );
        return Json::Obj(map);
    };
    let replay_summary = verdict_event.get("metrics").and_then(|m| m.get("verdict"));
    let result_verdict = result.get("verdict").and_then(Json::as_str);
    let replay_verdict = replay_summary
        .and_then(|s| s.get("verdict"))
        .and_then(Json::as_str);
    let result_telemetry = result.get("telemetry");
    let replay_telemetry = replay.get("telemetry");
    let mut checks = BTreeMap::new();
    let verdict_match = result_verdict.is_some() && result_verdict == replay_verdict;
    checks.insert("verdict".into(), Json::Bool(verdict_match));
    let telemetry_match = result_telemetry.is_some()
        && replay_telemetry.is_some()
        && json::encode(result_telemetry.unwrap()) == json::encode(replay_telemetry.unwrap());
    checks.insert("telemetry".into(), Json::Bool(telemetry_match));
    let reason_match = replay_summary
        .and_then(|s| s.get("reason_code"))
        .and_then(Json::as_str)
        == result
            .get("verdict_reason")
            .and_then(|r| r.get("code"))
            .and_then(Json::as_str);
    checks.insert("reason_code".into(), Json::Bool(reason_match));
    let all = verdict_match && telemetry_match && reason_match;
    let mut map = BTreeMap::new();
    map.insert("match".into(), Json::Bool(all));
    map.insert("checks".into(), Json::Obj(checks));
    if !all {
        map.insert(
            "reason".into(),
            Json::Str(format!(
                "replay/result mismatch: result_verdict={:?} replay_verdict={:?}",
                result_verdict, replay_verdict
            )),
        );
    }
    Json::Obj(map)
}

pub fn compare_runs_json(store: &RunStore, a: &str, b: &str) -> Result<Json, StructuredError> {
    let mut summaries = Vec::new();
    for selector in [a, b] {
        let (meta, paths) = flight_recorder::resolve_selector(store, selector)?;
        let events = store.read_events(&paths).ok();
        let result = store.read_result(&paths).ok().flatten();
        let mut item = BTreeMap::new();
        item.insert("run_id".into(), Json::Str(meta.run_id.clone()));
        item.insert("status".into(), Json::Str(meta.status.clone()));
        item.insert(
            "verdict".into(),
            meta.verdict.clone().map(Json::Str).unwrap_or(Json::Null),
        );
        item.insert(
            "exit_code".into(),
            meta.exit_code
                .map(|n| Json::Num(n as f64))
                .unwrap_or(Json::Null),
        );
        item.insert("target".into(), Json::Str(meta.target.clone()));
        item.insert("target_kind".into(), Json::Str(meta.target_kind.clone()));
        item.insert(
            "input_digest".into(),
            Json::Str(meta.input_digest.clone().unwrap_or_default()),
        );
        item.insert("spec_digest".into(), Json::Str(meta.spec_digest.clone()));
        item.insert(
            "event_count".into(),
            Json::Num(events.as_ref().map(|e| e.len()).unwrap_or(0) as f64),
        );
        item.insert(
            "started_unix_ms".into(),
            Json::Num(meta.started_unix_ms as f64),
        );
        if let Some(result) = result {
            for key in ["schema", "duration_ms", "peak_memory_bytes", "receipt_hash"] {
                if let Some(value) = result.get(key) {
                    item.insert(key.to_string(), value.clone());
                }
            }
            if let Some(reason) = result.get("verdict_reason").and_then(|r| r.get("code")) {
                item.insert("reason_code".into(), reason.clone());
            }
        }
        summaries.push(Json::Obj(item));
    }
    let left = summaries.first().cloned().unwrap_or(Json::Null);
    let right = summaries.get(1).cloned().unwrap_or(Json::Null);
    let mut differences = Vec::new();
    for key in [
        "status",
        "verdict",
        "exit_code",
        "reason_code",
        "target",
        "target_kind",
        "input_digest",
        "spec_digest",
        "event_count",
    ] {
        let a_val = left.get(key).cloned().unwrap_or(Json::Null);
        let b_val = right.get(key).cloned().unwrap_or(Json::Null);
        if json::encode(&a_val) != json::encode(&b_val) {
            let mut diff = BTreeMap::new();
            diff.insert("field".into(), Json::Str(key.to_string()));
            diff.insert("a".into(), a_val);
            diff.insert("b".into(), b_val);
            differences.push(Json::Obj(diff));
        }
    }
    let same_verdict = json::encode(left.get("verdict").unwrap_or(&Json::Null))
        == json::encode(right.get("verdict").unwrap_or(&Json::Null));
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.run-compare/1".to_string()),
    );
    map.insert("a".into(), left);
    map.insert("b".into(), right);
    map.insert("differences".into(), Json::Arr(differences));
    map.insert("same_verdict".into(), Json::Bool(same_verdict));
    Ok(Json::Obj(map))
}

pub fn render_compare_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str("run comparison\n");
    for side in ["a", "b"] {
        if let Some(run) = doc.get(side) {
            out.push_str(&format!(
                "  {side}: {} status={} verdict={} exit={} events={}\n",
                run.get("run_id").and_then(Json::as_str).unwrap_or("?"),
                run.get("status").and_then(Json::as_str).unwrap_or("?"),
                run.get("verdict")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "-".to_string()),
                run.get("exit_code")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "-".to_string()),
                run.get("event_count")
                    .map(coverage::json_display)
                    .unwrap_or_default()
            ));
        }
    }
    out.push_str(&format!(
        "  same_verdict={}\n",
        doc.get("same_verdict")
            .map(coverage::json_display)
            .unwrap_or_else(|| "?".to_string())
    ));
    if let Some(Json::Arr(diffs)) = doc.get("differences") {
        out.push_str(&format!("  differences ({}):\n", diffs.len()));
        for diff in diffs {
            out.push_str(&format!(
                "    {}: a={} b={}\n",
                diff.get("field").and_then(Json::as_str).unwrap_or("?"),
                diff.get("a")
                    .map(coverage::json_display)
                    .unwrap_or_default(),
                diff.get("b")
                    .map(coverage::json_display)
                    .unwrap_or_default()
            ));
        }
    }
    out
}

pub fn replay_run_json(store: &RunStore, selector: &str) -> Result<Json, StructuredError> {
    let resolved = flight_recorder::resolve_selector_lenient(store, selector)?;
    let meta = resolved.meta;
    let paths = resolved.paths;
    let report = store.journal_report(&paths);
    let events = report.events.clone();
    let authoritative = report.is_authoritative();
    let replay_doc = match replay_events(&events) {
        Ok(doc) => doc,
        Err(error) => Json::object([
            ("schema", Json::Str("tekmerion.run-replay/1".to_string())),
            ("available", Json::Bool(false)),
            ("reason", Json::Str(error)),
        ]),
    };
    let result = store.read_result(&paths).ok().flatten();
    let comparison = if authoritative {
        compare_replay_with_result(&replay_doc, result.as_ref())
    } else {
        Json::object([
            ("match", Json::Bool(false)),
            (
                "reason",
                Json::Str(format!(
                    "journal status is {}; replay is not authoritative evidence",
                    report.status.as_str()
                )),
            ),
        ])
    };
    let mut map = BTreeMap::new();
    map.insert(
        "schema".into(),
        Json::Str("tekmerion.run-replay-envelope/1".to_string()),
    );
    map.insert("run_id".into(), Json::Str(meta.run_id));
    map.insert(
        "journal_status".into(),
        Json::Str(report.status.as_str().to_string()),
    );
    map.insert("journal_complete".into(), Json::Bool(report.is_complete()));
    map.insert("authoritative".into(), Json::Bool(authoritative));
    map.insert(
        "journal_issues".into(),
        Json::Arr(report.issues.iter().cloned().map(Json::Str).collect()),
    );
    map.insert(
        "reconstructed".into(),
        flight_recorder::reconstruct_summary(&events, result.as_ref(), authoritative),
    );
    map.insert("replay".into(), replay_doc);
    map.insert("comparison".into(), comparison);
    Ok(Json::Obj(map))
}

pub fn render_runs_human(list: &Json) -> String {
    let mut out = String::new();
    let state_dir = list.get("state_dir").and_then(Json::as_str).unwrap_or("");
    out.push_str(&format!("state_dir: {state_dir}\n"));
    let runs: Vec<Json> = list
        .get("runs")
        .and_then(Json::as_array)
        .map(|slice| slice.to_vec())
        .unwrap_or_default();
    if runs.is_empty() {
        out.push_str("runs: none\n");
        return out;
    }
    out.push_str("run_id | status | verdict | exit | target_kind | target | updated_unix_ms\n");
    for run in runs {
        out.push_str(&format!(
            "{} | {} | {} | {} | {} | {} | {}\n",
            run.get("run_id").and_then(Json::as_str).unwrap_or("?"),
            run.get("status").and_then(Json::as_str).unwrap_or("?"),
            run.get("verdict")
                .map(coverage::json_display)
                .unwrap_or_else(|| "-".to_string()),
            run.get("exit_code")
                .map(coverage::json_display)
                .unwrap_or_else(|| "-".to_string()),
            run.get("target_kind").and_then(Json::as_str).unwrap_or("?"),
            run.get("target").and_then(Json::as_str).unwrap_or("?"),
            run.get("updated_unix_ms")
                .map(coverage::json_display)
                .unwrap_or_default()
        ));
    }
    out
}

pub fn render_inspect_human(inspect: &Json, verbose: bool) -> String {
    render_inspect_human_with_ascii(inspect, verbose, false)
}

pub fn render_inspect_human_with_ascii(inspect: &Json, verbose: bool, ascii: bool) -> String {
    render_inspect_human_with_options(
        inspect,
        verbose,
        &flight_recorder::TreeRenderOptions::new(ascii),
    )
}

pub fn render_inspect_human_with_options(
    inspect: &Json,
    verbose: bool,
    tree: &flight_recorder::TreeRenderOptions,
) -> String {
    let mut out = String::new();
    if let Some(meta) = inspect.get("meta") {
        out.push_str(&format!(
            "run {} status={} verdict={} exit={}\n",
            meta.get("run_id").and_then(Json::as_str).unwrap_or("?"),
            meta.get("status").and_then(Json::as_str).unwrap_or("?"),
            meta.get("verdict")
                .map(coverage::json_display)
                .unwrap_or_else(|| "-".to_string()),
            meta.get("exit_code")
                .map(coverage::json_display)
                .unwrap_or_else(|| "-".to_string())
        ));
        out.push_str(&format!(
            "  operation={} target={} kind={}\n",
            meta.get("operation").and_then(Json::as_str).unwrap_or("?"),
            meta.get("target").and_then(Json::as_str).unwrap_or("?"),
            meta.get("target_kind")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
        out.push_str(&format!(
            "  spec_digest={} input_digest={}\n",
            meta.get("spec_digest")
                .and_then(Json::as_str)
                .unwrap_or("?"),
            meta.get("input_digest")
                .map(coverage::json_display)
                .unwrap_or_else(|| "-".to_string())
        ));
    }
    out.push_str(&format!(
        "  events={} journal={} journal_sha256={}\n",
        inspect
            .get("event_count")
            .map(coverage::json_display)
            .unwrap_or_default(),
        inspect
            .get("journal_path")
            .and_then(Json::as_str)
            .unwrap_or("?"),
        inspect
            .get("journal_sha256")
            .map(coverage::json_display)
            .unwrap_or_else(|| "-".to_string())
    ));
    if let Some(replay) = inspect.get("replay") {
        out.push_str(&format!(
            "  replay: events={} completed_phases={} stalls={} matches={}\n",
            replay
                .get("event_count")
                .map(coverage::json_display)
                .unwrap_or_default(),
            replay
                .get("completed_phases")
                .map(coverage::json_display)
                .unwrap_or_default(),
            replay
                .get("stall_count")
                .map(coverage::json_display)
                .unwrap_or_default(),
            inspect
                .get("replay_matches_result")
                .map(coverage::json_display)
                .unwrap_or_default()
        ));
        if verbose {
            out.push_str(&format!("  replay_doc: {}\n", json::encode(replay)));
        }
    }
    if let Some(events) = inspect.get("events").and_then(Json::as_array) {
        out.push_str("events:\n");
        for event in events {
            out.push_str(&format!(
                "  #{} {} phase={} detail={}\n",
                event
                    .get("sequence")
                    .map(coverage::json_display)
                    .unwrap_or_default(),
                event.get("event").and_then(Json::as_str).unwrap_or("?"),
                event.get("phase").and_then(Json::as_str).unwrap_or("?"),
                event.get("detail").and_then(Json::as_str).unwrap_or("-")
            ));
        }
    }
    if let Some(result) = inspect.get("result") {
        if result != &Json::Null {
            out.push_str(&format!(
                "result_verdict={} receipt_hash={}\n",
                result.get("verdict").and_then(Json::as_str).unwrap_or("?"),
                result
                    .get("receipt_hash")
                    .and_then(Json::as_str)
                    .unwrap_or("?")
            ));
            if let Some(reuse) = result.get("execution_reuse") {
                out.push_str(&format!(
                    "  execution_reuse: decision={} reason={}\n",
                    reuse.get("decision").and_then(Json::as_str).unwrap_or("?"),
                    reuse.get("reason").and_then(Json::as_str).unwrap_or("-")
                ));
            }
        }
    }
    if let Some(critical) = inspect.get("critical_path") {
        out.push_str(&flight_recorder::render_critical_path_tree_with(
            critical, tree,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_preflight_fails_closed_when_sampling_is_unavailable() {
        let reasons = memory_budget_preflight_reasons(
            &proc::MemSample::default(),
            &proc::SystemMemory {
                total_bytes: None,
                available_bytes: None,
            },
            1024 * 1024,
        );
        assert_eq!(reasons.len(), 1);
        assert!(reasons[0].contains("cannot be enforced"));
        assert!(reasons[0].contains("fail-closed"));
    }

    #[test]
    fn cpu_preflight_fails_closed_when_sampling_is_unavailable() {
        let message =
            cpu_budget_preflight_problem(None, 100).expect("missing CPU sampling must fail closed");
        assert!(message.contains("cannot be enforced"));
        assert!(message.contains("fail-closed"));
        assert!(cpu_budget_preflight_problem(Some(99), 100).is_none());
        assert!(cpu_budget_preflight_problem(Some(100), 100).is_some());
    }

    #[test]
    fn memory_preflight_still_reports_real_overages() {
        let sample = proc::MemSample {
            rss_bytes: Some(4096),
            ..proc::MemSample::default()
        };
        let system = proc::SystemMemory {
            total_bytes: Some(8192),
            available_bytes: Some(2048),
        };
        let reasons = memory_budget_preflight_reasons(&sample, &system, 3000);
        assert_eq!(reasons.len(), 2);
        assert!(reasons
            .iter()
            .any(|reason| reason.contains("already exceeds")));
        assert!(reasons
            .iter()
            .any(|reason| reason.contains("available system memory")));
    }
}
