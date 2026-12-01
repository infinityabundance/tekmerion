//! Guard the Axis A 898-task coverage ledger against rot.
//!
//! `research/axis-a/coverage.csv` must list exactly the 898 pinned
//! functional-correctness tasks, each with a status; the accepted set must equal
//! the `OK` set of the official verdict CSV it is derived from. This test makes
//! those invariants fail loudly if the ledger is hand-edited out of agreement.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn csv_rows(rel: &str) -> Vec<Vec<String>> {
    let text = fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            l.split(',')
                .map(|f| f.trim().trim_matches('"').to_string())
                .collect()
        })
        .collect()
}

#[test]
fn ledger_has_all_898_functional_correctness_tasks() {
    let rows = csv_rows("research/axis-a/coverage.csv");
    // header + 898
    assert_eq!(rows.len(), 899, "coverage.csv must be header + 898 rows");
    assert_eq!(rows[0][0], "task");
    let tasks: BTreeSet<&str> = rows[1..].iter().map(|r| r[0].as_str()).collect();
    assert_eq!(tasks.len(), 898, "898 distinct task identifiers");
}

#[test]
fn accepted_count_matches_the_verdict_csvs() {
    let rows = csv_rows("research/axis-a/coverage.csv");
    let ledger_ok: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "official_accepted")
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(ledger_ok.len(), 66, "exactly 66 official_accepted rows");

    // The accepted set is the union of every frozen official-eval receipt:
    // xcii1 (48 add/sub/neg/double) + xcii2 (2 ARM tripling).
    let mut csv_ok: BTreeSet<String> = BTreeSet::new();
    for receipt in [
        "research/receipts/xcii1-official-eval-48.csv",
        "research/receipts/xcii2-official-eval-triple.csv",
        "research/receipts/xcii2-official-eval-half.csv",
        "research/receipts/xcii2-official-eval-heldout.csv",
    ] {
        for r in csv_rows(receipt) {
            if r.len() == 2 && r[1] == "OK" {
                csv_ok.insert(r[0].clone());
            }
        }
    }
    assert_eq!(
        csv_ok.len(),
        66,
        "the verdict CSVs have 66 OK rows in total"
    );
    assert_eq!(
        ledger_ok, csv_ok,
        "ledger accepted set must equal the union of the official verdict sets"
    );
}

#[test]
fn machine_readable_summary_agrees() {
    let text = fs::read_to_string(repo().join("research/axis-a/coverage-summary.json")).unwrap();
    // Parsed with the crate's own JSON reader to avoid a new dependency.
    let v = tekmerion::tools::json::parse(text.as_bytes()).expect("summary parses");
    let num = |k: &str| match v.get(k) {
        Some(tekmerion::tools::json::Json::Num(n)) => *n,
        _ => panic!("summary field {k} missing or not numeric"),
    };

    let total = 898.0;
    let accepted = 66.0;
    let failed = 4.0;
    assert_eq!(num("total"), total, "summary total");
    assert_eq!(num("official_accepted"), accepted, "summary accepted");
    assert_eq!(num("official_failure"), failed, "summary official_failure");
    assert_eq!(
        num("unsupported"),
        total - accepted - failed,
        "summary unsupported"
    );
    assert_eq!(num("arm") + num("x86"), total, "arch totals sum to 898");
}

#[test]
fn official_failures_are_recorded_and_not_counted_as_accepted() {
    let rows = csv_rows("research/axis-a/coverage.csv");
    let ledger_fail: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "official_failure")
        .map(|r| r[0].clone())
        .collect();
    let mut csv_fail: BTreeSet<String> = BTreeSet::new();
    for receipt in [
        "research/receipts/xcii2-official-eval-triple.csv",
        "research/receipts/xcii2-official-eval-heldout.csv",
    ] {
        for r in csv_rows(receipt) {
            if r.len() == 2 && r[1] == "FAIL" {
                csv_fail.insert(r[0].clone());
            }
        }
    }
    assert_eq!(
        ledger_fail, csv_fail,
        "ledger official_failure set must equal the FAIL verdict rows"
    );
    assert_eq!(ledger_fail.len(), 4, "four attempted-and-rejected tasks");
    let ledger_ok: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "official_accepted")
        .map(|r| r[0].clone())
        .collect();
    assert!(
        ledger_fail.is_disjoint(&ledger_ok),
        "a task cannot be both accepted and failed"
    );
    let allowed: BTreeSet<&str> = [
        "unsupported",
        "generated",
        "official_failure",
        "official_timeout",
        "official_accepted",
        "stale",
    ]
    .into_iter()
    .collect();
    for r in &rows[1..] {
        assert!(allowed.contains(r[4].as_str()), "unknown status {:?}", r[4]);
    }
}
