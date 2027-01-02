//! T11.68.6 / T11.68.7 / T11.68.8 / T11.69.3 / T11.69.4 / T11.69.5 — a
//! negative may only become positive when it cites an artefact that re-checks,
//! both assessments are kept, and a lifecycle transition is authorised by its
//! evidence.
//!
//! These tests drive the shipped generator (`tools/evidence_dimensions.py`) so
//! the behaviour under test is the same Python that writes the committed
//! evidence table:
//!
//! * `regenerated_dimensions_reproduce_the_hand_guided_row` — regenerate the
//!   table in historical mode and compare every dimension against the committed
//!   authoritative table.  The 256th row's three dimensions stay `no`.
//! * `the_256th_row_keeps_historical_and_strict_assessments` — the 256th row
//!   carries `historical=yes` and `strict=no` side by side.
//! * `a_strict_change_does_not_alter_the_historical_assessment` — removing the
//!   construction record moves only the strict verdict.
//!
//! T11.70.6: the two tests below control one ledger hole from both sides;
//! removing either one must fail the suite.
//!
//! * `a_synthetic_no_to_yes_promotion_is_refused` (side 2) — a bare column
//!   edit flips `independently_constructed` from `no` to `yes` with no cited
//!   evidence and `--check-dimensions` refuses it by name.
//! * `a_fabricated_policy_promotion_is_refused` (side 1) — an unknown policy id
//!   plus an arbitrary reason is refused by name.  A fabricated policy cannot
//!   launder the same flip.
//! * `a_promotion_without_cited_evidence_is_refused` — a valid policy and a
//!   reason are not enough.
//! * `a_genuine_promotion_with_a_bound_observation_passes` — an admitted
//!   observation record authorises the promotion.
//! * lifecycle: replay in order, refuse an illegal transition, refuse a wrong
//!   artifact digest, refuse an artifact that disagrees with its receipt, and
//!   keep two artifacts of one task in separate states.
//! * `the_real_event_stream_leaves_bignum_madd_accepted` — the committed stream
//!   replays authorised by its committed artifact identities.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

use sha2::{Digest, Sha256};
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::py_json::{self, ParseOptions};

#[path = "t11_131_8d_support/mod.rs"]
mod support;

static RUN_LOCK: Mutex<()> = Mutex::new(());

/// Serializes generator commands in this test binary.  It never touches the
/// real proof tree and never locks/unlocks anything.
struct ProofAccessLock {
    _guard: MutexGuard<'static, ()>,
}

impl ProofAccessLock {
    fn acquire() -> ProofAccessLock {
        ProofAccessLock {
            _guard: RUN_LOCK.lock().unwrap_or_else(|e| e.into_inner()),
        }
    }
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generator() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_evidence_dimensions"))
}

fn run(args: &[&str]) -> std::process::Output {
    let _lock = ProofAccessLock::acquire();
    Command::new(generator())
        .args(args)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running {} {args:?}: {e}", generator().display()))
}

fn proof_access() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_proof_access"))
}

fn assert_locked() {
    let _lock = ProofAccessLock::acquire();
    let status = Command::new(proof_access())
        .arg("status")
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running proof_access status: {e}"));
    assert!(status.status.success(), "proof_access status failed");
    assert!(
        String::from_utf8_lossy(&status.stdout).contains("\"locked\": true"),
        "the proof tree must be locked; status: {}",
        String::from_utf8_lossy(&status.stdout)
    );
}

/// Build a small synthetic bound-observation fixture under `dir` with the
/// native Rust fixture builder.  The fixture's semantics model and all
/// referenced artifacts live in the temp directory; the real proof tree is
/// never read or unlocked.
fn bound_observation_fixture(dir: &Path, task: &str) -> PathBuf {
    let root = dir.join("bound-fixture");
    support::build_bound_fixture(&repo(), &root, task, None, None).record_path
}

fn text(out: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    text
}

fn hand_choices_tool() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_hand_choices"))
}

fn run_hand_choices(args: &[&str]) -> std::process::Output {
    let _lock = ProofAccessLock::acquire();
    Command::new(hand_choices_tool())
        .args(args)
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running {} {args:?}: {e}", hand_choices_tool().display()))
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

fn sha256_hex(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let digest = Sha256::digest(&bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

const DIMENSIONS_HEADER: &str = "task,historically_accepted,valid_proof,\
currently_reproducible,dependency_closed,artifact_bound,independently_constructed,\
statement_bound,revoked,currently_admissible,policy_differences\n";

const TASK_256: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
const OBSERVATION_TASK: &str = "x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT";
const STATEMENT_SHA: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// A CSV-escaped `policy_differences` cell.
fn policy_cell(json: &str) -> String {
    format!("\"{}\"", json.replace('"', "\"\""))
}

/// Write a one-row dimension table.  Every dimension is `yes` except the two the
/// caller chooses.
fn dimension_fixture(
    dir: &Path,
    name: &str,
    task: &str,
    independent: &str,
    admissible: &str,
    policy: &str,
) -> PathBuf {
    let row = format!("{task},yes,yes,yes,yes,yes,{independent},yes,no,{admissible},{policy}\n");
    let path = dir.join(name);
    fs::write(&path, format!("{DIMENSIONS_HEADER}{row}"))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

/// A `policy_differences` JSON list with one promotion entry.
fn promotion_entry(dimension: &str, policy: &str, evidence: Option<&str>) -> String {
    let mut json = format!(
        "[{{\"dimension\":\"{dimension}\",\"committed\":\"no\",\
\"regenerated\":\"yes\",\"policy\":\"{policy}\",\
\"note\":\"synthetic recorded policy difference\""
    );
    if let Some(evidence) = evidence {
        json.push_str(&format!(",\"evidence\":{evidence}"));
    }
    json.push_str("}]");
    json
}

// ---------------------------------------------------------------------------
// Dimension regeneration and dual assessments (T11.68.6 / T11.69.4)
// ---------------------------------------------------------------------------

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
        generation_report.contains("construction_records 21 invalid 0"),
        "the committed construction records must validate; output:\n{generation_report}"
    );
    assert!(
        generation_report.contains("independently_constructed: yes=0 no=65 unknown=228"),
        "the twenty-one construction records (madd, cmadd, the two p384 demont \
         records, the three deamont reserve2 records, the T11.139.14 admitted \
         rows, the T11.139.35 admitted rows, the T11.140.1 admitted row, the \
         T11.142.5 admitted x86 tomont_p384 row, the T11.145 admitted rows, the \
         T11.146 admitted row, the T11.149 admitted row and the T11.151.9 \
         admitted row) \
         must select no; output:\n{generation_report}"
    );
    // T11.131.8 suite fix / T11.139.14 / T11.137.7: before the authorised
    // census refresh the committed rows recorded older emitter source
    // identities, so every row was `unknown` (`stale-emitter-source`). The
    // T11.137.7 refresh re-emitted the 286 accepted rows with the current
    // debug emitters at the time. On this working tree the T11.140.3 source
    // changes moved the current emitter source identity again, so the honest
    // live historical-audit census over the 287 accepted rows was yes=0
    // no=140 unknown=147. The T11.142.5 admission adds the 288th accepted row
    // (x86.bignum_tomont_p384), whose recorded emitter source identity also
    // differs from the current source, so the live census is yes=0 no=140
    // unknown=148: 140 recorded SHA mismatches remain `no`, and 148 rows are
    // `unknown` because their recorded emitter source identity predates the
    // current source. Do not rewrite the recorded census to claim
    // reproducibility without re-emission.
    // The T11.150.3 addition of TEKMERION_BLC_STATS to src/tools/config.rs
    // moved the live emitter source identity from 7931297b to 01dedbca; the
    // documented census refresh then re-emitted all 292 rows at that source
    // identity, and the T11.151.9 admission brought the census to 293 rows at
    // the same source identity, so the honest live census is yes=145 no=148
    // unknown=0.
    assert!(
        generation_report.contains("currently_reproducible: yes=145 no=148 unknown=0"),
        "the reproducibility census must match the live source identity; output:\n{generation_report}"
    );
    assert_eq!(
        read_cell(&out, TASK_256, "currently_reproducible"),
        "no",
        "the 256th row's known-emitter negative must stay no, not unknown"
    );
    assert!(
        generation_report.contains("currently_admissible: yes=272 no=21 unknown=0"),
        "in historical mode without --bound-observations the twenty-one construction \
         records are unbound; output:\n{generation_report}"
    );
    assert!(
        generation_report.contains(
            "observation_denominator 260 admitted, 33 refused, of 293 \
             (benchmark 260/293, extra 0/0)"
        ),
        "the observation denominator must be reported exactly, split into the \
         benchmark population and the extra (non-benchmark) observations; \
         output:\n{generation_report}"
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
    let _ = fs::remove_dir_all(&dir);
}

/// Read one CSV column value for one task using the native CSV helper (the
/// `assessments` cell is JSON, so splitting on commas in Rust is not safe).
fn read_cell(path: &Path, task: &str, column: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_script_support"))
        .args(["csv-field"])
        .arg("--csv")
        .arg(path)
        .arg("--task")
        .arg(task)
        .arg("--field")
        .arg(column)
        .output()
        .unwrap_or_else(|e| panic!("script_support csv-field helper: {e}"));
    assert!(
        out.status.success(),
        "reading {} from {}: {}",
        column,
        path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn assessment_verdicts(cell: &str) -> (String, String) {
    let document = py_json::parse(cell, ParseOptions::relaxed())
        .unwrap_or_else(|error| panic!("parsing assessments: {error:?}"));
    let field = |group: &str| -> String {
        document
            .get(group)
            .and_then(|value| value.get("verdict"))
            .and_then(py_json::J::as_str)
            .unwrap_or_default()
            .to_string()
    };
    (field("historical"), field("strict"))
}

#[test]
fn the_256th_row_keeps_historical_and_strict_assessments() {
    let dir = temp_dir("dual");
    let out = dir.join("dual.csv");
    let keys = dir.join("dual-keys.csv");
    let generation = run(&[
        "--historical-audit",
        "--out",
        &out.display().to_string(),
        "--evidence-keys-out",
        &keys.display().to_string(),
    ]);
    assert!(
        generation.status.success(),
        "generation must succeed; output:\n{}",
        text(&generation)
    );
    let cell = read_cell(&out, TASK_256, "assessments");
    assert!(
        cell.contains("\"policy\":\"historical\"") && cell.contains("\"policy\":\"strict\""),
        "the cell must key both assessments by policy: {cell}"
    );
    let (historical, strict) = assessment_verdicts(&cell);
    assert_eq!(
        historical, "yes",
        "the weaker historical fold admits the 256th row: {cell}"
    );
    assert_eq!(
        strict, "no",
        "the stricter observation fold does not: {cell}"
    );
    // The primary column is the strict verdict; the historical verdict is not
    // substituted for it.
    assert_eq!(read_cell(&out, TASK_256, "currently_admissible"), "no");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_strict_change_does_not_alter_the_historical_assessment() {
    let dir = temp_dir("independent");
    let empty_records = dir.join("no-records");
    fs::create_dir_all(&empty_records).unwrap();

    // A one-row authoritative table whose admissibility is `yes` so removing the
    // construction record cannot look like an uncited promotion to `yes`.
    let row = format!("{TASK_256},yes,yes,no,yes,yes,no,yes,no,yes\n");
    let authoritative = dir.join("authoritative.csv");
    let header = DIMENSIONS_HEADER.replace(",policy_differences", "");
    fs::write(&authoritative, format!("{header}{row}")).unwrap();

    let with_path = dir.join("with.csv");
    let with_record = run(&[
        "--historical-audit",
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
        "--out",
        &with_path.display().to_string(),
        "--evidence-keys-out",
        &dir.join("with-keys.csv").display().to_string(),
    ]);
    assert!(
        with_record.status.success(),
        "generation with the record must succeed; output:\n{}",
        text(&with_record)
    );

    let without_path = dir.join("without.csv");
    let without = run(&[
        "--historical-audit",
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
        "--construction-records",
        &empty_records.display().to_string(),
        "--out",
        &without_path.display().to_string(),
        "--evidence-keys-out",
        &dir.join("without-keys.csv").display().to_string(),
    ]);
    assert!(
        without.status.success(),
        "generation without the record must succeed; output:\n{}",
        text(&without)
    );

    let (historical_with, strict_with) =
        assessment_verdicts(&read_cell(&with_path, TASK_256, "assessments"));
    let (historical_without, strict_without) =
        assessment_verdicts(&read_cell(&without_path, TASK_256, "assessments"));
    assert_eq!(historical_with, "yes");
    assert_eq!(historical_without, "yes");
    assert_eq!(
        historical_with, historical_without,
        "a change on the strict side must not alter the historical assessment"
    );
    assert_eq!(strict_with, "no");
    assert_eq!(
        strict_without, "yes",
        "removing the record leaves the strict fold with no extra conjunct"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Cited evidence for promotion (T11.69.3 / T11.70.6)
//
// ONE HOLE, TWO SIDES.  The ledger is only as strong as the weaker control:
//   side 1 (fabrication) — a_fabricated_policy_promotion_is_refused
//   side 2 (bare flip)   — a_synthetic_no_to_yes_promotion_is_refused
// Side 2 proves a `no` cannot become `yes` by editing the column; side 1 proves
// a made-up policy cannot authorise the same edit.  Removing either test leaves
// the other side untested, so each is required by the suite.
// ---------------------------------------------------------------------------

#[test]
fn a_synthetic_no_to_yes_promotion_is_refused() {
    let dir = temp_dir("promotion");
    let authoritative = dimension_fixture(
        &dir,
        "authoritative.csv",
        "demo.SYNTHETIC_CORRECT",
        "no",
        "yes",
        "",
    );
    let regenerated = dimension_fixture(
        &dir,
        "regenerated.csv",
        "demo.SYNTHETIC_CORRECT",
        "yes",
        "yes",
        "",
    );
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
        "expected the bare promotion to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_fabricated_policy_promotion_is_refused() {
    let dir = temp_dir("fabricated-policy");
    let authoritative = dimension_fixture(
        &dir,
        "authoritative.csv",
        "demo.SYNTHETIC_CORRECT",
        "no",
        "yes",
        "",
    );
    let entry = promotion_entry("independently_constructed", "invented-policy-v1", None);
    let regenerated = dimension_fixture(
        &dir,
        "regenerated.csv",
        "demo.SYNTHETIC_CORRECT",
        "yes",
        "yes",
        &policy_cell(&entry),
    );
    let out = run(&[
        "--check-dimensions",
        &regenerated.display().to_string(),
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
    ]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "a fabricated policy must be refused; output:\n{report}"
    );
    assert!(
        report.contains("unknown-policy:invented-policy-v1"),
        "the unknown policy id must be refused by name; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_promotion_without_cited_evidence_is_refused() {
    let dir = temp_dir("uncited");
    let authoritative = dimension_fixture(
        &dir,
        "authoritative.csv",
        "demo.SYNTHETIC_CORRECT",
        "no",
        "yes",
        "",
    );
    // A *real* policy id and a reason are not evidence.
    let entry = promotion_entry("independently_constructed", "withholding-protocol-v1", None);
    let regenerated = dimension_fixture(
        &dir,
        "regenerated.csv",
        "demo.SYNTHETIC_CORRECT",
        "yes",
        "yes",
        &policy_cell(&entry),
    );
    let out = run(&[
        "--check-dimensions",
        &regenerated.display().to_string(),
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
    ]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "a promotion with no cited evidence must be refused; output:\n{report}"
    );
    assert!(
        report.contains("uncited-promotion"),
        "expected the missing citation to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_genuine_promotion_with_a_bound_observation_passes() {
    let dir = temp_dir("genuine");
    let authoritative =
        dimension_fixture(&dir, "authoritative.csv", OBSERVATION_TASK, "yes", "no", "");
    let record = bound_observation_fixture(&dir, OBSERVATION_TASK);
    assert!(
        record.is_file(),
        "the synthetic bound-observation fixture is missing: {}",
        record.display()
    );
    let exposure_log = repo().join("research/axis-a/proof-consultations.jsonl");
    let exposure_before = fs::read(&exposure_log).unwrap_or_default();
    let evidence = format!(
        "{{\"kind\":\"observation-record\",\"path\":{:?},\"sha256\":\"{}\"}}",
        record.display().to_string(),
        sha256_hex(&record)
    );
    let entry = promotion_entry(
        "currently_admissible",
        "reviewer-conjunction-v1",
        Some(&evidence),
    );
    let regenerated = dimension_fixture(
        &dir,
        "regenerated.csv",
        OBSERVATION_TASK,
        "yes",
        "yes",
        &policy_cell(&entry),
    );
    let out = run(&[
        "--check-dimensions",
        &regenerated.display().to_string(),
        "--authoritative-dimensions",
        &authoritative.display().to_string(),
    ]);
    let exposure_after = fs::read(&exposure_log).unwrap_or_default();
    assert_eq!(
        exposure_after, exposure_before,
        "no exposure record may be added by a fixture-only test"
    );
    assert!(!String::from_utf8_lossy(&exposure_after).contains("test-suite"));
    assert_locked();
    let report = text(&out);
    assert!(
        out.status.success(),
        "a promotion citing an admitted observation must be allowed; output:\n{report}"
    );
    assert!(
        report.contains("policy-difference") && report.contains("currently_admissible no->yes"),
        "the cited promotion must be printed; output:\n{report}"
    );
    assert!(report.contains("policy_regressions 0"));
    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Lifecycle authentication (T11.69.5)
// ---------------------------------------------------------------------------

fn lifecycle_fixture(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, body).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

/// Create an artifact and a one-task binding table.  Returns
/// `(artifact path, artifact sha256, binding csv path)`.
fn artifact_fixture(dir: &Path, tag: &str) -> (PathBuf, String, PathBuf) {
    let artifact = dir.join(format!("{tag}.o"));
    fs::write(&artifact, format!("synthetic artifact {tag}\n"))
        .unwrap_or_else(|e| panic!("{}: {e}", artifact.display()));
    let digest = sha256_hex(&artifact);
    let binding = dir.join(format!("{tag}-bindings.csv"));
    fs::write(
        &binding,
        format!(
            "task,object_path,object_sha256,derivation\n\
demo.SYNTHETIC_CORRECT,{},{},test\n",
            artifact.display(),
            digest
        ),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", binding.display()));
    (artifact, digest, binding)
}

fn event(
    receipt: &Path,
    kind: &str,
    previous: &str,
    new: &str,
    artifact: &Path,
    artifact_sha: &str,
    policy: &str,
) -> String {
    format!(
        "{{\"task\":\"demo.SYNTHETIC_CORRECT\",\"event\":\"{kind}\",\
\"previous_state\":\"{previous}\",\"new_state\":\"{new}\",\
\"artifact\":{:?},\"artifact_sha256\":\"{artifact_sha}\",\
\"statement_sha256\":\"{STATEMENT_SHA}\",\
\"receipt\":{:?},\"policy\":\"{policy}\",\"reason\":\"synthetic step\"}}",
        artifact.display().to_string(),
        receipt.display().to_string()
    )
}

fn replay(path: &Path, binding: &Path) -> std::process::Output {
    run(&[
        "--replay-events",
        &path.display().to_string(),
        "--artifact-bindings",
        &binding.display().to_string(),
    ])
}

const TEST_POLICY: &str = "ordered-evidence-lifecycle-v1";

#[test]
fn the_repeated_lifecycle_ends_superseded() {
    let dir = temp_dir("repeated");
    let receipt = dir.join("receipt.md");
    fs::write(&receipt, "synthetic lifecycle receipt\n").unwrap();
    let (artifact, digest, binding) = artifact_fixture(&dir, "repeated");
    let events = [
        event(
            &receipt,
            "accept",
            "proposed",
            "accepted",
            &artifact,
            &digest,
            TEST_POLICY,
        ),
        event(
            &receipt,
            "supersede",
            "accepted",
            "superseded",
            &artifact,
            &digest,
            TEST_POLICY,
        ),
        event(
            &receipt,
            "reinstate",
            "superseded",
            "accepted",
            &artifact,
            &digest,
            TEST_POLICY,
        ),
        event(
            &receipt,
            "supersede",
            "accepted",
            "superseded",
            &artifact,
            &digest,
            TEST_POLICY,
        ),
    ]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "four.json", &body);
    let out = replay(&path, &binding);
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
    fs::write(&receipt, "synthetic lifecycle receipt\n").unwrap();
    let (artifact, digest, binding) = artifact_fixture(&dir, "illegal");
    let events = [
        event(
            &receipt,
            "accept",
            "proposed",
            "accepted",
            &artifact,
            &digest,
            TEST_POLICY,
        ),
        event(
            &receipt,
            "reinstate",
            "accepted",
            "accepted",
            &artifact,
            &digest,
            TEST_POLICY,
        ),
    ]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "illegal.json", &body);
    let out = replay(&path, &binding);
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
fn a_lifecycle_event_with_a_wrong_artifact_digest_is_refused() {
    let dir = temp_dir("wrong-artifact");
    let receipt = dir.join("receipt.md");
    fs::write(&receipt, "synthetic lifecycle receipt\n").unwrap();
    let (artifact, _digest, binding) = artifact_fixture(&dir, "wrong-artifact");
    let events = [event(
        &receipt,
        "accept",
        "proposed",
        "accepted",
        &artifact,
        &"00".repeat(32),
        TEST_POLICY,
    )]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "wrong.json", &body);
    let out = replay(&path, &binding);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "an artifact digest that disagrees with the binding must be refused; output:\n{report}"
    );
    assert!(
        report.contains("artifact-digest-disagrees-with-bound-record"),
        "expected the artifact mismatch to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_event_whose_artifact_digest_disagrees_with_its_receipt_is_refused() {
    let dir = temp_dir("receipt-disagrees");
    let receipt = dir.join("receipt.md");
    let (artifact, digest, binding) = artifact_fixture(&dir, "receipt-disagrees");
    fs::write(&receipt, format!("artifact_sha256={}\n", "00".repeat(32))).unwrap();
    let events = [event(
        &receipt,
        "accept",
        "proposed",
        "accepted",
        &artifact,
        &digest,
        TEST_POLICY,
    )]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "receipt.json", &body);
    let out = replay(&path, &binding);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "an artifact digest that disagrees with its receipt must be refused; output:\n{report}"
    );
    assert!(
        report.contains("artifact-digest-disagrees-with-receipt"),
        "expected the receipt disagreement to be named; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn two_artifacts_of_the_same_task_keep_separate_state() {
    let dir = temp_dir("two-artifacts");
    let receipt = dir.join("receipt.md");
    fs::write(&receipt, "synthetic lifecycle receipt\n").unwrap();

    let first = dir.join("first.o");
    let second = dir.join("second.o");
    fs::write(&first, b"first artifact\n").unwrap();
    fs::write(&second, b"second artifact\n").unwrap();
    let first_sha = sha256_hex(&first);
    let second_sha = sha256_hex(&second);
    let binding = dir.join("two-bindings.csv");
    fs::write(
        &binding,
        format!(
            "task,object_path,object_sha256,derivation\n\
demo.SYNTHETIC_CORRECT,{},{},test\n\
demo.SYNTHETIC_CORRECT,{},{},test\n",
            first.display(),
            first_sha,
            second.display(),
            second_sha
        ),
    )
    .unwrap();

    let events = [
        event(
            &receipt,
            "accept",
            "proposed",
            "accepted",
            &first,
            &first_sha,
            TEST_POLICY,
        ),
        event(
            &receipt,
            "accept",
            "proposed",
            "accepted",
            &second,
            &second_sha,
            TEST_POLICY,
        ),
        event(
            &receipt,
            "supersede",
            "accepted",
            "superseded",
            &first,
            &first_sha,
            TEST_POLICY,
        ),
    ]
    .join(",");
    let body = format!(
        "{{\"schema\":\"tekmerion.supersession-events/4\",\"lifecycle_events\":[{events}]}}\n"
    );
    let path = lifecycle_fixture(&dir, "two.json", &body);
    let out = replay(&path, &binding);
    let report = text(&out);
    assert!(
        out.status.success(),
        "two artifacts of one task must keep independent state; output:\n{report}"
    );
    assert!(
        report.contains(&format!("{}]: superseded", first.display())),
        "the first artifact must be superseded; output:\n{report}"
    );
    assert!(
        report.contains(&format!("{}]: accepted", second.display())),
        "the second artifact must remain accepted; output:\n{report}"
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

// ---------------------------------------------------------------------------
// Construction-record validity (T11.68.8)
// ---------------------------------------------------------------------------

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
    assert!(report.contains("emitter_reproduces yes"), "{report}");
    assert!(report.contains("hand_choices_count 1"), "{report}");
    assert!(
        report
            .contains("hand_choices_items 18 derived=13 no_longer_needed=5 still_hand_supplied=0"),
        "the recomputed per-item states must be reported; output:\n{report}"
    );
    assert!(
        report.contains("hand_authored_texts 7 routine_specific=1")
            && report.contains("PASS_CLOSE_TACTIC kind=text")
            && report.contains("lines=394"),
        "the routine-specific closing template must be counted; output:\n{report}"
    );
    // The historical arrays are retained as input; the count is the number of
    // still-hand-supplied items, not their length (T11.72.7 / XCII.439).
    assert!(report.contains("hand_premises 12"), "{report}");
}

#[test]
fn the_templated_cmadd_construction_record_is_valid() {
    let record = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json"
    ));
    let out = run(&["--check-construction-record", &record.display().to_string()]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "the templated cmadd construction record must validate; output:\n{report}"
    );
    assert!(report.contains("method templated"), "{report}");
    assert!(report.contains("emitter_reproduces yes"), "{report}");
    assert!(
        report.contains("independently_constructed no construction-record:"),
        "the templated record must select independence no; output:\n{report}"
    );
    assert!(report.contains("hand_choices_count 2"), "{report}");
    assert!(
        report.contains("hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0"),
        "the four historical decisions must be reported; output:\n{report}"
    );
    assert!(
        report.contains("hand_authored_texts 8 routine_specific=2"),
        "only the route template and outer library remain routine-specific; output:\n{report}"
    );
    assert!(
        report.contains(
            "CMADD_TACTIC_TEMPLATE kind=text source=tools/cmadd_tactic_template.ml lines=3567"
        ),
        "the routine-specific route template must be counted; output:\n{report}"
    );
    assert!(
        report.contains(
            "CMADD_M1_LIBRARY_CHECK kind=text source=src/tools/arith_derive/cmadd_primitives.rs"
        ) && report.contains(
            "CMADD_ANSWER_ASSEMBLY kind=text source=src/tools/arith_derive/structured_answer.rs"
        ),
        "the typed m1/assembly operators must be recorded as non-routine-specific; output:\n{report}"
    );
    for decision in [
        "CMADD_EXIT_SPLIT",
        "CMADD_INVARIANT_A_BOUND",
        "CMADD_INVARIANT_CARRY_BOUND",
        "CMADD_N1_CAPTURE",
    ] {
        assert!(
            report.contains(&format!("{decision} kind=decision")),
            "{decision} must be documented; output:\n{report}"
        );
    }
}

#[test]
fn the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair() {
    // T11.72.7 / XCII.439: the tool recomputes the record from a sealed
    // CheckedVerdict and an emitter answer.  The record is copied to a temp
    // directory; the ledgers are redirected there so the test never mutates
    // the committed evidence table.
    let dir = temp_dir("recompute-record");
    let record = dir.join("x86.bignum_madd.construction.json");
    let committed = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let body = fs::read_to_string(&committed).unwrap_or_else(|e| panic!("{}", e));
    fs::write(&record, body).unwrap_or_else(|e| panic!("{}", e));

    let answer = dir.join("answer.ml");
    let markers = concat!(
        "TOTAL_EQ PEQ1 PEQ2 PEQ3 MADD_PASS_CARRIES CONV_TAC NUM_REDUCE_CONV ",
        "ENSURES_WHILE_PADOWN_TAC findshape C4_OVERFLOW_ZERO_X86 C4_PREFIX_INDEX ",
        "ENSURES_WHILE_UP_TAC NESTED_PASS_TRANSPORT SPLIT_GENERIC ",
        "STORE_FRAME_CARRY STORE_FRAME_SHIFT_CARRY MADD_EXIT_TOP_BOUND_X ",
        "MADD_EXIT_SUM_BOUND MADD_SHIFT_NO_TOP STORE_FRAME_CONSERVATION ",
        "CONSERV_STORE_FACTOR NESTED_CONSERVATION CONSERV_CARRY_EXPAND carry_nm\n"
    );
    fs::write(&answer, markers).unwrap_or_else(|e| panic!("{}", e));
    let answer_sha = sha256_hex(&answer);
    let verdict = dir.join("verdict.txt");
    let conclusion = "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f";
    let object = "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80";
    fs::write(
        &verdict,
        format!(
            "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256={conclusion} \
             answer_sha256={answer_sha} object_sha256={object} hyp=0 frees=0 \
             mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n"
        ),
    )
    .unwrap_or_else(|e| panic!("{}", e));

    let dimensions = dir.join("evidence-dimensions.csv");
    fs::copy(
        repo().join("research/axis-a/evidence-dimensions.csv"),
        &dimensions,
    )
    .unwrap_or_else(|e| panic!("{}", e));
    let ledger = dir.join("hand-choices.csv");
    let receipt = repo().join("research/receipts/xcii438-emitter-closing.md");

    let record_arg = record.display().to_string();
    let verdict_arg = verdict.display().to_string();
    let answer_arg = answer.display().to_string();
    let receipt_arg = receipt.display().to_string();
    let dimensions_arg = dimensions.display().to_string();
    let ledger_arg = ledger.display().to_string();
    let args = [
        "--recompute-construction-record",
        &record_arg,
        "--verdict",
        &verdict_arg,
        "--answer",
        &answer_arg,
        "--classification",
        &receipt_arg,
        "--evidence-dimensions-out",
        &dimensions_arg,
        "--hand-choices-out",
        &ledger_arg,
    ];

    let ok = run(&args);
    let report = text(&ok);
    assert!(
        ok.status.success(),
        "the recompute must succeed on the real pair; output:\n{report}"
    );
    let written = fs::read_to_string(&record).unwrap_or_else(|e| panic!("{}", e));
    assert!(
        written.contains("\"emitter_reproduces\": true"),
        "{written}"
    );
    assert!(written.contains("\"count\": 1"), "{written}");
    assert!(written.contains("\"derived\": 13"), "{written}");
    assert!(
        report.contains("hand_choices_count 1 = 1 routine-specific hand-authored text(s) + 0 still_hand_supplied of 18 historical items"),
        "{report}"
    );
    let ledger_body = fs::read_to_string(&ledger).unwrap_or_else(|e| panic!("{}", e));
    assert!(
        ledger_body.contains(",true,1,12,6,13,5,0,1,18,"),
        "{ledger_body}"
    );

    // The refusal control: a verdict that names a different answer must touch
    // nothing.  The record's digest is the same before and after.
    let before = sha256_hex(&record);
    let bad_verdict = dir.join("verdict.mismatch.txt");
    fs::write(
        &bad_verdict,
        format!(
            "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256={conclusion} \
             answer_sha256={} object_sha256={object} hyp=0 frees=0 \
             mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n",
            "0".repeat(64)
        ),
    )
    .unwrap_or_else(|e| panic!("{}", e));
    let bad_verdict_arg = bad_verdict.display().to_string();
    let bad_args = [
        "--recompute-construction-record",
        &record_arg,
        "--verdict",
        &bad_verdict_arg,
        "--answer",
        &answer_arg,
        "--classification",
        &receipt_arg,
        "--evidence-dimensions-out",
        &dimensions_arg,
        "--hand-choices-out",
        &ledger_arg,
    ];
    let bad = run(&bad_args);
    let bad_report = text(&bad);
    assert!(
        !bad.status.success(),
        "a mismatch must be refused; output:\n{bad_report}"
    );
    assert!(
        bad_report.contains("verdict:answer-mismatch"),
        "the refusal must name the mismatched answer; output:\n{bad_report}"
    );
    assert_eq!(
        before,
        sha256_hex(&record),
        "a refusal must not touch the record"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// T11.77.1 / XCII.442: hand-authored texts are counted, not hidden at zero
// ---------------------------------------------------------------------------

/// The real record reports the routine-specific closing template plus the
/// historical item states.  The count is not the 18-item array length and not
/// zero: it is one hand-authored text plus zero still-hand-supplied items.
#[test]
fn the_hand_choices_tool_counts_the_routine_specific_closing() {
    let out = run_hand_choices(&[]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "the real record must total; output:\n{report}"
    );
    assert!(
        report.contains(
            "x86 madd: 1 routine-specific hand-authored text + 0 \
             still-hand-supplied historical items (13 derived, 5 no longer needed of 18)"
        ),
        "the closing must be counted explicitly; output:\n{report}"
    );
    assert!(
        report.contains(
            "hand-authored: PASS_CLOSE_TACTIC \
             (src/tools/arith_derive/pass_close.rs, 394 lines, keyed on VarArith::Madd, \
             routine-specific"
        ),
        "the inventory entry must name its source and 394 lines; output:\n{report}"
    );
    assert!(
        report.contains(
            "historical: 12 premises + 6 terminal-stitch facts retained as input (18 items; \
             13 derived + 5 no longer needed + 0 still hand-supplied)"
        ),
        "the 18 historical items must be retained underneath; output:\n{report}"
    );
}

/// A forged zero is refused by name when the routine-specific template is
/// still present in the inventory.
#[test]
fn a_forged_zero_with_a_routine_specific_text_is_refused_by_name() {
    let dir = temp_dir("hand-choices-forged-zero");
    let committed = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let body =
        fs::read_to_string(&committed).unwrap_or_else(|e| panic!("{}: {e}", committed.display()));
    let forged = body.replacen("\"count\": 1,", "\"count\": 0,", 1);
    assert_ne!(
        body, forged,
        "the committed record must carry the reported count"
    );
    let path = dir.join("x86.bignum_madd.construction.json");
    fs::write(&path, forged).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    let records = dir.display().to_string();
    let out = run_hand_choices(&["--records", &records]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "a forged zero must be refused; output:\n{report}"
    );
    assert!(
        report.contains("hand-authored-text-uncounted:PASS_CLOSE_TACTIC"),
        "the refusal must name the uncounted text; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// A general template proven on another routine (`routine_specific: false`)
/// does not add to the count.
#[test]
fn a_general_template_proven_on_another_routine_does_not_add_to_the_count() {
    let dir = temp_dir("hand-choices-general-text");
    let committed = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let body =
        fs::read_to_string(&committed).unwrap_or_else(|e| panic!("{}: {e}", committed.display()));
    let general = body
        .replacen("\"count\": 1,", "\"count\": 0,", 1)
        .replace("\"routine_specific\": true", "\"routine_specific\": false")
        .replace(
            "\"routine_specific_hand_authored_texts\": 1",
            "\"routine_specific_hand_authored_texts\": 0",
        );
    let path = dir.join("x86.bignum_madd.construction.json");
    fs::write(&path, general).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    let records = dir.display().to_string();
    let out = run_hand_choices(&["--records", &records]);
    let report = text(&out);
    assert!(
        out.status.success(),
        "a general template must not be counted; output:\n{report}"
    );
    assert!(
        report.contains(
            "0 routine-specific hand-authored texts + 0 still-hand-supplied historical items"
        ),
        "the general template must add zero; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// An inventory entry with no source or evidence pointer is refused by name.
#[test]
fn an_inventory_entry_without_a_source_pointer_is_refused() {
    let dir = temp_dir("hand-choices-no-source");
    let committed = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let body =
        fs::read_to_string(&committed).unwrap_or_else(|e| panic!("{}: {e}", committed.display()));
    let broken = body.replacen(
        "\"source\": \"src/tools/arith_derive/pass_close.rs\",",
        "\"source\": \"\",",
        1,
    );
    assert_ne!(body, broken, "the text entry must carry a source");
    let path = dir.join("x86.bignum_madd.construction.json");
    fs::write(&path, broken).unwrap_or_else(|e| panic!("{}: {e}", path.display()));

    let records = dir.display().to_string();
    let out = run_hand_choices(&["--records", &records]);
    let report = text(&out);
    assert!(
        !out.status.success(),
        "an entry without a source must be refused; output:\n{report}"
    );
    assert!(
        report.contains("hand-authored-text-missing-source:PASS_CLOSE_TACTIC"),
        "the refusal must name the entry; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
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

// ---------------------------------------------------------------------------
// The tracked evidence bundle (T11.77.3 / XCII.441)
// ---------------------------------------------------------------------------

const BUNDLE_OBJECT_SHA: &str = "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80";
const BUNDLE_STATEMENT_SHA: &str =
    "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18";
const BUNDLE_CONCLUSION_SHA: &str =
    "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f";
const BUNDLE_ANSWER_SHA: &str = "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927";
const BUNDLE_TRANSCRIPT_RAW_SHA: &str =
    "29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9";

fn committed_bundle() -> PathBuf {
    repo().join("research/evidence/x86.bignum_madd")
}

/// Copy the committed bundle's files into `dest` (a fresh directory).
fn copy_committed_bundle(dest: &Path) {
    fs::create_dir_all(dest).unwrap_or_else(|e| panic!("{}: {e}", dest.display()));
    for entry in
        fs::read_dir(committed_bundle()).unwrap_or_else(|e| panic!("reading committed bundle: {e}"))
    {
        let entry = entry.expect("bundle directory entry");
        if entry.file_type().expect("bundle entry type").is_file() {
            let target = dest.join(entry.file_name());
            fs::copy(entry.path(), &target)
                .unwrap_or_else(|e| panic!("copying {}: {e}", target.display()));
        }
    }
}

/// Write a `MANIFEST.json` whose `files` block re-hashes the bytes actually on
/// disk, while the `digests` block keeps the archive anchors.  This is exactly
/// the shape a self-consistent-but-wrong manifest has: every file entry matches
/// its bytes, but a role's file is not the file its anchor names.
fn write_bundle_manifest(bundle: &Path, answer_sha: &str) {
    let names = [
        "README.md",
        "answer.answer",
        "object.o",
        "sealed.transcript.xz",
        "statement.query.txt",
        "verdict.txt",
    ];
    let mut entries: Vec<String> = Vec::new();
    for name in names {
        let path = bundle.join(name);
        if !path.is_file() {
            continue;
        }
        entries.push(format!(
            "    {{\n      \"name\": \"{name}\",\n      \"sha256\": \"{}\",\n      \"bytes\": {}\n    }}",
            sha256_hex(&path),
            fs::metadata(&path).unwrap().len()
        ));
    }
    let body = format!(
        concat!(
            "{{\n",
            "  \"schema\": \"tekmerion.evidence-bundle/1\",\n",
            "  \"task\": \"x86.bignum_madd.BIGNUM_MADD_CORRECT\",\n",
            "  \"created_utc\": \"2026-12-10T00:00:00Z\",\n",
            "  \"files\": [\n{}\n  ],\n",
            "  \"digests\": {{\n",
            "    \"object_sha256\": \"{}\",\n",
            "    \"statement_file_sha256\": \"{}\",\n",
            "    \"conclusion_sha256\": \"{}\",\n",
            "    \"answer_sha256\": \"{}\"\n",
            "  }},\n",
            "  \"transcript\": {{\"raw_sha256\": \"{}\"}}\n",
            "}}\n"
        ),
        entries.join(",\n"),
        BUNDLE_OBJECT_SHA,
        BUNDLE_STATEMENT_SHA,
        BUNDLE_CONCLUSION_SHA,
        answer_sha,
        BUNDLE_TRANSCRIPT_RAW_SHA,
    );
    fs::write(bundle.join("MANIFEST.json"), body)
        .unwrap_or_else(|e| panic!("writing bundle manifest: {e}"));
}

fn run_check_bundle(bundle: &Path) -> (bool, String) {
    let bundle_arg = bundle.display().to_string();
    let manifest_arg = bundle.join("MANIFEST.json").display().to_string();
    let out = run(&["--check-bundle", &bundle_arg, &manifest_arg]);
    (out.status.success(), text(&out))
}

/// A record may carry a tracked `evidence_bundle`.  The generator attaches it
/// only when every file re-hashes and re-sizes against the manifest and the
/// manifest's object/statement/conclusion/answer anchors equal the record's
/// own digests.  A tampered file is refused by name, and the record is left
/// byte-identical.
#[test]
fn the_evidence_bundle_is_attached_and_a_tampered_file_is_refused() {
    let dir = temp_dir("evidence-bundle");
    let bundle = dir.join("bundle");
    fs::create_dir_all(&bundle).unwrap_or_else(|e| panic!("{}: {e}", bundle.display()));
    let record = dir.join("x86.bignum_madd.construction.json");
    let committed = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let body =
        fs::read_to_string(&committed).unwrap_or_else(|e| panic!("{}: {e}", committed.display()));
    fs::write(&record, body).unwrap_or_else(|e| panic!("{}: {e}", record.display()));

    // Synthetic answer/verdict pair: the marker set the recompute test uses.
    let answer = dir.join("answer.ml");
    let markers = concat!(
        "TOTAL_EQ PEQ1 PEQ2 PEQ3 MADD_PASS_CARRIES CONV_TAC NUM_REDUCE_CONV ",
        "ENSURES_WHILE_PADOWN_TAC findshape C4_OVERFLOW_ZERO_X86 C4_PREFIX_INDEX ",
        "ENSURES_WHILE_UP_TAC NESTED_PASS_TRANSPORT SPLIT_GENERIC ",
        "STORE_FRAME_CARRY STORE_FRAME_SHIFT_CARRY MADD_EXIT_TOP_BOUND_X ",
        "MADD_EXIT_SUM_BOUND MADD_SHIFT_NO_TOP STORE_FRAME_CONSERVATION ",
        "CONSERV_STORE_FACTOR NESTED_CONSERVATION CONSERV_CARRY_EXPAND carry_nm\n"
    );
    fs::write(&answer, markers).unwrap_or_else(|e| panic!("{}: {e}", answer.display()));
    let answer_sha = sha256_hex(&answer);
    let conclusion = "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f";
    let object = "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80";
    let verdict = dir.join("verdict.txt");
    fs::write(
        &verdict,
        format!(
            "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256={conclusion} \
             answer_sha256={answer_sha} object_sha256={object} hyp=0 frees=0 \
             mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n"
        ),
    )
    .unwrap_or_else(|e| panic!("{}: {e}", verdict.display()));

    let bundle_answer = bundle.join("answer.answer");
    fs::copy(&answer, &bundle_answer)
        .unwrap_or_else(|e| panic!("{}: {e}", bundle_answer.display()));
    let bundle_verdict = bundle.join("verdict.txt");
    fs::copy(&verdict, &bundle_verdict)
        .unwrap_or_else(|e| panic!("{}: {e}", bundle_verdict.display()));
    // T11.83.5: the role binding requires the object, statement file and
    // transcript to be present.  Copy them from the committed bundle; they are
    // independent of the synthetic answer/verdict pair below.
    for name in ["object.o", "statement.query.txt", "sealed.transcript.xz"] {
        fs::copy(committed_bundle().join(name), bundle.join(name))
            .unwrap_or_else(|e| panic!("copying {name}: {e}"));
    }

    let manifest = bundle.join("MANIFEST.json");
    write_bundle_manifest(&bundle, &answer_sha);

    let dimensions = dir.join("evidence-dimensions.csv");
    fs::copy(
        repo().join("research/axis-a/evidence-dimensions.csv"),
        &dimensions,
    )
    .unwrap_or_else(|e| panic!("{}: {e}", dimensions.display()));
    let ledger = dir.join("hand-choices.csv");

    let record_arg = record.display().to_string();
    let verdict_arg = verdict.display().to_string();
    let answer_arg = answer.display().to_string();
    let bundle_arg = bundle.display().to_string();
    let manifest_arg = manifest.display().to_string();
    let dimensions_arg = dimensions.display().to_string();
    let ledger_arg = ledger.display().to_string();
    let args = [
        "--recompute-construction-record",
        &record_arg,
        "--verdict",
        &verdict_arg,
        "--answer",
        &answer_arg,
        "--attach-evidence",
        &bundle_arg,
        &manifest_arg,
        "--evidence-dimensions-out",
        &dimensions_arg,
        "--hand-choices-out",
        &ledger_arg,
    ];

    let ok = run(&args);
    let report = text(&ok);
    assert!(
        ok.status.success(),
        "the bundle must attach when every file re-hashes; output:\n{report}"
    );
    assert!(
        report.contains("evidence_bundle ") && report.contains("files=5"),
        "the attachment must be reported; output:\n{report}"
    );
    let written =
        fs::read_to_string(&record).unwrap_or_else(|e| panic!("{}: {e}", record.display()));
    assert!(written.contains("\"evidence_bundle\""), "{written}");
    assert!(written.contains("\"manifest_sha256\""), "{written}");

    // Tampering with one bundled file must refuse by name and touch nothing.
    fs::write(&bundle_answer, b"tampered\n").unwrap();
    let before = sha256_hex(&record);
    let bad = run(&args);
    let bad_report = text(&bad);
    assert!(
        !bad.status.success(),
        "tampering must be refused; output:\n{bad_report}"
    );
    assert!(
        bad_report.contains("evidence-bundle-file-sha256-mismatch:answer.answer"),
        "the refusal must name the tampered file; output:\n{bad_report}"
    );
    assert_eq!(
        before,
        sha256_hex(&record),
        "a refusal must not touch the record"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Schema wording: CHECKED is not ADMITTED (T11.70.8)
// ---------------------------------------------------------------------------

/// The schema is the contract for the record's `sealed_verdict.status`.  A
/// sealed `CheckedVerdict` is `CHECKED`; `ADMITTED` is a stronger claim and is
/// refused unless the record names the admission record that granted it.
///
/// If the `jsonschema` package is present the record is validated by it;
/// otherwise the one declared conditional (`status == ADMITTED` requires
/// `admission_record`) is read from the schema and applied.  No count or
/// status is hand-typed into this test: the schema file is the source.
#[test]
fn the_schema_refuses_admitted_without_an_admission_record() {
    let schema = repo().join("research/axis-a/construction-records/schema.json");
    let record = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"
    ));
    let schema_bytes = fs::read(&schema).unwrap_or_else(|e| panic!("{}: {e}", schema.display()));
    let schema_doc = json::parse_exact(&schema_bytes)
        .unwrap_or_else(|e| panic!("parse {}: {e}", schema.display()));
    let required: Vec<String> = schema_doc
        .get("properties")
        .and_then(|p| p.get("sealed_verdict"))
        .and_then(|sealed| sealed.get("allOf"))
        .and_then(Json::as_array)
        .and_then(|branches| {
            branches.iter().find_map(|branch| {
                let cond = branch
                    .get("if")
                    .and_then(|v| v.get("properties"))
                    .and_then(|v| v.get("status"))
                    .and_then(|v| v.get("const"))
                    .and_then(Json::as_str);
                if cond == Some("ADMITTED") {
                    branch
                        .get("then")
                        .and_then(|v| v.get("required"))
                        .and_then(Json::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(|v| v.as_str().map(str::to_string))
                                .collect::<Vec<_>>()
                        })
                } else {
                    None
                }
            })
        })
        .unwrap_or_default();
    let check = |path: &Path| {
        if required.is_empty() {
            return (
                false,
                "schema: no ADMITTED conditional declared\n".to_string(),
            );
        }
        let record_bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return (
                    false,
                    format!("schema: unreadable {}: {error}\n", path.display()),
                )
            }
        };
        let record_doc = match json::parse_exact(&record_bytes) {
            Ok(doc) => doc,
            Err(error) => return (false, format!("schema: invalid record: {error}\n")),
        };
        let verdict = record_doc
            .get("sealed_verdict")
            .filter(|value| !value.is_null());
        if verdict.and_then(|v| v.get("status")).and_then(Json::as_str) == Some("ADMITTED") {
            let missing: Vec<String> = required
                .iter()
                .filter(|name| verdict.and_then(|v| v.get(name.as_str())).is_none())
                .cloned()
                .collect();
            if !missing.is_empty() {
                return (
                    false,
                    format!("schema: refused ADMITTED without {}\n", missing.join(", ")),
                );
            }
        }
        (
            true,
            "schema: accepted (declared conditional)\n".to_string(),
        )
    };

    let (ok, report) = check(&record);
    assert!(
        ok,
        "the committed construction record must satisfy the schema; output:\n{report}"
    );
    assert!(report.contains("schema: accepted"), "{report}");

    // The templated cmadd record is also a schema-valid record.
    let cmadd = repo().join(concat!(
        "research/axis-a/construction-records/",
        "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json"
    ));
    let (ok, report) = check(&cmadd);
    assert!(
        ok,
        "the templated cmadd construction record must satisfy the schema; output:\n{report}"
    );
    assert!(report.contains("schema: accepted"), "{report}");

    let dir = temp_dir("admitted-status");
    let body = fs::read_to_string(&record).unwrap_or_else(|e| panic!("{}: {e}", record.display()));
    let admitted = body.replace("\"status\": \"CHECKED\"", "\"status\": \"ADMITTED\"");
    assert!(
        admitted.contains("\"status\": \"ADMITTED\""),
        "the fixture must actually flip the status"
    );
    let bare = dir.join("admitted-without-admission.json");
    fs::write(&bare, &admitted).unwrap_or_else(|e| panic!("{}: {e}", bare.display()));
    let (ok, report) = check(&bare);
    assert!(
        !ok,
        "ADMITTED without an admission record must be refused; output:\n{report}"
    );
    assert!(
        report.contains("ADMITTED") || report.contains("admission_record"),
        "the refusal must name ADMITTED or admission_record; output:\n{report}"
    );

    let bound = admitted.replace(
        "\"status\": \"ADMITTED\",",
        "\"status\": \"ADMITTED\",\n    \"admission_record\": \"research/admissions/example.json\",",
    );
    assert!(
        bound.contains("\"admission_record\""),
        "the fixture must actually add an admission record"
    );
    let with_admission = dir.join("admitted-with-admission.json");
    fs::write(&with_admission, &bound)
        .unwrap_or_else(|e| panic!("{}: {e}", with_admission.display()));
    let (ok, report) = check(&with_admission);
    assert!(
        ok,
        "ADMITTED with an admission record must pass the schema; output:\n{report}"
    );
    let _ = fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// Role binding for the tracked evidence bundle (T11.83.5 / T11.83.6)
// ---------------------------------------------------------------------------

/// The committed bundle's object file is tracked, so a clean checkout carries
/// it.  This is the defect that motivated T11.83.5: the global `*.o` rule in
/// `.gitignore` silently dropped `object.o` from `git ls-files`.
#[test]
fn the_committed_bundle_tracks_its_object_file() {
    let out = Command::new("git")
        .args(["ls-files", "research/evidence/x86.bignum_madd"])
        .current_dir(repo())
        .output()
        .unwrap_or_else(|e| panic!("running git ls-files: {e}"));
    let listing = text(&out);
    assert!(out.status.success(), "git ls-files failed:\n{listing}");
    assert!(
        listing
            .lines()
            .any(|line| line == "research/evidence/x86.bignum_madd/object.o"),
        "object.o must be tracked; git ls-files gave:\n{listing}"
    );
}

/// `--check-bundle` validates the committed bundle from the filesystem alone,
/// with no construction record.
#[test]
fn the_committed_evidence_bundle_passes_check_bundle() {
    let dir = temp_dir("check-bundle-valid");
    let bundle = dir.join("bundle");
    copy_committed_bundle(&bundle);
    let (ok, report) = run_check_bundle(&bundle);
    assert!(
        ok,
        "the committed bundle must pass --check-bundle; output:\n{report}"
    );
    assert!(report.contains("admitted 1"), "{report}");
    let _ = fs::remove_dir_all(&dir);
}

/// Each control is refused by a distinct named reason.  The shipped
/// `tools/evidence_dimensions.py` is the code under test; this test only builds
/// the failing bundle.
#[test]
fn the_check_bundle_refuses_each_role_binding_defect() {
    // (a) object.o missing from disk (manifest unchanged).
    {
        let dir = temp_dir("check-bundle-a");
        let bundle = dir.join("bundle");
        copy_committed_bundle(&bundle);
        fs::remove_file(bundle.join("object.o")).unwrap();
        let (ok, report) = run_check_bundle(&bundle);
        assert!(!ok, "(a) must be refused; output:\n{report}");
        assert!(
            report.contains("evidence-bundle-file-missing:object.o"),
            "(a) must name the missing object; output:\n{report}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    // (b) answer.answer replaced by different bytes, manifest unchanged.
    {
        let dir = temp_dir("check-bundle-b");
        let bundle = dir.join("bundle");
        copy_committed_bundle(&bundle);
        fs::write(bundle.join("answer.answer"), b"different answer bytes\n").unwrap();
        let (ok, report) = run_check_bundle(&bundle);
        assert!(!ok, "(b) must be refused; output:\n{report}");
        assert!(
            report.contains("evidence-bundle-file-sha256-mismatch:answer.answer"),
            "(b) must name the tampered answer; output:\n{report}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    // (c) a manifest whose answer.answer entry is self-consistent for a
    // different file while digests.answer_sha256 keeps the expected answer.
    {
        let dir = temp_dir("check-bundle-c");
        let bundle = dir.join("bundle");
        copy_committed_bundle(&bundle);
        fs::write(bundle.join("answer.answer"), b"another answer entirely\n").unwrap();
        write_bundle_manifest(&bundle, BUNDLE_ANSWER_SHA);
        let (ok, report) = run_check_bundle(&bundle);
        assert!(!ok, "(c) must be refused; output:\n{report}");
        assert!(
            report.contains("evidence-bundle-role-digest-mismatch:answer.answer"),
            "(c) must refuse the unbound role; output:\n{report}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    // (d) a symlink inside the bundle that resolves outside it.
    #[cfg(unix)]
    {
        let dir = temp_dir("check-bundle-d");
        let bundle = dir.join("bundle");
        copy_committed_bundle(&bundle);
        let outside = dir.join("object-elsewhere.o");
        fs::rename(bundle.join("object.o"), &outside).unwrap();
        std::os::unix::fs::symlink(&outside, bundle.join("object.o")).unwrap();
        let (ok, report) = run_check_bundle(&bundle);
        assert!(!ok, "(d) must be refused; output:\n{report}");
        assert!(
            report.contains("evidence-bundle-path-escape:object.o"),
            "(d) must refuse the escaping symlink; output:\n{report}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    // (e) a valid xz whose decompressed bytes are not the sealed transcript.
    {
        let dir = temp_dir("check-bundle-e");
        let bundle = dir.join("bundle");
        copy_committed_bundle(&bundle);
        let compressed =
            tekmerion::tools::redteam_common::xz_compress(b"not the sealed transcript\n")
                .expect("xz must produce the fake transcript");
        assert!(!compressed.is_empty(), "xz must produce a non-empty stream");
        fs::write(bundle.join("sealed.transcript.xz"), compressed).expect("write fake transcript");
        write_bundle_manifest(&bundle, BUNDLE_ANSWER_SHA);
        let (ok, report) = run_check_bundle(&bundle);
        assert!(!ok, "(e) must be refused; output:\n{report}");
        assert!(
            report.contains("evidence-bundle-transcript-digest-mismatch"),
            "(e) must refuse the transcript digest; output:\n{report}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
