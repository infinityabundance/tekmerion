//! Native port of `tests/test_t11_118_7_attempt_ledger.py` (6 tests).
//!
//! Exercises the native `attempt_ledger`, `evidence_construction`,
//! `sealed_clean_capture` and `re_adjudicate` modules directly plus the
//! `attempt_ledger` CLI. No Python runtime is invoked.

use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::attempt_ledger as al;
use tekmerion::tools::evidence_construction as ec;
use tekmerion::tools::evidence_util::EvidenceContext;
use tekmerion::tools::json::Json;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::re_adjudicate as radj;
use tekmerion::tools::sealed_clean_capture as scc;

use crate::support::*;

const FAILURE_LOG_REL: &str = "research/experiments/xcii555/evidence/x86-driver-excerpt.txt";
const X86_TOMONT_RECORD_REL: &str = "research/dev-corpus/tomont-real/construction-records/x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json";
const PASS_TRANSCRIPT: &str = "===VERDICT=== status=checked theorem=FIXTURE_CORRECT conclusion_sha256=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n===RESIDUAL===\n===CLOSED===\n===END===\n";
const TASK: &str = "x86.fixture.FIXTURE_CORRECT";

fn failure_excerpt() -> String {
    let path = repo_root().join(FAILURE_LOG_REL);
    let text = fs::read_to_string(&path).unwrap();
    let selected: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("bytes_loaded"))
        .collect();
    assert!(
        !selected.is_empty(),
        "{} carries no bytes_loaded failure line",
        path.display()
    );
    format!("{}\n", selected.join("\n"))
}

fn write_attempts(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let attempt1 = root.join("verdict.attempt1.transcript");
    let attempt2 = root.join("verdict.attempt2.transcript");
    fs::write(&attempt1, failure_excerpt()).unwrap();
    fs::write(&attempt2, PASS_TRANSCRIPT).unwrap();
    let ledger = root.join("attempt-ledger.json");
    (ledger, attempt1, attempt2)
}

struct Attempt<'a> {
    ledger: &'a Path,
    constructor: &'a str,
    transcript: &'a Path,
    switch_kind: &'a str,
    explicit: bool,
    hand_choice: Option<bool>,
}

fn record(args: Attempt<'_>) -> Result<PValue, String> {
    al::record_attempt(al::RecordArgs {
        ledger_path: args.ledger,
        task: TASK,
        arch: "x86",
        default_constructor: "X86_MK_EXEC_RULE",
        constructor: args.constructor,
        kernel_rc: 0,
        transcript_path: args.transcript.to_str().unwrap(),
        switch_kind: Some(args.switch_kind),
        explicit_constructor: args.explicit,
        adjudicator_rc: None,
        reason: None,
        status: None,
        hand_choice: args.hand_choice,
        attempt_budget: None,
    })
}

fn finalize(
    ledger: &Path,
    outcome: &str,
    status: Option<&str>,
    reason: Option<&str>,
    adjudicator_rc: Option<i64>,
) -> Result<PValue, String> {
    al::finalize_attempt(al::FinalizeArgs {
        ledger_path: ledger,
        attempt_index: None,
        outcome,
        status,
        reason,
        adjudicator_rc,
        kernel_rc: None,
    })
}

fn validate(
    ledger: &Path,
    require_transcripts: bool,
    expected_outcome: Option<&str>,
) -> (Option<PValue>, Vec<String>) {
    al::validate_ledger_file(ledger, None, require_transcripts, expected_outcome, false)
}

fn validate_data(ledger: &PValue, require_transcripts: bool) -> Vec<String> {
    al::validate_ledger_data(
        ledger,
        Path::new("ledger.json"),
        None,
        require_transcripts,
        None,
        false,
    )
}

fn attempts_mut(ledger: &mut PValue) -> &mut Vec<PValue> {
    match ledger.get_mut("attempts").unwrap() {
        PValue::Arr(items) => items,
        _ => panic!("attempts is not an array"),
    }
}

#[test]
fn both_attempts_logged_and_automatic_retry_labelled() {
    let tmp = TempDir::new("al-both");
    let root = tmp.path();
    let (ledger_path, attempt1, attempt2) = write_attempts(root);
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_EXEC_RULE",
        transcript: &attempt1,
        switch_kind: "default",
        explicit: false,
        hand_choice: None,
    })
    .unwrap();
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_CORE_EXEC_RULE",
        transcript: &attempt2,
        switch_kind: "automatic_retry",
        explicit: false,
        hand_choice: None,
    })
    .unwrap();
    finalize(
        &ledger_path,
        "checked",
        Some("passing"),
        Some(al::REASON_ADJUDICATED_CHECKED),
        Some(0),
    )
    .unwrap();
    let (ledger, problems) = validate(&ledger_path, true, Some("checked"));
    assert_eq!(problems, Vec::<String>::new());
    let ledger = ledger.expect("ledger");
    let attempts = pv_arr(&ledger, &["attempts"]);
    assert_eq!(attempts.len(), 2);
    let first = &attempts[0];
    let second = &attempts[1];
    assert_eq!(pv_i64(first, &["attempt_index"]), 1);
    assert_eq!(pv_str(first, &["constructor"]), "X86_MK_EXEC_RULE");
    assert_eq!(pv_str(first, &["reason"]), al::REASON_STRUCTURAL_MISMATCH);
    assert_eq!(pv_str(first, &["status"]), "failed");
    assert!(!pv_bool(first, &["automatic_retry"]));
    assert!(!pv_bool(first, &["manual_switch"]));
    assert_eq!(
        pv_str(first, &["transcript_sha256"]),
        sha256_file(&attempt1)
    );
    assert_eq!(
        pv_i64(first, &["transcript_bytes"]),
        fs::metadata(&attempt1).unwrap().len() as i64
    );
    assert_eq!(pv_i64(second, &["attempt_index"]), 2);
    assert_eq!(pv_str(second, &["constructor"]), "X86_MK_CORE_EXEC_RULE");
    assert_eq!(pv_str(second, &["switch_kind"]), "automatic_retry");
    assert!(pv_bool(second, &["automatic_retry"]));
    assert!(!pv_bool(second, &["manual_switch"]));
    assert!(!pv_bool(second, &["hand_choice"]));
    assert_eq!(pv_str(second, &["reason"]), al::REASON_ADJUDICATED_CHECKED);
    assert_eq!(pv_str(second, &["status"]), "passing");
    assert_eq!(pv_i64(second, &["adjudicator_rc"]), 0);
    assert_eq!(
        pv_str(second, &["transcript_sha256"]),
        sha256_file(&attempt2)
    );
    assert_eq!(pv_i64(&ledger, &["hand_choice_count"]), 0);
    let cli = run_bin_strings(
        "attempt_ledger",
        &["validate", "--ledger", ledger_path.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(cli.code, 0, "{}{}", cli.stdout, cli.stderr);
    assert!(cli.stdout.contains("attempts=2"), "{}", cli.stdout);
    assert!(
        cli.stdout.contains("automatic_retry=True"),
        "{}",
        cli.stdout
    );
    assert!(cli.stdout.contains("attempt_ledger: OK"), "{}", cli.stdout);
}

#[test]
fn manual_switch_requires_hand_choice_accounting() {
    let tmp = TempDir::new("al-manual");
    let root = tmp.path();
    let (ledger_path, attempt1, attempt2) = write_attempts(root);
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_EXEC_RULE",
        transcript: &attempt1,
        switch_kind: "default",
        explicit: false,
        hand_choice: None,
    })
    .unwrap();
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_CORE_EXEC_RULE",
        transcript: &attempt2,
        switch_kind: "manual_switch",
        explicit: true,
        hand_choice: None,
    })
    .unwrap();
    finalize(&ledger_path, "checked", Some("passing"), None, Some(0)).unwrap();
    let (ledger, problems) = validate(&ledger_path, true, Some("checked"));
    assert_eq!(problems, Vec::<String>::new());
    let ledger = ledger.expect("ledger");
    let attempts = pv_arr(&ledger, &["attempts"]);
    let manual = &attempts[1];
    assert!(pv_bool(manual, &["manual_switch"]));
    assert!(pv_bool(manual, &["hand_choice"]));
    assert_eq!(pv_str(manual, &["hand_choice_kind"]), al::HAND_CHOICE_KIND);
    assert_eq!(pv_i64(&ledger, &["hand_choice_count"]), 1);
    assert_eq!(pv_arr(&ledger, &["hand_choices"]).len(), 1);
    let err = al::classify_switch(
        "x86",
        "X86_MK_EXEC_RULE",
        "X86_MK_CORE_EXEC_RULE",
        Some("manual_switch"),
        true,
        Some(false),
    )
    .err()
    .expect("classify_switch refusal");
    assert!(err.contains("manual-switch-without-hand-choice"), "{err}");

    let mut tampered = ledger.clone();
    if let Some(second) = attempts_mut(&mut tampered).get_mut(1) {
        second.set("hand_choice", PValue::Bool(false));
    }
    let problems = validate_data(&tampered, false);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("manual-switch-without-hand-choice")),
        "{problems:?}"
    );
    let mut tampered = ledger.clone();
    tampered.set("hand_choice_count", PValue::int(0));
    let problems = validate_data(&tampered, false);
    assert!(
        problems.iter().any(|p| p.contains("hand-choice-count")),
        "{problems:?}"
    );
    let mut tampered = ledger.clone();
    tampered.set("hand_choices", PValue::arr(Vec::new()));
    let problems = validate_data(&tampered, false);
    assert!(
        problems.iter().any(|p| p.contains("hand-choices-array")),
        "{problems:?}"
    );
}

#[test]
fn refuses_missing_transcript_and_missing_attempt() {
    let tmp = TempDir::new("al-refuse");
    let root = tmp.path();
    let (ledger_path, attempt1, _attempt2) = write_attempts(root);
    let missing = root.join("does-not-exist.transcript");
    let err = record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_EXEC_RULE",
        transcript: &missing,
        switch_kind: "default",
        explicit: false,
        hand_choice: None,
    })
    .err()
    .expect("missing transcript refusal");
    assert!(err.contains("transcript-missing"), "{err}");
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_EXEC_RULE",
        transcript: &attempt1,
        switch_kind: "default",
        explicit: false,
        hand_choice: None,
    })
    .unwrap();
    finalize(&ledger_path, "checked", None, None, Some(0)).unwrap();
    fs::remove_file(&attempt1).unwrap();
    let (_, problems) = validate(&ledger_path, true, None);
    assert!(
        problems.iter().any(|p| p.contains("transcript-missing")),
        "{problems:?}"
    );

    let empty_ledger = root.join("empty-ledger.json");
    fs::write(
        &empty_ledger,
        format!(
            "{{\"schema\": \"{}\", \"task\": \"{}\", \"arch\": \"x86\", \"default_constructor\": \"X86_MK_EXEC_RULE\", \"attempts\": [], \"final_attempt_index\": 0, \"outcome\": \"incomplete\", \"hand_choice_count\": 0, \"hand_choices\": []}}\n",
            al::SCHEMA, TASK
        ),
    )
    .unwrap();
    let (_, problems) = validate(&empty_ledger, false, None);
    assert!(
        problems.iter().any(|p| p == "attempts-missing-or-empty"),
        "{problems:?}"
    );
    let cli = run_bin_strings(
        "attempt_ledger",
        &["validate", "--ledger", empty_ledger.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_ne!(cli.code, 0);
    assert!(
        cli.stderr.contains("attempts-missing-or-empty"),
        "{}",
        cli.stderr
    );

    let gap_ledger = root.join("gap-ledger.json");
    let mut data = parse_pv_file(&ledger_path);
    match attempts_mut(&mut data)
        .get_mut(0)
        .unwrap()
        .get_mut("attempt_index")
    {
        Some(slot) => *slot = PValue::int(2),
        None => panic!("missing attempt_index"),
    }
    fs::write(&gap_ledger, data.dumps_pretty(2, true, true)).unwrap();
    let (_, problems) = validate(&gap_ledger, false, None);
    assert!(
        problems.iter().any(|p| p.contains("attempt-index")),
        "{problems:?}"
    );
}

#[test]
fn structural_retry_decision_and_no_task_specialisation() {
    let failure_text = failure_excerpt();
    assert!(al::is_structural_mismatch(&failure_text));
    assert!(!al::is_structural_mismatch(PASS_TRANSCRIPT));
    assert!(scc::automatic_retry_decision(
        "x86",
        "X86_MK_EXEC_RULE",
        false,
        &failure_text
    ));
    assert!(!scc::automatic_retry_decision(
        "x86",
        "X86_MK_EXEC_RULE",
        true,
        &failure_text
    ));
    assert!(!scc::automatic_retry_decision(
        "arm",
        "ARM_MK_EXEC_RULE",
        false,
        &failure_text
    ));
    assert!(!scc::automatic_retry_decision(
        "x86",
        "X86_MK_CORE_EXEC_RULE",
        false,
        &failure_text
    ));

    let module_text = fs::read_to_string(repo_root().join("src/tools/attempt_ledger.rs")).unwrap();
    for forbidden in [
        "p384",
        "p521",
        "bignum_tomont",
        "bignum_cmul",
        "bignum_madd",
    ] {
        assert!(
            !module_text.contains(forbidden),
            "native source has {forbidden}"
        );
    }
    let native_ledger_text =
        fs::read_to_string(repo_root().join("src/tools/attempt_ledger.rs")).unwrap();
    for forbidden in [
        "p384",
        "p521",
        "bignum_tomont",
        "bignum_cmul",
        "bignum_madd",
    ] {
        assert!(
            !native_ledger_text.contains(forbidden),
            "native source has {forbidden}"
        );
    }
    let shell_text = fs::read_to_string(repo_root().join("tools/sealed_capture.sh")).unwrap();
    // Drift: sealed_capture.sh now routes the attempt ledger through
    // tools/run_native.sh to the native `attempt_ledger` CLI (T11.131.5/6),
    // so the Python filename `attempt_ledger.py` is replaced by the native
    // command name and run_native.sh launcher; the retry/transcript/switch
    // markers are unchanged.
    for needle in [
        "attempt_ledger",
        "tools/run_native.sh",
        "automatic_retry",
        "verdict.attempt1.transcript",
        "verdict.attempt2.transcript",
        "manual_switch",
    ] {
        assert!(
            shell_text.contains(needle),
            "sealed_capture.sh missing {needle}"
        );
    }
    let clean_text =
        fs::read_to_string(repo_root().join("src/tools/sealed_clean_capture.rs")).unwrap();
    for needle in [
        "automatic_retry_decision",
        "verdict.attempt1.transcript",
        "verdict.attempt2.transcript",
        "X86_MK_CORE_EXEC_RULE",
    ] {
        assert!(
            clean_text.contains(needle),
            "sealed_clean_capture.rs missing {needle}"
        );
    }
    let native_clean_text =
        fs::read_to_string(repo_root().join("src/tools/sealed_clean_capture.rs")).unwrap();
    for needle in ["automatic_retry_decision", "X86_MK_CORE_EXEC_RULE"] {
        assert!(
            native_clean_text.contains(needle),
            "native sealed_clean_capture missing {needle}"
        );
    }
    let batch_text =
        fs::read_to_string(repo_root().join("src/tools/sealed_clean_batch.rs")).unwrap();
    for needle in ["attempt_ledger", "attempt-ledger.json", "manual_switch"] {
        assert!(
            batch_text.contains(needle),
            "sealed_clean_batch.rs missing {needle}"
        );
    }
}

#[test]
fn hand_choice_construction_accounting_enforced() {
    let record_path = repo_root().join(X86_TOMONT_RECORD_REL);
    let record = parse_json_file(&record_path);
    let ctx = EvidenceContext::new(repo_root());
    assert_eq!(
        ec::validate_construction_record(&ctx, &record, &record_path),
        Vec::<String>::new()
    );
    assert_eq!(
        record
            .get("hand_choices")
            .and_then(|v| v.get("count"))
            .and_then(Json::as_i64),
        Some(4)
    );
    assert_eq!(
        record
            .get("hand_choices")
            .and_then(|v| v.get("manual_switch_hand_choices"))
            .and_then(Json::as_i64),
        Some(1)
    );
    let accounting = record.get("attempt_accounting").unwrap();
    assert!(accounting
        .get("hand_choice_accounted")
        .and_then(Json::as_bool)
        .unwrap());
    assert_eq!(
        accounting
            .get("manual_switch_hand_choice_count")
            .and_then(Json::as_i64),
        Some(1)
    );
    let attempts = accounting.get("attempts").and_then(Json::as_array).unwrap();
    assert_eq!(attempts.len(), 2);
    assert!(attempts[1]
        .get("manual_switch")
        .and_then(Json::as_bool)
        .unwrap());
    assert!(attempts[1]
        .get("hand_choice")
        .and_then(Json::as_bool)
        .unwrap());

    let mut unaccounted = record.clone();
    if let Some(Json::Obj(map)) = unaccounted.get_mut("hand_choices") {
        map.insert("manual_switch_hand_choices".to_string(), Json::Int(0));
        map.insert("count".to_string(), Json::Int(3));
    }
    if let Some(Json::Obj(map)) = unaccounted.get_mut("attempt_accounting") {
        map.insert("hand_choice_accounted".to_string(), Json::Bool(false));
    }
    let problems = ec::validate_construction_record(&ctx, &unaccounted, &record_path);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("attempt-accounting-manual-switch-not-accounted")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|p| { p.contains("attempt-accounting-hand-choices-manual-switch-count") }),
        "{problems:?}"
    );

    let mut dropped = record.clone();
    if let Some(Json::Obj(map)) = dropped.get_mut("attempt_accounting") {
        if let Some(Json::Arr(items)) = map.get_mut("attempts") {
            if let Some(Json::Obj(attempt)) = items.get_mut(1) {
                attempt.insert("hand_choice".to_string(), Json::Bool(false));
            }
        }
    }
    let problems = ec::validate_construction_record(&ctx, &dropped, &record_path);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("manual-switch-without-hand-choice")),
        "{problems:?}"
    );

    let mut missing_accounting = record.clone();
    if let Json::Obj(map) = &mut missing_accounting {
        map.remove("attempt_accounting");
    }
    let problems = ec::validate_construction_record(&ctx, &missing_accounting, &record_path);
    assert!(
        problems
            .iter()
            .any(|p| p == "attempt-accounting-missing-for-manual-switch-hand-choice"),
        "{problems:?}"
    );
}

#[test]
fn persist_attempt_evidence_preserves_both_transcripts() {
    let tmp = TempDir::new("al-persist");
    let root = tmp.path();
    let workdir = root.join("work");
    let obs_dir = root.join("obs");
    fs::create_dir_all(&workdir).unwrap();
    fs::create_dir_all(&obs_dir).unwrap();
    let (ledger_path, attempt1, attempt2) = write_attempts(&workdir);
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_EXEC_RULE",
        transcript: &attempt1,
        switch_kind: "default",
        explicit: false,
        hand_choice: None,
    })
    .unwrap();
    record(Attempt {
        ledger: &ledger_path,
        constructor: "X86_MK_CORE_EXEC_RULE",
        transcript: &attempt2,
        switch_kind: "automatic_retry",
        explicit: false,
        hand_choice: None,
    })
    .unwrap();
    finalize(&ledger_path, "checked", None, None, Some(0)).unwrap();
    let (record_doc, problems) =
        radj::persist_attempt_evidence(&obs_dir, &workdir, true, Some("checked"));
    assert_eq!(problems, Vec::<String>::new());
    let record_doc = record_doc.expect("persisted record");
    assert_eq!(
        record_doc.get("hand_choice_count").and_then(Json::as_i64),
        Some(0)
    );
    let attempts = record_doc.get("attempts").and_then(Json::as_array).unwrap();
    assert_eq!(attempts.len(), 2);
    let dest_ledger = obs_dir.join("attempt-ledger.json");
    assert!(dest_ledger.is_file());
    assert_eq!(sha256_file(&dest_ledger), sha256_file(&ledger_path));
    assert_eq!(
        attempts[0]
            .get("transcript")
            .and_then(|v| v.get("sha256"))
            .and_then(Json::as_str),
        Some(sha256_file(&attempt1).as_str())
    );
    assert_eq!(
        attempts[1]
            .get("transcript")
            .and_then(|v| v.get("sha256"))
            .and_then(Json::as_str),
        Some(sha256_file(&attempt2).as_str())
    );
    assert!(obs_dir.join("attempt-1.transcript.gz").is_file());
    assert!(obs_dir.join("attempt-2.transcript.gz").is_file());
    fs::remove_file(&attempt1).unwrap();
    let (record_doc, problems) =
        radj::persist_attempt_evidence(&obs_dir, &workdir, true, Some("checked"));
    assert!(record_doc.is_none());
    assert!(
        problems.iter().any(|p| p.contains("transcript-missing")),
        "{problems:?}"
    );
}
