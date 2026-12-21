//! T11.134.5 receipt-lint tests for the `uncommitted-claim` rule.
//!
//! Uses only local temporary git repositories and the native `receipt_lint`
//! binary/library. No Python is invoked and no network is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::receipt_lint::scan_dir;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scratch(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-134-{tag}-{}-{}-{nanos}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|error| panic!("git {args:?}: {error}"));
    assert!(
        output.status.success(),
        "git {args:?} failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn tracked_uncommitted_claim_is_flagged_and_exempt_contexts_are_not() {
    let root = scratch("repo");
    git(&root, &["init", "-q", "-b", "main"]);
    let receipts = root.join("research/receipts");
    fs::create_dir_all(&receipts).unwrap();

    let claim =
        "All changes remain uncommitted in the working tree for orchestrator publication.\n";
    let files = [
        ("tracked.md", claim.to_string(), true),
        ("untracked.md", claim.to_string(), false),
        (
            "corrected.md",
            format!("{claim}\n<!-- receipt-state-lint: corrected -->\n"),
            true,
        ),
        (
            "historical.md",
            "This work is uncommitted at the time of writing.\n".to_string(),
            true,
        ),
        (
            "fenced.md",
            "```\nAll changes remain uncommitted.\n```\n".to_string(),
            true,
        ),
        (
            "quoted.md",
            "> Changes remain uncommitted for the orchestrator.\n".to_string(),
            true,
        ),
        (
            "negated.md",
            "No uncommitted tracked changes; the working tree was clean.\n".to_string(),
            true,
        ),
    ];
    for (name, body, tracked) in &files {
        let path = receipts.join(name);
        fs::write(&path, body).unwrap();
        if *tracked {
            let rel = format!("research/receipts/{name}");
            git(&root, &["add", &rel]);
        }
    }

    let (offenders, corrected) = scan_dir(&receipts);
    assert_eq!(offenders.len(), 1, "offenders: {offenders:?}");
    assert_eq!(offenders[0].0, receipts.join("tracked.md"));
    assert_eq!(offenders[0].1.len(), 1);
    assert_eq!(offenders[0].1[0].kind, "uncommitted-claim");
    assert!(corrected
        .iter()
        .any(|path| path == &receipts.join("corrected.md")));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn real_ledger_has_zero_receipt_lint_offenders() {
    let lint = env!("CARGO_BIN_EXE_receipt_lint");
    let output = Command::new(lint)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|error| panic!("receipt_lint: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "receipt_lint failed: rc={:?} stdout={stdout} stderr={stderr}",
        output.status.code()
    );
    assert!(
        stdout.contains("0 offender(s)"),
        "expected zero offenders: {stdout}{stderr}"
    );
}
