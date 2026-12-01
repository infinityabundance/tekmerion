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
fn accepted_count_is_48_and_matches_the_verdict_csv() {
    let rows = csv_rows("research/axis-a/coverage.csv");
    let ledger_ok: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "official_accepted")
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(ledger_ok.len(), 48, "exactly 48 official_accepted rows");

    let csv_ok: BTreeSet<String> = csv_rows("research/receipts/xcii1-official-eval-48.csv")
        .into_iter()
        .filter(|r| r.len() == 2 && r[1] == "OK")
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(csv_ok.len(), 48, "the verdict CSV has 48 OK rows");
    assert_eq!(
        ledger_ok, csv_ok,
        "ledger accepted set must equal the official verdict set"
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
    let accepted = 48.0;
    assert_eq!(num("total"), total, "summary total");
    assert_eq!(num("official_accepted"), accepted, "summary accepted");
    assert_eq!(num("unsupported"), total - accepted, "summary unsupported");
    assert_eq!(num("arm") + num("x86"), total, "arch totals sum to 898");
}
