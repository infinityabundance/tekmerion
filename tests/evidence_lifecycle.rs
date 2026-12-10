//! T11.68.6 / T11.68.7 / T11.68.8 — regeneration preserves negatives, the
//! lifecycle is replayed in order, and a hand-guided construction record makes
//! the method explicit without promoting a cell.
//!
//! These tests drive the shipped generator (`tools/evidence_dimensions.py`) so
//! the behaviour under test is the same Python that writes the committed
//! evidence table:
//!
//! * `regenerated_dimensions_reproduce_the_hand_guided_row` — regenerate the
//!   table in historical mode and compare every dimension, row by row, against
//!   the committed authoritative `research/axis-a/evidence-dimensions.csv`.  The
//!   256th row's three dimensions (`no/no/no`) must be reproduced from its
//!   construction record, so there is no policy difference for it at all.
//! * `the_hand_guided_construction_record_is_valid` — the committed record
//!   validates and selects `independently_constructed=no` and
//!   `currently_reproducible=no`.
//! * `a_construction_record_with_bad_evidence_is_refused` — a record whose
//!   evidence bytes do not re-hash is refused.
//! * `a_synthetic_no_to_yes_promotion_is_refused` — a committed `no` that the
//!   regenerated table turns into `yes`, with no recorded policy difference, is
//!   a refusal.
//! * `a_recorded_policy_difference_allows_the_change` — the same promotion with
//!   a named policy and reason is allowed, so the check is not vacuous.
//! * `the_repeated_lifecycle_ends_superseded` — accept -> supersede -> reinstate
//!   -> supersede ends `superseded`; set subtraction would say otherwise.
//! * `an_illegal_lifecycle_transition_is_refused` — reinstating a task that is
//!   not superseded is refused.
//! * `the_real_event_stream_leaves_bignum_madd_accepted` — replaying the
//!   committed stream leaves the 256th row accepted.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generator() -> PathBuf {
    repo().join("tools/evidence_dimensions.py")
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new("python3")
        .arg(generator())
        .args(args)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running python3 {} {args:?}: {e}", generator().display()))
}

fn text(out: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-evidence-lifecycle-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

const DIMENSIONS_HEADER: &str = "task,historically_accepted,valid_proof,\
currently_reproducible,dependency_closed,artifact_bound,independently_constructed,\
statement_bound,revoked,currently_admissible,policy_differences\n";

/// Write a one-row dimension table with the given `independently_constructed`
/// value and optional `policy_differences` cell (already CSV-escaped).
fn dimension_fixture(dir: &Path, name: &str, independent: &str, policy: &str) -> PathBuf {
    let row =
        format!("demo.SYNTHETIC_CORRECT,yes,yes,yes,yes,yes,{independent},yes,no,yes,{policy}\n");
    let path = dir.join(name);
    fs::write(&path, format!("{DIMENSIONS_HEADER}{row}"))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

/// A CSV-escaped `policy_differences` cell that records the promotion.
fn recorded_difference() -> String {
    let json = "[{\"dimension\":\"independently_constructed\",\"committed\":\"no\",\
\"regenerated\":\"yes\",\"policy\":\"withholding-protocol-v1\",\
\"note\":\"synthetic recorded policy difference\"}]";
    format!("\"{}\"", json.replace('"', "\"\""))
}

#[test]
fn regenerated_dimensions_reproduce_the_hand_guided_row() {
    let dir = temp_dir("tree");
    let out = dir.join("regenerated.csv");
    let keys = dir.join("keys.csv");
    let out_str = out.display().to_string();
    let keys_str = keys.display().to_string();

    let generation = run(&[
        "--historical-audit",
        "--out",
        &out_str,
        "--evidence-keys-out",
        &keys_str,
    ]);
    assert!(
        generation.status.success(),
        "historical regeneration must succeed; output:\n{}",
        text(&generation)
    );
    let generation_report = text(&generation);
    assert!(
        generation_report.contains("construction_records 1 invalid 0"),
        "the committed construction record must validate; output:\n{generation_report}"
    );
    assert!(
        generation_report.contains("independently_constructed: yes=0 no=45 unknown=211"),
        "the 256th row's hand-guided construction must stay no; output:\n{generation_report}"
    );
    assert!(
        generation_report.contains("currently_reproducible: yes=0 no=45 unknown=211"),
        "the 256th row's known-emitter negative must stay no, not unknown; output:\n{generation_report}"
    );
    assert!(
        generation_report.contains("currently_admissible: yes=255 no=1 unknown=0"),
        "the 256th row's construction must be unbound, so it stays not admissible; output:\n{generation_report}"
    );

    let check = run(&["--check-dimensions", &out_str]);
    let report = text(&check);
    assert!(
        check.status.success(),
        "the regenerated table must preserve the authoritative negatives; output:\n{report}"
    );
    assert!(
        report.contains("policy_regressions 0"),
        "expected no unrecorded policy regressions; output:\n{report}"
    );
    // The worked case: the 256th row is reproduced from its construction record,
    // so it no longer needs a recorded policy difference.
    assert!(
        !report.contains("x86.bignum_madd.BIGNUM_MADD_CORRECT"),
        "the 256th row must reproduce, not record a difference; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_hand_guided_construction_record_is_valid() {
    let record = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let out = run(&["--check-construction-record", &record.display().to_string()]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "the committed construction record must validate; output:\n{report}"
    );
    assert!(report.contains("method hand-guided"), "{report}");
    assert!(
        report.contains("independently_constructed no construction-record:"),
        "the record must select independence no; output:\n{report}"
    );
    assert!(
        report.contains("currently_reproducible no construction-record:"),
        "the record must select reproducibility no; output:\n{report}"
    );
    assert!(report.contains("emitter_reproduces no"), "{report}");
    assert!(report.contains("hand_premises 12"), "{report}");
}

#[test]
fn a_construction_record_with_bad_evidence_is_refused() {
    let dir = temp_dir("bad-record");
    let path = dir.join("bad.construction.json");
    let body = r#"{
  "schema": "tekmerion.construction-record/1",
  "task": "demo.SYNTHETIC_CORRECT",
  "method": "hand-guided",
  "independently_constructed": false,
  "emitter_reproduces": false,
  "object": {"path": "object.o", "sha256": "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80"},
  "statement": {"frozen_sha256": "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18", "expected_conclusion_sha256": "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f"},
  "certificate": {"answer_sha256": "28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7", "conclusion_sha256": "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f"},
  "answer_binding": {"harness_answer_sha256": "28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7", "sealed_verdict_answer_sha256": "28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7", "differ": false, "binds": "sealed_verdict_answer_sha256"},
  "evidence": [{"kind": "receipt", "path": "demand.md", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
  "hand_choices": {"summary": "synthetic", "premises": ["p"], "terminal_stitch_facts": ["f"], "chosen_by": {"as_recorded": "synthetic"}, "chosen_at": "2026-12-10"},
  "claims": {"independently_constructed": false, "emitter_reproduced": false, "statement": "synthetic"}
}"#;
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let out = run(&["--check-construction-record", &path.display().to_string()]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "a record whose evidence does not re-hash must be refused; output:\n{report}"
    );
    assert!(
        report.contains("evidence[0]-missing:demand.md")
            || report.contains("evidence[0]-sha256-mismatch:demand.md"),
        "expected the bad evidence to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_synthetic_no_to_yes_promotion_is_refused() {
    let dir = temp_dir("promotion");
    let authoritative = dimension_fixture(&dir, "authoritative.csv", "no", "");
    let regenerated = dimension_fixture(&dir, "regenerated.csv", "yes", "");
    let out = run(&[
        "--check-dimensions",
        &regenerated.display().to_string(),
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
    ]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "a committed no promoted to yes must be refused; output:\n{report}"
    );
    assert!(
        report.contains(
            "demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:no-policy-difference"
        ),
        "expected the promotion to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_recorded_policy_difference_allows_the_change() {
    let dir = temp_dir("recorded");
    let authoritative = dimension_fixture(&dir, "authoritative.csv", "no", "");
    let regenerated = dimension_fixture(&dir, "regenerated.csv", "yes", &recorded_difference());
    let out = run(&[
        "--check-dimensions",
        &regenerated.display().to_string(),
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
    ]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "a promotion recorded with a policy and reason must be allowed; output:\n{report}"
    );
    assert!(
        report.contains("independently_constructed no->yes"),
        "the recorded difference must be printed; output:\n{report}"
    );
    assert!(report.contains("policy_regressions 0"));
    let _ = fs::remove_dir_all(&dir);
}

fn lifecycle_fixture(dir: &Path, name: &str, body: &str) -> PathBuf {
    let receipt = dir.join("receipt.md");
    fs::write(&receipt, "synthetic lifecycle receipt\n")
        .unwrap_or_else(|e| panic!("{}: {e}", receipt.display()));
    let path = dir.join(name);
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

fn event(receipt: &Path, kind: &str, previous: &str, new: &str) -> String {
    format!(
        "{{\"task\":\"demo.SYNTHETIC_CORRECT\",\"event\":\"{kind}\",\
\"previous_state\":\"{previous}\",\"new_state\":\"{new}\",\
\"receipt\":{:?},\"policy\":\"test-lifecycle-v1\",\"reason\":\"synthetic step\"}}",
        receipt.display().to_string()
    )
}

#[test]
fn the_repeated_lifecycle_ends_superseded() {
    let dir = temp_dir("repeated");
    let receipt = dir.join("receipt.md");
    let events = [
        event(&receipt, "accept", "proposed", "accepted"),
        event(&receipt, "supersede", "accepted", "superseded"),
        event(&receipt, "reinstate", "superseded", "accepted"),
        event(&receipt, "supersede", "accepted", "superseded"),
    ]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "four.json", &body);
    let out = run(&["--replay-events", &path.display().to_string()]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "a legal four-step lifecycle must replay; output:\n{report}"
    );
    assert!(
        report.contains("demo.SYNTHETIC_CORRECT: superseded"),
        "accept -> supersede -> reinstate -> supersede must end superseded; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_illegal_lifecycle_transition_is_refused() {
    let dir = temp_dir("illegal");
    let receipt = dir.join("receipt.md");
    let events = [
        event(&receipt, "accept", "proposed", "accepted"),
        event(&receipt, "reinstate", "accepted", "accepted"),
    ]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "illegal.json", &body);
    let out = run(&["--replay-events", &path.display().to_string()]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "reinstating a task that is not superseded must be refused; output:\n{report}"
    );
    assert!(
        report.contains("illegal-transition:reinstate:accepted->accepted"),
        "expected the illegal transition to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_real_event_stream_leaves_bignum_madd_accepted() {
    let out = run(&[
        "--replay-events",
        "research/receipts/supersession-events.json",
    ]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "the committed lifecycle stream must replay; output:\n{report}"
    );
    assert!(
        report.contains("x86.bignum_madd.BIGNUM_MADD_CORRECT: accepted"),
        "the reinstated 256th row must replay as accepted; output:\n{report}"
    );
}
