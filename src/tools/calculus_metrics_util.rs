//! Shared helpers for the calculus-metrics Rust ports (T11.131.7a).
//! **Not on the verdict path.**

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

use crate::tools::gov_util;
use crate::tools::sha256;

pub fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

pub fn git_show(root: &PathBuf, reference: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let output = Command::new("git")
        .args([
            "--no-optional-locks",
            "-C",
            &root.display().to_string(),
            "show",
            &format!("{reference}:{path}"),
        ])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Ok(None);
    }
    Ok(Some(output.stdout))
}

pub fn rev_parse(root: &PathBuf, reference: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args([
            "--no-optional-locks",
            "-C",
            &root.display().to_string(),
            "rev-parse",
            "--verify",
            reference,
        ])
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(stderr);
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn text_of(data: Option<&[u8]>) -> Result<Option<String>, String> {
    match data {
        None => Ok(None),
        Some(bytes) => std::str::from_utf8(bytes)
            .map(|text| Some(text.to_string()))
            .map_err(|error| format!("decode error: {error}")),
    }
}

pub fn line_count(text: Option<&str>) -> u64 {
    match text {
        None => 0,
        Some(text) => gov_util::splitlines_py(text).len() as u64,
    }
}

pub fn byte_count(text: Option<&str>) -> u64 {
    match text {
        None => 0,
        Some(text) => text.as_bytes().len() as u64,
    }
}

pub fn digest(text: Option<&str>) -> Option<String> {
    text.map(|text| sha256::hex(text.as_bytes()))
}

/// Python `DECL_RE.findall`: `(?m)^\s*pub\s+(?:(const)\s+)?(fn|struct|enum)\s+([A-Za-z0-9_]+)`.
pub fn primitive_declarations(text: Option<&str>) -> Vec<(String, String)> {
    let Some(text) = text else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let rest = line.trim_start();
        let Some(rest) = rest.strip_prefix("pub") else {
            continue;
        };
        if !rest.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        // Python `\s*` after const can span only within the line for our
        // anchors, and `\s+` requires at least one whitespace character.
        let mut s = rest.trim_start();
        let mut is_const = false;
        if let Some(after_const) = s.strip_prefix("const") {
            if after_const.starts_with(|c: char| c.is_whitespace()) {
                is_const = true;
                s = after_const.trim_start();
            }
        }
        let Some((kind, after_kind)) = ["struct", "enum", "fn"]
            .iter()
            .find_map(|kind| s.strip_prefix(kind).map(|rest| (*kind, rest)))
        else {
            continue;
        };
        let Some(after_kind) = after_kind.strip_prefix(|c: char| c.is_whitespace()) else {
            continue;
        };
        let after_kind = after_kind.trim_start();
        let name: String = after_kind
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        let reported_kind = if is_const {
            "const fn".to_string()
        } else {
            kind.to_string()
        };
        found.push((reported_kind, name));
    }
    found.sort();
    found
}

/// Python `len(IMPORT_RE.findall(text))` for a `use super::<module>` pattern.
pub fn count_super_imports(text: Option<&str>, module: &str) -> u64 {
    let Some(text) = text else {
        return 0;
    };
    let needle = format!("super::{module}");
    let mut count = 0u64;
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let rest = line.trim_start();
        let Some(rest) = rest.strip_prefix("use") else {
            continue;
        };
        if !rest.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let rest = rest.trim_start();
        let Some(after) = rest.strip_prefix(&needle) else {
            continue;
        };
        if after.starts_with("::") {
            count += 1;
        } else if after.trim_start().starts_with(';') {
            count += 1;
        }
    }
    count
}

pub fn primitive_call_sites(text: Option<&str>, calls: &[&str]) -> (Vec<(String, u64)>, u64) {
    match text {
        None => (
            calls.iter().map(|name| ((*name).to_string(), 0)).collect(),
            0,
        ),
        Some(text) => {
            let mut out = Vec::new();
            let mut total = 0u64;
            for name in calls {
                let count = text.matches(name).count() as u64;
                total += count;
                out.push(((*name).to_string(), count));
            }
            (out, total)
        }
    }
}

/// Python `OCAML_DEF_RE.findall`: `(?m)^let\s+(fwd_|cmr_|FWD_|CMR_)([A-Za-z0-9_]+)\b`.
pub fn ocaml_prefixed_defs(text: Option<&str>) -> (u64, Vec<String>) {
    let Some(text) = text else {
        return (0, Vec::new());
    };
    let mut count = 0u64;
    let mut suffixes: BTreeSet<String> = BTreeSet::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let Some(rest) = line.strip_prefix("let") else {
            continue;
        };
        if !rest.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let rest = rest.trim_start();
        let Some((prefix, after_prefix)) = ["fwd_", "cmr_", "FWD_", "CMR_"]
            .iter()
            .find_map(|prefix| rest.strip_prefix(prefix).map(|rest| (*prefix, rest)))
        else {
            continue;
        };
        let _ = prefix;
        let suffix: String = after_prefix
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if suffix.is_empty() {
            continue;
        }
        count += 1;
        suffixes.insert(suffix);
    }
    (count, suffixes.into_iter().collect())
}
