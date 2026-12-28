//! Ported `test_t11_118_6_spent_eligibility` (T11.131.8b).
//!
//! Exercises native spent-ledger semantics, v4 eligibility re-derivation and
//! selection on the committed reserve snapshots. No Python runtime.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::reserve_populations as rp;
use tekmerion::tools::sealed_common::read_json_pv;

use crate::support::*;

const TASK: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";

fn root_path(rel: &str) -> PathBuf {
    repo_root().join(rel)
}

fn strs(value: Option<&PValue>) -> Vec<String> {
    value
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn count(report: &PValue, key: &str) -> i64 {
    report
        .get("counts")
        .unwrap_or_else(|| panic!("missing counts"))
        .get_i64(key)
        .unwrap_or_else(|| panic!("missing counts.{key}"))
}

fn history_pairs(report: &PValue) -> Vec<(i64, String)> {
    report
        .get_arr("attempt_history")
        .unwrap_or(&[])
        .iter()
        .map(|entry| {
            (
                entry.get_i64("attempt").unwrap(),
                entry.get_str("status").unwrap_or("").to_string(),
            )
        })
        .collect()
}

fn row_for<'a>(report: &'a PValue, task: &str) -> &'a PValue {
    report
        .get_arr("rows")
        .expect("rows array")
        .iter()
        .find(|row| row.get_str("task") == Some(task))
        .unwrap_or_else(|| panic!("missing row for {task}"))
}

#[test]
fn test_spent_live_ledger_excludes_target_and_retains_void_and_attempt_history() {
    let doc = read_json_pv(&root_path("research/axis-a/sealed-reserve-spent.json")).unwrap();
    let analysis = rp::analyze_spent_ledger(&doc).unwrap();
    assert!(strs(analysis.get("current_spent_ids_sorted")).contains(&TASK.to_string()));
    assert_eq!(
        strs(analysis.get("voided_but_restored_ids_sorted")),
        Vec::<String>::new()
    );
    assert_eq!(
        strs(analysis.get("voided_ids_sorted")),
        vec![TASK.to_string()]
    );
    assert_eq!(
        history_pairs(&analysis),
        vec![
            (1, "voided".to_string()),
            (2, "spent".to_string()),
            (1, "spent".to_string())
        ]
    );
    let history = analysis.get_arr("attempt_history").unwrap();
    assert_eq!(
        history[0].get_bool("returned_to_active_reserve"),
        Some(true)
    );
    let active = read_json_pv(&root_path("research/axis-a/sealed-reserve.json")).unwrap();
    let active_tasks = strs(active.get("tasks"));
    assert!(!active_tasks.contains(&TASK.to_string()));
    assert_eq!(active_tasks.len(), 31);
}

#[test]
fn test_spent_void_restored_snapshot_has_target_active_until_later_spend() {
    let restored_doc = read_json_pv(&root_path(
        "research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json",
    ))
    .unwrap();
    let restored = rp::analyze_spent_ledger(&restored_doc).unwrap();
    assert!(!strs(restored.get("current_spent_ids_sorted")).contains(&TASK.to_string()));
    assert_eq!(
        strs(restored.get("voided_but_restored_ids_sorted")),
        vec![TASK.to_string()]
    );
    assert_eq!(
        history_pairs(&restored)
            .into_iter()
            .map(|(_, status)| status)
            .collect::<Vec<_>>(),
        vec!["voided".to_string()]
    );
    let v5 = read_json_pv(&root_path("research/axis-a/sealed-reserve-v5.json")).unwrap();
    let v5_tasks = strs(v5.get("tasks"));
    assert_eq!(v5_tasks.len(), 33);
    assert!(v5_tasks.contains(&TASK.to_string()));

    let post_attempt1 = read_json_pv(&root_path(
        "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json",
    ))
    .unwrap();
    let spent1 = rp::analyze_spent_ledger(&post_attempt1).unwrap();
    assert!(strs(spent1.get("current_spent_ids_sorted")).contains(&TASK.to_string()));
    assert_eq!(
        strs(spent1.get("voided_but_restored_ids_sorted")),
        Vec::<String>::new()
    );
    assert!(spent1.get_arr("attempt_history").unwrap_or(&[]).is_empty());
    let v4 = read_json_pv(&root_path("research/axis-a/sealed-reserve-v4.json")).unwrap();
    let v4_tasks = strs(v4.get("tasks"));
    assert_eq!(v4_tasks.len(), 32);
    assert!(!v4_tasks.contains(&TASK.to_string()));
}

#[test]
fn test_spent_attempt_spent_target_is_current_spent_without_spent_map_entry() {
    let doc = PValue::obj(vec![
        ("spent", PValue::obj(vec![])),
        (
            "attempts",
            PValue::Arr(vec![
                PValue::obj(vec![
                    ("attempt", PValue::int(1)),
                    ("target", PValue::str(TASK)),
                    ("status", PValue::str("voided")),
                    ("returned_to_active_reserve", PValue::Bool(true)),
                ]),
                PValue::obj(vec![
                    ("attempt", PValue::int(2)),
                    ("target", PValue::str(TASK)),
                    ("status", PValue::str("spent")),
                ]),
            ]),
        ),
        (
            "voids",
            PValue::Arr(vec![PValue::obj(vec![
                ("attempt", PValue::int(1)),
                ("target", PValue::str(TASK)),
                ("status", PValue::str("voided")),
                ("returned_to_active_reserve", PValue::Bool(true)),
            ])]),
        ),
    ]);
    let analysis = rp::analyze_spent_ledger(&doc).unwrap();
    assert_eq!(
        strs(analysis.get("current_spent_ids_sorted")),
        vec![TASK.to_string()]
    );
    assert_eq!(
        strs(analysis.get("voided_but_restored_ids_sorted")),
        Vec::<String>::new()
    );
}

#[test]
fn test_spent_live_rederivation_excludes_spent_target_and_reports_states() {
    let root = repo_root();
    let report = rp::rederive_v4_eligibility(&root, None, None, None).unwrap();
    assert_eq!(
        report.get_str("schema"),
        Some("tekmerion.reserve-v4-rederivation/v2")
    );
    assert_eq!(count(&report, "total"), 33);
    assert_eq!(count(&report, "v4_witness_eligible"), 5);
    assert_eq!(count(&report, "v4_eligible"), 3);
    assert_eq!(count(&report, "v4_ineligible"), 30);
    assert_eq!(count(&report, "eligible_in_active_reserve"), 3);
    assert_eq!(count(&report, "spent_excluded"), 2);
    assert_eq!(count(&report, "voided_but_restored"), 0);
    assert_eq!(count(&report, "currently_spent_total"), 9);
    assert_eq!(count(&report, "reserve_spent_this_operation"), 0);
    assert_eq!(
        strs(report.get("spent_excluded_ids_sorted")),
        vec![
            TASK.to_string(),
            "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT".to_string()
        ]
    );
    assert_eq!(
        strs(report.get("voided_but_restored_ids_sorted")),
        Vec::<String>::new()
    );
    assert!(!strs(report.get("v4_eligible_ids_sorted")).contains(&TASK.to_string()));
    assert!(strs(report.get("v4_witness_eligible_ids_sorted")).contains(&TASK.to_string()));
    assert!(!strs(report.get("eligible_in_active_reserve_ids_sorted")).contains(&TASK.to_string()));
    let active = read_json_pv(&root_path("research/axis-a/sealed-reserve.json")).unwrap();
    let active_tasks: BTreeSet<String> = strs(active.get("tasks")).into_iter().collect();
    let current_spent: BTreeSet<String> = strs(report.get("current_spent_ids_sorted"))
        .into_iter()
        .collect();
    for task in strs(report.get("v4_eligible_ids_sorted")) {
        assert!(active_tasks.contains(&task), "{task}");
        assert!(!current_spent.contains(&task), "{task}");
    }
    let target = row_for(&report, TASK);
    assert_eq!(target.get_bool("v4_witness_eligible"), Some(true));
    assert_eq!(target.get_bool("v4_eligible"), Some(false));
    assert_eq!(target.get_bool("in_active_reserve"), Some(false));
    assert_eq!(target.get_bool("currently_spent"), Some(true));
    assert_eq!(target.get_bool("spent_excluded"), Some(true));
    assert_eq!(target.get_bool("voided_but_restored"), Some(false));
    assert_eq!(target.get_str("eligibility_state"), Some("spent_excluded"));
    assert_eq!(
        report
            .get("sources")
            .and_then(|s| s.get("active_reserve"))
            .and_then(|a| a.get_i64("size")),
        Some(31)
    );
    assert_eq!(
        report
            .get("sources")
            .and_then(|s| s.get("spent"))
            .and_then(|s| s.get_i64("current_spent_count")),
        Some(9)
    );
    assert_eq!(
        report
            .get("sources")
            .and_then(|s| s.get("spent"))
            .and_then(|s| s.get_i64("attempt_count")),
        Some(3)
    );
}

#[test]
fn test_spent_rederivation_is_deterministic_and_matches_committed_v2_report() {
    let root = repo_root();
    let first = rp::canonical_text(&rp::rederive_v4_eligibility(&root, None, None, None).unwrap());
    let second = rp::canonical_text(&rp::rederive_v4_eligibility(&root, None, None, None).unwrap());
    assert_eq!(first, second);
    let report_v2 = root_path("research/sealed/reserve-populations-v4-eligibility-v2.json");
    assert!(report_v2.is_file());
    // Historical/live separation: the committed v2 report records the
    // pre-T11.139.40 reserve state; its byte-exact re-derivation is checked in
    // a temporary root with the archived pre-spend active reserve and spent
    // ledger, without rewriting the report under research/sealed/.
    let hist = TempDir::new("spent-historical-v2");
    let hist_root = hist.path();
    for rel in [
        "research/axis-a/reserve-target-contracts-v4.json",
        "research/axis-a/reserve-shape-witnesses.json",
        "research/axis-a/sealed-reserve-v3.json",
        "research/experiments/xcii678/reserve-classification.json",
        "research/sealed/reserve-populations-v3.json",
        "research/sealed/reserve-populations-v4.json",
        "research/receipts/xcii570-x86-montgomery.md",
        "research/receipts/xcii668-p384-admission.md",
        "research/receipts/xcii681-x86-deamont-dis-ch-tac.md",
        "research/receipts/xcii715-tomont-private-witness.md",
        "research/receipts/xcii716-cmul-private-witness.md",
        "research/receipts/xcii720-cmul-real-witnesses.md",
        "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
    ] {
        let dest = hist_root.join(rel);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(repo_root().join(rel), &dest).unwrap();
    }
    fs::copy(
        root_path("research/axis-a/sealed-reserve-v6.json"),
        hist_root.join("research/axis-a/sealed-reserve.json"),
    )
    .unwrap();
    fs::copy(
        root_path("research/axis-a/sealed-reserve-spent-pre-t11-139-final-spend.json"),
        hist_root.join("research/axis-a/sealed-reserve-spent.json"),
    )
    .unwrap();
    let historical =
        rp::canonical_text(&rp::rederive_v4_eligibility(hist_root, None, None, None).unwrap());
    assert_eq!(fs::read_to_string(&report_v2).unwrap(), historical);
    assert_ne!(first, historical);
    assert_eq!(
        sha256_file(&root_path(
            "research/sealed/reserve-populations-v4-eligibility.json"
        )),
        "e57c3c556cfc55846ff01d0f353abe0498b5f3211f746bdcb871fc15aefa19ed"
    );
}

#[test]
fn test_spent_historical_void_restored_snapshot_reports_restored_target() {
    let root = repo_root();
    let archive_v5 = root_path("research/axis-a/sealed-reserve-v5.json");
    let spent_pre = root_path("research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json");
    let report =
        rp::rederive_v4_eligibility(&root, None, Some(&archive_v5), Some(&spent_pre)).unwrap();
    assert_eq!(count(&report, "total"), 33);
    assert_eq!(count(&report, "v4_witness_eligible"), 5);
    assert_eq!(count(&report, "v4_eligible"), 5);
    assert_eq!(count(&report, "eligible_in_active_reserve"), 5);
    assert_eq!(count(&report, "spent_excluded"), 0);
    assert_eq!(count(&report, "voided_but_restored"), 1);
    assert_eq!(count(&report, "currently_spent_total"), 7);
    assert_eq!(
        strs(report.get("voided_but_restored_ids_sorted")),
        vec![TASK.to_string()]
    );
    assert_eq!(
        strs(report.get("spent_excluded_ids_sorted")),
        Vec::<String>::new()
    );
    assert!(strs(report.get("eligible_in_active_reserve_ids_sorted")).contains(&TASK.to_string()));
    let target = row_for(&report, TASK);
    assert_eq!(target.get_bool("v4_eligible"), Some(true));
    assert_eq!(target.get_bool("in_active_reserve"), Some(true));
    assert_eq!(target.get_bool("currently_spent"), Some(false));
    assert_eq!(target.get_bool("voided_but_restored"), Some(true));
    assert_eq!(
        target.get_str("eligibility_state"),
        Some("voided_but_restored")
    );
    assert_eq!(history_pairs(&report), vec![(1, "voided".to_string())]);
}

#[test]
fn test_spent_historical_post_attempt1_snapshot_excludes_spent_target() {
    let root = repo_root();
    let archive_v4 = root_path("research/axis-a/sealed-reserve-v4.json");
    let spent_attempt1 = root_path("research/axis-a/sealed-reserve-spent-reserve3-attempt1.json");
    let report =
        rp::rederive_v4_eligibility(&root, None, Some(&archive_v4), Some(&spent_attempt1)).unwrap();
    assert_eq!(count(&report, "total"), 33);
    assert_eq!(count(&report, "v4_witness_eligible"), 5);
    assert_eq!(count(&report, "v4_eligible"), 4);
    assert_eq!(count(&report, "spent_excluded"), 1);
    assert_eq!(count(&report, "voided_but_restored"), 0);
    assert_eq!(
        strs(report.get("spent_excluded_ids_sorted")),
        vec![TASK.to_string()]
    );
    assert_eq!(
        row_for(&report, TASK).get_str("eligibility_state"),
        Some("spent_excluded")
    );
    assert_eq!(
        report
            .get("sources")
            .and_then(|s| s.get("active_reserve"))
            .and_then(|a| a.get_i64("size")),
        Some(32)
    );
}

#[test]
fn test_spent_selection_never_selects_spent_id_from_historical_v3_registry() {
    let root = repo_root();
    let v3_path = root_path("research/sealed/reserve-populations-v3.json");
    let selected = rp::select_population("A", &root, Some(&v3_path), None, None).unwrap();
    let eligible = strs(selected.get("eligible_ids_sorted"));
    let chosen = strs(selected.get("selected_task_ids"));
    assert!(!eligible.contains(&TASK.to_string()));
    assert!(!chosen.contains(&TASK.to_string()));
    assert_eq!(
        strs(selected.get("spent_excluded_ids_sorted")),
        vec![
            TASK.to_string(),
            "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT".to_string()
        ]
    );
    assert_eq!(selected.get_bool("spent"), Some(false));
}
