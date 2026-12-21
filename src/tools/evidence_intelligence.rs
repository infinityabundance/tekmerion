//! Evidence impact/counterfactual queries, read-only workspace-vs-git evidence
//! diff, and portable evidence inspection/export (T11.133.9).
//! **Not on the verdict path.**
//!
//! Everything here is read-only. Git access uses plumbing commands with
//! `--no-optional-locks`. Committed ledgers are the only source of dependency
//! facts; consequences derived from heuristic frontier/lattice mappings are
//! labelled `predicted`, recorded facts are labelled `established`, and
//! unavailable data is reported with an explicit reason instead of invented.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::claim as claim_mod;
use crate::tools::coverage::{self, CoverageRow};
use crate::tools::coverage_lattice;
use crate::tools::estimator::ProfileStore;
use crate::tools::evidence_bundle;
use crate::tools::failure_explain::{self, FailureRecord};
use crate::tools::json::{self, Json};
use crate::tools::observability::{ErrorClass, StructuredError};
use crate::tools::refcheck;
use crate::tools::sha256;

pub const DIFF_SCHEMA: &str = "tekmerion.evidence-diff/1";
pub const IMPACT_SCHEMA: &str = "tekmerion.evidence-impact/1";
pub const PORTABLE_SCHEMA: &str = "tekmerion.evidence-portable/1";

const ITEM_CAP: usize = 25;
const DEFAULT_PAYLOAD_CAP: usize = 65_536;

// ---------------------------------------------------------------------------
// Small JSON / filesystem helpers
// ---------------------------------------------------------------------------

fn s(text: impl Into<String>) -> Json {
    Json::Str(text.into())
}

fn n(value: usize) -> Json {
    Json::Num(value as f64)
}

fn n64(value: u64) -> Json {
    Json::Num(value as f64)
}

fn nullable_str(value: Option<&str>) -> Json {
    value.map(s).unwrap_or(Json::Null)
}

fn bounded(items: Vec<Json>, cap: usize) -> (Json, usize) {
    let total = items.len();
    let omitted = total.saturating_sub(cap);
    (Json::Arr(items.into_iter().take(cap).collect()), omitted)
}

fn section(
    available: bool,
    count: usize,
    items: Vec<Json>,
    source: &str,
    label: &str,
    reason: Option<String>,
) -> Json {
    let (shown, omitted) = bounded(items, ITEM_CAP);
    let mut map = BTreeMap::new();
    map.insert("available".into(), Json::Bool(available));
    map.insert("count".into(), n(count));
    map.insert("items".into(), shown);
    map.insert("omitted".into(), n(omitted));
    map.insert("source".into(), s(source));
    map.insert("label".into(), s(label));
    map.insert("reason".into(), reason.map(s).unwrap_or(Json::Null));
    Json::Obj(map)
}

fn unavailable_section(source: &str, label: &str, reason: &str) -> Json {
    section(
        false,
        0,
        Vec::new(),
        source,
        label,
        Some(reason.to_string()),
    )
}

fn relative_display(repo: &Path, path: &Path) -> String {
    path.strip_prefix(repo)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

fn is_protected_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    normalized.contains(".bench/ml_files")
        || (normalized.contains(".bench/s2n-bignum/") && normalized.contains("/proofs"))
        || (normalized.contains(".bench/toplevel-thms/") && normalized.ends_with(".ml"))
        || normalized == ".bench/ml_files"
}

fn safe_read(path: &Path) -> Result<Vec<u8>, String> {
    let display = path.to_string_lossy();
    if is_protected_path(&display) {
        return Err(format!("protected path refused: {display}"));
    }
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn file_identity(repo: &Path, path: &Path, bytes: &[u8]) -> Json {
    Json::object([
        ("path", s(relative_display(repo, path))),
        ("bytes", n(bytes.len())),
        ("sha256", s(sha256::hex(bytes))),
    ])
}

fn value_as_u64(value: Option<&Json>) -> Option<u64> {
    match value {
        Some(Json::Num(number)) if number.is_finite() && *number >= 0.0 => Some(*number as u64),
        Some(Json::Int(number)) if *number >= 0 => Some(*number as u64),
        Some(Json::UInt(number)) => Some(*number),
        _ => None,
    }
}

fn value_as_f64(value: Option<&Json>) -> Option<f64> {
    value.and_then(Json::as_f64)
}

fn json_string(value: &Json, key: &str) -> Option<String> {
    value.get(key).and_then(Json::as_str).map(str::to_string)
}

fn json_bool(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn read_json_file(path: &Path) -> Option<(Vec<u8>, Json)> {
    let bytes = safe_read(path).ok()?;
    let value = json::parse(&bytes).ok()?;
    Some((bytes, value))
}

fn resolve_repo_path(repo: &Path, target: &str) -> Option<PathBuf> {
    let candidate = Path::new(target.trim());
    if candidate.is_absolute() {
        return candidate.exists().then(|| candidate.to_path_buf());
    }
    let from_repo = repo.join(candidate);
    if from_repo.exists() {
        return Some(from_repo);
    }
    let from_cwd = PathBuf::from(candidate);
    if from_cwd.exists() {
        return Some(from_cwd);
    }
    None
}

// ---------------------------------------------------------------------------
// Git plumbing (read-only)
// ---------------------------------------------------------------------------

fn run_git(repo: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo)
        .arg("--no-pager")
        .arg("-c")
        .arg("core.quotepath=off")
        .args(args)
        .output()
        .map_err(|error| format!("git unavailable: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!(
                "git {} failed with status {}",
                args.join(" "),
                output.status
            )
        } else {
            stderr
        });
    }
    Ok(output.stdout)
}

fn ensure_git_work_tree(repo: &Path) -> Result<(), StructuredError> {
    let output = run_git(repo, &["rev-parse", "--is-inside-work-tree"]).map_err(|message| {
        StructuredError::new(
            ErrorClass::Refused,
            format!("diff --against requires a git work tree: {message}"),
        )
        .with_recovery("run from a git repository checkout or omit --against")
        .with_detail(Json::object([
            ("reason_code", Json::Str("not-a-git-repository".to_string())),
            ("repository", Json::Str(repo.to_string_lossy().into_owned())),
        ]))
    })?;
    let text = String::from_utf8_lossy(&output);
    if text.trim() != "true" {
        return Err(StructuredError::new(
            ErrorClass::Refused,
            format!("{} is not a git work tree", repo.display()),
        )
        .with_recovery("run from a git repository checkout or omit --against")
        .with_detail(Json::object([(
            "reason_code",
            Json::Str("not-a-git-repository".to_string()),
        )])));
    }
    Ok(())
}

fn resolve_git_ref(repo: &Path, reference: &str) -> Result<String, StructuredError> {
    if reference.trim().is_empty() || reference.trim().starts_with('-') || reference.contains('\0')
    {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!("invalid git ref {reference:?}"),
        )
        .with_recovery("example: --against HEAD")
        .with_detail(Json::object([(
            "reason_code",
            Json::Str("invalid-git-ref".to_string()),
        )])));
    }
    let spec = format!("{}^{{commit}}", reference.trim());
    let output =
        run_git(repo, &["rev-parse", "--verify", "--quiet", &spec]).map_err(|message| {
            StructuredError::new(
                ErrorClass::NotFound,
                format!("unknown git ref {reference:?}: {message}"),
            )
            .with_recovery("check the branch/tag/commit name (e.g. --against HEAD)")
            .with_detail(Json::object([
                ("reason_code", Json::Str("unknown-git-ref".to_string())),
                ("ref", Json::Str(reference.to_string())),
            ]))
        })?;
    let sha = String::from_utf8_lossy(&output).trim().to_string();
    if sha.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::NotFound,
            format!("unknown git ref {reference:?}"),
        )
        .with_detail(Json::object([
            ("reason_code", Json::Str("unknown-git-ref".to_string())),
            ("ref", Json::Str(reference.to_string())),
        ])));
    }
    Ok(sha)
}

fn git_tree_paths(repo: &Path, sha: &str) -> Result<Vec<String>, StructuredError> {
    let output =
        run_git(repo, &["ls-tree", "-r", "--name-only", "-z", sha]).map_err(|message| {
            StructuredError::new(
                ErrorClass::Refused,
                format!("cannot list ref tree: {message}"),
            )
        })?;
    let mut paths: Vec<String> = output
        .split(|byte| *byte == 0)
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

fn git_changed_paths(repo: &Path, sha: &str) -> Result<BTreeMap<String, char>, StructuredError> {
    let mut changed: BTreeMap<String, char> = BTreeMap::new();
    let diff = run_git(
        repo,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            "--no-ext-diff",
            sha,
            "--",
        ],
    )
    .map_err(|message| {
        StructuredError::new(
            ErrorClass::Refused,
            format!("cannot diff workspace against ref: {message}"),
        )
    })?;
    for line in String::from_utf8_lossy(&diff).lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, '\t');
        let status = parts
            .next()
            .unwrap_or("")
            .trim()
            .chars()
            .next()
            .unwrap_or('M');
        let path = parts.next().unwrap_or("").to_string();
        if path.is_empty() {
            continue;
        }
        let code = match status {
            'A' => 'A',
            'D' => 'D',
            'T' => 'T',
            'M' => 'M',
            _ => 'M',
        };
        changed.insert(path, code);
    }
    // Untracked files are part of the current workspace evidence state.
    let untracked =
        run_git(repo, &["ls-files", "--others", "--exclude-standard", "-z"]).unwrap_or_default();
    for chunk in untracked.split(|byte| *byte == 0) {
        if chunk.is_empty() {
            continue;
        }
        let path = String::from_utf8_lossy(chunk).into_owned();
        changed.entry(path).or_insert('A');
    }
    Ok(changed)
}

fn git_show(repo: &Path, sha: &str, path: &str) -> Option<Vec<u8>> {
    run_git(repo, &["show", &format!("{sha}:{path}")]).ok()
}

fn git_blob_size(repo: &Path, sha: &str, path: &str) -> Option<u64> {
    let output = run_git(repo, &["cat-file", "-s", &format!("{sha}:{path}")]).ok()?;
    String::from_utf8_lossy(&output).trim().parse::<u64>().ok()
}

// ---------------------------------------------------------------------------
// Evidence path classification (shared by diff)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EvidenceCategory {
    Certificate,
    EvidenceBundle,
    Claim,
    CoverageLedger,
    DependencyRecord,
    AssumptionLedger,
    ConstructionRecord,
    FailureRecord,
    Irrelevant,
}

impl EvidenceCategory {
    fn name(self) -> &'static str {
        match self {
            EvidenceCategory::Certificate => "certificate",
            EvidenceCategory::EvidenceBundle => "evidence-bundle",
            EvidenceCategory::Claim => "claim",
            EvidenceCategory::CoverageLedger => "coverage-ledger",
            EvidenceCategory::DependencyRecord => "dependency-record",
            EvidenceCategory::AssumptionLedger => "assumption-ledger",
            EvidenceCategory::ConstructionRecord => "construction-record",
            EvidenceCategory::FailureRecord => "failure-record",
            EvidenceCategory::Irrelevant => "irrelevant",
        }
    }
}

fn classify_evidence_path(path: &str) -> EvidenceCategory {
    let p = path.replace('\\', "/");
    if p.ends_with(".cert") {
        return EvidenceCategory::Certificate;
    }
    if p.starts_with("research/evidence/") {
        return EvidenceCategory::EvidenceBundle;
    }
    if p.ends_with(".claim.json") || p.starts_with("research/assessments/claims/") {
        return EvidenceCategory::Claim;
    }
    if p == "research/assumptions.json" {
        return EvidenceCategory::AssumptionLedger;
    }
    if p == "research/axis-a/coverage.csv"
        || p == "research/axis-a/coverage-summary.json"
        || p == "research/axis-a/coverage-lattice.csv"
        || p == "research/axis-a/families.csv"
        || p == "research/axis-a/coverage-frontier.json"
        || p == "research/axis-a/coverage-by-family.csv"
        || p == "research/axis-a/coverage-by-op.csv"
        || p == "research/axis-a/artifact-bindings.csv"
        || p == "research/axis-a/current-emission.csv"
        || p == "research/axis-a/evidence-dimensions.csv"
        || p == "research/axis-a/evidence-keys.csv"
        || p == "research/axis-a/evidence-record-completeness.json"
    {
        return EvidenceCategory::CoverageLedger;
    }
    if p.starts_with("research/axis-a/construction-records/") {
        return EvidenceCategory::ConstructionRecord;
    }
    if p.starts_with("research/failures/") {
        return EvidenceCategory::FailureRecord;
    }
    if p.starts_with("research/axis-a/")
        && (p.contains("dependency") || p.ends_with("capability-dependency-graph.json"))
    {
        return EvidenceCategory::DependencyRecord;
    }
    if p.starts_with("research/evidence/") {
        return EvidenceCategory::EvidenceBundle;
    }
    EvidenceCategory::Irrelevant
}

// ---------------------------------------------------------------------------
// diff --against
// ---------------------------------------------------------------------------

fn parse_coverage_bytes(bytes: &[u8]) -> Option<Vec<CoverageRow>> {
    let text = std::str::from_utf8(bytes).ok()?;
    coverage::parse_rows(text).ok()
}

fn coverage_row_map(rows: &[CoverageRow]) -> BTreeMap<String, &CoverageRow> {
    rows.iter().map(|row| (row.task.clone(), row)).collect()
}

fn row_to_json(row: &CoverageRow) -> Json {
    row.to_json()
}

fn collect_memory_metrics(value: &Json, prefix: &str, out: &mut BTreeMap<String, u64>) {
    match value {
        Json::Obj(map) => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                if matches!(
                    key.as_str(),
                    "peak_memory_bytes"
                        | "memory_bytes"
                        | "estimated_peak_memory_bytes"
                        | "max_memory_bytes"
                        | "required_memory_bytes"
                ) {
                    if let Some(bytes) = value_as_u64(Some(child)) {
                        out.insert(path.clone(), bytes);
                    }
                }
                collect_memory_metrics(child, &path, out);
            }
        }
        Json::Arr(items) => {
            for (index, child) in items.iter().enumerate() {
                let path = format!("{prefix}[{index}]");
                collect_memory_metrics(child, &path, out);
            }
        }
        _ => {}
    }
}

fn diff_coverage(
    repo: &Path,
    sha: &str,
) -> Option<(Vec<CoverageRow>, Vec<CoverageRow>, bool, String)> {
    let path = "research/axis-a/coverage.csv";
    let head_bytes = git_show(repo, sha, path);
    let current_bytes = safe_read(&repo.join(path)).ok();
    if head_bytes.is_none() && current_bytes.is_none() {
        return None;
    }
    let head_rows = head_bytes
        .as_ref()
        .and_then(|bytes| parse_coverage_bytes(bytes))
        .unwrap_or_default();
    let current_rows = current_bytes
        .as_ref()
        .and_then(|bytes| parse_coverage_bytes(bytes))
        .unwrap_or_default();
    let note = match (&head_bytes, &current_bytes) {
        (None, Some(_)) => {
            "coverage.csv is absent at the ref; all workspace rows are new".to_string()
        }
        (Some(_), None) => "coverage.csv is absent in the workspace (deleted)".to_string(),
        (Some(head), Some(current)) if parse_coverage_bytes(head).is_none() => {
            "coverage.csv at the ref is not a valid ledger; head rows treated as empty".to_string()
        }
        (Some(_), Some(_)) => String::new(),
        _ => String::new(),
    };
    Some((head_rows, current_rows, head_bytes.is_some(), note))
}

fn diff_against(repo: &Path, state_dir: &Path, against: &str) -> Result<Json, StructuredError> {
    ensure_git_work_tree(repo)?;
    let resolved = resolve_git_ref(repo, against)?;
    let head_paths = git_tree_paths(repo, &resolved)?;
    let changed_all = git_changed_paths(repo, &resolved)?;
    let mut changed: BTreeMap<String, (char, EvidenceCategory)> = BTreeMap::new();
    for (path, status) in &changed_all {
        let category = classify_evidence_path(path);
        if category != EvidenceCategory::Irrelevant {
            changed.insert(path.clone(), (*status, category));
        }
    }
    let head_relevant: BTreeSet<String> = head_paths
        .iter()
        .filter(|path| classify_evidence_path(path) != EvidenceCategory::Irrelevant)
        .cloned()
        .collect();
    let no_changes = changed.is_empty();

    // Unaffected = tracked evidence/certificate paths at ref with no change.
    let mut unaffected_certs: Vec<String> = Vec::new();
    let mut unaffected_evidence: Vec<String> = Vec::new();
    for path in &head_relevant {
        if changed.contains_key(path) {
            continue;
        }
        match classify_evidence_path(path) {
            EvidenceCategory::Certificate => unaffected_certs.push(path.clone()),
            _ => unaffected_evidence.push(path.clone()),
        }
    }
    let unaffected = Json::object([
        (
            "count",
            n(unaffected_certs.len() + unaffected_evidence.len()),
        ),
        (
            "certificates",
            Json::object([
                ("count", n(unaffected_certs.len())),
                (
                    "items",
                    Json::Arr(
                        unaffected_certs
                            .iter()
                            .take(ITEM_CAP)
                            .cloned()
                            .map(Json::Str)
                            .collect(),
                    ),
                ),
                (
                    "omitted",
                    n(unaffected_certs.len().saturating_sub(ITEM_CAP)),
                ),
            ]),
        ),
        (
            "evidence",
            Json::object([
                ("count", n(unaffected_evidence.len())),
                (
                    "items",
                    Json::Arr(
                        unaffected_evidence
                            .iter()
                            .take(ITEM_CAP)
                            .cloned()
                            .map(Json::Str)
                            .collect(),
                    ),
                ),
                (
                    "omitted",
                    n(unaffected_evidence.len().saturating_sub(ITEM_CAP)),
                ),
            ]),
        ),
        ("source", s(format!("git ls-tree -r {resolved}"))),
        (
            "note",
            s("tracked evidence/certificate paths present at the ref with no workspace change"),
        ),
    ]);

    let mut invalidated_certs: Vec<Json> = Vec::new();
    let mut invalidated_evidence: Vec<Json> = Vec::new();
    let mut recheck_items: Vec<Json> = Vec::new();
    let mut size_regressions: Vec<Json> = Vec::new();
    let mut compared_certificates = 0usize;
    let mut cert_hashes_head: BTreeMap<String, String> = BTreeMap::new();

    for (path, (status, category)) in &changed {
        let head_blob = git_show(repo, &resolved, path);
        let head_digest = head_blob.as_ref().map(|bytes| sha256::hex(bytes));
        if let Some(digest) = &head_digest {
            cert_hashes_head.insert(path.clone(), digest.clone());
        }
        let current_bytes = safe_read(&repo.join(path)).ok();
        let current_digest = current_bytes.as_ref().map(|bytes| sha256::hex(bytes));
        let before_len = head_blob
            .as_ref()
            .map(|b| b.len() as u64)
            .or_else(|| git_blob_size(repo, &resolved, path));
        let after_len = current_bytes.as_ref().map(|b| b.len() as u64);
        let status_text = match status {
            'A' => "added",
            'D' => "deleted",
            'M' => "modified",
            'T' => "type-changed",
            _ => "changed",
        };
        if *category == EvidenceCategory::Certificate {
            if *status != 'A' {
                let mut item = BTreeMap::new();
                item.insert("path".into(), s(path.as_str()));
                item.insert("status".into(), s(status_text));
                item.insert(
                    "reason".into(),
                    s("existing certificate bytes changed or disappeared vs the ref; the previous verdict cannot be assumed and a recheck is required"),
                );
                item.insert("before_sha256".into(), nullable_str(head_digest.as_deref()));
                item.insert(
                    "after_sha256".into(),
                    nullable_str(current_digest.as_deref()),
                );
                item.insert(
                    "before_bytes".into(),
                    before_len.map(n64).unwrap_or(Json::Null),
                );
                item.insert(
                    "after_bytes".into(),
                    after_len.map(n64).unwrap_or(Json::Null),
                );
                item.insert("label".into(), s("established"));
                invalidated_certs.push(Json::Obj(item));
            }
            if let (Some(before), Some(after)) = (before_len, after_len) {
                compared_certificates += 1;
                if after > before {
                    let mut item = BTreeMap::new();
                    item.insert("path".into(), s(path.as_str()));
                    item.insert("before_bytes".into(), n64(before));
                    item.insert("after_bytes".into(), n64(after));
                    item.insert("delta_bytes".into(), n64(after - before));
                    item.insert(
                        "reason".into(),
                        s("workspace certificate is larger than the ref certificate; size regression is a heuristic signal, not a verdict"),
                    );
                    item.insert("label".into(), s("established"));
                    size_regressions.push(Json::Obj(item));
                }
            }
            let reason = if *status == 'A' {
                "new certificate file has no committed verdict at the ref; run an offline check"
            } else {
                "certificate bytes changed vs the ref; run an offline recheck"
            };
            recheck_items.push(Json::object([
                ("kind", s("certificate")),
                ("path", s(path.as_str())),
                ("reason", s(reason)),
                ("label", s("established")),
            ]));
        } else {
            let reason = if *status == 'A' {
                "new evidence record is not present at the ref; initial validation may be required"
            } else {
                "evidence record changed vs the ref; derived evidence/certificates may require recheck"
            };
            if *status != 'A' {
                invalidated_evidence.push(Json::object([
                    ("path", s(path.as_str())),
                    ("category", s(category.name())),
                    ("status", s(status_text)),
                    ("before_sha256", nullable_str(head_digest.as_deref())),
                    ("after_sha256", nullable_str(current_digest.as_deref())),
                    ("reason", s(reason)),
                    ("label", s("established")),
                ]));
            }
            recheck_items.push(Json::object([
                ("kind", s(category.name())),
                ("path", s(path.as_str())),
                ("reason", s(reason)),
                ("label", s("established")),
            ]));
        }
    }
    invalidated_certs.sort_by(|a, b| {
        json_string(a, "path")
            .unwrap_or_default()
            .cmp(&json_string(b, "path").unwrap_or_default())
    });
    invalidated_evidence.sort_by(|a, b| {
        json_string(a, "path")
            .unwrap_or_default()
            .cmp(&json_string(b, "path").unwrap_or_default())
    });
    size_regressions.sort_by(|a, b| {
        json_string(a, "path")
            .unwrap_or_default()
            .cmp(&json_string(b, "path").unwrap_or_default())
    });

    // Coverage ledger diff: new obligations, proof/construction and status changes.
    let coverage_path = "research/axis-a/coverage.csv";
    let head_cov = git_show(repo, &resolved, coverage_path);
    let current_cov = safe_read(&repo.join(coverage_path)).ok();
    let mut new_obligations;
    let mut proof_construction;
    let mut coverage_recheck = Vec::new();
    if head_cov.is_none() && current_cov.is_none() {
        let reason = "no committed coverage ledger research/axis-a/coverage.csv at the ref or in the workspace";
        new_obligations = unavailable_section(coverage_path, "established", reason);
        proof_construction = unavailable_section(coverage_path, "established", reason);
    } else {
        let head_rows = head_cov
            .as_ref()
            .and_then(|b| parse_coverage_bytes(b))
            .unwrap_or_default();
        let current_rows = current_cov
            .as_ref()
            .and_then(|b| parse_coverage_bytes(b))
            .unwrap_or_default();
        let head_map = coverage_row_map(&head_rows);
        let current_map = coverage_row_map(&current_rows);
        let mut added: Vec<CoverageRow> = current_rows
            .iter()
            .filter(|row| !head_map.contains_key(&row.task))
            .cloned()
            .collect();
        added.sort_by(|a, b| a.task.cmp(&b.task));
        let removed: Vec<&CoverageRow> = head_rows
            .iter()
            .filter(|row| !current_map.contains_key(&row.task))
            .collect();
        let mut changed_count = 0usize;
        let mut status_changes: Vec<Json> = Vec::new();
        let mut construction_changes: Vec<Json> = Vec::new();
        for (task, before) in &head_map {
            let Some(after) = current_map.get(task) else {
                continue;
            };
            let mut row_changed = false;
            if before.status != after.status {
                row_changed = true;
                status_changes.push(Json::object([
                    ("kind", s("coverage_status_change")),
                    ("task", s(task.as_str())),
                    ("before", s(&before.status)),
                    ("after", s(&after.status)),
                    ("source", s(coverage_path)),
                    ("label", s("established")),
                ]));
            }
            if before.construction != after.construction {
                row_changed = true;
                construction_changes.push(Json::object([
                    ("kind", s("coverage_row_construction")),
                    ("task", s(task.as_str())),
                    ("before", s(&before.construction)),
                    ("after", s(&after.construction)),
                    ("source", s(coverage_path)),
                    ("label", s("established")),
                ]));
            }
            if row_changed {
                changed_count += 1;
            }
        }
        let added_items: Vec<Json> = added.iter().map(row_to_json).collect();
        let mut map = BTreeMap::new();
        map.insert("available".into(), Json::Bool(true));
        map.insert("count".into(), n(added.len()));
        let (shown, omitted) = bounded(added_items, ITEM_CAP);
        map.insert("items".into(), shown);
        map.insert("omitted".into(), n(omitted));
        map.insert(
            "source".into(),
            s("research/axis-a/coverage.csv (workspace vs ref)"),
        );
        map.insert("label".into(), s("established"));
        let note = if head_cov.is_none() {
            "coverage.csv is absent at the ref; all workspace rows are new"
        } else if current_cov.is_none() {
            "coverage.csv is absent in the workspace (deleted); no added tasks"
        } else {
            ""
        };
        map.insert(
            "reason".into(),
            if note.is_empty() { Json::Null } else { s(note) },
        );
        map.insert("removed_count".into(), n(removed.len()));
        map.insert("changed_count".into(), n(changed_count));
        map.insert("head_present".into(), Json::Bool(head_cov.is_some()));
        new_obligations = Json::Obj(map);

        // Additional construction-record file changes and status changes.
        let mut proof_items = construction_changes;
        for item in &status_changes {
            proof_items.push(item.clone());
            if let Some(task) = item.get("task").and_then(Json::as_str) {
                coverage_recheck.push(Json::object([
                    ("kind", s("coverage_status_change")),
                    ("path", s(coverage_path)),
                    ("task", s(task)),
                    (
                        "reason",
                        s("committed coverage status changed vs the ref; derived coverage/evidence claims need recheck"),
                    ),
                    ("label", s("established")),
                ]));
            }
        }
        for (path, (status, category)) in &changed {
            if *category == EvidenceCategory::ConstructionRecord {
                let status_text = match status {
                    'A' => "added",
                    'D' => "deleted",
                    'M' => "modified",
                    'T' => "type-changed",
                    _ => "changed",
                };
                proof_items.push(Json::object([
                    ("kind", s("construction_record_file")),
                    ("path", s(path.as_str())),
                    ("status", s(status_text)),
                    ("source", s("workspace vs ref")),
                    ("label", s("established")),
                ]));
            }
        }
        proof_items.sort_by(|a, b| {
            let key_a = format!(
                "{}:{}",
                json_string(a, "kind").unwrap_or_default(),
                json_string(a, "path")
                    .or_else(|| json_string(a, "task"))
                    .unwrap_or_default()
            );
            let key_b = format!(
                "{}:{}",
                json_string(b, "kind").unwrap_or_default(),
                json_string(b, "path")
                    .or_else(|| json_string(b, "task"))
                    .unwrap_or_default()
            );
            key_a.cmp(&key_b)
        });
        proof_construction = section(
            true,
            proof_items.len(),
            proof_items,
            "research/axis-a/coverage.csv + research/axis-a/construction-records",
            "established",
            None,
        );
    }

    // Refine proof/construction availability from construction record files if
    // the coverage ledger was absent.
    if !json_bool(&proof_construction, "available").unwrap_or(false) {
        let mut constructor_items = Vec::new();
        for (path, (status, category)) in &changed {
            if *category == EvidenceCategory::ConstructionRecord {
                constructor_items.push(Json::object([
                    ("kind", s("construction_record_file")),
                    ("path", s(path.as_str())),
                    (
                        "status",
                        s(match status {
                            'A' => "added",
                            'D' => "deleted",
                            'M' => "modified",
                            _ => "changed",
                        }),
                    ),
                    ("source", s("workspace vs ref")),
                    ("label", s("established")),
                ]));
            }
        }
        if !constructor_items.is_empty() {
            proof_construction = section(
                true,
                constructor_items.len(),
                constructor_items,
                "research/axis-a/construction-records (changed files)",
                "established",
                Some(
                    "coverage.csv is unavailable; proof/construction changes are limited to changed construction-record files"
                        .to_string(),
                ),
            );
        }
    }

    // Dependency changes from committed dependency records.
    let dep_paths: Vec<String> = head_paths
        .iter()
        .filter(|path| classify_evidence_path(path) == EvidenceCategory::DependencyRecord)
        .cloned()
        .collect();
    let dep_changed: Vec<(String, char)> = changed
        .iter()
        .filter(|(_, (_, category))| *category == EvidenceCategory::DependencyRecord)
        .map(|(path, (status, _))| (path.clone(), *status))
        .collect();
    let dependency_graph_rel = "research/axis-a/capability-dependency-graph.json";
    let head_graph =
        git_show(repo, &resolved, dependency_graph_rel).and_then(|bytes| json::parse(&bytes).ok());
    let current_graph = read_json_file(&repo.join(dependency_graph_rel)).map(|(_, value)| value);
    let dep_source_present = !dep_paths.is_empty()
        || !dep_changed.is_empty()
        || head_graph.is_some()
        || current_graph.is_some()
        || repo.join(dependency_graph_rel).is_file();
    let dependency_changes_section = {
        if !dep_source_present {
            unavailable_section(
                "research/axis-a/capability-dependency-graph.json + dependency records",
                "established",
                "no committed dependency graph or dependency record exists at the ref or in the workspace",
            )
        } else {
            let mut items: Vec<Json> = Vec::new();
            let edge_set = |value: &Option<Json>| -> BTreeSet<(String, String)> {
                let mut set = BTreeSet::new();
                let Some(edges) = value
                    .as_ref()
                    .and_then(|v| v.get("edges"))
                    .and_then(Json::as_array)
                else {
                    return set;
                };
                for edge in edges {
                    if let (Some(from), Some(to)) = (
                        edge.get("from").and_then(Json::as_str),
                        edge.get("to").and_then(Json::as_str),
                    ) {
                        set.insert((from.to_string(), to.to_string()));
                    }
                }
                set
            };
            let old_edges = edge_set(&head_graph);
            let new_edges = edge_set(&current_graph);
            for (from, to) in new_edges.difference(&old_edges) {
                items.push(Json::object([
                    ("kind", s("dependency_edge")),
                    ("change", s("added")),
                    ("from", s(from.as_str())),
                    ("to", s(to.as_str())),
                    ("source", s(dependency_graph_rel)),
                    ("label", s("established")),
                ]));
            }
            for (from, to) in old_edges.difference(&new_edges) {
                items.push(Json::object([
                    ("kind", s("dependency_edge")),
                    ("change", s("removed")),
                    ("from", s(from.as_str())),
                    ("to", s(to.as_str())),
                    ("source", s(dependency_graph_rel)),
                    ("label", s("established")),
                ]));
            }
            for (path, status) in &dep_changed {
                items.push(Json::object([
                    ("kind", s("dependency_record_file")),
                    ("path", s(path.as_str())),
                    (
                        "status",
                        s(match status {
                            'A' => "added",
                            'D' => "deleted",
                            'M' => "modified",
                            _ => "changed",
                        }),
                    ),
                    ("source", s("workspace vs ref")),
                    ("label", s("established")),
                ]));
            }
            items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
            let reason = if head_graph.is_none()
                && current_graph.is_none()
                && !dep_changed.is_empty()
            {
                Some("capability-dependency-graph.json is absent or unparseable on at least one side; only changed dependency record files are reported".to_string())
            } else if head_graph.is_none() && current_graph.is_none() {
                Some("capability-dependency-graph.json is absent or unparseable on both sides; edge changes cannot be computed".to_string())
            } else {
                None
            };
            section(
                true,
                items.len(),
                items,
                "research/axis-a/capability-dependency-graph.json + dependency records",
                "established",
                reason,
            )
        }
    };

    // New assumptions from the committed assumption ledger.
    let assumptions_rel = "research/assumptions.json";
    let head_assumptions =
        git_show(repo, &resolved, assumptions_rel).and_then(|bytes| json::parse(&bytes).ok());
    let current_assumptions = read_json_file(&repo.join(assumptions_rel)).map(|(_, value)| value);
    let new_assumptions_section = if head_assumptions.is_none() && current_assumptions.is_none() {
        unavailable_section(
            assumptions_rel,
            "established",
            "no committed research/assumptions.json assumption ledger at the ref or in the workspace",
        )
    } else {
        let entries = |value: &Option<Json>| -> BTreeMap<String, Json> {
            let mut map = BTreeMap::new();
            if let Some(entries) = value
                .as_ref()
                .and_then(|v| v.get("entries"))
                .and_then(Json::as_array)
            {
                for entry in entries {
                    if let Some(id) = entry.get("id").and_then(Json::as_str) {
                        map.insert(id.to_string(), entry.clone());
                    }
                }
            }
            map
        };
        let old = entries(&head_assumptions);
        let new = entries(&current_assumptions);
        let mut added: Vec<Json> = Vec::new();
        let mut removed = 0usize;
        let mut changed = 0usize;
        for (id, entry) in &new {
            match old.get(id) {
                None => {
                    let mut item = BTreeMap::new();
                    item.insert("id".into(), s(id.as_str()));
                    for key in [
                        "class",
                        "meaning",
                        "provenance",
                        "scope",
                        "justification",
                        "invalidation",
                    ] {
                        if let Some(value) = entry.get(key) {
                            item.insert(key.to_string(), value.clone());
                        }
                    }
                    item.insert("source".into(), s(assumptions_rel));
                    item.insert("label".into(), s("established"));
                    added.push(Json::Obj(item));
                }
                Some(previous) if json::encode(previous) != json::encode(entry) => changed += 1,
                _ => {}
            }
        }
        for id in old.keys() {
            if !new.contains_key(id) {
                removed += 1;
            }
        }
        added.sort_by(|a, b| {
            json_string(a, "id")
                .unwrap_or_default()
                .cmp(&json_string(b, "id").unwrap_or_default())
        });
        let mut map = BTreeMap::new();
        map.insert("available".into(), Json::Bool(true));
        map.insert("count".into(), n(added.len()));
        let (shown, omitted) = bounded(added, ITEM_CAP);
        map.insert("items".into(), shown);
        map.insert("omitted".into(), n(omitted));
        map.insert("source".into(), s(assumptions_rel));
        map.insert("label".into(), s("established"));
        map.insert("reason".into(), Json::Null);
        map.insert("removed_count".into(), n(removed));
        map.insert("changed_count".into(), n(changed));
        Json::Obj(map)
    };

    // Memory regressions over changed committed JSON records.
    let mut memory_items: Vec<Json> = Vec::new();
    let mut memory_records_checked = 0usize;
    for (path, (_, _)) in &changed {
        if !path.ends_with(".json") {
            continue;
        }
        let head_value = git_show(repo, &resolved, path).and_then(|b| json::parse(&b).ok());
        let current_value = safe_read(&repo.join(path))
            .ok()
            .and_then(|b| json::parse(&b).ok());
        if head_value.is_none() && current_value.is_none() {
            continue;
        }
        let mut old_metrics = BTreeMap::new();
        let mut new_metrics = BTreeMap::new();
        if let Some(value) = &head_value {
            collect_memory_metrics(value, "", &mut old_metrics);
        }
        if let Some(value) = &current_value {
            collect_memory_metrics(value, "", &mut new_metrics);
        }
        if old_metrics.is_empty() && new_metrics.is_empty() {
            continue;
        }
        memory_records_checked += 1;
        for (field, after) in &new_metrics {
            if let Some(before) = old_metrics.get(field) {
                if after > before {
                    memory_items.push(Json::object([
                        ("path", s(path.as_str())),
                        ("field", s(field.as_str())),
                        ("before_bytes", n64(*before)),
                        ("after_bytes", n64(*after)),
                        ("delta_bytes", n64(after - before)),
                        ("source", s("changed committed record memory metric")),
                        ("label", s("established")),
                        (
                            "note",
                            s("numeric memory metric increased; this is a recorded regression signal, not a verdict"),
                        ),
                    ]));
                }
            }
        }
    }
    memory_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    let memory_regressions = if memory_records_checked == 0 {
        unavailable_section(
            "changed committed JSON records",
            "established",
            "no changed committed JSON record carries a recorded memory metric (fields: peak_memory_bytes, memory_bytes, estimated_peak_memory_bytes, max_memory_bytes, required_memory_bytes)",
        )
    } else {
        section(
            true,
            memory_items.len(),
            memory_items,
            "changed committed JSON records",
            "established",
            None,
        )
    };

    // Certificate-size regressions summary.
    let cert_source_available = head_relevant
        .iter()
        .any(|path| classify_evidence_path(path) == EvidenceCategory::Certificate)
        || changed
            .iter()
            .any(|(_, (_, category))| *category == EvidenceCategory::Certificate);
    let certificate_size_regressions = if !cert_source_available {
        unavailable_section(
            "certificate files",
            "established",
            "no certificate files exist at the ref or in the workspace",
        )
    } else {
        section(
            true,
            size_regressions.len(),
            size_regressions,
            "certificate files (workspace vs ref)",
            "established",
            (compared_certificates == 0).then(|| {
                "no modified certificate had bytes on both sides; size regression cannot be computed".to_string()
            }),
        )
    };

    // Estimated re-verification range/time from real local profiles, else unavailable.
    let store = ProfileStore::load(&state_dir.join("profiles.json"));
    let recheck_certificate_paths: Vec<String> = recheck_items
        .iter()
        .filter(|item| json_string(item, "kind").as_deref() == Some("certificate"))
        .filter_map(|item| json_string(item, "path"))
        .collect();
    let estimated_reverification = match store {
        Err(error) => unavailable_section(
            "local estimator profile store",
            "predicted",
            &format!(
                "profile store unavailable at {}: {error}",
                state_dir.join("profiles.json").display()
            ),
        ),
        Ok(profiles) => {
            if recheck_certificate_paths.is_empty() {
                unavailable_section(
                    "local estimator profile store",
                    "predicted",
                    "no certificate requires recheck in this diff; no re-verification estimate applies",
                )
            } else if profiles.profile("verify", "certificate").is_none() {
                unavailable_section(
                    "local estimator profile store",
                    "predicted",
                    &format!(
                        "no historical verify|certificate profile in {}; estimate unavailable rather than fabricated (run verify to collect samples)",
                        state_dir.join("profiles.json").display()
                    ),
                )
            } else {
                let mut targets = Vec::new();
                let mut lower_total = 0.0f64;
                let mut upper_total = 0.0f64;
                let mut all_bounded = true;
                for path in &recheck_certificate_paths {
                    let bytes = safe_read(&repo.join(path))
                        .or_else(|_| {
                            git_show(repo, &resolved, path)
                                .ok_or_else(|| "file unavailable".to_string())
                        })
                        .map(|b| b.len() as u64)
                        .unwrap_or(0);
                    let estimate = profiles.estimate("verify", "certificate", bytes);
                    let bounded = estimate.lower_ms.is_some() && estimate.upper_ms.is_some();
                    all_bounded &= bounded;
                    if let (Some(lower), Some(upper)) = (estimate.lower_ms, estimate.upper_ms) {
                        lower_total += lower;
                        upper_total += upper;
                    }
                    let mut item = BTreeMap::new();
                    item.insert("path".into(), s(path.as_str()));
                    item.insert("input_bytes".into(), n64(bytes));
                    item.insert("available".into(), Json::Bool(bounded));
                    item.insert(
                        "lower_ms".into(),
                        estimate.lower_ms.map(Json::Num).unwrap_or(Json::Null),
                    );
                    item.insert(
                        "upper_ms".into(),
                        estimate.upper_ms.map(Json::Num).unwrap_or(Json::Null),
                    );
                    item.insert(
                        "point_ms".into(),
                        estimate.point_ms.map(Json::Num).unwrap_or(Json::Null),
                    );
                    item.insert("confidence".into(), s(estimate.confidence.as_str()));
                    item.insert("basis".into(), s(estimate.basis.clone()));
                    item.insert("sample_count".into(), n(estimate.sample_count));
                    item.insert(
                        "note".into(),
                        estimate.note.clone().map(s).unwrap_or(Json::Null),
                    );
                    targets.push(Json::Obj(item));
                }
                let mut map = BTreeMap::new();
                map.insert("available".into(), Json::Bool(all_bounded));
                map.insert("count".into(), n(targets.len()));
                map.insert("items".into(), Json::Arr(targets.clone()));
                map.insert("omitted".into(), n(0));
                map.insert(
                    "source".into(),
                    s(format!(
                        "ProfileStore::estimate(verify, certificate, bytes) from {}",
                        state_dir.join("profiles.json").display()
                    )),
                );
                map.insert("label".into(), s("predicted"));
                map.insert(
                    "reason".into(),
                    if all_bounded {
                        Json::Null
                    } else {
                        s("at least one certificate estimate is unavailable from the profile history")
                    },
                );
                map.insert(
                    "lower_ms".into(),
                    if all_bounded {
                        Json::Num((lower_total * 1000.0).round() / 1000.0)
                    } else {
                        Json::Null
                    },
                );
                map.insert(
                    "upper_ms".into(),
                    if all_bounded {
                        Json::Num((upper_total * 1000.0).round() / 1000.0)
                    } else {
                        Json::Null
                    },
                );
                map.insert("targets".into(), Json::Arr(targets));
                Json::Obj(map)
            }
        }
    };

    let mut changed_items: Vec<Json> = changed
        .iter()
        .map(|(path, (status, category))| {
            Json::object([
                ("path", s(path.as_str())),
                (
                    "status",
                    s(match status {
                        'A' => "added",
                        'D' => "deleted",
                        'M' => "modified",
                        'T' => "type-changed",
                        _ => "changed",
                    }),
                ),
                ("category", s(category.name())),
            ])
        })
        .collect();
    changed_items.sort_by(|a, b| {
        json_string(a, "path")
            .unwrap_or_default()
            .cmp(&json_string(b, "path").unwrap_or_default())
    });
    let (changed_shown, changed_omitted) = bounded(changed_items, ITEM_CAP);

    recheck_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    recheck_items.extend(coverage_recheck);

    let mut map = BTreeMap::new();
    map.insert("schema".into(), s(DIFF_SCHEMA));
    map.insert("against".into(), s(against));
    map.insert("resolved_ref".into(), s(resolved.clone()));
    map.insert("mode".into(), s("workspace-vs-ref"));
    map.insert("read_only".into(), Json::Bool(true));
    map.insert("no_changes".into(), Json::Bool(no_changes));
    map.insert(
        "changed_paths".into(),
        Json::object([
            ("total", n(changed.len())),
            ("items", changed_shown),
            ("omitted", n(changed_omitted)),
        ]),
    );
    map.insert("unaffected".into(), unaffected);
    map.insert(
        "invalidated_certificates".into(),
        section(
            true,
            invalidated_certs.len(),
            invalidated_certs,
            "certificate files (workspace vs ref)",
            "established",
            None,
        ),
    );
    map.insert(
        "invalidated_evidence".into(),
        section(
            true,
            invalidated_evidence.len(),
            invalidated_evidence,
            "evidence records (workspace vs ref)",
            "established",
            None,
        ),
    );
    map.insert("new_obligations".into(), new_obligations);
    map.insert(
        "recheck_required".into(),
        section(
            true,
            recheck_items.len(),
            recheck_items,
            "changed evidence/certificate paths",
            "established",
            None,
        ),
    );
    map.insert("estimated_reverification".into(), estimated_reverification);
    map.insert(
        "certificate_size_regressions".into(),
        certificate_size_regressions,
    );
    map.insert("memory_regressions".into(), memory_regressions);
    map.insert("proof_construction_changes".into(), proof_construction);
    map.insert("dependency_changes".into(), dependency_changes_section);
    map.insert("new_assumptions".into(), new_assumptions_section);
    map.insert(
        "authority".into(),
        Json::object([
            ("python_invoked", Json::Bool(false)),
            ("network", Json::Bool(false)),
            ("read_only_git_plumbing", Json::Bool(true)),
            ("verdict_issued", Json::Bool(false)),
        ]),
    );
    map.insert(
        "note".into(),
        s("read-only comparison of workspace evidence/certificate state against the resolved git commit; no checker is re-executed and no verdict is manufactured"),
    );
    Ok(Json::Obj(map))
}

pub fn diff_command(repo: &Path, state_dir: &Path, against: &str) -> Result<Json, StructuredError> {
    diff_against(repo, state_dir, against)
}

pub fn render_diff_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "evidence diff against {} ({}, read-only)\n",
        doc.get("against").and_then(Json::as_str).unwrap_or("?"),
        doc.get("resolved_ref")
            .and_then(Json::as_str)
            .unwrap_or("?")
    ));
    out.push_str(&format!(
        "  no_changes={} changed_paths={}\n",
        doc.get("no_changes")
            .and_then(Json::as_bool)
            .unwrap_or(false),
        doc.get("changed_paths")
            .and_then(|c| c.get("total"))
            .map(coverage::json_display)
            .unwrap_or_else(|| "0".to_string())
    ));
    for (key, label) in [
        ("unaffected", "unaffected"),
        ("invalidated_certificates", "invalidated certificates"),
        ("invalidated_evidence", "invalidated evidence"),
        ("new_obligations", "new obligations"),
        ("recheck_required", "recheck required"),
        (
            "certificate_size_regressions",
            "certificate-size regressions",
        ),
        ("memory_regressions", "memory regressions"),
        ("proof_construction_changes", "proof/construction changes"),
        ("dependency_changes", "dependency changes"),
        ("new_assumptions", "new assumptions"),
        ("estimated_reverification", "estimated re-verification"),
    ] {
        if let Some(value) = doc.get(key) {
            let available = value
                .get("available")
                .and_then(Json::as_bool)
                .unwrap_or(key == "unaffected");
            out.push_str(&format!(
                "  {label}: available={} count={}\n",
                available,
                value
                    .get("count")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string())
            ));
            if !available {
                if let Some(reason) = value.get("reason").and_then(Json::as_str) {
                    out.push_str(&format!("    reason: {reason}\n"));
                }
            } else if let Some(Json::Arr(items)) = value.get("items") {
                for item in items.iter().take(5) {
                    let name = item
                        .get("path")
                        .or_else(|| item.get("task"))
                        .or_else(|| item.get("id"))
                        .and_then(Json::as_str)
                        .unwrap_or("?");
                    out.push_str(&format!("    - {name}\n"));
                }
            } else if let Some(Json::Arr(targets)) = value.get("targets") {
                out.push_str(&format!(
                    "    lower_ms={} upper_ms={}\n",
                    value
                        .get("lower_ms")
                        .map(coverage::json_display)
                        .unwrap_or_else(|| "null".to_string()),
                    value
                        .get("upper_ms")
                        .map(coverage::json_display)
                        .unwrap_or_else(|| "null".to_string())
                ));
                let _ = targets;
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Impact / counterfactual queries
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum ArtifactKind {
    Capability,
    Lemma,
    Assumption,
    AssumptionLedger,
    EvidenceBundle,
    EvidenceMember,
    Certificate,
    Claim,
    ConstructionRecord,
    File,
}

impl ArtifactKind {
    fn name(&self) -> &'static str {
        match self {
            ArtifactKind::Capability => "capability",
            ArtifactKind::Lemma => "lemma",
            ArtifactKind::Assumption => "assumption",
            ArtifactKind::AssumptionLedger => "assumption-ledger",
            ArtifactKind::EvidenceBundle => "evidence-bundle",
            ArtifactKind::EvidenceMember => "evidence-member",
            ArtifactKind::Certificate => "certificate",
            ArtifactKind::Claim => "claim",
            ArtifactKind::ConstructionRecord => "construction-record",
            ArtifactKind::File => "file",
        }
    }
}

#[derive(Clone, Debug)]
struct ResolvedArtifact {
    kind: ArtifactKind,
    id: String,
    path: Option<PathBuf>,
    display_path: Option<String>,
    note: Option<String>,
}

fn read_assumptions(repo: &Path) -> Vec<Json> {
    read_json_file(&repo.join("research/assumptions.json"))
        .and_then(|(_, value)| {
            value
                .get("entries")
                .and_then(Json::as_array)
                .map(|items| items.to_vec())
        })
        .unwrap_or_default()
}

fn read_lemmas(repo: &Path) -> Vec<(String, Json)> {
    let mut out = Vec::new();
    for relative in [
        "research/axis-a/conservation-lemmas.json",
        "research/axis-a/kernel-lemmas.json",
    ] {
        if let Some((_, value)) = read_json_file(&repo.join(relative)) {
            if let Some(items) = value.get("lemmas").and_then(Json::as_array) {
                for item in items {
                    if let Some(name) = item.get("name").and_then(Json::as_str) {
                        out.push((name.to_string(), item.clone()));
                    }
                }
            }
            if let Some(items) = value.get("theorems").and_then(Json::as_array) {
                for item in items {
                    if let Some(name) = item
                        .get("name")
                        .or_else(|| item.get("theorem"))
                        .and_then(Json::as_str)
                    {
                        out.push((name.to_string(), item.clone()));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn evidence_manifests(repo: &Path) -> Vec<(String, PathBuf, Vec<u8>, Json)> {
    let mut out = Vec::new();
    let dir = repo.join("research/evidence");
    let Ok(entries) = fs::read_dir(&dir) else {
        return out;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .map(|path| path.join("MANIFEST.json"))
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    for path in paths {
        if let Some((bytes, value)) = read_json_file(&path) {
            if value.get("schema").and_then(Json::as_str)
                == Some(evidence_bundle::EVIDENCE_BUNDLE_SCHEMA)
            {
                out.push((relative_display(repo, &path), path, bytes, value));
            }
        }
    }
    out
}

fn certificate_candidates(repo: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for relative in [
        "tests/fixtures/native",
        "research/fixtures/native-arith",
        "research/fixtures/t11_131_6a/answer_version",
    ] {
        let dir = repo.join(relative);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext == "cert")
            })
            .collect();
        files.sort();
        out.extend(files);
    }
    out
}

fn find_bundle_root_for(path: &Path) -> Option<PathBuf> {
    let mut current = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    for _ in 0..8 {
        let manifest = current.join("MANIFEST.json");
        if manifest.is_file() {
            return Some(current);
        }
        current = current.parent()?.to_path_buf();
    }
    None
}

fn resolve_impact_artifact(repo: &Path, input: &str) -> Result<ResolvedArtifact, StructuredError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            "impact requires an artifact (capability, lemma, assumption, evidence artifact, certificate or claim)",
        )
        .with_recovery("example: tekmerion impact bound_derivation --json"));
    }
    if let Some(path) = resolve_repo_path(repo, trimmed) {
        if is_protected_path(&path.to_string_lossy()) {
            return Err(StructuredError::new(
                ErrorClass::Refused,
                format!("protected path refused: {}", path.display()),
            )
            .with_recovery("pass a public committed evidence/certificate/claim artifact"));
        }
        let display = relative_display(repo, &path);
        if path.is_dir() {
            if let Some(root) = find_bundle_root_for(&path) {
                let manifest_path = root.join("MANIFEST.json");
                let manifest = read_json_file(&manifest_path).map(|(_, value)| value);
                let id = manifest
                    .as_ref()
                    .and_then(|v| v.get("task").and_then(Json::as_str).map(str::to_string))
                    .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .unwrap_or_else(|| display.clone());
                return Ok(ResolvedArtifact {
                    kind: ArtifactKind::EvidenceBundle,
                    id,
                    path: Some(manifest_path.clone()),
                    display_path: Some(relative_display(repo, &manifest_path)),
                    note: None,
                });
            }
            return Err(StructuredError::new(
                ErrorClass::Unsupported,
                format!("directory {display:?} is not an evidence bundle (no MANIFEST.json)"),
            )
            .with_recovery("pass a capability/lemma/assumption id, evidence manifest, certificate or claim path"));
        }
        let file_name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_cert = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "cert");
        if is_cert {
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| display.clone());
            return Ok(ResolvedArtifact {
                kind: ArtifactKind::Certificate,
                id: stem,
                path: Some(path),
                display_path: Some(display),
                note: None,
            });
        }
        if file_name == "MANIFEST.json" {
            if let Some((_, value)) = read_json_file(&path) {
                if value.get("schema").and_then(Json::as_str)
                    == Some(evidence_bundle::EVIDENCE_BUNDLE_SCHEMA)
                {
                    let id = value
                        .get("task")
                        .and_then(Json::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| display.clone());
                    return Ok(ResolvedArtifact {
                        kind: ArtifactKind::EvidenceBundle,
                        id,
                        path: Some(path.clone()),
                        display_path: Some(display),
                        note: None,
                    });
                }
            }
        }
        if path.to_string_lossy().replace('\\', "/").starts_with(
            repo.join("research/evidence")
                .to_string_lossy()
                .replace('\\', "/")
                .as_str(),
        ) {
            if let Some(root) = find_bundle_root_for(&path) {
                let manifest_path = root.join("MANIFEST.json");
                let manifest = read_json_file(&manifest_path).map(|(_, value)| value);
                let task = manifest
                    .as_ref()
                    .and_then(|v| v.get("task").and_then(Json::as_str))
                    .unwrap_or("");
                let member = path
                    .strip_prefix(&root)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| file_name.clone());
                return Ok(ResolvedArtifact {
                    kind: ArtifactKind::EvidenceMember,
                    id: if task.is_empty() {
                        member.clone()
                    } else {
                        format!("{task}/{member}")
                    },
                    path: Some(path),
                    display_path: Some(relative_display(
                        repo,
                        &repo.join("research/evidence").join(task),
                    )),
                    note: Some(format!(
                        "member={member};bundle_root={}",
                        relative_display(repo, &root)
                    )),
                });
            }
        }
        if trimmed.ends_with(".claim.json") || file_name.ends_with(".claim.json") {
            let id = read_json_file(&path)
                .and_then(|(_, value)| value.get("id").and_then(Json::as_str).map(str::to_string))
                .unwrap_or_else(|| file_name.trim_end_matches(".claim.json").to_string());
            return Ok(ResolvedArtifact {
                kind: ArtifactKind::Claim,
                id,
                path: Some(path),
                display_path: Some(display),
                note: None,
            });
        }
        if let Some((_, value)) = read_json_file(&path) {
            if value.get("schema").and_then(Json::as_str) == Some(claim_mod::CLAIM_SCHEMA) {
                let id = value
                    .get("id")
                    .and_then(Json::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| file_name.clone());
                return Ok(ResolvedArtifact {
                    kind: ArtifactKind::Claim,
                    id,
                    path: Some(path),
                    display_path: Some(display),
                    note: None,
                });
            }
        }
        if display == "research/assumptions.json" {
            return Ok(ResolvedArtifact {
                kind: ArtifactKind::AssumptionLedger,
                id: "research/assumptions.json".to_string(),
                path: Some(path),
                display_path: Some(display),
                note: None,
            });
        }
        if display.starts_with("research/axis-a/construction-records/") {
            let task = read_json_file(&path)
                .and_then(|(_, value)| value.get("task").and_then(Json::as_str).map(str::to_string))
                .unwrap_or_else(|| file_name.clone());
            return Ok(ResolvedArtifact {
                kind: ArtifactKind::ConstructionRecord,
                id: task,
                path: Some(path),
                display_path: Some(display),
                note: None,
            });
        }
        return Ok(ResolvedArtifact {
            kind: ArtifactKind::File,
            id: display.clone(),
            path: Some(path),
            display_path: Some(display),
            note: None,
        });
    }

    // Identifier resolution (exact, case-insensitive, fail-closed on ambiguity).
    let needle = trimmed.to_ascii_lowercase();
    let mut matches: Vec<ResolvedArtifact> = Vec::new();

    for entry in read_assumptions(repo) {
        if let Some(id) = entry.get("id").and_then(Json::as_str) {
            if id.eq_ignore_ascii_case(trimmed) {
                matches.push(ResolvedArtifact {
                    kind: ArtifactKind::Assumption,
                    id: id.to_string(),
                    path: None,
                    display_path: Some("research/assumptions.json".to_string()),
                    note: None,
                });
            }
        }
    }
    for (name, _) in read_lemmas(repo) {
        if name.eq_ignore_ascii_case(trimmed) {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::Lemma,
                id: name,
                path: None,
                display_path: None,
                note: None,
            });
        }
    }
    // Frontier capability ids and declared primitives.
    let frontier = read_json_file(&repo.join(coverage::COVERAGE_FRONTIER)).map(|(_, v)| v);
    if let Some(frontier) = &frontier {
        if let Some(nodes) = frontier
            .get("capability_dependency_graph")
            .and_then(|g| g.get("capability_nodes"))
            .and_then(Json::as_array)
        {
            for node in nodes {
                if let Some(id) = node.get("id").and_then(Json::as_str) {
                    if id.eq_ignore_ascii_case(trimmed) {
                        matches.push(ResolvedArtifact {
                            kind: ArtifactKind::Capability,
                            id: id.to_string(),
                            path: None,
                            display_path: Some(
                                "research/axis-a/coverage-frontier.json".to_string(),
                            ),
                            note: None,
                        });
                    }
                }
            }
        }
        if let Some(primitives) = frontier
            .get("primitive_decomposition")
            .and_then(|p| p.get("primitives"))
            .and_then(Json::as_array)
        {
            for primitive in primitives {
                if let Some(id) = primitive
                    .get("primitive")
                    .or_else(|| primitive.get("id"))
                    .or_else(|| primitive.get("name"))
                    .and_then(Json::as_str)
                {
                    if id.eq_ignore_ascii_case(trimmed) {
                        matches.push(ResolvedArtifact {
                            kind: ArtifactKind::Capability,
                            id: id.to_string(),
                            path: None,
                            display_path: Some(
                                "research/axis-a/coverage-frontier.json".to_string(),
                            ),
                            note: Some("declared bound_derivation primitive".to_string()),
                        });
                    }
                }
            }
        }
    }
    for primitive in coverage_frontier_primitive_names() {
        if primitive.eq_ignore_ascii_case(trimmed)
            && !matches
                .iter()
                .any(|m| m.kind == ArtifactKind::Capability && m.id.eq_ignore_ascii_case(primitive))
        {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::Capability,
                id: primitive.to_string(),
                path: None,
                display_path: Some("src/tools/coverage_frontier.rs PRIMITIVES".to_string()),
                note: Some("declared bound_derivation primitive".to_string()),
            });
        }
    }
    for capability in coverage_frontier_capability_names() {
        if capability.eq_ignore_ascii_case(trimmed)
            && !matches.iter().any(|m| {
                m.kind == ArtifactKind::Capability && m.id.eq_ignore_ascii_case(capability)
            })
        {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::Capability,
                id: capability.to_string(),
                path: None,
                display_path: Some("src/tools/coverage_frontier.rs CAPABILITIES".to_string()),
                note: None,
            });
        }
    }

    // Claims by id.
    let claims_dir = repo.join("research/assessments/claims");
    if let Ok(entries) = fs::read_dir(&claims_dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            if let Some((_, value)) = read_json_file(&path) {
                if value.get("schema").and_then(Json::as_str) == Some(claim_mod::CLAIM_SCHEMA) {
                    if let Some(id) = value.get("id").and_then(Json::as_str) {
                        if id.eq_ignore_ascii_case(trimmed) {
                            matches.push(ResolvedArtifact {
                                kind: ArtifactKind::Claim,
                                id: id.to_string(),
                                path: Some(path.clone()),
                                display_path: Some(relative_display(repo, &path)),
                                note: None,
                            });
                        }
                    }
                }
            }
        }
    }

    // Evidence bundles by task id or directory name.
    for (manifest_rel, manifest_path, _bytes, manifest) in evidence_manifests(repo) {
        let task = manifest.get("task").and_then(Json::as_str).unwrap_or("");
        let dir_name = manifest_path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if (!task.is_empty() && task.eq_ignore_ascii_case(trimmed))
            || (!dir_name.is_empty() && dir_name.eq_ignore_ascii_case(trimmed))
        {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::EvidenceBundle,
                id: if task.is_empty() {
                    dir_name
                } else {
                    task.to_string()
                },
                path: Some(manifest_path.clone()),
                display_path: Some(manifest_rel.clone()),
                note: None,
            });
        }
    }

    // Certificates by file stem.
    for path in certificate_candidates(repo) {
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem.eq_ignore_ascii_case(trimmed) {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::Certificate,
                id: stem,
                path: Some(path.clone()),
                display_path: Some(relative_display(repo, &path)),
                note: None,
            });
        }
    }

    // Distinct matches only.
    let mut distinct: Vec<ResolvedArtifact> = Vec::new();
    for candidate in matches {
        if !distinct.iter().any(|existing| {
            existing.kind == candidate.kind
                && existing.id.eq_ignore_ascii_case(&candidate.id)
                && existing.display_path == candidate.display_path
        }) {
            distinct.push(candidate);
        }
    }
    if distinct.len() == 1 {
        return Ok(distinct.pop().expect("length checked"));
    }
    if distinct.len() > 1 {
        let mut candidates: Vec<String> = distinct
            .iter()
            .map(|item| format!("{}:{}", item.kind.name(), item.id))
            .collect();
        candidates.sort();
        return Err(StructuredError::new(
            ErrorClass::InvalidInput,
            format!(
                "impact artifact {trimmed:?} is ambiguous: {} candidates",
                candidates.len()
            ),
        )
        .with_recovery(format!(
            "pass an exact artifact or path; candidates: {}",
            candidates.join(", ")
        ))
        .with_detail(Json::object([
            ("reason_code", s("ambiguous-artifact")),
            (
                "candidates",
                Json::Arr(candidates.into_iter().map(Json::Str).collect()),
            ),
        ])));
    }

    // Coverage task ids are refused rather than silently reinterpreted; task
    // dependency exploration is `tekmerion deps <task-id>`.
    if let Ok(rows) = coverage::load_rows(repo) {
        if rows
            .iter()
            .any(|row| row.task.eq_ignore_ascii_case(trimmed))
        {
            return Err(StructuredError::new(
                ErrorClass::UnknownOperation,
                format!(
                    "impact is not defined for coverage task ids ({trimmed:?}); impact artifacts are capabilities, lemmas, assumptions, evidence bundles/certificates or claims"
                ),
            )
            .with_recovery(format!(
                "use `tekmerion deps {trimmed}` for task dependency exploration, or pass a capability/certificate/evidence artifact to `impact`"
            ))
            .with_detail(Json::object([
                ("reason_code", s("impact-task-artifact-not-supported")),
                ("artifact", s(trimmed)),
                ("use_command", s(format!("tekmerion deps {trimmed}"))),
            ])));
        }
    }

    let _ = needle;
    Err(StructuredError::new(
        ErrorClass::NotFound,
        format!("unknown impact artifact {trimmed:?}"),
    )
    .with_recovery("pass a capability id (coverage --json), a lemma name, an assumption id (research/assumptions.json), an evidence bundle/certificate/claim path or a claim id")
    .with_detail(Json::object([
        ("reason_code", s("unknown-artifact")),
        ("artifact", s(trimmed)),
    ])))
}

fn coverage_frontier_capability_names() -> &'static [&'static str] {
    &[
        "semantic_decoding",
        "arithmetic_recognition",
        "relationship_discovery",
        "bound_derivation",
        "modular_reduction",
        "invariant_synthesis",
        "certificate_construction",
        "kernel_closure",
        "evidence_admission",
    ]
}

fn coverage_frontier_primitive_names() -> &'static [&'static str] {
    &[
        "affine_inequality_closure",
        "weighted_limb_bounds",
        "nonlinear_product_envelopes",
        "carry_chain_invariants",
        "quotient_error_bounds",
        "nonword_aligned_modulus_folding",
        "conditional_correction_bounds",
        "inductive_range_preservation",
    ]
}

fn impact_label_legend() -> Json {
    Json::object([
        (
            "established",
            s("directly recorded in a committed record, file digest, manifest member entry, claim role or ledger row"),
        ),
        (
            "predicted",
            s("structurally derived from committed heuristic mappings (frontier missing capabilities, prerequisites, coverage-lattice requirements); not an observed causal claim and not a guarantee"),
        ),
        ("optimality_claimed", Json::Bool(false)),
    ])
}

fn impact_skeleton(
    artifact: ResolvedArtifact,
    established: Json,
    predicted: Json,
    dependents: Json,
    invalid_if_changed: Json,
    obstructions: Json,
    additional: Json,
    reusable: Json,
    recheck: Json,
    assumptions: Json,
    unavailable: Vec<String>,
) -> Json {
    Json::object([
        ("schema", s(IMPACT_SCHEMA)),
        (
            "artifact",
            Json::object([
                ("input", s(artifact.id.clone())),
                ("kind", s(artifact.kind.name())),
                ("id", s(artifact.id.clone())),
                (
                    "path",
                    artifact
                        .display_path
                        .clone()
                        .map(Json::Str)
                        .unwrap_or(Json::Null),
                ),
                ("available", Json::Bool(true)),
                ("reason", Json::Null),
                (
                    "note",
                    artifact.note.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
            ]),
        ),
        ("read_only", Json::Bool(true)),
        ("label_legend", impact_label_legend()),
        ("optimality_claimed", Json::Bool(false)),
        ("established_dependencies", established),
        ("predicted_consequences", predicted),
        ("dependents", dependents),
        ("invalid_if_changed", invalid_if_changed),
        ("obstructions", obstructions),
        ("additional_relationships", additional),
        ("reusable_evidence", reusable),
        ("recheck_required", recheck),
        ("assumptions", assumptions),
        (
            "unavailable",
            Json::Arr(unavailable.into_iter().map(Json::Str).collect()),
        ),
        (
            "authority",
            Json::object([
                ("python_invoked", Json::Bool(false)),
                ("network", Json::Bool(false)),
                ("read_only", Json::Bool(true)),
                ("verdict_issued", Json::Bool(false)),
            ]),
        ),
    ])
}

struct LedgerData {
    claims: Vec<(String, PathBuf, Json)>,
    constructions: Vec<(String, PathBuf, Json)>,
    manifests: Vec<(String, PathBuf, Vec<u8>, Json)>,
    failures: Vec<FailureRecord>,
    frontier: Option<Json>,
    coverage_rows: Vec<CoverageRow>,
    lattice: Vec<BTreeMap<String, String>>,
}

fn load_ledger_data(repo: &Path) -> LedgerData {
    let mut claims = Vec::new();
    if let Ok(entries) = fs::read_dir(repo.join("research/assessments/claims")) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            if let Some((_, value)) = read_json_file(&path) {
                if value.get("schema").and_then(Json::as_str) == Some(claim_mod::CLAIM_SCHEMA) {
                    claims.push((relative_display(repo, &path), path, value));
                }
            }
        }
    }
    let mut constructions = Vec::new();
    if let Ok(entries) = fs::read_dir(repo.join("research/axis-a/construction-records")) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext == "json")
                    && path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name != "schema.json")
            })
            .collect();
        files.sort();
        for path in files {
            if let Some((_, value)) = read_json_file(&path) {
                constructions.push((relative_display(repo, &path), path, value));
            }
        }
    }
    let manifests = evidence_manifests(repo);
    let failures = failure_explain::load_all(repo).unwrap_or_default();
    let frontier = read_json_file(&repo.join(coverage::COVERAGE_FRONTIER)).map(|(_, value)| value);
    let coverage_rows = coverage::load_rows(repo).unwrap_or_default();
    let lattice = coverage_lattice::read_rows(&repo.join("research/axis-a/coverage-lattice.csv"))
        .unwrap_or_default();
    LedgerData {
        claims,
        constructions,
        manifests,
        failures,
        frontier,
        coverage_rows,
        lattice,
    }
}

fn claim_references_path(claim: &Json, needle: &str) -> Vec<Json> {
    let mut out = Vec::new();
    let Some(required) = claim.get("required").and_then(Json::as_array) else {
        return out;
    };
    let trimmed = needle.trim_start_matches("./");
    for role in required {
        let path = role.get("path").and_then(Json::as_str).unwrap_or("");
        let bundle_root = role.get("bundle_root").and_then(Json::as_str).unwrap_or("");
        let matches = path == trimmed
            || path.trim_start_matches("./") == trimmed
            || (!bundle_root.is_empty()
                && (bundle_root == trimmed || trimmed.starts_with(&format!("{bundle_root}/"))))
            || (!path.is_empty() && trimmed.starts_with(path) && trimmed.len() > path.len());
        if matches {
            let mut item = BTreeMap::new();
            for key in [
                "role",
                "kind",
                "path",
                "sha256",
                "bundle_root",
                "target",
                "transition",
            ] {
                if let Some(value) = role.get(key) {
                    item.insert(key.to_string(), value.clone());
                }
            }
            item.insert("label".into(), s("established"));
            item.insert(
                "match".into(),
                s(if path == trimmed {
                    "exact-required-path"
                } else if !bundle_root.is_empty() {
                    "bundle-root-or-member"
                } else {
                    "path-prefix"
                }),
            );
            out.push(Json::Obj(item));
        }
    }
    out
}

fn claims_targeting_task(data: &LedgerData, task: &str) -> Vec<Json> {
    let mut out = Vec::new();
    for (rel, _path, claim) in &data.claims {
        let target_task = claim
            .get("target")
            .and_then(|t| t.get("task"))
            .and_then(Json::as_str)
            .unwrap_or("");
        if target_task == task {
            out.push(Json::object([
                (
                    "claim_id",
                    s(claim.get("id").and_then(Json::as_str).unwrap_or("")),
                ),
                ("path", s(rel.as_str())),
                (
                    "transition",
                    s(claim.get("transition").and_then(Json::as_str).unwrap_or("")),
                ),
                ("label", s("established")),
            ]));
        }
    }
    out.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    out
}

fn constructions_for_task(data: &LedgerData, task: &str) -> Vec<Json> {
    let mut out = Vec::new();
    for (rel, _path, record) in &data.constructions {
        if record.get("task").and_then(Json::as_str) == Some(task) {
            out.push(Json::object([
                ("path", s(rel.as_str())),
                ("task", s(task)),
                (
                    "method",
                    s(record.get("method").and_then(Json::as_str).unwrap_or("")),
                ),
                (
                    "independently_constructed",
                    record
                        .get("independently_constructed")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                ("label", s("established")),
            ]));
        }
    }
    out.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    out
}

fn manifests_for_task(data: &LedgerData, task: &str) -> Vec<Json> {
    let mut out = Vec::new();
    for (rel, _path, bytes, manifest) in &data.manifests {
        if manifest.get("task").and_then(Json::as_str) == Some(task) {
            out.push(Json::object([
                ("manifest", s(rel.as_str())),
                ("task", s(task)),
                ("sha256", s(sha256::hex(bytes))),
                ("label", s("established")),
            ]));
        }
    }
    out
}

fn frontier_obligation_for<'a>(frontier: &'a Option<Json>, task: &str) -> Option<&'a Json> {
    frontier
        .as_ref()?
        .get("obligations")?
        .as_array()?
        .iter()
        .find(|item| item.get("task").and_then(Json::as_str) == Some(task))
}

fn frontier_obstruction_item(frontier: &Option<Json>, task: &str) -> Option<Json> {
    let obligation = frontier_obligation_for(frontier, task)?;
    let overlay = obligation
        .get("refusal_overlay")
        .filter(|v| !v.is_null())
        .cloned();
    let diagnostic = obligation
        .get("diagnostic_evidence")
        .filter(|v| !v.is_null())
        .cloned();
    if overlay.is_none() && diagnostic.is_none() {
        return None;
    }
    let mut item = BTreeMap::new();
    item.insert("task".into(), s(task));
    if let Some(overlay) = &overlay {
        for key in ["stage", "reason_class", "source", "capabilities"] {
            if let Some(value) = overlay.get(key) {
                item.insert(format!("refusal_{key}"), value.clone());
            }
        }
        item.insert("refusal_label".into(), s("established"));
    }
    if let Some(diagnostic) = &diagnostic {
        for key in ["failure_kind", "parsed_shape", "reason_class", "stage"] {
            if let Some(value) = diagnostic.get(key) {
                item.insert(format!("diagnostic_{key}"), value.clone());
            }
        }
        item.insert("diagnostic_label".into(), s("predicted"));
    }
    item.insert(
        "source".into(),
        s("research/axis-a/coverage-frontier.json#obligations[]"),
    );
    item.insert("label".into(), s("established"));
    Some(Json::Obj(item))
}

fn obstruction_records_for_task(data: &LedgerData, task: &str) -> Vec<Json> {
    let mut out = Vec::new();
    for record in &data.failures {
        if record.record_class == "link" || record.record_class == "negative-knowledge" {
            continue;
        }
        let text = json::encode(&record.record);
        if text.contains(task) {
            let kind = record
                .record
                .get("kind")
                .and_then(Json::as_str)
                .or_else(|| {
                    record
                        .record
                        .get("outcome")
                        .and_then(|o| o.get("type"))
                        .and_then(Json::as_str)
                })
                .unwrap_or("");
            out.push(Json::object([
                ("record_id", s(record.id.as_str())),
                ("record_class", s(record.record_class.as_str())),
                ("kind", s(kind)),
                ("source", s(record.path.to_string_lossy().replace('\\', "/"))),
                (
                    "note",
                    s("committed failure record mentions this task id literally; the association is recorded, causality is not proved"),
                ),
                ("label", s("established")),
            ]));
        }
    }
    out.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    out
}

fn capability_obligation_members(frontier: &Option<Json>, capability: &str) -> Vec<(String, Json)> {
    let mut out = Vec::new();
    let Some(frontier) = frontier else {
        return out;
    };
    let Some(obligations) = frontier.get("obligations").and_then(Json::as_array) else {
        return out;
    };
    for obligation in obligations {
        let Some(task) = obligation.get("task").and_then(Json::as_str) else {
            continue;
        };
        let mut listed = false;
        for key in ["missing_capabilities", "refined_parent_capabilities"] {
            if let Some(Json::Arr(caps)) = obligation.get(key) {
                if caps
                    .iter()
                    .filter_map(Json::as_str)
                    .any(|cap| cap == capability)
                {
                    listed = true;
                }
            }
        }
        if !listed {
            if let Some(bound) = obligation
                .get("bound_derivation_primitives")
                .and_then(Json::as_array)
            {
                if bound
                    .iter()
                    .filter_map(Json::as_str)
                    .any(|primitive| primitive == capability)
                {
                    listed = true;
                }
            }
        }
        if listed {
            let family = obligation
                .get("family")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let arch = obligation
                .get("arch")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let op = obligation
                .get("op")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let item = Json::object([
                ("task", s(task)),
                ("arch", s(arch)),
                ("op", s(op)),
                ("family", s(family)),
                (
                    "missing_capabilities",
                    obligation
                        .get("missing_capabilities")
                        .cloned()
                        .unwrap_or(Json::Null),
                ),
                ("source", s("research/axis-a/coverage-frontier.json#obligations[]")),
                ("label", s("predicted")),
                (
                    "note",
                    s("membership comes from the declared heuristic missing-capability classification; it is not a measured causal dependency and overlap is possible"),
                ),
            ]);
            out.push((task.to_string(), item));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn scan_literal_references(data: &LedgerData, needle: &str, include_failures: bool) -> Vec<Json> {
    let mut out = Vec::new();
    let mut collect = |source: &str, kind: &str, value: &Json| {
        let mut strings = Vec::new();
        collect_json_strings(value, "", &mut strings);
        let hit = strings
            .iter()
            .find(|(_, text)| contains_word_ci(text, needle))
            .map(|(path, _)| path.clone());
        if let Some(field) = hit {
            out.push(Json::object([
                ("kind", s(kind)),
                ("source", s(source)),
                ("field", s(field)),
                ("label", s("predicted")),
                (
                    "note",
                    s("literal mention in a committed record; dependency relation is derived from the mention and is not a proved causal dependency"),
                ),
            ]));
        }
    };
    for (rel, _, claim) in &data.claims {
        collect(rel, "claim", claim);
    }
    for (rel, _, record) in &data.constructions {
        collect(rel, "construction-record", record);
    }
    for (rel, _, _, manifest) in &data.manifests {
        collect(rel, "evidence-bundle", manifest);
    }
    if include_failures {
        for record in &data.failures {
            let rel = record.path.to_string_lossy().replace('\\', "/");
            collect(&rel, "failure-record", &record.record);
        }
    }
    out.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    out
}

fn collect_json_strings(value: &Json, prefix: &str, out: &mut Vec<(String, String)>) {
    match value {
        Json::Obj(map) => {
            for (key, child) in map {
                let lower = key.to_ascii_lowercase();
                if lower.contains("sha") || lower.contains("digest") || lower.contains("hash") {
                    continue;
                }
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                if let Json::Str(text) = child {
                    out.push((path, text.clone()));
                } else {
                    collect_json_strings(child, &path, out);
                }
            }
        }
        Json::Arr(items) => {
            for (index, child) in items.iter().enumerate() {
                let path = format!("{prefix}[{index}]");
                if let Json::Str(text) = child {
                    out.push((path, text.clone()));
                } else {
                    collect_json_strings(child, &path, out);
                }
            }
        }
        _ => {}
    }
}

fn contains_word_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let hay = haystack.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let bytes = hay.as_bytes();
    let mut offset = 0usize;
    while let Some(found) = hay[offset..].find(&needle) {
        let start = offset + found;
        let end = start + needle.len();
        let before_ok =
            start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        let after_ok =
            end >= bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if before_ok && after_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

fn build_claim_reference_items(data: &LedgerData, path: &str) -> Vec<Json> {
    let mut out = Vec::new();
    for (rel, _, claim) in &data.claims {
        let refs = claim_references_path(claim, path);
        for reference in refs {
            let mut item = BTreeMap::new();
            item.insert(
                "claim_id".into(),
                s(claim.get("id").and_then(Json::as_str).unwrap_or("")),
            );
            item.insert("claim_path".into(), s(rel.as_str()));
            for key in [
                "role",
                "kind",
                "path",
                "sha256",
                "bundle_root",
                "target",
                "transition",
                "match",
            ] {
                if let Some(value) = reference.get(key) {
                    item.insert(key.to_string(), value.clone());
                }
            }
            item.insert("label".into(), s("established"));
            out.push(Json::Obj(item));
        }
    }
    out.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    out
}

fn frontier_missing_capabilities_for_task(data: &LedgerData, task: &str) -> Vec<Json> {
    let mut out = Vec::new();
    let Some(obligation) = frontier_obligation_for(&data.frontier, task) else {
        return out;
    };
    if let Some(Json::Arr(caps)) = obligation.get("missing_capabilities") {
        for cap in caps.iter().filter_map(Json::as_str) {
            out.push(Json::object([
                ("capability", s(cap)),
                ("task", s(task)),
                (
                    "source",
                    s("research/axis-a/coverage-frontier.json#obligations[].missing_capabilities"),
                ),
                ("label", s("predicted")),
                (
                    "note",
                    s("declared heuristic missing-capability membership; may help but overlaps other capabilities and does not guarantee proof closure"),
                ),
            ]));
        }
    }
    // Also surface declared lattice required_capabilities when present.
    for row in &data.lattice {
        if row.get("task").map(String::as_str) == Some(task) {
            if let Some(caps) = row.get("required_capabilities") {
                for cap in caps.split(';').filter(|c| !c.trim().is_empty()) {
                    out.push(Json::object([
                        ("capability", s(cap.trim())),
                        ("task", s(task)),
                        ("source", s("research/axis-a/coverage-lattice.csv#required_capabilities")),
                        ("label", s("predicted")),
                        (
                            "note",
                            s("legacy lattice required-capability mapping; not a causal model or closure guarantee"),
                        ),
                    ]));
                }
            }
        }
    }
    out.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    out.dedup_by(|a, b| json::encode(a) == json::encode(b));
    out
}

fn build_task_dependents(data: &LedgerData, task: &str) -> (Json, Json, Json, Json, Json, Json) {
    let certificates = unavailable_section(
        "certificate files",
        "established",
        "no committed certificate-file-to-task binding is recorded; certificates are addressed by path",
    );
    let tasks = {
        let row = data.coverage_rows.iter().find(|row| row.task == task);
        match row {
            Some(row) => section(
                true,
                1,
                vec![Json::object([
                    ("task", s(task)),
                    ("arch", s(&row.arch)),
                    ("status", s(&row.status)),
                    ("source", s("research/axis-a/coverage.csv")),
                    ("label", s("established")),
                ])],
                "research/axis-a/coverage.csv",
                "established",
                None,
            ),
            None => unavailable_section(
                "research/axis-a/coverage.csv",
                "established",
                "task id is not present in the committed coverage ledger",
            ),
        }
    };
    let claims = claims_targeting_task(data, task);
    let claims_section = section(
        !claims.is_empty() || !data.claims.is_empty(),
        claims.len(),
        claims,
        "research/assessments/claims/*.claim.json#target.task",
        "established",
        (data.claims.is_empty()).then(|| "no committed claim files were readable".to_string()),
    );
    let bundles = manifests_for_task(data, task);
    let bundles_section = section(
        !data.manifests.is_empty(),
        bundles.len(),
        bundles,
        "research/evidence/*/MANIFEST.json#task",
        "established",
        (data.manifests.is_empty())
            .then(|| "no committed evidence bundle manifests were found".to_string()),
    );
    let constructions = constructions_for_task(data, task);
    let constructions_section = section(
        !data.constructions.is_empty(),
        constructions.len(),
        constructions,
        "research/axis-a/construction-records/*.json#task",
        "established",
        (data.constructions.is_empty())
            .then(|| "no committed construction records were readable".to_string()),
    );
    let mut obstructions = obstruction_records_for_task(data, task);
    if let Some(item) = frontier_obstruction_item(&data.frontier, task) {
        obstructions.push(item);
    }
    obstructions.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    let obstructions_section = section(
        !obstructions.is_empty(),
        obstructions.len(),
        obstructions,
        "research/failures records + research/axis-a/coverage-frontier.json obligations[]",
        "established",
        (data.failures.is_empty() && data.frontier.is_none())
            .then(|| "no failure records or fingerprint ledger were readable".to_string()),
    );
    (
        certificates,
        tasks,
        claims_section,
        bundles_section,
        constructions_section,
        obstructions_section,
    )
}

fn impact_capability(repo: &Path, artifact: ResolvedArtifact, data: &LedgerData) -> Json {
    let capability = artifact.id.clone();
    let mut unavailable: Vec<String> = Vec::new();
    let mut established_items: Vec<Json> = Vec::new();
    let mut predicted_items: Vec<Json> = Vec::new();
    let mut exceptions: Vec<Json> = Vec::new();
    let mut node_view = Json::Null;
    let mut leverage_entry = Json::Null;

    if let Some(frontier) = &data.frontier {
        if let Some(node) = frontier
            .get("capability_dependency_graph")
            .and_then(|g| g.get("capability_nodes"))
            .and_then(Json::as_array)
            .and_then(|nodes| {
                nodes
                    .iter()
                    .find(|node| node.get("id").and_then(Json::as_str) == Some(capability.as_str()))
            })
        {
            node_view = node.clone();
            established_items.push(Json::object([
                ("kind", s("capability_node")),
                ("id", s(capability.as_str())),
                ("source", s("research/axis-a/coverage-frontier.json#capability_dependency_graph.capability_nodes")),
                ("record", node.clone()),
                ("label", s("established")),
                ("note", s("recorded declared-heuristic node; costs are labelled heuristic_not_measured")),
            ]));
        }
        if let Some(edges) = frontier
            .get("capability_dependency_graph")
            .and_then(|g| g.get("edges"))
            .and_then(Json::as_array)
        {
            for edge in edges {
                let from = edge.get("from").and_then(Json::as_str).unwrap_or("");
                let to = edge.get("to").and_then(Json::as_str).unwrap_or("");
                if from == capability || to == capability {
                    established_items.push(Json::object([
                        ("kind", s("declared_prerequisite_edge")),
                        ("from", s(from)),
                        ("to", s(to)),
                        ("source", s("research/axis-a/coverage-frontier.json#capability_dependency_graph.edges")),
                        ("label", s("established")),
                        ("note", s("declared heuristic prerequisite edge, not a measured dependency")),
                    ]));
                }
            }
        }
        if let Some(entries) = frontier
            .get("leverage")
            .and_then(|l| l.get("entries"))
            .and_then(Json::as_array)
        {
            for entry in entries {
                if entry.get("capability").and_then(Json::as_str) == Some(capability.as_str()) {
                    leverage_entry = entry.clone();
                    break;
                }
            }
        }
        if let Some(node) = frontier
            .get("capability_dependency_graph")
            .and_then(|g| g.get("capability_nodes"))
            .and_then(Json::as_array)
        {
            let _ = node;
        }
    } else {
        unavailable.push("research/axis-a/coverage-frontier.json unavailable; capability node/graph facts unavailable".to_string());
        if established_items.is_empty() {
            established_items.push(Json::object([
                ("kind", s("capability_id")),
                ("id", s(capability.as_str())),
                (
                    "source",
                    s("src/tools/coverage_frontier.rs CAPABILITIES/PRIMITIVES"),
                ),
                ("label", s("established")),
            ]));
        }
    }

    let members = capability_obligation_members(&data.frontier, &capability);
    let mut task_items: Vec<Json> = Vec::new();
    let mut obstruction_items: Vec<Json> = Vec::new();
    let mut recheck_items: Vec<Json> = Vec::new();
    let mut claim_items: Vec<Json> = Vec::new();
    let mut bundle_items: Vec<Json> = Vec::new();
    let mut construction_items: Vec<Json> = Vec::new();
    let mut seen_claims: BTreeSet<String> = BTreeSet::new();
    for (task, item) in &members {
        task_items.push(item.clone());
        predicted_items.push(Json::object([
            ("kind", s("capability_obligation_member")),
            ("task", s(task.as_str())),
            ("source", s("research/axis-a/coverage-frontier.json#obligations[]")),
            ("label", s("predicted")),
            ("note", s("task lists this capability as missing; membership is declared heuristic metadata")),
        ]));
        if let Some(obs) = frontier_obstruction_item(&data.frontier, task) {
            obstruction_items.push(obs);
        }
        if let Some(obs_records) = Some(obstruction_records_for_task(data, task)) {
            obstruction_items.extend(obs_records);
        }
        for claim in claims_targeting_task(data, task) {
            let key = format!(
                "{}:{}",
                json_string(&claim, "claim_id").unwrap_or_default(),
                json_string(&claim, "path").unwrap_or_default()
            );
            if seen_claims.insert(key) {
                claim_items.push(claim);
            }
        }
        if let Some(row) = data.coverage_rows.iter().find(|row| &row.task == task) {
            let _ = row;
        }
        for bundle in manifests_for_task(data, task) {
            bundle_items.push(bundle);
        }
        for construction in constructions_for_task(data, task) {
            construction_items.push(construction);
        }
        recheck_items.push(Json::object([
            ("kind", s("task_obligation")),
            ("task", s(task.as_str())),
            ("source", s("research/axis-a/coverage-frontier.json#obligations[]")),
            ("label", s("predicted")),
            (
                "reason",
                s("if this capability changes or is implemented, the task's obligation classification and any derived evidence require recheck"),
            ),
        ]));
    }
    task_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    task_items.dedup_by(|a, b| json::encode(a) == json::encode(b));
    obstruction_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    obstruction_items.dedup_by(|a, b| json::encode(a) == json::encode(b));
    claim_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    claim_items.dedup();
    bundle_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    bundle_items.dedup();
    construction_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    construction_items.dedup();

    // Invalidated if capability changes: the obligations that list it.
    let invalid_if_changed = if members.is_empty() {
        unavailable_section(
            "research/axis-a/coverage-frontier.json#obligations[]",
            "predicted",
            "no committed obligation lists this capability; what becomes invalid if it changes is unknown rather than fabricated",
        )
    } else {
        section(
            true,
            recheck_items.len(),
            recheck_items.clone(),
            "research/axis-a/coverage-frontier.json#obligations[]",
            "predicted",
            None,
        )
    };

    // Additional relationships: leverage entry and prerequisite closure.
    let mut additional_items = Vec::new();
    if !leverage_entry.is_null() {
        additional_items.push(Json::object([
            ("kind", s("frontier_leverage_entry")),
            ("capability", s(capability.as_str())),
            ("record", leverage_entry.clone()),
            ("source", s("research/axis-a/coverage-frontier.json#leverage.entries")),
            ("label", s("predicted")),
            (
                "note",
                s("heuristic leverage priority signal; overlaps other capabilities and does not guarantee proof closure"),
            ),
        ]));
    }
    if !node_view.is_null() {
        if let Some(prereqs) = node_view.get("prerequisites").cloned() {
            if prereqs.as_array().is_some_and(|items| !items.is_empty()) {
                additional_items.push(Json::object([
                    ("kind", s("declared_prerequisites")),
                    ("capability", s(capability.as_str())),
                    ("prerequisites", prereqs),
                    ("source", s("research/axis-a/coverage-frontier.json#capability_dependency_graph.capability_nodes[].prerequisites")),
                    ("label", s("predicted")),
                    ("note", s("declared heuristic prerequisites; an additional relationship may help but is not guaranteed")),
                ]));
            }
        }
    }
    let additional = if additional_items.is_empty() {
        unavailable_section(
            "research/axis-a/coverage-frontier.json",
            "predicted",
            "no frontier leverage entry or graph node is recorded for this capability",
        )
    } else {
        section(
            true,
            additional_items.len(),
            additional_items,
            "research/axis-a/coverage-frontier.json#leverage + capability_dependency_graph",
            "predicted",
            None,
        )
    };

    let obstructions = if obstruction_items.is_empty() {
        unavailable_section(
            "research/failures + research/axis-a/coverage-frontier.json",
            "established",
            "no committed obstruction/refusal classification is associated with the obligations that list this capability",
        )
    } else {
        section(
            true,
            obstruction_items.len(),
            obstruction_items,
            "research/failures records + research/axis-a/coverage-frontier.json obligations[]",
            "established",
            None,
        )
    };

    let reusable = unavailable_section(
        "evidence artifact ledgers",
        "established",
        "a capability is a missing-capability class, not an evidence artifact; no reusable evidence bundle is bound to it",
    );
    let recheck = if recheck_items.is_empty() {
        unavailable_section(
            "research/axis-a/coverage-frontier.json#obligations[]",
            "predicted",
            "no affected task obligations are recorded for this capability",
        )
    } else {
        section(
            true,
            recheck_items.len(),
            recheck_items,
            "research/axis-a/coverage-frontier.json#obligations[]",
            "predicted",
            None,
        )
    };
    let dependents = Json::object([
        (
            "certificates",
            unavailable_section(
                "certificate files",
                "established",
                "no committed certificate-file-to-capability dependency is recorded",
            ),
        ),
        (
            "tasks",
            section(
                !members.is_empty() || data.frontier.is_some(),
                members.len(),
                task_items,
                "research/axis-a/coverage-frontier.json#obligations[]",
                "predicted",
                if data.frontier.is_none() {
                    Some("coverage-frontier.json unavailable; task membership unknown".to_string())
                } else {
                    None
                },
            ),
        ),
        (
            "claims",
            section(
                !claim_items.is_empty() || !data.claims.is_empty(),
                claim_items.len(),
                claim_items,
                "research/assessments/claims/*.claim.json#target.task",
                "predicted",
                None,
            ),
        ),
        (
            "evidence_bundles",
            section(
                !bundle_items.is_empty() || !data.manifests.is_empty(),
                bundle_items.len(),
                bundle_items,
                "research/evidence/*/MANIFEST.json#task",
                "predicted",
                None,
            ),
        ),
        (
            "construction_records",
            section(
                !construction_items.is_empty() || !data.constructions.is_empty(),
                construction_items.len(),
                construction_items,
                "research/axis-a/construction-records/*.json#task",
                "predicted",
                None,
            ),
        ),
        ("obstructions", obstructions.clone()),
    ]);

    if data.frontier.is_none() {
        unavailable.push("capability membership and obstruction association unavailable without research/axis-a/coverage-frontier.json".to_string());
    }
    let _ = repo;
    let _ = exceptions;
    let established = section(
        !established_items.is_empty(),
        established_items.len(),
        established_items,
        "committed capability graph/definition records",
        "established",
        None,
    );
    let predicted = section(
        !members.is_empty() || data.frontier.is_some(),
        predicted_items.len(),
        predicted_items,
        "research/axis-a/coverage-frontier.json#obligations[]",
        "predicted",
        (data.frontier.is_none())
            .then(|| "coverage-frontier.json unavailable; task consequences unknown".to_string()),
    );
    let assumptions = unavailable_section(
        "research/assumptions.json",
        "established",
        "capability records do not state an assumption dependency; assumptions are explicit unknown for this artifact",
    );
    impact_skeleton(
        artifact,
        established,
        predicted,
        dependents,
        invalid_if_changed,
        obstructions,
        additional,
        reusable,
        recheck,
        assumptions,
        unavailable,
    )
}

fn impact_lemma_like(
    repo: &Path,
    artifact: ResolvedArtifact,
    data: &LedgerData,
    is_lemmas: bool,
) -> Json {
    let id = artifact.id.clone();
    let mut unavailable = Vec::new();
    let mut established_items = Vec::new();
    let mut predicted_items = Vec::new();
    let mut recheck_items = Vec::new();
    let mut assumption_section = unavailable_section(
        "research/assumptions.json",
        "established",
        "lemma/kernel records do not declare assumption dependencies",
    );
    let mut reusable_items = Vec::new();
    if is_lemmas {
        for (name, item) in read_lemmas(repo) {
            if name == id {
                established_items.push(Json::object([
                    ("kind", s("lemma_record")),
                    ("name", s(name.as_str())),
                    ("record", item.clone()),
                    (
                        "source",
                        s("research/axis-a/conservation-lemmas.json / kernel-lemmas.json"),
                    ),
                    ("label", s("established")),
                ]));
                reusable_items.push(Json::object([
                    ("kind", s("lemma_definition")),
                    ("name", s(name.as_str())),
                    (
                        "source",
                        s("research/axis-a/conservation-lemmas.json / kernel-lemmas.json"),
                    ),
                    ("label", s("established")),
                    (
                        "note",
                        s("reusable while the lemma record and its recorded digest are unchanged"),
                    ),
                ]));
            }
        }
    } else {
        for entry in read_assumptions(repo) {
            if entry.get("id").and_then(Json::as_str) == Some(id.as_str()) {
                established_items.push(Json::object([
                    ("kind", s("assumption_record")),
                    ("id", s(id.as_str())),
                    ("record", entry.clone()),
                    ("source", s("research/assumptions.json")),
                    ("label", s("established")),
                ]));
                assumption_section = section(
                    true,
                    1,
                    vec![Json::object([
                        ("id", s(id.as_str())),
                        ("class", entry.get("class").cloned().unwrap_or(Json::Null)),
                        (
                            "meaning",
                            entry.get("meaning").cloned().unwrap_or(Json::Null),
                        ),
                        ("scope", entry.get("scope").cloned().unwrap_or(Json::Null)),
                        (
                            "provenance",
                            entry.get("provenance").cloned().unwrap_or(Json::Null),
                        ),
                        (
                            "justification",
                            entry.get("justification").cloned().unwrap_or(Json::Null),
                        ),
                        (
                            "invalidation",
                            entry.get("invalidation").cloned().unwrap_or(Json::Null),
                        ),
                        ("source", s("research/assumptions.json")),
                        ("label", s("established")),
                    ])],
                    "research/assumptions.json",
                    "established",
                    None,
                );
                reusable_items.push(Json::object([
                    ("kind", s("assumption_record")),
                    ("id", s(id.as_str())),
                    ("source", s("research/assumptions.json")),
                    ("label", s("established")),
                    ("note", s("reusable while the assumption record is unchanged; invalidation condition is recorded in the entry")),
                ]));
            }
        }
    }
    let refs = scan_literal_references(data, &id, is_lemmas);
    for reference in &refs {
        predicted_items.push(reference.clone());
        recheck_items.push(Json::object([
            ("kind", reference.get("kind").cloned().unwrap_or(s("record"))),
            (
                "source",
                reference.get("source").cloned().unwrap_or(Json::Null),
            ),
            (
                "field",
                reference.get("field").cloned().unwrap_or(Json::Null),
            ),
            (
                "reason",
                s("committed record mentions this artifact literally; a change requires recheck of any conclusion relying on it"),
            ),
            ("label", s("predicted")),
        ]));
    }
    let refs_section = if refs.is_empty() {
        unavailable_section(
            "research/assessments/claims + research/evidence + research/axis-a/construction-records + research/failures",
            "predicted",
            &format!(
                "no committed claim, evidence manifest, construction record or failure record mentions {id:?} literally; dependency and affected evidence are unknown rather than fabricated"
            ),
        )
    } else {
        section(
            true,
            refs.len(),
            refs.clone(),
            "committed records with a literal mention of this artifact",
            "predicted",
            None,
        )
    };
    let invalid_if_changed = if refs.is_empty() {
        unavailable_section(
            "committed records",
            "predicted",
            &format!(
                "no committed record declares a dependency on {id:?}; what becomes invalid if it changes is unknown rather than fabricated"
            ),
        )
    } else {
        section(
            true,
            recheck_items.len(),
            recheck_items.clone(),
            "committed records referencing this artifact",
            "predicted",
            None,
        )
    };
    let mut obstruction_items = Vec::new();
    for record in &data.failures {
        if contains_word_ci(&json::encode(&record.record), &id) {
            obstruction_items.push(Json::object([
                ("record_id", s(record.id.as_str())),
                ("record_class", s(record.record_class.as_str())),
                (
                    "source",
                    s(record.path.to_string_lossy().replace('\\', "/")),
                ),
                ("label", s("established")),
            ]));
        }
    }
    let obstructions = if obstruction_items.is_empty() {
        unavailable_section(
            "research/failures",
            "established",
            &format!("no committed failure record mentions {id:?}; no obstructions are associated"),
        )
    } else {
        section(
            true,
            obstruction_items.len(),
            obstruction_items,
            "research/failures records",
            "established",
            None,
        )
    };
    let additional = unavailable_section(
        "research/axis-a/coverage-frontier.json",
        "predicted",
        &format!("no committed dependency graph links {id:?} to capabilities or tasks; additional relationships unknown"),
    );
    let reusable = if reusable_items.is_empty() {
        unavailable_section(
            "committed records",
            "established",
            "no reusable record is available for this artifact",
        )
    } else {
        section(
            true,
            reusable_items.len(),
            reusable_items,
            "committed ledger records",
            "established",
            None,
        )
    };
    let dependents = Json::object([
        (
            "certificates",
            unavailable_section(
                "certificate files",
                "established",
                "no committed certificate-file dependency is recorded",
            ),
        ),
        (
            "tasks",
            unavailable_section(
                "research/assessments/claims + construction records",
                "predicted",
                "no committed task association is recorded via a literal mention",
            ),
        ),
        (
            "claims",
            refs_section.clone(),
        ),
        (
            "evidence_bundles",
            unavailable_section(
                "research/evidence",
                "predicted",
                "bundle membership is reported through the literal-reference section; no explicit manifest dependency field exists",
            ),
        ),
        (
            "construction_records",
            unavailable_section(
                "research/axis-a/construction-records",
                "predicted",
                "construction-record membership is reported through the literal-reference section",
            ),
        ),
        ("obstructions", obstructions.clone()),
    ]);
    if refs.is_empty() {
        unavailable.push(format!(
            "no committed record references {id:?} literally; downstream impact is unknown"
        ));
    }
    let _ = recheck_items;
    let established = section(
        !established_items.is_empty(),
        established_items.len(),
        established_items,
        "committed lemma/assumption ledger",
        "established",
        None,
    );
    let predicted = if refs.is_empty() {
        refs_section
    } else {
        section(
            true,
            refs.len(),
            refs.clone(),
            "committed records mentioning this artifact",
            "predicted",
            None,
        )
    };
    let recheck = if refs.is_empty() {
        unavailable_section(
            "committed records",
            "predicted",
            "no downstream committed records are known; no recheck list can be derived",
        )
    } else {
        let items: Vec<Json> = predicted
            .get("items")
            .and_then(Json::as_array)
            .map(|items| items.to_vec())
            .unwrap_or_default()
            .into_iter()
            .map(|item| {
                Json::object([
                    (
                        "kind",
                        item.get("kind").cloned().unwrap_or(s("record")),
                    ),
                    (
                        "source",
                        item.get("source").cloned().unwrap_or(Json::Null),
                    ),
                    (
                        "reason",
                        s("committed record mentions this artifact literally; a change requires recheck"),
                    ),
                    ("label", s("predicted")),
                ])
            })
            .collect();
        let count = predicted.get("count").and_then(Json::as_u64).unwrap_or(0) as usize;
        section(
            true,
            count,
            items,
            "committed records referencing this artifact",
            "predicted",
            None,
        )
    };
    let _ = is_lemmas;
    impact_skeleton(
        artifact,
        established,
        predicted,
        dependents,
        invalid_if_changed,
        obstructions,
        additional,
        reusable,
        recheck,
        assumption_section,
        unavailable,
    )
}

fn impact_evidence_bundle(repo: &Path, artifact: ResolvedArtifact, data: &LedgerData) -> Json {
    let manifest_path = artifact.path.clone().unwrap_or_default();
    let bundle_root = manifest_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| repo.to_path_buf());
    let manifest_rel = relative_display(repo, &manifest_path);
    let mut unavailable: Vec<String> = Vec::new();
    let (manifest_bytes, manifest) = match read_json_file(&manifest_path) {
        Some(value) => value,
        None => {
            return impact_skeleton(
                artifact,
                unavailable_section("evidence manifest", "established", "manifest unreadable"),
                unavailable_section("evidence manifest", "predicted", "manifest unreadable"),
                Json::object([(
                    "tasks",
                    unavailable_section("manifest", "established", "manifest unreadable"),
                )]),
                unavailable_section("evidence manifest", "established", "manifest unreadable"),
                unavailable_section("evidence manifest", "established", "manifest unreadable"),
                unavailable_section("evidence manifest", "predicted", "manifest unreadable"),
                unavailable_section("evidence manifest", "established", "manifest unreadable"),
                unavailable_section("evidence manifest", "established", "manifest unreadable"),
                unavailable_section("assumptions", "established", "manifest unreadable"),
                vec!["evidence manifest unreadable".to_string()],
            );
        }
    };
    let task = manifest
        .get("task")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let mut established_items: Vec<Json> = Vec::new();
    established_items.push(Json::object([
        ("kind", s("evidence_manifest")),
        ("path", s(manifest_rel.as_str())),
        ("bytes", n(manifest_bytes.len())),
        ("sha256", s(sha256::hex(&manifest_bytes))),
        (
            "schema",
            manifest.get("schema").cloned().unwrap_or(Json::Null),
        ),
        ("task", s(task.as_str())),
        (
            "created_utc",
            manifest.get("created_utc").cloned().unwrap_or(Json::Null),
        ),
        ("source", s(manifest_rel.as_str())),
        ("label", s("established")),
    ]));
    let mut member_items: Vec<Json> = Vec::new();
    let mut reusable_items: Vec<Json> = Vec::new();
    let mut integrity_failures: Vec<Json> = Vec::new();
    let mut member_paths: BTreeSet<String> = BTreeSet::new();
    if let Some(files) = manifest.get("files").and_then(Json::as_array) {
        for file in files {
            let name = file.get("name").and_then(Json::as_str).unwrap_or("");
            if name.is_empty() {
                continue;
            }
            let expected_sha = file.get("sha256").and_then(Json::as_str).unwrap_or("");
            let expected_bytes = value_as_u64(file.get("bytes"));
            let candidate = bundle_root.join(name);
            let path_problem = evidence_bundle::bundle_path_problem(name);
            let actual = if path_problem.is_none() && candidate.is_file() {
                safe_read(&candidate).ok()
            } else {
                None
            };
            let actual_sha = actual.as_ref().map(|bytes| sha256::hex(bytes));
            let actual_bytes = actual.as_ref().map(|bytes| bytes.len() as u64);
            let digest_ok = actual_sha
                .as_deref()
                .is_some_and(|sha| sha.eq_ignore_ascii_case(expected_sha));
            let bytes_ok = match (actual_bytes, expected_bytes) {
                (Some(actual), Some(expected)) => actual == expected,
                _ => false,
            };
            let member_rel = relative_display(repo, &candidate);
            member_paths.insert(
                candidate
                    .strip_prefix(repo)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| member_rel.clone()),
            );
            let ok = path_problem.is_none() && actual.is_some() && digest_ok && bytes_ok;
            let item = Json::object([
                ("kind", s("bundle_member")),
                ("name", s(name)),
                ("path", s(member_rel.as_str())),
                ("expected_sha256", s(expected_sha)),
                ("actual_sha256", nullable_str(actual_sha.as_deref())),
                (
                    "expected_bytes",
                    expected_bytes.map(n64).unwrap_or(Json::Null),
                ),
                ("actual_bytes", actual_bytes.map(n64).unwrap_or(Json::Null)),
                ("exists", Json::Bool(actual.is_some())),
                ("digest_ok", Json::Bool(digest_ok)),
                ("bytes_ok", Json::Bool(bytes_ok)),
                (
                    "path_problem",
                    path_problem.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
                ("ok", Json::Bool(ok)),
                ("source", s(manifest_rel.as_str())),
                ("label", s("established")),
            ]);
            member_items.push(item.clone());
            if ok {
                reusable_items.push(Json::object([
                    ("kind", s("bundle_member")),
                    ("name", s(name)),
                    ("path", s(member_rel.as_str())),
                    ("sha256", s(expected_sha)),
                    ("bytes", expected_bytes.map(n64).unwrap_or(Json::Null)),
                    ("digest_verified", Json::Bool(true)),
                    ("source", s(manifest_rel.as_str())),
                    ("label", s("established")),
                    (
                        "condition",
                        s("reusable only while the consuming claim/task digests (object, statement, conclusion, answer) match this member"),
                    ),
                ]));
            } else {
                integrity_failures.push(Json::object([
                    ("name", s(name)),
                    ("path", s(member_rel.as_str())),
                    (
                        "reason",
                        s("member missing or digest/size/path check failed"),
                    ),
                    ("label", s("established")),
                ]));
            }
        }
    }

    let claim_refs = build_claim_reference_items(data, &manifest_rel);
    let mut claim_refs = claim_refs;
    if let Some(member_note) = &artifact.note {
        if let Some(member) = member_note
            .split(';')
            .next()
            .and_then(|p| p.strip_prefix("member="))
        {
            let member_rel = format!(
                "{}/{}",
                manifest_rel.trim_end_matches("/MANIFEST.json"),
                member
            );
            for extra in build_claim_reference_items(data, &member_rel) {
                claim_refs.push(extra);
            }
        }
    }
    claim_refs.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    claim_refs.dedup();
    let coverage_row = data.coverage_rows.iter().find(|row| row.task == task);
    let constructions = constructions_for_task(data, &task);
    let manifests = manifests_for_task(data, &task);
    let (
        certificates,
        tasks,
        claims_section,
        bundles_section,
        constructions_section,
        obstructions_section,
    ) = build_task_dependents(data, &task);
    let _ = claims_section;
    let _ = bundles_section;
    let _ = constructions_section;
    let _ = certificates;

    // Predicted consequences from frontier/lattice.
    let mut predicted_items = Vec::new();
    if let Some(obligation) = frontier_obligation_for(&data.frontier, &task) {
        predicted_items.push(Json::object([
            ("kind", s("frontier_obligation")),
            ("task", s(task.as_str())),
            (
                "missing_capabilities",
                obligation
                    .get("missing_capabilities")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "refusal_overlay",
                obligation
                    .get("refusal_overlay")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "diagnostic_evidence",
                obligation
                    .get("diagnostic_evidence")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "source",
                s("research/axis-a/coverage-frontier.json#obligations[]"),
            ),
            ("label", s("predicted")),
            (
                "note",
                s("task obligation membership is declared heuristic metadata"),
            ),
        ]));
    }
    for gap in frontier_missing_capabilities_for_task(data, &task) {
        predicted_items.push(gap);
    }
    let predicted = if predicted_items.is_empty() {
        unavailable_section(
            "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
            "predicted",
            if task.is_empty() {
                "manifest records no task id; no frontier/lattice consequence is inferred"
            } else {
                "no frontier obligation or lattice capability row is recorded for this task"
            },
        )
    } else {
        section(
            true,
            predicted_items.len(),
            predicted_items,
            "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
            "predicted",
            None,
        )
    };

    // Invalid if changed.
    let mut invalid_items: Vec<Json> = Vec::new();
    invalid_items.push(Json::object([
        ("kind", s("evidence_bundle_integrity")),
        ("path", s(manifest_rel.as_str())),
        ("member", artifact.note.clone().map(s).unwrap_or(Json::Null)),
        (
            "reason",
            s("any manifest or member byte change invalidates the recorded digests; consumers must recheck"),
        ),
        ("label", s("established")),
    ]));
    for claim in &claim_refs {
        let mut item = BTreeMap::new();
        item.insert("kind".into(), s("claim_role_dependency"));
        for key in ["claim_id", "claim_path", "role", "path", "sha256", "match"] {
            if let Some(value) = claim.get(key) {
                item.insert(key.to_string(), value.clone());
            }
        }
        item.insert(
            "reason".into(),
            s("claim role binds this evidence path/digest; a change invalidates the claim until rechecked"),
        );
        item.insert("label".into(), s("established"));
        invalid_items.push(Json::Obj(item));
    }
    if let Some(row) = coverage_row {
        invalid_items.push(Json::object([
            ("kind", s("task_obligation")),
            ("task", s(row.task.as_str())),
            ("status", s(row.status.as_str())),
            ("source", s("research/axis-a/coverage.csv")),
            (
                "reason",
                s("the coverage/evidence record for this task describes the bundle's target; derived claims may need recheck"),
            ),
            ("label", s("established")),
        ]));
    }

    let mut recheck_items = Vec::new();
    recheck_items.push(Json::object([
        ("kind", s("evidence_bundle")),
        ("path", s(manifest_rel.as_str())),
        (
            "reason",
            s("manifest/member integrity must be rechecked after any change"),
        ),
        ("label", s("established")),
    ]));
    for item in &claim_refs {
        recheck_items.push(Json::object([
            (
                "kind",
                s("claim"),
            ),
            (
                "claim_id",
                item.get("claim_id").cloned().unwrap_or(Json::Null),
            ),
            (
                "path",
                item.get("claim_path").cloned().unwrap_or(Json::Null),
            ),
            (
                "reason",
                s("claim role depends on this evidence path; recheck the claim if the evidence changes"),
            ),
            ("label", s("established")),
        ]));
    }
    for failure in &integrity_failures {
        recheck_items.push(Json::object([
            ("kind", s("bundle_member_integrity")),
            ("path", failure.get("path").cloned().unwrap_or(Json::Null)),
            (
                "reason",
                failure.get("reason").cloned().unwrap_or(Json::Null),
            ),
            ("label", s("established")),
        ]));
    }

    let reusable = if reusable_items.is_empty() {
        unavailable_section(
            "evidence bundle members",
            "established",
            "no member passes its recorded digest/size check; nothing is marked reusable",
        )
    } else {
        let mut map = BTreeMap::new();
        map.insert("available".into(), Json::Bool(true));
        map.insert("count".into(), n(reusable_items.len()));
        let (shown, omitted) = bounded(reusable_items, ITEM_CAP);
        map.insert("items".into(), shown);
        map.insert("omitted".into(), n(omitted));
        map.insert("source".into(), s(manifest_rel.as_str()));
        map.insert("label".into(), s("established"));
        map.insert(
            "reason".into(),
            if integrity_failures.is_empty() {
                Json::Null
            } else {
                s("some members failed integrity checks and are excluded from the reusable set")
            },
        );
        Json::Obj(map)
    };

    let additional = {
        let mut items = Vec::new();
        for gap in frontier_missing_capabilities_for_task(data, &task) {
            let mut map = BTreeMap::new();
            for key in ["capability", "task", "source", "label", "note"] {
                if let Some(value) = gap.get(key) {
                    map.insert(key.to_string(), value.clone());
                }
            }
            map.insert("kind".into(), s("capability_relationship_may_help"));
            items.push(Json::Obj(map));
        }
        if items.is_empty() {
            unavailable_section(
                "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                "predicted",
                "no declared capability relationship is recorded for this task; additional relationships are unknown",
            )
        } else {
            section(
                true,
                items.len(),
                items,
                "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                "predicted",
                None,
            )
        }
    };

    let _ = data;
    let established_items_sorted = {
        let mut items = established_items;
        for member in member_items {
            items.push(member);
        }
        if let Some(row) = coverage_row {
            items.push(Json::object([
                ("kind", s("coverage_row")),
                ("task", s(row.task.as_str())),
                ("arch", s(row.arch.as_str())),
                ("op", s(row.op.as_str())),
                ("family", s(row.family.as_str())),
                ("status", s(row.status.as_str())),
                ("source", s("research/axis-a/coverage.csv")),
                ("label", s("established")),
            ]));
        }
        for construction in &constructions {
            items.push(construction.clone());
        }
        for claim in &claim_refs {
            items.push(claim.clone());
        }
        items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
        items
    };
    established_items_sorted.len();
    let established = section(
        true,
        established_items_sorted.len(),
        established_items_sorted,
        "evidence manifest + members + committed coverage/claims/construction records",
        "established",
        None,
    );

    let dependents = Json::object([
        ("certificates", certificates),
        ("tasks", tasks),
        (
            "claims",
            section(
                !claim_refs.is_empty() || !data.claims.is_empty(),
                claim_refs.len(),
                claim_refs.clone(),
                "research/assessments/claims/*.claim.json#required[].path",
                "established",
                None,
            ),
        ),
        (
            "evidence_bundles",
            section(
                true,
                manifests.len().max(1),
                if manifests.is_empty() {
                    vec![Json::object([
                        ("manifest", s(manifest_rel.as_str())),
                        ("task", s(task.as_str())),
                        ("label", s("established")),
                    ])]
                } else {
                    manifests
                },
                "research/evidence/*/MANIFEST.json#task",
                "established",
                None,
            ),
        ),
        (
            "construction_records",
            section(
                !constructions.is_empty() || !data.constructions.is_empty(),
                constructions.len(),
                constructions,
                "research/axis-a/construction-records/*.json#task",
                "established",
                None,
            ),
        ),
        ("obstructions", obstructions_section),
    ]);

    if !integrity_failures.is_empty() {
        unavailable.push(format!(
            "{} bundle member(s) failed current integrity checks; the evidence bundle is not fully intact",
            integrity_failures.len()
        ));
    }
    let invalid_section = section(
        true,
        invalid_items.len(),
        invalid_items,
        "manifest members + claims + coverage task row",
        "established",
        None,
    );
    let assumptions = unavailable_section(
        "research/assumptions.json",
        "established",
        "evidence-bundle manifests record role digests, not explicit assumptions; assumptions are explicit unknown for this artifact",
    );
    impact_skeleton(
        artifact,
        established,
        predicted,
        dependents,
        invalid_section,
        obstructions_section_for_impact(data, &task, manifest_rel.as_str()),
        additional,
        reusable,
        section(
            true,
            recheck_items.len(),
            recheck_items,
            "evidence bundle + dependent claims",
            "established",
            None,
        ),
        assumptions,
        unavailable,
    )
}

fn obstructions_section_for_impact(data: &LedgerData, task: &str, source: &str) -> Json {
    let mut items = obstruction_records_for_task(data, task);
    if let Some(item) = frontier_obstruction_item(&data.frontier, task) {
        items.push(item);
    }
    items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    if items.is_empty() {
        unavailable_section(
            source,
            "established",
            "no committed obstruction/refusal record references this task",
        )
    } else {
        section(
            true,
            items.len(),
            items,
            "research/failures + research/axis-a/coverage-frontier.json obligations[]",
            "established",
            None,
        )
    }
}

fn impact_certificate(repo: &Path, artifact: ResolvedArtifact, data: &LedgerData) -> Json {
    let path = artifact.path.clone().unwrap_or_default();
    let bytes = safe_read(&path).unwrap_or_default();
    let digest = sha256::hex(&bytes);
    let display = artifact
        .display_path
        .clone()
        .unwrap_or_else(|| relative_display(repo, &path));
    let report = refcheck::diagnose(&path);
    let stages_ok = report
        .stages
        .iter()
        .filter(|stage| stage.outcome.is_ok())
        .count();
    let refused: Vec<Json> = report
        .stages
        .iter()
        .filter_map(|stage| {
            stage.outcome.reason().map(|reason| {
                Json::object([
                    ("stage", s(stage.stage.name())),
                    ("outcome", s(stage.outcome.label())),
                    ("reason", s(reason)),
                    ("detail", s(stage.detail.clone())),
                    ("label", s("established")),
                    (
                        "note",
                        s("refcheck::diagnose stage report; this is diagnostic evidence, not a verification verdict"),
                    ),
                ])
            })
        })
        .collect();
    let blobs_ok = report.blobs.iter().all(|blob| blob.ok());
    let mut established_items = Vec::new();
    established_items.push(Json::object([
        ("kind", s("certificate_file")),
        ("path", s(display.as_str())),
        ("bytes", n(bytes.len())),
        ("sha256", s(digest.as_str())),
        ("schema_version", s("tekmerion-native-cert v1")),
        (
            "parse_stage_ok",
            Json::Bool(report.stage(refcheck::Stage::Parse).outcome.is_ok()),
        ),
        ("blob_count", n(report.blobs.len())),
        ("blobs_ok", Json::Bool(blobs_ok)),
        ("stages_recorded", n(report.stages.len())),
        ("stages_ok", n(stages_ok)),
        (
            "proposition",
            nullable_str(report.proposition.as_deref()),
        ),
        (
            "proposition_digest",
            nullable_str(report.proposition_digest.as_deref()),
        ),
        ("source", s(display.as_str())),
        ("label", s("established")),
        (
            "note",
            s("file identity and parser/diagnostic stage report from refcheck::diagnose; no verification verdict is issued by impact"),
        ),
    ]));
    for blob in &report.blobs {
        established_items.push(Json::object([
            ("kind", s("certificate_blob_identity")),
            ("blob_kind", s(blob.kind.as_str())),
            ("declared_digest", s(blob.declared_digest.as_str())),
            ("computed_digest", s(blob.computed_digest.as_str())),
            ("declared_len", n(blob.declared_len)),
            ("actual_len", n(blob.actual_len)),
            ("digest_ok", Json::Bool(blob.digest_ok)),
            ("length_ok", Json::Bool(blob.length_ok)),
            ("source", s(display.as_str())),
            ("label", s("established")),
        ]));
    }
    let claim_refs = build_claim_reference_items(data, &display);
    let mut claim_items = claim_refs.clone();
    for claim in &claim_refs {
        if let Some(claim_path) = json_string(claim, "claim_path") {
            if let Some((_, _, doc)) = data.claims.iter().find(|(rel, _, _)| rel == &claim_path) {
                if let Some(task) = doc
                    .get("target")
                    .and_then(|t| t.get("task"))
                    .and_then(Json::as_str)
                {
                    claim_items.push(Json::object([
                        (
                            "claim_id",
                            s(doc.get("id").and_then(Json::as_str).unwrap_or("")),
                        ),
                        ("task", s(task)),
                        ("source", s(claim_path.as_str())),
                        ("label", s("established")),
                    ]));
                }
            }
        }
    }
    let mut task_items = Vec::new();
    for claim in &claim_items {
        if let Some(task) = json_string(claim, "task") {
            task_items.push(Json::object([
                ("task", s(task.as_str())),
                (
                    "source",
                    s("research/assessments/claims/*.claim.json#target.task"),
                ),
                ("label", s("established")),
            ]));
        }
    }
    task_items.sort_by(|a, b| json::encode(a).cmp(&json::encode(b)));
    task_items.dedup();

    let predicted = unavailable_section(
        "research/axis-a/coverage-frontier.json",
        "predicted",
        "a native certificate file carries no task id; no coverage/frontier consequence is inferred from the file alone",
    );
    let invalid_items = {
        let mut items = vec![Json::object([
            ("kind", s("certificate")),
            ("path", s(display.as_str())),
            ("sha256", s(digest.as_str())),
            (
                "reason",
                s("any byte change alters the certificate digest and invalidates prior checks of these bytes"),
            ),
            ("label", s("established")),
        ])];
        for claim in &claim_refs {
            let mut item = BTreeMap::new();
            item.insert("kind".into(), s("claim_role_dependency"));
            for key in ["claim_id", "claim_path", "role", "path", "sha256"] {
                if let Some(value) = claim.get(key) {
                    item.insert(key.to_string(), value.clone());
                }
            }
            item.insert(
                "reason".into(),
                s("claim role binds this certificate path/digest; a change invalidates the claim until rechecked"),
            );
            item.insert("label".into(), s("established"));
            items.push(Json::Obj(item));
        }
        items
    };
    let obstructions = if refused.is_empty() {
        unavailable_section(
            display.as_str(),
            "established",
            if report.blobs.iter().all(|blob| blob.ok()) {
                "refcheck::diagnose reports no refused stage; no committed failure-store obstruction record references this certificate"
            } else {
                "blob identity checks fail; no structured refusal reason was recorded"
            },
        )
    } else {
        section(
            true,
            refused.len(),
            refused,
            display.as_str(),
            "established",
            Some("diagnostic parser/stage refusals only; not a mathematical verdict".to_string()),
        )
    };
    let additional = unavailable_section(
        "research/axis-a/coverage-frontier.json",
        "predicted",
        "a certificate file has no committed capability or task binding; additional relationships are unknown",
    );
    let reusable_items = if blobs_ok && report.stage(refcheck::Stage::Parse).outcome.is_ok() {
        vec![Json::object([
            ("kind", s("certificate")),
            ("path", s(display.as_str())),
            ("sha256", s(digest.as_str())),
            ("bytes", n(bytes.len())),
            ("self_contained", Json::Bool(true)),
            ("digest_verified", Json::Bool(true)),
            ("source", s(display.as_str())),
            ("label", s("established")),
            (
                "condition",
                s("reusable only while the certificate sha256 matches; recheck offline with `tekmerion check <path> --offline --format json`"),
            ),
        ])]
    } else {
        Vec::new()
    };
    let reusable = if reusable_items.is_empty() {
        unavailable_section(
            display.as_str(),
            "established",
            "certificate integrity checks fail; the file is not marked reusable",
        )
    } else {
        section(
            true,
            reusable_items.len(),
            reusable_items,
            display.as_str(),
            "established",
            None,
        )
    };
    let recheck_items = {
        let mut items = vec![Json::object([
            ("kind", s("certificate")),
            ("path", s(display.as_str())),
            ("reason", s("run `tekmerion check <path> --offline --format json` to re-establish any verdict")),
            ("label", s("established")),
        ])];
        for claim in &claim_refs {
            items.push(Json::object([
                ("kind", s("claim")),
                ("claim_id", claim.get("claim_id").cloned().unwrap_or(Json::Null)),
                ("path", claim.get("claim_path").cloned().unwrap_or(Json::Null)),
                (
                    "reason",
                    s("claim role depends on this certificate path; recheck if the certificate changes"),
                ),
                ("label", s("established")),
            ]));
        }
        items
    };
    let dependents = Json::object([
        (
            "certificates",
            section(
                true,
                1,
                vec![Json::object([
                    ("path", s(display.as_str())),
                    ("sha256", s(digest.as_str())),
                    ("label", s("established")),
                ])],
                display.as_str(),
                "established",
                None,
            ),
        ),
        (
            "tasks",
            section(
                !task_items.is_empty() || data.claims.is_empty(),
                task_items.len(),
                task_items,
                "research/assessments/claims/*.claim.json#target.task",
                "established",
                if data.claims.is_empty() {
                    Some("no committed claim files were readable".to_string())
                } else if !claim_refs.is_empty() {
                    None
                } else {
                    Some("no committed claim references this certificate path".to_string())
                },
            ),
        ),
        (
            "claims",
            section(
                !claim_refs.is_empty() || !data.claims.is_empty(),
                claim_refs.len(),
                claim_refs,
                "research/assessments/claims/*.claim.json#required[].path",
                "established",
                None,
            ),
        ),
        (
            "evidence_bundles",
            unavailable_section(
                "research/evidence/*/MANIFEST.json",
                "established",
                "no evidence-bundle manifest references a native certificate path",
            ),
        ),
        (
            "construction_records",
            unavailable_section(
                "research/axis-a/construction-records",
                "established",
                "certificate file has no committed task id; construction records cannot be matched without inference",
            ),
        ),
        ("obstructions", obstructions.clone()),
    ]);
    let established = section(
        true,
        established_items.len(),
        established_items,
        "certificate bytes + refcheck::diagnose stage report + claims",
        "established",
        None,
    );
    let assumptions = unavailable_section(
        "research/assumptions.json",
        "established",
        "native certificate carries no assumption ledger; assumptions are explicit unknown for the certificate bytes",
    );
    impact_skeleton(
        artifact,
        established,
        predicted,
        dependents,
        section(
            true,
            invalid_items.len(),
            invalid_items,
            "certificate bytes + referencing claims",
            "established",
            None,
        ),
        obstructions,
        additional,
        reusable,
        section(
            true,
            recheck_items.len(),
            recheck_items,
            "certificate + referencing claims",
            "established",
            None,
        ),
        assumptions,
        Vec::new(),
    )
}

fn impact_claim(repo: &Path, artifact: ResolvedArtifact, data: &LedgerData) -> Json {
    let path = artifact.path.clone().unwrap_or_default();
    let display = artifact
        .display_path
        .clone()
        .unwrap_or_else(|| relative_display(repo, &path));
    let parsed = claim_mod::load_claim(&path);
    let raw = read_json_file(&path).map(|(_, value)| value);
    let mut established_items = Vec::new();
    let mut role_items = Vec::new();
    let mut reusable_items = Vec::new();
    let mut invalid_items = Vec::new();
    let mut recheck_items = Vec::new();
    let mut unavailable = Vec::new();
    match &parsed {
        Ok(claim) => {
            established_items.push(Json::object([
                ("kind", s("claim")),
                ("id", s(claim.id.as_str())),
                ("statement", s(claim.statement.as_str())),
                ("transition", s(claim.transition.as_str())),
                (
                    "chain",
                    Json::Arr(claim.chain.iter().cloned().map(Json::Str).collect()),
                ),
                ("target_kind", s(claim.target.kind.as_str())),
                ("target_name", s(claim.target.name.as_str())),
                ("target_task", s(claim.target.task.as_str())),
                ("source", s(display.as_str())),
                (
                    "sha256",
                    s(sha256::hex(&safe_read(&path).unwrap_or_default())),
                ),
                ("label", s("established")),
            ]));
            for role in &claim.required {
                let resolved = claim_mod::resolve_confined(repo, &role.path);
                let (exists, actual_sha) = match &resolved {
                    Ok(role_path) if !is_protected_path(&role_path.to_string_lossy()) => {
                        match safe_read(role_path) {
                            Ok(bytes) => (true, Some(sha256::hex(&bytes))),
                            Err(_) => (false, None),
                        }
                    }
                    _ => (false, None),
                };
                let digest_matches = actual_sha
                    .as_deref()
                    .is_some_and(|sha| sha.eq_ignore_ascii_case(&role.sha256));
                let item = Json::object([
                    ("role", s(role.role.as_str())),
                    ("kind", s(role.kind.as_str())),
                    ("path", s(role.path.as_str())),
                    ("expected_sha256", s(role.sha256.as_str())),
                    ("exists", Json::Bool(exists)),
                    ("actual_sha256", nullable_str(actual_sha.as_deref())),
                    ("digest_matches", Json::Bool(digest_matches)),
                    ("target", s(role.target.as_str())),
                    ("transition", s(role.transition.as_str())),
                    ("source", s(display.as_str())),
                    ("label", s("established")),
                ]);
                role_items.push(item.clone());
                established_items.push(Json::object([
                    ("kind", s("claim_required_role")),
                    ("record", item.clone()),
                    ("source", s(display.as_str())),
                    ("label", s("established")),
                ]));
                if exists && digest_matches {
                    reusable_items.push(Json::object([
                        ("kind", s("claim_role_evidence")),
                        ("role", s(role.role.as_str())),
                        ("path", s(role.path.as_str())),
                        ("sha256", s(role.sha256.as_str())),
                        ("digest_verified", Json::Bool(true)),
                        ("source", s(display.as_str())),
                        ("label", s("established")),
                        (
                            "condition",
                            s("reusable only while the role file digest matches the claim's recorded sha256"),
                        ),
                    ]));
                }
                invalid_items.push(Json::object([
                    ("kind", s("claim_role")),
                    ("role", s(role.role.as_str())),
                    ("path", s(role.path.as_str())),
                    ("expected_sha256", s(role.sha256.as_str())),
                    (
                        "reason",
                        s("changing the role file or its recorded digest invalidates this claim role until rechecked"),
                    ),
                    ("label", s("established")),
                ]));
                recheck_items.push(Json::object([
                    ("kind", s("claim_role")),
                    ("role", s(role.role.as_str())),
                    ("path", s(role.path.as_str())),
                    (
                        "reason",
                        if digest_matches {
                            s("role digest currently matches; recheck if the file or digest changes")
                        } else {
                            s("role file is missing or its digest does not match the claim record; recheck required now")
                        },
                    ),
                    ("label", s("established")),
                ]));
            }
            let target_task = claim.target.task.clone();
            let (_, tasks_section, _, _, _, obstructions_section) =
                build_task_dependents(data, &target_task);
            let construction = constructions_for_task(data, &target_task);
            let bundles = manifests_for_task(data, &target_task);
            let mut predicted_items = frontier_missing_capabilities_for_task(data, &target_task);
            if let Some(obligation) = frontier_obligation_for(&data.frontier, &target_task) {
                predicted_items.push(Json::object([
                    ("kind", s("frontier_obligation")),
                    ("task", s(target_task.as_str())),
                    (
                        "missing_capabilities",
                        obligation
                            .get("missing_capabilities")
                            .cloned()
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "refusal_overlay",
                        obligation
                            .get("refusal_overlay")
                            .cloned()
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "source",
                        s("research/axis-a/coverage-frontier.json#obligations[]"),
                    ),
                    ("label", s("predicted")),
                ]));
            }
            let predicted = if predicted_items.is_empty() {
                unavailable_section(
                    "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                    "predicted",
                    "no frontier/lattice capability record is available for the claim target task",
                )
            } else {
                section(
                    true,
                    predicted_items.len(),
                    predicted_items,
                    "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                    "predicted",
                    None,
                )
            };
            invalid_items.push(Json::object([
                ("kind", s("claim")),
                ("path", s(display.as_str())),
                (
                    "reason",
                    s("any change to the claim statement, target, transition, chain or role digests requires recheck"),
                ),
                ("label", s("established")),
            ]));
            recheck_items.push(Json::object([
                ("kind", s("claim")),
                ("path", s(display.as_str())),
                (
                    "reason",
                    s("run `tekmerion check <claim-path> --format json` to re-establish the claim assessment"),
                ),
                ("label", s("established")),
            ]));
            let additional = {
                let mut items = Vec::new();
                for gap in frontier_missing_capabilities_for_task(data, &target_task) {
                    let mut map = BTreeMap::new();
                    for key in ["capability", "task", "source", "label", "note"] {
                        if let Some(value) = gap.get(key) {
                            map.insert(key.to_string(), value.clone());
                        }
                    }
                    map.insert("kind".into(), s("capability_relationship_may_help"));
                    items.push(Json::Obj(map));
                }
                if items.is_empty() {
                    unavailable_section(
                        "research/axis-a/coverage-frontier.json",
                        "predicted",
                        "no additional capability relationship is recorded for the claim target task",
                    )
                } else {
                    section(
                        true,
                        items.len(),
                        items,
                        "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                        "predicted",
                        None,
                    )
                }
            };
            let recheck_section = section(
                true,
                recheck_items.len(),
                recheck_items.clone(),
                "claim roles + claim file",
                "established",
                None,
            );
            let invalid_section = section(
                true,
                invalid_items.len(),
                invalid_items.clone(),
                "claim + roles",
                "established",
                None,
            );
            let reusable_section = if reusable_items.is_empty() {
                unavailable_section(
                    display.as_str(),
                    "established",
                    "no claim role file passes its recorded digest check; nothing is marked reusable",
                )
            } else {
                section(
                    true,
                    reusable_items.len(),
                    reusable_items.clone(),
                    display.as_str(),
                    "established",
                    None,
                )
            };
            let assumptions = unavailable_section(
                "research/assumptions.json",
                "established",
                "tekmerion.claim/1 records required roles, transition and chain, not an explicit assumptions field; assumptions are explicit unknown",
            );
            let dependents = Json::object([
                (
                    "certificates",
                    unavailable_section(
                        "certificate files",
                        "established",
                        "claim roles reference receipts/evidence paths, not a native certificate-file binding",
                    ),
                ),
                ("tasks", tasks_section),
                (
                    "claims",
                    section(
                        true,
                        1,
                        vec![Json::object([
                            ("claim_id", s(claim.id.as_str())),
                            ("path", s(display.as_str())),
                            ("source", s(display.as_str())),
                            ("label", s("established")),
                        ])],
                        display.as_str(),
                        "established",
                        None,
                    ),
                ),
                (
                    "evidence_bundles",
                    section(
                        !bundles.is_empty() || !data.manifests.is_empty(),
                        bundles.len(),
                        bundles,
                        "research/evidence/*/MANIFEST.json#task",
                        "established",
                        None,
                    ),
                ),
                (
                    "construction_records",
                    section(
                        !construction.is_empty() || !data.constructions.is_empty(),
                        construction.len(),
                        construction,
                        "research/axis-a/construction-records/*.json#task",
                        "established",
                        None,
                    ),
                ),
                ("obstructions", obstructions_section),
            ]);
            let established = section(
                true,
                established_items.len(),
                established_items,
                "claim document + role files + committed ledgers",
                "established",
                None,
            );
            let mut note_unavailable = unavailable;
            note_unavailable.push(
                "claim schema has no explicit assumptions field; assumptions are explicit unknown"
                    .to_string(),
            );
            let _ = raw;
            return impact_skeleton(
                artifact,
                established,
                predicted,
                dependents,
                invalid_section,
                obstructions_section_for_impact(data, &target_task, &display),
                additional,
                reusable_section,
                recheck_section,
                assumptions,
                note_unavailable,
            );
        }
        Err(error) => {
            unavailable.push(format!("claim parse failed: {}", error.0));
        }
    }
    let _ = (
        repo,
        role_items,
        recheck_items,
        invalid_items,
        reusable_items,
    );
    impact_skeleton(
        artifact,
        unavailable_section(
            "claim document",
            "established",
            "claim document could not be parsed",
        ),
        unavailable_section(
            "claim document",
            "predicted",
            "claim document could not be parsed",
        ),
        Json::object([(
            "claims",
            unavailable_section(
                "claim document",
                "established",
                "claim document could not be parsed",
            ),
        )]),
        unavailable_section(
            "claim document",
            "established",
            "claim document could not be parsed",
        ),
        unavailable_section(
            "claim document",
            "established",
            "claim document could not be parsed",
        ),
        unavailable_section(
            "claim document",
            "predicted",
            "claim document could not be parsed",
        ),
        unavailable_section(
            "claim document",
            "established",
            "claim document could not be parsed",
        ),
        unavailable_section(
            "claim document",
            "established",
            "claim document could not be parsed",
        ),
        unavailable_section(
            "claim document",
            "established",
            "claim document could not be parsed",
        ),
        unavailable,
    )
}

fn impact_construction(repo: &Path, artifact: ResolvedArtifact, data: &LedgerData) -> Json {
    let path = artifact.path.clone().unwrap_or_default();
    let display = artifact
        .display_path
        .clone()
        .unwrap_or_else(|| relative_display(repo, &path));
    let (bytes, record) = match read_json_file(&path) {
        Some(value) => value,
        None => {
            return impact_skeleton(
                artifact,
                unavailable_section(
                    display.as_str(),
                    "established",
                    "construction record unreadable",
                ),
                unavailable_section(
                    display.as_str(),
                    "predicted",
                    "construction record unreadable",
                ),
                Json::object([(
                    "construction_records",
                    unavailable_section(
                        display.as_str(),
                        "established",
                        "construction record unreadable",
                    ),
                )]),
                unavailable_section(
                    display.as_str(),
                    "established",
                    "construction record unreadable",
                ),
                unavailable_section(
                    display.as_str(),
                    "established",
                    "construction record unreadable",
                ),
                unavailable_section(
                    display.as_str(),
                    "predicted",
                    "construction record unreadable",
                ),
                unavailable_section(
                    display.as_str(),
                    "established",
                    "construction record unreadable",
                ),
                unavailable_section(
                    display.as_str(),
                    "established",
                    "construction record unreadable",
                ),
                unavailable_section(
                    display.as_str(),
                    "established",
                    "construction record unreadable",
                ),
                vec!["construction record unreadable".to_string()],
            );
        }
    };
    let task = record
        .get("task")
        .and_then(Json::as_str)
        .unwrap_or("")
        .to_string();
    let established_items = vec![Json::object([
        ("kind", s("construction_record")),
        ("path", s(display.as_str())),
        ("bytes", n(bytes.len())),
        ("sha256", s(sha256::hex(&bytes))),
        ("task", s(task.as_str())),
        ("record", record.clone()),
        ("label", s("established")),
    ])];
    let (_, tasks_section, _, _, _, obstructions_section) = build_task_dependents(data, &task);
    let claim_items: Vec<Json> = data
        .claims
        .iter()
        .filter(|(_, _, claim)| {
            claim
                .get("target")
                .and_then(|t| t.get("task"))
                .and_then(Json::as_str)
                == Some(task.as_str())
                || claim_references_path(claim, &display).iter().any(|_| true)
        })
        .map(|(rel, _, claim)| {
            Json::object([
                (
                    "claim_id",
                    s(claim.get("id").and_then(Json::as_str).unwrap_or("")),
                ),
                ("path", s(rel.as_str())),
                (
                    "target_task",
                    s(claim
                        .get("target")
                        .and_then(|t| t.get("task"))
                        .and_then(Json::as_str)
                        .unwrap_or("")),
                ),
                ("label", s("established")),
            ])
        })
        .collect();
    let predicted_items = frontier_missing_capabilities_for_task(data, &task);
    let invalid_items = vec![Json::object([
        ("kind", s("construction_record")),
        ("path", s(display.as_str())),
        ("task", s(task.as_str())),
        ("reason", s("certificate/object/statement digests recorded here bind the construction; a change requires recheck")),
        ("label", s("established")),
    ])];
    let additional_items = {
        let mut items = Vec::new();
        for gap in frontier_missing_capabilities_for_task(data, &task) {
            items.push(Json::object([
                ("kind", s("capability_relationship_may_help")),
                ("capability", gap.get("capability").cloned().unwrap_or(Json::Null)),
                ("task", s(task.as_str())),
                ("source", gap.get("source").cloned().unwrap_or(Json::Null)),
                ("label", s("predicted")),
                ("note", s("declared capability relation may help but overlaps and does not guarantee closure")),
            ]));
        }
        items
    };
    let reusable = section(
        true,
        1,
        vec![Json::object([
            ("kind", s("construction_record")),
            ("path", s(display.as_str())),
            ("sha256", s(sha256::hex(&bytes))),
            ("label", s("established")),
            (
                "note",
                s("reusable while the construction record and bound digests are unchanged"),
            ),
        ])],
        display.as_str(),
        "established",
        None,
    );
    let recheck = section(
        true,
        1,
        vec![Json::object([
            ("kind", s("construction_record")),
            ("path", s(display.as_str())),
            ("reason", s("recheck derived claims/evidence if the construction record or bound digests change")),
            ("label", s("established")),
        ])],
        display.as_str(),
        "established",
        None,
    );
    let dependents = Json::object([
        (
            "certificates",
            unavailable_section(
                "certificate files",
                "established",
                "construction record records digests, not a native certificate path",
            ),
        ),
        ("tasks", tasks_section),
        (
            "claims",
            section(
                !claim_items.is_empty() || !data.claims.is_empty(),
                claim_items.len(),
                claim_items,
                "research/assessments/claims/*.claim.json#target.task",
                "established",
                None,
            ),
        ),
        (
            "evidence_bundles",
            section(
                !data.manifests.is_empty(),
                manifests_for_task(data, &task).len(),
                manifests_for_task(data, &task),
                "research/evidence/*/MANIFEST.json#task",
                "established",
                None,
            ),
        ),
        (
            "construction_records",
            section(
                true,
                1,
                vec![Json::object([
                    ("path", s(display.as_str())),
                    ("task", s(task.as_str())),
                    ("label", s("established")),
                ])],
                display.as_str(),
                "established",
                None,
            ),
        ),
        ("obstructions", obstructions_section.clone()),
    ]);
    impact_skeleton(
        artifact,
        section(
            true,
            established_items.len(),
            established_items,
            display.as_str(),
            "established",
            None,
        ),
        if predicted_items.is_empty() {
            unavailable_section(
                "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                "predicted",
                "no frontier/lattice capability record is recorded for this construction task",
            )
        } else {
            section(
                true,
                predicted_items.len(),
                predicted_items,
                "research/axis-a/coverage-frontier.json + coverage-lattice.csv",
                "predicted",
                None,
            )
        },
        dependents,
        section(true, invalid_items.len(), invalid_items, display.as_str(), "established", None),
        obstructions_section,
        if additional_items.is_empty() {
            unavailable_section(
                "research/axis-a/coverage-frontier.json",
                "predicted",
                "no additional capability relationship is recorded for this task",
            )
        } else {
            section(
                true,
                additional_items.len(),
                additional_items,
                "research/axis-a/coverage-frontier.json",
                "predicted",
                None,
            )
        },
        reusable,
        recheck,
        unavailable_section(
            "research/assumptions.json",
            "established",
            "construction records do not declare assumption dependencies; assumptions are explicit unknown",
        ),
        Vec::new(),
    )
}

fn impact_file(repo: &Path, artifact: ResolvedArtifact, data: &LedgerData) -> Json {
    let path = artifact.path.clone().unwrap_or_default();
    let display = artifact
        .display_path
        .clone()
        .unwrap_or_else(|| relative_display(repo, &path));
    let bytes = safe_read(&path).unwrap_or_default();
    let mut established_items = vec![Json::object([
        ("kind", s("file")),
        ("path", s(display.as_str())),
        ("bytes", n(bytes.len())),
        ("sha256", s(sha256::hex(&bytes))),
        ("label", s("established")),
    ])];
    let claim_refs = build_claim_reference_items(data, &display);
    for claim in &claim_refs {
        established_items.push(Json::object([
            ("kind", s("claim_reference")),
            ("record", claim.clone()),
            ("label", s("established")),
        ]));
    }
    let assumption_entries = if display == "research/assumptions.json" {
        read_assumptions(repo)
    } else {
        Vec::new()
    };
    if !assumption_entries.is_empty() {
        for entry in &assumption_entries {
            established_items.push(Json::object([
                ("kind", s("assumption_entry")),
                ("record", entry.clone()),
                ("source", s("research/assumptions.json")),
                ("label", s("established")),
            ]));
        }
    }
    let predicted = unavailable_section(
        "research/axis-a/coverage-frontier.json",
        "predicted",
        "generic file artifact has no committed task/capability mapping; predicted consequences are unknown rather than fabricated",
    );
    let invalid_items = {
        let mut items = vec![Json::object([
            ("kind", s("file")),
            ("path", s(display.as_str())),
            ("sha256", s(sha256::hex(&bytes))),
            (
                "reason",
                s("any byte change alters the recorded digest; consumers must recheck"),
            ),
            ("label", s("established")),
        ])];
        for claim in &claim_refs {
            let mut item = BTreeMap::new();
            item.insert("kind".into(), s("claim_role_dependency"));
            for key in ["claim_id", "claim_path", "role", "path", "sha256"] {
                if let Some(value) = claim.get(key) {
                    item.insert(key.to_string(), value.clone());
                }
            }
            item.insert("reason".into(), s("claim role binds this file path/digest; a change invalidates the claim until rechecked"));
            item.insert("label".into(), s("established"));
            items.push(Json::Obj(item));
        }
        items
    };
    let dependents = Json::object([
        (
            "certificates",
            unavailable_section(
                "certificate files",
                "established",
                "no committed certificate-file dependency is recorded",
            ),
        ),
        (
            "tasks",
            unavailable_section(
                "research/axis-a/coverage.csv",
                "established",
                "generic file has no committed task association",
            ),
        ),
        (
            "claims",
            section(
                !claim_refs.is_empty() || !data.claims.is_empty(),
                claim_refs.len(),
                claim_refs.clone(),
                "research/assessments/claims/*.claim.json#required[].path",
                "established",
                None,
            ),
        ),
        (
            "evidence_bundles",
            unavailable_section(
                "research/evidence",
                "established",
                "no manifest member entry references this file path",
            ),
        ),
        (
            "construction_records",
            unavailable_section(
                "research/axis-a/construction-records",
                "established",
                "no committed construction record references this file path",
            ),
        ),
        (
            "obstructions",
            unavailable_section(
                "research/failures",
                "established",
                "no committed obstruction record is associated with a generic file",
            ),
        ),
    ]);
    let recheck_items = {
        let mut items = vec![Json::object([
            ("kind", s("file")),
            ("path", s(display.as_str())),
            ("reason", s("run an appropriate `tekmerion check` or claim assessment if this input changes")),
            ("label", s("established")),
        ])];
        for claim in &claim_refs {
            items.push(Json::object([
                ("kind", s("claim")),
                (
                    "claim_id",
                    claim.get("claim_id").cloned().unwrap_or(Json::Null),
                ),
                (
                    "path",
                    claim.get("claim_path").cloned().unwrap_or(Json::Null),
                ),
                (
                    "reason",
                    s("claim role depends on this input; recheck the claim if the file changes"),
                ),
                ("label", s("established")),
            ]));
        }
        items
    };
    let reusable = section(
        true,
        1,
        vec![Json::object([
            ("kind", s("file")),
            ("path", s(display.as_str())),
            ("sha256", s(sha256::hex(&bytes))),
            ("label", s("established")),
            ("note", s("reusable while the file sha256 matches")),
        ])],
        display.as_str(),
        "established",
        None,
    );
    let assumptions = if display == "research/assumptions.json" {
        section(
            true,
            assumption_entries.len(),
            assumption_entries
                .iter()
                .map(|entry| {
                    Json::object([
                        ("id", entry.get("id").cloned().unwrap_or(Json::Null)),
                        ("class", entry.get("class").cloned().unwrap_or(Json::Null)),
                        (
                            "meaning",
                            entry.get("meaning").cloned().unwrap_or(Json::Null),
                        ),
                        ("source", s("research/assumptions.json")),
                        ("label", s("established")),
                    ])
                })
                .collect(),
            "research/assumptions.json",
            "established",
            None,
        )
    } else {
        unavailable_section(
            "research/assumptions.json",
            "established",
            "file is not the committed assumption ledger; assumptions are explicit unknown",
        )
    };
    impact_skeleton(
        artifact,
        section(
            true,
            established_items.len(),
            established_items,
            display.as_str(),
            "established",
            None,
        ),
        predicted,
        dependents,
        section(
            true,
            invalid_items.len(),
            invalid_items,
            display.as_str(),
            "established",
            None,
        ),
        unavailable_section(
            "research/failures",
            "established",
            "no committed obstruction record is associated with this file",
        ),
        unavailable_section(
            "research/axis-a/coverage-frontier.json",
            "predicted",
            "generic file has no committed capability mapping",
        ),
        reusable,
        section(
            true,
            recheck_items.len(),
            recheck_items,
            display.as_str(),
            "established",
            None,
        ),
        assumptions,
        Vec::new(),
    )
}

pub fn impact_command(
    repo: &Path,
    _state_dir: &Path,
    artifact: &str,
) -> Result<Json, StructuredError> {
    let resolved = resolve_impact_artifact(repo, artifact)?;
    let data = load_ledger_data(repo);
    let doc = match resolved.kind {
        ArtifactKind::Capability => impact_capability(repo, resolved, &data),
        ArtifactKind::Lemma => impact_lemma_like(repo, resolved, &data, true),
        ArtifactKind::Assumption => impact_lemma_like(repo, resolved, &data, false),
        ArtifactKind::AssumptionLedger => impact_file(repo, resolved, &data),
        ArtifactKind::EvidenceBundle | ArtifactKind::EvidenceMember => {
            impact_evidence_bundle(repo, resolved, &data)
        }
        ArtifactKind::Certificate => impact_certificate(repo, resolved, &data),
        ArtifactKind::Claim => impact_claim(repo, resolved, &data),
        ArtifactKind::ConstructionRecord => impact_construction(repo, resolved, &data),
        ArtifactKind::File => impact_file(repo, resolved, &data),
    };
    Ok(doc)
}

pub fn render_impact_human(doc: &Json) -> String {
    let mut out = String::new();
    let artifact = doc.get("artifact").cloned().unwrap_or(Json::Null);
    out.push_str(&format!(
        "impact {}: {} {}\n",
        artifact.get("kind").and_then(Json::as_str).unwrap_or("?"),
        artifact.get("id").and_then(Json::as_str).unwrap_or("?"),
        artifact
            .get("path")
            .and_then(Json::as_str)
            .map(|p| format!("({p})"))
            .unwrap_or_default()
    ));
    for (key, label) in [
        ("established_dependencies", "established dependencies"),
        ("predicted_consequences", "predicted consequences"),
        ("invalid_if_changed", "invalid if changed"),
        ("obstructions", "obstructions"),
        (
            "additional_relationships",
            "additional relationships may help",
        ),
        ("reusable_evidence", "reusable evidence"),
        ("recheck_required", "recheck required"),
        ("assumptions", "assumptions"),
    ] {
        if let Some(section) = doc.get(key) {
            let available = section
                .get("available")
                .and_then(Json::as_bool)
                .unwrap_or(false);
            out.push_str(&format!(
                "  {label}: available={} count={} label={}\n",
                available,
                section
                    .get("count")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                section.get("label").and_then(Json::as_str).unwrap_or("?")
            ));
            if !available {
                if let Some(reason) = section.get("reason").and_then(Json::as_str) {
                    out.push_str(&format!("    reason: {reason}\n"));
                }
            } else if let Some(Json::Arr(items)) = section.get("items") {
                for item in items.iter().take(5) {
                    out.push_str(&format!(
                        "    - {}\n",
                        json::encode(item).chars().take(200).collect::<String>()
                    ));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Portable evidence inspect / export
// ---------------------------------------------------------------------------

fn resolve_evidence_target(
    repo: &Path,
    input: &str,
) -> Result<(ResolvedArtifact, Option<PathBuf>), StructuredError> {
    if let Ok(resolved) = resolve_impact_artifact(repo, input) {
        match resolved.kind {
            ArtifactKind::Certificate
            | ArtifactKind::Claim
            | ArtifactKind::EvidenceBundle
            | ArtifactKind::EvidenceMember => return Ok((resolved, None)),
            _ => {}
        }
    }
    // `resolve_impact_artifact` returns UnknownOperation for task ids; evidence
    // resolution handles task ids by looking up evidence bundles first.
    if let Some(resolved) = resolve_repo_path(repo, input) {
        if is_protected_path(&resolved.to_string_lossy()) {
            return Err(StructuredError::new(
                ErrorClass::Refused,
                format!("protected path refused: {}", resolved.display()),
            )
            .with_recovery("pass a public committed evidence/certificate/claim artifact"));
        }
        let display = relative_display(repo, &resolved);
        if resolved.is_file() {
            let bytes = safe_read(&resolved).unwrap_or_default();
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
            if resolved
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e == "cert")
                || head.starts_with("tekmerion-native-cert v1")
                || head.trim_start().starts_with("tekmerion-native-cert v1")
            {
                let stem = resolved
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| display.clone());
                return Ok((
                    ResolvedArtifact {
                        kind: ArtifactKind::Certificate,
                        id: stem,
                        path: Some(resolved),
                        display_path: Some(display),
                        note: None,
                    },
                    None,
                ));
            }
            if let Ok(value) = json::parse(&bytes) {
                match value.get("schema").and_then(Json::as_str) {
                    Some(claim_mod::CLAIM_SCHEMA) => {
                        let id = value
                            .get("id")
                            .and_then(Json::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| display.clone());
                        return Ok((
                            ResolvedArtifact {
                                kind: ArtifactKind::Claim,
                                id,
                                path: Some(resolved),
                                display_path: Some(display),
                                note: None,
                            },
                            None,
                        ));
                    }
                    Some(evidence_bundle::EVIDENCE_BUNDLE_SCHEMA) => {
                        let id = value
                            .get("task")
                            .and_then(Json::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| display.clone());
                        return Ok((
                            ResolvedArtifact {
                                kind: ArtifactKind::EvidenceBundle,
                                id,
                                path: Some(resolved),
                                display_path: Some(display),
                                note: None,
                            },
                            None,
                        ));
                    }
                    _ => {}
                }
            }
            // Evidence bundle member?
            if let Some(root) = find_bundle_root_for(&resolved) {
                let manifest_path = root.join("MANIFEST.json");
                if let Some((_, manifest)) = read_json_file(&manifest_path) {
                    if manifest.get("schema").and_then(Json::as_str)
                        == Some(evidence_bundle::EVIDENCE_BUNDLE_SCHEMA)
                    {
                        let task = manifest.get("task").and_then(Json::as_str).unwrap_or("");
                        let member = resolved
                            .strip_prefix(&root)
                            .map(|p| p.to_string_lossy().replace('\\', "/"))
                            .unwrap_or_default();
                        return Ok((
                            ResolvedArtifact {
                                kind: ArtifactKind::EvidenceBundle,
                                id: if task.is_empty() {
                                    display.clone()
                                } else {
                                    task.to_string()
                                },
                                path: Some(manifest_path.clone()),
                                display_path: Some(relative_display(repo, &manifest_path)),
                                note: Some(format!("member={member}")),
                            },
                            Some(resolved),
                        ));
                    }
                }
            }
            return Err(StructuredError::new(
                ErrorClass::Unsupported,
                format!(
                    "evidence inspect/export supports certificates, claims and evidence bundles; {display:?} is not a supported evidence kind"
                ),
            )
            .with_recovery("pass a .cert path/stem, .claim.json/claim id, or evidence-bundle manifest/directory/task id"));
        }
    }
    // Resolve by evidence bundle task id or directory name, claim id, cert stem.
    let needle = input.trim();
    let mut matches: Vec<ResolvedArtifact> = Vec::new();
    for (manifest_rel, manifest_path, _bytes, manifest) in evidence_manifests(repo) {
        let task = manifest.get("task").and_then(Json::as_str).unwrap_or("");
        let dir_name = manifest_path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if (!task.is_empty() && task.eq_ignore_ascii_case(needle))
            || (!dir_name.is_empty() && dir_name.eq_ignore_ascii_case(needle))
        {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::EvidenceBundle,
                id: if task.is_empty() {
                    dir_name
                } else {
                    task.to_string()
                },
                path: Some(manifest_path.clone()),
                display_path: Some(manifest_rel.clone()),
                note: None,
            });
        }
    }
    for path in certificate_candidates(repo) {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem.eq_ignore_ascii_case(needle) || name.eq_ignore_ascii_case(needle) {
            matches.push(ResolvedArtifact {
                kind: ArtifactKind::Certificate,
                id: stem,
                path: Some(path.clone()),
                display_path: Some(relative_display(repo, &path)),
                note: None,
            });
        }
    }
    if let Ok(entries) = fs::read_dir(repo.join("research/assessments/claims")) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        for path in files {
            if let Some((_, value)) = read_json_file(&path) {
                if value.get("schema").and_then(Json::as_str) == Some(claim_mod::CLAIM_SCHEMA) {
                    if let Some(id) = value.get("id").and_then(Json::as_str) {
                        if id.eq_ignore_ascii_case(needle)
                            || path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| n.eq_ignore_ascii_case(needle))
                        {
                            matches.push(ResolvedArtifact {
                                kind: ArtifactKind::Claim,
                                id: id.to_string(),
                                path: Some(path.clone()),
                                display_path: Some(relative_display(repo, &path)),
                                note: None,
                            });
                        }
                    }
                }
            }
        }
    }
    let mut distinct = Vec::new();
    for candidate in matches {
        if !distinct.iter().any(|existing: &ResolvedArtifact| {
            existing.kind == candidate.kind && existing.id.eq_ignore_ascii_case(&candidate.id)
        }) {
            distinct.push(candidate);
        }
    }
    match distinct.len() {
        0 => Err(StructuredError::new(
            ErrorClass::NotFound,
            format!("unknown evidence target {needle:?}"),
        )
        .with_recovery("pass a certificate path, evidence-bundle manifest/directory, task id, claim id or existing path")
        .with_detail(Json::object([
            ("reason_code", s("unknown-evidence-target")),
            ("target", s(needle)),
        ]))),
        1 => Ok((distinct.pop().expect("length checked"), None)),
        _ => {
            let mut candidates: Vec<String> = distinct
                .iter()
                .map(|item| format!("{}:{}", item.kind.name(), item.id))
                .collect();
            candidates.sort();
            Err(StructuredError::new(
                ErrorClass::InvalidInput,
                format!("evidence target {needle:?} is ambiguous: {}", candidates.join(", ")),
            )
            .with_recovery("pass an exact path or id")
            .with_detail(Json::object([
                ("reason_code", s("ambiguous-evidence-target")),
                ("candidates", Json::Arr(candidates.into_iter().map(Json::Str).collect())),
            ])))
        }
    }
}

fn payload_block(path: &Path, bytes: &[u8], include: bool, cap: usize, encoding: &str) -> Json {
    let digest = sha256::hex(bytes);
    let included = include && bytes.len() <= cap;
    let data = if included {
        if encoding == "json" {
            String::from_utf8(bytes.to_vec()).ok().map(Json::Str)
        } else {
            String::from_utf8(bytes.to_vec()).ok().map(Json::Str)
        }
    } else {
        None
    };
    let note = if !include {
        "payload omitted (--summary or --artifact-ref); stable content-addressed reference retained"
            .to_string()
    } else if bytes.len() > cap {
        format!(
            "payload is {} bytes, above the {} byte inline cap; stable reference retained (use --output for the document or inspect the referenced file directly)",
            bytes.len(),
            cap
        )
    } else if data.is_none() {
        "payload is not valid UTF-8; inline text omitted and stable reference retained".to_string()
    } else {
        "self-contained payload included; no session, journal or conversation state is required"
            .to_string()
    };
    Json::object([
        ("included", Json::Bool(included && data.is_some())),
        (
            "encoding",
            if data.is_some() {
                s(encoding)
            } else {
                Json::Null
            },
        ),
        ("data", data.unwrap_or(Json::Null)),
        ("sha256", s(digest.clone())),
        ("bytes", n(bytes.len())),
        (
            "stable_reference",
            s(format!("{}#sha256={}", path.display(), digest)),
        ),
        ("note", s(note)),
    ])
}

fn base_evidence_doc(
    repo: &Path,
    target: &str,
    artifact: ResolvedArtifact,
    path: &Path,
    bytes: &[u8],
    kind_name: &str,
    schema_version: &str,
    integrity: Json,
    requirements: Vec<Json>,
    assumptions: Json,
    provenance: Json,
    dependencies: Vec<Json>,
    dep_source: &str,
    recheck: Json,
    include_payload: bool,
    extra: Vec<(&str, Json)>,
) -> Json {
    let display = relative_display(repo, path);
    let digest = sha256::hex(bytes);
    let mut map = BTreeMap::new();
    map.insert("schema".into(), s(PORTABLE_SCHEMA));
    map.insert("kind".into(), s(kind_name));
    map.insert("target".into(), s(target));
    map.insert("path".into(), s(display.clone()));
    map.insert("bytes".into(), n(bytes.len()));
    map.insert("sha256".into(), s(digest.clone()));
    map.insert("schema_version".into(), s(schema_version));
    map.insert("integrity".into(), integrity);
    map.insert(
        "requirements".into(),
        section(
            true,
            requirements.len(),
            requirements,
            "derived from the artifact kind and the native checker entry point",
            "established",
            None,
        ),
    );
    map.insert("assumptions".into(), assumptions);
    map.insert("provenance".into(), provenance);
    map.insert(
        "dependencies".into(),
        section(
            true,
            dependencies.len(),
            dependencies,
            dep_source,
            "established",
            None,
        ),
    );
    map.insert("recheck".into(), recheck);
    map.insert(
        "payload".into(),
        payload_block(
            &repo.join(&display),
            bytes,
            include_payload,
            DEFAULT_PAYLOAD_CAP,
            if display.ends_with(".cert") {
                "utf-8"
            } else {
                "utf-8"
            },
        ),
    );
    map.insert("verdict_issued".into(), Json::Bool(false));
    map.insert("optimality_claimed".into(), Json::Bool(false));
    map.insert(
        "authority".into(),
        Json::object([
            ("python_invoked", Json::Bool(false)),
            ("network", Json::Bool(false)),
            ("session_state_required", Json::Bool(false)),
            ("journal_required", Json::Bool(false)),
            (
                "recheck_entry_point",
                s("tekmerion check <path> --offline --format json"),
            ),
        ]),
    );
    for (key, value) in extra {
        map.insert(key.to_string(), value);
    }
    Json::Obj(map)
}

fn evidence_inspect_doc(
    repo: &Path,
    target: &str,
    include_payload: bool,
) -> Result<Json, StructuredError> {
    let (mut artifact, mut member_override) = resolve_evidence_target(repo, target)?;
    if artifact.kind == ArtifactKind::EvidenceMember {
        if let Some(member_path) = artifact.path.clone() {
            if let Some(root) = find_bundle_root_for(&member_path) {
                let manifest_path = root.join("MANIFEST.json");
                member_override = Some(member_path);
                artifact.kind = ArtifactKind::EvidenceBundle;
                artifact.path = Some(manifest_path.clone());
                artifact.display_path = Some(relative_display(repo, &manifest_path));
            }
        }
    }
    match artifact.kind {
        ArtifactKind::Certificate => {
            let path = artifact.path.clone().unwrap_or_default();
            if is_protected_path(&path.to_string_lossy()) {
                return Err(StructuredError::new(
                    ErrorClass::Refused,
                    "protected path refused",
                ));
            }
            let bytes = safe_read(&path).map_err(|error| {
                StructuredError::new(ErrorClass::Refused, error)
                    .with_recovery("check file permissions and the path")
            })?;
            let digest = sha256::hex(&bytes);
            let report = refcheck::diagnose(&path);
            let blobs: Vec<Json> = report
                .blobs
                .iter()
                .map(|blob| {
                    Json::object([
                        ("kind", s(blob.kind.as_str())),
                        ("declared_digest", s(blob.declared_digest.as_str())),
                        ("computed_digest", s(blob.computed_digest.as_str())),
                        ("declared_len", n(blob.declared_len)),
                        ("actual_len", n(blob.actual_len)),
                        ("digest_ok", Json::Bool(blob.digest_ok)),
                        ("length_ok", Json::Bool(blob.length_ok)),
                        ("ok", Json::Bool(blob.ok())),
                        (
                            "decode_error",
                            blob.decode_error.clone().map(Json::Str).unwrap_or(Json::Null),
                        ),
                    ])
                })
                .collect();
            let parse_ok = report.stage(refcheck::Stage::Parse).outcome.is_ok();
            let blobs_ok = report.blobs.iter().all(|blob| blob.ok());
            let integrity_ok = parse_ok && blobs_ok && report.file_digest.as_deref() == Some(digest.as_str());
            let stages_accepted = report.stages.iter().filter(|stage| stage.outcome.is_ok()).count();
            let stages_refused = report
                .stages
                .iter()
                .filter(|stage| matches!(stage.outcome, refcheck::Outcome::Refused(_)))
                .count();
            let first_refusal = report.stages.iter().find_map(|stage| {
                stage.outcome.reason().map(|reason| {
                    format!("{}: {reason}", stage.stage.name())
                })
            });
            let integrity = Json::object([
                ("ok", Json::Bool(integrity_ok)),
                ("file_digest_verified", Json::Bool(report.file_digest.as_deref() == Some(digest.as_str()))),
                ("parse_ok", Json::Bool(parse_ok)),
                ("blobs_ok", Json::Bool(blobs_ok)),
                ("blob_count", n(report.blobs.len())),
                ("blobs", Json::Arr(blobs)),
                (
                    "first_refusal",
                    first_refusal.clone().map(Json::Str).unwrap_or(Json::Null),
                ),
                (
                    "reason",
                    if integrity_ok {
                        Json::Null
                    } else {
                        s(first_refusal.unwrap_or_else(|| "certificate integrity checks failed".to_string()))
                    },
                ),
                (
                    "note",
                    s("integrity is computed from recomputed digests and the native parser/stage diagnostic; it is not a proof verdict"),
                ),
            ]);
            let requirements = vec![
                Json::object([
                    ("kind", s("file_integrity")),
                    ("requirement", s("certificate bytes match the recorded sha256 and all embedded blob digests/lengths")),
                    ("satisfied", Json::Bool(integrity_ok)),
                    ("source", s("refcheck::diagnose blob identity checks")),
                ]),
                Json::object([
                    ("kind", s("native_checker")),
                    ("requirement", s("`tekmerion check <path> --offline --format json` (native checker; no network, no journal dependency)")),
                    ("satisfied", Json::Bool(true)),
                    ("source", s("src/tools/verify.rs / refcheck")),
                ]),
                Json::object([
                    ("kind", s("self_contained")),
                    ("requirement", s("all CNF/LRAT blobs are embedded in the certificate text; no external dependency files are required")),
                    ("satisfied", Json::Bool(true)),
                    ("source", s("tekmerion-native-cert v1 container")),
                ]),
            ];
            let assumptions = unavailable_section(
                "certificate bytes",
                "established",
                "native certificate carries no assumption ledger; assumptions are explicit unknown for the certificate bytes",
            );
            let provenance = Json::object([
                ("available", Json::Bool(true)),
                ("path", s(relative_display(repo, &path))),
                ("sha256", s(digest.as_str())),
                ("bytes", n(bytes.len())),
                ("schema_version", s("tekmerion-native-cert v1")),
                (
                    "proposition",
                    nullable_str(report.proposition.as_deref()),
                ),
                (
                    "proposition_digest",
                    nullable_str(report.proposition_digest.as_deref()),
                ),
                (
                    "source",
                    s("embedded certificate header; no external provenance record is embedded"),
                ),
                ("label", s("established")),
            ]);
            let recheck = Json::object([
                ("offline_available", Json::Bool(true)),
                (
                    "offline_command",
                    s(format!(
                        "tekmerion check {} --offline --format json",
                        shell_display(&relative_display(repo, &path))
                    )),
                ),
                ("self_contained", Json::Bool(true)),
                ("requires_repo_state", Json::Bool(false)),
                ("requires_network", Json::Bool(false)),
                ("requires_journal", Json::Bool(false)),
                (
                    "reason",
                    s("the certificate embeds its CNF/LRAT blobs and the native checker is local; run check --offline on a copy or from any working directory"),
                ),
            ]);
            let display = relative_display(repo, &path);
            let _ = target;
            Ok(base_evidence_doc(
                repo,
                target,
                artifact,
                &path,
                &bytes,
                "certificate",
                "tekmerion-native-cert v1",
                integrity,
                requirements,
                assumptions,
                provenance,
                Vec::new(),
                "embedded certificate blobs (no external dependencies)",
                recheck,
                include_payload,
                vec![
                    ("inspection", Json::object([
                        ("stages_recorded", n(report.stages.len())),
                        ("stages_accepted", n(stages_accepted)),
                        ("stages_refused", n(stages_refused)),
                        ("annotated_deletions", report.annotated_deletions.map(n).unwrap_or(Json::Null)),
                        (
                            "note",
                            s("refcheck::diagnose stage counts; not a verification verdict"),
                        ),
                    ])),
                    ("path_display", s(display)),
                ],
            ))
        }
        ArtifactKind::Claim => {
            let path = artifact.path.clone().unwrap_or_default();
            let bytes = safe_read(&path).map_err(|error| {
                StructuredError::new(ErrorClass::Refused, error)
            })?;
            let digest = sha256::hex(&bytes);
            let value = json::parse(&bytes).map_err(|error| {
                StructuredError::new(
                    ErrorClass::InvalidInput,
                    format!("claim is not valid JSON: {error}"),
                )
            })?;
            let claim = claim_mod::load_claim(&path).map_err(|error| {
                StructuredError::new(
                    ErrorClass::InvalidInput,
                    format!("invalid claim: {}", error.0),
                )
            })?;
            let mut deps = Vec::new();
            for role in &claim.required {
                let resolved = claim_mod::resolve_confined(repo, &role.path);
                let (exists, actual_sha) = match &resolved {
                    Ok(role_path) if !is_protected_path(&role_path.to_string_lossy()) => {
                        match safe_read(role_path) {
                            Ok(data) => (true, Some(sha256::hex(&data))),
                            Err(_) => (false, None),
                        }
                    }
                    _ => (false, None),
                };
                let digest_matches = actual_sha
                    .as_deref()
                    .is_some_and(|sha| sha.eq_ignore_ascii_case(&role.sha256));
                deps.push(Json::object([
                    ("role", s(role.role.as_str())),
                    ("kind", s(role.kind.as_str())),
                    ("path", s(role.path.as_str())),
                    ("sha256", s(role.sha256.as_str())),
                    ("exists", Json::Bool(exists)),
                    ("actual_sha256", nullable_str(actual_sha.as_deref())),
                    ("digest_matches", Json::Bool(digest_matches)),
                    ("label", s("established")),
                ]));
            }
            let deps_ok = deps.iter().all(|item| {
                json_bool(item, "digest_matches").unwrap_or(false)
                    && json_bool(item, "exists").unwrap_or(false)
            });
            let integrity = Json::object([
                ("ok", Json::Bool(deps_ok && target_schema_ok(&value, claim_mod::CLAIM_SCHEMA))),
                ("file_digest_verified", Json::Bool(true)),
                ("parse_ok", Json::Bool(true)),
                ("dependencies_ok", Json::Bool(deps_ok)),
                ("sha256", s(digest.as_str())),
                (
                    "reason",
                    if deps_ok {
                        Json::Null
                    } else {
                        s("one or more required role files are missing or their digest does not match the claim record")
                    },
                ),
                ("note", s("integrity reports file/role digest and schema checks; claim assessment is performed by `verify`/`check`, not here")),
            ]);
            let requirements = vec![
                Json::object([
                    ("kind", s("claim_schema")),
                    ("requirement", s("schema must be tekmerion.claim/1 with valid target, transition, chain and required roles")),
                    ("satisfied", Json::Bool(target_schema_ok(&value, claim_mod::CLAIM_SCHEMA))),
                    ("source", s("src/tools/claim.rs")),
                ]),
                Json::object([
                    ("kind", s("role_digests")),
                    ("requirement", s("every required role file exists and matches its recorded sha256")),
                    ("satisfied", Json::Bool(deps_ok)),
                    ("source", s("claim required[] entries")),
                ]),
                Json::object([
                    ("kind", s("native_checker")),
                    ("requirement", s("`tekmerion check <claim-path> --offline --format json`")),
                    ("satisfied", Json::Bool(true)),
                    ("source", s("src/tools/verify.rs / claim assessment")),
                ]),
            ];
            let assumptions = unavailable_section(
                "claim schema",
                "established",
                "tekmerion.claim/1 records required roles and transition, not an explicit assumptions field; assumptions are explicit unknown",
            );
            let provenance = Json::object([
                ("available", Json::Bool(true)),
                ("path", s(relative_display(repo, &path))),
                ("sha256", s(digest.as_str())),
                ("bytes", n(bytes.len())),
                ("claim_id", s(claim.id.as_str())),
                ("statement", s(claim.statement.as_str())),
                ("transition", s(claim.transition.as_str())),
                ("chain", Json::Arr(claim.chain.iter().cloned().map(Json::Str).collect())),
                ("label", s("established")),
            ]);
            let recheck = Json::object([
                ("offline_available", Json::Bool(true)),
                (
                    "offline_command",
                    s(format!(
                        "tekmerion check {} --offline --format json",
                        shell_display(&relative_display(repo, &path))
                    )),
                ),
                ("self_contained", Json::Bool(deps_ok)),
                ("requires_repo_state", Json::Bool(!deps_ok)),
                ("requires_network", Json::Bool(false)),
                ("requires_journal", Json::Bool(false)),
                (
                    "reason",
                    s(if deps_ok {
                        "claim role files are present and digest-matched; the native claim assessment can run offline from this repository state"
                    } else {
                        "one or more claim role files are missing or digest-mismatched; the claim is not self-contained until they are restored"
                    }),
                ),
            ]);
            Ok(base_evidence_doc(
                repo,
                target,
                artifact,
                &path,
                &bytes,
                "claim",
                claim_mod::CLAIM_SCHEMA,
                integrity,
                requirements,
                assumptions,
                provenance,
                deps,
                "claim required[] role files",
                recheck,
                include_payload,
                vec![(
                    "claim",
                    Json::object([
                        ("id", s(claim.id.as_str())),
                        ("statement", s(claim.statement.as_str())),
                        (
                            "target",
                            Json::object([
                                ("kind", s(claim.target.kind.as_str())),
                                ("name", s(claim.target.name.as_str())),
                                ("task", s(claim.target.task.as_str())),
                            ]),
                        ),
                        ("transition", s(claim.transition.as_str())),
                        (
                            "chain",
                            Json::Arr(claim.chain.iter().cloned().map(Json::Str).collect()),
                        ),
                    ]),
                )],
            ))
        }
        ArtifactKind::EvidenceBundle | ArtifactKind::EvidenceMember => {
            let manifest_path = artifact.path.clone().unwrap_or_default();
            let bytes = safe_read(&manifest_path).map_err(|error| {
                StructuredError::new(ErrorClass::Refused, error)
            })?;
            let digest = sha256::hex(&bytes);
            let (_, parsed_digest, manifest) =
                evidence_bundle::read_evidence_manifest(&manifest_path).map_err(|error| {
                    StructuredError::new(
                        ErrorClass::InvalidInput,
                        format!("invalid evidence-bundle manifest: {error}"),
                    )
                })?;
            let bundle_root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
            let mut member_deps = Vec::new();
            let mut files_ok = true;
            if let Some(files) = manifest.get("files").and_then(Json::as_array) {
                for item in files {
                    let name = item.get("name").and_then(Json::as_str).unwrap_or("");
                    let expected_sha = item.get("sha256").and_then(Json::as_str).unwrap_or("");
                    let expected_bytes = value_as_u64(item.get("bytes"));
                    let path_problem = evidence_bundle::bundle_path_problem(name);
                    let candidate = bundle_root.join(name);
                    let actual = if path_problem.is_none() && candidate.is_file() {
                        safe_read(&candidate).ok()
                    } else {
                        None
                    };
                    let actual_sha = actual.as_ref().map(|b| sha256::hex(b));
                    let actual_bytes = actual.as_ref().map(|b| b.len() as u64);
                    let digest_ok = actual_sha
                        .as_deref()
                        .is_some_and(|sha| sha.eq_ignore_ascii_case(expected_sha));
                    let bytes_ok = match (actual_bytes, expected_bytes) {
                        (Some(a), Some(e)) => a == e,
                        _ => false,
                    };
                    let ok = path_problem.is_none() && actual.is_some() && digest_ok && bytes_ok;
                    files_ok &= ok;
                    member_deps.push(Json::object([
                        ("name", s(name)),
                        ("path", s(relative_display(repo, &candidate))),
                        ("sha256", s(expected_sha)),
                        ("expected_bytes", expected_bytes.map(n64).unwrap_or(Json::Null)),
                        ("actual_sha256", nullable_str(actual_sha.as_deref())),
                        ("actual_bytes", actual_bytes.map(n64).unwrap_or(Json::Null)),
                        ("exists", Json::Bool(actual.is_some())),
                        ("digest_ok", Json::Bool(digest_ok)),
                        ("bytes_ok", Json::Bool(bytes_ok)),
                        ("ok", Json::Bool(ok)),
                        (
                            "path_problem",
                            path_problem.clone().map(Json::Str).unwrap_or(Json::Null),
                        ),
                        ("label", s("established")),
                    ]));
                }
            }
            let member_value = member_override.as_ref().and_then(|member| {
                let rel = member
                    .strip_prefix(bundle_root)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))?;
                member_deps
                    .iter()
                    .find(|entry| json_string(entry, "name").as_deref() == Some(rel.as_str()))
                    .cloned()
            });
            let task = manifest
                .get("task")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let integrity = Json::object([
                ("ok", Json::Bool(files_ok)),
                ("manifest_sha256", s(parsed_digest.as_str())),
                ("file_digest_verified", Json::Bool(parsed_digest == digest)),
                ("members_ok", Json::Bool(files_ok)),
                ("member_count", n(member_deps.len())),
                (
                    "reason",
                    if files_ok {
                        Json::Null
                    } else {
                        s("one or more bundle members are missing or their digest/size check failed")
                    },
                ),
                ("note", s("member presence, size and sha256 are recomputed from committed files; full bundle semantic validation is performed by `verify`/`check`")),
            ]);
            let requirements = vec![
                Json::object([
                    ("kind", s("manifest_schema")),
                    ("requirement", s("MANIFEST.json must be tekmerion.evidence-bundle/1 with files[], digests and task")),
                    ("satisfied", Json::Bool(
                        manifest.get("schema").and_then(Json::as_str)
                            == Some(evidence_bundle::EVIDENCE_BUNDLE_SCHEMA),
                    )),
                    ("source", s("src/tools/evidence_bundle.rs")),
                ]),
                Json::object([
                    ("kind", s("member_integrity")),
                    ("requirement", s("every files[] member exists with the recorded sha256 and byte count")),
                    ("satisfied", Json::Bool(files_ok)),
                    ("source", s("manifest files[] entries recomputed")),
                ]),
                Json::object([
                    ("kind", s("role_anchors")),
                    ("requirement", s("evidence bundle roles (answer.answer, object.o, statement.query.txt, verdict.txt, sealed.transcript.xz) must be present for full validation")),
                    ("satisfied", Json::Bool(
                        manifest
                            .get("files")
                            .and_then(Json::as_array)
                            .is_some_and(|files| evidence_bundle::EVIDENCE_BUNDLE_REQUIRED_ROLES
                                .iter()
                                .all(|role| files.iter().any(|f| f.get("name").and_then(Json::as_str) == Some(*role)))),
                    )),
                    ("source", s("evidence_bundle::EVIDENCE_BUNDLE_REQUIRED_ROLES")),
                ]),
                Json::object([
                    ("kind", s("native_checker")),
                    ("requirement", s("`tekmerion check <manifest-path> --offline --format json`")),
                    ("satisfied", Json::Bool(true)),
                    ("source", s("src/tools/verify.rs evidence-bundle check")),
                ]),
            ];
            let assumptions = unavailable_section(
                "evidence-bundle manifest",
                "established",
                "manifest records digests/roles, not explicit assumptions; assumptions are explicit unknown for the bundle",
            );
            let provenance = Json::object([
                ("available", Json::Bool(true)),
                ("path", s(relative_display(repo, &manifest_path))),
                ("sha256", s(digest.as_str())),
                ("bytes", n(bytes.len())),
                ("task", s(task.as_str())),
                (
                    "created_utc",
                    manifest.get("created_utc").cloned().unwrap_or(Json::Null),
                ),
                ("schema_version", s(evidence_bundle::EVIDENCE_BUNDLE_SCHEMA)),
                ("label", s("established")),
            ]);
            let recheck = Json::object([
                ("offline_available", Json::Bool(true)),
                (
                    "offline_command",
                    s(format!(
                        "tekmerion check {} --offline --format json",
                        shell_display(&relative_display(repo, &manifest_path))
                    )),
                ),
                ("self_contained", Json::Bool(files_ok)),
                ("requires_repo_state", Json::Bool(!files_ok)),
                ("requires_network", Json::Bool(false)),
                ("requires_journal", Json::Bool(false)),
                (
                    "reason",
                    s(if files_ok {
                        "all manifest members are present and digest-matched; the native evidence-bundle check can run offline from this directory state"
                    } else {
                        "one or more manifest members are missing or digest/size mismatched; offline recheck requires restoring them"
                    }),
                ),
            ]);
            let mut extra: Vec<(&str, Json)> = vec![(
                "evidence_bundle",
                Json::object([
                    ("task", s(task.as_str())),
                    ("manifest_sha256", s(parsed_digest.as_str())),
                    (
                        "created_utc",
                        manifest.get("created_utc").cloned().unwrap_or(Json::Null),
                    ),
                    ("file_count", n(member_deps.len())),
                    (
                        "verdict_field_present",
                        Json::Bool(manifest.get("verdict").is_some()),
                    ),
                    (
                        "note",
                        s("manifest-declared fields are reported as recorded; no verdict is manufactured by inspect/export"),
                    ),
                ]),
            )];
            if let Some(member) = member_value {
                extra.push(("member", member));
            }
            Ok(base_evidence_doc(
                repo,
                target,
                artifact,
                &manifest_path,
                &bytes,
                "evidence-bundle",
                evidence_bundle::EVIDENCE_BUNDLE_SCHEMA,
                integrity,
                requirements,
                assumptions,
                provenance,
                member_deps,
                "MANIFEST.json files[] members (digests recomputed; files not dumped)",
                recheck,
                include_payload,
                extra,
            ))
        }
        _ => Err(StructuredError::new(
            ErrorClass::Unsupported,
            format!(
                "evidence inspect/export supports certificates, claims and evidence bundles; {} is not supported",
                artifact.kind.name()
            ),
        )
        .with_recovery("pass a .cert path, .claim.json/claim id, or evidence-bundle manifest/directory/task id")),
    }
}

fn target_schema_ok(value: &Json, expected: &str) -> bool {
    value.get("schema").and_then(Json::as_str) == Some(expected)
}

fn shell_display(text: &str) -> String {
    if text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '.' | '_' | '-' | ':'))
    {
        text.to_string()
    } else {
        format!("{text:?}")
    }
}

pub fn evidence_command(
    repo: &Path,
    target: &str,
    include_payload: bool,
) -> Result<Json, StructuredError> {
    evidence_inspect_doc(repo, target, include_payload)
}

pub fn render_evidence_human(doc: &Json) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "evidence {}: {} ({})\n",
        doc.get("kind").and_then(Json::as_str).unwrap_or("?"),
        doc.get("path").and_then(Json::as_str).unwrap_or("?"),
        doc.get("schema_version")
            .and_then(Json::as_str)
            .unwrap_or("?")
    ));
    out.push_str(&format!(
        "  bytes={} sha256={}\n",
        doc.get("bytes")
            .map(coverage::json_display)
            .unwrap_or_else(|| "?".to_string()),
        doc.get("sha256").and_then(Json::as_str).unwrap_or("?")
    ));
    if let Some(integrity) = doc.get("integrity") {
        out.push_str(&format!(
            "  integrity: ok={} reason={}\n",
            integrity
                .get("ok")
                .and_then(Json::as_bool)
                .map(|b| b.to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            integrity
                .get("reason")
                .and_then(Json::as_str)
                .unwrap_or("none")
        ));
    }
    for key in ["requirements", "assumptions", "dependencies"] {
        if let Some(section) = doc.get(key) {
            out.push_str(&format!(
                "  {key}: available={} count={}\n",
                section
                    .get("available")
                    .and_then(Json::as_bool)
                    .unwrap_or(false),
                section
                    .get("count")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string())
            ));
            if section.get("available").and_then(Json::as_bool) != Some(true) {
                if let Some(reason) = section.get("reason").and_then(Json::as_str) {
                    out.push_str(&format!("    reason: {reason}\n"));
                }
            }
        }
    }
    if let Some(recheck) = doc.get("recheck") {
        out.push_str(&format!(
            "  recheck: offline_available={} self_contained={} command={}\n",
            recheck
                .get("offline_available")
                .and_then(Json::as_bool)
                .map(|b| b.to_string())
                .unwrap_or_else(|| "?".to_string()),
            recheck
                .get("self_contained")
                .and_then(Json::as_bool)
                .map(|b| b.to_string())
                .unwrap_or_else(|| "?".to_string()),
            recheck
                .get("offline_command")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
    }
    if let Some(payload) = doc.get("payload") {
        out.push_str(&format!(
            "  payload: included={} bytes={} stable_reference={}\n",
            payload
                .get("included")
                .and_then(Json::as_bool)
                .map(|b| b.to_string())
                .unwrap_or_else(|| "false".to_string()),
            payload
                .get("bytes")
                .map(coverage::json_display)
                .unwrap_or_else(|| "?".to_string()),
            payload
                .get("stable_reference")
                .and_then(Json::as_str)
                .unwrap_or("?")
        ));
    }
    out.push_str(&format!(
        "  verdict_issued={} (integrity/recheck inspection only)\n",
        doc.get("verdict_issued")
            .and_then(Json::as_bool)
            .unwrap_or(false)
    ));
    out
}
