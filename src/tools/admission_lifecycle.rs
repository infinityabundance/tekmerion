//! Sanctioned admission lifecycle evidence builders and validators (T11.139.14).
//!
//! This module implements the native, deterministic, fail-closed evidence
//! generation used by `admit_candidates`:
//!
//! * recorded `base.ml` semantics-model digest derivation under the pinned
//!   s2n-bignum commit (decision 0042 / owner ruling; the locked proof tree is
//!   never unlocked or read),
//! * the decision 0042 `locked_not_consulted` text-provenance record
//!   (`measurement = not_measured`, `overlap = null`; never a numeric overlap),
//! * the decision 0043 isolated official-evaluator receipt validator (the
//!   evaluator itself is never run here),
//! * the `bound-observation/v1` record builder and strict recomputation with
//!   the recorded semantics digest derivation,
//! * the construction record builder (`tekmerion.construction-record/1`),
//! * append-only replay, audit-identity, emission, dimensions and key row
//!   assembly used by the transactional apply.
//!
//! No Python is invoked and no proof-tree content is read.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::tools::bound_observation;
use crate::tools::current_evidence;
use crate::tools::evidence_adjudication as adj;
use crate::tools::evidence_bound;
use crate::tools::evidence_construction;
use crate::tools::evidence_keys;
use crate::tools::evidence_lifecycle;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::evidence_withholding;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::re_adjudicate as radj;
use crate::tools::sha256;

pub const DECISION_0042_REL: &str =
    "research/decisions/0042-locked-proof-tree-not-consulted-admission-evidence.md";
pub const DECISION_0043_REL: &str =
    "research/decisions/0043-isolated-official-evaluator-python-exception.md";
pub const DECISION_0002_REL: &str =
    "research/decisions/0002-constructor-development-without-human-proofs.md";
pub const PROOF_CONSULTATIONS_REL: &str = "research/axis-a/proof-consultations.jsonl";
pub const TEXT_PROVENANCE_DIR_REL: &str = "research/axis-a/text-provenance";
pub const TEXT_PROVENANCE_SCHEMA: &str = "tekmerion.text-provenance-evidence/v1";
pub const LOCKED_NOT_CONSULTED_STATUS: &str = "locked_not_consulted";
pub const NOT_MEASURED_LABEL: &str = "not_measured";
pub const TEXT_PROVENANCE_REFUSAL: &str = "text-provenance-not-consulted-unproven";
pub const OFFICIAL_EVAL_RECEIPTS_DIR_REL: &str = "research/receipts/t11_139_official_eval";
pub const OFFICIAL_EVAL_SCHEMA: &str = "tekmerion.official-evaluator-receipt/v1";
pub const OFFICIAL_EVALUATOR_DIR_REL: &str = ".bench/s2n-bignum-bench";
pub const OFFICIAL_EVALUATOR_PINS: &[(&str, &str)] = &[
    (
        "assess_answer.py",
        "3f179149d17e2b92d15c427c185fbfb11b66f46ce8117ea2ba15491061484489",
    ),
    (
        "combine-answer-and-setup.py",
        "b0896376417fd87a44466061722aefc601ac5b4b52a86eccf135c113784caaf8",
    ),
    (
        "collect-problems.py",
        "85c17fbe69c2a9c83de6d7d1906f46fe526a3dec61518f5db60d124cb9e77aca",
    ),
    (
        "collect-verdicts.py",
        "3dfe47bcf8bdf872b6908f97fb5977bdb2889dc920c511bdafbafc48fefaf29c",
    ),
    (
        "answer_csv_format.py",
        "de2278b0a06c6cc4a388c7b80289d428491e12ef78fd38f0c3594e006d4c9fe2",
    ),
];
pub const REPLAY_EXTENSION_KEY: &str = "t11_139_extension";

fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn file_sha256(path: &Path) -> Result<String, String> {
    sha256::hex_file(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn string_field(value: &Json, key: &str) -> String {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn object_field<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key).filter(|v| matches!(v, Json::Obj(_)))
}

fn hex_field(value: &Json, key: &str) -> Option<String> {
    let text = value
        .get(key)
        .and_then(Json::as_str)?
        .trim()
        .to_ascii_lowercase();
    is_hex64(&text).then_some(text)
}

fn parse_manifest_text(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if !key.contains(char::is_whitespace) {
                map.insert(key.trim().to_string(), value.trim().to_string());
            }
        }
    }
    map
}

fn token_present(haystack: &str, token: &str) -> bool {
    haystack.split_whitespace().any(|part| part == token)
}

fn date_from_mtime(path: &Path, fallback: &str) -> String {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| {
            eu::utc_iso_from_unix(duration.as_secs() as i64)
                .chars()
                .take(10)
                .collect::<String>()
        })
        .filter(|text| text.len() == 10)
        .unwrap_or_else(|| fallback.to_string())
}

// ---------------------------------------------------------------------------
// Locked proof tree and recorded semantics-model digest (decision 0042 / owner
// ruling)
// ---------------------------------------------------------------------------

/// Evidence that the upstream proof tree is locked.  Uses filesystem metadata
/// only and never reads proof content.
pub fn tree_lock_evidence(root: &Path, arch: &str) -> Result<Json, String> {
    let proofs_rel = format!(".bench/s2n-bignum/{arch}/proofs");
    let proofs = root.join(&proofs_rel);
    let meta = fs::metadata(&proofs)
        .map_err(|error| format!("tree-lock-unproven:path={proofs_rel}:metadata:{error}"))?;
    let mode = meta.permissions().mode() & 0o777;
    let dir_listing = fs::read_dir(&proofs);
    let base_metadata = fs::metadata(proofs.join("base.ml"));
    let listing_refused = dir_listing.is_err();
    let base_refused = base_metadata.is_err();
    if mode & 0o444 != 0 || !listing_refused || !base_refused {
        return Err(format!(
            "tree-readable-or-unlocked:path={proofs_rel}:mode={mode:03o}:dir_listing={}:base_ml_metadata={}",
            if listing_refused { "refused" } else { "accessible" },
            if base_refused { "refused" } else { "accessible" }
        ));
    }
    if mode != 0 {
        return Err(format!(
            "tree-lock-unproven:path={proofs_rel}:mode={mode:03o}:expected=000"
        ));
    }
    Ok(Json::object([
        ("path", Json::Str(proofs_rel)),
        ("mode", Json::Str(format!("{mode:03o}"))),
        ("readable", Json::Bool(false)),
        ("locked", Json::Bool(true)),
        ("dir_listing", Json::Str("refused-permission-denied".into())),
        (
            "base_ml_metadata",
            Json::Str("refused-permission-denied".into()),
        ),
        (
            "basis",
            Json::Str("filesystem metadata only; no proof-tree content was read".into()),
        ),
    ]))
}

pub fn read_pinned_s2n_bignum_commit(root: &Path) -> Result<String, String> {
    let git = root.join(".bench/s2n-bignum/.git");
    let head_rel = ".bench/s2n-bignum/.git/HEAD";
    let head = read_text(&git.join("HEAD"))
        .map_err(|e| format!("pinned-commit-unavailable:{head_rel}:{e}"))?;
    let head = head.trim();
    let hash = if let Some(rest) = head.strip_prefix("ref:") {
        let reference = rest.trim();
        let direct = git.join(reference);
        if direct.is_file() {
            read_text(&direct)?
        } else {
            let packed = read_text(&git.join("packed-refs")).unwrap_or_default();
            packed
                .lines()
                .find_map(|line| {
                    let mut parts = line.split_whitespace();
                    let hash = parts.next()?;
                    let name = parts.next()?;
                    (name == reference).then(|| hash.to_string())
                })
                .ok_or_else(|| format!("pinned-commit-unresolved:{head_rel}:{reference}"))?
        }
    } else {
        head.to_string()
    };
    let hash = hash.trim().to_ascii_lowercase();
    if hash.len() < 7 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("pinned-commit-malformed:{hash}"));
    }
    Ok(hash)
}

fn recorded_session_commits(root: &Path) -> Result<(Vec<String>, Json), String> {
    let rel_path = "research/receipts/xcii25-dependency-closed-replay.json";
    let path = root.join(rel_path);
    let bytes = fs::read(&path)
        .map_err(|error| format!("recorded-commit-unreadable:{rel_path}:{error}"))?;
    let doc = json::parse_exact(&bytes)
        .map_err(|error| format!("recorded-commit-unreadable:{rel_path}:{error}"))?;
    let session = object_field(&doc, "session")
        .ok_or_else(|| format!("recorded-commit-missing:{rel_path}#session"))?;
    let mut tokens: Vec<String> = Vec::new();
    let mut sources: Vec<(String, Json)> = Vec::new();
    let mut consider = |label: &str, value: Option<&Json>| -> Result<(), String> {
        let Some(text) = value.and_then(Json::as_str) else {
            return Ok(());
        };
        let token = text
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if token.is_empty() {
            return Ok(());
        }
        if token.len() < 7 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("recorded-commit-malformed:{label}:{token}"));
        }
        if !tokens.contains(&token) {
            tokens.push(token.clone());
        }
        sources.push((label.to_string(), Json::Str(token)));
        Ok(())
    };
    consider("session.s2n_bignum_head", session.get("s2n_bignum_head"))?;
    consider(
        "session.rerun_session.s2n_bignum_head",
        session
            .get("rerun_session")
            .and_then(|v| v.get("s2n_bignum_head")),
    )?;
    if tokens.is_empty() {
        return Err(format!(
            "recorded-commit-missing:{rel_path}#session.s2n_bignum_head"
        ));
    }
    let mut map: BTreeMap<String, Json> = BTreeMap::new();
    for (label, value) in sources {
        map.insert(label, value);
    }
    Ok((tokens, Json::Obj(map)))
}

#[derive(Debug, Clone)]
pub struct SemanticsDerivation {
    pub sha256: String,
    pub bytes: i64,
    pub semantics_path_rel: String,
    pub derivation: Json,
}

/// Derive the ISA semantics-model digest from the accepted observation files
/// under the pinned s2n-bignum commit.  Fails closed when the tree is readable
/// or unlocked, when the pinned commit differs from the recorded session
/// commit, or when the recorded observations are absent or disagree.
pub fn derive_semantics_model(root: &Path, arch: &str) -> Result<SemanticsDerivation, String> {
    let lock = tree_lock_evidence(root, arch)?;
    let pinned = read_pinned_s2n_bignum_commit(root)?;
    let (recorded_tokens, recorded_sources) = recorded_session_commits(root)?;
    for token in &recorded_tokens {
        if !pinned.starts_with(token.as_str()) {
            return Err(format!(
                "pinned-commit-mismatch:pinned={pinned}:recorded={token}"
            ));
        }
    }
    let semantics_path_rel = format!(".bench/s2n-bignum/{arch}/proofs/base.ml");
    let coverage_path = root.join("research/axis-a/coverage.csv");
    let coverage_text = read_text(&coverage_path)?;
    let coverage_rows = crate::tools::csv::parse_dicts(&coverage_text)?;
    let accepted: BTreeSet<String> = coverage_rows
        .into_iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("official_accepted"))
        .filter_map(|row| row.get("task").cloned())
        .collect();
    let observations_dir = root.join("research/axis-a/observations");
    let mut entries: Vec<(String, String, String, i64)> = Vec::new();
    let mut names: Vec<String> = fs::read_dir(&observations_dir)
        .map_err(|error| {
            format!(
                "observations-unreadable:{}: {error}",
                observations_dir.display()
            )
        })?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().to_str().map(|s| s.to_string()))
        .collect();
    names.sort();
    for name in names {
        let path = observations_dir.join(&name).join("observation.json");
        if !path.is_file() {
            continue;
        }
        let bytes = fs::read(&path)
            .map_err(|error| format!("observation-unreadable:{}: {error}", path.display()))?;
        let doc = match json::parse_exact(&bytes) {
            Ok(doc) => doc,
            Err(_) => continue,
        };
        let Some(task) = doc.get_str("task") else {
            continue;
        };
        if !accepted.contains(task) {
            continue;
        }
        if !task.starts_with(&format!("{arch}.")) {
            continue;
        }
        let Some(semantics) = object_field(&doc, "semantics") else {
            continue;
        };
        let recorded_path = string_field(semantics, "path");
        if recorded_path != semantics_path_rel {
            continue;
        }
        let Some(digest) = hex_field(semantics, "sha256") else {
            return Err(format!(
                "recorded-semantics-malformed:{}:task={task}",
                rel(root, &path)
            ));
        };
        let recorded_bytes = semantics
            .get("bytes")
            .and_then(Json::as_i64)
            .ok_or_else(|| {
                format!(
                    "recorded-semantics-bytes-malformed:{}:task={task}",
                    rel(root, &path)
                )
            })?;
        let obs_sha = sha256::hex(&bytes);
        entries.push((rel(root, &path), digest, obs_sha, recorded_bytes));
    }
    if entries.is_empty() {
        return Err(format!(
            "recorded-observations-missing:arch={arch}:path={semantics_path_rel}"
        ));
    }
    let distinct_digests: BTreeSet<&String> = entries.iter().map(|(_, d, _, _)| d).collect();
    let distinct_bytes: BTreeSet<i64> = entries.iter().map(|(_, _, _, b)| *b).collect();
    if distinct_digests.len() != 1 || distinct_bytes.len() != 1 {
        return Err(format!(
            "recorded-observations-disagree:arch={arch}:digests={}:bytes={}",
            distinct_digests.len(),
            distinct_bytes.len()
        ));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let (source_path, digest, source_sha, recorded_bytes) = entries
        .first()
        .cloned()
        .ok_or_else(|| "recorded-observations-missing".to_string())?;
    let mut material = String::new();
    for (path, d, _, b) in &entries {
        material.push_str(&format!("{path}:{d}:{b}\n"));
    }
    let consensus = sha256_text(&material);
    let allowlist = match crate::tools::semantics_model_allowlist::load_optional(root) {
        Ok(Some(allowlist)) => allowlist,
        Ok(None) => {
            return Err(format!(
                "semantics-model-allowlist-mismatch:allowlist-missing:{}",
                crate::tools::semantics_model_allowlist::REL
            ))
        }
        Err(error) => return Err(format!("semantics-model-allowlist-mismatch:{error}")),
    };
    let allowlist_path = root.join(crate::tools::semantics_model_allowlist::REL);
    let allowlist_file_sha = file_sha256(&allowlist_path).map_err(|error| {
        format!("semantics-model-allowlist-mismatch:allowlist-unreadable:{error}")
    })?;
    let allowlist_entry = allowlist
        .entry_for(arch)
        .cloned()
        .ok_or_else(|| format!("semantics-model-allowlist-mismatch:no-entry:arch={arch}"))?;
    let allowlist_expected_rel = format!(".bench/s2n-bignum/{}", allowlist_entry.path);
    if allowlist_expected_rel != semantics_path_rel {
        return Err(format!(
            "semantics-model-allowlist-mismatch:path:arch={arch}:allowlist={}:expected={}:actual={}",
            allowlist_entry.path, allowlist_expected_rel, semantics_path_rel
        ));
    }
    if allowlist_entry.sha256 != digest || allowlist_entry.bytes != recorded_bytes {
        return Err(format!(
            "semantics-model-allowlist-mismatch:digest-or-bytes:arch={arch}:allowlist_sha256={}:recorded_sha256={digest}:allowlist_bytes={}:recorded_bytes={recorded_bytes}",
            allowlist_entry.sha256, allowlist_entry.bytes
        ));
    }
    let derivation = Json::object([
        ("method", Json::Str("recorded-accepted-observations-under-pinned-commit".into())),
        ("tree_lock", lock),
        ("pinned_commit", Json::Str(pinned.clone())),
        ("pinned_commit_source", Json::Str(".bench/s2n-bignum/.git/HEAD".into())),
        ("recorded_commit_tokens", Json::array(recorded_tokens.iter().cloned().map(Json::Str).collect::<Vec<_>>())),
        ("recorded_commit_sources", recorded_sources),
        ("commits_match", Json::Bool(true)),
        ("semantics_path", Json::Str(semantics_path_rel.clone())),
        ("source_observation", Json::Str(source_path)),
        ("source_observation_sha256", Json::Str(source_sha)),
        ("agreeing_accepted_observations", Json::Int(entries.len() as i64)),
        ("recorded_semantics_sha256", Json::Str(digest.clone())),
        ("recorded_semantics_bytes", Json::Int(recorded_bytes)),
        ("consensus_sha256", Json::Str(consensus)),
        ("allowlist_path", Json::Str(crate::tools::semantics_model_allowlist::REL.into())),
        ("allowlist_file_sha256", Json::Str(allowlist_file_sha)),
        ("allowlist_entry_path", Json::Str(allowlist_entry.path.clone())),
        ("allowlist_entry_sha256", Json::Str(allowlist_entry.sha256.clone())),
        ("allowlist_classification", Json::Str(allowlist_entry.classification.clone())),
        ("allowlist_hash_match_source", Json::Str(allowlist_entry.hash_match_source.clone())),
        ("allowlist_recorded_observation_source", Json::Str(allowlist_entry.recorded_observation_source.clone())),
        ("allowlist_recorded_observation_sha256", Json::Str(allowlist_entry.recorded_observation_sha256.clone())),
        ("no_proof_read", Json::Bool(true)),
        (
            "note",
            Json::Str(
                "decision 0042 / owner ruling: the locked proof tree was not unlocked or read; the semantics digest is taken from accepted observation files recorded under the pinned s2n-bignum commit, and every agreeing observation carries the same digest".into(),
            ),
        ),
    ]);
    Ok(SemanticsDerivation {
        sha256: digest,
        bytes: recorded_bytes,
        semantics_path_rel,
        derivation,
    })
}

// ---------------------------------------------------------------------------
// Decision 0042 text provenance: locked_not_consulted (not measured)
// ---------------------------------------------------------------------------

pub fn has_measured_provenance(root: &Path, task: &str) -> bool {
    provenance_audit_contains(root, task).unwrap_or(false)
}

fn provenance_audit_contains(root: &Path, task: &str) -> Result<bool, String> {
    let path = root.join("research/receipts/xcii22-provenance-audit.json");
    let bytes = fs::read(&path).map_err(|error| format!("provenance-audit-unreadable:{error}"))?;
    let doc = json::parse_exact(&bytes)
        .map_err(|error| format!("provenance-audit-unreadable:{error}"))?;
    Ok(doc
        .get("tasks")
        .and_then(Json::as_array)
        .map(|rows| rows.iter().any(|row| row.get_str("task") == Some(task)))
        .unwrap_or(false))
}

fn read_consultation_log(root: &Path) -> Result<(String, usize, String), String> {
    let path = root.join(PROOF_CONSULTATIONS_REL);
    let text = read_text(&path)?;
    let lines = text.lines().filter(|line| !line.trim().is_empty()).count();
    Ok((text.clone(), lines, sha256_text(&text)))
}

fn manifest_upstream_fields(text: &str) -> Result<(String, bool, bool, String), String> {
    let map = parse_manifest_text(text);
    let task = map.get("task").cloned().unwrap_or_default();
    let arch = map.get("arch").cloned().unwrap_or_default();
    let upstream = map.get("upstream_proof").cloned().unwrap_or_default();
    let reachable_no = token_present(&upstream, "reachable=no");
    let read_no = token_present(&upstream, "read=no");
    Ok((task, reachable_no, read_no, arch))
}

/// Build the decision 0042 `locked_not_consulted` record with mandatory access
/// evidence.  `manifest_rel` is the repo-relative path the capture manifest will
/// occupy in the observation directory; its digest is derived from
/// `manifest_text`.
pub fn build_locked_not_consulted(
    root: &Path,
    task: &str,
    arch: &str,
    construction_provenance: &str,
    manifest_rel: &str,
    manifest_text: &str,
    extra_evidence: &[(String, String, String)],
) -> Result<Json, String> {
    let lock = tree_lock_evidence(root, arch)
        .map_err(|detail| format!("{TEXT_PROVENANCE_REFUSAL}:{detail}"))?;
    let decision_path = root.join(DECISION_0042_REL);
    let decision_sha = file_sha256(&decision_path)
        .map_err(|error| format!("{TEXT_PROVENANCE_REFUSAL}:decision-unreadable:{error}"))?;
    let (_text, line_count, log_sha) = read_consultation_log(root).map_err(|error| {
        format!("{TEXT_PROVENANCE_REFUSAL}:consultation-log-unreadable:{error}")
    })?;
    if line_count > 0 {
        return Err(format!(
            "{TEXT_PROVENANCE_REFUSAL}:proof-consultations-recorded:{line_count}"
        ));
    }
    let (manifest_task, reachable_no, read_no, manifest_arch) =
        manifest_upstream_fields(manifest_text)
            .map_err(|error| format!("{TEXT_PROVENANCE_REFUSAL}:manifest:{error}"))?;
    if manifest_task != task || manifest_arch != arch {
        return Err(format!(
            "{TEXT_PROVENANCE_REFUSAL}:manifest-task-arch-mismatch:manifest_task={manifest_task}:manifest_arch={manifest_arch}"
        ));
    }
    if !reachable_no || !read_no {
        return Err(format!(
            "{TEXT_PROVENANCE_REFUSAL}:manifest-upstream-proof-not-sealed-off"
        ));
    }
    let manifest_sha = sha256_text(manifest_text);
    let upstream_value = parse_manifest_text(manifest_text)
        .get("upstream_proof")
        .cloned()
        .unwrap_or_default();
    let Some(receipt_rel) = construction_provenance.strip_prefix("generated:") else {
        return Err(format!(
            "{TEXT_PROVENANCE_REFUSAL}:construction-provenance-not-generated:{construction_provenance}"
        ));
    };
    let receipt_path = root.join(receipt_rel);
    let receipt_sha = file_sha256(&receipt_path).map_err(|error| {
        format!("{TEXT_PROVENANCE_REFUSAL}:construction-receipt-unreadable:{error}")
    })?;
    let mut evidence_files: Vec<Json> = Vec::new();
    for (role, path, digest) in [
        (
            "decision-0042",
            DECISION_0042_REL.to_string(),
            decision_sha.clone(),
        ),
        (
            "proof-consultation-log",
            PROOF_CONSULTATIONS_REL.to_string(),
            log_sha.clone(),
        ),
        (
            "sealed-capture-manifest",
            manifest_rel.to_string(),
            manifest_sha.clone(),
        ),
        (
            "construction-receipt",
            receipt_rel.to_string(),
            receipt_sha.clone(),
        ),
    ] {
        evidence_files.push(Json::object([
            ("kind", Json::Str(role.into())),
            ("path", Json::Str(path)),
            ("sha256", Json::Str(digest)),
        ]));
    }
    for (role, path, _) in extra_evidence {
        let path_obj = root.join(path);
        let digest = file_sha256(&path_obj).map_err(|error| {
            format!("{TEXT_PROVENANCE_REFUSAL}:evidence-unreadable:{path}:{error}")
        })?;
        evidence_files.push(Json::object([
            ("kind", Json::Str(role.clone())),
            ("path", Json::Str(path.clone())),
            ("sha256", Json::Str(digest)),
        ]));
    }
    Ok(Json::object([
        ("schema", Json::Str(TEXT_PROVENANCE_SCHEMA.into())),
        ("task", Json::Str(task.into())),
        ("arch", Json::Str(arch.into())),
        ("status", Json::Str(LOCKED_NOT_CONSULTED_STATUS.into())),
        ("measurement", Json::Str(NOT_MEASURED_LABEL.into())),
        ("overlap", Json::Null),
        (
            "measurement_note",
            Json::Str(
                "the human proof tree is locked and was never accessed; no token-LCS overlap value exists to measure and the value is recorded as null, not as a number".into(),
            ),
        ),
        (
            "decision",
            Json::object([
                ("reference", Json::Str("decision 0042".into())),
                ("path", Json::Str(DECISION_0042_REL.into())),
                ("sha256", Json::Str(decision_sha)),
                ("proof_tree_lock_decision", Json::Str(DECISION_0002_REL.into())),
            ]),
        ),
        (
            "access_evidence",
            Json::object([
                ("tree_lock", lock),
                (
                    "proof_consultation_log",
                    Json::object([
                        ("path", Json::Str(PROOF_CONSULTATIONS_REL.into())),
                        ("sha256", Json::Str(log_sha)),
                        ("line_count", Json::Int(line_count as i64)),
                        ("entry_for_task", Json::Bool(false)),
                    ]),
                ),
                (
                    "sealed_capture_manifest",
                    Json::object([
                        ("path", Json::Str(manifest_rel.into())),
                        ("sha256", Json::Str(manifest_sha)),
                        ("task", Json::Str(task.into())),
                        ("upstream_proof", Json::Str(upstream_value)),
                        ("reachable", Json::Str("no".into())),
                        ("read", Json::Str("no".into())),
                    ]),
                ),
                (
                    "construction_provenance",
                    Json::object([
                        ("value", Json::Str(construction_provenance.into())),
                        ("receipt_path", Json::Str(receipt_rel.into())),
                        ("receipt_sha256", Json::Str(receipt_sha)),
                    ]),
                ),
                ("evidence_files", Json::array(evidence_files)),
            ]),
        ),
    ]))
}

fn fail(problems: &mut Vec<String>, detail: impl Into<String>) {
    problems.push(format!("{TEXT_PROVENANCE_REFUSAL}:{}", detail.into()));
}

/// Validate a decision 0042 `locked_not_consulted` record against the live
/// repository state.  Any missing, malformed, contradictory or unlocked access
/// evidence fails closed with `text-provenance-not-consulted-unproven`.
pub fn validate_locked_not_consulted(
    root: &Path,
    task: &str,
    arch: &str,
    record: &Json,
    manifest_text_override: Option<&str>,
) -> Vec<String> {
    let mut problems = Vec::new();
    if !matches!(record, Json::Obj(_)) {
        fail(&mut problems, "record-not-an-object");
        return problems;
    }
    if record.get_str("schema") != Some(TEXT_PROVENANCE_SCHEMA) {
        fail(&mut problems, "schema-mismatch");
    }
    if record.get_str("task") != Some(task) || record.get_str("arch") != Some(arch) {
        fail(&mut problems, "task-or-arch-mismatch");
    }
    if record.get_str("status") != Some(LOCKED_NOT_CONSULTED_STATUS) {
        fail(&mut problems, "status-not-locked-not-consulted");
    }
    if record.get_str("measurement") != Some(NOT_MEASURED_LABEL) {
        fail(&mut problems, "measurement-not-not-measured");
    }
    match record.get("overlap") {
        Some(Json::Null) => {}
        Some(Json::Int(n)) if *n != 0 => fail(&mut problems, "overlap-not-null"),
        Some(Json::Num(n)) if *n != 0.0 => fail(&mut problems, "overlap-not-null"),
        Some(_) => fail(&mut problems, "overlap-must-be-null"),
        None => fail(&mut problems, "overlap-missing"),
    }
    if !matches!(record.get("overlap"), Some(Json::Null)) {
        fail(&mut problems, "overlap-must-be-json-null");
    }
    match provenance_audit_contains(root, task) {
        Ok(true) => fail(&mut problems, "measured-token-lcs-entry-present"),
        Ok(false) => {}
        Err(error) => fail(&mut problems, error),
    }
    let decision = object_field(record, "decision");
    let Some(decision) = decision else {
        fail(&mut problems, "decision-missing");
        return problems;
    };
    if string_field(decision, "path") != DECISION_0042_REL {
        fail(&mut problems, "decision-path-mismatch");
    }
    match file_sha256(&root.join(DECISION_0042_REL)) {
        Ok(actual) => {
            if hex_field(decision, "sha256").as_deref() != Some(actual.as_str()) {
                fail(&mut problems, "decision-sha256-mismatch");
            }
        }
        Err(error) => fail(&mut problems, format!("decision-unreadable:{error}")),
    }
    let access = object_field(record, "access_evidence");
    let Some(access) = access else {
        fail(&mut problems, "access-evidence-missing");
        return problems;
    };
    // 1. tree lock must still hold and be recorded as locked
    match tree_lock_evidence(root, arch) {
        Ok(current) => {
            let recorded = object_field(access, "tree_lock");
            let Some(recorded) = recorded else {
                fail(&mut problems, "tree-lock-evidence-missing");
                return problems;
            };
            if recorded.get("locked").and_then(Json::as_bool) != Some(true)
                || recorded.get("readable").and_then(Json::as_bool) != Some(false)
            {
                fail(&mut problems, "tree-lock-evidence-contradictory");
            }
            if string_field(recorded, "path") != string_field(&current, "path")
                || string_field(recorded, "mode") != string_field(&current, "mode")
            {
                fail(&mut problems, "tree-lock-evidence-mismatch");
            }
        }
        Err(detail) => fail(&mut problems, detail),
    }
    // 2. proof-consultation log must still be empty and match its digest
    match read_consultation_log(root) {
        Ok((_text, lines, digest)) => {
            match object_field(access, "proof_consultation_log") {
                Some(log) => {
                    if log.get_i64("line_count") != Some(0) {
                        fail(&mut problems, "consultation-log-line-count-not-recorded");
                    }
                    if string_field(log, "path") != PROOF_CONSULTATIONS_REL {
                        fail(&mut problems, "consultation-log-path-mismatch");
                    }
                    if hex_field(log, "sha256").as_deref() != Some(digest.as_str()) {
                        fail(&mut problems, "consultation-log-sha256-mismatch");
                    }
                    if log.get("entry_for_task").and_then(Json::as_bool) != Some(false) {
                        fail(&mut problems, "consultation-log-entry-flag-contradictory");
                    }
                }
                None => fail(&mut problems, "consultation-log-evidence-missing"),
            }
            if lines > 0 {
                fail(
                    &mut problems,
                    format!("proof-consultations-recorded:{lines}"),
                );
            }
        }
        Err(error) => fail(
            &mut problems,
            format!("consultation-log-unreadable:{error}"),
        ),
    }
    // 3. sealed capture manifest must still record reachable=no read=no
    match object_field(access, "sealed_capture_manifest") {
        Some(manifest) => {
            let recorded_path = string_field(manifest, "path");
            if recorded_path.is_empty() {
                fail(&mut problems, "manifest-path-missing");
            }
            let text = match manifest_text_override {
                Some(text) => Ok(text.to_string()),
                None => read_text(&root.join(&recorded_path)),
            };
            match text {
                Ok(text) => {
                    let map = parse_manifest_text(&text);
                    let m_task = map.get("task").cloned().unwrap_or_default();
                    let m_arch = map.get("arch").cloned().unwrap_or_default();
                    let upstream = map.get("upstream_proof").cloned().unwrap_or_default();
                    let reachable_no = token_present(&upstream, "reachable=no");
                    let read_no = token_present(&upstream, "read=no");
                    if m_task != task {
                        fail(&mut problems, "manifest-task-mismatch");
                    }
                    if m_arch != arch {
                        fail(&mut problems, "manifest-arch-mismatch");
                    }
                    if !reachable_no || !read_no {
                        fail(&mut problems, "manifest-upstream-proof-not-sealed-off");
                    }
                    if upstream.split_whitespace().next().unwrap_or("").is_empty() {
                        fail(&mut problems, "manifest-upstream-proof-path-missing");
                    }
                    if string_field(manifest, "upstream_proof") != upstream {
                        fail(&mut problems, "manifest-upstream-proof-mismatch");
                    }
                    if hex_field(manifest, "sha256").as_deref() != Some(sha256_text(&text).as_str())
                    {
                        fail(&mut problems, "manifest-sha256-mismatch");
                    }
                    if manifest.get("reachable").and_then(Json::as_str) != Some("no")
                        || manifest.get("read").and_then(Json::as_str) != Some("no")
                    {
                        fail(&mut problems, "manifest-recorded-flags-contradictory");
                    }
                    if string_field(manifest, "task") != task {
                        fail(&mut problems, "manifest-task-mismatch");
                    }
                }
                Err(error) => fail(&mut problems, format!("manifest-unreadable:{error}")),
            }
        }
        None => fail(&mut problems, "manifest-evidence-missing"),
    }
    // 4. construction provenance binds an existing generated receipt
    match object_field(access, "construction_provenance") {
        Some(prov) => {
            let value = string_field(prov, "value");
            let Some(receipt_rel) = value.strip_prefix("generated:") else {
                fail(&mut problems, "construction-provenance-not-generated");
                return problems;
            };
            if receipt_rel.is_empty() || string_field(prov, "receipt_path") != receipt_rel {
                fail(&mut problems, "construction-receipt-path-mismatch");
            }
            match file_sha256(&root.join(receipt_rel)) {
                Ok(actual) => {
                    if hex_field(prov, "receipt_sha256").as_deref() != Some(actual.as_str()) {
                        fail(&mut problems, "construction-receipt-sha256-mismatch");
                    }
                }
                Err(error) => fail(
                    &mut problems,
                    format!("construction-receipt-unreadable:{error}"),
                ),
            }
        }
        None => fail(&mut problems, "construction-provenance-evidence-missing"),
    }
    // 5. every listed evidence file digest must still match
    let evidence = access
        .get("evidence_files")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    if evidence.is_empty() {
        fail(&mut problems, "evidence-files-missing");
    }
    for entry in evidence {
        let path = string_field(&entry, "path");
        let claimed = hex_field(&entry, "sha256");
        if path.is_empty() || claimed.is_none() {
            fail(&mut problems, "evidence-file-entry-malformed");
            continue;
        }
        let actual = if Some(path.as_str())
            == object_field(access, "sealed_capture_manifest")
                .map(|m| string_field(m, "path"))
                .as_deref()
        {
            match manifest_text_override {
                Some(text) => Ok(sha256_text(text)),
                None => file_sha256(&root.join(&path)),
            }
        } else {
            file_sha256(&root.join(&path))
        };
        match actual {
            Ok(actual) if claimed.as_deref() == Some(actual.as_str()) => {}
            Ok(_) => fail(
                &mut problems,
                format!("evidence-file-sha256-mismatch:{path}"),
            ),
            Err(error) => fail(
                &mut problems,
                format!("evidence-file-unreadable:{path}:{error}"),
            ),
        }
    }
    problems
}

// ---------------------------------------------------------------------------
// Decision 0043 isolated official-evaluator receipt ingestion (no execution)
// ---------------------------------------------------------------------------

pub fn official_eval_receipt_path(root: &Path, slug: &str) -> PathBuf {
    root.join(OFFICIAL_EVAL_RECEIPTS_DIR_REL)
        .join(format!("{slug}.json"))
}

/// Validate an externally produced isolated official-evaluator receipt.
/// Returns the parsed receipt on success, or a fail-closed reason.
pub fn validate_official_evaluator_receipt(
    root: &Path,
    task: &str,
    expected_answer_sha: &str,
) -> Result<Json, String> {
    let slug = task.replacen('.', "__", 2).replace('.', "__");
    let path = official_eval_receipt_path(root, &slug);
    if !path.is_file() {
        return Err(format!("missing:{}", rel(root, &path)));
    }
    let bytes =
        fs::read(&path).map_err(|error| format!("unreadable:{}:{error}", rel(root, &path)))?;
    let doc = json::parse_exact(&bytes)
        .map_err(|error| format!("invalid-json:{}:{error}", rel(root, &path)))?;
    if !matches!(doc, Json::Obj(_)) {
        return Err("not-an-object".into());
    }
    if doc.get_str("schema") != Some(OFFICIAL_EVAL_SCHEMA) {
        return Err(format!(
            "schema-mismatch:{}",
            doc.get_str("schema").unwrap_or("")
        ));
    }
    if doc.get_str("task") != Some(task) {
        return Err(format!(
            "task-mismatch:{}",
            doc.get_str("task").unwrap_or("")
        ));
    }
    // Decision reference and digest
    match doc.get("decision") {
        Some(Json::Str(text)) => {
            if text != DECISION_0043_REL {
                return Err("decision-path-mismatch".into());
            }
            let actual = file_sha256(&root.join(DECISION_0043_REL))
                .map_err(|e| format!("decision-unreadable:{e}"))?;
            if actual.len() != 64 {
                return Err("decision-unreadable".into());
            }
        }
        Some(Json::Obj(map)) => {
            if map.get("path").and_then(Json::as_str) != Some(DECISION_0043_REL) {
                return Err("decision-path-mismatch".into());
            }
            let actual = file_sha256(&root.join(DECISION_0043_REL))
                .map_err(|e| format!("decision-unreadable:{e}"))?;
            if hex_field(
                &doc.get("decision").cloned().unwrap_or(Json::Null),
                "sha256",
            )
            .as_deref()
                != Some(actual.as_str())
            {
                return Err("decision-sha256-mismatch".into());
            }
        }
        _ => return Err("decision-missing".into()),
    }
    // Evaluator file digest pins (all five .py files, against both the receipt and disk)
    let evaluator =
        object_field(&doc, "evaluator").ok_or_else(|| "evaluator-missing".to_string())?;
    let mut recorded: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    let files = evaluator
        .get("files")
        .and_then(Json::as_array)
        .ok_or_else(|| "evaluator-files-missing".to_string())?;
    if files.is_empty() {
        return Err("evaluator-files-empty".into());
    }
    for item in files {
        let name = string_field(item, "name");
        if name.is_empty() {
            return Err("evaluator-file-name-missing".into());
        }
        let sha = hex_field(item, "sha256")
            .ok_or_else(|| format!("evaluator-file-sha256-malformed:{name}"))?;
        let path = item
            .get("path")
            .and_then(Json::as_str)
            .map(|s| s.to_string());
        if recorded.insert(name.clone(), (Some(sha), path)).is_some() {
            return Err(format!("evaluator-file-duplicate:{name}"));
        }
    }
    for (name, pin) in OFFICIAL_EVALUATOR_PINS {
        let Some(entry) = recorded.get(*name) else {
            return Err(format!("evaluator-file-missing-in-receipt:{name}"));
        };
        let Some(recorded_sha) = entry.0.as_deref() else {
            return Err(format!("evaluator-file-missing-in-receipt:{name}"));
        };
        if recorded_sha != *pin {
            return Err(format!(
                "evaluator-file-pin-mismatch:{name}:recorded={recorded_sha}:pinned={pin}"
            ));
        }
        let live_path = root.join(OFFICIAL_EVALUATOR_DIR_REL).join(name);
        let live_sha = file_sha256(&live_path)
            .map_err(|error| format!("evaluator-file-unreadable:{name}:{error}"))?;
        if live_sha != *pin {
            return Err(format!(
                "evaluator-file-digest-mismatch:{name}:live={live_sha}:pinned={pin}"
            ));
        }
        if let Some(recorded_path) = entry.1.as_deref() {
            if !recorded_path.is_empty() {
                let candidate = if Path::new(recorded_path).is_absolute() {
                    PathBuf::from(recorded_path)
                } else {
                    root.join(recorded_path)
                };
                if !gov_util::real_is_within(&candidate, &root.join(OFFICIAL_EVALUATOR_DIR_REL)) {
                    return Err(format!("evaluator-file-path-escape:{name}"));
                }
                if !candidate.is_file() {
                    return Err(format!("evaluator-file-path-missing:{name}"));
                }
            }
        }
    }
    for name in recorded.keys() {
        if !OFFICIAL_EVALUATOR_PINS
            .iter()
            .any(|(pin_name, _)| pin_name == name)
        {
            return Err(format!("evaluator-file-unexpected:{name}"));
        }
    }
    // Problem file digest
    let problem = object_field(&doc, "problem").ok_or_else(|| "problem-missing".to_string())?;
    let problem_sha =
        hex_field(problem, "sha256").ok_or_else(|| "problem-sha256-malformed".to_string())?;
    let problem_path = problem
        .get("path")
        .and_then(Json::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{OFFICIAL_EVALUATOR_DIR_REL}/problems.json"));
    let problem_abs = if Path::new(&problem_path).is_absolute() {
        PathBuf::from(&problem_path)
    } else {
        root.join(&problem_path)
    };
    let live_problem_sha = file_sha256(&problem_abs)
        .map_err(|error| format!("problem-unreadable:{problem_path}:{error}"))?;
    if live_problem_sha != problem_sha {
        return Err(format!(
            "problem-digest-mismatch:recorded={problem_sha}:live={live_problem_sha}"
        ));
    }
    if let Some(problem_task) = problem.get("task").and_then(Json::as_str) {
        if problem_task != task {
            return Err("problem-task-mismatch".into());
        }
    }
    // Answer digest must bind the exact emitted answer
    let answer = object_field(&doc, "answer").ok_or_else(|| "answer-missing".to_string())?;
    let answer_sha =
        hex_field(answer, "sha256").ok_or_else(|| "answer-sha256-malformed".to_string())?;
    if answer_sha != expected_answer_sha.trim().to_ascii_lowercase() {
        return Err(format!(
            "answer-sha256-mismatch:receipt={answer_sha}:expected={expected_answer_sha}"
        ));
    }
    // Exact command, environment, rc, stdout/stderr digests, OK verdict
    let command = doc.get_str("command").unwrap_or("").trim();
    if command.is_empty() {
        return Err("command-missing".into());
    }
    if !(command.contains("combine-answer-and-setup.py")
        || command.contains("run-answers.sh")
        || command.contains("assess_answer.py"))
    {
        return Err("command-not-an-evaluator-invocation".into());
    }
    let environment =
        object_field(&doc, "environment").ok_or_else(|| "environment-missing".to_string())?;
    if environment
        .as_obj()
        .map(|map| map.is_empty())
        .unwrap_or(true)
    {
        return Err("environment-empty".into());
    }
    if environment.get("isolated").and_then(Json::as_bool) != Some(true) {
        return Err("environment-not-isolated".into());
    }
    if environment.get("network").and_then(Json::as_bool) != Some(false) {
        return Err("environment-network-not-false".into());
    }
    if environment
        .get("writes_to_repository")
        .and_then(Json::as_bool)
        == Some(true)
    {
        return Err("environment-writes-to-repository".into());
    }
    if doc.get("rc").and_then(Json::as_i64) != Some(0) {
        return Err(format!(
            "rc-not-zero:{}",
            doc.get("rc")
                .map(eu::py_str)
                .unwrap_or_else(|| "missing".into())
        ));
    }
    let stdout_sha = doc
        .get("stdout_sha256")
        .and_then(Json::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .or_else(|| object_field(&doc, "stdout").and_then(|o| hex_field(o, "sha256")));
    let stderr_sha = doc
        .get("stderr_sha256")
        .and_then(Json::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .or_else(|| object_field(&doc, "stderr").and_then(|o| hex_field(o, "sha256")));
    let Some(stdout_sha) = stdout_sha.filter(|s| is_hex64(s.as_str())) else {
        return Err("stdout-digest-missing-or-malformed".into());
    };
    let Some(stderr_sha) = stderr_sha.filter(|s| is_hex64(s.as_str())) else {
        return Err("stderr-digest-missing-or-malformed".into());
    };
    if let Some(judge) = object_field(&doc, "judge") {
        if let Some(content) = judge.get("content").and_then(Json::as_str) {
            if content.trim() != "OK" {
                return Err(format!("judge-content-not-ok:{}", content.trim()));
            }
        }
        if let Some(path) = judge.get("path").and_then(Json::as_str) {
            let judge_path = if Path::new(path).is_absolute() {
                PathBuf::from(path)
            } else {
                root.join(path)
            };
            if judge_path.is_file() {
                let content =
                    read_text(&judge_path).map_err(|e| format!("judge-readable-error:{e}"))?;
                if content.trim() != "OK" {
                    return Err(format!("judge-file-not-ok:{}", content.trim()));
                }
            }
        }
    }
    let verdict = doc.get_str("verdict").unwrap_or("").trim();
    if verdict != "OK" {
        return Err(format!("verdict-not-ok:{}", verdict));
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------
// Construction record (`tekmerion.construction-record/1`)
// ---------------------------------------------------------------------------

pub struct ConstructionInputs<'a> {
    pub task: &'a str,
    pub arch: &'a str,
    pub theorem: &'a str,
    pub object_rel: &'a str,
    pub object_sha: &'a str,
    pub statement_source: &'a str,
    pub statement_file_sha: &'a str,
    pub expected_conclusion_sha: &'a str,
    pub answer_sha: &'a str,
    pub answer_bytes: i64,
    pub solver_label: &'a str,
    pub receipt_rel: &'a str,
}

/// Build the construction record for an emitter-produced admission candidate.
/// The record is deterministic given the repository evidence files.
pub fn build_construction_record(
    root: &Path,
    inputs: &ConstructionInputs<'_>,
) -> Result<Json, String> {
    let decision_0042_sha = file_sha256(&root.join(DECISION_0042_REL))?;
    let decision_0043_sha = file_sha256(&root.join(DECISION_0043_REL))?;
    let frozen_sha = file_sha256(&root.join("research/sealed/frozen.json"))?;
    let regression_receipt = "research/receipts/t11_138_admission_and_p384_regression.md";
    let regression_sha = file_sha256(&root.join(regression_receipt))?;
    let construction_receipt_sha = file_sha256(&root.join(inputs.receipt_rel))?;
    let object_abs = root.join(inputs.object_rel);
    let object_sha = file_sha256(&object_abs)?;
    if object_sha != inputs.object_sha {
        return Err(format!(
            "construction-record:object-sha256-mismatch:recorded={}:live={object_sha}",
            inputs.object_sha
        ));
    }
    let evidence = Json::array(vec![
        Json::object([
            ("kind", Json::Str("receipt".into())),
            ("path", Json::Str(DECISION_0042_REL.into())),
            ("sha256", Json::Str(decision_0042_sha)),
            (
                "role",
                Json::Str(
                    "owner ruling: locked proof tree not consulted, non-measured text provenance"
                        .into(),
                ),
            ),
        ]),
        Json::object([
            ("kind", Json::Str("receipt".into())),
            ("path", Json::Str(DECISION_0043_REL.into())),
            ("sha256", Json::Str(decision_0043_sha)),
            (
                "role",
                Json::Str("owner ruling: isolated official evaluator as external judge".into()),
            ),
        ]),
        Json::object([
            ("kind", Json::Str("receipt".into())),
            ("path", Json::Str(regression_receipt.into())),
            ("sha256", Json::Str(regression_sha)),
            (
                "role",
                Json::Str(
                    "T11.138 sanctioned admission checks and fresh kernel CheckedVerdict evidence"
                        .into(),
                ),
            ),
        ]),
        Json::object([
            ("kind", Json::Str("receipt".into())),
            ("path", Json::Str(inputs.receipt_rel.into())),
            ("sha256", Json::Str(construction_receipt_sha)),
            (
                "role",
                Json::Str(
                    "sanctioned admission lifecycle receipt that produced this construction record"
                        .into(),
                ),
            ),
        ]),
        Json::object([
            ("kind", Json::Str("artifact".into())),
            ("path", Json::Str(inputs.object_rel.into())),
            ("sha256", Json::Str(object_sha)),
            (
                "role",
                Json::Str("compiled object bytes checked by the sealed kernel capture".into()),
            ),
        ]),
        Json::object([
            ("kind", Json::Str("other".into())),
            ("path", Json::Str("research/sealed/frozen.json".into())),
            ("sha256", Json::Str(frozen_sha)),
            (
                "role",
                Json::Str("frozen release emitter and kernel descriptor".into()),
            ),
        ]),
    ]);
    let chosen_at = date_from_mtime(&root.join(DECISION_0042_REL), "2026-12-26");
    let premise0 = "P0: the answer is emitted by the frozen release emitter from the compiled object ELF .text and the benchmark specification query".to_string();
    let premise1 = "P1: the sealed capture adjudicates the emitted answer in the approved no-prefix kernel environment with the target upstream proof unreachable and unread".to_string();
    let terminal0 = "T0: the assembled answer closes the located theorem with hyp=0, frees=0 and foundational axiom mask [1,2,3]".to_string();
    let items = Json::array(vec![
        Json::object([
            ("id", Json::Str("P0".into())),
            ("kind", Json::Str("premise".into())),
            ("index", Json::Int(0)),
            ("choice", Json::Str(premise0.clone())),
            ("state", Json::Str("derived".into())),
            (
                "evidence",
                Json::Str(
                    "decoded from the object and specification query; emitted answer bytes".into(),
                ),
            ),
        ]),
        Json::object([
            ("id", Json::Str("P1".into())),
            ("kind", Json::Str("premise".into())),
            ("index", Json::Int(1)),
            ("choice", Json::Str(premise1.clone())),
            ("state", Json::Str("derived".into())),
            (
                "evidence",
                Json::Str(
                    "sealed capture manifest records upstream_proof unreachable=no read=no".into(),
                ),
            ),
        ]),
        Json::object([
            ("id", Json::Str("T0".into())),
            ("kind", Json::Str("terminal_stitch_fact".into())),
            ("index", Json::Int(0)),
            ("choice", Json::Str(terminal0.clone())),
            ("state", Json::Str("derived".into())),
            (
                "evidence",
                Json::Str("fresh sealed kernel CheckedVerdict hyp=0 frees=0 mask=[1,2,3]".into()),
            ),
        ]),
    ]);
    Ok(Json::object([
        ("schema", Json::Str("tekmerion.construction-record/1".into())),
        ("task", Json::Str(inputs.task.into())),
        ("method", Json::Str("emitter".into())),
        ("independently_constructed", Json::Bool(false)),
        ("emitter_reproduces", Json::Bool(true)),
        (
            "object",
            Json::object([
                ("path", Json::Str(inputs.object_rel.into())),
                ("sha256", Json::Str(inputs.object_sha.into())),
            ]),
        ),
        (
            "statement",
            Json::object([
                ("source", Json::Str(inputs.statement_source.into())),
                ("frozen_sha256", Json::Str(inputs.statement_file_sha.into())),
                (
                    "expected_conclusion_sha256",
                    Json::Str(inputs.expected_conclusion_sha.into()),
                ),
            ]),
        ),
        (
            "certificate",
            Json::object([
                ("answer_sha256", Json::Str(inputs.answer_sha.into())),
                (
                    "answer_source",
                    Json::Str(format!(
                        "the frozen-emitter answer research/axis-a/observations/{}/answer.fed (sha256 {}, {} bytes), sealed by the kernel CheckedVerdict issued through the sanctioned admission capture",
                        observation_slug(inputs.task), inputs.answer_sha, inputs.answer_bytes
                    )),
                ),
                (
                    "conclusion_sha256",
                    Json::Str(inputs.expected_conclusion_sha.into()),
                ),
            ]),
        ),
        (
            "sealed_verdict",
            Json::object([
                ("theorem", Json::Str(inputs.theorem.into())),
                ("status", Json::Str("CHECKED".into())),
                ("hyp", Json::Int(0)),
                ("frees", Json::Int(0)),
                (
                    "axiom_mask",
                    Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]),
                ),
                ("answer_sha256", Json::Str(inputs.answer_sha.into())),
                (
                    "conclusion_sha256",
                    Json::Str(inputs.expected_conclusion_sha.into()),
                ),
                ("object_sha256", Json::Str(inputs.object_sha.into())),
                ("source", Json::Str(inputs.receipt_rel.into())),
                ("kernel_rc", Json::Int(0)),
                ("adjudicator_rc", Json::Int(0)),
            ]),
        ),
        (
            "answer_binding",
            Json::object([
                ("harness_answer_sha256", Json::Str(inputs.answer_sha.into())),
                (
                    "sealed_verdict_answer_sha256",
                    Json::Str(inputs.answer_sha.into()),
                ),
                (
                    "emitter_answer_sha256",
                    Json::Str(inputs.answer_sha.into()),
                ),
                ("differ", Json::Bool(false)),
                ("binds", Json::Str("sealed_verdict_answer_sha256".into())),
                (
                    "note",
                    Json::Str("The frozen-emitter answer, the sealed capture answer and the admission certificate are the same bytes.".into()),
                ),
            ]),
        ),
        ("evidence", evidence),
        (
            "hand_choices",
            Json::object([
                ("count", Json::Int(0)),
                (
                    "summary",
                    Json::Str(
                        "The frozen release emitter constructs the answer from the compiled object and the specification query; no routine-specific hand-authored premise is supplied and no human proof was consulted.".into(),
                    ),
                ),
                (
                    "premises",
                    Json::array([Json::Str(premise0), Json::Str(premise1)]),
                ),
                ("terminal_stitch_facts", Json::array([Json::Str(terminal0)])),
                (
                    "chosen_by",
                    Json::object([(
                        "as_recorded",
                        Json::Str("autonomous frozen release emitter route; the sanctioned admission capture records hand_choice_count=0".into()),
                    )]),
                ),
                ("chosen_at", Json::Str(chosen_at)),
                ("items", items),
                ("still_hand_supplied", Json::Int(0)),
                ("manual_switch_hand_choices", Json::Int(0)),
                (
                    "routine_specific_hand_authored_texts",
                    Json::Int(0),
                ),
                ("hand_authored_texts", Json::array(Vec::new())),
            ]),
        ),
        (
            "claims",
            Json::object([
                ("independently_constructed", Json::Bool(false)),
                ("emitter_reproduced", Json::Bool(true)),
                (
                    "statement",
                    Json::Str(format!(
                        "specification-derived expected conclusion digest {} from {}",
                        inputs.expected_conclusion_sha, inputs.statement_source
                    )),
                ),
            ]),
        ),
        ("human_proof_consulted", Json::Str("no".into())),
        ("solver_label", Json::Str(inputs.solver_label.into())),
    ]))
}

pub fn validate_construction_record(root: &Path, record: &Json, record_path: &Path) -> Vec<String> {
    let ctx = eu::EvidenceContext::new(root.to_path_buf());
    evidence_construction::validate_construction_record(&ctx, record, record_path)
}

// ---------------------------------------------------------------------------
// Bound observation builder and strict recomputation (locked semantics aware)
// ---------------------------------------------------------------------------

pub fn observation_slug(task: &str) -> String {
    task.replacen('.', "__", 2)
}

fn entry_from_path(
    actual: &Path,
    recorded_rel: &str,
    extra: &[(&str, Json)],
) -> Result<Json, String> {
    let meta = fs::metadata(actual)
        .map_err(|error| format!("cannot stat {}: {error}", actual.display()))?;
    let sha = sha256::hex_file(actual).map_err(|error| format!("{}: {error}", actual.display()))?;
    let mut map: BTreeMap<String, Json> = BTreeMap::new();
    map.insert("path".into(), Json::Str(recorded_rel.to_string()));
    map.insert("bytes".into(), Json::Int(meta.len() as i64));
    map.insert("sha256".into(), Json::Str(sha));
    map.insert("present".into(), Json::Bool(true));
    for (key, value) in extra {
        map.insert((*key).to_string(), value.clone());
    }
    Ok(Json::Obj(map))
}

fn entry_from_bytes(recorded_rel: &str, bytes: &[u8], sha: &str, extra: &[(&str, Json)]) -> Json {
    let mut map: BTreeMap<String, Json> = BTreeMap::new();
    map.insert("path".into(), Json::Str(recorded_rel.to_string()));
    map.insert("bytes".into(), Json::Int(bytes.len() as i64));
    map.insert("sha256".into(), Json::Str(sha.to_string()));
    map.insert("present".into(), Json::Bool(true));
    for (key, value) in extra {
        map.insert((*key).to_string(), value.clone());
    }
    Json::Obj(map)
}

pub struct ObservationBuildInput<'a> {
    pub root: &'a Path,
    pub task: &'a str,
    pub arch: &'a str,
    pub capture_workdir: &'a Path,
    pub capture_log_path: &'a Path,
    pub capture_log_text: &'a str,
    pub object_actual: &'a Path,
    pub object_rel: &'a str,
    pub object_sha: &'a str,
    pub statement_actual: &'a Path,
    pub statement_file_sha: &'a str,
    pub expected_statement_sha: &'a str,
    pub statement_source: &'a str,
    pub answer_actual: &'a Path,
    pub answer_sha: &'a str,
    pub adjudicator_actual: &'a Path,
    pub semantics: &'a SemanticsDerivation,
    pub exposure: &'a str,
    pub audit_answer_sha: &'a str,
    pub emission_path: &'a str,
    pub cap: &'a str,
    pub timeout_s: i64,
    pub expected: &'a BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone)]
pub struct ObservationValidation {
    pub problems: Vec<String>,
    pub components: Json,
    pub proof_key: String,
    pub construction_key: String,
    pub observation_key: String,
    pub observation_sha256: String,
    pub transcript_sha256: String,
    pub verdict_sha256: String,
    pub engine_sha: String,
    pub kernel_sha: String,
    pub configuration_sha: String,
    pub engine_freeze_match: Json,
}

impl ObservationValidation {
    fn empty() -> Self {
        ObservationValidation {
            problems: Vec::new(),
            components: Json::object(Vec::<(String, Json)>::new()),
            proof_key: String::new(),
            construction_key: String::new(),
            observation_key: String::new(),
            observation_sha256: String::new(),
            transcript_sha256: String::new(),
            verdict_sha256: String::new(),
            engine_sha: String::new(),
            kernel_sha: String::new(),
            configuration_sha: String::new(),
            engine_freeze_match: Json::Null,
        }
    }
}

pub struct BuiltObservation {
    pub document: Json,
    pub files: Vec<(String, Vec<u8>)>,
    pub observation_dir_rel: String,
    pub validation: ObservationValidation,
}

fn validate_observation_record(
    root: &Path,
    record: &Json,
    staged_files: &BTreeMap<String, Vec<u8>>,
    expected: &BTreeMap<String, BTreeMap<String, String>>,
    semantics: Option<&SemanticsDerivation>,
    self_containment_paths: Option<(&Path, &Path)>,
) -> ObservationValidation {
    let mut out = ObservationValidation::empty();
    let mut problems: Vec<String> = Vec::new();
    macro_rules! check {
        ($cond:expr, $msg:expr $(,)?) => {
            if !($cond) {
                problems.push(($msg).to_string());
            }
        };
    }
    if !matches!(record, Json::Obj(_)) {
        out.problems = vec!["record:not-an-object".into()];
        return out;
    }
    check!(
        record.get_str("schema") == Some(bound_observation::BOUND_OBSERVATION_SCHEMA),
        format!("schema:{}", record.get_str("schema").unwrap_or(""))
    );
    let task = record.get_str("task").unwrap_or("").to_string();
    let arch = record.get_str("arch").unwrap_or("").to_string();
    check!(!task.is_empty(), "task:missing");
    check!(arch == "arm" || arch == "x86", format!("arch:{arch}"));
    let exposure = record.get("exposure").and_then(Json::as_str);
    let exposure_issue = evidence_bound::exposure_problem(record, false);
    if !exposure_issue.is_empty() {
        problems.push(exposure_issue);
    }
    let identity_issue = evidence_bound::identity_exposure_problem(record, exposure);
    if !identity_issue.is_empty() {
        problems.push(identity_issue);
    }
    let read_asset = |rel_path: &str| -> Result<Vec<u8>, String> {
        if let Some(bytes) = staged_files.get(rel_path) {
            return Ok(bytes.clone());
        }
        fs::read(root.join(rel_path)).map_err(|error| format!("{rel_path}: {error}"))
    };
    let asset_sha = |rel_path: &str| -> Result<(Vec<u8>, String), String> {
        let bytes = read_asset(rel_path)?;
        let sha = sha256::hex(&bytes);
        Ok((bytes, sha))
    };
    // artifact
    let artifact = record.get("artifact").cloned().unwrap_or(Json::Null);
    let artifact_sha = hex_field(&artifact, "sha256").unwrap_or_default();
    let artifact_path = string_field(&artifact, "path");
    match asset_sha(&artifact_path) {
        Ok((bytes, actual)) => {
            if actual != artifact_sha {
                problems.push(format!(
                    "artifact:sha256-mismatch:recorded={artifact_sha}:actual={actual}"
                ));
            }
            if artifact.get_i64("bytes") != Some(bytes.len() as i64) {
                problems.push("artifact:bytes-mismatch".into());
            }
        }
        Err(error) => problems.push(format!("artifact:bytes-unavailable:{error}")),
    }
    // statement
    let statement = record.get("statement").cloned().unwrap_or(Json::Null);
    let statement_path = string_field(&statement, "path");
    let statement_file_sha = hex_field(&statement, "file_sha256").unwrap_or_default();
    match asset_sha(&statement_path) {
        Ok((bytes, actual)) => {
            if actual != statement_file_sha {
                problems.push(format!(
                    "statement-file:sha256-mismatch:recorded={statement_file_sha}:actual={actual}"
                ));
            }
            if statement.get_i64("bytes") != Some(bytes.len() as i64) {
                problems.push("statement-file:bytes-mismatch".into());
            }
        }
        Err(error) => problems.push(format!("statement-file:bytes-unavailable:{error}")),
    }
    let expected_row = expected.get(&task);
    let expected_sha = expected_row
        .and_then(|row| row.get("expected_statement_sha256"))
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if !is_hex64(&expected_sha) {
        problems.push("statement:no-expected-digest-for-task".into());
    }
    if hex_field(&statement, "expected_statement_sha256").as_deref() != Some(expected_sha.as_str())
    {
        problems.push("statement:expected-digest-mismatch".into());
    }
    // certificate
    let certificate = record.get("certificate").cloned().unwrap_or(Json::Null);
    let certificate_path = string_field(&certificate, "path");
    let certificate_sha = hex_field(&certificate, "sha256").unwrap_or_default();
    match asset_sha(&certificate_path) {
        Ok((bytes, actual)) => {
            if actual != certificate_sha {
                problems.push(format!(
                    "certificate:sha256-mismatch:recorded={certificate_sha}:actual={actual}"
                ));
            }
            if certificate.get_i64("bytes") != Some(bytes.len() as i64) {
                problems.push("certificate:bytes-mismatch".into());
            }
        }
        Err(error) => problems.push(format!("certificate:bytes-unavailable:{error}")),
    }
    // self-containment (decision 0016)
    match self_containment_paths {
        Some((answer, query)) => match crate::tools::answer_self_containment::check_answer_files(
            root, &task, answer, query,
        ) {
            Ok((scanner_problems, scanned)) => {
                for problem in scanner_problems {
                    problems.push(format!("self_containment:{problem}"));
                }
                if scanned.get_str("status") != Some("self_contained") {
                    problems.push(format!(
                        "self_containment:status={}",
                        scanned.get_str("status").unwrap_or("unknown")
                    ));
                }
            }
            Err(errors) => {
                for error in errors {
                    problems.push(format!("self_containment:{error}"));
                }
            }
        },
        None => {
            let ctx = eu::EvidenceContext::new(root.to_path_buf());
            for problem in evidence_bound::answer_self_containment_problems(&ctx, record) {
                problems.push(problem);
            }
        }
    }
    let strict_gate = crate::tools::self_containment_status::strict_gate_problem(&task, root);
    if !strict_gate.is_empty() {
        problems.push(strict_gate);
    }
    // semantics model
    let semantics_obj = record.get("semantics").cloned().unwrap_or(Json::Null);
    let semantics_path = string_field(&semantics_obj, "path");
    let semantics_sha = hex_field(&semantics_obj, "sha256").unwrap_or_default();
    let expected_semantics_rel = metrics::SEMANTICS_FILE
        .iter()
        .find(|(name, _)| *name == arch)
        .map(|(_, rel_path)| *rel_path)
        .unwrap_or("");
    if !semantics_path.ends_with(expected_semantics_rel) || expected_semantics_rel.is_empty() {
        problems.push(format!("semantics:wrong-model:{semantics_path}"));
    }
    if let Some(derived) = semantics {
        if semantics_sha != derived.sha256 {
            problems.push(format!(
                "semantics:recorded-digest-mismatch:recorded={semantics_sha}:derived={}",
                derived.sha256
            ));
        }
        if semantics_obj.get_i64("bytes") != Some(derived.bytes) {
            problems.push("semantics:recorded-bytes-mismatch".into());
        }
        match record.get("semantics_derivation") {
            Some(recorded) if recorded == &derived.derivation => {}
            Some(_) => problems.push("semantics:derivation-evidence-mismatch".into()),
            None => problems.push("semantics:derivation-evidence-missing".into()),
        }
    } else if !is_hex64(&semantics_sha) {
        problems.push("semantics:digest-malformed".into());
    }
    // dependencies
    let dependencies = record.get("dependencies").cloned().unwrap_or(Json::Null);
    let mask_ok = dependencies
        .get("axiom_mask_ids")
        .and_then(Json::as_array)
        .map(|items| {
            items.len() == 3
                && items
                    .iter()
                    .zip([1i64, 2, 3])
                    .all(|(item, want)| item.as_i64() == Some(want))
        })
        .unwrap_or(false);
    check!(mask_ok, "dependencies:mask-not-foundational");
    check!(
        dependencies.get_i64("nhyps") == Some(0),
        "dependencies:nhyps-nonzero",
    );
    check!(
        dependencies.get_i64("nfrees") == Some(0),
        "dependencies:nfrees-nonzero",
    );
    let dependencies_sha = evidence_keys::foundational_dependency_digest();
    if hex_field(&dependencies, "sha256").as_deref() != Some(dependencies_sha.as_str()) {
        problems.push("dependencies:digest-mismatch".into());
    }
    // target manifest
    let target_manifest = record.get("target_manifest").cloned().unwrap_or(Json::Null);
    let target_path = string_field(&target_manifest, "path");
    let target_sha = hex_field(&target_manifest, "sha256").unwrap_or_default();
    let frozen_path = root.join("research/sealed/frozen.json");
    let frozen_doc = fs::read(&frozen_path)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok());
    match asset_sha(&target_path) {
        Ok((_bytes, actual)) => {
            if actual != target_sha {
                problems.push(format!(
                    "target-manifest:sha256-mismatch:recorded={target_sha}:actual={actual}"
                ));
            }
            if let Some(frozen) = &frozen_doc {
                let frozen_manifest = string_field(frozen, "manifest_sha256").to_ascii_lowercase();
                if frozen_manifest != actual {
                    problems.push(format!("target-manifest:disagrees-with-freeze:recorded={actual}:frozen={frozen_manifest}"));
                }
            }
        }
        Err(error) => problems.push(format!("target-manifest:bytes-unavailable:{error}")),
    }
    // engine and freeze match
    let engine = record.get("engine").cloned().unwrap_or(Json::Null);
    let engine_doc = engine.get("doc").cloned().unwrap_or(Json::Null);
    let mut freeze_recorded = Json::Null;
    let mut freeze_current = Json::Null;
    let mut cargo_lock_match = false;
    let mut closure_match = false;
    if !matches!(engine_doc, Json::Obj(_)) {
        problems.push("engine:doc-unreadable".into());
    } else {
        for (index, entry) in eu::json_array(engine_doc.get("engine_binaries"))
            .iter()
            .enumerate()
        {
            let complete = matches!(entry, Json::Obj(_))
                && ["path", "bytes", "sha256", "present"]
                    .iter()
                    .all(|field| entry.get(field).is_some());
            if !complete {
                problems.push(format!("engine.binaries[{index}]:incomplete-record"));
                continue;
            }
            let recorded = hex_field(entry, "sha256").unwrap_or_default();
            let rel_path = string_field(entry, "path");
            if entry.get("present").and_then(Json::as_bool) != Some(true) {
                problems.push(format!("engine.binaries[{index}]:recorded-absent"));
                continue;
            }
            match asset_sha(&rel_path) {
                Ok((_bytes, actual)) if actual == recorded => {}
                Ok((_bytes, actual)) => problems.push(format!(
                    "engine.binaries[{index}]:sha256-mismatch:recorded={recorded}:actual={actual}"
                )),
                Err(_) => {}
            }
        }
        let lock_entry = engine_doc.get("cargo_lock").cloned().unwrap_or(Json::Null);
        let recorded_lock = hex_field(&lock_entry, "sha256").unwrap_or_default();
        let lock_path = string_field(&lock_entry, "path");
        if !is_hex64(&recorded_lock) {
            problems.push("engine.cargo_lock:digest-unrecorded".into());
        }
        if let Ok((_bytes, actual)) = asset_sha(&lock_path) {
            if actual != recorded_lock {
                problems.push(format!(
                    "engine.cargo_lock:sha256-mismatch:recorded={recorded_lock}:actual={actual}"
                ));
            }
        }
        let recorded_closure = engine_doc
            .get("dependency_closure")
            .cloned()
            .unwrap_or(Json::Null);
        if let Some(frozen) = &frozen_doc {
            let frozen_lock = frozen
                .get("cargo_lock")
                .and_then(|v| v.get("sha256"))
                .and_then(Json::as_str)
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let frozen_closure = frozen
                .get("dependency_closure")
                .cloned()
                .unwrap_or(Json::Null);
            cargo_lock_match = !recorded_lock.is_empty() && recorded_lock == frozen_lock;
            closure_match =
                matches!(recorded_closure, Json::Arr(_)) && recorded_closure == frozen_closure;
            if !cargo_lock_match {
                problems.push(format!("engine.cargo_lock:disagrees-with-freeze:recorded={recorded_lock}:frozen={frozen_lock}"));
            }
            if !closure_match {
                problems.push("engine.dependency_closure:disagrees-with-freeze".into());
            }
        }
        freeze_recorded = lock_entry;
        freeze_current = frozen_doc
            .as_ref()
            .and_then(|f| f.get("cargo_lock").cloned())
            .unwrap_or(Json::Null);
    }
    let engine_identity =
        current_evidence::engine_identity_from_doc(&engine_doc).unwrap_or_default();
    let recorded_engine = hex_field(&engine, "identity_sha256").unwrap_or_default();
    if engine_identity.is_empty() || engine_identity != recorded_engine {
        problems.push(format!(
            "engine:identity-mismatch:recorded={recorded_engine}:recomputed={engine_identity}"
        ));
    }
    // kernel
    let kernel = record.get("kernel").cloned().unwrap_or(Json::Null);
    let kernel_doc = kernel.get("doc").cloned().unwrap_or(Json::Null);
    if !matches!(kernel_doc, Json::Obj(_)) {
        problems.push("kernel:doc-unreadable".into());
    } else {
        let hol = kernel_doc.get("hol").cloned().unwrap_or(Json::Null);
        let mut entries: Vec<Json> = Vec::new();
        if let Some(entry) = hol.get("entry_point") {
            entries.push(entry.clone());
        }
        entries.extend(eu::json_array(hol.get("library")));
        entries.extend(eu::json_array(kernel_doc.get("kernel_library")));
        for (index, entry) in entries.iter().enumerate() {
            let complete = matches!(entry, Json::Obj(_))
                && ["path", "bytes", "sha256", "present"]
                    .iter()
                    .all(|field| entry.get(field).is_some());
            if !complete {
                problems.push(format!("kernel.entry[{index}]:incomplete-record"));
                continue;
            }
            let recorded = hex_field(entry, "sha256").unwrap_or_default();
            let rel_path = string_field(entry, "path");
            match asset_sha(&rel_path) {
                Ok((_bytes, actual)) if actual == recorded => {}
                Ok((_bytes, actual)) => problems.push(format!(
                    "kernel.entry[{index}]:sha256-mismatch:recorded={recorded}:actual={actual}"
                )),
                Err(error) => {
                    problems.push(format!("kernel.entry[{index}]:bytes-unavailable:{error}"))
                }
            }
        }
    }
    let kernel_identity =
        current_evidence::kernel_identity_from_doc(&kernel_doc).unwrap_or_default();
    let recorded_kernel = hex_field(&kernel, "identity_sha256").unwrap_or_default();
    if kernel_identity.is_empty() || kernel_identity != recorded_kernel {
        problems.push(format!(
            "kernel:identity-mismatch:recorded={recorded_kernel}:recomputed={kernel_identity}"
        ));
    }
    // configuration
    let configuration_identity = evidence_keys::configuration_identity(record).unwrap_or_default();
    let recorded_configuration = record
        .get("configuration")
        .and_then(|c| c.get("sha256"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if configuration_identity.is_empty() || configuration_identity != recorded_configuration {
        problems.push(format!("configuration:identity-mismatch:recorded={recorded_configuration}:recomputed={configuration_identity}"));
    }
    // transcript
    let transcript = record.get("transcript").cloned().unwrap_or(Json::Null);
    let transcript_path = string_field(&transcript, "path");
    let mut transcript_sha = String::new();
    let mut transcript_text: Option<String> = None;
    match read_asset(&transcript_path) {
        Ok(raw0) => {
            let encoding = string_field(&transcript, "encoding");
            let raw = if encoding == "gzip" {
                match eu::gzip_decompress(&raw0) {
                    Ok(decoded) => decoded,
                    Err(error) => {
                        problems.push(format!("transcript:unreadable:{error}"));
                        Vec::new()
                    }
                }
            } else {
                raw0
            };
            if !raw.is_empty() {
                transcript_sha = sha256::hex(&raw);
                if transcript.get_i64("bytes") != Some(raw.len() as i64) {
                    problems.push("transcript:bytes-mismatch".into());
                }
                if hex_field(&transcript, "sha256").as_deref() != Some(transcript_sha.as_str()) {
                    problems.push("transcript:sha256-mismatch".into());
                }
                transcript_text = Some(String::from_utf8_lossy(&raw).to_string());
            }
        }
        Err(error) => problems.push(format!("transcript:bytes-unavailable:{error}")),
    }
    let verdict = record.get("verdict").cloned().unwrap_or(Json::Null);
    if let Some(text) = &transcript_text {
        match adj::parse_verdict_line(text) {
            None => problems.push("transcript:no-verdict-line".into()),
            Some(line) => {
                check!(
                    line.get_str("status") == Some("checked"),
                    "transcript:verdict-status-mismatch",
                );
                check!(
                    line.get_str("theorem") == task.rsplit('.').next(),
                    "transcript:verdict-theorem-mismatch",
                );
                check!(
                    line.get_str("conclusion_sha256")
                        .map(|s| s.trim().to_ascii_lowercase())
                        .as_deref()
                        == Some(expected_sha.as_str()),
                    "transcript:verdict-conclusion-mismatch",
                );
                check!(
                    line.get_str("object_sha256")
                        .map(|s| s.trim().to_ascii_lowercase())
                        .as_deref()
                        == Some(artifact_sha.as_str()),
                    "transcript:verdict-object-mismatch",
                );
                check!(line.get_str("hyp") == Some("0"), "transcript:verdict-hyp",);
                check!(
                    line.get_str("frees") == Some("0"),
                    "transcript:verdict-frees",
                );
                check!(
                    line.get_str("axiom_mask")
                        .map(|s| s.replace(' ', ""))
                        .as_deref()
                        == Some("1,2,3"),
                    "transcript:verdict-mask",
                );
            }
        }
    }
    check!(
        verdict.get_str("status") == Some("checked"),
        "verdict:not-checked",
    );
    let zero = |next: &Json| {
        next.get_i64("adjudicator_exit") == Some(0) && next.get_i64("kernel_exit") == Some(0)
    };
    if !zero(&verdict) {
        problems.push("verdict:nonzero-exit".into());
    }
    check!(verdict.get_i64("nhyps") == Some(0), "verdict:nhyps");
    check!(verdict.get_i64("nfrees") == Some(0), "verdict:nfrees",);
    let verdict_mask_ok = verdict
        .get("axiom_mask_ids")
        .and_then(Json::as_array)
        .map(|items| {
            items.len() == 3
                && items
                    .iter()
                    .zip([1i64, 2, 3])
                    .all(|(item, want)| item.as_i64() == Some(want))
        })
        .unwrap_or(false);
    check!(verdict_mask_ok, "verdict:axiom-mask");
    let verdict_sha = current_evidence::verdict_identity(&verdict).unwrap_or_default();
    if verdict_sha.is_empty()
        || hex_field(&verdict, "sha256").as_deref() != Some(verdict_sha.as_str())
    {
        problems.push("verdict:digest-mismatch".into());
    }
    // adjudication event
    let adjudication = record.get("adjudication").cloned().unwrap_or(Json::Null);
    let adjudication_path = string_field(&adjudication, "path");
    match read_asset(&adjudication_path) {
        Ok(raw0) => {
            let raw = if string_field(&adjudication, "encoding") == "gzip" {
                eu::gzip_decompress(&raw0).unwrap_or_default()
            } else {
                raw0
            };
            let actual_sha = sha256::hex(&raw);
            if adjudication.get_i64("bytes") != Some(raw.len() as i64) {
                problems.push("adjudication:bytes-mismatch".into());
            }
            if hex_field(&adjudication, "sha256").as_deref() != Some(actual_sha.as_str()) {
                problems.push("adjudication:sha256-mismatch".into());
            }
            let text = String::from_utf8_lossy(&raw).to_string();
            match adj::parse_adjudication_event(&text) {
                None => problems.push("adjudication:no-checked-verdict-line".into()),
                Some(parsed) => {
                    let checks = [
                        (
                            "answer_sha256",
                            parsed.get("answer_sha256"),
                            certificate_sha.clone(),
                        ),
                        (
                            "answer_fed_sha256",
                            parsed.get("manifest_answer_fed_sha256"),
                            certificate_sha.clone(),
                        ),
                        (
                            "conclusion_sha256",
                            parsed.get("conclusion_sha256"),
                            expected_sha.clone(),
                        ),
                        (
                            "object_sha256",
                            parsed.get("object_sha256"),
                            artifact_sha.clone(),
                        ),
                        (
                            "expected_statement_sha256",
                            parsed.get("manifest_expected_statement_sha256"),
                            expected_sha.clone(),
                        ),
                        (
                            "expected_object_sha256",
                            parsed.get("manifest_expected_object_sha256"),
                            artifact_sha.clone(),
                        ),
                        (
                            "statement_file_sha256",
                            parsed.get("manifest_statement_sha256"),
                            statement_file_sha.clone(),
                        ),
                        ("task", parsed.get("manifest_task"), task.clone()),
                        ("source", parsed.get("source"), task.clone()),
                        (
                            "adjudicator_sha256",
                            parsed.get("manifest_adjudicator_sha256"),
                            adj::record_adjudicator_sha(record),
                        ),
                    ];
                    for (label, got, want) in checks {
                        let got_text = got
                            .and_then(Json::as_str)
                            .unwrap_or("")
                            .trim()
                            .to_ascii_lowercase();
                        if got_text != want.trim().to_ascii_lowercase() {
                            problems.push(format!("adjudication:{label}-mismatch"));
                        }
                    }
                    let hyp = parsed.get("hyp").and_then(Json::as_str).unwrap_or("");
                    let frees = parsed.get("frees").and_then(Json::as_str).unwrap_or("");
                    let mask: String = parsed
                        .get("axiom_mask")
                        .and_then(Json::as_str)
                        .unwrap_or("")
                        .chars()
                        .filter(|c| !c.is_whitespace())
                        .collect();
                    if hyp != "0" || frees != "0" || mask != "1,2,3" {
                        problems.push("adjudication:not-closed".into());
                    }
                    if parsed.get("kernel_exit").and_then(Json::as_i64) != Some(0)
                        || parsed.get("adjudicator_exit").and_then(Json::as_i64) != Some(0)
                    {
                        problems.push("adjudication:nonzero-exit".into());
                    }
                }
            }
        }
        Err(error) => problems.push(format!("adjudication:bytes-unavailable:{error}")),
    }
    // observation identity
    let observation = record.get("observation").cloned().unwrap_or(Json::Null);
    let observation_sha = current_evidence::observation_identity(&observation).unwrap_or_default();
    if observation_sha.is_empty()
        || hex_field(&observation, "sha256").as_deref() != Some(observation_sha.as_str())
    {
        problems.push("observation:digest-mismatch".into());
    }
    // components and keys
    let mut components: BTreeMap<String, Json> = BTreeMap::new();
    let put = |map: &mut BTreeMap<String, Json>, key: &str, value: String| {
        map.insert(
            key.to_string(),
            if value.is_empty() {
                Json::Null
            } else {
                Json::Str(value)
            },
        );
    };
    put(&mut components, "artifact", artifact_sha.clone());
    put(&mut components, "statement", expected_sha.clone());
    put(&mut components, "certificate", certificate_sha.clone());
    put(&mut components, "semantics", semantics_sha.clone());
    put(&mut components, "dependencies", dependencies_sha.clone());
    put(&mut components, "target_manifest", target_sha.clone());
    put(&mut components, "engine", engine_identity.clone());
    put(&mut components, "kernel", kernel_identity.clone());
    put(
        &mut components,
        "configuration",
        configuration_identity.clone(),
    );
    put(&mut components, "transcript_sha256", transcript_sha.clone());
    put(&mut components, "verdict", verdict_sha.clone());
    put(
        &mut components,
        "observation_sha256",
        observation_sha.clone(),
    );
    let mut components_json = Json::Obj(components.clone());
    let (proof_key, proof_reason) = evidence_keys::compute_evidence_key(&components_json, None);
    if !is_hex64(&proof_key) {
        problems.push(format!("K_proof:unavailable:{proof_reason}"));
    }
    components.insert("proof_key".into(), Json::Str(proof_key.clone()));
    components_json = Json::Obj(components.clone());
    let (construction_key, construction_reason) =
        evidence_keys::compute_construction_key(&components_json, None);
    if !is_hex64(&construction_key) {
        problems.push(format!("K_construction:unavailable:{construction_reason}"));
    }
    components.insert(
        "construction_key".into(),
        Json::Str(construction_key.clone()),
    );
    components_json = Json::Obj(components.clone());
    let (observation_key, observation_reason) =
        evidence_keys::compute_observation_key(&components_json, None);
    if !is_hex64(&observation_key) {
        problems.push(format!("K_observation:unavailable:{observation_reason}"));
    }
    let keys = record.get("keys").cloned().unwrap_or(Json::Null);
    if hex_field(&keys, "K_proof").as_deref() != Some(proof_key.as_str()) {
        problems.push("K_proof:mismatch".into());
    }
    if hex_field(&keys, "K_construction").as_deref() != Some(construction_key.as_str()) {
        problems.push("K_construction:mismatch".into());
    }
    if hex_field(&keys, "K_observation").as_deref() != Some(observation_key.as_str()) {
        problems.push("K_observation:mismatch".into());
    }
    let freeze_match = Json::object([
        (
            "value",
            Json::Str(
                if cargo_lock_match && closure_match {
                    "yes"
                } else {
                    "no"
                }
                .into(),
            ),
        ),
        (
            "recorded_cargo_lock_sha256",
            freeze_recorded.get("sha256").cloned().unwrap_or(Json::Null),
        ),
        (
            "current_cargo_lock_sha256",
            freeze_current.get("sha256").cloned().unwrap_or(Json::Null),
        ),
        ("cargo_lock_match", Json::Bool(cargo_lock_match)),
        ("dependency_closure_match", Json::Bool(closure_match)),
    ]);
    out.problems = problems;
    out.components = Json::Obj(components);
    out.proof_key = proof_key;
    out.construction_key = construction_key;
    out.observation_key = observation_key;
    out.observation_sha256 = observation_sha;
    out.transcript_sha256 = transcript_sha;
    out.verdict_sha256 = verdict_sha;
    out.engine_sha = engine_identity;
    out.kernel_sha = kernel_identity;
    out.configuration_sha = configuration_identity;
    out.engine_freeze_match = freeze_match;
    out
}

/// Build one self-contained `bound-observation/v1` document (and the files it
/// binds) from the fresh sealed capture.  The locked semantics model digest is
/// the recorded derivation supplied by the caller.
pub fn build_observation(input: &ObservationBuildInput<'_>) -> Result<BuiltObservation, String> {
    let root = input.root;
    let task = input.task;
    let arch = input.arch;
    let slug = observation_slug(task);
    let obs_dir_rel = format!("research/axis-a/observations/{slug}");
    let capture_manifest_path = input.capture_workdir.join("manifest.txt");
    let manifest_bytes = fs::read(&capture_manifest_path)
        .map_err(|error| format!("capture manifest unreadable: {error}"))?;
    let manifest_text = String::from_utf8(manifest_bytes.clone())
        .map_err(|_| "capture manifest is not UTF-8".to_string())?;
    let manifest = parse_manifest_text(&manifest_text);
    if manifest.get("task").map(String::as_str) != Some(task) {
        return Err("capture manifest task mismatch".into());
    }
    if manifest.get("arch").map(String::as_str) != Some(arch) {
        return Err("capture manifest arch mismatch".into());
    }
    let capture_log_bytes = input.capture_log_text.as_bytes().to_vec();
    let transcript_sha = sha256::hex(&capture_log_bytes);
    // Verify the actual bound files first.
    let object_bytes =
        fs::read(input.object_actual).map_err(|error| format!("object unreadable: {error}"))?;
    let object_actual_sha = sha256::hex(&object_bytes);
    if object_actual_sha != input.object_sha {
        return Err(format!(
            "object sha mismatch: {object_actual_sha} != {}",
            input.object_sha
        ));
    }
    let statement_bytes = fs::read(input.statement_actual)
        .map_err(|error| format!("statement unreadable: {error}"))?;
    let statement_actual_sha = sha256::hex(&statement_bytes);
    if statement_actual_sha != input.statement_file_sha {
        return Err(format!(
            "statement sha mismatch: {statement_actual_sha} != {}",
            input.statement_file_sha
        ));
    }
    let answer_bytes =
        fs::read(input.answer_actual).map_err(|error| format!("answer unreadable: {error}"))?;
    let answer_actual_sha = sha256::hex(&answer_bytes);
    if answer_actual_sha != input.answer_sha {
        return Err(format!(
            "answer sha mismatch: {answer_actual_sha} != {}",
            input.answer_sha
        ));
    }
    let adjudicator_sha = sha256::hex_file(input.adjudicator_actual)
        .map_err(|error| format!("adjudicator unreadable: {error}"))?;
    let frozen_path = root.join("research/sealed/frozen.json");
    let frozen_bytes =
        fs::read(&frozen_path).map_err(|error| format!("frozen descriptor unreadable: {error}"))?;
    let frozen = json::parse_exact(&frozen_bytes)
        .map_err(|error| format!("frozen descriptor invalid: {error}"))?;
    let targets_path = root.join("research/sealed/targets.json");
    let targets_entry = entry_from_path(
        &targets_path,
        "research/sealed/targets.json",
        &[("role", Json::Str("frozen-target-manifest".into()))],
    )?;
    let targets_sha = hex_field(&targets_entry, "sha256").unwrap_or_default();
    let frozen_target = string_field(&frozen, "manifest_sha256").to_ascii_lowercase();
    if targets_sha != frozen_target {
        return Err(format!(
            "target manifest sha {targets_sha} != frozen {frozen_target}"
        ));
    }
    // Assembled file list (future repo-relative paths -> bytes).
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    files.push((
        format!("{obs_dir_rel}/statement.txt"),
        statement_bytes.clone(),
    ));
    files.push((format!("{obs_dir_rel}/answer.fed"), answer_bytes.clone()));
    files.push((
        format!("{obs_dir_rel}/emitted.answer"),
        answer_bytes.clone(),
    ));
    let gz = eu::gzip_compress9(&capture_log_bytes)?;
    if eu::gzip_decompress(&gz)? != capture_log_bytes {
        return Err("capture log gzip round-trip changed bytes".into());
    }
    files.push((format!("{obs_dir_rel}/capture.log.gz"), gz));
    files.push((
        format!("{obs_dir_rel}/run/manifest.txt"),
        manifest_bytes.clone(),
    ));
    let mut run_entries: Vec<(String, Vec<u8>, &'static str)> = Vec::new();
    for (name, role) in [
        ("sealed.ml", "run-script"),
        ("sealed.mli", "run-interface"),
        ("setup.stub", "object-binding"),
    ] {
        let source = input.capture_workdir.join(name);
        let bytes = fs::read(&source).unwrap_or_default();
        files.push((format!("{obs_dir_rel}/run/{name}"), bytes.clone()));
        run_entries.push((name.to_string(), bytes, role));
    }
    // Engine document mirrors bound_observation::build_document.
    let hol_dir = root.join(".bench/hol-light-stamp3");
    let library_dir = root.join(".bench/xcii34/gen");
    let sealed_exe = input.capture_workdir.join("sealed.exe");
    let engine_binaries = vec![
        entry_from_path(
            input.adjudicator_actual,
            &rel(root, input.adjudicator_actual),
            &[
                ("name", Json::Str("adjudicate".into())),
                ("role", Json::Str("verdict-adjudicator".into())),
            ],
        )?,
        entry_from_path(
            &hol_dir.join("_opam/bin/ocamlc"),
            &rel(root, &hol_dir.join("_opam/bin/ocamlc")),
            &[
                ("name", Json::Str("ocamlc".into())),
                ("role", Json::Str("unit-typechecker".into())),
            ],
        )?,
        entry_from_path(
            &hol_dir.join("_opam/bin/ocamlopt.byte"),
            &rel(root, &hol_dir.join("_opam/bin/ocamlopt.byte")),
            &[
                ("name", Json::Str("ocamlopt.byte".into())),
                ("role", Json::Str("kernel-compiler".into())),
            ],
        )?,
        entry_from_path(
            &hol_dir.join("_opam/bin/ocamlfind"),
            &rel(root, &hol_dir.join("_opam/bin/ocamlfind")),
            &[
                ("name", Json::Str("ocamlfind".into())),
                ("role", Json::Str("linker-driver".into())),
            ],
        )?,
        entry_from_path(
            &sealed_exe,
            &rel(root, &sealed_exe),
            &[
                ("name", Json::Str("sealed".into())),
                ("role", Json::Str("kernel-runner".into())),
            ],
        )?,
        entry_from_path(
            &root.join("tools/cap.sh"),
            "tools/cap.sh",
            &[
                ("name", Json::Str("cap.sh".into())),
                ("role", Json::Str("resource-wrapper".into())),
            ],
        )?,
    ];
    let cargo_lock = entry_from_path(&root.join("Cargo.lock"), "Cargo.lock", &[])?;
    let recorded_lock = hex_field(&cargo_lock, "sha256").unwrap_or_default();
    let frozen_lock = frozen
        .get("cargo_lock")
        .and_then(|v| v.get("sha256"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if recorded_lock != frozen_lock {
        return Err("Cargo.lock digest disagrees with the freeze".into());
    }
    let dependency_closure = frozen
        .get("dependency_closure")
        .cloned()
        .unwrap_or(Json::Null);
    let engine_doc = Json::object([
        ("engine_binaries", Json::array(engine_binaries.clone())),
        ("cargo_lock", cargo_lock),
        ("dependency_closure", dependency_closure.clone()),
    ]);
    let engine_sha = current_evidence::engine_identity_from_doc(&engine_doc)
        .ok_or_else(|| "engine identity unavailable".to_string())?;
    let capture_driver_path = root.join("tools/sealed_capture.sh");
    let mut driver = entry_from_path(
        &capture_driver_path,
        "tools/sealed_capture.sh",
        &[
            ("name", Json::Str("sealed_capture".into())),
            ("role", Json::Str("capture-driver".into())),
            ("in_identity", Json::Bool(false)),
        ],
    )?;
    if let Some(map) = driver.as_obj_mut() {
        let digest = map.get("sha256").cloned().unwrap_or(Json::Null);
        map.insert("sha256_at_capture".into(), digest);
        map.insert(
            "sha256_current".into(),
            Json::Str(sha256::hex_file(&capture_driver_path).unwrap_or_default()),
        );
        map.insert("recorded_in_capture_manifest".into(), Json::Bool(false));
    }
    // Kernel document.
    let hol_entry = |path: PathBuf, name: &str, recorded: &str| -> Result<Json, String> {
        entry_from_path(&path, recorded, &[("name", Json::Str(name.to_string()))])
    };
    let mut library_entries = vec![hol_entry(
        hol_dir.join("hol_lib.cmxa"),
        "hol_lib.cmxa",
        &rel(root, &hol_dir.join("hol_lib.cmxa")),
    )?];
    for name in ["x25_defs.cmx", "x25_defs.cmi", "x25_defs.ml"] {
        let path = library_dir.join(name);
        library_entries.push(hol_entry(path.clone(), name, &rel(root, &path))?);
    }
    for name in [
        format!("x25_prelude_{arch}.cmx"),
        format!("x25_prelude_{arch}.cmi"),
        format!("x25_prelude_{arch}.ml"),
    ] {
        let path = library_dir.join(&name);
        library_entries.push(hol_entry(path.clone(), &name, &rel(root, &path))?);
    }
    let mut kernel_library_entries = vec![entry_from_path(
        &root.join("tools/w1_hol_capture.ml"),
        "tools/w1_hol_capture.ml",
        &[
            ("name", Json::Str("w1_hol_capture.ml".into())),
            (
                "role",
                Json::Str("structured-verdict-producer-source".into()),
            ),
        ],
    )?];
    for (name, bytes, role) in &run_entries {
        let recorded_rel = format!("{obs_dir_rel}/run/{name}");
        let sha = sha256::hex(bytes);
        kernel_library_entries.push(entry_from_bytes(
            &recorded_rel,
            bytes,
            &sha,
            &[
                ("name", Json::Str(name.clone())),
                ("role", Json::Str((*role).into())),
            ],
        ));
    }
    let kernel_doc = Json::object([
        (
            "hol",
            Json::object([
                (
                    "entry_point",
                    hol_entry(
                        hol_dir.join("hol.sh"),
                        "hol.sh",
                        &rel(root, &hol_dir.join("hol.sh")),
                    )?,
                ),
                ("library", Json::array(library_entries)),
            ]),
        ),
        ("kernel_library", Json::array(kernel_library_entries)),
    ]);
    let kernel_sha = current_evidence::kernel_identity_from_doc(&kernel_doc)
        .ok_or_else(|| "kernel identity unavailable".to_string())?;
    let ctor_info = radj::load_exec_ctor(input.capture_workdir, input.capture_log_text, false)
        .map_err(|error| format!("exec ctor unreadable: {error}"))?;
    let configuration_source = Json::object([
        ("arch", Json::Str(arch.into())),
        ("emission_path", Json::Str(input.emission_path.into())),
        ("engine", Json::object([("capture_driver", driver.clone())])),
        ("kernel", ctor_info.clone()),
    ]);
    let configuration_sha = evidence_keys::configuration_identity(&configuration_source)
        .ok_or_else(|| "configuration identity unavailable".to_string())?;
    let mask_json = Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]);
    let dependency_sha = evidence_keys::foundational_dependency_digest();
    let components = Json::object([
        ("artifact", Json::Str(input.object_sha.into())),
        ("statement", Json::Str(input.expected_statement_sha.into())),
        ("certificate", Json::Str(input.answer_sha.into())),
        ("semantics", Json::Str(input.semantics.sha256.clone())),
        ("dependencies", Json::Str(dependency_sha.clone())),
        ("target_manifest", Json::Str(targets_sha.clone())),
        ("engine", Json::Str(engine_sha.clone())),
        ("kernel", Json::Str(kernel_sha.clone())),
    ]);
    let (proof_key, _) = evidence_keys::compute_evidence_key(&components, None);
    let identity = bound_observation::identity_by_exposure(input.exposure)
        .ok_or_else(|| format!("invalid exposure: {}", input.exposure))?;
    let observation_fields = Json::object([
        ("task", Json::Str(task.into())),
        ("status", Json::Str("checked".into())),
        ("answer_sha256", Json::Str(input.answer_sha.into())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("arch", Json::Str(arch.into())),
        ("identity", Json::Str(identity.into())),
    ]);
    let observation_sha = evidence_keys::observation_identity(&observation_fields)
        .ok_or_else(|| "observation identity unavailable".to_string())?;
    let verdict_core = Json::object([
        ("status", Json::Str("checked".into())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
    ]);
    let verdict_core_sha = evidence_keys::verdict_identity(&verdict_core)
        .ok_or_else(|| "verdict identity unavailable".to_string())?;
    let verdict_fields = Json::object([
        ("status", Json::Str("checked".into())),
        // The verdict theorem is the theorem suffix, matching the kernel
        // transcript's `===VERDICT=== theorem=...` line and the legacy bound
        // observation records (a full task id is not a theorem name).
        (
            "theorem",
            Json::Str(task.rsplit('.').next().unwrap_or("").into()),
        ),
        (
            "conclusion_sha256",
            Json::Str(input.expected_statement_sha.into()),
        ),
        ("object_sha256", Json::Str(input.object_sha.into())),
        ("axiom_mask_ids", mask_json.clone()),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("adjudicator_exit", Json::Int(0)),
        ("kernel_exit", Json::Int(0)),
        ("sha256", Json::Str(verdict_core_sha.clone())),
    ]);
    let construction_components = Json::object([
        ("engine", Json::Str(engine_sha.clone())),
        ("configuration", Json::Str(configuration_sha.clone())),
    ]);
    let (construction_key, _) =
        evidence_keys::compute_construction_key(&construction_components, None);
    let observation_components = Json::object([
        ("proof_key", Json::Str(proof_key.clone())),
        ("construction_key", Json::Str(construction_key.clone())),
        ("observation_sha256", Json::Str(observation_sha.clone())),
        ("transcript_sha256", Json::Str(transcript_sha.clone())),
        ("verdict", Json::Str(verdict_core_sha.clone())),
    ]);
    let (observation_key, _) =
        evidence_keys::compute_observation_key(&observation_components, None);
    for (label, value) in [
        ("K_proof", &proof_key),
        ("K_construction", &construction_key),
        ("K_observation", &observation_key),
    ] {
        if !is_hex64(value) {
            return Err(format!("{label} unavailable"));
        }
    }
    let adjudication_rel = format!("{obs_dir_rel}/capture.log.gz");
    let (adjudication_entry, adjudication_problems) = adj::adjudication_event_entry(
        &adjudication_rel,
        input.capture_log_text,
        task,
        input.answer_sha,
        input.expected_statement_sha,
        input.object_sha,
        input.statement_file_sha,
        &adjudicator_sha,
    );
    if !adjudication_problems.is_empty() {
        return Err(format!(
            "adjudication event mismatch: {}",
            adjudication_problems.join("; ")
        ));
    }
    let adjudication_entry =
        adjudication_entry.ok_or_else(|| "adjudication event unavailable".to_string())?;
    let verdict_line = adj::parse_verdict_line(input.capture_log_text)
        .ok_or_else(|| "capture log has no verdict line".to_string())?;
    let peaks = bound_observation::parse_peak_lines(input.capture_log_text);
    let peak_lines: Vec<Json> = peaks
        .iter()
        .map(|(sampled, vmhwm)| {
            Json::object([
                ("sampled_group_peak_rss_kb", Json::Int(*sampled)),
                ("max_process_vmhwm_kb", Json::Int(*vmhwm)),
            ])
        })
        .collect();
    let captured_secs = fs::metadata(input.capture_log_path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let captured_at = eu::utc_iso_from_unix(captured_secs);
    let audit_answer = input.audit_answer_sha.trim().to_ascii_lowercase();
    let audit_same = if audit_answer.is_empty() {
        Json::Null
    } else {
        Json::Bool(audit_answer == input.answer_sha)
    };
    let audit_answer_value = if audit_answer.is_empty() {
        Json::Null
    } else {
        Json::Str(audit_answer.clone())
    };
    let statement_entry = entry_from_bytes(
        &format!("{obs_dir_rel}/statement.txt"),
        &statement_bytes,
        &statement_actual_sha,
        &[
            ("role", Json::Str("specification-statement".into())),
            ("file_sha256", Json::Str(statement_actual_sha.clone())),
            ("source", Json::Str(input.statement_source.into())),
            (
                "capture_source",
                Json::Str(rel(root, input.statement_actual)),
            ),
            (
                "expected_statement_sha256",
                Json::Str(input.expected_statement_sha.into()),
            ),
        ],
    );
    let certificate_entry = entry_from_bytes(
        &format!("{obs_dir_rel}/answer.fed"),
        &answer_bytes,
        &answer_actual_sha,
        &[
            ("role", Json::Str("answer-certificate".into())),
            ("emission_path", Json::Str(input.emission_path.into())),
            ("audit_answer_sha256", Json::Str(audit_answer.clone())),
            ("origin", Json::Str("sealed-capture".into())),
            ("emitted", Json::object([
                ("path", Json::Str(format!("{obs_dir_rel}/emitted.answer"))),
                ("bytes", Json::Int(answer_bytes.len() as i64)),
                ("sha256", Json::Str(answer_actual_sha.clone())),
                ("present", Json::Bool(true)),
                ("role", Json::Str("emitted-answer".into())),
                ("source", Json::Str("the frozen release emitter answer reproduced byte-for-byte in the sanctioned admission check".into())),
            ])),
            ("sealed_capture", Json::object([
                ("answer_fed", Json::Str(rel(root, input.answer_actual))),
                ("answer_fed_sha256", Json::Str(answer_actual_sha.clone())),
            ])),
        ],
    );
    let artifact_entry = entry_from_bytes(
        input.object_rel,
        &object_bytes,
        &object_actual_sha,
        &[
            ("role", Json::Str("compiled-object".into())),
            ("source", Json::Str(input.object_rel.into())),
        ],
    );
    let semantics_entry = {
        let mut map: BTreeMap<String, Json> = BTreeMap::new();
        map.insert(
            "path".into(),
            Json::Str(input.semantics.semantics_path_rel.clone()),
        );
        map.insert("bytes".into(), Json::Int(input.semantics.bytes));
        map.insert("sha256".into(), Json::Str(input.semantics.sha256.clone()));
        map.insert("present".into(), Json::Bool(true));
        map.insert("role".into(), Json::Str("isa-semantics-model".into()));
        Json::Obj(map)
    };
    let document = Json::object([
        ("schema", Json::Str(bound_observation::BOUND_OBSERVATION_SCHEMA.into())),
        ("task", Json::Str(task.into())),
        ("arch", Json::Str(arch.into())),
        ("exposure", Json::Str(input.exposure.into())),
        ("exposure_record", Json::Null),
        ("adjudicated_at_utc", Json::Str(captured_at.clone())),
        ("command", Json::Str("sanctioned admission sealed capture (fresh)".into())),
        ("workdir", Json::Str(rel(root, input.capture_workdir))),
        ("resource", Json::object([
            ("source", Json::Str("fresh sanctioned admission capture".into())),
            ("cap", Json::Str(input.cap.into())),
            ("timeout_s", Json::Int(input.timeout_s)),
            ("peak_lines", Json::array(peak_lines)),
        ])),
        ("artifact", artifact_entry),
        ("statement", statement_entry),
        ("certificate", certificate_entry),
        ("certificate_origin", Json::Str("sealed-capture".into())),
        ("semantics", semantics_entry),
        ("semantics_derivation", input.semantics.derivation.clone()),
        ("dependencies", Json::object([
            ("axiom_mask_ids", mask_json.clone()),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
            ("sha256", Json::Str(dependency_sha)),
        ])),
        ("target_manifest", targets_entry),
        ("engine", Json::object([
            ("identity_sha256", Json::Str(engine_sha)),
            ("doc", engine_doc),
            ("capture_driver", driver),
        ])),
        ("kernel", {
            let mut map: BTreeMap<String, Json> = BTreeMap::new();
            map.insert("identity_sha256".into(), Json::Str(kernel_sha));
            map.insert("doc".into(), kernel_doc);
            if let Some(ctor_map) = ctor_info.as_obj() {
                for (key, value) in ctor_map {
                    map.insert(key.clone(), value.clone());
                }
            }
            Json::Obj(map)
        }),
        ("configuration", Json::object([
            ("sha256", Json::Str(configuration_sha)),
            ("source", configuration_source),
        ])),
        ("transcript", Json::object([
            ("path", Json::Str(format!("{obs_dir_rel}/capture.log.gz"))),
            ("encoding", Json::Str("gzip".into())),
            ("bytes", Json::Int(capture_log_bytes.len() as i64)),
            ("sha256", Json::Str(transcript_sha.clone())),
            ("workdir_path", Json::Str(rel(root, input.capture_log_path))),
            ("verdict_line", verdict_line),
        ])),
        ("adjudication", adjudication_entry),
        ("construction_binaries", Json::object([
            ("adjudicator", engine_binaries.first().cloned().unwrap_or(Json::Null)),
            ("emitter", Json::object([
                ("present", Json::Bool(false)),
                ("name", Json::Str("emitter".into())),
                ("role", Json::Str("answer-emitter".into())),
                ("note", Json::Str(format!("the sealed capture did not record the emitter binary; the certificate is the sealed answer.fed (sha256 {})", input.answer_sha))),
            ])),
        ])),
        ("verdict", verdict_fields),
        ("observation", {
            let mut map = observation_fields.as_obj().cloned().unwrap_or_default();
            map.insert("sha256".into(), Json::Str(observation_sha));
            Json::Obj(map)
        }),
        ("keys", Json::object([
            ("K_proof", Json::Str(proof_key.clone())),
            ("K_construction", Json::Str(construction_key.clone())),
            ("K_observation", Json::Str(observation_key.clone())),
        ])),
        ("audit_identity_split", Json::object([
            ("historical_audit_answer_sha256", audit_answer_value.clone()),
            ("replay_answer_sha256", audit_answer_value),
            ("sealed_capture_answer_sha256", Json::Str(input.answer_sha.into())),
            ("same", audit_same),
            ("note", Json::Str("The accepted-identity audit and replay row name the same answer digest as this sealed capture.".into())),
        ])),
        ("reconstruction", Json::object([
            ("schema", Json::Str("bound-observation-reconstruction/1".into())),
            ("method", Json::Str("sanctioned admission sealed capture bound into a self-contained observation".into())),
            ("no_new_capture", Json::Bool(false)),
            ("source_capture_log", Json::Str(rel(root, input.capture_log_path))),
            ("source_capture_log_sha256", Json::Str(transcript_sha.clone())),
            ("source_capture_workdir", Json::Str(rel(root, input.capture_workdir))),
            ("historical_adjudicator", Json::Str(rel(root, input.adjudicator_actual))),
            ("historical_adjudicator_sha256", Json::Str(adjudicator_sha)),
            ("captured_at_utc", Json::Str(captured_at.clone())),
            ("built_at_utc", Json::Str(captured_at)),
            ("semantics_derivation", Json::Str("recorded accepted observations under the pinned s2n-bignum commit (decision 0042)".into())),
        ])),
    ]);
    let doc_text = json_pretty(&document);
    files.push((
        format!("{obs_dir_rel}/observation.json"),
        doc_text.into_bytes(),
    ));
    let staged_map: BTreeMap<String, Vec<u8>> = files.iter().cloned().collect();
    let validation = validate_observation_record(
        root,
        &document,
        &staged_map,
        input.expected,
        Some(input.semantics),
        Some((input.answer_actual, input.statement_actual)),
    );
    Ok(BuiltObservation {
        document,
        files,
        observation_dir_rel: obs_dir_rel,
        validation,
    })
}

/// Public strict validator used by tests and re-checks.  `staged_files` maps
/// repo-relative paths to bytes; files not present there are read from disk.
pub fn validate_bound_observation(
    root: &Path,
    record: &Json,
    staged_files: &BTreeMap<String, Vec<u8>>,
    expected: &BTreeMap<String, BTreeMap<String, String>>,
    semantics: Option<&SemanticsDerivation>,
) -> ObservationValidation {
    validate_observation_record(root, record, staged_files, expected, semantics, None)
}

// ---------------------------------------------------------------------------
// Append-only replay, audit-identity, emission, dimensions and key assembly
// ---------------------------------------------------------------------------

fn find_top_level_value_span(text: &str, key: &str) -> Result<(usize, usize), String> {
    let members = json::top_level_members(text.as_bytes())?;
    let base = text.as_ptr() as usize;
    for (name, raw) in members {
        if name == key {
            let start = raw.as_ptr() as usize - base;
            return Ok((start, start + raw.len()));
        }
    }
    Err(format!("top-level-key-missing:{key}"))
}

fn indent_after_first(text: &str, prefix: &str) -> String {
    let mut out = String::new();
    for (index, line) in text.lines().enumerate() {
        if index > 0 {
            out.push('\n');
            out.push_str(prefix);
        }
        out.push_str(line);
    }
    out
}

/// Append dependency-closed replay rows at the end of the top-level `rows`
/// array and add a new top-level extension object, preserving every existing
/// byte of the file (append-only; no historical row is re-serialised).
pub fn append_replay_rows_and_extension(
    base_text: &str,
    rows: &[Json],
    extension: &Json,
) -> Result<String, String> {
    if rows.is_empty() {
        return Err("replay:no-new-rows".into());
    }
    let original = json::parse_exact(base_text.as_bytes())?;
    let existing_rows = original.get("rows").and_then(Json::as_array).unwrap_or(&[]);
    let mut seen: BTreeSet<String> = existing_rows
        .iter()
        .filter_map(|row| row.get_str("task").map(|s| s.to_string()))
        .collect();
    for row in rows {
        let task = row
            .get_str("task")
            .ok_or_else(|| "replay:new-row-task-missing".to_string())?;
        if !current_evidence::evidence_ok(row) {
            return Err(format!("replay:new-row-not-foundational:{task}"));
        }
        if !seen.insert(task.to_string()) {
            return Err(format!("replay:duplicate-task:{task}"));
        }
    }
    let (start, end) = find_top_level_value_span(base_text, "rows")?;
    let raw = &base_text[start..end];
    if !raw.ends_with(']') {
        return Err("replay:rows-span-not-an-array".into());
    }
    let before_close = &raw[..raw.len() - 1];
    let trimmed_end = before_close.trim_end_matches(|c: char| c.is_whitespace());
    let trailing = &before_close[trimmed_end.len()..];
    let formatted_rows: Vec<String> = rows
        .iter()
        .map(|row| indent_after_first(&json::encode_pretty(row, 1), "  "))
        .collect();
    let joined = formatted_rows.join(",\n");
    let new_raw = if trimmed_end.trim().is_empty() {
        format!("[\n{joined}\n ]")
    } else {
        format!("{trimmed_end},\n{joined}{trailing}]")
    };
    let mut with_rows = String::new();
    with_rows.push_str(&base_text[..start]);
    with_rows.push_str(&new_raw);
    with_rows.push_str(&base_text[end..]);
    // Add the extension object before the document's closing brace.
    let trimmed = with_rows.trim_end();
    if !trimmed.ends_with('}') {
        return Err("replay:document-not-an-object".into());
    }
    let close_idx = trimmed.len() - 1;
    let before_close_doc = trimmed[..close_idx].trim_end();
    let extension_key = match original.as_obj() {
        Some(map) if map.contains_key(REPLAY_EXTENSION_KEY) => {
            let mut index = 2usize;
            loop {
                let candidate = format!("{REPLAY_EXTENSION_KEY}_{index}");
                if !map.contains_key(&candidate) {
                    break candidate;
                }
                index += 1;
            }
        }
        _ => REPLAY_EXTENSION_KEY.to_string(),
    };
    let encoded_ext = indent_after_first(&json::encode_pretty(extension, 1), " ");
    let result = format!("{before_close_doc},\n \"{extension_key}\": {encoded_ext}\n}}\n");
    // Semantic verification: new document parses (parse_exact rejects duplicate
    // top-level keys), prior rows and top-level keys are unchanged, and the
    // extension is present under the chosen unique key.
    let parsed = json::parse_exact(result.as_bytes())?;
    let parsed_rows = parsed.get("rows").and_then(Json::as_array).unwrap_or(&[]);
    if parsed_rows.len() != existing_rows.len() + rows.len() {
        return Err("replay:row-count-mismatch".into());
    }
    for (index, prior) in existing_rows.iter().enumerate() {
        if parsed_rows.get(index) != Some(prior) {
            return Err(format!("replay:prior-row-changed:{index}"));
        }
    }
    for offset in 0..rows.len() {
        if parsed_rows.get(existing_rows.len() + offset) != rows.get(offset) {
            return Err(format!("replay:appended-row-mismatch:{offset}"));
        }
    }
    if let (Some(old_map), Some(new_map)) = (original.as_obj(), parsed.as_obj()) {
        for (key, value) in old_map {
            if key == "rows" {
                continue;
            }
            if new_map.get(key) != Some(value) {
                return Err(format!("replay:existing-key-changed:{key}"));
            }
        }
    }
    if parsed.get(&extension_key) != Some(extension) {
        return Err("replay:extension-not-preserved".into());
    }
    Ok(result)
}

/// Regenerate the accepted-identity audit using the existing native
/// `current_evidence` machinery on staged replay and coverage texts.  Prior
/// accepted entries are required to be unchanged byte-for-value.
pub fn build_audit_document(
    root: &Path,
    replay_text: &str,
    coverage_text: &str,
) -> Result<(Json, String), String> {
    let replay_doc = json::parse_exact(replay_text.as_bytes())?;
    let replay_digest = sha256::hex(replay_text.as_bytes());
    let (current, _events, rejections) = current_evidence::resolve(&replay_doc);
    if !rejections.is_empty() {
        return Err(format!(
            "audit:resolver-rejected:{}",
            rejections
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let coverage_rows = crate::tools::csv::parse_dicts(coverage_text)?;
    let accepted: Vec<String> = coverage_rows
        .into_iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("official_accepted"))
        .filter_map(|row| row.get("task").cloned())
        .collect();
    if accepted.is_empty() {
        return Err("audit:no-accepted-tasks".into());
    }
    let identities = current_evidence::load_frozen_identities(
        &root.join("research/sealed/frozen.json"),
        root,
        false,
        true,
    )?;
    let certificates =
        current_evidence::load_evidence_certificates(&root.join("research/evidence"))?;
    let doc = current_evidence::audit(
        &current,
        &accepted,
        &replay_digest,
        identities
            .get("target_manifest_sha256")
            .map(String::as_str)
            .unwrap_or(""),
        identities
            .get("engine_sha256")
            .map(String::as_str)
            .unwrap_or(""),
        identities
            .get("kernel_environment_sha256")
            .map(String::as_str)
            .unwrap_or(""),
        Some(&certificates),
    );
    if !current_evidence::admitted(&doc, &rejections) {
        return Err("audit:resolver-not-admitted".into());
    }
    // Verify prior accepted task rows are preserved exactly.
    let committed_path = root.join("research/receipts/xcii329-accepted-identity-audit.json");
    if committed_path.is_file() {
        let committed = fs::read(&committed_path)
            .ok()
            .and_then(|bytes| json::parse_exact(&bytes).ok());
        if let Some(committed) = committed {
            let new_map: BTreeMap<String, Json> = doc
                .get("tasks")
                .and_then(Json::as_array)
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| row.get_str("task").map(|t| (t.to_string(), row.clone())))
                        .collect()
                })
                .unwrap_or_default();
            if let Some(rows) = committed.get("tasks").and_then(Json::as_array) {
                for row in rows {
                    if let Some(task) = row.get_str("task") {
                        if let Some(new) = new_map.get(task) {
                            if new != row {
                                return Err(format!("audit:prior-row-changed:{task}"));
                            }
                        }
                    }
                }
            }
        }
    }
    let text = format!("{}\n", json::encode_pretty(&doc, 1));
    Ok((doc, text))
}

pub struct EmissionRowInput<'a> {
    pub root: &'a Path,
    pub task: &'a str,
    pub emitted_sha: &'a str,
    pub audit_sha: &'a str,
    pub command: &'a str,
    pub emitter_rel: &'a str,
    pub emitter_sha: &'a str,
}

pub fn build_emission_row(
    input: &EmissionRowInput<'_>,
) -> Result<BTreeMap<String, String>, String> {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(input.root)
        .output()
        .map_err(|error| format!("git-head: {error}"))?;
    if !output.status.success() {
        return Err("git-head:rev-parse-failed".into());
    }
    let revision = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let ctx = eu::EvidenceContext::new(input.root.to_path_buf());
    let source_identity = metrics::emitter_source_identity(&ctx);
    let matches = if input.emitted_sha.eq_ignore_ascii_case(input.audit_sha) {
        "yes"
    } else {
        "no"
    };
    let mut row = BTreeMap::new();
    row.insert("task".into(), input.task.to_string());
    row.insert("emission_path".into(), "standard".into());
    row.insert("emitted_sha256".into(), input.emitted_sha.to_string());
    row.insert("audit_sha256".into(), input.audit_sha.to_string());
    row.insert("matches".into(), matches.to_string());
    row.insert("command".into(), input.command.to_string());
    row.insert("compiler_revision".into(), revision);
    row.insert("emitter_sha256".into(), input.emitter_sha.to_string());
    row.insert("emitter_bytes_sha256".into(), input.emitter_sha.to_string());
    row.insert("emitter_source_sha256".into(), source_identity);
    let _ = input.emitter_rel;
    Ok(row)
}

pub struct DimensionsInput<'a> {
    pub root: &'a Path,
    pub task: &'a str,
    pub arch: &'a str,
    pub coverage_row: &'a BTreeMap<String, String>,
    pub expected: &'a BTreeMap<String, BTreeMap<String, String>>,
    pub artifacts: &'a BTreeMap<String, BTreeMap<String, String>>,
    pub replay: &'a BTreeMap<String, Json>,
    pub replay_digest: &'a str,
    pub audit_row: &'a Json,
    pub emission_row: &'a BTreeMap<String, String>,
    pub construction_entry: &'a evidence_construction::ConstructionEntry,
    pub observation: &'a ObservationValidation,
    pub observation_path_rel: &'a str,
    pub observation_sha256: &'a str,
    pub historically_accepted: bool,
    pub historically_reason: &'a str,
    pub semantics: &'a SemanticsDerivation,
    pub source_identity: &'a str,
}

pub struct DimensionsOutput {
    pub row: Vec<String>,
    pub key_row: Vec<String>,
    pub problems: Vec<String>,
    pub values: BTreeMap<String, String>,
    pub proof_key: String,
    pub construction_key: String,
    pub observation_key: String,
}

pub fn build_dimensions_rows(input: &DimensionsInput<'_>) -> DimensionsOutput {
    let mut problems: Vec<String> = Vec::new();
    let root = input.root;
    let task = input.task;
    let ctx = eu::EvidenceContext::new(root.to_path_buf());
    let protocol_path = root.join("research/protocols/withholding.json");
    let protocol = fs::read(&protocol_path)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let artifacts_path = root.join("research/axis-a/artifact-bindings.csv");
    let events_path = root.join("research/receipts/supersession-events.json");
    let events_doc = fs::read(&events_path)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
        .unwrap_or(Json::Null);
    let (lifecycle_states, lifecycle_problems) = evidence_lifecycle::replay_lifecycle_events(
        &ctx,
        &events_doc,
        &events_path,
        true,
        &artifacts_path,
    );
    for problem in lifecycle_problems {
        problems.push(format!("lifecycle:{problem}"));
    }
    let revoked_bool = lifecycle_states
        .iter()
        .any(|((t, _), state)| t == task && state == "superseded");
    let artifact_dim = metrics::artifact_binding(&ctx, task, input.artifacts);
    let statement_dim = metrics::statement_dimension(task, input.expected);
    let dependency_dim = metrics::dependency_dimension(task, input.replay);
    let mut emission_map: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    emission_map.insert(task.to_string(), input.emission_row.clone());
    let mut emitter_cache: BTreeMap<String, Option<String>> = BTreeMap::new();
    emitter_cache.insert(input.arch.to_string(), metrics::emitter_digest(&ctx, task));
    let reproducible = metrics::current_emission_dimension(
        &ctx,
        task,
        Some(input.audit_row),
        &emission_map,
        &emitter_cache,
        Some(input.construction_entry),
        Some(input.source_identity),
    );
    let (certificate_sha, certificate_reason) =
        metrics::certificate_evidence(Some(input.audit_row), Some(input.emission_row));
    let frozen_doc = fs::read(root.join("research/sealed/frozen.json"))
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
        .unwrap_or(Json::Null);
    let target_manifest_sha = string_field(&frozen_doc, "manifest_sha256").to_ascii_lowercase();
    let (components, reasons) = metrics::evidence_components(
        &ctx,
        task,
        input.artifacts,
        &artifact_dim.0,
        input.expected,
        &statement_dim.0,
        Some(input.audit_row),
        &reproducible.0,
        certificate_sha.as_deref(),
        &certificate_reason,
        input.replay,
        &dependency_dim.0,
        input.replay_digest,
        &target_manifest_sha,
        root,
    );
    let mut components = components;
    let mut reasons = reasons;
    if let Some(map) = components.as_obj_mut() {
        map.insert(
            "semantics".into(),
            Json::Str(input.semantics.sha256.clone()),
        );
    }
    if let Some(map) = reasons.as_obj_mut() {
        map.insert("semantics".into(), Json::Str(String::new()));
    }
    let obs_components = input.observation.components.clone();
    for name in [
        "artifact",
        "statement",
        "certificate",
        "semantics",
        "dependencies",
        "target_manifest",
    ] {
        let left = components.get(name).and_then(Json::as_str).unwrap_or("");
        let right = obs_components
            .get(name)
            .and_then(Json::as_str)
            .unwrap_or("");
        if left != right {
            problems.push(format!(
                "dimensions:component-disagrees-with-bound-observation:{name}:evidence={left}:observation={right}"
            ));
        }
    }
    for name in [
        "engine",
        "kernel",
        "configuration",
        "observation_sha256",
        "transcript_sha256",
        "verdict",
    ] {
        let value = obs_components.get(name).cloned().unwrap_or(Json::Null);
        if let Some(map) = components.as_obj_mut() {
            map.insert(name.to_string(), value);
        }
        if let Some(map) = reasons.as_obj_mut() {
            map.insert(name.to_string(), Json::Str(String::new()));
        }
    }
    let (proof_key, proof_reason) = metrics::compute_evidence_key(&components, Some(&reasons));
    if let Some(map) = components.as_obj_mut() {
        map.insert("proof_key".into(), Json::Str(proof_key.clone()));
    }
    let (construction_key, construction_key_reason) =
        metrics::compute_construction_key(&components, Some(&reasons));
    if let Some(map) = components.as_obj_mut() {
        map.insert(
            "construction_key".into(),
            Json::Str(construction_key.clone()),
        );
    }
    let (observation_key, observation_key_reason) =
        metrics::compute_observation_key(&components, Some(&reasons));
    if !input.observation.problems.is_empty() {
        for problem in &input.observation.problems {
            problems.push(format!("bound-observation:{problem}"));
        }
    }
    if proof_key != input.observation.proof_key {
        problems.push("dimensions:proof-key-disagrees-with-bound-observation".into());
    }
    if construction_key != input.observation.construction_key {
        problems.push("dimensions:construction-key-disagrees-with-bound-observation".into());
    }
    if observation_key != input.observation.observation_key {
        problems.push("dimensions:observation-key-disagrees-with-bound-observation".into());
    }
    let coverage_row_json = Json::object(
        input
            .coverage_row
            .iter()
            .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
            .collect::<Vec<_>>(),
    );
    let (independent, independent_reason) = evidence_withholding::independence_dimension(
        &ctx,
        task,
        &coverage_row_json,
        &protocol,
        &protocol_path,
        Some(input.construction_entry),
    );
    let row_status = input
        .coverage_row
        .get("status")
        .map(String::as_str)
        .unwrap_or("");
    let replay_row = input.replay.get(task);
    let proof_ok = row_status == "official_accepted"
        && replay_row.and_then(|r| r.get_str("status")) == Some("PASS");
    let valid_proof = if proof_ok { "yes" } else { "no" };
    let valid_proof_reason = if proof_ok {
        String::new()
    } else if row_status != "official_accepted" {
        "not-official_accepted".into()
    } else if replay_row.is_none() {
        "no-dependency-closed-replay-row".into()
    } else {
        format!(
            "replay-status={}",
            eu::py_repr_value(
                replay_row
                    .and_then(|r| r.get("status"))
                    .unwrap_or(&Json::Null)
            )
        )
    };
    let not_revoked = if revoked_bool { "no" } else { "yes" };
    let historical_conjuncts = vec![
        ("valid_proof", valid_proof),
        ("artifact_bound", artifact_dim.0.as_str()),
        ("statement_bound", statement_dim.0.as_str()),
        ("dependencies_valid", dependency_dim.0.as_str()),
        ("not_revoked", not_revoked),
    ];
    let historical_admissible = metrics::and3(&historical_conjuncts);
    let mut conjuncts = historical_conjuncts.clone();
    let bound_ok = input.observation.problems.is_empty();
    conjuncts.push((
        "construction_record_bound",
        if bound_ok { "yes" } else { "no" },
    ));
    let admissible = metrics::and3(&conjuncts);
    let mut admissible_reason = String::new();
    if admissible != "yes" {
        let parts: Vec<String> = conjuncts
            .iter()
            .filter(|(_, value)| *value != "yes")
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        admissible_reason = parts.join(";");
        if !bound_ok {
            admissible_reason.push_str(&format!(
                ";construction-record-not-bound-by-observation:{}",
                input.construction_entry.path
            ));
        }
    }
    let historically = if input.historically_accepted {
        "yes"
    } else {
        "no"
    };
    let values: BTreeMap<String, String> = [
        ("historically_accepted", historically.to_string()),
        ("valid_proof", valid_proof.to_string()),
        ("currently_reproducible", reproducible.0.clone()),
        ("dependency_closed", dependency_dim.0.clone()),
        ("artifact_bound", artifact_dim.0.clone()),
        ("independently_constructed", independent.clone()),
        ("statement_bound", statement_dim.0.clone()),
        (
            "revoked",
            if revoked_bool { "yes" } else { "no" }.to_string(),
        ),
        ("currently_admissible", admissible.clone()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let dimension_reasons: BTreeMap<String, String> = [
        (
            "historically_accepted",
            if input.historically_accepted {
                String::new()
            } else {
                input.historically_reason.to_string()
            },
        ),
        ("valid_proof", valid_proof_reason),
        ("currently_reproducible", reproducible.1.clone()),
        ("dependency_closed", dependency_dim.1.clone()),
        ("artifact_bound", artifact_dim.1.clone()),
        ("independently_constructed", independent_reason),
        ("statement_bound", statement_dim.1.clone()),
        (
            "revoked",
            if revoked_bool {
                "replayed-lifecycle-state=superseded".into()
            } else {
                String::new()
            },
        ),
        ("currently_admissible", admissible_reason),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let historical_evidence = vec![
        Json::object([
            ("kind", Json::Str("official-eval".into())),
            ("verdict", Json::Str(historically.into())),
        ]),
        Json::object([
            ("kind", Json::Str("dependency-replay".into())),
            ("verdict", Json::Str(dependency_dim.0.clone())),
        ]),
        Json::object([
            ("kind", Json::Str("artifact-binding".into())),
            ("verdict", Json::Str(artifact_dim.0.clone())),
        ]),
        Json::object([
            ("kind", Json::Str("expected-statement".into())),
            ("verdict", Json::Str(statement_dim.0.clone())),
        ]),
        Json::object([
            ("kind", Json::Str("lifecycle-replay".into())),
            (
                "verdict",
                Json::Str(if revoked_bool {
                    "revoked".into()
                } else {
                    "not-revoked".into()
                }),
            ),
        ]),
    ];
    let mut strict_evidence = historical_evidence.clone();
    strict_evidence.push(Json::object([
        ("kind", Json::Str("construction-record".into())),
        ("path", Json::Str(input.construction_entry.path.clone())),
        ("sha256", Json::Str(input.construction_entry.sha256.clone())),
    ]));
    if bound_ok {
        strict_evidence.push(Json::object([
            ("kind", Json::Str("bound-observation".into())),
            ("path", Json::Str(input.observation_path_rel.into())),
            ("sha256", Json::Str(input.observation_sha256.into())),
        ]));
    }
    let assessments = Json::object([
        (
            "historical",
            Json::object([
                ("subject", Json::Str(task.into())),
                ("policy", Json::Str("historical".into())),
                ("verdict", Json::Str(historical_admissible)),
                ("evidence", Json::array(historical_evidence)),
            ]),
        ),
        (
            "strict",
            Json::object([
                ("subject", Json::Str(task.into())),
                ("policy", Json::Str("strict".into())),
                ("verdict", Json::Str(admissible.clone())),
                ("evidence", Json::array(strict_evidence)),
            ]),
        ),
    ]);
    let engine_freeze_value = input
        .observation
        .engine_freeze_match
        .get_str("value")
        .unwrap_or("unknown")
        .to_string();
    let mut row: Vec<String> = vec![task.to_string(), proof_key.clone(), proof_reason.clone()];
    for name in metrics::DIMENSIONS {
        row.push(values.get(*name).cloned().unwrap_or_default());
    }
    for name in metrics::DIMENSIONS {
        row.push(dimension_reasons.get(*name).cloned().unwrap_or_default());
    }
    row.push(metrics::dimension_policy("independently_constructed").to_string());
    row.push(metrics::dimension_policy("currently_admissible").to_string());
    row.push(metrics::dimension_policy("currently_reproducible").to_string());
    row.push(String::new());
    row.push(json::encode_canonical(&assessments));
    row.push(engine_freeze_value);
    // Key row
    let mut key_row: Vec<String> = vec![task.to_string()];
    for name in metrics::CENSUS_COMPONENTS {
        let value = components
            .get(name)
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        key_row.push(if is_hex64(&value) {
            value
        } else {
            "unknown".into()
        });
    }
    let collection_key = read_collection_key(root, &observation_key);
    key_row.push(proof_key.clone());
    key_row.push(construction_key.clone());
    key_row.push(observation_key.clone());
    key_row.push(collection_key);
    key_row.push(proof_key.clone());
    key_row.push(proof_reason);
    key_row.push(construction_key_reason);
    key_row.push(observation_key_reason);
    DimensionsOutput {
        row,
        key_row,
        problems,
        values,
        proof_key,
        construction_key,
        observation_key,
    }
}

fn read_collection_key(root: &Path, new_observation_key: &str) -> String {
    let mut keys: Vec<String> = Vec::new();
    let path = root.join("research/axis-a/evidence-keys.csv");
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(rows) = crate::tools::csv::parse_dicts(&text) {
            for row in rows {
                keys.push(
                    row.get("observation_key")
                        .cloned()
                        .unwrap_or_else(|| "unknown".into()),
                );
            }
        }
    }
    keys.push(new_observation_key.to_string());
    let (key, _reason) = metrics::collection_identity(&keys);
    if is_hex64(&key) {
        key
    } else {
        "unknown".into()
    }
}

// ---------------------------------------------------------------------------
// Small JSON/CRLF file helpers shared with the orchestrator
// ---------------------------------------------------------------------------

pub fn append_csv_records(existing: &str, rows: &[String]) -> String {
    let terminator = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = existing.to_string();
    for row in rows {
        if !out.ends_with('\n') {
            out.push_str(terminator);
        }
        out.push_str(row);
        out.push_str(terminator);
    }
    out
}

pub fn json_pretty(document: &Json) -> String {
    format!("{}\n", gov_util::encode_pretty_sorted(document, 1, true))
}
