//! T11.139 integration tests for the generic sealed reserve apply-spend tool.
//! All fixtures live in temporary directories; the plan gate is injected so no
//! emitter, jail, Python runtime, or protected path is touched.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::sealed_common::{
    json_indent2_ordered, json_indent2_sorted, read_json_pv_ordered, reserve_digest,
};
use tekmerion::tools::sealed_spend::{generic_apply_spend_with_gate, GenericSpendArgs, SpendError};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

const TARGET: &str = "x86.generic_spend_target.GENERIC_SPEND_TARGET_CORRECT";
const PREREG_REL: &str = "research/sealed/generic_spend_test/preregistration.json";
const ARCHIVE_VERSION: u32 = 6;
const ARCHIVE_REL: &str = "research/axis-a/sealed-reserve-v6.json";
const SNAPSHOT_LABEL: &str = "t11-139-final-spend";
const SNAPSHOT_REL: &str = "research/axis-a/sealed-reserve-spent-pre-t11-139-final-spend.json";
const LABEL: &str = "t11-139-final-spend";

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-139-generic-spend-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn all_tasks() -> Vec<String> {
    vec![
        "arm.generic_a.GENERIC_A_CORRECT".to_string(),
        "arm.generic_b.GENERIC_B_CORRECT".to_string(),
        TARGET.to_string(),
        "x86.generic_z.GENERIC_Z_CORRECT".to_string(),
    ]
}

fn remaining_tasks() -> Vec<String> {
    vec![
        "arm.generic_a.GENERIC_A_CORRECT".to_string(),
        "arm.generic_b.GENERIC_B_CORRECT".to_string(),
        "x86.generic_z.GENERIC_Z_CORRECT".to_string(),
    ]
}

struct Fixture {
    root: PathBuf,
    active_path: PathBuf,
    spent_path: PathBuf,
    archive_path: PathBuf,
    snapshot_path: PathBuf,
    prereg_path: PathBuf,
    tasks: Vec<String>,
    active_raw: Vec<u8>,
    spent_raw: Vec<u8>,
    active_sha: String,
    task_list_sha: String,
    prereg_sha: String,
}

fn write_fixture(root: &Path, target: &str, tasks: &[String]) -> Fixture {
    assert!(
        tasks.windows(2).all(|pair| pair[0] < pair[1]),
        "fixture tasks must be strictly sorted"
    );
    assert!(tasks.iter().filter(|task| task.as_str() == target).count() == 1);
    fs::create_dir_all(root.join("research/axis-a")).unwrap();
    let prereg_path = root.join(PREREG_REL);
    if let Some(parent) = prereg_path.parent() {
        fs::create_dir_all(parent).unwrap();
    }

    let task_list_sha = reserve_digest(tasks);
    let active_doc = PValue::obj(vec![
        ("generated_for", PValue::str("fixture-pre-spend")),
        ("note", PValue::str("old")),
        ("schema", PValue::str("tekmerion.sealed-reserve.v1")),
        ("sha256", PValue::str(task_list_sha.clone())),
        ("size", PValue::int(tasks.len() as i64)),
        (
            "tasks",
            PValue::Arr(tasks.iter().map(|task| PValue::str(task)).collect()),
        ),
    ]);
    let active_raw = json_indent2_ordered(&active_doc).into_bytes();
    let active_path = root.join("research/axis-a/sealed-reserve.json");
    fs::write(&active_path, &active_raw).unwrap();
    let active_sha = sha256::hex(&active_raw);

    let prereg_doc = PValue::obj(vec![
        ("schema", PValue::str("tekmerion.preregistration.v1")),
        ("selected_task_ids", PValue::Arr(vec![PValue::str(target)])),
        (
            "target",
            PValue::obj(vec![
                ("task", PValue::str(target)),
                (
                    "active_reserve_file_sha256",
                    PValue::str(active_sha.clone()),
                ),
                ("active_reserve_size", PValue::int(tasks.len() as i64)),
                (
                    "active_reserve_task_list_sha256",
                    PValue::str(task_list_sha.clone()),
                ),
            ]),
        ),
    ]);
    let prereg_raw = json_indent2_sorted(&prereg_doc).into_bytes();
    fs::write(&prereg_path, &prereg_raw).unwrap();
    let prereg_sha = sha256::hex(&prereg_raw);

    let spent_doc = PValue::obj(vec![
        ("note", PValue::str("old spent")),
        ("schema", PValue::str("tekmerion.sealed-reserve-spent/v1")),
        ("spent", PValue::obj(Vec::new())),
    ]);
    let spent_raw = json_indent2_sorted(&spent_doc).into_bytes();
    let spent_path = root.join("research/axis-a/sealed-reserve-spent.json");
    fs::write(&spent_path, &spent_raw).unwrap();

    Fixture {
        root: root.to_path_buf(),
        active_path,
        spent_path,
        archive_path: root.join(ARCHIVE_REL),
        snapshot_path: root.join(SNAPSHOT_REL),
        prereg_path,
        tasks: tasks.to_vec(),
        active_raw,
        spent_raw,
        active_sha,
        task_list_sha,
        prereg_sha,
    }
}

fn base_args(check_only: bool) -> GenericSpendArgs<'static> {
    GenericSpendArgs {
        preregistration: PREREG_REL,
        target: TARGET,
        archive_version: ARCHIVE_VERSION,
        snapshot_label: SNAPSHOT_LABEL,
        label: LABEL,
        attempt_number: 1,
        check_only,
    }
}

fn assert_unchanged(fx: &Fixture) {
    assert_eq!(fs::read(&fx.active_path).unwrap(), fx.active_raw);
    assert_eq!(fs::read(&fx.spent_path).unwrap(), fx.spent_raw);
}

#[test]
fn gate_refusal_leaves_everything_unchanged() {
    let tmp = temp_dir("gate-refusal");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    let args = base_args(false);
    let called = Cell::new(false);

    let result = generic_apply_spend_with_gate(&fx.root, &args, |_, _| {
        called.set(true);
        Err("injected plan refusal".to_string())
    });
    match result {
        Err(SpendError::PlanGate(reason)) => {
            assert!(reason.contains("injected plan refusal"), "{reason}")
        }
        Err(other) => panic!("expected PlanGate refusal, got {other:?}"),
        Ok(_) => panic!("expected PlanGate refusal, got success"),
    }
    assert!(called.get());
    assert_unchanged(&fx);
    assert!(!fx.archive_path.exists());
    assert!(!fx.snapshot_path.exists());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn check_only_ok_gate_writes_nothing() {
    let tmp = temp_dir("check-only");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    let args = base_args(true);

    let summary = generic_apply_spend_with_gate(&fx.root, &args, |_, _| Ok(()))
        .expect("check-only approving gate");
    assert!(summary.plan_gate_ok);
    assert!(!summary.wrote);
    assert_eq!(summary.active_size, fx.tasks.len() - 1);
    assert_eq!(summary.active_size, remaining_tasks().len());
    assert_eq!(
        summary.active_task_list_sha256,
        reserve_digest(&remaining_tasks())
    );
    assert_eq!(summary.spent_count, 1);
    assert_eq!(summary.spent_ids, TARGET);
    assert_eq!(summary.attempt, Some(1));
    assert!(summary.void_record_sha256.is_none());
    assert_eq!(summary.spent_record_sha256.len(), 64);
    assert_unchanged(&fx);
    assert!(!fx.archive_path.exists());
    assert!(!fx.snapshot_path.exists());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn write_ok_gate_updates_accounting_and_archives_exactly() {
    let tmp = temp_dir("write");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    let args = base_args(false);
    let remaining = remaining_tasks();

    let summary =
        generic_apply_spend_with_gate(&fx.root, &args, |_, _| Ok(())).expect("approving gate");
    assert!(summary.plan_gate_ok);
    assert!(summary.wrote);
    assert_eq!(summary.active_size, remaining.len());
    assert_eq!(summary.active_task_list_sha256, reserve_digest(&remaining));
    assert_eq!(summary.spent_count, 1);
    assert_eq!(summary.spent_ids, TARGET);
    assert_eq!(summary.attempt, Some(1));

    let active_bytes = fs::read(&fx.active_path).unwrap();
    assert_eq!(summary.active_file_sha256, sha256::hex(&active_bytes));
    let active = read_json_pv_ordered(&fx.active_path).unwrap();
    assert_eq!(active.get_i64("size"), Some(remaining.len() as i64));
    assert_eq!(
        active.get_str("sha256"),
        Some(summary.active_task_list_sha256.as_str())
    );
    assert_eq!(active.get_str("generated_for"), Some(LABEL));
    let tasks_after: Vec<String> = active
        .get("tasks")
        .and_then(PValue::as_arr)
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(tasks_after, remaining);
    assert!(!tasks_after.iter().any(|task| task == TARGET));
    let active_note = active.get_str("note").unwrap();
    assert!(active_note.contains("old"));
    assert!(active_note.contains(TARGET));
    assert!(active_note.contains(ARCHIVE_REL));
    assert!(active_note.contains(&fx.active_sha));
    assert!(active_note.contains("research/axis-a/sealed-reserve-spent.json"));
    assert!(active_note.contains(LABEL));
    assert!(active_note.contains(&remaining.len().to_string()));
    assert_eq!(
        json_indent2_ordered(&active).as_bytes(),
        active_bytes.as_slice(),
        "active serialization must be byte-stable"
    );

    assert_eq!(fs::read(&fx.archive_path).unwrap(), fx.active_raw);
    assert_eq!(fs::read(&fx.snapshot_path).unwrap(), fx.spent_raw);

    let spent_bytes = fs::read(&fx.spent_path).unwrap();
    assert_eq!(summary.spent_record_sha256, sha256::hex(&spent_bytes));
    let spent = read_json_pv_ordered(&fx.spent_path).unwrap();
    assert_eq!(
        spent.get_str("schema"),
        Some("tekmerion.sealed-reserve-spent/v1")
    );
    assert_eq!(spent.get_str("generated_for"), Some(LABEL));
    assert_eq!(spent.get_str("run_label"), Some(LABEL));
    assert_eq!(spent.get_str("preregistration"), Some(PREREG_REL));
    assert_eq!(
        spent.get_str("preregistration_sha256"),
        Some(fx.prereg_sha.as_str())
    );
    assert_eq!(spent.get_i64("active_size"), Some(remaining.len() as i64));
    assert_eq!(
        spent.get_str("active_file_sha256"),
        Some(summary.active_file_sha256.as_str())
    );
    assert_eq!(
        spent.get_str("active_task_list_sha256"),
        Some(summary.active_task_list_sha256.as_str())
    );
    assert_eq!(
        spent.get_str(&format!("archived_v{ARCHIVE_VERSION}")),
        Some(ARCHIVE_REL)
    );
    assert_eq!(
        spent.get_str(&format!("archived_v{ARCHIVE_VERSION}_sha256")),
        Some(fx.active_sha.as_str())
    );
    assert_eq!(
        spent.get_str(&format!("archived_v{ARCHIVE_VERSION}_task_list_sha256")),
        Some(fx.task_list_sha.as_str())
    );
    assert_eq!(
        spent.get_str(&format!("pre_{SNAPSHOT_LABEL}_spent_snapshot")),
        Some(SNAPSHOT_REL)
    );
    let old_spent_sha = sha256::hex(&fx.spent_raw);
    assert_eq!(
        spent.get_str(&format!("pre_{SNAPSHOT_LABEL}_spent_snapshot_sha256")),
        Some(old_spent_sha.as_str())
    );
    let target_reason = spent
        .get("spent")
        .and_then(|map| map.get(TARGET))
        .and_then(PValue::as_str)
        .expect("target spent reason");
    assert!(target_reason.contains(LABEL));
    assert!(target_reason.contains(PREREG_REL));
    assert!(target_reason.contains(&fx.prereg_sha));
    assert!(target_reason.contains(ARCHIVE_REL));
    assert!(target_reason.contains(&remaining.len().to_string()));
    let spent_note = spent.get_str("note").unwrap();
    assert!(spent_note.contains("old spent"));
    assert!(spent_note.contains(LABEL));
    assert!(spent_note.contains(TARGET));

    let attempts = spent
        .get("attempts")
        .and_then(PValue::as_arr)
        .expect("attempts array");
    assert_eq!(attempts.len(), 1);
    let entry = &attempts[0];
    assert_eq!(entry.get_i64("attempt"), Some(1));
    assert_eq!(entry.get_str("target"), Some(TARGET));
    assert_eq!(entry.get_str("status"), Some("spent"));
    assert_eq!(entry.get_str("preregistration"), Some(PREREG_REL));
    assert_eq!(
        entry.get_str("preregistration_sha256"),
        Some(fx.prereg_sha.as_str())
    );
    assert_eq!(entry.get_str("active_archive"), Some(ARCHIVE_REL));
    assert_eq!(
        entry.get_str("active_archive_sha256"),
        Some(fx.active_sha.as_str())
    );
    assert_eq!(entry.get_str("label"), Some(LABEL));

    // Rerunning on the already-written state refuses before the gate and
    // leaves every file byte-identical.
    let called = Cell::new(false);
    let rerun = generic_apply_spend_with_gate(&fx.root, &args, |_, _| {
        called.set(true);
        Ok(())
    });
    match rerun {
        Err(SpendError::Fail(message)) => assert!(!message.is_empty()),
        Err(other) => panic!("expected Fail refusal, got {other:?}"),
        Ok(_) => panic!("expected rerun refusal, got success"),
    }
    assert!(!called.get());
    assert_eq!(fs::read(&fx.active_path).unwrap(), active_bytes);
    assert_eq!(fs::read(&fx.spent_path).unwrap(), spent_bytes);
    assert_eq!(fs::read(&fx.archive_path).unwrap(), fx.active_raw);
    assert_eq!(fs::read(&fx.snapshot_path).unwrap(), fx.spent_raw);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn existing_archive_snapshot_and_spent_target_refuse_before_gate() {
    // Already-spent target refuses.
    let tmp = temp_dir("already-spent");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    let mut spent_doc = read_json_pv_ordered(&fx.spent_path).unwrap();
    spent_doc.set(
        "spent",
        PValue::obj(vec![(TARGET, PValue::str("previously spent"))]),
    );
    fs::write(&fx.spent_path, json_indent2_sorted(&spent_doc)).unwrap();
    let spent_before = fs::read(&fx.spent_path).unwrap();
    let called = Cell::new(false);
    let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
        called.set(true);
        Ok(())
    });
    match result {
        Err(SpendError::Fail(message)) => {
            assert!(message.contains("already spent"), "{message}")
        }
        Err(other) => panic!("expected Fail refusal, got {other:?}"),
        Ok(_) => panic!("expected refusal, got success"),
    }
    assert!(!called.get());
    assert_eq!(fs::read(&fx.active_path).unwrap(), fx.active_raw);
    assert_eq!(fs::read(&fx.spent_path).unwrap(), spent_before);
    assert!(!fx.archive_path.exists());
    assert!(!fx.snapshot_path.exists());
    let _ = fs::remove_dir_all(&tmp);

    // Existing snapshot refuses.
    let tmp = temp_dir("snapshot-exists");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    fs::write(&fx.snapshot_path, b"existing snapshot").unwrap();
    let called = Cell::new(false);
    let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
        called.set(true);
        Ok(())
    });
    match result {
        Err(SpendError::Fail(message)) => assert!(message.contains("snapshot"), "{message}"),
        Err(other) => panic!("expected Fail refusal, got {other:?}"),
        Ok(_) => panic!("expected refusal, got success"),
    }
    assert!(!called.get());
    assert_unchanged(&fx);
    assert!(!fx.archive_path.exists());
    assert_eq!(fs::read(&fx.snapshot_path).unwrap(), b"existing snapshot");
    let _ = fs::remove_dir_all(&tmp);

    // Archive that differs from active refuses.
    let tmp = temp_dir("archive-mismatch");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    fs::write(&fx.archive_path, b"not the active reserve").unwrap();
    let called = Cell::new(false);
    let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
        called.set(true);
        Ok(())
    });
    match result {
        Err(SpendError::Fail(message)) => {
            assert!(message.contains("byte-identical"), "{message}")
        }
        Err(other) => panic!("expected Fail refusal, got {other:?}"),
        Ok(_) => panic!("expected refusal, got success"),
    }
    assert!(!called.get());
    assert_unchanged(&fx);
    assert_eq!(
        fs::read(&fx.archive_path).unwrap(),
        b"not the active reserve"
    );
    assert!(!fx.snapshot_path.exists());
    let _ = fs::remove_dir_all(&tmp);

    // An existing byte-identical archive is accepted.
    let tmp = temp_dir("archive-identical");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    fs::write(&fx.archive_path, &fx.active_raw).unwrap();
    let summary = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| Ok(()))
        .expect("identical archive accepted");
    assert!(summary.wrote);
    assert_eq!(fs::read(&fx.archive_path).unwrap(), fx.active_raw);
    assert_eq!(fs::read(&fx.snapshot_path).unwrap(), fx.spent_raw);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn prereg_mismatch_and_malformed_fields_refuse_before_gate() {
    // Wrong active reserve file sha.
    let tmp = temp_dir("wrong-active-sha");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    let mut prereg = read_json_pv_ordered(&fx.prereg_path).unwrap();
    prereg
        .get_mut("target")
        .unwrap()
        .set("active_reserve_file_sha256", PValue::str("0".repeat(64)));
    fs::write(&fx.prereg_path, json_indent2_sorted(&prereg)).unwrap();
    let called = Cell::new(false);
    let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
        called.set(true);
        Ok(())
    });
    match result {
        Err(SpendError::Fail(message)) => {
            assert!(message.contains("active reserve sha"), "{message}")
        }
        Err(other) => panic!("expected Fail refusal, got {other:?}"),
        Ok(_) => panic!("expected refusal, got success"),
    }
    assert!(!called.get());
    assert_eq!(fs::read(&fx.active_path).unwrap(), fx.active_raw);
    assert!(!fx.archive_path.exists());
    assert!(!fx.snapshot_path.exists());
    let _ = fs::remove_dir_all(&tmp);

    // Wrong selected_task_ids (target missing and extra selection).
    for (tag, selected) in [
        ("selected-empty", Vec::new()),
        (
            "selected-other",
            vec![PValue::str("x86.other.OTHER_CORRECT")],
        ),
        (
            "selected-extra",
            vec![PValue::str(TARGET), PValue::str("x86.other.OTHER_CORRECT")],
        ),
    ] {
        let tmp = temp_dir(tag);
        let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
        let mut prereg = read_json_pv_ordered(&fx.prereg_path).unwrap();
        prereg.set("selected_task_ids", PValue::Arr(selected));
        fs::write(&fx.prereg_path, json_indent2_sorted(&prereg)).unwrap();
        let called = Cell::new(false);
        let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
            called.set(true);
            Ok(())
        });
        match result {
            Err(SpendError::Fail(message)) => {
                assert!(message.contains("selection disagrees"), "{message}")
            }
            Err(other) => panic!("expected Fail refusal, got {other:?}"),
            Ok(_) => panic!("expected refusal, got success"),
        }
        assert!(!called.get());
        assert_unchanged(&fx);
        assert!(!fx.archive_path.exists());
        assert!(!fx.snapshot_path.exists());
        let _ = fs::remove_dir_all(&tmp);
    }

    // Missing/malformed required preregistration target fields.
    for (tag, key, value) in [
        ("missing-size", "active_reserve_size", None),
        (
            "malformed-size",
            "active_reserve_size",
            Some(PValue::str("four")),
        ),
        ("zero-size", "active_reserve_size", Some(PValue::int(0))),
        (
            "malformed-active-sha",
            "active_reserve_file_sha256",
            Some(PValue::str("abc")),
        ),
        (
            "malformed-task-sha",
            "active_reserve_task_list_sha256",
            Some(PValue::str("z".repeat(64))),
        ),
    ] {
        let tmp = temp_dir(tag);
        let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
        let mut prereg = read_json_pv_ordered(&fx.prereg_path).unwrap();
        let target = prereg.get_mut("target").unwrap();
        match value {
            Some(value) => target.set(key, value),
            None => {
                if let PValue::Obj(members) = target {
                    members.retain(|(name, _)| name != key);
                }
            }
        }
        fs::write(&fx.prereg_path, json_indent2_sorted(&prereg)).unwrap();
        let called = Cell::new(false);
        let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
            called.set(true);
            Ok(())
        });
        match result {
            Err(SpendError::Fail(message)) => assert!(!message.is_empty()),
            Err(other) => panic!("expected Fail refusal, got {other:?}"),
            Ok(_) => panic!("expected refusal, got success"),
        }
        assert!(!called.get());
        assert_unchanged(&fx);
        assert!(!fx.archive_path.exists());
        assert!(!fx.snapshot_path.exists());
        let _ = fs::remove_dir_all(&tmp);
    }

    // Target absent from the active reserve refuses before the gate.
    let tmp = temp_dir("target-absent");
    let tasks = vec![
        "arm.generic_a.GENERIC_A_CORRECT".to_string(),
        "arm.generic_b.GENERIC_B_CORRECT".to_string(),
        "x86.generic_z.GENERIC_Z_CORRECT".to_string(),
    ];
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    // Rewrite the active reserve without the target and update the prereg to
    // bind that (still self-consistent) file, exercising the target-count check.
    let new_active = PValue::obj(vec![
        ("generated_for", PValue::str("fixture-pre-spend")),
        ("note", PValue::str("old")),
        ("schema", PValue::str("tekmerion.sealed-reserve.v1")),
        ("sha256", PValue::str(reserve_digest(&tasks))),
        ("size", PValue::int(tasks.len() as i64)),
        (
            "tasks",
            PValue::Arr(tasks.iter().map(|task| PValue::str(task)).collect()),
        ),
    ]);
    let new_active_raw = json_indent2_ordered(&new_active).into_bytes();
    fs::write(&fx.active_path, &new_active_raw).unwrap();
    let new_active_sha = sha256::hex(&new_active_raw);
    let mut prereg = read_json_pv_ordered(&fx.prereg_path).unwrap();
    let target_block = prereg.get_mut("target").unwrap();
    target_block.set("active_reserve_file_sha256", PValue::str(new_active_sha));
    target_block.set("active_reserve_size", PValue::int(tasks.len() as i64));
    target_block.set(
        "active_reserve_task_list_sha256",
        PValue::str(reserve_digest(&tasks)),
    );
    fs::write(&fx.prereg_path, json_indent2_sorted(&prereg)).unwrap();
    let called = Cell::new(false);
    let result = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| {
        called.set(true);
        Ok(())
    });
    match result {
        Err(SpendError::Fail(message)) => {
            assert!(message.contains("target"), "{message}")
        }
        Err(other) => panic!("expected Fail refusal, got {other:?}"),
        Ok(_) => panic!("expected refusal, got success"),
    }
    assert!(!called.get());
    assert_eq!(fs::read(&fx.active_path).unwrap(), new_active_raw);
    assert!(!fx.archive_path.exists());
    assert!(!fx.snapshot_path.exists());
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn preserves_existing_attempts_and_voids_without_duplicate_entries() {
    let tmp = temp_dir("preserve");
    let fx = write_fixture(tmp.as_path(), TARGET, &all_tasks());
    let mut spent_doc = read_json_pv_ordered(&fx.spent_path).unwrap();
    spent_doc.set(
        "attempts",
        PValue::Arr(vec![PValue::obj(vec![
            ("attempt", PValue::int(1)),
            ("target", PValue::str(TARGET)),
            ("status", PValue::str("spent")),
            ("label", PValue::str("pre-existing")),
        ])]),
    );
    spent_doc.set(
        "voids",
        PValue::Arr(vec![PValue::obj(vec![
            ("attempt", PValue::int(0)),
            ("reason", PValue::str("pre-existing void")),
        ])]),
    );
    spent_doc.set("custom_key", PValue::str("keep me"));
    let spent_raw = json_indent2_sorted(&spent_doc).into_bytes();
    fs::write(&fx.spent_path, &spent_raw).unwrap();

    let summary = generic_apply_spend_with_gate(&fx.root, &base_args(false), |_, _| Ok(()))
        .expect("approving gate with existing attempts/voids");
    assert!(summary.wrote);
    let spent_after = read_json_pv_ordered(&fx.spent_path).unwrap();
    let attempts = spent_after
        .get("attempts")
        .and_then(PValue::as_arr)
        .expect("attempts");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0].get_str("label"), Some("pre-existing"));
    let voids = spent_after
        .get("voids")
        .and_then(PValue::as_arr)
        .expect("voids preserved");
    assert_eq!(voids.len(), 1);
    assert_eq!(voids[0].get_str("reason"), Some("pre-existing void"));
    assert_eq!(spent_after.get_str("custom_key"), Some("keep me"));
    assert_eq!(fs::read(&fx.snapshot_path).unwrap(), spent_raw);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_help_and_argument_errors() {
    let bin = env!("CARGO_BIN_EXE_sealed_reserve_generic_apply_spend");
    let help = Command::new(bin).arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
    let help_stdout = String::from_utf8_lossy(&help.stdout);
    assert!(
        help_stdout.contains("usage: sealed_reserve_generic_apply_spend"),
        "{help_stdout}"
    );

    let unknown = Command::new(bin).arg("--bogus").output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("--bogus"));

    let missing_label = Command::new(bin)
        .args([
            "--preregistration",
            PREREG_REL,
            "--target",
            TARGET,
            "--archive-version",
            "6",
            "--snapshot-label",
            SNAPSHOT_LABEL,
        ])
        .output()
        .unwrap();
    assert_eq!(missing_label.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_label.stderr).contains("--label"));

    let bad_version = Command::new(bin)
        .args([
            "--preregistration",
            PREREG_REL,
            "--target",
            TARGET,
            "--archive-version",
            "six",
            "--snapshot-label",
            SNAPSHOT_LABEL,
            "--label",
            LABEL,
        ])
        .output()
        .unwrap();
    assert_eq!(bad_version.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_version.stderr).contains("--archive-version"));

    let bad_attempt = Command::new(bin)
        .args([
            "--preregistration",
            PREREG_REL,
            "--target",
            TARGET,
            "--archive-version",
            "6",
            "--snapshot-label",
            SNAPSHOT_LABEL,
            "--label",
            LABEL,
            "--attempt-number",
            "0",
        ])
        .output()
        .unwrap();
    assert_eq!(bad_attempt.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_attempt.stderr).contains("--attempt-number"));
}
