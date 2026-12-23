//! Native fixture refresh with a mandatory written reason per file (T11.136.7).
//! **Not on the verdict path.**
//!
//! A refresh is never implicit: the caller must supply a manifest with one
//! entry per target and choose `--check` or `--apply`. Every entry requires a
//! relative `target` under `tests/fixtures/`, exactly one of `source` (a
//! relative path inside the repository root) or `content`, and a non-empty
//! written `reason`. Protected paths (`.bench/**`, answer texts, the
//! proof-consultation log) and Python files are refused for both sources and
//! targets. All entries are validated and read before any target is written.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.fixture-refresh-manifest/1";
pub const TASK: &str = "T11.136.7";
pub const DEFAULT_MANIFEST_REL: &str = "research/fixture-refresh-manifest.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshEntry {
    pub target: String,
    pub source: Option<String>,
    pub content: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct PlannedRefresh {
    pub entry: RefreshEntry,
    pub desired: Vec<u8>,
    pub current: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct AppliedRefresh {
    pub target: String,
    pub reason: String,
    pub sha256: String,
    pub bytes: usize,
    pub action: &'static str,
}

fn clean_relative_components(rel: &str) -> Result<Vec<String>, String> {
    if rel.is_empty() || rel.trim() != rel {
        return Err(format!(
            "path must be non-empty without surrounding whitespace: {rel:?}"
        ));
    }
    if rel.starts_with('/') || rel.contains('\\') || rel.contains('\0') {
        return Err(format!("path must be a clean relative path: {rel:?}"));
    }
    let mut parts = Vec::new();
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(value) => {
                let text = value
                    .to_str()
                    .ok_or_else(|| format!("path is not valid UTF-8: {rel:?}"))?;
                if text.is_empty() {
                    return Err(format!("path has an empty component: {rel:?}"));
                }
                parts.push(text.to_string());
            }
            Component::CurDir
            | Component::ParentDir
            | Component::RootDir
            | Component::Prefix(_) => {
                return Err(format!(
                    "path must not contain '.', '..', a root or a prefix: {rel:?}"
                ));
            }
        }
    }
    if parts.is_empty() {
        return Err(format!("path has no components: {rel:?}"));
    }
    Ok(parts)
}

/// Validate a manifest path. Protected paths and `.py` files are refused.
pub fn validate_path_for_refresh(rel: &str, require_fixture_target: bool) -> Result<(), String> {
    let parts = clean_relative_components(rel)?;
    let normalized = parts.join("/");
    let lower = normalized.to_ascii_lowercase();
    if lower.ends_with(".py") {
        return Err(format!(
            "Python path is forbidden in fixture refresh: {normalized}"
        ));
    }
    if lower == ".bench"
        || lower.starts_with(".bench/")
        || parts.iter().any(|part| part.eq_ignore_ascii_case(".bench"))
    {
        return Err(format!("protected .bench path is forbidden: {normalized}"));
    }
    if lower == "research/axis-a/proof-consultations.jsonl"
        || lower.ends_with("/proof-consultations.jsonl")
    {
        return Err(format!(
            "protected proof-consultations path is forbidden: {normalized}"
        ));
    }
    if lower == "answer.fed"
        || lower.ends_with("/answer.fed")
        || lower == "answer.txt"
        || lower.ends_with("/answer.txt")
    {
        return Err(format!(
            "protected answer text path is forbidden: {normalized}"
        ));
    }
    if lower.starts_with("research/axis-a/observations/") && lower.ends_with("answer.fed") {
        return Err(format!(
            "protected answer text path is forbidden: {normalized}"
        ));
    }
    if require_fixture_target && !normalized.starts_with("tests/fixtures/") {
        return Err(format!(
            "fixture refresh targets must be under tests/fixtures/: {normalized}"
        ));
    }
    Ok(())
}

fn require_string<'a>(
    obj: &'a std::collections::BTreeMap<String, Json>,
    key: &str,
    idx: usize,
) -> Result<&'a str, String> {
    obj.get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| format!("refreshes[{idx}]: missing or non-string field {key}"))
}

fn optional_string<'a>(
    obj: &'a std::collections::BTreeMap<String, Json>,
    key: &str,
    idx: usize,
) -> Result<Option<&'a str>, String> {
    match obj.get(key) {
        None => Ok(None),
        Some(Json::Str(value)) => Ok(Some(value.as_str())),
        Some(_) => Err(format!("refreshes[{idx}]: field {key} must be a string")),
    }
}

/// Parse and validate a refresh manifest. Any missing or empty reason, missing
/// source/content, both source and content, duplicate target, protected path
/// or `.py` path is refused.
pub fn parse_manifest(bytes: &[u8]) -> Result<Vec<RefreshEntry>, String> {
    let doc = json::parse(bytes).map_err(|error| format!("manifest is not valid JSON: {error}"))?;
    let root = doc
        .as_obj()
        .ok_or_else(|| "manifest root must be a JSON object".to_string())?;
    match root.get("schema").and_then(Json::as_str) {
        Some(SCHEMA) => {}
        other => return Err(format!("manifest schema must be {SCHEMA:?}, got {other:?}")),
    }
    if let Some(task) = root.get("task") {
        if task.as_str() != Some(TASK) {
            return Err(format!(
                "manifest task must be {TASK:?}, got {:?}",
                task.as_str()
            ));
        }
    }
    let refreshes = root
        .get("refreshes")
        .and_then(Json::as_array)
        .ok_or_else(|| "manifest requires a refreshes array".to_string())?;
    if refreshes.is_empty() {
        return Err("manifest refreshes array must not be empty".to_string());
    }
    let mut seen = BTreeSet::new();
    let mut entries = Vec::with_capacity(refreshes.len());
    for (idx, item) in refreshes.iter().enumerate() {
        let obj = item
            .as_obj()
            .ok_or_else(|| format!("refreshes[{idx}] must be an object"))?;
        let target = require_string(obj, "target", idx)?.to_string();
        validate_path_for_refresh(&target, true)
            .map_err(|error| format!("refreshes[{idx}].target: {error}"))?;
        if !seen.insert(target.clone()) {
            return Err(format!("duplicate refresh target: {target}"));
        }
        let reason = require_string(obj, "reason", idx)?.trim().to_string();
        if reason.is_empty() {
            return Err(format!(
                "refreshes[{idx}]: a non-empty written reason is required for {target}"
            ));
        }
        let source = optional_string(obj, "source", idx)?.map(str::to_string);
        let content = optional_string(obj, "content", idx)?.map(str::to_string);
        match (source.as_deref(), content.as_deref()) {
            (Some(_), Some(_)) => {
                return Err(format!(
                    "refreshes[{idx}]: specify exactly one of source or content for {target}"
                ))
            }
            (None, None) => {
                return Err(format!(
                    "refreshes[{idx}]: specify source or content for {target}"
                ))
            }
            (Some(source_path), None) => {
                validate_path_for_refresh(source_path, false)
                    .map_err(|error| format!("refreshes[{idx}].source: {error}"))?;
            }
            (None, Some(_)) => {}
        }
        entries.push(RefreshEntry {
            target,
            source,
            content,
            reason,
        });
    }
    Ok(entries)
}

fn checked_path(root: &Path, rel: &str, kind: &str) -> Result<PathBuf, String> {
    let root_canon = fs::canonicalize(root)
        .map_err(|error| format!("cannot canonicalise root {}: {error}", root.display()))?;
    let candidate = root.join(rel);
    if let Ok(meta) = fs::symlink_metadata(&candidate) {
        if meta.file_type().is_symlink() {
            return Err(format!("{kind} symlink is refused: {rel}"));
        }
    }
    let check_base = if candidate.exists() {
        candidate.clone()
    } else {
        candidate
            .parent()
            .filter(|parent| parent.exists())
            .map(Path::to_path_buf)
            .ok_or_else(|| format!("{kind} parent directory is missing: {rel}"))?
    };
    let canonical = fs::canonicalize(&check_base)
        .map_err(|error| format!("cannot resolve {kind} {rel}: {error}"))?;
    if !canonical.starts_with(&root_canon) {
        return Err(format!("{kind} escapes repository root: {rel}"));
    }
    Ok(candidate)
}

/// Validate all paths and read all desired bytes before any write. This makes
/// a refresh atomic at the manifest level: a bad entry prevents every write.
pub fn plan_refresh(root: &Path, manifest_bytes: &[u8]) -> Result<Vec<PlannedRefresh>, String> {
    let entries = parse_manifest(manifest_bytes)?;
    let mut planned = Vec::with_capacity(entries.len());
    for entry in entries {
        let target_path = checked_path(root, &entry.target, "target")?;
        if target_path.exists() && !target_path.is_file() {
            return Err(format!("target is not a regular file: {}", entry.target));
        }
        let desired = match (&entry.source, &entry.content) {
            (Some(source), None) => {
                let source_path = checked_path(root, source, "source")?;
                if !source_path.is_file() {
                    return Err(format!("source file is missing: {source}"));
                }
                fs::read(&source_path)
                    .map_err(|error| format!("cannot read source {source}: {error}"))?
            }
            (None, Some(content)) => content.as_bytes().to_vec(),
            _ => {
                return Err(format!(
                    "internal error: source/content for {}",
                    entry.target
                ))
            }
        };
        let current = if target_path.is_file() {
            Some(
                fs::read(&target_path)
                    .map_err(|error| format!("cannot read target {}: {error}", entry.target))?,
            )
        } else {
            None
        };
        planned.push(PlannedRefresh {
            entry,
            desired,
            current,
        });
    }
    Ok(planned)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("target has no parent: {}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| format!("target has no file name: {}", path.display()))?;
    let tmp = parent.join(format!(
        ".{name}.fixture_refresh.{}.tmp",
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|error| format!("cannot write {}: {error}", tmp.display()))?;
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot replace {}: {error}", path.display()));
    }
    Ok(())
}

/// Apply a validated manifest. Every entry is planned before the first write.
pub fn apply_refresh(root: &Path, manifest_bytes: &[u8]) -> Result<Vec<AppliedRefresh>, String> {
    let planned = plan_refresh(root, manifest_bytes)?;
    let mut applied = Vec::with_capacity(planned.len());
    for item in planned {
        let target_path = root.join(&item.entry.target);
        let action = if item.current.as_deref() == Some(item.desired.as_slice()) {
            "unchanged"
        } else {
            write_atomic(&target_path, &item.desired)?;
            "updated"
        };
        applied.push(AppliedRefresh {
            target: item.entry.target,
            reason: item.entry.reason,
            sha256: sha256::hex(&item.desired),
            bytes: item.desired.len(),
            action,
        });
    }
    Ok(applied)
}

pub fn check_refresh(root: &Path, manifest_bytes: &[u8]) -> Result<Vec<(String, bool)>, String> {
    let planned = plan_refresh(root, manifest_bytes)?;
    Ok(planned
        .into_iter()
        .map(|item| {
            let matches = item.current.as_deref() == Some(item.desired.as_slice());
            (item.entry.target, matches)
        })
        .collect())
}

fn usage() -> &'static str {
    "usage: fixture_refresh --root DIR [--manifest PATH] (--check | --apply)\n\
     A manifest entry requires target (tests/fixtures/...), exactly one of\n\
     source or content, and a non-empty written reason. Protected paths and\n\
     .py files are refused. Without --apply or --check nothing is written."
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut manifest = PathBuf::from(DEFAULT_MANIFEST_REL);
    let mut check = false;
    let mut apply = false;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("fixture_refresh: --root needs a directory");
                    return 2;
                };
                root = PathBuf::from(value);
                index += 2;
            }
            "--manifest" => {
                let Some(value) = argv.get(index + 1) else {
                    eprintln!("fixture_refresh: --manifest needs a path");
                    return 2;
                };
                manifest = PathBuf::from(value);
                index += 2;
            }
            "--check" => {
                check = true;
                index += 1;
            }
            "--apply" => {
                apply = true;
                index += 1;
            }
            "-h" | "--help" => {
                println!("{}", usage());
                return 0;
            }
            other => {
                eprintln!("fixture_refresh: unknown argument {other}\n{}", usage());
                return 2;
            }
        }
    }
    if check && apply {
        eprintln!("fixture_refresh: --check and --apply are mutually exclusive");
        return 2;
    }
    if !check && !apply {
        eprintln!(
            "fixture_refresh: refusing to refresh without an explicit --apply or --check\n{}",
            usage()
        );
        return 2;
    }
    let manifest_path = if manifest.is_absolute() {
        manifest
    } else {
        root.join(manifest)
    };
    let bytes = match fs::read(&manifest_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!(
                "fixture_refresh: cannot read manifest {}: {error}",
                manifest_path.display()
            );
            return 2;
        }
    };
    if check {
        let items = match check_refresh(&root, &bytes) {
            Ok(items) => items,
            Err(error) => {
                eprintln!("fixture_refresh: REFUSED {error}");
                return 2;
            }
        };
        let mut drift = 0usize;
        for (target, matches) in &items {
            if *matches {
                println!("fixture_refresh: OK target={target}");
            } else {
                drift += 1;
                println!("fixture_refresh: DRIFT target={target}");
            }
        }
        if drift > 0 {
            eprintln!("fixture_refresh: {drift} drifted target(s)");
            return 1;
        }
        println!(
            "fixture_refresh: OK entries={} manifest={}",
            items.len(),
            manifest_path.display()
        );
        return 0;
    }
    let applied = match apply_refresh(&root, &bytes) {
        Ok(applied) => applied,
        Err(error) => {
            eprintln!("fixture_refresh: REFUSED {error}");
            return 2;
        }
    };
    let mut updated = 0usize;
    let mut unchanged = 0usize;
    for item in &applied {
        if item.action == "updated" {
            updated += 1;
        } else {
            unchanged += 1;
        }
        println!(
            "fixture_refresh: {} target={} bytes={} sha256={}",
            item.action, item.target, item.bytes, item.sha256
        );
        println!("fixture_refresh: reason={}", item.reason);
    }
    println!(
        "fixture_refresh: applied entries={} updated={} unchanged={} manifest={}",
        applied.len(),
        updated,
        unchanged,
        manifest_path.display()
    );
    0
}
