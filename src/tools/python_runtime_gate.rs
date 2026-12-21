//! No-new-Python / no-Python-runtime gate for active repository callers
//! (T11.131.8a). **Not on the verdict path.**
//!
//! `port_inventory --check` refuses an unclassified or stale `.py` file. This
//! gate complements it by scanning the live, executable surfaces — `.githooks/`,
//! `tools/*.sh`, `tests/*.sh`, `.github/workflows/`, `README.md` and `Makefile`
//! when present — for Python runtime invocations.
//!
//! Rules:
//! * an invocation of a `.py` tool whose native Rust binary exists
//!   (`src/bin/<stem>.rs`) is always refused with
//!   `python-invocation-native-available`;
//! * a `python3 -m unittest` or `python3 tests/...` invocation is refused with
//!   `python-test-invocation`;
//! * any other Python runtime invocation is refused with
//!   `python-runtime-invocation` unless it matches an explicit, documented
//!   legacy exception (exact path + exact line fragment + reason).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateProblem {
    pub code: &'static str,
    pub path: String,
    pub line: usize,
    pub message: String,
}

impl GateProblem {
    pub fn render(&self) -> String {
        format!(
            "{} {}:{}: {}",
            self.code, self.path, self.line, self.message
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyException {
    pub path: &'static str,
    pub fragment: &'static str,
    pub reason: &'static str,
}

/// Documented legacy inline-Python wrappers that have no corresponding native
/// binary yet. Direct `.py` tool callers and Python tests are NEVER exempt; this
/// list is limited to shell scripts whose embedded helper has not been ported.
pub const LEGACY_EXCEPTIONS: &[LegacyException] = &[
    LegacyException {
        path: "tools/sealed_jail_selftest.sh",
        fragment: "python3 - \"$repo\" \"$manifest\"",
        reason: "sealed-jail self-test manifest decode/attestation inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/sealed_jail_selftest.sh",
        fragment: "python3 - \"$repo\" \"$pop_manifest\"",
        reason: "sealed-jail self-test guard-manifest decode inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/sealed_jail_selftest.sh",
        fragment: "python3 - \"$repo\" \"$guard_manifest\"",
        reason: "sealed-jail self-test local attestation inline helper; no native replacement yet",
    },

    LegacyException {
        path: "tools/check_kernel_library.sh",
        fragment: "python3 - \"$JSON\"",
        reason: "kernel-library transcript comparison inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/check_kernel_library.sh",
        fragment: "python3 - \"$ROOT\"",
        reason: "kernel-library madd-library regeneration comparison inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/provenance_figures.sh",
        fragment: "exec python3 - \"$JSON\"",
        reason: "provenance figure renderer inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/provenance_profiles.sh",
        fragment: "exec python3 - \"$AUDIT\" \"$MEAS\" \"$MODE\"",
        reason: "provenance profile block generator inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/barrier_selfcheck.sh",
        fragment: "json.load(open(",
        reason: "barrier self-check log inspection inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/barrier_selfcheck.sh",
        fragment: "import socket",
        reason: "barrier self-check network-isolation probes use the system Python interpreter available inside the barrier view",
    },
    LegacyException {
        path: "tools/residual_capture.sh",
        fragment: "python3 retrieve-problem.py retrieve",
        reason: "external s2n-bignum bench retrieval script (not repository Python tooling)",
    },
    LegacyException {
        path: "tools/residual_capture.sh",
        fragment: "python3 - \"$proof\" \"$theorem\" \"$wd/prefix.ml\"",
        reason: "retrospective residual prefix extraction inline helper; no native replacement yet",
    },
    LegacyException {
        path: "tools/run_traces.sh",
        fragment: "python3 \"$TT/remove-linenum-dirs.py\"",
        reason: "external tracer-tools helper under .bench (not repository Python tooling)",
    },
];

#[derive(Debug, Clone, Default)]
pub struct GateResult {
    pub scanned_files: usize,
    pub scanned_lines: usize,
    pub problems: Vec<GateProblem>,
    pub exceptions: Vec<(String, usize, String)>,
}

impl GateResult {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }

    pub fn summary(&self) -> String {
        if self.ok() {
            format!(
                "PYTHON_RUNTIME_GATE_OK files={} lines={} exceptions={}",
                self.scanned_files,
                self.scanned_lines,
                self.exceptions.len()
            )
        } else {
            let codes: BTreeSet<&str> = self.problems.iter().map(|p| p.code).collect();
            format!(
                "PYTHON_RUNTIME_GATE_FAIL files={} lines={} problems={} codes={} exceptions={}",
                self.scanned_files,
                self.scanned_lines,
                self.problems.len(),
                codes.into_iter().collect::<Vec<_>>().join(","),
                self.exceptions.len()
            )
        }
    }
}

fn active_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut push_dir = |rel: &str, filter: &dyn Fn(&Path) -> bool| {
        let dir = root.join(rel);
        let Ok(read) = fs::read_dir(&dir) else {
            return;
        };
        let mut entries: Vec<PathBuf> = read
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && filter(path))
            .collect();
        entries.sort();
        files.extend(entries);
    };
    push_dir(".githooks", &|_| true);
    push_dir("tools", &|path| {
        path.extension().and_then(|e| e.to_str()) == Some("sh")
    });
    push_dir("tests", &|path| {
        path.extension().and_then(|e| e.to_str()) == Some("sh")
    });
    push_dir(".github/workflows", &|path| {
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("yml") | Some("yaml")
        )
    });
    for rel in ["README.md", "Makefile", "makefile", "GNUmakefile"] {
        let path = root.join(rel);
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    files.dedup();
    files
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn has_python_token(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = line[start..].find("python") {
        let at = start + pos;
        let before_ok = at == 0
            || !(bytes[at - 1].is_ascii_alphanumeric()
                || bytes[at - 1] == b'_'
                || bytes[at - 1] == b'-');
        let after = at + "python".len();
        let after_ok = after >= bytes.len()
            || bytes[after] == b'3'
            || bytes[after] == b' '
            || bytes[after] == b'\t'
            || bytes[after] == b'"'
            || bytes[after] == b'\'';
        if before_ok && after_ok {
            return true;
        }
        start = at + "python".len();
    }
    false
}

fn is_comment_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with('#') || trimmed.starts_with("//")
}

fn referenced_py_stems(line: &str) -> Vec<String> {
    let mut stems = Vec::new();
    let mut rest = line;
    while let Some(pos) = rest.find(".py") {
        let before = &rest[..pos];
        let stem_start = before
            .rfind(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'))
            .map(|i| i + 1)
            .unwrap_or(0);
        let stem = &before[stem_start..];
        if !stem.is_empty() {
            stems.push(stem.to_string());
        }
        rest = &rest[pos + 3..];
    }
    stems
}

fn native_available(root: &Path, stem: &str) -> bool {
    let candidates = [
        format!("src/bin/{stem}.rs"),
        format!("src/bin/spec_{stem}.rs"),
        format!("target/release/{stem}"),
        format!("target/debug/{stem}"),
    ];
    candidates.iter().any(|rel| root.join(rel).is_file())
}

fn is_test_invocation(line: &str) -> bool {
    line.contains("-m unittest")
        || line.contains("pytest")
        || referenced_py_stems(line)
            .iter()
            .any(|stem| stem.starts_with("test_"))
        || line.contains("tests/")
        || line.contains("dev/test_")
}

pub fn check_with_exceptions(root: &Path, exceptions: &[LegacyException]) -> GateResult {
    let mut result = GateResult::default();
    for path in active_files(root) {
        let rel = relative(root, &path);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        result.scanned_files += 1;
        for (index, line) in text.lines().enumerate() {
            result.scanned_lines += 1;
            let line_number = index + 1;
            if is_comment_line(line) || !has_python_token(line) {
                continue;
            }
            let stems = referenced_py_stems(line);
            let native_hit = stems.iter().any(|stem| native_available(root, stem));
            if native_hit {
                result.problems.push(GateProblem {
                    code: "python-invocation-native-available",
                    path: rel.clone(),
                    line: line_number,
                    message: format!(
                        "Python invocation has a native Rust binary: {}",
                        line.trim()
                    ),
                });
                continue;
            }
            if is_test_invocation(line) {
                result.problems.push(GateProblem {
                    code: "python-test-invocation",
                    path: rel.clone(),
                    line: line_number,
                    message: format!(
                        "Python test invocation in an active surface: {}",
                        line.trim()
                    ),
                });
                continue;
            }
            let exception = exceptions
                .iter()
                .find(|item| item.path == rel && line.contains(item.fragment));
            if let Some(exception) = exception {
                result
                    .exceptions
                    .push((rel.clone(), line_number, exception.reason.to_string()));
                continue;
            }
            result.problems.push(GateProblem {
                code: "python-runtime-invocation",
                path: rel.clone(),
                line: line_number,
                message: format!(
                    "Python runtime invocation in an active surface (no documented exception): {}",
                    line.trim()
                ),
            });
        }
    }
    result
}

pub fn check(root: &Path) -> GateResult {
    check_with_exceptions(root, LEGACY_EXCEPTIONS)
}

const USAGE: &str = "usage: python_runtime_gate [--root <dir>] [--list-exceptions]";

pub fn run(args: &[String]) -> i32 {
    let mut root = PathBuf::from(".");
    let mut list_exceptions = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("python_runtime_gate: --root requires a directory");
                    return 2;
                }
                root = PathBuf::from(&args[i]);
            }
            "--list-exceptions" => list_exceptions = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("python_runtime_gate: unknown argument {other}");
                eprintln!("{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    if !root.is_dir() {
        eprintln!(
            "python_runtime_gate: root is not a directory: {}",
            root.display()
        );
        return 1;
    }
    let result = check(&root);
    for problem in &result.problems {
        eprintln!("PYTHON_RUNTIME_GATE_ERROR {}", problem.render());
    }
    if list_exceptions {
        for (path, line, reason) in &result.exceptions {
            println!("PYTHON_RUNTIME_GATE_EXCEPTION {path}:{line}: {reason}");
        }
    }
    if result.ok() {
        println!("{}", result.summary());
        0
    } else {
        eprintln!("{}", result.summary());
        1
    }
}
