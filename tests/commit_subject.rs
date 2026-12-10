//! T11.77.5 — a claim-bearing commit subject requires a qualifying receipt.
//!
//! Two word classes are distinguished:
//!
//! * closure words (`prove`/`close`/`closes`/`closed`/`completes`/`completed`)
//!   need a `CheckedVerdict` or kernel-theorem line;
//! * admission words (`admit`/`admits`/`admitted`/`admission`) need a
//!   strict-admission line (`sealed: ADMITTED` or `status=admitted`). A
//!   `CheckedVerdict` alone is not enough.
//!
//! When the subject names a theorem or candidate (`BIGNUM_MADD_CORRECT`,
//! `madd`, `x86`), the qualifying line must name it too.
//!
//! Refusal names are `subject-claim-without-verdict`,
//! `subject-admission-without-strict-admission`, and
//! `subject-verdict-theorem-mismatch`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CLOSURE_FIXTURES: [(&str, &str); 3] = [
    (
        "0543aa2",
        "T11.66.3b: close the terminal exit stitch architecture-neutrally",
    ),
    ("2490c5a", "T11.66.3d: close the emitted loop obligations"),
    (
        "67a7bb0",
        "T11.73: prove the last-term product; one acceptance formality remains",
    ),
];

const ADMISSION_FIXTURE: (&str, &str) = (
    "a34713e",
    "T11.66.3b: emit the verified closing; the emitter-only x86 madd answer is admitted",
);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn checker() -> PathBuf {
    repo().join("tools/commit_subject_check.py")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-commit-subject-{}-{tag}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

fn combined(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn run_subject(subject: &str, receipts: &[&Path]) -> Output {
    let mut command = Command::new("python3");
    command.arg(checker()).arg(subject);
    for receipt in receipts {
        command.arg("--receipt").arg(receipt);
    }
    command
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", checker().display()))
}

fn run_staged(dir: &Path, message: &Path) -> Output {
    Command::new("python3")
        .arg(checker())
        .arg("--staged")
        .arg("--message-file")
        .arg(message)
        .arg("--repo")
        .arg(dir)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", checker().display()))
}

fn run_commit(rev: &str) -> Output {
    Command::new("python3")
        .arg(checker())
        .arg("--commit")
        .arg(rev)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", checker().display()))
}

fn git(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("running git -C {} {args:?}: {e}", dir.display()))
}

#[test]
fn self_test_passes() {
    let out = Command::new("python3")
        .arg(checker())
        .arg("--selftest")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {}: {e}", checker().display()));
    let text = combined(&out);
    assert!(out.status.success(), "self-test failed:\n{text}");
    assert!(
        text.contains("self-test ok"),
        "self-test did not report ok:\n{text}"
    );
}

#[test]
fn closure_fixtures_are_refused_without_a_receipt() {
    for (sha, subject) in CLOSURE_FIXTURES {
        let out = run_subject(subject, &[]);
        let text = combined(&out);
        assert!(
            !out.status.success(),
            "{sha} was accepted without a receipt:\n{text}"
        );
        assert!(
            text.contains("subject-claim-without-verdict"),
            "{sha} did not report the closure refusal:\n{text}"
        );
    }

    let (sha, subject) = ADMISSION_FIXTURE;
    let out = run_subject(subject, &[]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} was accepted without a receipt:\n{text}"
    );
    assert!(
        text.contains("subject-admission-without-strict-admission"),
        "{sha} did not report the admission refusal:\n{text}"
    );
}

#[test]
fn closure_fixtures_pass_with_a_checked_verdict_receipt() {
    let dir = scratch("verdict");
    let receipt = write(
        &dir,
        "verdict.md",
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49 hyp=0 mask=[1, 2, 3]\n",
    );
    for (sha, subject) in CLOSURE_FIXTURES {
        let out = run_subject(subject, &[receipt.as_path()]);
        let text = combined(&out);
        assert!(
            out.status.success(),
            "{sha} was refused with a verdict receipt:\n{text}"
        );
        assert!(text.contains("PASS"), "{sha} did not report PASS:\n{text}");
        assert!(
            text.contains("CheckedVerdict"),
            "{sha} did not name the satisfying evidence:\n{text}"
        );
    }

    // The admission fixture must not be satisfied by a CheckedVerdict alone.
    let (sha, subject) = ADMISSION_FIXTURE;
    let out = run_subject(subject, &[receipt.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted a CheckedVerdict as an admission:\n{text}"
    );
    assert!(
        text.contains("subject-admission-without-strict-admission"),
        "{sha} did not report the admission refusal:\n{text}"
    );
}

#[test]
fn admission_fixture_passes_with_a_matching_strict_admission_line() {
    let dir = scratch("admission");
    let (sha, subject) = ADMISSION_FIXTURE;

    let sealed = write(
        &dir,
        "sealed.md",
        "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
    );
    let out = run_subject(subject, &[sealed.as_path()]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "{sha} was refused with a matching sealed: ADMITTED line:\n{text}"
    );
    assert!(
        text.contains("strict-admission"),
        "{sha} did not name the strict-admission evidence:\n{text}"
    );

    let status = write(
        &dir,
        "status.md",
        "status=admitted theorem=BIGNUM_MADD_CORRECT source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
    );
    let out = run_subject(subject, &[status.as_path()]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "{sha} was refused with a matching status=admitted line:\n{text}"
    );
}

#[test]
fn admission_line_without_the_named_target_is_a_mismatch() {
    let dir = scratch("admission-mismatch");
    let generic = write(
        &dir,
        "generic.md",
        "sealed: ADMITTED: kernel rc=0, adjudicator rc=0\n",
    );
    let (sha, subject) = ADMISSION_FIXTURE;
    let out = run_subject(subject, &[generic.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted an unattributed strict-admission line:\n{text}"
    );
    assert!(
        text.contains("subject-verdict-theorem-mismatch"),
        "{sha} did not report the target mismatch:\n{text}"
    );
    assert!(
        text.contains("targets=x86,madd"),
        "{sha} did not name the target set:\n{text}"
    );
}

#[test]
fn theorem_and_candidate_mismatches_are_refused() {
    let dir = scratch("targets");
    let wrong = write(
        &dir,
        "wrong.md",
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT source=arm.bignum_add.BIGNUM_ADD_CORRECT hyp=0\n",
    );
    let right = write(
        &dir,
        "right.md",
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT source=x86.bignum_madd.BIGNUM_MADD_CORRECT hyp=0\n",
    );

    for subject in [
        "T11.x: close the BIGNUM_MADD_CORRECT candidate",
        "T11.x: close the madd candidate",
    ] {
        let out = run_subject(subject, &[wrong.as_path()]);
        let text = combined(&out);
        assert!(
            !out.status.success(),
            "a mismatched theorem was accepted for {subject:?}:\n{text}"
        );
        assert!(
            text.contains("subject-verdict-theorem-mismatch"),
            "no mismatch reason for {subject:?}:\n{text}"
        );
    }

    for subject in [
        "T11.x: close the madd candidate",
        "T11.x: close BIGNUM_MADD_CORRECT",
    ] {
        let out = run_subject(subject, &[right.as_path()]);
        let text = combined(&out);
        assert!(
            out.status.success(),
            "a matching theorem was refused for {subject:?}:\n{text}"
        );
    }
}

#[test]
fn admission_words_are_distinct_from_closure_words() {
    for subject in [
        "T11.x: the answer is admitted",
        "T11.x: record the admission gate",
        "T11.x: the answer admits the claim",
    ] {
        let out = run_subject(subject, &[]);
        let text = combined(&out);
        assert!(
            !out.status.success(),
            "an admission word was accepted without a line for {subject:?}:\n{text}"
        );
        assert!(
            text.contains("subject-admission-without-strict-admission"),
            "no admission reason for {subject:?}:\n{text}"
        );
    }

    // `strict-admission` is a hyphenated task label, not a claim.
    let out = run_subject("T11.77: add the fresh-name and strict-admission items", &[]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a hyphenated strict-admission label was treated as a claim:\n{text}"
    );
}

#[test]
fn a_fabricated_receipt_is_refused() {
    let dir = scratch("fabricated");

    let prose = write(
        &dir,
        "prose.md",
        "The candidate is intended to close; no `CheckedVerdict` was produced.\n",
    );
    let out = run_subject("T11.x: close the candidate", &[prose.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "prose mentioning CheckedVerdict satisfied the check:\n{text}"
    );
    assert!(
        text.contains("subject-claim-without-verdict"),
        "refusal name missing:\n{text}"
    );

    let hyps_only = write(&dir, "hyps.md", "# hyps=0\n");
    let out = run_subject(
        "T11.73: prove the last-term product",
        &[hyps_only.as_path()],
    );
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a bare hyps=0 line satisfied the check:\n{text}"
    );

    let verdict_only = write(
        &dir,
        "verdict-only.md",
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0\n",
    );
    let out = run_subject("T11.x: the answer is admitted", &[verdict_only.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a CheckedVerdict was accepted as an admission:\n{text}"
    );
    assert!(
        text.contains("subject-admission-without-strict-admission"),
        "the admission refusal name is missing:\n{text}"
    );
}

#[test]
fn kernel_theorem_receipts_pass() {
    let dir = scratch("kernel");

    let record = write(&dir, "record.md", "LEMMA_OK hyps=0 axioms=3\n");
    let out = run_subject("T11.73: prove the last-term product", &[record.as_path()]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a kernel-theorem record was refused:\n{text}"
    );
    assert!(
        text.contains("kernel-theorem"),
        "kernel evidence not named:\n{text}"
    );

    let block = write(&dir, "block.md", "let th = prove (concl, NUM_RING) in\n");
    let out = run_subject("T11.73: prove the last-term product", &[block.as_path()]);
    let text = combined(&out);
    assert!(out.status.success(), "a prove ( block was refused:\n{text}");
}

#[test]
fn a_benign_subject_passes() {
    let out = run_subject("T11.77: record the subject rule and advance the queue", &[]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a benign subject was refused:\n{text}"
    );
    assert!(
        text.contains("reason=no-claim-word"),
        "benign pass reason missing:\n{text}"
    );

    for verb in ["advance", "narrow", "record", "prepare"] {
        let subject = format!("T11.77: {verb} the queue");
        let out = run_subject(&subject, &[]);
        let text = combined(&out);
        assert!(
            out.status.success(),
            "`{verb}` was treated as a claim:\n{text}"
        );
    }
}

#[test]
fn staged_mode_reads_the_index_not_the_working_tree() {
    let dir = scratch("staged");
    fs::create_dir_all(dir.join("research/receipts")).unwrap();

    assert!(git(&dir, &["init", "-q"]).status.success());
    assert!(git(&dir, &["config", "user.email", "test@example.com"])
        .status
        .success());
    assert!(git(&dir, &["config", "user.name", "test"]).status.success());
    assert!(git(
        &dir,
        &["commit", "-q", "--allow-empty", "--no-verify", "-m", "init"]
    )
    .status
    .success());

    let receipt = dir.join("research/receipts/r.md");
    fs::write(&receipt, "CheckedVerdict theorem=T hyp=0\n").unwrap();
    assert!(git(&dir, &["add", "research/receipts/r.md"])
        .status
        .success());
    let message = write(&dir, "msg.txt", "T11.x: close the candidate\n");

    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a staged verdict was refused:\n{text}"
    );

    // The working tree now disagrees with the index.  The index is authoritative,
    // so the verdict still satisfies the check.
    fs::write(&receipt, "nothing here\n").unwrap();
    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "the working tree overrode the staged receipt:\n{text}"
    );

    // Staging the fabricated content removes the verdict.
    assert!(git(&dir, &["add", "research/receipts/r.md"])
        .status
        .success());
    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a staged receipt without a verdict was accepted:\n{text}"
    );
    assert!(
        text.contains("subject-claim-without-verdict"),
        "refusal name missing:\n{text}"
    );
}

#[test]
fn install_git_hooks_sets_the_local_hooks_path() {
    let dir = scratch("install");
    fs::create_dir_all(dir.join(".githooks")).unwrap();
    fs::write(dir.join(".githooks/pre-commit"), "#!/bin/sh\n").unwrap();
    fs::write(dir.join(".githooks/commit-msg"), "#!/bin/sh\n").unwrap();
    assert!(git(&dir, &["init", "-q"]).status.success());

    let out = Command::new("sh")
        .arg(repo().join("tools/install_git_hooks.sh"))
        .current_dir(&dir)
        .output()
        .unwrap_or_else(|e| panic!("running tools/install_git_hooks.sh: {e}"));
    let text = combined(&out);
    assert!(out.status.success(), "install failed:\n{text}");

    let configured = git(&dir, &["config", "--local", "--get", "core.hooksPath"]);
    assert_eq!(
        String::from_utf8_lossy(&configured.stdout).trim(),
        ".githooks",
        "core.hooksPath was not set:\n{text}"
    );
}

#[cfg(unix)]
#[test]
fn hooks_are_executable_and_the_rule_is_documented() {
    use std::os::unix::fs::PermissionsExt;

    for rel in [
        ".githooks/pre-commit",
        ".githooks/commit-msg",
        "tools/install_git_hooks.sh",
    ] {
        let path = repo().join(rel);
        let metadata = fs::metadata(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            metadata.permissions().mode() & 0o111 != 0,
            "{rel} is not executable"
        );
    }

    let readme = fs::read_to_string(repo().join("research/receipts/README.md"))
        .expect("reading research/receipts/README.md");
    let rule = "`close`/`prove`/`admitted` in a subject require a staged receipt that quotes a \
                `CheckedVerdict` or a kernel theorem; otherwise use `advance`, `narrow`, `record` \
                or `prepare`.";
    assert!(
        readme.contains(rule),
        "the subject rule is not stated verbatim in research/receipts/README.md"
    );
    for refusal in [
        "subject-admission-without-strict-admission",
        "subject-verdict-theorem-mismatch",
    ] {
        assert!(
            readme.contains(refusal),
            "the refined refusal `{refusal}` is not documented"
        );
    }
}

fn commit_exists(rev: &str) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(repo())
        .arg("cat-file")
        .arg("-e")
        .arg(format!("{rev}^{{commit}}"))
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn the_historical_audit_refuses_the_overclaims() {
    // `0543aa2` names no theorem/candidate in its subject, so the matcher cannot
    // associate its ARM `CheckedVerdict` with the x86 terminal-exit claim; it is
    // reported honestly as passing.  `2490c5a` and `67a7bb0` have no qualifying
    // line.  `a34713e` has a `sealed: ADMITTED` line, but that line names neither
    // `x86` nor `madd`, so it is a target mismatch.
    let outcomes = [
        ("0543aa2", None),
        ("2490c5a", Some("subject-claim-without-verdict")),
        ("67a7bb0", Some("subject-claim-without-verdict")),
        ("a34713e", Some("subject-verdict-theorem-mismatch")),
    ];

    if !outcomes.iter().all(|(rev, _)| commit_exists(rev)) {
        eprintln!("historical commits unavailable in this checkout; skipping audit");
        return;
    }

    for (rev, refusal) in outcomes {
        let out = run_commit(rev);
        let text = combined(&out);
        match refusal {
            None => {
                assert!(out.status.success(), "commit {rev} was refused:\n{text}");
                assert!(text.contains("PASS"), "commit {rev}:\n{text}");
            }
            Some(reason) => {
                assert!(!out.status.success(), "commit {rev} was accepted:\n{text}");
                assert!(
                    text.contains(reason),
                    "commit {rev} did not report {reason}:\n{text}"
                );
            }
        }
    }
}
