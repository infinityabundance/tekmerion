//! XCII.232 (T11.43.5/T11.43.6) — the fail-open lint gate over the evidence path.
//!
//! The lint in `src/tools/fail_open.rs` now:
//!
//! * fails closed on empty, whitespace-only, unreadable or absent input
//!   (`FailOpenKind::EmptyInput` is a violation, never a pass);
//! * scans a set of files (`lint_tree` / `scan_tree`) with the correct scanner
//!   per extension and attaches the file to every site;
//! * allows a shell `|| true` or embedded `with _ -> ()` only when the same line
//!   carries `# allow-fail-open: <non-empty reason>` (HOL keeps its
//!   premise/construction markers).
//!
//! This test **gates the evidence path**: the capture drivers and the outcome
//! adjudicator.  Every occurrence must be allowed-with-reason or a reported
//! violation, and the allowed inventory is pinned exactly so a new or
//! unannotated fail-open breaks CI.  There is no file-level blanket allowance.
//!
//! The numeric reconciliation for XCII.222 (T11.43.6) is recorded in
//! `research/receipts/xcii232-lint-and-numbers.md`; `tools/check_claims.sh` is
//! exercised here so a cited `#[test]` count is mechanical too.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::fail_open::{
    lint_hol, lint_shell, lint_tree, scan_tree, FailOpen, FailOpenKind,
};

/// The evidence path: the capture drivers and the adjudicator that classifies
/// their output.  A fail-open in any of these can manufacture a residual or a
/// close, so all four are gated.
const EVIDENCE_PATH: &[&str] = &[
    "tools/capture_emitted.sh",
    "tools/residual_capture.sh",
    "tools/sealed_capture.sh",
    "src/bin/capture_outcome.rs",
];

/// The reviewed inventory, after XCII.232 annotated each occurrence with an
/// inline reason.  `(path, line, kind)`.  A change here must be a reviewed
/// decision: either the site is fixed, or a new inline reason is added.
const EXPECTED_ALLOWED: &[(&str, usize, FailOpenKind)] = &[
    // XCII.318 shifted this site from 210 to 215 by forwarding the object/query
    // to the emitter on the partial path; the site and its reason are unchanged.
    ("tools/capture_emitted.sh", 215, FailOpenKind::ShellOrTrue),
    // T11.131.8 replaced the resident inline Python prefix extractor with the
    // native `script_support residual-prefix` call, removing 30 lines above
    // this annotated handler and shifting it from 162 to 132; the site and its
    // reason are unchanged.
    ("tools/residual_capture.sh", 132, FailOpenKind::SilentCatch),
    // T11.59.3 (`71619c5`) inserted the bytes_loaded retry block above this
    // annotated handler, shifting it from 363 to 425; the site and its reason
    // are unchanged.  T11.95.2 (XCII.554) inserted the sealed-manifest binding,
    // the manifest object-path fallback and the in-capture derivation above it,
    // shifting it from 425 to 500, plus three lines for the "none" source
    // default, giving 503; the site and its reason are unchanged.  XCII.602
    // made `--extra-module` repeatable (the mod corpus links `x25_bridge` plus
    // `dev_moduli_mod`), shifting the site from 503 to 507; the site and its
    // reason are unchanged.  T11.114.3 (preloaded-image trust fence) inserted
    // the library trust guard invocation above it, shifting the site from 507
    // to 537; the site and its reason are unchanged.  T11.118.7 (kernel
    // attempt ledger and constructor-switch accounting) inserted the default
    // constructor tracking above it, shifting the site from 537 to 553; T11.131.8a
    // then replaced the Python tool callers with native binaries, removing 15
    // lines above this handler and shifting it from 553 to 538; T11.139.15
    // (launch-level interpreter masking documentation and guard lines) shifted
    // it from 538 to 549; the site and its reason are unchanged.
    ("tools/sealed_capture.sh", 549, FailOpenKind::SilentCatch),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn evidence_paths() -> Vec<String> {
    EVIDENCE_PATH
        .iter()
        .map(|path| root().join(path).to_string_lossy().into_owned())
        .collect()
}

fn relative(path: &str) -> String {
    let prefix = root().to_string_lossy().into_owned();
    path.strip_prefix(&prefix)
        .map(|rest| rest.trim_start_matches('/').to_string())
        .unwrap_or_else(|| path.to_string())
}

fn inventory(sites: &[FailOpen]) -> Vec<(String, usize, FailOpenKind)> {
    let mut rows: Vec<(String, usize, FailOpenKind)> = sites
        .iter()
        .map(|site| {
            (
                relative(site.file.as_deref().expect("a tree scan records the file")),
                site.line,
                site.kind,
            )
        })
        .collect();
    rows.sort_by(|a, b| (a.0.as_str(), a.1).cmp(&(b.0.as_str(), b.1)));
    rows
}

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after the epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "tekmerion-xcii232-{tag}-{}-{nanos}",
        std::process::id()
    ))
}

fn run_check(file: &Path, cited: &str) -> Output {
    Command::new("bash")
        .arg(root().join("tools/check_claims.sh"))
        .arg(file)
        .arg(cited)
        .output()
        .expect("bash can run tools/check_claims.sh")
}

// 1. No input is not a clean input.
#[test]
fn empty_and_whitespace_only_input_fail_closed() {
    for text in ["", "   ", "\n\t \n"] {
        for report in [lint_hol(text), lint_shell(text)] {
            assert_eq!(
                report.occurrences.len(),
                1,
                "empty input yields one typed site: {report:#?}"
            );
            assert_eq!(report.occurrences[0].kind, FailOpenKind::EmptyInput);
            assert_eq!(
                report.violations.len(),
                1,
                "empty input is a violation, never a pass: {report:#?}"
            );
            assert!(report.allowed.is_empty());
            assert!(
                !report.is_clean(),
                "an empty scan must not report clean: {report:#?}"
            );
        }
    }

    assert_eq!(scan_hol_kind(""), FailOpenKind::EmptyInput);
    assert_eq!(scan_shell_kind(""), FailOpenKind::EmptyInput);
    let empty_tree = scan_tree(&[]);
    assert_eq!(empty_tree.len(), 1);
    assert_eq!(empty_tree[0].kind, FailOpenKind::EmptyInput);
}

fn scan_hol_kind(text: &str) -> FailOpenKind {
    tekmerion::tools::fail_open::scan_hol(text)[0].kind
}

fn scan_shell_kind(text: &str) -> FailOpenKind {
    tekmerion::tools::fail_open::scan_shell(text)[0].kind
}

// 2. A shell allowance needs a non-empty inline reason; a bare one is reported.
#[test]
fn a_shell_allowance_needs_a_nonempty_inline_reason() {
    let allowed =
        lint_shell("make check 2>/dev/null || true  # allow-fail-open: the check is optional\n");
    assert_eq!(allowed.occurrences.len(), 1, "{allowed:#?}");
    assert_eq!(allowed.allowed.len(), 1, "{allowed:#?}");
    assert!(allowed.violations.is_empty(), "{allowed:#?}");
    assert_eq!(
        allowed.allowed[0].allowance.as_deref(),
        Some("the check is optional")
    );
    assert!(allowed.is_clean());

    for text in [
        "make check 2>/dev/null || true\n",
        "make check 2>/dev/null || true  # allow-fail-open:   \n",
        "make check 2>/dev/null || true  # some other comment\n",
    ] {
        let report = lint_shell(text);
        assert_eq!(report.violations.len(), 1, "{text:?}: {report:#?}");
        assert!(
            report.allowed.is_empty(),
            "an empty or absent reason is not an allowance: {text:?}: {report:#?}"
        );
        assert_eq!(report.occurrences[0].kind, FailOpenKind::ShellOrTrue);
        assert!(report.occurrences[0].allowance.is_none());
    }
}

// 3. A tree scan attributes sites and never passes on an empty/missing file.
#[test]
fn scan_tree_attributes_files_and_fails_closed_on_empty_or_missing_input() {
    let dir = temp_dir("tree");
    fs::create_dir_all(&dir).expect("the temp directory is writable");
    let good = dir.join("good.sh");
    fs::write(
        &good,
        "echo hi\nfoo || true  # allow-fail-open: this generator is optional\n",
    )
    .unwrap();
    let bare = dir.join("bare.sh");
    fs::write(&bare, "foo || true\n").unwrap();
    let empty = dir.join("empty.sh");
    fs::write(&empty, "").unwrap();
    let whitespace = dir.join("ws.sh");
    fs::write(&whitespace, "  \n\t\n").unwrap();
    let missing = dir.join("missing.sh");

    let owned = [&good, &bare, &empty, &whitespace, &missing]
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let paths: Vec<&str> = owned.iter().map(String::as_str).collect();
    let report = lint_tree(&paths);

    assert_eq!(report.allowed.len(), 1, "{report:#?}");
    assert_eq!(
        Path::new(report.allowed[0].file.as_deref().unwrap())
            .file_name()
            .unwrap()
            .to_string_lossy(),
        "good.sh"
    );
    assert!(report.allowed[0].allowance.is_some());

    let violation_for = |name: &str, kind: FailOpenKind| {
        report
            .violations
            .iter()
            .filter(|site| {
                site.kind == kind
                    && Path::new(site.file.as_deref().unwrap())
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        == name
            })
            .count()
    };
    assert_eq!(violation_for("bare.sh", FailOpenKind::ShellOrTrue), 1);
    for name in ["empty.sh", "ws.sh", "missing.sh"] {
        assert_eq!(
            violation_for(name, FailOpenKind::EmptyInput),
            1,
            "an empty or absent file must fail closed: {report:#?}"
        );
    }
    assert!(!report.is_clean());

    fs::remove_dir_all(&dir).unwrap();
}

// 4. The gate: every occurrence on the evidence path is allowed-with-reason,
// and the allowed inventory is pinned exactly (no blanket allowance).
#[test]
fn the_evidence_path_is_gated_on_allowed_with_reason_or_reported() {
    let owned = evidence_paths();
    let paths: Vec<&str> = owned.iter().map(String::as_str).collect();
    let report = lint_tree(&paths);

    assert_eq!(
        report.occurrences.len(),
        report.allowed.len() + report.violations.len(),
        "every occurrence is classified exactly once: {report:#?}"
    );
    assert!(
        report.occurrences.iter().all(|site| site.file.is_some()),
        "every tree-scanned site records its file: {report:#?}"
    );
    assert!(
        !report
            .occurrences
            .iter()
            .any(|site| site.kind == FailOpenKind::EmptyInput),
        "an evidence file is empty or missing: {report:#?}"
    );

    // Allowed sites must carry a non-empty reason; there is no reasonless pass.
    for site in &report.allowed {
        let reason = site.allowance.as_deref().unwrap_or("");
        assert!(
            !reason.trim().is_empty(),
            "allowed without a reason: {site:#?}"
        );
    }

    // Anything the lint cannot justify is a reported violation, and this gate
    // refuses to pass while one exists.
    assert!(
        report.violations.is_empty(),
        "unresolved fail-open sites on the evidence path: {:#?}",
        inventory(&report.violations)
    );

    // Pin the reviewed inventory so a new or removed annotation is a reviewed
    // change, not a silent drift.
    let mut expected: Vec<(String, usize, FailOpenKind)> = EXPECTED_ALLOWED
        .iter()
        .map(|(path, line, kind)| ((*path).to_string(), *line, *kind))
        .collect();
    expected.sort_by(|a, b| (a.0.as_str(), a.1).cmp(&(b.0.as_str(), b.1)));
    assert_eq!(
        inventory(&report.occurrences),
        expected,
        "the evidence-path fail-open inventory changed; fix or annotate the site \
         and update EXPECTED_ALLOWED"
    );

    for site in &report.allowed {
        eprintln!(
            "EVIDENCE_ALLOWED {}:{} {:?} reason={}",
            site.file.as_deref().unwrap_or(""),
            site.line,
            site.kind,
            site.allowance.as_deref().unwrap_or("")
        );
    }
    eprintln!(
        "EVIDENCE_INVENTORY occurrences={} allowed={} violations={}",
        report.occurrences.len(),
        report.allowed.len(),
        report.violations.len()
    );
}

// 5. `check_claims.sh` accepts the true count and rejects a wrong citation.
#[test]
fn check_claims_accepts_the_true_count_and_rejects_a_wrong_one() {
    let dir = temp_dir("claims");
    fs::create_dir_all(&dir).expect("the temp directory is writable");
    let file = dir.join("sample.rs");
    fs::write(
        &file,
        "//! two tests\n#[test]\nfn a() {}\n#[test]\nfn b() {}\n",
    )
    .unwrap();

    let ok = run_check(&file, "2");
    assert!(
        ok.status.success(),
        "check_claims must accept 2: stdout={} stderr={}",
        String::from_utf8_lossy(&ok.stdout),
        String::from_utf8_lossy(&ok.stderr)
    );

    let bad = run_check(&file, "3");
    assert!(
        !bad.status.success(),
        "check_claims must reject the wrong citation 3"
    );
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&bad.stdout),
        String::from_utf8_lossy(&bad.stderr)
    );
    assert!(text.contains("MISMATCH"), "{text}");
    assert!(text.contains("cited 3, actual 2"), "{text}");

    fs::remove_dir_all(&dir).unwrap();
}

// 6. The XCII.216 claim is checked mechanically: the tree has five `#[test]`s,
// not the four a commit message cited (T11.43.0.1).
#[test]
fn check_claims_pins_the_xcii216_true_count_of_five() {
    let file = root().join("tests/xcii216_construction.rs");
    let out = run_check(&file, "5");
    assert!(
        out.status.success(),
        "tests/xcii216_construction.rs must have 5 `#[test]`s: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
