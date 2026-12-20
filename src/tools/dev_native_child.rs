//! Helpers for development demos that need to invoke a sibling native Rust
//! binary while capturing merged stdout/stderr (T11.131.7e).
//!
//! The Python prototypes ran `tools/evidence_dimensions.py` or
//! `tools/tekmerion_api.py` as subprocesses. The Rust ports invoke the native
//! binaries built alongside them instead; no Python runtime is involved.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use std::os::unix::process::{CommandExt, ExitStatusExt};

/// Repository root used by development demos: an explicit
/// `TEKMERION_REPO_ROOT` override when set, otherwise the compiled crate root.
pub fn repo_root() -> PathBuf {
    if let Ok(raw) = std::env::var("TEKMERION_REPO_ROOT") {
        if !raw.trim().is_empty() {
            if let Ok(resolved) = std::fs::canonicalize(&raw) {
                return resolved;
            }
            return PathBuf::from(raw);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(&manifest).unwrap_or(manifest)
}

/// Locate a native sibling binary. An explicit environment override
/// `TEKMERION_<NAME>_BIN` is honoured first (tests use it to point at Cargo's
/// `CARGO_BIN_EXE_*` path); then the current executable's directory (and its
/// parent when running from Cargo's `deps/` test-harness directory), then the
/// crate's `target/debug` and `target/release`, then `PATH`.
pub fn find_native_bin(name: &str) -> Result<PathBuf, String> {
    let env_key = format!(
        "TEKMERION_{}_BIN",
        name.to_ascii_uppercase().replace('-', "_")
    );
    if let Ok(raw) = std::env::var(&env_key) {
        if !raw.trim().is_empty() {
            let path = PathBuf::from(&raw);
            if path.is_file() {
                return Ok(path);
            }
            return Err(format!(
                "{env_key} points at a missing binary: {}",
                path.display()
            ));
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(name));
            if dir.file_name().and_then(|part| part.to_str()) == Some("deps") {
                if let Some(parent) = dir.parent() {
                    candidates.push(parent.join(name));
                }
            }
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest.join("target").join("debug").join(name));
    candidates.push(manifest.join("target").join("release").join(name));
    if let Some(found) = candidates.into_iter().find(|path| path.is_file()) {
        return Ok(found);
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in paths.split(':') {
            if dir.is_empty() {
                continue;
            }
            let path = Path::new(dir).join(name);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    Err(format!("cannot find native binary {name:?}"))
}

/// Run a native binary with `stdout` and `stderr` merged into one captured
/// stream, matching Python `subprocess.run(..., stdout=PIPE, stderr=STDOUT)`.
/// Returns `(returncode, decoded_output)`.
pub fn run_native_bin(
    name: &str,
    args: &[String],
    cwd: Option<&Path>,
) -> Result<(i32, String), String> {
    let path = find_native_bin(name)?;
    let mut command = Command::new(&path);
    command.args(args);
    if let Some(directory) = cwd {
        command.current_dir(directory);
    }
    command.stdout(Stdio::piped());
    unsafe {
        command.pre_exec(|| {
            if libc::dup2(libc::STDOUT_FILENO, libc::STDERR_FILENO) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let output = command
        .output()
        .map_err(|error| format!("cannot run {}: {error}", path.display()))?;
    let code = output
        .status
        .code()
        .unwrap_or_else(|| -output.status.signal().unwrap_or(0));
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok((code, text))
}
