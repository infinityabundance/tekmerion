//! T11.68.6 / T11.68.7 — regeneration preserves negatives, and the lifecycle is
//! replayed in order.
//!
//! These tests drive the shipped generator (`tools/evidence_dimensions.py`) so
//! the behaviour under test is the same Python that writes the committed
//! evidence table:
//!
//! * `regenerated_dimensions_preserve_authoritative_negatives` — regenerate the
//!   table in historical mode and compare every dimension, row by row, against
//!   the committed authoritative `research/axis-a/evidence-dimensions.csv`.  It
//!   must pass because the 256th row's differences are recorded as data.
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
fn regenerated_dimensions_preserve_authoritative_negatives() {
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
    // The worked case: the 256th row's known negatives are recorded, not erased.
    assert!(
        report.contains(
            "policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT \
independently_constructed no->unknown"
        ),
        "the 256th row must record its independent-construction difference; output:\n{report}"
    );
    assert!(
        report.contains(
            "policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT \
currently_admissible no->yes"
        ),
        "the 256th row must record its admissibility difference; output:\n{report}"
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
