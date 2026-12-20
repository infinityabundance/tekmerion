//! Native port of `tools/validate_barrier_manifest.py` (T11.131.6).
//! **Not on the verdict path.**

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;

use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const COLLECTION_KEYS: &[&str] = &["allow", "allow_rw", "deny"];
pub const OPTIONAL_KEYS: &[&str] = &["note", "run_id"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError(pub String);

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManifestSets {
    pub allow: Vec<String>,
    pub allow_rw: Vec<String>,
    pub deny: Vec<String>,
}

fn py_type_name(value: &Json) -> &'static str {
    match value {
        Json::Null => "NoneType",
        Json::Bool(_) => "bool",
        Json::Num(_) => "float",
        Json::Int(_) | Json::UInt(_) => "int",
        Json::Str(_) => "str",
        Json::Arr(_) => "list",
        Json::Obj(_) => "dict",
    }
}

fn canon(path: &str) -> String {
    gov_util::realpath_string(Path::new(path))
}

fn is_within(child: &str, parent: &str) -> bool {
    if child == parent {
        return true;
    }
    let prefix = format!("{}/", parent.trim_end_matches('/'));
    child.starts_with(&prefix)
}

fn dedupe(items: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn check_collection(
    doc: &Json,
    key: &str,
    required: bool,
    require_nonempty: bool,
) -> Result<Vec<String>, ManifestError> {
    let Some(value) = doc.get(key) else {
        if required {
            return Err(ManifestError(format!(
                "missing required key {}",
                gov_util::py_repr(key)
            )));
        }
        return Ok(Vec::new());
    };
    let Json::Arr(items) = value else {
        return Err(ManifestError(format!(
            "key {} must be a list, got {}",
            gov_util::py_repr(key),
            py_type_name(value)
        )));
    };
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let Json::Str(text) = item else {
            return Err(ManifestError(format!(
                "{key}[{index}] must be a string, got {}",
                py_type_name(item)
            )));
        };
        if !text.starts_with('/') {
            return Err(ManifestError(format!(
                "{key}[{index}] = {} is not an absolute path (must start with '/')",
                gov_util::py_repr(text)
            )));
        }
        out.push(canon(text));
    }
    if require_nonempty && out.is_empty() {
        return Err(ManifestError(format!(
            "key {} must not be empty (a run must allow at least one path)",
            gov_util::py_repr(key)
        )));
    }
    Ok(out)
}

pub fn validate_manifest(doc: &Json) -> Result<ManifestSets, ManifestError> {
    let Json::Obj(map) = doc else {
        return Err(ManifestError(format!(
            "manifest must be a JSON object, got {}",
            py_type_name(doc)
        )));
    };
    let allowed: BTreeSet<&str> = COLLECTION_KEYS
        .iter()
        .chain(OPTIONAL_KEYS.iter())
        .copied()
        .collect();
    let unknown: Vec<String> = map
        .keys()
        .filter(|key| !allowed.contains(key.as_str()))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        return Err(ManifestError(format!(
            "unknown key(s): {}",
            unknown.join(", ")
        )));
    }
    let allow = check_collection(doc, "allow", true, true)?;
    let allow_rw = check_collection(doc, "allow_rw", false, false)?;
    let deny = check_collection(doc, "deny", false, false)?;
    for allow_path in allow.iter().chain(allow_rw.iter()) {
        for deny_path in &deny {
            if is_within(allow_path, deny_path) {
                return Err(ManifestError(format!(
                    "allow path {allow_path} is inside deny path {deny_path}"
                )));
            }
            if is_within(deny_path, allow_path) {
                return Err(ManifestError(format!(
                    "deny path {deny_path} is inside allow path {allow_path}"
                )));
            }
        }
    }
    Ok(ManifestSets {
        allow: dedupe(allow),
        allow_rw: dedupe(allow_rw),
        deny: dedupe(deny),
    })
}

pub fn load_manifest(path: &Path) -> Result<(ManifestSets, String), ManifestError> {
    let raw = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(ManifestError(format!(
                "manifest file not found: {}",
                path.display()
            )))
        }
        Err(error) => {
            return Err(ManifestError(format!(
                "cannot read manifest {}: {error}",
                path.display()
            )))
        }
    };
    let digest = sha256::hex(&raw);
    let text = match std::str::from_utf8(&raw) {
        Ok(text) => text,
        Err(error) => {
            return Err(ManifestError(format!(
                "manifest {} is not valid UTF-8: {error}",
                path.display()
            )))
        }
    };
    let doc = json::parse_exact(text.as_bytes()).map_err(|error| {
        ManifestError(format!(
            "manifest {} is not valid JSON: {error}",
            path.display()
        ))
    })?;
    Ok((validate_manifest(&doc)?, digest))
}

fn emit_nul(sets: &ManifestSets, digest: &str) -> Result<(), String> {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut write_record = |record: &[u8], value: &[u8]| -> Result<(), String> {
        out.write_all(record)
            .and_then(|_| out.write_all(b"\0"))
            .and_then(|_| out.write_all(value))
            .and_then(|_| out.write_all(b"\0"))
            .map_err(|error| error.to_string())
    };
    write_record(b"S", digest.as_bytes())?;
    for (record, key) in [
        (b"A", &sets.allow),
        (b"R", &sets.allow_rw),
        (b"D", &sets.deny),
    ] {
        for path in key {
            write_record(record, path.as_bytes())?;
        }
    }
    out.flush().map_err(|error| error.to_string())
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut args: Vec<&String> = argv.iter().collect();
    let mut nul = false;
    if args.first().map(|s| s.as_str()) == Some("--nul") {
        nul = true;
        args.remove(0);
    }
    if args.len() != 1 {
        eprintln!("usage: validate_barrier_manifest.py [--nul] <manifest.json>");
        return 2;
    }
    let path = Path::new(args[0].as_str());
    let (sets, digest) = match load_manifest(path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("validate_barrier_manifest: refused: {error}");
            return 2;
        }
    };
    if nul {
        if let Err(error) = emit_nul(&sets, &digest) {
            eprintln!("validate_barrier_manifest: refused: {error}");
            return 2;
        }
    } else {
        println!("OK");
    }
    0
}
