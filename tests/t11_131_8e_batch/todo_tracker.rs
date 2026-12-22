//! Ported `dev/todo_tracker/tests/test_tracker.py` (T11.131.8e).
//!
//! Drives the native `todo_tracker` binary and the native parser/storage/review
//! library over bounded temporary repositories plus the committed TODO.md.
//! No Python runtime, no network.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::dev_todo_tracker_parser as parser;
use tekmerion::tools::dev_todo_tracker_review as review;
use tekmerion::tools::dev_todo_tracker_storage as storage;
use tekmerion::tools::dev_todo_tracker_storage::{Db, SqlVal};
use tekmerion::tools::py_json::J;

use crate::support::*;

const SYNTHETIC: &str = r#"# Synthetic TODO

A preamble paragraph that must be implemented before anything else.

## Alpha

- [ ] **A1. First requirement.**
  Do the first thing.
  *Acceptance:* the first thing works.
- [x] **A2. A completed requirement.**
  Done in a previous pass.
  *Acceptance:* the second thing works.
- [!] **A3. A blocked requirement.**
  **BLOCKED:** no credentials.
- [~] **A4. A working requirement.**
  *Acceptance:* partial progress is visible.
- [ ] **A5. A duplicated requirement.**
  First copy.
- [ ] A checkbox without an identifier.
  *Acceptance:* the derived id is stable.
- [ ] **N1. Parent requirement.**
  1. First nested requirement must happen.
  2. Second nested requirement.
- [x] **A6. An unverified completed requirement.**
  No receipt names this item.

## Beta

1. A numbered top-level requirement.
2. Another numbered requirement.
- [ ] **B1. Beta requirement.**
- [ ] **A5. A duplicated requirement.**
  Second copy.

A closing paragraph that should be reconciled because it adds work.
"#;

struct Setup {
    _tmp: TempDir,
    root: PathBuf,
    todo: PathBuf,
    db: PathBuf,
    out: PathBuf,
}

fn setup() -> Setup {
    let tmp = TempDir::new("todo-suite");
    let root = tmp.path().to_path_buf();
    fs::create_dir_all(root.join("research/receipts")).unwrap();
    fs::write(
        root.join("research/receipts/evidence.md"),
        "Receipt: A2 was completed with a command transcript.\n",
    )
    .unwrap();
    fs::write(root.join("TODO.md"), SYNTHETIC).unwrap();
    Setup {
        todo: root.join("TODO.md"),
        db: root.join("state.sqlite3"),
        out: root.clone(),
        _tmp: tmp,
        root,
    }
}

fn common(s: &Setup) -> Vec<String> {
    vec![
        "--repo".into(),
        s.root.to_string_lossy().into_owned(),
        "--todo".into(),
        s.todo.to_string_lossy().into_owned(),
        "--db".into(),
        s.db.to_string_lossy().into_owned(),
        "--out-dir".into(),
        s.out.to_string_lossy().into_owned(),
    ]
}

fn cli(s: &Setup, args: &[&str]) -> Run {
    let mut full: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    full.extend(common(s));
    run_bin_in("todo_tracker", &full, &s.root, &[])
}

fn cli_json(s: &Setup, args: &[&str]) -> (Run, J) {
    let mut full: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    full.extend(common(s));
    full.push("--json".into());
    let run = run_bin_in("todo_tracker", &full, &s.root, &[]);
    let parsed = if run.code == 0 || !run.stdout.trim().is_empty() {
        parse_j(&run.stdout)
    } else {
        J::Null
    };
    (run, parsed)
}

fn conn(s: &Setup) -> Db {
    let db = Db::open(&s.db).unwrap();
    storage::init_schema(&db).unwrap();
    db
}

fn item(db: &Db, id: &str) -> parser::Row {
    storage::get_requirement(db, id)
        .unwrap()
        .unwrap_or_else(|| panic!("missing requirement {id}"))
}

fn rs(row: &parser::Row, key: &str) -> String {
    row.get(key)
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string()
}

fn rb(row: &parser::Row, key: &str) -> bool {
    match row.get(key) {
        Some(J::Bool(value)) => *value,
        Some(J::Int(value)) => *value != 0,
        Some(J::UInt(value)) => *value != 0,
        _ => false,
    }
}

fn remove_db(s: &Setup) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{suffix}", s.db.display()));
    }
}

fn at<'a>(value: &'a J, path: &[&str]) -> &'a J {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    current
}

fn s_at(value: &J, path: &[&str]) -> String {
    at(value, path).as_str().unwrap_or("").to_string()
}

fn i_at(value: &J, path: &[&str]) -> i64 {
    at(value, path).as_i64().unwrap_or(0)
}

fn b_at(value: &J, path: &[&str]) -> bool {
    at(value, path).as_bool().unwrap_or(false)
}

fn a_at<'a>(value: &'a J, path: &[&str]) -> &'a [J] {
    at(value, path).as_arr().unwrap_or(&[])
}

fn strings(value: &J, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn full_document_read() {
    let s = setup();
    let census = parser::parse_todo(&s.todo).unwrap();
    assert!(census.counts()["total"].as_i64().unwrap() > 0);
    let checkboxes: Vec<&parser::Item> = census
        .items
        .iter()
        .filter(|item| item.kind == "checkbox")
        .collect();
    assert_eq!(checkboxes.len(), census.checkbox_markers);
    assert_eq!(census.checkbox_markers, 10);
    let markers: BTreeSet<String> = checkboxes
        .iter()
        .filter_map(|item| item.checkbox.clone())
        .collect();
    assert_eq!(
        markers,
        [" ", "x", "~", "!"].
            into_iter()
            .map(str::to_string)
            .collect()
    );
    assert!(census.items.iter().all(|item| !item.id.is_empty()));
    let ids: BTreeSet<&String> = census.items.iter().map(|item| &item.id).collect();
    assert_eq!(ids.len(), census.items.len());
    assert!(census.prose_captured > 0);
    assert_eq!(
        census.prose_unaccounted,
        census.prose_blocks_total - census.prose_captured
    );
}

#[test]
fn document_order() {
    let s = setup();
    let census = parser::parse_todo(&s.todo).unwrap();
    let lines: Vec<usize> = census.items.iter().map(|item| item.line_start).collect();
    let mut sorted = lines.clone();
    sorted.sort();
    assert_eq!(lines, sorted);
    let orders: Vec<i64> = census.items.iter().map(|item| item.document_order).collect();
    assert_eq!(orders, (0..orders.len() as i64).collect::<Vec<_>>());
}

#[test]
fn nested_requirements() {
    let s = setup();
    let census = parser::parse_todo(&s.todo).unwrap();
    let nested: Vec<&parser::Item> = census
        .items
        .iter()
        .filter(|item| item.kind == "numbered" && item.parent_id.as_deref() == Some("N1"))
        .collect();
    assert_eq!(nested.len(), 2);
    assert_eq!(nested[0].id, "sec:alpha:1");
    assert_eq!(nested[1].id, "sec:alpha:2");
    assert!(nested[0].text.contains("must happen"));
}

#[test]
fn stable_ids_across_synthetic_reorder() {
    let s = setup();
    let (head, rest) = SYNTHETIC.split_once("\n## ").unwrap();
    let (alpha, beta) = rest.split_once("\n## ").unwrap();
    let alpha = format!("## {alpha}");
    let beta = format!("## {beta}");
    let reordered = format!(
        "{}\n{}\n\n{}\n",
        head,
        beta.trim_end(),
        alpha.trim_end()
    );
    let first = parser::parse_todo(&s.todo).unwrap();
    let other = s.root.join("TODO-reordered.md");
    fs::write(&other, reordered).unwrap();
    let second = parser::parse_todo(&other).unwrap();

    let derived = |census: &parser::Census| -> BTreeSet<String> {
        let mut out: BTreeSet<String> = census
            .items
            .iter()
            .filter(|item| item.kind == "checkbox" && item.original_id.is_none())
            .map(|item| item.id.clone())
            .collect();
        out.extend(
            census
                .items
                .iter()
                .filter(|item| item.kind == "prose")
                .map(|item| item.id.clone()),
        );
        out
    };
    assert_eq!(derived(&first), derived(&second));
    let originals = |census: &parser::Census| -> BTreeSet<String> {
        census
            .items
            .iter()
            .filter_map(|item| item.original_id.clone())
            .collect()
    };
    assert_eq!(originals(&first), originals(&second));
}

#[test]
fn missing_and_duplicate_detection() {
    let s = setup();
    let run = cli(&s, &["scan"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let db = conn(&s);
    let duplicate = item(&db, "A5#2");
    assert_eq!(rs(&duplicate, "status"), "duplicate");
    assert_eq!(rs(&duplicate, "duplicate_of"), "A5");
    drop(db);

    let text = SYNTHETIC.replace("- [ ] **B1. Beta requirement.**\n", "");
    fs::write(&s.todo, text).unwrap();
    let (run, payload) = cli_json(&s, &["reconcile"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(strings(payload.get("reconcile").unwrap(), "removed").contains(&"B1".to_string()));
    let db = conn(&s);
    let removed = item(&db, "B1");
    assert!(rb(&removed, "removed"));
    assert_eq!(rs(&removed, "status"), "open");
}

#[test]
fn completed_vs_incomplete_separation() {
    let s = setup();
    cli(&s, &["scan"]);
    let db = conn(&s);
    let a2 = item(&db, "A2");
    assert_eq!(rs(&a2, "status"), "historically_complete_unverified");
    assert!(rb(&a2, "historical_marked_complete"));
    assert!(rb(&a2, "evidence_located"));
    assert!(!rb(&a2, "acceptance_verified"));
    assert!(!rb(&a2, "audited"));
    let a6 = item(&db, "A6");
    assert_eq!(rs(&a6, "status"), "historically_complete_unverified");
    assert!(!rb(&a6, "evidence_located"));
    assert!(!rb(&a6, "audited"));
    assert_eq!(rs(&item(&db, "A1"), "status"), "open");
    assert_eq!(rs(&item(&db, "A4"), "status"), "in_progress");
    assert_eq!(rs(&item(&db, "A3"), "status"), "blocked");
    let historical = storage::historical_counts(&db).unwrap();
    assert_eq!(i_at(&historical, &["total_x"]), 2);
    assert_eq!(i_at(&historical, &["HISTORICALLY_MARKED_COMPLETE"]), 2);
    assert_eq!(i_at(&historical, &["SUPPORTING_EVIDENCE_LOCATED"]), 1);
    assert_eq!(i_at(&historical, &["ACCEPTANCE_CRITERIA_VERIFIED"]), 0);
    assert_eq!(i_at(&historical, &["unverified"]), 2);
    let summary = storage::summary_counts(&db, false).unwrap();
    assert_eq!(
        i_at(&summary, &["statuses", "completed_with_evidence"]),
        0
    );
}

#[test]
fn fresh_scan_has_zero_audited() {
    let s = setup();
    cli(&s, &["scan"]);
    let (run, payload) = cli_json(&s, &["status"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(i_at(&payload, &["counts", "audited"]), 0);
    assert_eq!(
        i_at(&payload, &["counts", "unaudited"]),
        i_at(&payload, &["counts", "total"])
    );
    assert_eq!(i_at(&payload, &["audit_cursor", "line_start"]), 3);
    assert_ne!(
        s_at(&payload, &["execution_cursor", "id"]),
        s_at(&payload, &["audit_cursor", "id"])
    );
    assert_eq!(s_at(&payload, &["execution_cursor", "status"]), "open");
    assert_eq!(s_at(&payload, &["execution_cursor", "id"]), "A1");
    let db = conn(&s);
    assert!(storage::list_requirements(&db, false)
        .unwrap()
        .iter()
        .all(|row| !rb(row, "audited")));
    assert!(!rb(&item(&db, "A2"), "audited"));
    assert_eq!(
        rs(&item(&db, "A2"), "status"),
        "historically_complete_unverified"
    );
}

#[test]
fn audit_limit_advances_and_requires_disposition() {
    let s = setup();
    cli(&s, &["scan"]);
    let db = conn(&s);
    let first = storage::list_requirements(&db, false)
        .unwrap()
        .into_iter()
        .find(|row| !rb(row, "audited"))
        .unwrap();
    let first_id = rs(&first, "id");
    drop(db);

    let run = cli(
        &s,
        &["audit", "--limit", "1", "--note", "reviewed"],
    );
    assert_eq!(run.code, 2);
    let run = cli(
        &s,
        &["audit", "--limit", "1", "--status", "open"],
    );
    assert_eq!(run.code, 2);
    let db = conn(&s);
    assert_eq!(i_at(&storage::summary_counts(&db, false).unwrap(), &["audited"]), 0);
    drop(db);

    let (run, payload) = cli_json(
        &s,
        &["audit", "--limit", "1", "--status", "open", "--note", "reviewed"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(i_at(&payload, &["count"]), 1);
    assert_eq!(
        s_at(&a_at(&payload, &["audited"])[0], &["requirement"]),
        first_id
    );
    assert!(b_at(&a_at(&payload, &["audited"])[0], &["changed"]));
    assert_ne!(s_at(&payload, &["audit_cursor", "id"]), first_id);
    let db = conn(&s);
    let audited = item(&db, &first_id);
    assert!(rb(&audited, "audited"));
    assert_eq!(rs(&audited, "status"), "open");
    assert_eq!(rs(&audited, "audit_note"), "reviewed");
    let summary = storage::summary_counts(&db, false).unwrap();
    assert_eq!(i_at(&summary, &["audited"]), 1);
    assert_eq!(
        i_at(&summary, &["unaudited"]),
        i_at(&summary, &["total"]) - 1
    );
}

#[test]
fn audit_is_idempotent() {
    let s = setup();
    cli(&s, &["scan"]);
    let db = conn(&s);
    let first = storage::list_requirements(&db, false)
        .unwrap()
        .into_iter()
        .find(|row| !rb(row, "audited"))
        .unwrap();
    let first_id = rs(&first, "id");
    drop(db);
    let first_arg = first_id.as_str();
    let args = [
        "audit",
        first_arg,
        "--status",
        "open",
        "--note",
        "reviewed",
    ];
    let (run, payload) = cli_json(&s, &args);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(b_at(&payload, &["changed"]));
    cli(&s, &["scan"]);
    let db = conn(&s);
    assert!(rb(&item(&db, &first_id), "audited"));
    drop(db);
    let names = ["inventory.json", "ledger.json", "report.md", "continuation.json"];
    let exports: BTreeMap<&str, Vec<u8>> = names
        .iter()
        .map(|name| (*name, fs::read(s.out.join(name)).unwrap()))
        .collect();
    let (run, second) = cli_json(&s, &args);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(!b_at(&second, &["changed"]));
    for name in names {
        assert_eq!(
            fs::read(s.out.join(name)).unwrap(),
            exports[name],
            "{name}"
        );
    }
    let db = conn(&s);
    let count = db
        .query(
            "SELECT COUNT(*) AS n FROM audit_log WHERE requirement_id = ?",
            &[SqlVal::Text(first_id.clone())],
        )
        .unwrap()[0]
        .get("n")
        .and_then(J::as_i64)
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn changed_acceptance_criteria() {
    let s = setup();
    cli(&s, &["scan"]);
    let text = SYNTHETIC
        .replace(
            "*Acceptance:* the second thing works.",
            "*Acceptance:* the second thing works under a new criterion.",
        )
        .replace(
            "*Acceptance:* the first thing works.",
            "*Acceptance:* the first thing works under a new criterion.",
        );
    fs::write(&s.todo, text).unwrap();
    let (run, payload) = cli_json(&s, &["reconcile"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let changed = strings(payload.get("reconcile").unwrap(), "acceptance_changed");
    assert!(changed.contains(&"A1".to_string()));
    assert!(changed.contains(&"A2".to_string()));
    let db = conn(&s);
    let a2 = item(&db, "A2");
    assert_eq!(rs(&a2, "status"), "historically_complete_unverified");
    assert!(!rb(&a2, "acceptance_verified"));
}

#[test]
fn blocked_retention() {
    let s = setup();
    cli(&s, &["scan"]);
    cli(&s, &["scan"]);
    let db = conn(&s);
    let a3 = item(&db, "A3");
    assert_eq!(rs(&a3, "status"), "blocked");
    assert!(rs(&a3, "blocker").contains("no credentials"));
    drop(db);
    let (run, payload) = cli_json(&s, &["blocked"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let ids: Vec<String> = a_at(&payload, &["items"])
        .iter()
        .map(|row| s_at(row, &["id"]))
        .collect();
    assert!(ids.contains(&"A3".to_string()));
}

#[test]
fn newly_added_items() {
    let s = setup();
    cli(&s, &["scan"]);
    let text = format!(
        "{SYNTHETIC}\n- [ ] **B2. A newly added requirement.**\n  *Acceptance:* new.\n"
    );
    fs::write(&s.todo, text).unwrap();
    let (run, payload) = cli_json(&s, &["reconcile"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(strings(payload.get("reconcile").unwrap(), "added").contains(&"B2".to_string()));
    let db = conn(&s);
    assert_eq!(rs(&item(&db, "B2"), "status"), "open");
}

#[test]
fn transaction_safe_write_and_resume() {
    let s = setup();
    cli(&s, &["scan"]);
    let db = conn(&s);
    let result = db.with_transaction(|db| -> Result<(), String> {
        storage::attempt_add(
            db,
            "A1",
            &storage::AttemptInput {
                start_revision: "",
                end_revision: "",
                action: "interrupted",
                result: "",
                tests: "",
                evidence: &[],
                remaining: "",
                blocker: "",
                next_action: "",
                closed: false,
            },
        )?;
        db.exec("UPDATE requirements SET status='bogus' WHERE id='A1'")?;
        Err("simulated interruption".into())
    });
    assert!(result.is_err());
    assert!(storage::attempt_list(&db, Some("A1")).unwrap().is_empty());
    assert_eq!(rs(&item(&db, "A1"), "status"), "open");
    db.with_transaction(|db| {
        storage::attempt_add(
            db,
            "A1",
            &storage::AttemptInput {
                start_revision: "",
                end_revision: "",
                action: "started audit",
                result: "in progress",
                tests: "",
                evidence: &[],
                remaining: "",
                blocker: "",
                next_action: "finish the first thing",
                closed: false,
            },
        )
        .map(|_| ())
    })
    .unwrap();
    drop(db);
    let (run, payload) = cli_json(&s, &["resume"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(a_at(&payload, &["open_attempts"]).len(), 1);
    assert_eq!(
        s_at(&a_at(&payload, &["open_attempts"])[0], &["requirement_id"]),
        "A1"
    );
    assert!(!s_at(&payload, &["next_executable_action"]).is_empty());
}

#[test]
fn reproducible_aggregate_counts() {
    let s = setup();
    cli(&s, &["scan"]);
    let names = ["inventory.json", "ledger.json", "continuation.json", "report.md"];
    let first: BTreeMap<&str, Vec<u8>> = names
        .iter()
        .map(|name| (*name, fs::read(s.out.join(name)).unwrap()))
        .collect();
    cli(&s, &["scan"]);
    for name in names {
        assert_eq!(fs::read(s.out.join(name)).unwrap(), first[name], "{name}");
    }
    remove_db(&s);
    cli(&s, &["scan"]);
    for name in names {
        assert_eq!(fs::read(s.out.join(name)).unwrap(), first[name], "{name}");
    }
    let db = conn(&s);
    let counts = storage::summary_counts(&db, false).unwrap();
    let inventory = parse_j(&String::from_utf8(first["inventory.json"].clone()).unwrap());
    assert_eq!(
        i_at(&inventory, &["counts", "total"]),
        i_at(&counts, &["total"])
    );
    let status_sum: i64 = at(&inventory, &["counts", "statuses"])
        .as_obj()
        .map(|members| {
            members
                .iter()
                .filter_map(|(_, value)| value.as_i64())
                .sum()
        })
        .unwrap_or(0);
    assert_eq!(status_sum, i_at(&counts, &["total"]));
}

#[test]
fn inconsistent_state_detection() {
    let s = setup();
    cli(&s, &["scan"]);
    let db = conn(&s);
    db.exec(
        "UPDATE requirements SET status='completed_with_evidence', evidence='[]' WHERE id='A1'",
    )
    .unwrap();
    let issues = storage::consistency_check(&db).unwrap();
    assert!(issues
        .iter()
        .any(|issue| issue.get("code").and_then(J::as_str)
            == Some("completed_without_acceptance_verification")));
}

#[test]
fn acceptance_verification_promotes_only_after_check() {
    let s = setup();
    cli(&s, &["scan"]);
    let run = cli(
        &s,
        &[
            "audit",
            "A2",
            "--status",
            "completed_with_evidence",
            "--note",
            "acceptance checked",
        ],
    );
    assert_eq!(run.code, 2);
    let (run, payload) = cli_json(
        &s,
        &[
            "audit",
            "A2",
            "--status",
            "completed_with_evidence",
            "--acceptance-verified",
            "--note",
            "acceptance checked",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(b_at(&payload, &["changed"]));
    let db = conn(&s);
    let a2 = item(&db, "A2");
    assert_eq!(rs(&a2, "status"), "completed_with_evidence");
    assert!(rb(&a2, "acceptance_verified"));
    assert!(rb(&a2, "audited"));
    let historical = storage::historical_counts(&db).unwrap();
    assert_eq!(i_at(&historical, &["ACCEPTANCE_CRITERIA_VERIFIED"]), 1);
    assert_eq!(i_at(&historical, &["unverified"]), 1);
    let summary = storage::summary_counts(&db, false).unwrap();
    assert_eq!(
        i_at(&summary, &["statuses", "completed_with_evidence"]),
        1
    );
    drop(db);
    let (run, payload) = cli_json(&s, &["status"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        i_at(&payload, &["historical_evidence", "HISTORICALLY_MARKED_COMPLETE"]),
        2
    );
    assert_eq!(
        i_at(&payload, &["historical_evidence", "SUPPORTING_EVIDENCE_LOCATED"]),
        1
    );
    assert_eq!(
        i_at(&payload, &["historical_evidence", "ACCEPTANCE_CRITERIA_VERIFIED"]),
        1
    );
}

#[test]
fn next_and_remaining_include_historically_unverified() {
    let s = setup();
    let only_x = s.root.join("TODO-x.md");
    fs::write(
        &only_x,
        "# Only a historical tick\n\n- [x] **ZX1. Marked done in an old pass.**\n  *Acceptance:* nobody checked this yet.\n",
    )
    .unwrap();
    let base = vec![
        "--repo".to_string(),
        s.root.to_string_lossy().into_owned(),
        "--todo".to_string(),
        only_x.to_string_lossy().into_owned(),
        "--db".to_string(),
        s.root.join("x.sqlite3").to_string_lossy().into_owned(),
        "--out-dir".to_string(),
        s.root.join("xout").to_string_lossy().into_owned(),
    ];
    let mut scan = vec!["scan".to_string()];
    scan.extend(base.clone());
    let run = run_bin_in("todo_tracker", &scan, &s.root, &[]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let mut next = vec!["next".to_string(), "--json".to_string()];
    next.extend(base.clone());
    let run = run_bin_in("todo_tracker", &next, &s.root, &[]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let payload = parse_j(&run.stdout);
    assert_eq!(s_at(&payload, &["execution_cursor", "id"]), "ZX1");
    assert_eq!(
        s_at(&payload, &["execution_cursor", "status"]),
        "historically_complete_unverified"
    );
    let mut remaining = vec!["remaining".to_string(), "--json".to_string()];
    remaining.extend(base);
    let run = run_bin_in("todo_tracker", &remaining, &s.root, &[]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let payload = parse_j(&run.stdout);
    let ids: Vec<String> = a_at(&payload, &["items"])
        .iter()
        .map(|row| s_at(row, &["id"]))
        .collect();
    assert!(ids.contains(&"ZX1".to_string()));
}

#[test]
fn restore_rebuilds_identical_state() {
    let s = setup();
    cli(&s, &["scan"]);
    let (run, before) = cli_json(&s, &["status"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    remove_db(&s);
    let (run, payload) = cli_json(&s, &["restore"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(b_at(&payload, &["verified"]));
    assert!(a_at(&payload, &["mismatches"]).is_empty());
    let (run, after) = cli_json(&s, &["status"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(before.dumps_canonical(true), after.dumps_canonical(true));
}

#[test]
fn prose_review_accounts_for_every_block() {
    let s = setup();
    cli(&s, &["scan"]);
    let census = parser::parse_todo(&s.todo).unwrap();
    let db = conn(&s);
    let rows = storage::prose_review_list(&db).unwrap();
    assert_eq!(rows.len(), census.prose_blocks_total);
    assert!(rows.iter().all(|row| rb(row, "reviewed")));
    assert!(rows.iter().all(|row| {
        storage::PROSE_CLASSES.contains(&rs(row, "classification").as_str())
    }));
    assert!(rows.iter().all(|row| !rs(row, "rationale").is_empty()));
    let counts = storage::prose_review_counts(&db).unwrap();
    assert_eq!(i_at(&counts, &["unaccounted"]), 0);
    assert_eq!(i_at(&counts, &["total"]), census.prose_blocks_total as i64);
    drop(db);
    let (run, payload) = cli_json(&s, &["status"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(i_at(&payload, &["prose", "unaccounted"]), 0);
    assert!(s.out.join("prose-review.md").exists());
}

#[test]
fn migration_preserves_audit_records() {
    let s = setup();
    cli(&s, &["scan"]);
    let db = conn(&s);
    db.exec(
        "UPDATE requirements SET audited=1, audit_note='kept', status='standing', \
         disposition='standing', status_locked=1 WHERE id='A6'",
    )
    .unwrap();
    storage::audit_add(
        &db,
        "A6",
        "historically_complete_unverified",
        "standing",
        "kept",
        "test",
    )
    .unwrap();
    for column in [
        "historical_marked_complete",
        "evidence_located",
        "acceptance_verified",
        "verification_note",
    ] {
        db.exec(&format!("ALTER TABLE requirements DROP COLUMN {column}"))
            .unwrap();
    }
    db.exec("DELETE FROM meta WHERE key='schema_version'")
        .unwrap();
    storage::init_schema(&db).unwrap();
    assert_eq!(
        storage::get_meta(&db, "schema_version", None)
            .unwrap()
            .as_deref(),
        Some("2")
    );
    let migrated = item(&db, "A6");
    assert!(rb(&migrated, "audited"));
    assert_eq!(rs(&migrated, "audit_note"), "kept");
    assert_eq!(rs(&migrated, "status"), "standing");
    let count = db
        .query("SELECT COUNT(*) AS n FROM audit_log", &[])
        .unwrap()[0]
        .get("n")
        .and_then(J::as_i64)
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn real_duplicate_decisions_cover_every_duplicate() {
    let todo = repo_root().join("TODO.md");
    assert!(todo.exists(), "TODO.md not found");
    let census = parser::parse_todo(&todo).unwrap();
    let decisions = review::load_duplicate_decisions(None);
    let entries: BTreeMap<String, J> = decisions
        .get("entries")
        .and_then(J::as_obj)
        .map(|members| members.iter().cloned().collect())
        .unwrap_or_default();
    // The committed TODO.md was archived/rewritten and may contain zero or
    // more duplicate identifiers, while dev/todo_tracker/duplicates_review.json
    // retains historical decisions for earlier document snapshots. Derive the
    // current census from TODO.md at test time instead of freezing a live
    // count, require every current duplicate to have a decision, and validate
    // every historical decision row structurally.
    let review_doc = parse_j_file(
        &repo_root().join("dev/todo_tracker/duplicates_review.json"),
    );
    let review_entries = review_doc
        .get("entries")
        .and_then(J::as_obj)
        .map(|members| members.len())
        .unwrap_or(0);
    assert_eq!(entries.len(), review_entries);
    for duplicate in &census.duplicates {
        let entry = entries
            .get(&duplicate.id)
            .unwrap_or_else(|| panic!("missing decision for {}", duplicate.id));
        assert!(
            entry
                .get("rationale")
                .and_then(J::as_str)
                .map(|v| !v.is_empty())
                .unwrap_or(false),
            "{}",
            duplicate.id
        );
    }
    for (id, entry) in &entries {
        assert!(!id.is_empty());
        assert_eq!(
            entry.get("duplicate_id").and_then(J::as_str),
            Some(id.as_str()),
            "duplicate_id mismatch"
        );
        assert!(
            entry
                .get("base_id")
                .and_then(J::as_str)
                .map(|v| !v.is_empty())
                .unwrap_or(false),
            "{}",
            id
        );
        assert!(
            entry
                .get("rationale")
                .and_then(J::as_str)
                .map(|v| !v.is_empty())
                .unwrap_or(false),
            "{}",
            id
        );
        assert!(
            entry
                .get("text_digest")
                .and_then(J::as_str)
                .map(|v| !v.is_empty())
                .unwrap_or(false),
            "{}",
            id
        );
        let verdict = entry.get("verdict").and_then(J::as_str).unwrap_or("");
        assert!(verdict == "duplicate" || verdict == "distinct", "{}", id);
        if verdict == "distinct" {
            assert!(
                entry
                    .get("derived_id")
                    .and_then(J::as_str)
                    .map(|v| !v.is_empty())
                    .unwrap_or(false),
                "{}",
                id
            );
        }
    }
    let mut items = census.items.clone();
    let (reviews, _renames) = review::apply_duplicate_decisions(&mut items, &decisions);
    assert_eq!(reviews.len(), census.duplicates.len());
    assert!(reviews
        .iter()
        .all(|row| row.get("reviewed").and_then(J::as_bool) == Some(true)));
    let remaining: BTreeSet<String> = items
        .iter()
        .filter(|item| item.duplicate_of.is_some())
        .map(|item| item.id.clone())
        .collect();
    let collapsed: BTreeSet<String> = reviews
        .iter()
        .filter(|row| row.get("verdict").and_then(J::as_str) == Some("duplicate"))
        .filter_map(|row| row.get("final_id").and_then(J::as_str).map(str::to_string))
        .collect();
    assert_eq!(remaining, collapsed);
}

#[test]
fn every_cli_command() {
    let s = setup();
    let run = cli(&s, &["scan"]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let commands: Vec<Vec<&str>> = vec![
        vec!["scan"],
        vec!["status"],
        vec!["next"],
        vec!["remaining"],
        vec!["completed"],
        vec!["blocked"],
        vec!["unverified"],
        vec!["regressions"],
        vec!["inspect", "A1"],
        vec!["reconcile"],
        vec!["resume"],
        vec!["report"],
    ];
    for command in commands {
        let (run, _payload) = cli_json(&s, &command);
        assert_eq!(run.code, 0, "{command:?}: {}", run.stderr);
        assert!(!run.stdout.trim().is_empty(), "{command:?}");
    }
    let (run, payload) = cli_json(
        &s,
        &[
            "audit",
            "A1",
            "--status",
            "in_progress",
            "--note",
            "test audit",
            "--action",
            "test audit",
            "--result",
            "ok",
            "--next-action",
            "continue",
        ],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        s_at(&a_at(&payload, &["audited"])[0], &["requirement"]),
        "A1"
    );
    assert_eq!(
        s_at(&a_at(&payload, &["audited"])[0], &["status"]),
        "in_progress"
    );
    let (run, payload) = cli_json(
        &s,
        &["next", "--defer", "A1", "--reason", "test deferral"],
    );
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(a_at(&payload, &["deferrals"])
        .iter()
        .any(|row| s_at(row, &["reason"]) == "manual"));
}

#[test]
fn real_census_assertion() {
    let todo = repo_root().join("TODO.md");
    assert!(todo.exists(), "TODO.md not found");
    let census = parser::parse_todo(&todo).unwrap();
    assert!(census.counts()["total"].as_i64().unwrap() > 0);
    let checkboxes: Vec<&parser::Item> = census
        .items
        .iter()
        .filter(|item| item.kind == "checkbox")
        .collect();
    assert_eq!(checkboxes.len(), census.checkbox_markers);
    assert!(checkboxes
        .iter()
        .all(|item| matches!(item.checkbox.as_deref(), Some(" " | "x" | "~" | "!"))));
    let ids: BTreeSet<&String> = census.items.iter().map(|item| &item.id).collect();
    assert_eq!(ids.len(), census.items.len());
    assert!(census.prose_blocks_total > 0);
    assert_eq!(
        census.prose_unaccounted,
        census.prose_blocks_total - census.prose_captured
    );
    assert!(census.prose_captured > 0);
}
