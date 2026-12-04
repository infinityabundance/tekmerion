//! Provenance independence of the construction path (TODO T8.5.2).
//!
//! The provenance classification is a *diagnostic record*, never an input to
//! proof construction. This test enforces that mechanically: the modules that
//! emit, lower or assemble proofs must not reference the provenance module or
//! read a provenance metric.
//!
//! Comments are stripped before the check, so documentation may discuss
//! provenance (and must, when it records a correction); executable code may
//! not consult it.

use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Drop `//` line comments and `/* … */` block comments. String literals are
/// left alone (they are diagnostics here, not metrics), which is deliberately
/// conservative: a metric name inside a string literal in these modules is
/// still worth failing on.
fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            out.push(' ');
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

/// Modules on the construction path. Adding a module here is a claim that it
/// does not consult provenance; that is exactly the invariant we want.
const CONSTRUCTION_MODULES: &[&str] = &[
    "src/tools/emit.rs",
    "src/tools/proof_ir.rs",
    "src/tools/shift_ir.rs",
    "src/tools/lowering.rs",
    "src/tools/mod_loop_templates.rs",
    "src/tools/closed_loop.rs",
    "src/tools/residual.rs",
    "src/bin/residual_loop.rs",
];

/// Identifiers that only exist to measure provenance.
const FORBIDDEN: &[&str] = &[
    "provenance_tokens",
    "token_run",
    "token_coverage",
    "lcs_coverage",
    "provenance::",
];

#[test]
fn the_construction_path_does_not_read_provenance_metrics() {
    let mut failures: Vec<String> = Vec::new();
    for rel in CONSTRUCTION_MODULES {
        let path = repo().join(rel);
        let src = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => panic!("{rel}: {e}"),
        };
        let code = strip_comments(&src);
        for needle in FORBIDDEN {
            if code.contains(needle) {
                // Report the line so the failure is actionable.
                for (n, line) in src.lines().enumerate() {
                    let stripped = strip_comments(line);
                    if stripped.contains(needle) {
                        failures.push(format!("{rel}:{}: `{needle}` in executable code", n + 1));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "the construction path must not read provenance metrics:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_comment_stripper_preserves_code_and_removes_comments() {
    // Positive control: the stripper must not neuter the check.
    let src = "let x = 1; // provenance_tokens\n/* lcs_coverage */ let y = 2;\n";
    let code = strip_comments(src);
    assert!(code.contains("let x = 1;"));
    assert!(code.contains("let y = 2;"));
    assert!(!code.contains("provenance_tokens"));
    assert!(!code.contains("lcs_coverage"));
    // Negative control: code after a comment is still scanned.
    let src2 = "// comment\nlet z = lcs_coverage;\n";
    assert!(strip_comments(src2).contains("lcs_coverage"));
}
