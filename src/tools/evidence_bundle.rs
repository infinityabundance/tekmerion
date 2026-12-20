//! Tracked evidence-bundle validation (`--check-bundle` and the record block
//! validator from `tools/evidence_dimensions.py`, T11.131.2b).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::evidence_adjudication as adj;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const EVIDENCE_BUNDLE_SCHEMA: &str = "tekmerion.evidence-bundle/1";
pub const EVIDENCE_BUNDLE_DIGESTS: &[&str] = &[
    "object_sha256",
    "statement_file_sha256",
    "conclusion_sha256",
    "answer_sha256",
];
pub const EVIDENCE_BUNDLE_ROLE_ANCHORS: &[(&str, &str)] = &[
    ("answer.answer", "answer_sha256"),
    ("object.o", "object_sha256"),
    ("statement.query.txt", "statement_file_sha256"),
];
pub const EVIDENCE_BUNDLE_REQUIRED_ROLES: &[&str] = &[
    "answer.answer",
    "object.o",
    "statement.query.txt",
    "verdict.txt",
    "sealed.transcript.xz",
];
pub const TRANSCRIPT_ROLE: &str = "sealed.transcript.xz";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleFile {
    pub name: String,
    pub sha256: String,
    pub bytes: i64,
}

impl BundleFile {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("name", Json::Str(self.name.clone())),
            ("sha256", Json::Str(self.sha256.clone())),
            ("bytes", Json::Int(self.bytes)),
        ])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleShape {
    pub files: Vec<BundleFile>,
    pub digests: BTreeMap<String, String>,
}

impl BundleShape {
    pub fn files_json(&self) -> Json {
        Json::Arr(self.files.iter().map(BundleFile::to_json).collect())
    }
    pub fn digests_json(&self) -> Json {
        Json::Obj(
            self.digests
                .iter()
                .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                .collect(),
        )
    }
}

pub fn bundle_file_entry(name: &str, sha256: &str, size: i64) -> Json {
    BundleFile {
        name: name.to_string(),
        sha256: sha256.to_string(),
        bytes: size,
    }
    .to_json()
}

pub fn bundle_path_problem(name: &str) -> Option<String> {
    if name.is_empty() || Path::new(name).is_absolute() {
        return Some(format!(
            "evidence-bundle-file-name:{}",
            gov_util::py_repr(name)
        ));
    }
    let normalised = gov_util::normpath(Path::new(name))
        .to_string_lossy()
        .replace('\\', "/");
    if normalised != name || normalised.starts_with("..") {
        return Some(format!(
            "evidence-bundle-file-name:{}",
            gov_util::py_repr(name)
        ));
    }
    None
}

fn bundle_relative_escape(root: &Path, name: &str) -> Option<String> {
    let root_real = gov_util::realpath_py(root);
    let candidate_real = gov_util::realpath_py(&root.join(name));
    if !candidate_real.starts_with(&root_real) {
        return Some(format!("evidence-bundle-path-escape:{name}"));
    }
    None
}

pub fn bundle_member_problems(root: &Path, files: &[BundleFile]) -> Vec<String> {
    let mut problems = Vec::new();
    for item in files {
        let name = &item.name;
        if let Some(escape) = bundle_relative_escape(root, name) {
            problems.push(escape);
            continue;
        }
        let candidate = root.join(name);
        if !candidate.is_file() {
            problems.push(format!("evidence-bundle-file-missing:{name}"));
            continue;
        }
        match eu::file_sha256(&candidate) {
            Ok(actual_sha) => {
                if actual_sha != item.sha256 {
                    problems.push(format!(
                        "evidence-bundle-file-sha256-mismatch:{name}:manifest={}:actual={actual_sha}",
                        item.sha256
                    ));
                }
            }
            Err(error) => {
                problems.push(format!("evidence-bundle-file-missing:{name}:{error}"));
                continue;
            }
        }
        let actual_size = fs::metadata(&candidate)
            .map(|meta| meta.len() as i64)
            .unwrap_or(-1);
        if actual_size != item.bytes {
            problems.push(format!(
                "evidence-bundle-file-bytes-mismatch:{name}:manifest={}:actual={actual_size}",
                item.bytes
            ));
        }
    }
    problems
}

fn verdict_role_problems(
    root: &Path,
    entry: &BundleFile,
    digests: &BTreeMap<String, String>,
    record: Option<&Json>,
) -> Vec<String> {
    let path = root.join("verdict.txt");
    if !path.is_file() {
        return Vec::new();
    }
    let text = match fs::read(&path) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
        Err(error) => return vec![format!("evidence-bundle-verdict-unreadable:{error}")],
    };
    let parsed = match adj::parse_adjudication_event(&text) {
        Some(parsed) => parsed,
        None => return vec!["evidence-bundle-verdict-unparseable:verdict.txt".to_string()],
    };
    let mut problems = Vec::new();
    for field in ["answer_sha256", "conclusion_sha256", "object_sha256"] {
        let got = parsed
            .get(field)
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let want = digests
            .get(field)
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        if got != want {
            problems.push(format!(
                "evidence-bundle-verdict-anchor-mismatch:{field}:verdict={got}:manifest={want}"
            ));
        }
    }
    if let Some(record) = record {
        let recomputation = record
            .get("recomputation")
            .filter(|v| matches!(v, Json::Obj(_)));
        let record_verdict_sha = recomputation
            .and_then(|r| r.get("verdict_sha256"))
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if eu::is_hex64(Some(&record_verdict_sha)) && entry.sha256 != record_verdict_sha {
            problems.push(format!(
                "evidence-bundle-verdict-disagrees-with-record:file={}:record={record_verdict_sha}",
                entry.sha256
            ));
        }
    }
    problems
}

fn transcript_role_problems(root: &Path, manifest: &Json) -> Vec<String> {
    let transcript = manifest
        .get("transcript")
        .filter(|v| matches!(v, Json::Obj(_)));
    let raw_sha = transcript
        .and_then(|t| t.get("raw_sha256"))
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&raw_sha)) {
        return vec![format!(
            "evidence-bundle-transcript-raw-digest-absent:{TRANSCRIPT_ROLE}"
        )];
    }
    let path = root.join(TRANSCRIPT_ROLE);
    if !path.is_file() {
        return Vec::new();
    }
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return vec![format!(
                "evidence-bundle-transcript-not-xz:{TRANSCRIPT_ROLE}:{error}"
            )];
        }
    };
    let raw = match eu::xz_decompress(&bytes) {
        Ok(raw) => raw,
        Err(error) => {
            return vec![format!(
                "evidence-bundle-transcript-not-xz:{TRANSCRIPT_ROLE}:{error}"
            )];
        }
    };
    let actual = crate::tools::sha256::hex(&raw);
    if actual != raw_sha {
        return vec![format!(
            "evidence-bundle-transcript-digest-mismatch:{TRANSCRIPT_ROLE}:manifest={raw_sha}:actual={actual}"
        )];
    }
    Vec::new()
}

pub fn bundle_role_problems(
    root: &Path,
    manifest: &Json,
    shape: &BundleShape,
    record: Option<&Json>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let files: BTreeMap<&str, &BundleFile> = shape
        .files
        .iter()
        .map(|item| (item.name.as_str(), item))
        .collect();
    for role in EVIDENCE_BUNDLE_REQUIRED_ROLES {
        if !files.contains_key(role) {
            problems.push(format!("evidence-bundle-required-role-missing:{role}"));
        }
    }
    for (role, anchor) in EVIDENCE_BUNDLE_ROLE_ANCHORS {
        let Some(entry) = files.get(role) else {
            continue;
        };
        let anchor_value = shape.digests.get(*anchor).map(String::as_str);
        if Some(entry.sha256.as_str()) != anchor_value {
            problems.push(format!(
                "evidence-bundle-role-digest-mismatch:{role}:file={}:anchor={}",
                entry.sha256,
                anchor_value.unwrap_or("None")
            ));
        }
    }
    if let Some(entry) = files.get("verdict.txt") {
        problems.extend(verdict_role_problems(root, entry, &shape.digests, record));
    }
    if files.contains_key(TRANSCRIPT_ROLE) {
        problems.extend(transcript_role_problems(root, manifest));
    }
    problems
}

pub fn check_evidence_bundle_shape(
    document: &Json,
    label: &str,
    problems: &mut Vec<String>,
) -> Option<BundleShape> {
    if !matches!(document, Json::Obj(_)) {
        problems.push(format!("{label}-not-an-object"));
        return None;
    }
    let schema = document
        .get("schema")
        .map(eu::json_or_empty_str)
        .unwrap_or_default();
    if schema.trim() != EVIDENCE_BUNDLE_SCHEMA {
        let schema_value = document.get("schema").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "{label}-schema:{}",
            eu::py_repr_value(&schema_value)
        ));
    }
    let created = document
        .get("created_utc")
        .map(eu::json_or_empty_str)
        .unwrap_or_default();
    if created.trim().is_empty() {
        problems.push(format!("{label}-created-utc-missing"));
    }
    let files_value = document.get("files");
    let files: Vec<Json> = match files_value {
        Some(Json::Arr(items)) if !items.is_empty() => items.clone(),
        _ => {
            problems.push(format!("{label}-files-missing"));
            Vec::new()
        }
    };
    let mut normalised_files: Vec<BundleFile> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, item) in files.iter().enumerate() {
        if !matches!(item, Json::Obj(_)) {
            problems.push(format!("{label}-files[{index}]-not-an-object"));
            continue;
        }
        let name = item
            .get("name")
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        if let Some(name_problem) = bundle_path_problem(&name) {
            problems.push(format!("{label}-files[{index}]-{name_problem}"));
            continue;
        }
        if !seen.insert(name.clone()) {
            problems.push(format!("{label}-files[{index}]-duplicate:{name}"));
            continue;
        }
        let digest = item
            .get("sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&digest)) {
            problems.push(format!("{label}-files[{index}]-sha256-malformed:{name}"));
            continue;
        }
        let size_value = item.get("bytes").cloned().unwrap_or(Json::Null);
        let valid_size = match &size_value {
            Json::Int(n) => *n >= 0,
            Json::UInt(_) => true,
            _ => false,
        };
        if !valid_size {
            problems.push(format!(
                "{label}-files[{index}]-bytes:{}",
                eu::py_repr_value(&size_value)
            ));
            continue;
        }
        let size = size_value.as_i64().unwrap_or(0);
        normalised_files.push(BundleFile {
            name,
            sha256: digest,
            bytes: size,
        });
    }
    let digests_value = document.get("digests");
    let mut normalised_digests: BTreeMap<String, String> = BTreeMap::new();
    if !matches!(digests_value, Some(Json::Obj(_))) {
        problems.push(format!("{label}-digests-missing"));
    }
    for key in EVIDENCE_BUNDLE_DIGESTS {
        let value = digests_value
            .and_then(|d| d.get(key))
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&value)) {
            problems.push(format!("{label}-digests-{key}-malformed"));
        }
        normalised_digests.insert((*key).to_string(), value);
    }
    normalised_files.sort_by(|a, b| a.name.cmp(&b.name));
    Some(BundleShape {
        files: normalised_files,
        digests: normalised_digests,
    })
}

pub fn read_evidence_manifest(manifest_path: &Path) -> Result<(Vec<u8>, String, Json), String> {
    let raw = fs::read(manifest_path).map_err(|error| error.to_string())?;
    let digest = crate::tools::sha256::hex(&raw);
    let parsed = json::parse_exact(&raw).map_err(|error| format!("invalid-json:{error}"))?;
    Ok((raw, digest, parsed))
}

fn record_bundle_digest_problem(record: &Json, digests: &BTreeMap<String, String>) -> String {
    let obj = record.get("object").filter(|v| matches!(v, Json::Obj(_)));
    let statement = record
        .get("statement")
        .filter(|v| matches!(v, Json::Obj(_)));
    let certificate = record
        .get("certificate")
        .filter(|v| matches!(v, Json::Obj(_)));
    let pairs = [
        (
            "object_sha256",
            obj.and_then(|o| o.get("sha256"))
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
        ),
        (
            "statement_file_sha256",
            statement
                .and_then(|s| s.get("frozen_sha256"))
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
        ),
        (
            "conclusion_sha256",
            statement
                .and_then(|s| s.get("expected_conclusion_sha256"))
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
        ),
        (
            "answer_sha256",
            certificate
                .and_then(|c| c.get("answer_sha256"))
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
        ),
    ];
    for (key, record_value) in pairs {
        let bundle_value = digests.get(key).cloned().unwrap_or_default();
        if bundle_value != record_value {
            return format!(
                "evidence-bundle-digest-disagrees-with-record:{key}:bundle={bundle_value}:record={record_value}"
            );
        }
    }
    let certificate_conclusion = certificate
        .and_then(|c| c.get("conclusion_sha256"))
        .map(eu::json_or_empty_str)
        .unwrap_or_default();
    let bundle_conclusion = digests
        .get("conclusion_sha256")
        .cloned()
        .unwrap_or_default();
    if bundle_conclusion != certificate_conclusion {
        return format!(
            "evidence-bundle-digest-disagrees-with-certificate:conclusion_sha256:bundle={bundle_conclusion}:record={certificate_conclusion}"
        );
    }
    String::new()
}

fn manifest_inside(root: &Path, manifest_abs: &Path) -> bool {
    let root_abs = gov_util::abspath(root);
    let manifest_abs = gov_util::abspath(manifest_abs);
    manifest_abs.starts_with(&root_abs)
}

pub fn evidence_bundle_block(
    ctx: &eu::EvidenceContext,
    record: &Json,
    bundle_dir: &str,
    manifest_path: &str,
) -> Result<Json, String> {
    let mut problems: Vec<String> = Vec::new();
    let root = gov_util::abspath(Path::new(bundle_dir));
    if !root.is_dir() {
        return Err(format!(
            "evidence-bundle-missing-directory:{}",
            eu::repo_relative(&ctx.root, &root)
        ));
    }
    let manifest_abs = gov_util::abspath(Path::new(manifest_path));
    if !manifest_inside(&root, &manifest_abs) {
        return Err("evidence-bundle-manifest-outside-bundle".to_string());
    }
    let (_raw, manifest_sha, manifest) = match read_evidence_manifest(&manifest_abs) {
        Ok(value) => value,
        Err(error) => {
            if let Some(rest) = error.strip_prefix("invalid-json:") {
                return Err(format!("evidence-bundle-manifest-invalid-json:{rest}"));
            }
            return Err(format!("evidence-bundle-manifest-unreadable:{error}"));
        }
    };
    let shape = check_evidence_bundle_shape(&manifest, "evidence-bundle-manifest", &mut problems);
    if !problems.is_empty() || shape.is_none() {
        return Err(problems
            .first()
            .cloned()
            .unwrap_or_else(|| "evidence-bundle-manifest-invalid".to_string()));
    }
    let shape = shape.unwrap();
    let manifest_task = manifest
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let record_task = record
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if manifest_task != record_task {
        return Err(format!(
            "evidence-bundle-manifest-task-mismatch:manifest={}:record={}",
            gov_util::py_repr(&manifest_task),
            gov_util::py_repr(&record_task)
        ));
    }
    let digest_problem = record_bundle_digest_problem(record, &shape.digests);
    if !digest_problem.is_empty() {
        return Err(digest_problem);
    }
    let mut bundle_problems = bundle_role_problems(&root, &manifest, &shape, Some(record));
    bundle_problems.extend(bundle_member_problems(&root, &shape.files));
    if let Some(problem) = bundle_problems.first() {
        return Err(problem.clone());
    }
    let created = manifest
        .get("created_utc")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let manifest_rel = gov_util::relpath(&manifest_abs, &root)
        .to_string_lossy()
        .replace('\\', "/");
    Ok(Json::object([
        ("schema", Json::Str(EVIDENCE_BUNDLE_SCHEMA.to_string())),
        ("root", Json::Str(eu::repo_relative(&ctx.root, &root))),
        ("manifest", Json::Str(manifest_rel)),
        ("manifest_sha256", Json::Str(manifest_sha)),
        ("created_utc", Json::Str(created)),
        ("files", shape.files_json()),
        ("digests", shape.digests_json()),
    ]))
}

pub fn validate_evidence_bundle(
    ctx: &eu::EvidenceContext,
    record: &Json,
    record_path: &Path,
    problems: &mut Vec<String>,
) {
    if !matches!(record, Json::Obj(_)) {
        return;
    }
    let bundle = record.get("evidence_bundle");
    if bundle.is_none() || bundle.map(Json::is_null).unwrap_or(false) {
        return;
    }
    let Some(bundle) = bundle else {
        return;
    };
    if !matches!(bundle, Json::Obj(_)) {
        problems.push("evidence-bundle-not-an-object".to_string());
        return;
    }
    let root_name = bundle
        .get("root")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let manifest_name = bundle
        .get("manifest")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if root_name.is_empty() {
        problems.push("evidence-bundle-root-missing".to_string());
        return;
    }
    let root = eu::resolve_construction_evidence(&ctx.root, record_path, &root_name);
    if !root.is_dir() {
        problems.push(format!("evidence-bundle-root-missing:{root_name}"));
        return;
    }
    if manifest_name.is_empty() {
        problems.push("evidence-bundle-manifest-missing".to_string());
        return;
    }
    let claimed_manifest_sha = bundle
        .get("manifest_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&claimed_manifest_sha)) {
        problems.push("evidence-bundle-manifest-sha256-malformed".to_string());
        return;
    }
    let root_abs = gov_util::abspath(&root);
    let manifest_abs = gov_util::abspath(&root.join(&manifest_name));
    if !manifest_abs.starts_with(&root_abs) {
        problems.push("evidence-bundle-manifest-outside-bundle".to_string());
        return;
    }
    if !manifest_abs.is_file() {
        problems.push(format!("evidence-bundle-manifest-missing:{manifest_name}"));
        return;
    }
    let actual_manifest_sha = match eu::file_sha256(&manifest_abs) {
        Ok(value) => value,
        Err(error) => {
            problems.push(format!("evidence-bundle-manifest-unreadable:{error}"));
            return;
        }
    };
    if actual_manifest_sha != claimed_manifest_sha {
        problems.push(format!(
            "evidence-bundle-manifest-sha256-mismatch:claimed={claimed_manifest_sha}:actual={actual_manifest_sha}"
        ));
        return;
    }
    let manifest_bytes = match fs::read(&manifest_abs) {
        Ok(bytes) => bytes,
        Err(error) => {
            problems.push(format!("evidence-bundle-manifest-unreadable:{error}"));
            return;
        }
    };
    let manifest = match json::parse_exact(&manifest_bytes) {
        Ok(value) => value,
        Err(error) => {
            problems.push(format!("evidence-bundle-manifest-unreadable:{error}"));
            return;
        }
    };
    let mut manifest_problems = Vec::new();
    let manifest_shape = check_evidence_bundle_shape(
        &manifest,
        "evidence-bundle-manifest",
        &mut manifest_problems,
    );
    problems.extend(manifest_problems.iter().cloned());
    if !manifest_problems.is_empty() || manifest_shape.is_none() {
        return;
    }
    let manifest_shape = manifest_shape.unwrap();
    let mut block_problems = Vec::new();
    let block_shape =
        check_evidence_bundle_shape(bundle, "evidence-bundle-block", &mut block_problems);
    problems.extend(block_problems.iter().cloned());
    if !block_problems.is_empty() || block_shape.is_none() {
        return;
    }
    let block_shape = block_shape.unwrap();
    if block_shape != manifest_shape {
        problems.push("evidence-bundle-block-disagrees-with-manifest".to_string());
        return;
    }
    let manifest_task = manifest
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let record_task = record
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    if manifest_task != record_task {
        problems.push("evidence-bundle-manifest-task-mismatch".to_string());
    }
    let digest_problem = record_bundle_digest_problem(record, &manifest_shape.digests);
    if !digest_problem.is_empty() {
        problems.push(digest_problem);
    }
    problems.extend(bundle_role_problems(
        &root,
        &manifest,
        &manifest_shape,
        Some(record),
    ));
    problems.extend(bundle_member_problems(&root, &manifest_shape.files));
}

pub fn check_bundle_lines(
    ctx: &eu::EvidenceContext,
    bundle_dir: &str,
    manifest_path: &str,
) -> (i32, Vec<String>) {
    let mut lines: Vec<String> = Vec::new();
    let root = gov_util::abspath(Path::new(bundle_dir));
    if !root.is_dir() {
        lines.push(format!(
            "evidence_bundle {}",
            eu::repo_relative(&ctx.root, &root)
        ));
        lines.push("refused 1".to_string());
        lines.push(format!(
            "  refuse evidence-bundle-missing-directory:{}",
            eu::repo_relative(&ctx.root, &root)
        ));
        return (2, lines);
    }
    let manifest_abs = gov_util::abspath(Path::new(manifest_path));
    if !manifest_inside(&root, &manifest_abs) {
        lines.push(format!(
            "evidence_bundle {}",
            eu::repo_relative(&ctx.root, &root)
        ));
        lines.push("refused 1".to_string());
        lines.push("  refuse evidence-bundle-manifest-outside-bundle".to_string());
        return (2, lines);
    }
    let (_raw, manifest_sha, manifest) = match read_evidence_manifest(&manifest_abs) {
        Ok(value) => value,
        Err(error) => {
            lines.push(format!(
                "evidence_bundle {}",
                eu::repo_relative(&ctx.root, &root)
            ));
            lines.push("refused 1".to_string());
            if let Some(rest) = error.strip_prefix("invalid-json:") {
                lines.push(format!(
                    "  refuse evidence-bundle-manifest-invalid-json:{rest}"
                ));
            } else {
                lines.push(format!(
                    "  refuse evidence-bundle-manifest-unreadable:{error}"
                ));
            }
            return (2, lines);
        }
    };
    let mut shape_problems = Vec::new();
    let shape =
        check_evidence_bundle_shape(&manifest, "evidence-bundle-manifest", &mut shape_problems);
    let mut problems = shape_problems.clone();
    if let Some(shape) = &shape {
        problems.extend(bundle_role_problems(&root, &manifest, shape, None));
        problems.extend(bundle_member_problems(&root, &shape.files));
    }
    lines.push(format!(
        "evidence_bundle {}",
        eu::repo_relative(&ctx.root, &root)
    ));
    lines.push(format!(
        "  manifest {} sha256 {manifest_sha}",
        gov_util::relpath(&manifest_abs, &root)
            .to_string_lossy()
            .replace('\\', "/")
    ));
    if let Some(shape) = &shape {
        lines.push(format!("  files {}", shape.files.len()));
    }
    if !problems.is_empty() {
        lines.push("refused 1".to_string());
        for problem in problems {
            lines.push(format!("  refuse {problem}"));
        }
        return (1, lines);
    }
    lines.push("admitted 1".to_string());
    (0, lines)
}

pub fn check_bundle(ctx: &eu::EvidenceContext, bundle_dir: &str, manifest_path: &str) -> i32 {
    let (rc, lines) = check_bundle_lines(ctx, bundle_dir, manifest_path);
    for line in lines {
        println!("{line}");
    }
    rc
}
