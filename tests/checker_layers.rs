//! RV.52 + RV.44: the six-layer negative-control taxonomy for the native
//! checker.
//!
//! Each layer mutates a committed fixture in exactly one way, recomputing
//! whatever the mutation implies, and asserts that the *intended* diagnostic
//! stage refuses. A refusal at any other layer is a test failure, not a pass.
//!
//! | layer | mutation | intended stage |
//! |-------|----------|----------------|
//! | identity | one flipped hex digit in a declared digest | `digests` |
//! | logical | LRAT antecedent changed, digests recomputed | `lrat_accept` |
//! | encoding | a different *valid* CNF, digests recomputed | `encoding` |
//! | conformance | annotation does not follow its addition | `lrat_grammar` |
//! | statement binding | `theorem` names a different existing step | `root` |
//! | parser integrity | truncated / invalid UTF-8 | `parse` (once) |
//!
//! The production checker remains the oracle: the `with_blob_bytes` helper only
//! rebuilds self-consistent certificate bytes through the public API.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::native::{Blob, BlobKind, Certificate, Cnf, Rule, Step, Term};
use tekmerion::tools::refcheck::{diagnose, rehash_lrat, Outcome, Report, Stage};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("native")
        .join(name)
}

fn fixture_text(name: &str) -> String {
    fs::read_to_string(fixture(name)).expect("read the fixture")
}

fn temp_path(label: &str) -> PathBuf {
    let dir = std::env::var_os("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        "checker-layers-{label}-{}-{serial}.cert",
        std::process::id()
    ))
}

fn diagnose_bytes(label: &str, bytes: &[u8]) -> Report {
    let path = temp_path(label);
    fs::write(&path, bytes).expect("write the temporary certificate");
    let report = diagnose(&path);
    let _ = fs::remove_file(&path);
    report
}

fn diagnose_text(label: &str, text: &str) -> Report {
    diagnose_bytes(label, text.as_bytes())
}

fn assert_ok(report: &Report, stage: Stage) {
    assert_eq!(
        report.outcome(stage),
        &Outcome::Ok,
        "stage {} was not ok: {:?} ({})",
        stage.name(),
        report.outcome(stage),
        report.stage(stage).detail
    );
}

fn assert_not_attempted(report: &Report, stage: Stage) {
    assert_eq!(
        report.outcome(stage),
        &Outcome::NotAttempted,
        "stage {} should not have been attempted, got {:?}",
        stage.name(),
        report.outcome(stage)
    );
}

fn refused(report: &Report, stage: Stage) -> &str {
    match report.outcome(stage) {
        Outcome::Refused(reason) => reason,
        other => panic!(
            "expected a refusal at {}, got {:?} (detail: {})",
            stage.name(),
            other,
            report.stage(stage).detail
        ),
    }
}

/// Every stage appears exactly once (one bitblast step in these fixtures). This
/// is the RV.33 invariant: invalid UTF-8 must not produce two `parse` outcomes.
fn assert_one_outcome_per_stage(report: &Report) {
    for stage in Stage::ALL {
        let count = report
            .stages
            .iter()
            .filter(|result| result.stage == stage)
            .count();
        assert_eq!(count, 1, "stage {} has {count} outcomes", stage.name());
    }
}

// ---------------------------------------------------------------------------
// Mutation helpers (public API only)
// ---------------------------------------------------------------------------

/// Rebuild the certificate after replacing the payload of the single `kind`
/// blob. Every digest — blob and the step's declared digest — is recomputed, so
/// only the payload's meaning changes.
fn with_blob_bytes(text: &str, kind: BlobKind, new_bytes: Vec<u8>) -> String {
    let cert = Certificate::parse(text).expect("fixture parses");
    let old_digest = cert
        .blobs()
        .iter()
        .find(|blob| blob.kind() == kind)
        .expect("the payload blob is present")
        .digest();
    let replacement = Blob::new(kind, new_bytes);
    let new_digest = replacement.digest();

    let steps: Vec<Step> = cert
        .steps()
        .iter()
        .map(|step| match step.rule() {
            Rule::Bitblast { cnf, lrat } => {
                let cnf = if *cnf == old_digest { new_digest } else { *cnf };
                let lrat = if *lrat == old_digest {
                    new_digest
                } else {
                    *lrat
                };
                Step::bitblast(step.id(), cnf, lrat, step.conclusion().clone())
            }
            _ => step.clone(),
        })
        .collect();
    let blobs: Vec<Blob> = cert
        .blobs()
        .iter()
        .filter(|blob| blob.digest() != old_digest)
        .cloned()
        .chain(std::iter::once(replacement))
        .collect();
    Certificate::new(cert.theorem_id(), steps, blobs)
        .expect("the rebuilt certificate is structurally valid")
        .render()
}

fn mutate_blob(text: &str, kind: BlobKind, f: impl FnOnce(&[u8]) -> Vec<u8>) -> String {
    let cert = Certificate::parse(text).expect("fixture parses");
    let old = cert
        .blobs()
        .iter()
        .find(|blob| blob.kind() == kind)
        .expect("the payload blob is present");
    let new_bytes = f(old.bytes());
    with_blob_bytes(text, kind, new_bytes)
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

/// Change the leading id of the first annotated-deletion record so it does not
/// follow the previous addition. The record stays syntactically valid.
fn break_annotation(bytes: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).expect("LRAT is UTF-8");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let index = lines
        .iter()
        .position(|line| {
            let mut fields = line.split(' ');
            matches!(
                (fields.next(), fields.next()),
                (Some(id), Some("d"))
                    if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
            )
        })
        .expect("an annotated deletion record");
    let mut fields: Vec<String> = lines[index].split(' ').map(str::to_string).collect();
    let id: u64 = fields[0].parse().expect("a clause id");
    fields[0] = (id + 1).to_string();
    lines[index] = fields.join(" ");
    let mut out = lines.join("\n");
    out.push('\n');
    out.into_bytes()
}

/// Add a valid `refl` decoy step and point `theorem` at it.
fn with_decoy_theorem(text: &str) -> String {
    let cert = Certificate::parse(text).expect("fixture parses");
    let x = Term::var(8, "x").expect("valid variable");
    let decoy = Step::refl(1, Term::eq(x.clone(), x).expect("well-sorted"));
    let mut steps: Vec<Step> = cert.steps().to_vec();
    steps.push(decoy);
    Certificate::new(1, steps, cert.blobs().to_vec())
        .expect("the decoy certificate is structurally valid")
        .render()
}

// ---------------------------------------------------------------------------
// Layer 1 — identity
// ---------------------------------------------------------------------------

#[test]
fn layer_identity_is_refused_at_digests() {
    let text = fixture_text("add_comm_8.cert");
    let mutated = flip_first_blob_digest(&text);
    let report = diagnose_text("identity", &mutated);

    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    let reason = refused(&report, Stage::Digests);
    assert_not_attempted(&report, Stage::Cnf);
    assert_eq!(report.verdict(), "REFUSED AT digests");
    println!(
        "layer=identity stage={} reason={reason}",
        Stage::Digests.name()
    );
}

// ---------------------------------------------------------------------------
// Layer 2 — logical
// ---------------------------------------------------------------------------

#[test]
fn layer_logical_is_refused_at_lrat_accept_with_digests_ok() {
    let text = fixture_text("add_comm_8.cert");
    let mutated = rehash_lrat(&text).expect("build the logical control");
    let report = diagnose_text("logical", &mutated);

    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    // The crucial part: the refusal is not short-circuited by the hash.
    assert_ok(&report, Stage::Digests);
    assert_ok(&report, Stage::Cnf);
    assert_ok(&report, Stage::Encoding);
    assert_ok(&report, Stage::LratGrammar);
    let reason = refused(&report, Stage::LratAccept);
    assert!(reason.starts_with("logical refusal:"), "got {reason}");
    assert_eq!(report.verdict(), "REFUSED AT lrat_accept");

    // Per-step attribution (RV.35): the stages name the bitblast step.
    assert_eq!(report.stage(Stage::Cnf).step_id, Some(0));
    assert_eq!(report.stage(Stage::Encoding).step_id, Some(0));
    assert_eq!(report.stage(Stage::LratGrammar).step_id, Some(0));
    assert_eq!(report.stage(Stage::LratAccept).step_id, Some(0));
    println!(
        "layer=logical stage={} reason={reason}",
        Stage::LratAccept.name()
    );
}

// ---------------------------------------------------------------------------
// Layer 3 — encoding
// ---------------------------------------------------------------------------

#[test]
fn layer_encoding_is_refused_at_encoding_with_a_different_valid_cnf() {
    let text = fixture_text("sub_add_64.cert");
    let other = Cnf::parse_dimacs(b"p cnf 1 1\n1 0\n").expect("a different, valid CNF");
    let mutated = with_blob_bytes(&text, BlobKind::Cnf, other.to_dimacs().into_bytes());
    let report = diagnose_text("encoding", &mutated);

    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    assert_ok(&report, Stage::Digests);
    // The replacement is a valid CNF, so the CNF stage accepts it; only the
    // byte comparison against the re-encoding can catch it.
    assert_ok(&report, Stage::Cnf);
    let reason = refused(&report, Stage::Encoding);
    assert_not_attempted(&report, Stage::LratGrammar);
    assert_not_attempted(&report, Stage::LratAccept);
    assert_eq!(report.verdict(), "REFUSED AT encoding");
    println!(
        "layer=encoding stage={} reason={reason}",
        Stage::Encoding.name()
    );
}

// ---------------------------------------------------------------------------
// Layer 4 — conformance
// ---------------------------------------------------------------------------

#[test]
fn layer_conformance_is_refused_at_lrat_grammar() {
    let text = fixture_text("add_comm_8.cert");
    let mutated = mutate_blob(&text, BlobKind::Lrat, break_annotation);
    let report = diagnose_text("conformance", &mutated);

    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    assert_ok(&report, Stage::Digests);
    assert_ok(&report, Stage::Cnf);
    assert_ok(&report, Stage::Encoding);
    let reason = refused(&report, Stage::LratGrammar);
    assert!(
        reason.contains("deletion annotation"),
        "the refusal must be the annotation conformance rule, got {reason}"
    );
    assert_not_attempted(&report, Stage::LratAccept);
    assert_eq!(report.verdict(), "REFUSED AT lrat_grammar");
    println!(
        "layer=conformance stage={} reason={reason}",
        Stage::LratGrammar.name()
    );
}

// ---------------------------------------------------------------------------
// Layer 5 — statement binding
// ---------------------------------------------------------------------------

#[test]
fn layer_statement_binding_is_refused_at_root() {
    let text = fixture_text("add_comm_8.cert");
    let mutated = with_decoy_theorem(&text);
    let report = diagnose_text("statement-binding", &mutated);

    assert_ok(&report, Stage::Read);
    assert_ok(&report, Stage::Parse);
    assert_ok(&report, Stage::Digests);
    assert_ok(&report, Stage::Cnf);
    assert_ok(&report, Stage::Encoding);
    assert_ok(&report, Stage::LratGrammar);
    assert_ok(&report, Stage::LratAccept);
    let reason = refused(&report, Stage::Root);
    assert!(
        reason.contains("not a bitblast step"),
        "the theorem must bind to the checked proof step, got {reason}"
    );
    assert_eq!(report.verdict(), "REFUSED AT root");
    println!(
        "layer=statement-binding stage={} reason={reason}",
        Stage::Root.name()
    );
}

// ---------------------------------------------------------------------------
// Layer 6 — parser integrity
// ---------------------------------------------------------------------------

#[test]
fn layer_parser_integrity_is_refused_at_parse_exactly_once() {
    let text = fixture_text("add_comm_8.cert");

    // Truncated: grammar cannot complete.
    let cut = &text.as_bytes()[..text.len() / 2];
    let report = diagnose_bytes("truncated", cut);
    assert_ok(&report, Stage::Read);
    let reason = refused(&report, Stage::Parse);
    assert_not_attempted(&report, Stage::Digests);
    assert_one_outcome_per_stage(&report);
    assert_eq!(report.verdict(), "REFUSED AT parse");
    println!(
        "layer=parser-integrity stage={} reason={reason} (truncated)",
        Stage::Parse.name()
    );

    // Invalid UTF-8 (RV.33): exactly one parse outcome, never a duplicate.
    let mut bytes = fs::read(fixture("add_comm_8.cert")).expect("read the fixture bytes");
    let middle = bytes.len() / 2;
    bytes[middle] = 0xFF;
    let report = diagnose_bytes("invalid-utf8", &bytes);
    assert_ok(&report, Stage::Read);
    let reason = refused(&report, Stage::Parse);
    assert!(reason.contains("not UTF-8"), "got {reason}");
    assert_not_attempted(&report, Stage::Digests);
    assert_one_outcome_per_stage(&report);
    assert_eq!(
        report
            .stages
            .iter()
            .filter(|result| result.stage == Stage::Parse)
            .count(),
        1,
        "invalid UTF-8 must produce exactly one parse outcome"
    );
    assert_eq!(report.verdict(), "REFUSED AT parse");
    println!(
        "layer=parser-integrity stage={} reason={reason} (invalid UTF-8)",
        Stage::Parse.name()
    );
}

// ---------------------------------------------------------------------------
// RV.36 — grammar is reported only through the point of refusal
// ---------------------------------------------------------------------------

#[test]
fn lrat_grammar_is_reported_only_through_the_refusal_point() {
    let text = fixture_text("add_comm_8.cert");

    // A logical failure at the empty-clause derivation, followed by a line that
    // is not valid LRAT. The single parse+replay pass stops at the logical
    // failure, so the trailing malformed record is never parsed: grammar is
    // known only through the refusal line.
    let logical = rehash_lrat(&text).expect("build the logical control");
    let logical_then_malformed = mutate_blob(&logical, BlobKind::Lrat, |bytes| {
        let mut out = bytes.to_vec();
        if !out.ends_with(b"\n") {
            out.push(b'\n');
        }
        out.extend_from_slice(b"this is not an lrat record\n");
        out
    });
    let report = diagnose_text("grammar-through-refusal", &logical_then_malformed);
    assert_ok(&report, Stage::LratGrammar);
    let grammar = report.stage(Stage::LratGrammar);
    assert!(
        grammar.detail.contains("only through line"),
        "grammar must be reported only through the refusal point, got: {}",
        grammar.detail
    );
    assert!(
        grammar.detail.contains("combined measurement"),
        "the timing must be labelled combined, got: {}",
        grammar.detail
    );
    let reason = refused(&report, Stage::LratAccept);
    assert_eq!(report.verdict(), "REFUSED AT lrat_accept");
    println!(
        "layer=grammar-through-refusal stage={} detail={} ; stage={} reason={reason}",
        Stage::LratGrammar.name(),
        grammar.detail,
        Stage::LratAccept.name()
    );

    // Contrast: the same malformed record *before* any logical failure is a
    // grammatical refusal, so the control is not merely ignoring malformed text.
    let malformed_first = mutate_blob(&text, BlobKind::Lrat, |bytes| {
        let mut out = b"this is not an lrat record\n".to_vec();
        out.extend_from_slice(bytes);
        out
    });
    let report = diagnose_text("grammar-malformed-first", &malformed_first);
    let reason = refused(&report, Stage::LratGrammar);
    assert!(
        !reason.contains("only through line"),
        "a malformed first record must be a full grammatical refusal, got {reason}"
    );
    assert_eq!(report.verdict(), "REFUSED AT lrat_grammar");
    println!(
        "control=malformed-before-logical stage={} reason={reason}",
        Stage::LratGrammar.name()
    );
}
