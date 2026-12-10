//! T11.77.5 / T11.83 — a claim-bearing commit subject requires bound evidence.
//!
//! Two word classes are distinguished:
//!
//! * closure words (`prove`/`close`/`closes`/`closed`/`completes`/`completed`)
//!   need a `claim_evidence` block that names the exact evidence file, its
//!   SHA-256, `transition=checked` and the subject's target.  The evidence file
//!   must contain a `CheckedVerdict` or kernel-theorem line; a `prove (` block
//!   is not evidence (T11.83.1).
//! * admission words (`admit`/`admits`/`admitted`/`admission`) need an
//!   `admission_record` block that names a JSON record, its SHA-256, the
//!   record's `answer_sha256`/`object_sha256`, `transition=admitted` and the
//!   subject's target.  A bare `sealed: ADMITTED`/`status=admitted` banner is
//!   not authority (T11.83.2).
//!
//! A `CheckedVerdict` in a receipt other than the named `claim_evidence` file
//! cannot authorise the claim (T11.83.3).  Refusal names are documented in
//! `tools/commit_subject_check.py` and `research/receipts/README.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sha2::{Digest, Sha256};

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

const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
const THEOREM: &str = "BIGNUM_MADD_CORRECT";
const ANSWER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OBJECT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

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
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{}: {e}", parent.display()));
    }
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn combined(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn run_subject(subject: &str, receipts: &[&Path]) -> Output {
    run_subject_in(&repo(), subject, receipts)
}

fn run_subject_in(dir: &Path, subject: &str, receipts: &[&Path]) -> Output {
    let mut command = Command::new("python3");
    command.arg(checker()).arg("--repo").arg(dir).arg(subject);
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

fn closure_receipt(
    evidence: &str,
    text: &str,
    target: Option<&str>,
    digest: Option<&str>,
    transition: &str,
) -> String {
    let mut lines = vec![
        format!("claim_evidence={evidence}"),
        format!(
            "claim_evidence_sha256={}",
            digest
                .map(|value| value.to_string())
                .unwrap_or_else(|| sha256_hex(text.as_bytes()))
        ),
        format!("transition={transition}"),
    ];
    if let Some(target) = target {
        lines.push(format!("target={target}"));
    }
    lines.join("\n") + "\n"
}

fn admission_record(admitted: Option<bool>) -> String {
    let admitted_field = match admitted {
        Some(value) => format!(", \"admitted\": {value}"),
        None => String::new(),
    };
    format!(
        "{{\"schema\":\"bound-observation/v1\",\"task\":\"{TASK}\",\
         \"observation\":{{\"status\":\"checked\",\"answer_sha256\":\"{ANSWER}\",\"task\":\"{TASK}\"}},\
         \"verdict\":{{\"status\":\"checked\",\"object_sha256\":\"{OBJECT}\",\"theorem\":\"{THEOREM}\"{admitted_field}}},\
         \"adjudication\":{{\"answer_sha256\":\"{ANSWER}\",\"object_sha256\":\"{OBJECT}\",\"task\":\"{TASK}\"}}}}"
    )
}

fn admission_receipt(
    record_path: &str,
    record_text: &str,
    target: &str,
    digest: Option<&str>,
    answer: &str,
    object: &str,
    transition: &str,
) -> String {
    format!(
        "admission_record={record_path}\n\
         record_sha256={}\n\
         answer_sha256={answer}\n\
         object_sha256={object}\n\
         transition={transition}\n\
         target={target}\n",
        digest
            .map(|value| value.to_string())
            .unwrap_or_else(|| sha256_hex(record_text.as_bytes()))
    )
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
fn a_prove_block_alone_is_refused_for_a_closure_subject() {
    let dir = scratch("prove-block");

    // A receipt that only contains a proof attempt is not closure evidence.
    let attempt = write(&dir, "attempt.md", "let th = prove (concl, NUM_RING) in\n");
    let out = run_subject("T11.73: prove the last-term product", &[attempt.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a prove ( block satisfied a closure subject:\n{text}"
    );
    assert!(
        text.contains("subject-claim-without-verdict"),
        "the closure refusal name is missing:\n{text}"
    );

    // The same attempt named as claim_evidence is still not a verdict.
    let evidence = write(&dir, "prove.md", "let th = prove (concl, NUM_RING) in\n");
    let receipt = write(
        &dir,
        "receipt.md",
        &closure_receipt(
            "prove.md",
            "let th = prove (concl, NUM_RING) in\n",
            None,
            None,
            "checked",
        ),
    );
    let out = run_subject_in(
        &dir,
        "T11.73: prove the last-term product",
        &[receipt.as_path()],
    );
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a prove ( block as claim_evidence satisfied the check:\n{text}"
    );
    assert!(
        text.contains("subject-claim-evidence-without-verdict"),
        "the evidence refusal name is missing:\n{text}"
    );
    let _ = evidence;

    // Positive control: a real CheckedVerdict record passes.
    let verdict_text =
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49 hyp=0\n";
    let verdict = write(&dir, "verdict.md", verdict_text);
    let receipt = write(
        &dir,
        "vreceipt.md",
        &closure_receipt("verdict.md", verdict_text, Some(THEOREM), None, "checked"),
    );
    let out = run_subject_in(
        &dir,
        "T11.73: prove the last-term product",
        &[receipt.as_path()],
    );
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a CheckedVerdict record was refused:\n{text}"
    );
    assert!(
        text.contains("CheckedVerdict"),
        "evidence not named:\n{text}"
    );
    let _ = verdict;

    // Positive control: a kernel-theorem line passes.
    let kernel_text = "MADD_PASS_CARRIES hyps=0 stamp=[1; 2; 3]\n";
    let kernel = write(&dir, "kernel.md", kernel_text);
    let receipt = write(
        &dir,
        "kreceipt.md",
        &closure_receipt("kernel.md", kernel_text, None, None, "checked"),
    );
    let out = run_subject_in(
        &dir,
        "T11.73: prove the last-term product",
        &[receipt.as_path()],
    );
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a kernel-theorem record was refused:\n{text}"
    );
    assert!(
        text.contains("kernel-theorem"),
        "evidence not named:\n{text}"
    );
    let _ = kernel;
}

#[test]
fn closure_fixtures_pass_with_a_bound_checked_verdict() {
    let dir = scratch("bound-verdict");
    let verdict_text =
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49 hyp=0 mask=[1, 2, 3]\n";
    write(&dir, "evidence.md", verdict_text);
    let receipt = write(
        &dir,
        "receipt.md",
        &closure_receipt("evidence.md", verdict_text, Some(THEOREM), None, "checked"),
    );

    for (sha, subject) in CLOSURE_FIXTURES {
        let out = run_subject_in(&dir, subject, &[receipt.as_path()]);
        let text = combined(&out);
        assert!(
            out.status.success(),
            "{sha} was refused with a bound verdict receipt:\n{text}"
        );
        assert!(text.contains("PASS"), "{sha} did not report PASS:\n{text}");
        assert!(
            text.contains("CheckedVerdict"),
            "{sha} did not name the satisfying evidence:\n{text}"
        );
    }

    // The admission fixture must not be satisfied by a closure block.
    let (sha, subject) = ADMISSION_FIXTURE;
    let out = run_subject_in(&dir, subject, &[receipt.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted a closure block as an admission:\n{text}"
    );
    assert!(
        text.contains("subject-admission-without-strict-admission"),
        "{sha} did not report the admission refusal:\n{text}"
    );
}

#[test]
fn a_bare_banner_is_not_an_admission() {
    let dir = scratch("banner");
    let (sha, subject) = ADMISSION_FIXTURE;

    for (name, banner) in [
        (
            "sealed.md",
            "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT \
             source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
        ),
        (
            "status.md",
            "status=admitted theorem=BIGNUM_MADD_CORRECT \
             source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
        ),
    ] {
        let receipt = write(&dir, name, banner);
        let out = run_subject(subject, &[receipt.as_path()]);
        let text = combined(&out);
        assert!(
            !out.status.success(),
            "{sha} accepted a bare banner ({name}):\n{text}"
        );
        assert!(
            text.contains("subject-admission-without-strict-admission"),
            "{sha} did not report the admission refusal for {name}:\n{text}"
        );
    }
}

#[test]
fn a_valid_admission_record_passes_and_mismatches_are_named() {
    let dir = scratch("admission-record");
    let (sha, subject) = ADMISSION_FIXTURE;

    let record = admission_record(None);
    write(&dir, "record.json", &record);

    let valid = write(
        &dir,
        "valid.md",
        &admission_receipt(
            "record.json",
            &record,
            TASK,
            None,
            ANSWER,
            OBJECT,
            "admitted",
        ),
    );
    let out = run_subject_in(&dir, subject, &[valid.as_path()]);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "{sha} was refused with a valid admission record:\n{text}"
    );
    assert!(
        text.contains("admission-record"),
        "{sha} did not name the admission record evidence:\n{text}"
    );

    let digest = write(
        &dir,
        "digest.md",
        &admission_receipt(
            "record.json",
            &record,
            TASK,
            Some(&"0".repeat(64)),
            ANSWER,
            OBJECT,
            "admitted",
        ),
    );
    let out = run_subject_in(&dir, subject, &[digest.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted a bad digest:\n{text}"
    );
    assert!(
        text.contains("subject-admission-record-digest-mismatch"),
        "{sha} did not name the digest mismatch:\n{text}"
    );

    let identity = write(
        &dir,
        "identity.md",
        &admission_receipt(
            "record.json",
            &record,
            TASK,
            None,
            &"c".repeat(64),
            OBJECT,
            "admitted",
        ),
    );
    let out = run_subject_in(&dir, subject, &[identity.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted a bad identity:\n{text}"
    );
    assert!(
        text.contains("subject-admission-record-identity-mismatch"),
        "{sha} did not name the identity mismatch:\n{text}"
    );

    let target = write(
        &dir,
        "target.md",
        &admission_receipt(
            "record.json",
            &record,
            "BIGNUM_ADD_CORRECT",
            None,
            ANSWER,
            OBJECT,
            "admitted",
        ),
    );
    let out = run_subject_in(&dir, subject, &[target.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted a target mismatch:\n{text}"
    );
    assert!(
        text.contains("subject-admission-record-target-mismatch"),
        "{sha} did not name the target mismatch:\n{text}"
    );

    let refused_record = admission_record(Some(false));
    write(&dir, "refused.json", &refused_record);
    let refused = write(
        &dir,
        "refused.md",
        &admission_receipt(
            "refused.json",
            &refused_record,
            TASK,
            None,
            ANSWER,
            OBJECT,
            "admitted",
        ),
    );
    let out = run_subject_in(&dir, subject, &[refused.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted a record that says admitted=false:\n{text}"
    );
    assert!(
        text.contains("subject-admission-record-refused"),
        "{sha} did not name the refused record:\n{text}"
    );

    let missing = write(
        &dir,
        "missing.md",
        &admission_receipt(
            "missing.json",
            &record,
            TASK,
            None,
            ANSWER,
            OBJECT,
            "admitted",
        ),
    );
    let out = run_subject_in(&dir, subject, &[missing.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "{sha} accepted an unreadable record:\n{text}"
    );
    assert!(
        text.contains("subject-admission-record-unreadable"),
        "{sha} did not name the unreadable record:\n{text}"
    );
}

#[test]
fn theorem_and_candidate_mismatches_are_refused() {
    let dir = scratch("targets");
    let wrong_text =
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT source=arm.bignum_add.BIGNUM_ADD_CORRECT hyp=0\n";
    let right_text =
        "CheckedVerdict theorem=BIGNUM_MADD_CORRECT source=x86.bignum_madd.BIGNUM_MADD_CORRECT hyp=0\n";
    write(&dir, "wrong.md", wrong_text);
    write(&dir, "right.md", right_text);
    let wrong = write(
        &dir,
        "wrong-receipt.md",
        &closure_receipt("wrong.md", wrong_text, Some(THEOREM), None, "checked"),
    );
    let right = write(
        &dir,
        "right-receipt.md",
        &closure_receipt("right.md", right_text, Some(THEOREM), None, "checked"),
    );

    for subject in [
        "T11.x: close the BIGNUM_MADD_CORRECT candidate",
        "T11.x: close the madd candidate",
    ] {
        let out = run_subject_in(&dir, subject, &[wrong.as_path()]);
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
        let out = run_subject_in(&dir, subject, &[right.as_path()]);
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
            "an admission word was accepted without a record for {subject:?}:\n{text}"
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
fn an_unrelated_receipt_cannot_authorize_a_claim() {
    let dir = scratch("unrelated");
    let verdict_text = "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0\n";

    // A verdict in a receipt that has no binding block does not authorise.
    let lone = write(&dir, "lone.md", verdict_text);
    let out = run_subject_in(&dir, "T11.x: close BIGNUM_MADD_CORRECT", &[lone.as_path()]);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "an unbound verdict satisfied the claim:\n{text}"
    );
    assert!(
        text.contains("subject-claim-without-verdict"),
        "no closure refusal name:\n{text}"
    );

    // A block that names a different evidence file is not helped by the verdict.
    let block = write(
        &dir,
        "block.md",
        &closure_receipt(
            "unrelated.md",
            "no verdict here\n",
            Some(THEOREM),
            None,
            "checked",
        ),
    );
    write(&dir, "unrelated.md", "no verdict here\n");
    let other = write(&dir, "other.md", verdict_text);
    let out = run_subject_in(
        &dir,
        "T11.x: close BIGNUM_MADD_CORRECT",
        &[block.as_path(), other.as_path()],
    );
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "an unrelated receipt's verdict authorised the claim:\n{text}"
    );
    assert!(
        text.contains("subject-claim-evidence-without-verdict"),
        "no evidence refusal name:\n{text}"
    );

    // A digest mismatch is refused by name.
    let bad_digest = write(
        &dir,
        "baddigest.md",
        &closure_receipt(
            "unrelated.md",
            "no verdict here\n",
            Some(THEOREM),
            Some(&"0".repeat(64)),
            "checked",
        ),
    );
    let out = run_subject_in(
        &dir,
        "T11.x: close BIGNUM_MADD_CORRECT",
        &[bad_digest.as_path()],
    );
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a bad digest satisfied the claim:\n{text}"
    );
    assert!(
        text.contains("subject-claim-evidence-digest-mismatch"),
        "no digest refusal name:\n{text}"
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
    fs::create_dir_all(dir.join("evidence")).unwrap();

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

    let verdict_text = "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0\n";
    let evidence = dir.join("evidence/v.md");
    fs::write(&evidence, verdict_text).unwrap();
    let receipt = dir.join("research/receipts/r.md");
    fs::write(
        &receipt,
        closure_receipt(
            "evidence/v.md",
            verdict_text,
            Some(THEOREM),
            None,
            "checked",
        ),
    )
    .unwrap();
    assert!(
        git(&dir, &["add", "evidence/v.md", "research/receipts/r.md"])
            .status
            .success()
    );
    let message = write(&dir, "msg.txt", "T11.x: close BIGNUM_MADD_CORRECT\n");

    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a staged binding was refused:\n{text}"
    );

    // The working tree now disagrees with the index.  The index is authoritative,
    // so the bound verdict still satisfies the check.
    fs::write(&evidence, "nothing here\n").unwrap();
    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "the working tree overrode the staged evidence:\n{text}"
    );

    // Staging the fabricated content makes the bound digest fail.
    assert!(git(&dir, &["add", "evidence/v.md"]).status.success());
    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a staged evidence file without a verdict was accepted:\n{text}"
    );
    assert!(
        text.contains("subject-claim-evidence-digest-mismatch"),
        "refusal name missing:\n{text}"
    );
}

#[test]
fn staged_mode_reads_the_admission_record_from_the_index() {
    let dir = scratch("staged-admission");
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

    let record = admission_record(None);
    let record_path = dir.join("record.json");
    fs::write(&record_path, &record).unwrap();
    let receipt = dir.join("research/receipts/a.md");
    fs::write(
        &receipt,
        admission_receipt(
            "record.json",
            &record,
            TASK,
            None,
            ANSWER,
            OBJECT,
            "admitted",
        ),
    )
    .unwrap();
    assert!(git(&dir, &["add", "record.json", "research/receipts/a.md"])
        .status
        .success());
    let message = write(&dir, "msg.txt", "T11.x: the x86 madd answer is admitted\n");

    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "a staged admission record was refused:\n{text}"
    );

    // The working tree now disagrees with the index; the index still binds.
    fs::write(&record_path, "{}").unwrap();
    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        out.status.success(),
        "the working tree overrode the staged admission record:\n{text}"
    );

    // Staging the empty record breaks the bound digest.
    assert!(git(&dir, &["add", "record.json"]).status.success());
    let out = run_staged(&dir, &message);
    let text = combined(&out);
    assert!(
        !out.status.success(),
        "a staged record without the bound fields was accepted:\n{text}"
    );
    assert!(
        text.contains("subject-admission-record-digest-mismatch"),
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

    let rule = "A claim-bearing subject requires a receipt block that names the exact evidence \
                file and its SHA-256; a bare `sealed: ADMITTED`/`status=admitted` banner, a \
                `prove (` block, or a `CheckedVerdict` in an unrelated receipt is not authority.";
    for doc in ["research/receipts/README.md", ".githooks/README.md"] {
        let text = fs::read_to_string(repo().join(doc)).unwrap_or_else(|e| panic!("{doc}: {e}"));
        assert!(
            text.contains(rule),
            "the subject rule is not stated verbatim in {doc}"
        );
    }

    let readme = fs::read_to_string(repo().join("research/receipts/README.md"))
        .expect("reading research/receipts/README.md");
    for refusal in [
        "subject-claim-without-verdict",
        "subject-claim-evidence-digest-mismatch",
        "subject-admission-without-strict-admission",
        "subject-admission-record-digest-mismatch",
        "subject-admission-record-identity-mismatch",
        "subject-verdict-theorem-mismatch",
    ] {
        assert!(
            readme.contains(refusal),
            "the refusal `{refusal}` is not documented"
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
fn the_historical_audit_refuses_the_overclaims_without_crashing() {
    // Historical commits predate the binding block.  They are reported honestly
    // as refused (never accepted, never a crash); the new path is not weakened
    // to accommodate them.
    let outcomes = [
        ("0543aa2", "subject-claim-without-verdict"),
        ("2490c5a", "subject-claim-without-verdict"),
        ("67a7bb0", "subject-claim-without-verdict"),
        ("a34713e", "subject-admission-without-strict-admission"),
    ];

    if !outcomes.iter().all(|(rev, _)| commit_exists(rev)) {
        eprintln!("historical commits unavailable in this checkout; skipping audit");
        return;
    }

    for (rev, reason) in outcomes {
        let out = run_commit(rev);
        let text = combined(&out);
        assert!(!out.status.success(), "commit {rev} was accepted:\n{text}");
        assert!(
            text.contains(reason),
            "commit {rev} did not report {reason}:\n{text}"
        );
        assert!(
            !text.contains("Traceback"),
            "commit {rev} crashed the checker:\n{text}"
        );
    }
}
