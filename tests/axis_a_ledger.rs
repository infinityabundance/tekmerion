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
    assert_eq!(ledger_ok.len(), 121, "exactly 121 official_accepted rows");

    // The accepted set is the union of every frozen official-eval receipt.
    let mut csv_ok: BTreeSet<String> = BTreeSet::new();
    for receipt in [
        "research/receipts/xcii1-official-eval-48.csv",
        "research/receipts/xcii2-official-eval-triple.csv",
        "research/receipts/xcii2-official-eval-half.csv",
        "research/receipts/xcii2-official-eval-heldout.csv",
        "research/receipts/xcii2-official-eval-dualc.csv",
        "research/receipts/xcii2-official-eval-p521.csv",
        "research/receipts/xcii4-official-eval-sqr48alt.csv",
        "research/receipts/xcii5-official-eval-armschoolbook.csv",
        "research/receipts/xcii7-official-eval-x86-schoolbook.csv",
        "research/receipts/xcii9-official-eval-p521-triple.csv",
        "research/receipts/xcii12-official-eval-karatsuba.csv",
        "research/receipts/xcii13-official-eval-karatsuba-mul.csv",
        "research/receipts/xcii14-official-eval-karatsuba-3limb.csv",
        "research/receipts/xcii15-official-eval-x86-fastmul.csv",
        "research/receipts/xcii16-official-eval-modp.csv",
        "research/receipts/xcii17-official-eval-montgomery.csv",
        "research/receipts/xcii18-official-eval-amontmul.csv",
        "research/receipts/xcii19-official-eval-x86-montgomery.csv",
        "research/receipts/xcii20-official-eval-x86-montgomery2.csv",
    ] {
        for r in csv_rows(receipt) {
            if r.len() == 2 && r[1] == "OK" {
                csv_ok.insert(r[0].clone());
            }
        }
    }
    assert_eq!(
        csv_ok.len(),
        121,
        "the verdict CSVs have 121 OK rows in total"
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
    let accepted = 121.0;
    let failed = 0.0;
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
fn verdicts_supersede_failures_and_use_declared_statuses() {
    let rows = csv_rows("research/axis-a/coverage.csv");
    let status = |id: &str| rows[1..].iter().find(|r| r[0] == id).map(|r| r[4].clone());
    let mut ok_any: BTreeSet<String> = BTreeSet::new();
    let mut fail_rows: BTreeSet<String> = BTreeSet::new();
    for receipt in [
        "research/receipts/xcii2-official-eval-triple.csv",
        "research/receipts/xcii2-official-eval-heldout.csv",
        "research/receipts/xcii2-official-eval-dualc.csv",
        "research/receipts/xcii2-official-eval-p521.csv",
        "research/receipts/xcii9-official-eval-p521-triple.csv",
    ] {
        for r in csv_rows(receipt) {
            if r.len() == 2 {
                match r[1].as_str() {
                    "OK" => {
                        ok_any.insert(r[0].clone());
                    }
                    "FAIL" => {
                        fail_rows.insert(r[0].clone());
                    }
                    _ => {}
                }
            }
        }
    }
    // Every FAIL verdict must be superseded by a later OK (and so accepted) or
    // recorded as official_failure — never silently left 'unsupported'.
    for id in &fail_rows {
        let s = status(id).unwrap_or_default();
        assert!(
            s == "official_accepted" || s == "official_failure",
            "FAIL verdict for {id} is recorded as {s:?}; must be accepted (superseded) or official_failure"
        );
    }
    // ledger official_failure == FAIL verdicts with no OK anywhere.
    let fail_only: BTreeSet<String> = fail_rows.difference(&ok_any).cloned().collect();
    let ledger_fail: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "official_failure")
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(
        ledger_fail, fail_only,
        "ledger official_failure must equal FAIL-without-OK verdicts"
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

#[test]
fn every_accepted_task_carries_a_solver_label() {
    // The reviewer's ask: no ref_* acceptance may be unlabelled. Every accepted
    // row has a `solver` column value; every non-accepted row has none; and the
    // one documented solver-free route is the ARM Curve25519 doubling D1 close.
    let rows = csv_rows("research/axis-a/coverage.csv");
    assert_eq!(rows[0].len(), 6, "coverage.csv carries a solver column");
    assert_eq!(rows[0][5], "solver");
    let mut free: BTreeSet<String> = BTreeSet::new();
    let mut assisted = 0usize;
    for r in &rows[1..] {
        let accepted = r[4] == "official_accepted";
        match r[5].as_str() {
            "solver-free" => {
                assert!(accepted, "solver-free row {} must be accepted", r[0]);
                free.insert(r[0].clone());
            }
            "solver-assisted" => {
                assert!(accepted, "solver-assisted row {} must be accepted", r[0]);
                assisted += 1;
            }
            "" => assert!(!accepted, "accepted row {} has no solver label", r[0]),
            other => panic!("unknown solver label {other:?} on {}", r[0]),
        }
    }
    assert_eq!(
        free,
        [
            "arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT",
            "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",
            "arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT",
            "arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT",
            "arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT",
            "arm.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT",
            "arm.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT",
            "arm.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT",
            "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT",
            "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
            "arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT",
            "arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT",
            "arm.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT",
            "arm.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT",
            "x86.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT",
            "x86.bignum_mul_6_12_alt.BIGNUM_MUL_6_12_ALT_CORRECT",
            "x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT",
            "x86.bignum_sqr_4_8_alt.BIGNUM_SQR_4_8_ALT_CORRECT",
            "x86.bignum_sqr_6_12_alt.BIGNUM_SQR_6_12_ALT_CORRECT",
            "x86.bignum_sqr_8_16_alt.BIGNUM_SQR_8_16_ALT_CORRECT",
            "x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
            "x86.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT",
            "x86.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT",
            "x86.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT",
            "x86.bignum_mul_8_16.BIGNUM_MUL_8_16_CORRECT",
            "x86.bignum_sqr_8_16.BIGNUM_SQR_8_16_CORRECT",
            "arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT",
            "arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT",
            "arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT",
            "arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT",
            "arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT",
            "arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT",
            "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT",
            "arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT",
            "arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT",
            "arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT",
            "arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT",
            "arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT",
            "x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT",
            "x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT",
            "x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT",
            "x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT",
            "x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT",
            "x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT",
            "x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT",
            "x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT",
            "x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT",
            "x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT",
            "x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT",
            "x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT",
            "x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT",
            "x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT",
        ]
        .into_iter()
        .map(String::from)
        .collect::<BTreeSet<_>>(),
        "the solver-free routes are the ARM Curve25519 doubling, the ARM p25519 \
         add/sub/neg algebraic closes, the six ARM schoolbook closes, the six x86 \
         schoolbook closes, and the Karatsuba `arm.bignum_{{sqr,mul}}_4_8` signed closes — none \
         invokes CSAT/BRIDGE_FINISH in its applied tactic"
    );
    assert_eq!(
        free.len() + assisted,
        121,
        "all 121 accepted rows are labelled"
    );
}
