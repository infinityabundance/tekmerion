//! Ported `tests/test_attempt_budget.py` (T11.131.8d).
//!
//! Exercises the native attempt-budget protocol, ledger accounting,
//! failure-information validation, table generation and spend-gate hook on
//! bounded temporary fixtures. No proof/answer text or Python runtime.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::attempt_budget as ab;
use tekmerion::tools::attempt_ledger as al;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_spend_gate as gate;
use tekmerion::tools::sha256;

use crate::support::*;

const FAILURE_TEXT: &str =
    "Error: can't find `bytes_loaded` in the current theory\nsome unrelated trailing line\n";
const PASS_TEXT: &str = "===VERDICT=== status=checked theorem=FIXTURE_CORRECT\n===END===\n";

fn parse_pv_file(path: &Path) -> PValue {
    PValue::from_json(&parse_json_file(path))
}

fn object_members(value: &J) -> &[(String, J)] {
    value.as_obj().unwrap()
}

fn j_problems(value: &J) -> Vec<String> {
    value
        .get("problems")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn problems_contain(problems: &[String], needle: &str) -> bool {
    problems.iter().any(|p| p.contains(needle))
}

fn j_remove(value: &mut J, key: &str) {
    if let J::Obj(members) = value {
        members.retain(|(k, _)| k != key);
    }
}

fn pv_remove(value: &mut PValue, key: &str) {
    if let PValue::Obj(members) = value {
        members.retain(|(k, _)| k != key);
    }
}

fn write_j(path: &Path, doc: &J) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
}

fn write_ledger_j(path: &Path, doc: &J) {
    write_j(path, doc);
}

struct LedgerFixture {
    ledger: PathBuf,
    transcripts: Vec<PathBuf>,
}

#[allow(clippy::too_many_arguments)]
fn make_ledger(
    root: &Path,
    arch: &str,
    default_ctor: &str,
    attempt_budget: Option<i64>,
    attempts: usize,
    x86_retry: bool,
    manual_switch: bool,
) -> LedgerFixture {
    fs::create_dir_all(root).unwrap();
    let ledger = root.join("attempt-ledger.json");
    let mut paths = Vec::new();
    for index in 1..=attempts {
        let transcript = write_text(
            root,
            &format!("verdict.attempt{index}.transcript"),
            if index == 1 { FAILURE_TEXT } else { PASS_TEXT },
        );
        paths.push(transcript.clone());
        let transcript_s = transcript.to_string_lossy().into_owned();
        let task = format!("{arch}.fixture.FIXTURE_CORRECT");
        let result = if index == 1 {
            al::record_attempt(al::RecordArgs {
                ledger_path: &ledger,
                task: &task,
                arch,
                default_constructor: default_ctor,
                constructor: default_ctor,
                kernel_rc: 0,
                transcript_path: &transcript_s,
                switch_kind: Some("default"),
                explicit_constructor: false,
                adjudicator_rc: None,
                reason: None,
                status: None,
                hand_choice: None,
                attempt_budget,
            })
        } else if x86_retry {
            al::record_attempt(al::RecordArgs {
                ledger_path: &ledger,
                task: &task,
                arch,
                default_constructor: default_ctor,
                constructor: "X86_MK_CORE_EXEC_RULE",
                kernel_rc: 0,
                transcript_path: &transcript_s,
                switch_kind: Some("automatic_retry"),
                explicit_constructor: false,
                adjudicator_rc: None,
                reason: None,
                status: None,
                hand_choice: None,
                attempt_budget,
            })
        } else if manual_switch {
            al::record_attempt(al::RecordArgs {
                ledger_path: &ledger,
                task: &task,
                arch,
                default_constructor: default_ctor,
                constructor: "X86_MK_CORE_EXEC_RULE",
                kernel_rc: 0,
                transcript_path: &transcript_s,
                switch_kind: Some("manual_switch"),
                explicit_constructor: true,
                adjudicator_rc: None,
                reason: None,
                status: None,
                hand_choice: None,
                attempt_budget,
            })
        } else {
            Ok(PValue::Null)
        };
        result.unwrap_or_else(|e| panic!("record attempt {index}: {e}"));
    }
    LedgerFixture {
        ledger,
        transcripts: paths,
    }
}

fn validate_ledger(doc: &J, budget: &J, ledger_path: &str) -> J {
    ab::validate_budgeted_ledger(doc, budget, ledger_path, None, true, true, None)
}

fn prereg_result(doc: &J, root: &Path, name: &str) -> J {
    let path = root.join(name);
    write_j(&path, doc);
    ab::extract_preregistered_budget(path.to_str().unwrap(), None)
}

fn make_ledger_clean(
    root: &Path,
    arch: &str,
    default_ctor: &str,
    budget: Option<i64>,
    attempts: usize,
    x86_retry: bool,
    manual_switch: bool,
) -> (PathBuf, Vec<PathBuf>) {
    let fixture = make_ledger(
        root,
        arch,
        default_ctor,
        budget,
        attempts,
        x86_retry,
        manual_switch,
    );
    (fixture.ledger, fixture.transcripts)
}

#[test]
fn budget_allow_at_limit_and_refuse_overspend() {
    let tmp = TempDir::new("ab-allow");
    let root = tmp.path().join("a");
    let (ledger_path, _) =
        make_ledger_clean(&root, "arm", "ARM_MK_EXEC_RULE", Some(1), 1, false, false);
    let ledger = parse_j_file(&ledger_path);
    let result = validate_ledger(&ledger, &J::int(1), ledger_path.to_str().unwrap());
    assert_eq!(j_bool(&result, &["ok"]), true, "{result:?}");
    assert_eq!(j_i64(&result, &["budget"]), 1);
    assert_eq!(j_i64(&result, &["attempts"]), 1);
    assert_eq!(
        j_i64(&result, &["failure_class_counts", "structural_signature"]),
        1
    );
    let second = write_text(root.parent().unwrap(), "second.transcript", PASS_TEXT);
    let err = al::record_attempt(al::RecordArgs {
        ledger_path: &ledger_path,
        task: "arm.fixture.FIXTURE_CORRECT",
        arch: "arm",
        default_constructor: "ARM_MK_EXEC_RULE",
        constructor: "ARM_MK_EXEC_RULE",
        kernel_rc: 0,
        transcript_path: &second.to_string_lossy(),
        switch_kind: Some("default"),
        explicit_constructor: false,
        adjudicator_rc: None,
        reason: None,
        status: None,
        hand_choice: None,
        attempt_budget: Some(1),
    })
    .unwrap_err();
    assert!(err.contains("attempt-budget-exhausted"), "{err}");

    let root2 = tmp.path().join("b");
    let (ledger_path2, _) =
        make_ledger_clean(&root2, "x86", "X86_MK_EXEC_RULE", None, 2, true, false);
    let ledger2 = parse_j_file(&ledger_path2);
    let refused = validate_ledger(&ledger2, &J::int(1), ledger_path2.to_str().unwrap());
    assert_eq!(j_bool(&refused, &["ok"]), false);
    let problems = j_problems(&refused);
    assert!(
        problems_contain(&problems, "budget-overspend"),
        "{problems:?}"
    );
    assert!(
        problems_contain(&problems, "attempt-after-budget-exhausted"),
        "{problems:?}"
    );
    let allowed = validate_ledger(&ledger2, &J::int(2), ledger_path2.to_str().unwrap());
    assert_eq!(j_bool(&allowed, &["ok"]), true, "{allowed:?}");
    assert_eq!(j_i64(&allowed, &["attempts"]), 2);
}

#[test]
fn refuse_unlimited_zero_negative_bool_missing_and_invalid_budget() {
    let none = ab::check_budget_value(None, "attempt_budget");
    assert_eq!(j_bool(&none, &["ok"]), false);
    assert!(j_problems(&none)[0].contains("missing"));
    for value in [0i64, -1, -5] {
        let result = ab::check_budget_value(Some(&J::int(value)), "attempt_budget");
        assert_eq!(j_bool(&result, &["ok"]), false, "{value}");
        assert!(problems_contain(&j_problems(&result), "positive"));
    }
    for value in ["unlimited", "Unlimited", "infinity", "*"] {
        let result = ab::check_budget_value(Some(&J::str(value)), "attempt_budget");
        assert_eq!(j_bool(&result, &["ok"]), false, "{value}");
        assert!(problems_contain(
            &j_problems(&result),
            "unlimited-forbidden"
        ));
    }
    for value in [
        J::bool(true),
        J::bool(false),
        J::Float(1.5),
        J::str("1"),
        J::arr(vec![J::int(1)]),
        J::obj(vec![("max_attempts", J::int(1))]),
    ] {
        let result = ab::check_budget_value(Some(&value), "attempt_budget");
        assert_eq!(j_bool(&result, &["ok"]), false, "{value:?}");
    }
    let tmp = TempDir::new("ab-badbudget");
    let root = tmp.path().join("l");
    let (ledger_path, _) =
        make_ledger_clean(&root, "arm", "ARM_MK_EXEC_RULE", None, 1, false, false);
    let ledger = parse_j_file(&ledger_path);
    for bad in [
        J::Null,
        J::int(0),
        J::int(-1),
        J::str("unlimited"),
        J::bool(true),
    ] {
        let result = validate_ledger(&ledger, &bad, ledger_path.to_str().unwrap());
        assert_eq!(j_bool(&result, &["ok"]), false, "{bad:?}");
        assert!(!j_problems(&result).is_empty());
    }
    let missing = J::obj(vec![(
        "targets",
        J::arr(vec![J::obj(vec![(
            "task",
            J::str("arm.fixture.FIXTURE_CORRECT"),
        )])]),
    )]);
    assert_eq!(
        j_bool(
            &prereg_result(&missing, root.parent().unwrap(), "missing.json"),
            &["ok"]
        ),
        false
    );
    for (index, bad_doc) in [
        J::obj(vec![("attempt_budget", J::int(0))]),
        J::obj(vec![("attempt_budget", J::str("unlimited"))]),
        J::obj(vec![("attempt_budget", J::bool(true))]),
        J::obj(vec![(
            "attempt_budget",
            J::obj(vec![("max_attempts", J::int(-1))]),
        )]),
        J::obj(vec![(
            "attempt_budget",
            J::obj(vec![
                ("max_attempts", J::int(1)),
                ("unlimited", J::bool(true)),
            ]),
        )]),
        J::obj(vec![(
            "attempt",
            J::obj(vec![("attempt_budget", J::int(0))]),
        )]),
    ]
    .into_iter()
    .enumerate()
    {
        let result = prereg_result(
            &bad_doc,
            root.parent().unwrap(),
            &format!("bad-{index}.json"),
        );
        assert_eq!(j_bool(&result, &["ok"]), false, "{bad_doc:?}");
    }
    let conflict = J::obj(vec![
        (
            "targets",
            J::arr(vec![J::obj(vec![
                ("task", J::str("arm.fixture.FIXTURE_CORRECT")),
                ("attempt_budget", J::int(1)),
            ])]),
        ),
        ("attempt_budget", J::obj(vec![("max_attempts", J::int(2))])),
    ]);
    let result = prereg_result(&conflict, root.parent().unwrap(), "conflict.json");
    assert_eq!(j_bool(&result, &["ok"]), false);
    assert!(problems_contain(&j_problems(&result), "conflict"));
    let valid = J::obj(vec![(
        "targets",
        J::arr(vec![J::obj(vec![
            ("task", J::str("arm.fixture.FIXTURE_CORRECT")),
            ("attempt_budget", J::int(1)),
        ])]),
    )]);
    let result = prereg_result(&valid, root.parent().unwrap(), "valid.json");
    assert_eq!(j_bool(&result, &["ok"]), true, "{result:?}");
    assert_eq!(j_i64(&result, &["budget"]), 1);
    let attempt_style = J::obj(vec![(
        "attempt",
        J::obj(vec![("attempt_budget", J::int(1))]),
    )]);
    let result = prereg_result(&attempt_style, root.parent().unwrap(), "attempt.json");
    assert_eq!(j_bool(&result, &["ok"]), true, "{result:?}");
    assert_eq!(j_i64(&result, &["budget"]), 1);
    let partial = J::obj(vec![(
        "targets",
        J::arr(vec![
            J::obj(vec![
                ("task", J::str("arm.fixture.A")),
                ("attempt_budget", J::int(1)),
            ]),
            J::obj(vec![("task", J::str("arm.fixture.B"))]),
        ]),
    )]);
    let result = prereg_result(&partial, root.parent().unwrap(), "partial.json");
    assert_eq!(j_bool(&result, &["ok"]), false);
    assert!(problems_contain(&j_problems(&result), "missing-for-target"));
}

#[test]
fn retry_counts_against_budget_and_manual_switch_counts() {
    let tmp = TempDir::new("ab-retry");
    let root = tmp.path().join("r1");
    let (ledger_path, _) =
        make_ledger_clean(&root, "x86", "X86_MK_EXEC_RULE", None, 2, true, false);
    let ledger = parse_j_file(&ledger_path);
    assert_eq!(j_arr(&ledger, &["attempts"]).len(), 2);
    let second_switch = ledger.get("attempts").and_then(J::as_arr).unwrap()[1]
        .get("switch_kind")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    assert_eq!(second_switch, "automatic_retry");
    let refused = validate_ledger(&ledger, &J::int(1), ledger_path.to_str().unwrap());
    assert_eq!(j_bool(&refused, &["ok"]), false);
    assert!(problems_contain(
        &j_problems(&refused),
        "attempt-after-budget-exhausted"
    ));
    let allowed = validate_ledger(&ledger, &J::int(2), ledger_path.to_str().unwrap());
    assert_eq!(j_bool(&allowed, &["ok"]), true, "{allowed:?}");

    let root2 = tmp.path().join("r2");
    let (ledger_path2, _) =
        make_ledger_clean(&root2, "x86", "X86_MK_EXEC_RULE", None, 2, false, true);
    let ledger2 = parse_j_file(&ledger_path2);
    let switch2 = ledger2.get("attempts").and_then(J::as_arr).unwrap()[1]
        .get("switch_kind")
        .and_then(J::as_str)
        .unwrap()
        .to_string();
    assert_eq!(switch2, "manual_switch");
    let refused2 = validate_ledger(&ledger2, &J::int(1), ledger_path2.to_str().unwrap());
    assert_eq!(j_bool(&refused2, &["ok"]), false);

    let root3 = tmp.path().join("r3");
    fs::create_dir_all(&root3).unwrap();
    let t1 = write_text(&root3, "a1.transcript", FAILURE_TEXT);
    let t2 = write_text(&root3, "a2.transcript", PASS_TEXT);
    let ledger3 = root3.join("budgeted.json");
    al::record_attempt(al::RecordArgs {
        ledger_path: &ledger3,
        task: "x86.fixture.FIXTURE_CORRECT",
        arch: "x86",
        default_constructor: "X86_MK_EXEC_RULE",
        constructor: "X86_MK_EXEC_RULE",
        kernel_rc: 0,
        transcript_path: &t1.to_string_lossy(),
        switch_kind: Some("default"),
        explicit_constructor: false,
        adjudicator_rc: None,
        reason: None,
        status: None,
        hand_choice: None,
        attempt_budget: Some(1),
    })
    .unwrap();
    let err = al::record_attempt(al::RecordArgs {
        ledger_path: &ledger3,
        task: "x86.fixture.FIXTURE_CORRECT",
        arch: "x86",
        default_constructor: "X86_MK_EXEC_RULE",
        constructor: "X86_MK_CORE_EXEC_RULE",
        kernel_rc: 0,
        transcript_path: &t2.to_string_lossy(),
        switch_kind: Some("automatic_retry"),
        explicit_constructor: false,
        adjudicator_rc: None,
        reason: None,
        status: None,
        hand_choice: None,
        attempt_budget: Some(1),
    })
    .unwrap_err();
    assert!(err.contains("attempt-budget-exhausted"), "{err}");
}

#[test]
fn adversarial_budget_increase_after_results_refused() {
    let tmp = TempDir::new("ab-adversarial");
    let root = tmp.path().join("a");
    let (ledger_path, _) =
        make_ledger_clean(&root, "arm", "ARM_MK_EXEC_RULE", Some(1), 1, false, false);
    let ledger = parse_j_file(&ledger_path);
    let mut tampered = ledger.clone();
    tampered.insert("attempt_budget", J::int(2));
    let result = validate_ledger(&tampered, &J::int(1), ledger_path.to_str().unwrap());
    assert_eq!(j_bool(&result, &["ok"]), false);
    assert!(problems_contain(
        &j_problems(&result),
        "attempt-budget-increase-refused"
    ));

    let second = write_text(root.parent().unwrap(), "second.transcript", PASS_TEXT);
    let err = al::record_attempt(al::RecordArgs {
        ledger_path: &ledger_path,
        task: "arm.fixture.FIXTURE_CORRECT",
        arch: "arm",
        default_constructor: "ARM_MK_EXEC_RULE",
        constructor: "ARM_MK_EXEC_RULE",
        kernel_rc: 0,
        transcript_path: &second.to_string_lossy(),
        switch_kind: Some("default"),
        explicit_constructor: false,
        adjudicator_rc: None,
        reason: None,
        status: None,
        hand_choice: None,
        attempt_budget: Some(2),
    })
    .unwrap_err();
    assert!(err.contains("attempt-budget-mismatch"), "{err}");

    let mut tampered2 = ledger.clone();
    let mut extra = ledger.get("attempts").and_then(J::as_arr).unwrap()[0].clone();
    extra.insert("attempt_index", J::int(2));
    extra.insert("switch_kind", J::str("manual_switch"));
    extra.insert("manual_switch", J::bool(true));
    extra.insert("hand_choice", J::bool(true));
    extra.insert("hand_choice_kind", J::str(al::HAND_CHOICE_KIND));
    extra.insert("constructor", J::str("ARM_MK_EXEC_RULE"));
    tampered2
        .get_mut("attempts")
        .unwrap()
        .as_arr_mut()
        .unwrap()
        .push(extra);
    tampered2.insert("final_attempt_index", J::int(2));
    tampered2.insert("outcome", J::str("exhausted"));
    tampered2.insert("attempt_budget", J::int(2));
    let tampered2_path = root.parent().unwrap().join("tampered2.json");
    write_ledger_j(&tampered2_path, &tampered2);
    let result = validate_ledger(&tampered2, &J::int(1), tampered2_path.to_str().unwrap());
    assert_eq!(j_bool(&result, &["ok"]), false);
    let joined = j_problems(&result).join("\n");
    assert!(
        joined.contains("attempt-budget-increase-refused"),
        "{joined}"
    );
    assert!(joined.contains("budget-overspend"), "{joined}");

    let root2 = tmp.path().join("ok");
    let (ledger2_path, _) =
        make_ledger_clean(&root2, "arm", "ARM_MK_EXEC_RULE", Some(1), 1, false, false);
    al::finalize_attempt(al::FinalizeArgs {
        ledger_path: &ledger2_path,
        attempt_index: None,
        outcome: "exhausted",
        status: None,
        reason: None,
        adjudicator_rc: None,
        kernel_rc: None,
    })
    .unwrap();
    let ledger2 = parse_j_file(&ledger2_path);
    let ok = validate_ledger(&ledger2, &J::int(1), ledger2_path.to_str().unwrap());
    assert_eq!(j_bool(&ok, &["ok"]), true, "{ok:?}");
    let mut early = ledger2.clone();
    early.insert("attempt_budget", J::int(2));
    let early_path = tmp.path().join("early.json");
    write_ledger_j(&early_path, &early);
    let early_result = validate_ledger(&early, &J::int(2), early_path.to_str().unwrap());
    assert_eq!(j_bool(&early_result, &["ok"]), false);
    assert!(problems_contain(
        &j_problems(&early_result),
        "budget-exhausted-before-limit"
    ));
}

#[test]
fn failure_information_validation_hash_bounds_class_and_unbounded() {
    let info = al::build_failure_information(FAILURE_TEXT, "", 0, None, None);
    assert_eq!(pv_str(&info, &["failure_class"]), "structural_signature");
    let keys: BTreeSet<String> = info
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    let expected: BTreeSet<String> = [
        "failure_class",
        "message_sha256",
        "message_bytes",
        "message_lines",
        "message_truncated",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    assert_eq!(keys, expected);
    assert!(al::validate_failure_information(Some(&info), None).is_empty());
    assert!(
        al::validate_failure_information(Some(&info), Some(FAILURE_TEXT.as_bytes())).is_empty()
    );

    let mut bad_class = info.clone();
    bad_class.set("failure_class", PValue::str("mystery"));
    assert!(al::validate_failure_information(Some(&bad_class), None)
        .iter()
        .any(|p| p.contains("failure-information-class")));
    let mapped = al::build_failure_information(FAILURE_TEXT, "", 0, None, Some("mystery"));
    assert_eq!(pv_str(&mapped, &["failure_class"]), "other");

    let mut wrong_hash = info.clone();
    wrong_hash.set("message_sha256", PValue::str("0".repeat(64)));
    assert!(
        al::validate_failure_information(Some(&wrong_hash), Some(FAILURE_TEXT.as_bytes()))
            .iter()
            .any(|p| p.contains("message-sha256-mismatch"))
    );

    let mut oversize_bytes = info.clone();
    oversize_bytes.set(
        "message_bytes",
        PValue::int(al::MAX_FAILURE_MESSAGE_BYTES as i64 + 1),
    );
    assert!(
        al::validate_failure_information(Some(&oversize_bytes), None)
            .iter()
            .any(|p| p.contains("message-bytes-unbounded"))
    );
    let mut oversize_lines = info.clone();
    oversize_lines.set(
        "message_lines",
        PValue::int(al::MAX_FAILURE_MESSAGE_LINES as i64 + 1),
    );
    assert!(
        al::validate_failure_information(Some(&oversize_lines), None)
            .iter()
            .any(|p| p.contains("message-lines-unbounded"))
    );
    let mut raw_dump = info.clone();
    raw_dump.set("message", PValue::str("full transcript text"));
    assert!(al::validate_failure_information(Some(&raw_dump), None)
        .iter()
        .any(|p| p.contains("unbounded-or-unknown-field")));

    let huge = (0..200)
        .map(|i| format!("error {}{} line {i}", "x".repeat(200), ""))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let big = al::build_failure_information(&huge, "failed", 1, None, None);
    assert!(pv_i64(&big, &["message_bytes"]) <= al::MAX_FAILURE_MESSAGE_BYTES as i64);
    assert!(pv_i64(&big, &["message_lines"]) <= al::MAX_FAILURE_MESSAGE_LINES as i64);
    assert_eq!(pv_bool(&big, &["message_truncated"]), true);
    assert!(al::validate_failure_information(Some(&big), Some(huge.as_bytes())).is_empty());

    let tmp = TempDir::new("ab-failure-info");
    let root = tmp.path().join("l");
    let (ledger_path, _) =
        make_ledger_clean(&root, "arm", "ARM_MK_EXEC_RULE", Some(1), 1, false, false);
    let ledger_j = parse_j_file(&ledger_path);
    let allowed = validate_ledger(&ledger_j, &J::int(1), ledger_path.to_str().unwrap());
    assert_eq!(j_bool(&allowed, &["ok"]), true, "{allowed:?}");
    let mut stripped_j = ledger_j.clone();
    let attempts = stripped_j
        .get_mut("attempts")
        .unwrap()
        .as_arr_mut()
        .unwrap();
    j_remove(&mut attempts[0], "failure_information");
    let required = validate_ledger(&stripped_j, &J::int(1), ledger_path.to_str().unwrap());
    assert_eq!(j_bool(&required, &["ok"]), false);
    assert!(problems_contain(
        &j_problems(&required),
        "failure-information-missing"
    ));
    let mut stripped_pv = parse_pv_file(&ledger_path);
    if let PValue::Obj(members) = &mut stripped_pv {
        if let Some((_, PValue::Arr(attempts))) = members.iter_mut().find(|(k, _)| k == "attempts")
        {
            pv_remove(&mut attempts[0], "failure_information");
        }
    }
    let optional = al::validate_ledger_data(&stripped_pv, &ledger_path, None, true, None, false);
    assert!(optional.is_empty(), "{optional:?}");
}

#[test]
fn cli_ledger_budget_and_preregistration_checks() {
    let tmp = TempDir::new("ab-cli");
    let root = tmp.path().join("root");
    let (ledger_path, _) =
        make_ledger_clean(&root, "arm", "ARM_MK_EXEC_RULE", Some(1), 1, false, false);
    let prereg_doc = J::obj(vec![(
        "targets",
        J::arr(vec![J::obj(vec![
            ("task", J::str("arm.fixture.FIXTURE_CORRECT")),
            ("attempt_budget", J::int(1)),
        ])]),
    )]);
    let prereg = root.join("prereg.json");
    write_j(&prereg, &prereg_doc);
    let ok = run_bin_in(
        "attempt_budget",
        &[
            "check-ledger".into(),
            "--ledger".into(),
            ledger_path.to_string_lossy().into_owned(),
            "--preregistration".into(),
            prereg.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(ok.code, 0, "{}", ok.combined());
    let payload = parse_j(&ok.stdout);
    assert_eq!(j_bool(&payload, &["ok"]), true);
    let missing = run_bin_in(
        "attempt_budget",
        &[
            "check-ledger".into(),
            "--ledger".into(),
            ledger_path.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(missing.code, 0);
    assert!(missing.stdout.contains("attempt_budget:missing"));
    let too_small = run_bin_in(
        "attempt_budget",
        &[
            "check-ledger".into(),
            "--ledger".into(),
            ledger_path.to_string_lossy().into_owned(),
            "--budget".into(),
            "1".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(too_small.code, 0, "{}", too_small.combined());
    let bad_prereg = root.join("bad-prereg.json");
    write_j(&bad_prereg, &J::obj(vec![("targets", J::arr(Vec::new()))]));
    let bad = run_bin_in(
        "attempt_budget",
        &[
            "validate-preregistration".into(),
            "--preregistration".into(),
            bad_prereg.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(bad.code, 0);
    assert!(bad.stdout.contains("attempt-budget:missing"));

    let t1 = write_text(&root, "cli1.transcript", FAILURE_TEXT);
    let cli_ledger = root.join("cli-ledger.json");
    let rec = run_bin_in(
        "attempt_ledger",
        &[
            "record".into(),
            "--ledger".into(),
            cli_ledger.to_string_lossy().into_owned(),
            "--task".into(),
            "arm.fixture.FIXTURE_CORRECT".into(),
            "--arch".into(),
            "arm".into(),
            "--default-constructor".into(),
            "ARM_MK_EXEC_RULE".into(),
            "--constructor".into(),
            "ARM_MK_EXEC_RULE".into(),
            "--switch-kind".into(),
            "default".into(),
            "--kernel-rc".into(),
            "0".into(),
            "--transcript".into(),
            t1.to_string_lossy().into_owned(),
            "--attempt-budget".into(),
            "1".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(rec.code, 0, "{}", rec.combined());
    assert!(rec.stdout.contains("failure_class=structural_signature"));
    let val = run_bin_in(
        "attempt_ledger",
        &[
            "validate".into(),
            "--ledger".into(),
            cli_ledger.to_string_lossy().into_owned(),
            "--require-failure-information".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(val.code, 0, "{}", val.combined());
}

#[test]
fn protocol_validation() {
    let protocol_path = repo_root().join(ab::PROTOCOL_PATH);
    let result = ab::validate_protocol(protocol_path.to_str().unwrap());
    assert_eq!(j_bool(&result, &["ok"]), true, "{result:?}");
    assert_eq!(j_i64(&result, &["default_attempt_budget"]), 1);
    let cli = run_bin_in(
        "attempt_budget",
        &[
            "validate-protocol".into(),
            "--protocol".into(),
            protocol_path.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(cli.code, 0, "{}", cli.combined());
    let payload = parse_j(&cli.stdout);
    assert_eq!(j_bool(&payload, &["ok"]), true);
    let base = parse_j_file(&protocol_path);
    let mut mutations: Vec<J> = Vec::new();
    let mut bad_schema = base.clone();
    bad_schema.insert("schema", J::str("wrong"));
    mutations.push(bad_schema);
    let mut unlimited = base.clone();
    unlimited
        .get_mut("budget")
        .unwrap()
        .insert("unlimited_allowed", J::bool(true));
    mutations.push(unlimited);
    let mut zero_default = base.clone();
    zero_default
        .get_mut("budget")
        .unwrap()
        .insert("default", J::int(0));
    mutations.push(zero_default);
    let mut retry_free = base.clone();
    retry_free
        .get_mut("budget")
        .unwrap()
        .insert("retry_counts_toward_budget", J::bool(false));
    mutations.push(retry_free);
    let mut bad_classes = base.clone();
    bad_classes
        .get_mut("failure_information")
        .unwrap()
        .insert("failure_classes", J::arr(vec![J::str("other")]));
    mutations.push(bad_classes);
    let mut unbounded = base.clone();
    unbounded
        .get_mut("failure_information")
        .unwrap()
        .insert("max_message_bytes", J::int(1_000_000_000));
    mutations.push(unbounded);
    let tmp = TempDir::new("ab-protocol");
    for (index, mutated) in mutations.iter().enumerate() {
        let path = tmp.path().join(format!("mutated-{index}.json"));
        write_j(&path, mutated);
        let result = ab::validate_protocol(path.to_str().unwrap());
        assert_eq!(j_bool(&result, &["ok"]), false, "{mutated:?}");
    }
}

#[test]
fn sealed_spend_gate_budget_hook_integration() {
    let tmp = TempDir::new("ab-gate");
    let root = tmp.path().join("repo");
    fs::create_dir_all(root.join("target/release")).unwrap();
    fs::create_dir_all(root.join("tools")).unwrap();
    let emitter = root.join("target/release/emit");
    fs::write(&emitter, b"fake-frozen-emit").unwrap();
    let frozen = root.join("research/sealed/frozen.json");
    let frozen_doc = J::obj(vec![(
        "engine_binaries",
        J::arr(vec![J::obj(vec![
            ("name", J::str("emit")),
            ("path", J::str("target/release/emit")),
            ("sha256", J::str(sha256::hex(&fs::read(&emitter).unwrap()))),
        ])]),
    )]);
    write_j(&frozen, &frozen_doc);
    let marker = root.join("jail_called");
    let jail = write_executable(
        &root.join("tools/sealed_jail.sh"),
        format!(
            "#!/bin/sh\n\
touch '{}'\n\
echo 'ROUTE_SELECTION basis=conclusion class=forward-mont'\n\
echo 'ROUTE_REASON reason=forward-mont limbs=6 last=1'\n\
echo 'PLAN_ONLY arch=arm task=arm.fixture.FIXTURE_CORRECT op=tomont out=unwritten'\n\
exit 0\n",
            marker.display()
        ),
    );
    let _ = jail;
    let obj = write_file(&root, "obj.o", b"object");
    let query = write_text(&root, "query.txt", "query\n");
    let task = "arm.fixture.FIXTURE_CORRECT";
    let make_prereg = |name: &str, include_budget: bool| -> PathBuf {
        let mut members = vec![(
            "targets",
            J::arr(vec![J::obj(vec![
                ("task", J::str(task)),
                ("arch", J::str("arm")),
                ("op", J::str("tomont")),
                ("object", J::str(obj.to_string_lossy().into_owned())),
                ("query", J::str(query.to_string_lossy().into_owned())),
            ])]),
        )];
        if include_budget {
            members.push(("attempt_budget", J::int(1)));
        }
        let path = root.join(name);
        write_j(&path, &J::obj(members));
        path
    };
    let missing_prereg = make_prereg("missing-budget-prereg.json", false);
    let refused = gate::evaluate_preregistration_gate(
        &missing_prereg,
        &root,
        Some(&frozen),
        None,
        None,
        120,
        true,
    );
    assert_eq!(refused.get_bool("ok"), Some(false));
    assert!(refused
        .get_str("reason")
        .unwrap()
        .contains("attempt-budget-refused"));
    assert!(refused
        .get("results")
        .and_then(PValue::as_arr)
        .unwrap()
        .is_empty());
    assert!(!marker.exists(), "jail must not run when budget is missing");

    let good_prereg = make_prereg("good-budget-prereg.json", true);
    let approved = gate::evaluate_preregistration_gate(
        &good_prereg,
        &root,
        Some(&frozen),
        None,
        None,
        120,
        true,
    );
    assert_eq!(approved.get_bool("ok"), Some(true), "{approved:?}");
    assert_eq!(
        approved
            .get("attempt_budget")
            .and_then(|r| r.get_i64("budget")),
        Some(1)
    );
    assert!(marker.exists(), "jail should have run for approved prereg");
    let legacy = gate::evaluate_preregistration_gate(
        &missing_prereg,
        &root,
        Some(&frozen),
        None,
        None,
        120,
        false,
    );
    assert_eq!(legacy.get_bool("ok"), Some(true), "{legacy:?}");
}

#[test]
fn recorded_table_is_deterministic_canonical_and_sourced() {
    let table_json = repo_root().join(ab::TABLE_JSON);
    let table_md = repo_root().join(ab::TABLE_MD);
    assert!(table_json.exists());
    assert!(table_md.exists());
    let doc = parse_j_file(&table_json);
    assert_eq!(j_str(&doc, &["schema"]), ab::TABLE_SCHEMA);
    let doc_json_bytes = fs::read_to_string(&table_json).unwrap();
    let built = ab::build_table(&repo_root()).unwrap();
    assert_eq!(doc.dumps_canonical(true), built.dumps_canonical(true));
    assert_eq!(ab::render_table_json(&built), doc_json_bytes);
    assert_eq!(
        ab::render_table_md(&built),
        fs::read_to_string(&table_md).unwrap()
    );
    let rows = j_arr(&doc, &["rows"]);
    let numeric: Vec<&J> = rows
        .iter()
        .filter(|r| r.get("attempts_taken").and_then(J::as_i64).is_some())
        .collect();
    let attempts_total: i64 = numeric
        .iter()
        .map(|r| r.get("attempts_taken").and_then(J::as_i64).unwrap())
        .sum();
    let closes_total: i64 = rows
        .iter()
        .map(|r| r.get("closes").and_then(J::as_i64).unwrap())
        .sum();
    assert_eq!(j_i64(&doc, &["totals", "attempts_total"]), attempts_total);
    assert_eq!(j_i64(&doc, &["totals", "closes_total"]), closes_total);
    assert_eq!(j_i64(&doc, &["totals", "rows_total"]), rows.len() as i64);
    let gt_ids: Vec<J> = rows
        .iter()
        .filter(|r| r.get("attempts_gt_closes").and_then(J::as_bool) == Some(true))
        .map(|r| r.get("id").cloned().unwrap())
        .collect();
    let reported_gt = doc
        .get("totals")
        .and_then(|t| t.get("rows_attempts_gt_closes_ids"))
        .and_then(J::as_arr)
        .unwrap();
    assert_eq!(gt_ids, reported_gt.to_vec());
    for row in rows {
        let sources = j_arr(row, &["sources"]);
        assert!(!sources.is_empty());
        for source in sources {
            let rel = j_str(source, &["path"]);
            let path = repo_root().join(rel);
            assert!(path.exists(), "{rel}");
            let line_count = fs::read_to_string(&path).unwrap().lines().count() as i64;
            let line = j_i64(source, &["line"]);
            assert!(1 <= line && line <= line_count, "{rel}:{line}");
        }
        let status = j_str(row, &["budget_status"]);
        assert!(
            status == "recorded" || status == "budget_not_recorded",
            "{status}"
        );
        for class in j_arr(row, &["failure_classes"]) {
            assert!(al::FAILURE_CLASSES.contains(&class.as_str().unwrap()));
        }
    }
    let ids: BTreeSet<String> = rows
        .iter()
        .map(|r| r.get("id").and_then(J::as_str).unwrap().to_string())
        .collect();
    assert!(ids.contains("reserve3:attempt2"));
    for mutant in ["M013", "M043", "M050", "M052", "M059"] {
        assert!(ids.contains(&format!("xcii747:kernel/{mutant}")));
    }
    for mutant in [
        "M011", "M039", "M041", "M053", "M080", "M081", "M083", "M086", "M100",
    ] {
        let id = format!("xcii771:kernel/{mutant}");
        let row = rows
            .iter()
            .find(|r| r.get("id").and_then(J::as_str) == Some(id.as_str()))
            .unwrap();
        assert_eq!(row.get("outcome").and_then(J::as_str), Some("refused"));
        assert_eq!(row.get("attempts_taken").and_then(J::as_i64), Some(1));
        assert_eq!(row.get("attempt_budget").and_then(J::as_i64), Some(1));
        assert_eq!(
            row.get("budget_status").and_then(J::as_str),
            Some("recorded")
        );
        assert_eq!(
            row.get("failure_information_present").and_then(J::as_bool),
            Some(true)
        );
        let classes: Vec<&str> = row
            .get("failure_classes")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(classes, ["tactic_exception"]);
    }
    let cli = run_bin_in(
        "attempt_budget",
        &["table".into(), "--check".into()],
        &repo_root(),
        &[],
    );
    assert_eq!(cli.code, 0, "{}", cli.combined());
    assert!(cli.stdout.contains("check=ok"));
    let tmp = TempDir::new("ab-table");
    let out_json = tmp.path().join("table.json");
    let out_md = tmp.path().join("table.md");
    let write = run_bin_in(
        "attempt_budget",
        &[
            "table".into(),
            "--write".into(),
            "--json".into(),
            out_json.to_string_lossy().into_owned(),
            "--md".into(),
            out_md.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(write.code, 0, "{}", write.combined());
    assert_eq!(fs::read_to_string(&out_json).unwrap(), doc_json_bytes);
    let check = run_bin_in(
        "attempt_budget",
        &[
            "table".into(),
            "--check".into(),
            "--json".into(),
            out_json.to_string_lossy().into_owned(),
            "--md".into(),
            out_md.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(check.code, 0, "{}", check.combined());
    fs::write(&out_json, format!("{doc_json_bytes} ")).unwrap();
    let tampered = run_bin_in(
        "attempt_budget",
        &[
            "table".into(),
            "--check".into(),
            "--json".into(),
            out_json.to_string_lossy().into_owned(),
            "--md".into(),
            out_md.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_ne!(tampered.code, 0);
    assert!(tampered.stdout.contains("check=FAILED"));
    let md = fs::read_to_string(&table_md).unwrap();
    for row in rows {
        let id = row.get("id").and_then(J::as_str).unwrap();
        assert!(md.contains(&format!("`{id}`")), "{id}");
    }
    assert!(md.contains("## Totals"));
    assert!(md.contains("Closes vs attempts"));
    assert!(md.contains("Refusal vs attempt"));
    assert!(md.contains("## Row details and sources"));
}
