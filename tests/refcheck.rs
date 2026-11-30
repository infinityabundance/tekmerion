//! RV.27: the stage-by-stage diagnostic harness is re-run on the committed
//! fixtures and on three corruptions, so the compatibility gap list cannot
//! silently regress.
//!
//! The production checker is the oracle: these tests do not weaken a stage to
//! make it pass. If a fixture stops being accepted at a stage, the assertion
//! fails and the stage must be recorded as a gap instead.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::refcheck::{diagnose, rehash_lrat, Outcome, Report, Stage};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("native")
        .join(name)
}

fn temp_path(label: &str) -> PathBuf {
    let dir = std::env::var_os("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        "refcheck-{label}-{}-{serial}.cert",
        std::process::id()
    ))
}

fn diagnose_text(label: &str, text: impl AsRef<[u8]>) -> Report {
    let path = temp_path(label);
    fs::write(&path, text).expect("write the temporary certificate");
    let report = diagnose(&path);
    let _ = fs::remove_file(&path);
    report
}

fn assert_ok(report: &Report, stage: Stage) {
    let outcome = report.outcome(stage);
    assert_eq!(
        outcome,
        &Outcome::Ok,
        "stage {} of {} was not ok: {:?} (detail: {})",
        stage.name(),
        report.path.display(),
        outcome,
        report.stage(stage).detail
    );
}

#[test]
fn both_fixtures_are_accepted_at_every_stage() {
    for name in ["add_comm_8.cert", "sub_add_64.cert"] {
        let report = diagnose(&fixture(name));
        for stage in Stage::ALL {
            assert_ok(&report, stage);
        }
        assert!(report.accepted(), "{}: {}", name, report.verdict());
        assert_eq!(report.verdict(), "ACCEPTED");
        assert_eq!(report.blobs.len(), 2, "{name}: one CNF and one LRAT blob");
        assert!(report.blobs.iter().all(|blob| blob.ok()));
        assert!(report.proposition.is_some());
        assert!(report.proposition_digest.is_some());
    }
}

#[test]
fn annotated_deletion_counts_are_measured_not_assumed() {
    let add = diagnose(&fixture("add_comm_8.cert"));
    let sub = diagnose(&fixture("sub_add_64.cert"));
    assert_eq!(add.annotated_deletions, Some(25));
    assert_eq!(sub.annotated_deletions, Some(196));
}

#[test]
fn rehash_control_refuses_at_lrat_accept_with_matching_digests() {
    let source = fs::read_to_string(fixture("add_comm_8.cert")).expect("read the fixture");
    let mutated = rehash_lrat(&source).expect("build the rehash control");
    assert_ne!(mutated, source, "the control must change the certificate");

    let report = diagnose_text("rehash", &mutated);
    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    assert_ok(&report, Stage::Digests);
    assert_ok(&report, Stage::Cnf);
    assert_ok(&report, Stage::Encoding);
    assert_ok(&report, Stage::LratGrammar);
    match report.outcome(Stage::LratAccept) {
        Outcome::Refused(reason) => assert!(
            reason.starts_with("logical refusal:"),
            "the control must be refused logically, got: {reason}"
        ),
        other => panic!("expected a refusal at lrat_accept, got {other:?}"),
    }
    assert_eq!(report.verdict(), "REFUSED AT lrat_accept");
}

#[test]
fn truncated_certificate_refuses_at_parse() {
    let text = fs::read_to_string(fixture("add_comm_8.cert")).expect("read the fixture");
    let cut = &text.as_bytes()[..text.len() / 2];
    let report = diagnose_text("truncated", cut);
    assert_ok(&report, Stage::Read);
    assert!(matches!(report.outcome(Stage::Parse), Outcome::Refused(_)));
    assert_eq!(report.outcome(Stage::Digests), &Outcome::NotAttempted);
    assert!(matches!(report.outcome(Stage::Cnf), Outcome::NotAttempted));
    assert_eq!(report.verdict(), "REFUSED AT parse");
}

#[test]
fn flipped_declared_digest_refuses_at_digests() {
    let text = fs::read_to_string(fixture("add_comm_8.cert")).expect("read the fixture");
    let mutated = flip_first_blob_digest(&text);
    let report = diagnose_text("flipped-digest", &mutated);
    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    assert!(matches!(
        report.outcome(Stage::Digests),
        Outcome::Refused(_)
    ));
    assert_eq!(report.outcome(Stage::Cnf), &Outcome::NotAttempted);
    assert!(report
        .blobs
        .iter()
        .any(|blob| !blob.digest_ok && !blob.ok()));
    assert_eq!(report.verdict(), "REFUSED AT digests");
}

/// Flip one hex digit of the first `blob` record's declared digest.
fn flip_first_blob_digest(text: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let index = lines
        .iter()
        .position(|line| line.starts_with("blob "))
        .expect("a blob record");
    let mut fields: Vec<String> = lines[index].split(' ').map(str::to_string).collect();
    let replacement = if fields[2].starts_with('0') { '1' } else { '0' };
    fields[2].replace_range(0..1, &replacement.to_string());
    lines[index] = fields.join(" ");
    let mut out = lines.join("\n");
    out.push('\n');
    out
}
