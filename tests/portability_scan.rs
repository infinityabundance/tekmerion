//! XI.0d: a repository-wide scan for machine-specific absolute paths.
//!
//! Scope: executable and configuration files (`src/`, `tools/`, `tests/`,
//! `trace/`, `.github/`, `Cargo.toml`). `tests/fixtures/` is excluded because it
//! records bench inputs verbatim; `research/` is excluded because receipts quote
//! the commands that were actually run, including their paths.
//!
//! Firing control: `planted_absolute_path_is_flagged` proves the scanner detects
//! each pattern. The repository test then requires zero findings in scope, so a
//! planted absolute path fails `cargo test` (and therefore CI).

use std::fs;
use std::path::{Path, PathBuf};

const PATTERNS: &[&str] = &["/mnt/", "/home/", "C:\\\\", "D:\\\\", "E:\\\\"];

/// Every pattern that occurs in `text`, in `PATTERNS` order (deduplicated).
fn findings(text: &str) -> Vec<&'static str> {
    PATTERNS
        .iter()
        .copied()
        .filter(|p| text.contains(p))
        .collect()
}

#[test]
fn planted_absolute_path_is_flagged() {
    assert_eq!(findings("cd /mnt/elsewhere/project\n"), vec!["/mnt/"]);
    assert_eq!(findings("loadt \"/home/someone/x.ml\";;\n"), vec!["/home/"]);
    assert_eq!(findings("path = \"C:\\\\work\\\\x\"\n"), vec!["C:\\\\"]);
    assert!(findings("cd .bench/s2n-bignum\n").is_empty());
    assert!(findings("export PATH=\"$HOME/.elan/bin:$PATH\"\n").is_empty());
}

fn walk(dir: &Path, root: &Path, bad: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            walk(&path, root, bad);
            continue;
        }
        if !meta.is_file() || meta.len() > 1_000_000 {
            continue;
        }
        let rel = path.strip_prefix(root).unwrap_or(&path);
        let rel_text = rel.to_string_lossy().replace('\\', "/");
        if rel_text.starts_with("tests/fixtures/") {
            continue;
        }
        // The scanner necessarily contains the patterns it looks for.
        if rel_text == "tests/portability_scan.rs" {
            continue;
        }
        // Only text files: a file that is not valid UTF-8 is binary and skipped.
        if let Ok(text) = fs::read_to_string(&path) {
            if !findings(&text).is_empty() {
                bad.push(format!("{}: {:?}", rel_text, findings(&text)));
            }
        }
    }
}

#[test]
fn repository_executable_files_carry_no_absolute_paths() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut bad = Vec::new();
    for rel in ["src", "tools", "tests", "trace", ".github"] {
        let dir = root.join(rel);
        if dir.is_dir() {
            walk(&dir, &root, &mut bad);
        }
    }
    if let Ok(text) = fs::read_to_string(root.join("Cargo.toml")) {
        if !findings(&text).is_empty() {
            bad.push(format!("Cargo.toml: {:?}", findings(&text)));
        }
    }
    bad.sort();
    assert!(
        bad.is_empty(),
        "machine-specific absolute paths in executable/config files:\n{}",
        bad.join("\n")
    );
}
