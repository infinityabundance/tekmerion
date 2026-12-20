//! Shared helpers for the T11.131.7c benchmark-harness ports.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions, SubprocessOutput};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn repo_root() -> PathBuf {
    let raw = std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    fs::canonicalize(&raw).unwrap_or(raw)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn find_in_path(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let path = PathBuf::from(program);
        return if path.is_file() { Some(path) } else { None };
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let base = std::env::temp_dir().join(format!("{prefix}{}-{counter}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).map_err(|e| format!("cannot create {}: {e}", base.display()))?;
    Ok(base)
}

pub fn temp_file(suffix: &str) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "tekmerion-t11-131-7c-{}-{}{}",
        std::process::id(),
        counter,
        suffix
    ))
}

pub fn run(command: &[String], cwd: &Path, timeout_s: u64) -> Result<SubprocessOutput, String> {
    let options = SubprocessOptions {
        cwd: Some(cwd.to_path_buf()),
        timeout_ms: Some(timeout_s * 1000),
        ..SubprocessOptions::default()
    };
    subprocess::run(command, &options).map_err(|error| error.message)
}

pub fn parse_json(text: &str) -> Result<J, String> {
    py_json::parse(text, ParseOptions::relaxed())
        .map_err(|error| format!("json decode error: {error:?}"))
}

pub fn parse_peak_rss(stderr: &str) -> Option<i64> {
    let needle = "peak_rss_kb=";
    let pos = stderr.find(needle)?;
    let rest = &stderr[pos + needle.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<i64>().ok()
    }
}

pub fn path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn py_bool_j(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

pub fn py_opt_str(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(J::Bool(true)) => "True".to_string(),
        Some(J::Bool(false)) => "False".to_string(),
        Some(J::Str(text)) => text.clone(),
        Some(J::Int(v)) => v.to_string(),
        Some(J::UInt(v)) => v.to_string(),
        Some(J::Float(v)) => crate::tools::measurement_util::py_float_repr(*v),
        Some(other) => other.py_str(),
    }
}

pub fn truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(flag)) => *flag,
        Some(J::Int(v)) => *v != 0,
        Some(J::UInt(v)) => *v != 0,
        Some(J::Float(v)) => *v != 0.0,
        Some(J::Str(text)) => !text.is_empty(),
        Some(J::Arr(items)) => !items.is_empty(),
        Some(J::Obj(items)) => !items.is_empty(),
        Some(J::IntKeyObj(items)) => !items.is_empty(),
        Some(J::BigInt(text)) => text != "0",
    }
}

pub fn get_path<'a>(value: &'a J, keys: &[&str]) -> Option<&'a J> {
    let mut current = value;
    for key in keys {
        current = current.get(key)?;
    }
    Some(current)
}

pub fn get_path_clone(value: &J, keys: &[&str]) -> J {
    get_path(value, keys).cloned().unwrap_or(J::Null)
}
