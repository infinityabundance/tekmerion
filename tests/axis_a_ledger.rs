//! Guard the Axis A 898-task coverage ledger against rot.
//!
//! `research/axis-a/coverage.csv` must list exactly the 898 pinned
//! functional-correctness tasks, each with a status; the accepted set must equal
//! the `OK` set of the official verdict CSV it is derived from. This test makes
//! those invariants fail loudly if the ledger is hand-edited out of agreement.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The 256th accepted row: `x86.bignum_madd`, reinstated by the sealed
/// `CheckedVerdict` recorded in `research/receipts/xcii403-madd-closure.md`
/// (`hyp=0`, `frees=0`, `axiom_mask=[1,2,3]`).  The XCII.81 supersession is
/// historical; the ledger records the row `official_accepted` again.
const SEALED_256: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";

/// The fourteen rows admitted by the decision 0042/0043 lifecycle
/// (`research/receipts/t11_139_admission_lifecycle.md`; the three T11.139.35
/// rows through the sanctioned admission transaction, the T11.140.1 row, the
/// T11.142.5 row, the two T11.145 rows, the T11.146 row, the T11.149 row and
/// the T11.151.9 row through the same decision-0043 official-evaluator route).
/// Their provenance is recorded as `structural` and their text provenance is
/// decision 0042 `locked_not_consulted` (not measured); they are outside the
/// historical XCII.22 measured token-LCS census and the historical XCII.22
/// audit.
const DECISION_0042_ADMITTED: [&str; 14] = [
    "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
    "x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
    "x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT",
    "x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT",
    "x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT",
    "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
    "x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT",
    "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT",
    "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    "arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
    "arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
    "arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
    "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT",
    "arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT",
];

fn is_decision_0042_admitted(task: &str) -> bool {
    DECISION_0042_ADMITTED.contains(&task)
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
    let superseded: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "superseded")
        .map(|r| r[0].clone())
        .collect();
    // 293 = the 279 prior rows plus the fourteen decision-0042/0043-era
    // admitted rows (including T11.145/T11.146/T11.149/T11.151.9 admissions;
    // official evaluator OK receipts under research/receipts/t11_139_official_eval/).
    assert_eq!(ledger_ok.len(), 293, "exactly 293 official_accepted rows");

    // The accepted set is the union of every frozen official-eval receipt.
    // XCII.81 superseded the two `bignum_madd` rows; XCII.246 re-admitted the
    // ARM row and XCII.403 reinstated the x86 row as the 256th, so no row is
    // currently `superseded` and every accepted row still carries an official
    // `OK` verdict.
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
        "research/receipts/xcii564-official-eval-demont.csv",
        "research/receipts/xcii569-official-eval-demont-p521.csv",
        "research/receipts/xcii571-official-eval-x86-demont.csv",
        "research/receipts/xcii584-official-eval-demont-p256k1.csv",
        "research/receipts/xcii592-official-eval-demont-sm2.csv",
        "research/receipts/xcii592-official-eval-mod-sm2-4.csv",
        "research/receipts/xcii592-official-eval-optneg-sm2.csv",
        "research/receipts/xcii592-official-eval-optneg-p25519.csv",
        "research/receipts/xcii593-official-eval-optneg-sm2.csv",
        "research/receipts/xcii594-official-eval-arm-m25519-4.csv",
        "research/receipts/xcii594-official-eval-arm-n256k1-4.csv",
        "research/receipts/xcii594-official-eval-arm-nsm2-4.csv",
        "research/receipts/xcii594-official-eval-x86-m25519-4.csv",
        "research/receipts/xcii594-official-eval-x86-n256k1-4.csv",
        "research/receipts/xcii594-official-eval-x86-nsm2-4.csv",
        "research/receipts/xcii636-official-eval-cmadd.csv",
        "research/receipts/xcii649-official-eval-demont-p256.csv",
        "research/receipts/xcii668-official-eval-demont-p384.csv",
        "research/receipts/xcii682-official-eval-demont-reserve2.csv",
        "research/receipts/xcii17-official-eval-montgomery.csv",
        "research/receipts/xcii18-official-eval-amontmul.csv",
        "research/receipts/xcii19-official-eval-x86-montgomery.csv",
        "research/receipts/xcii20-official-eval-x86-montgomery2.csv",
        "research/receipts/xcii31-official-eval-mod-condsub.csv",
        "research/receipts/xcii32-official-eval-mod-condsub.csv",
        "research/receipts/xcii33-official-eval-byte-order.csv",
        "research/receipts/xcii35-official-eval-word.csv",
        "research/receipts/xcii36-official-eval-fixed-width.csv",
        "research/receipts/xcii41-official-eval-short-loop.csv",
        "research/receipts/xcii42-official-eval-loop-ext.csv",
        "research/receipts/xcii43-official-eval-copy.csv",
        "research/receipts/xcii46-official-eval-comparisons.csv",
        "research/receipts/xcii48-official-eval-optadd.csv",
        "research/receipts/xcii50-official-eval-optsub.csv",
        "research/receipts/xcii52-official-eval-pow2.csv",
        "research/receipts/xcii53-official-eval-modular-loops.csv",
        "research/receipts/xcii55-official-eval-scan.csv",
        "research/receipts/xcii58-official-eval-madd-shifts.csv",
        "research/receipts/xcii85-official-eval-add.csv",
        "research/receipts/xcii89-official-eval-sub.csv",
        "research/receipts/xcii96-official-eval-x86add.csv",
        "research/receipts/xcii98-official-eval-x86sub.csv",
        "research/receipts/xcii100-official-eval-windows.csv",
        "research/receipts/xcii245-official-eval-madd.csv",
        "research/receipts/xcii321-official-eval-muladd.csv",
    ] {
        for r in csv_rows(receipt) {
            if r.len() == 2 && r[1] == "OK" {
                csv_ok.insert(r[0].clone());
            }
        }
    }
    let mut official_eval_ok = 0usize;
    for task in DECISION_0042_ADMITTED {
        let slug = task.replace('.', "__");
        let path = format!("research/receipts/t11_139_official_eval/{slug}.json");
        let text = fs::read_to_string(repo().join(&path))
            .unwrap_or_else(|error| panic!("{path}: {error}"));
        let receipt = tekmerion::tools::json::parse(text.as_bytes())
            .unwrap_or_else(|error| panic!("{path}: {error:?}"));
        assert_eq!(
            receipt
                .get("task")
                .and_then(tekmerion::tools::json::Json::as_str),
            Some(task),
            "{path}: task"
        );
        assert_eq!(
            receipt
                .get("verdict")
                .and_then(tekmerion::tools::json::Json::as_str),
            Some("OK"),
            "{path}: verdict"
        );
        let judge_ok = receipt
            .get("judge")
            .and_then(|judge| judge.get("content"))
            .and_then(tekmerion::tools::json::Json::as_str)
            == Some("OK");
        assert!(judge_ok, "{path}: judge content must be OK");
        official_eval_ok += 1;
        csv_ok.insert(task.to_string());
    }
    assert_eq!(
        official_eval_ok, 14,
        "fourteen decision-0043 official-evaluator receipts"
    );
    assert_eq!(
        csv_ok.len(),
        293,
        "the verdict CSVs plus decision-0043 receipts have 293 OK rows in total (279 historical + 14 admitted)"
    );
    // XCII.403 reinstated x86.bignum_madd (sealed CheckedVerdict), so the
    // superseded set is now empty; the historical XCII.81 event remains in
    // supersession-events.json but no longer describes current status.
    let expected_superseded: BTreeSet<String> = BTreeSet::new();
    assert_eq!(
        superseded, expected_superseded,
        "no row is currently superseded (x86 bignum_madd was reinstated by XCII.403)"
    );
    assert!(
        superseded.is_subset(&csv_ok),
        "every superseded row must still have an official OK verdict"
    );
    assert_eq!(
        ledger_ok,
        csv_ok
            .difference(&superseded)
            .cloned()
            .collect::<BTreeSet<_>>(),
        "ledger accepted set must equal the verdict union minus the superseded set"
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
    // x86.bignum_madd is the 256th accepted row (sealed XCII.403); XCII.564/565
    // then add two ARM Montgomery reduction closes, XCII.569 adds demont_p521
    // XCII.571 adds the x86 demont_p256_alt close (260), XCII.584
    // adds the ARM demont_p256k1 close (261), XCII.592 adds the four
    // XCII.591 development-exposed closes (265), XCII.593 adds the one
    // remaining XCII.591 development-exposed close (266), and XCII.594 adds the
    // six group-moduli closes (272), XCII.636 adds the x86 cmadd close
    // (273), XCII.649 adds the x86 demont_p256 close (274), XCII.668 adds
    // the x86 demont_p384 and p384_alt closes (276), and XCII.682 adds the
    // x86 deamont reserve2 p256_alt, p384 and p384_alt closes (279), the
    // decision-0042/0043 admission lifecycle adds the four AMONTSQR/tomont
    // rows (283), the T11.139.35 admission transaction adds the
    // admission transaction adds the
    // tomont_p256_alt and two cmul_p256 rows (286), the T11.140.1
    // admission adds x86.bignum_cmul_p384_alt (287), the T11.142.5
    // admission adds x86.bignum_tomont_p384 (288), the two T11.145
    // admissions add arm.bignum_cmul_p521 and arm.bignum_cmul_p384 (290),
    // the T11.146 admission adds arm.bignum_cmul_p256 (291), the T11.149
    // admission adds x86.bignum_cmul_p521_alt (292), and the T11.151.9
    // admission adds arm.bignum_tomont_p256 (293).
    let accepted = 293.0;
    let failed = 0.0;
    let superseded = 0.0;
    assert_eq!(num("total"), total, "summary total");
    assert_eq!(num("official_accepted"), accepted, "summary accepted");
    assert_eq!(num("official_failure"), failed, "summary official_failure");
    assert_eq!(num("superseded"), superseded, "summary superseded");
    assert_eq!(
        num("unsupported"),
        total - accepted - failed - superseded,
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
        "superseded",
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
    assert_eq!(
        rows[0].len(),
        8,
        "coverage.csv carries solver, provenance, construction columns"
    );
    assert_eq!(rows[0][5], "solver");
    assert_eq!(rows[0][6], "provenance");
    assert_eq!(rows[0][7], "construction");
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
            "arm.bignum_add.BIGNUM_ADD_CORRECT",
            "arm.bignum_sub.BIGNUM_SUB_CORRECT",
            "x86.bignum_add.BIGNUM_ADD_CORRECT",
            "x86.bignum_sub.BIGNUM_SUB_CORRECT",
            "x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT",
            "x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT",
            "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",
            "arm.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT",
            "arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT",
            "arm.bignum_copy.BIGNUM_COPY_CORRECT",
            "x86.bignum_copy.BIGNUM_COPY_CORRECT",
            "arm.bignum_optadd.BIGNUM_OPTADD_CORRECT",
            "x86.bignum_optadd.BIGNUM_OPTADD_CORRECT",
            "arm.bignum_pow2.BIGNUM_POW2_CORRECT",
            "x86.bignum_pow2.BIGNUM_POW2_CORRECT",
            "arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT",
            "x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT",
            "arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT",
            "x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT",
            "arm.bignum_modadd.BIGNUM_MODADD_CORRECT",
            "x86.bignum_modadd.BIGNUM_MODADD_CORRECT",
            "arm.bignum_modsub.BIGNUM_MODSUB_CORRECT",
            "x86.bignum_modsub.BIGNUM_MODSUB_CORRECT",
            "arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT",
            "x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT",
            "arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT",
            "x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT",
            "arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT",
            "arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT",
            "arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT",
            "arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT",
            "x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT",
            "x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT",
            "x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT",
            "x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT",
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
            "arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT",
            "arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT",
            "arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT",
            "arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT",
            "arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT",
            "arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT",
            "arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT",
            "arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT",
            "arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT",
            "arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT",
            "arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT",
            "arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT",
            "arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT",
            "arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT",
            "x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT",
            "x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT",
            "x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT",
            "x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT",
            "x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT",
            "x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT",
            "x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT",
            "x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT",
            "x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT",
            "x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT",
            "x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT",
            "x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT",
            "x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT",
            "x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT",
            "arm.word_bytereverse.WORD_BYTEREVERSE_CORRECT",
            "arm.word_clz.WORD_CLZ_CORRECT",
            "arm.word_ctz.WORD_CTZ_CORRECT",
            "arm.word_max.WORD_MAX_CORRECT",
            "arm.word_min.WORD_MIN_CORRECT",
            "arm.word_negmodinv.WORD_NEGMODINV_CORRECT",
            "arm.word_popcount.WORD_POPCOUNT_CORRECT",
            "x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT",
            "x86.word_clz.WORD_CLZ_CORRECT",
            "x86.word_ctz.WORD_CTZ_CORRECT",
            "x86.word_max.WORD_MAX_CORRECT",
            "x86.word_min.WORD_MIN_CORRECT",
            "x86.word_negmodinv.WORD_NEGMODINV_CORRECT",
            "x86.word_popcount.WORD_POPCOUNT_CORRECT",
            "arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT",
            "arm.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT",
            "arm.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT",
            "x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT",
            "x86.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT",
            "x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT",
            "arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT",
            "arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT",
            "x86.bignum_mux_4.BIGNUM_MUX_4_CORRECT",
            "x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT",
            "arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT",
            "arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT",
            "arm.bignum_odd.BIGNUM_ODD_CORRECT",
            "arm.bignum_even.BIGNUM_EVEN_CORRECT",
            "arm.bignum_iszero.BIGNUM_ISZERO_CORRECT",
            "arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT",
            "x86.bignum_odd.BIGNUM_ODD_CORRECT",
            "x86.bignum_even.BIGNUM_EVEN_CORRECT",
            "x86.bignum_iszero.BIGNUM_ISZERO_CORRECT",
            "x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT",
            "x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT",
            "x86.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT",
            "arm.bignum_digit.BIGNUM_DIGIT_CORRECT",
            "x86.bignum_digit.BIGNUM_DIGIT_CORRECT",
            "arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT",
            "x86.bignum_of_word.BIGNUM_OF_WORD_CORRECT",
            "arm.bignum_mux.BIGNUM_MUX_CORRECT",
            "x86.bignum_mux.BIGNUM_MUX_CORRECT",
            "arm.bignum_eq.BIGNUM_EQ_CORRECT",
            "arm.bignum_lt.BIGNUM_LT_CORRECT",
            "arm.bignum_le.BIGNUM_LE_CORRECT",
            "arm.bignum_gt.BIGNUM_GT_CORRECT",
            "arm.bignum_ge.BIGNUM_GE_CORRECT",
            "x86.bignum_eq.BIGNUM_EQ_CORRECT",
            "x86.bignum_lt.BIGNUM_LT_CORRECT",
            "x86.bignum_le.BIGNUM_LE_CORRECT",
            "x86.bignum_gt.BIGNUM_GT_CORRECT",
            "x86.bignum_ge.BIGNUM_GE_CORRECT",
            "x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT",
            "x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT",
            "x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT",
            "x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT",
            "arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT",
            "x86.bignum_bitsize.BIGNUM_BITSIZE_CORRECT",
            "arm.bignum_clz.BIGNUM_CLZ_CORRECT",
            "x86.bignum_clz.BIGNUM_CLZ_CORRECT",
            "arm.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT",
            "x86.bignum_digitsize.BIGNUM_DIGITSIZE_CORRECT",
            "arm.bignum_cld.BIGNUM_CLD_CORRECT",
            "x86.bignum_cld.BIGNUM_CLD_CORRECT",
            "arm.bignum_ctz.BIGNUM_CTZ_CORRECT",
            "x86.bignum_ctz.BIGNUM_CTZ_CORRECT",
            "arm.bignum_ctd.BIGNUM_CTD_CORRECT",
            "x86.bignum_ctd.BIGNUM_CTD_CORRECT",
            "arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT",
            "arm.bignum_madd.BIGNUM_MADD_CORRECT",
            // XCII.403: the sealed x86 bignum_madd close is solver-free.
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            "x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT",
            "arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT",
            "x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT",
            "x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT",
            // XCII.564/565/569: the ARM Montgomery reduction closes emit a
            // solver-free tactic (no CSAT_PROVE/BRIDGE_FINISH in the applied
            // body); the generated partial answer is reproduced by the current
            // emitter and replays PASS 1,2,3.
            "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT",
            "arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT",
            "arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT",
            // XCII.571: the x86 demont_p256_alt close is solver-free (the
            // applied tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT",
            // XCII.584: the ARM demont_p256k1 certified-recurrence close is
            // solver-free (the applied tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT",
            // XCII.592: the four XCII.591 development-exposed closes are
            // solver-free (the applied tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT",
            "x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT",
            "arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT",
            "x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT",
            // XCII.593: the remaining development-exposed close is solver-free.
            "x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT",
            // XCII.594: the six group-moduli `mod` closes are solver-free (the
            // applied tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "arm.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT",
            "arm.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT",
            "arm.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT",
            "x86.bignum_mod_m25519_4.BIGNUM_MOD_M25519_4_CORRECT",
            "x86.bignum_mod_n256k1_4.BIGNUM_MOD_N256K1_4_CORRECT",
            "x86.bignum_mod_nsm2_4.BIGNUM_MOD_NSM2_4_CORRECT",
            // XCII.636: the x86 cmadd close is solver-free (the applied tactic
            // invokes no CSAT_PROVE/BRIDGE_FINISH).
            "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
            // XCII.649: the x86 demont_p256 close is solver-free (the applied
            // tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT",
            // XCII.668: the x86 demont_p384 and p384_alt closes are solver-free
            // (the applied tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT",
            "x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT",
            // XCII.682: the x86 deamont reserve2 closes are solver-free (the
            // applied tactic invokes no CSAT_PROVE/BRIDGE_FINISH).
            "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
            "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
            "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
            // T11.139.14: the two AMONTSQR closes are solver-free (the
            // emitted answer invokes no CSAT_PROVE/BRIDGE_FINISH).
            "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
            "x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
        ]
        .into_iter()
        .map(String::from)
        .collect::<BTreeSet<_>>(),
        "the solver-free routes are the ARM Curve25519 doubling, the ARM p25519 \
         add/sub/neg algebraic closes, the four ARM fixed-width \
         conditional-subtract reductions (`arm.bignum_mod_{{p,n}}{{256_4,384_6}}`, XCII.31), \
         the six ARM schoolbook closes, the six x86 \
         schoolbook closes, the four x86 fixed-width conditional-subtract \
         reductions (`x86.bignum_mod_{{p,n}}{{256_4,384_6}}`, XCII.32), the Karatsuba \
         `arm.bignum_{{sqr,mul}}_4_8` signed closes, and the 28 byte-order \
         conversions (little/big-endian 4 and 6, plus the p521 from/to-lebytes \
         tasks, XCII.33), the 14 single-word functional closes
         (`{{arm,x86}}.word_{{bytereverse,clz,ctz,max,min,negmodinv,popcount}}`,
         XCII.35), and the 14 fixed-width select / zero-test / conditional \
         modular-negation closes (XCII.36), plus the eight short-predicate \
         loop-bound closes (parity and zero-test, XCII.41) and the six loop-plan \
         extensions (bounded digit read, word-write, limb select, XCII.42), and \
         the 14 ordered/equality comparison closes (`{{arm,x86}}.bignum_{{eq,lt,le,gt,ge}}` \
         and the four x86 `_WINDOWS` variants, XCII.46), and the eight \
         modular-correction loop closes (modadd/modsub/moddouble/modoptneg, \
         XCII.53; disclosed ports of the upstream tactic bodies), and the twelve \
         bit/limb scan closes (`{{arm,x86}}.bignum_{{bitsize,clz,ctz,ctd,digitsize,cld}}`, \
         XCII.55), and the four XCII.58 small-shift closes \
         (`{{arm,x86}}.bignum_{{shl_small,shr_small}}`), plus the ARM
         `bignum_madd` close re-emitted and re-evaluated in XCII.245/XCII.246
         and the x86 `madd` sealed close in XCII.403, plus the four ARM
         Montgomery reduction closes (XCII.564/565/569/584), plus the six
         XCII.594 group-moduli `mod` closes, plus the XCII.636 x86 `cmadd`
         close and the XCII.649 x86 `demont_p256` close — none invokes \
         CSAT/BRIDGE_FINISH in its applied tactic",
    );
    assert_eq!(
        free.len() + assisted,
        293,
        "all 293 accepted rows are labelled"
    );
}

#[test]
fn accepted_rows_declare_provenance_from_the_xcii22_audit() {
    // The 7th column is filled from
    // `research/receipts/xcii22-provenance-audit.{md,json}` (XCII.22, re-audited
    // in XCII.37): the token-level detector in `src/tools/provenance.rs`
    // classifies every accepted answer by its ordered-token overlap with the
    // task's own upstream proof. `structural` means no long common token run
    // with the upstream proof ("text-structural"); `ported` means near-total
    // ordered-token overlap; `mixed` is the ambiguous band between the two
    // calibrated bounds, never a forced class.
    let rows = csv_rows("research/axis-a/coverage.csv");
    assert_eq!(rows[0].len(), 8, "coverage.csv must have 8 columns");
    assert_eq!(rows[0][6], "provenance");
    assert_eq!(rows[0][7], "construction");

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut ledger: BTreeMap<&str, &str> = BTreeMap::new();
    for r in &rows[1..] {
        let accepted = r[4] == "official_accepted";
        let provenance = r[6].as_str();
        if accepted {
            assert!(
                matches!(provenance, "structural" | "ported" | "mixed"),
                "accepted row {} has provenance {provenance:?}",
                r[0]
            );
            // The counts below are the XCII.22 measurement over the prior
            // 255-row population.  XCII.403's sealed x86 bignum_madd row is
            // validated above but not folded into that historical measurement
            // (CLAIMS.md keeps the 255-scoped counts and documents the 256th
            // separately).
            if r[0] != SEALED_256 && !is_decision_0042_admitted(&r[0]) {
                *counts.entry(provenance.to_string()).or_insert(0) += 1;
                ledger.insert(r[0].as_str(), provenance);
            }
        } else {
            assert_eq!(
                provenance, "",
                "non-accepted row {} must have an empty provenance",
                r[0]
            );
        }
    }

    // Exact counts produced by the XCII.37 token-level sweep, extended by the
    // eight XCII.41 short-loop closes, the six XCII.42 loop-plan extensions,
    // the two XCII.43 copy closes, the 14 XCII.46 comparison closes, the two
    // XCII.48 optional-add, the four XCII.50 optsub/optneg closes, the two
    // XCII.52 pow2 closes, the eight XCII.53 modular-loop ports, the twelve
    // XCII.55 scan closes and the six XCII.58 madd/small-shift ports.  The
    // token detector classifies on ordered-token coverage:
    //   ported     = lcs_coverage >= 0.99
    //   structural = lcs_coverage <  0.88
    //   mixed      = in between (ambiguous, never forced).
    // XCII.66/68 moved the generated shl_small/shr_small answers out of
    // `ported`; XCII.81 superseded the two bignum_madd rows (73 -> 71 ported);
    // XCII.85/89/96/98/100 added five generic arithmetic closes (one
    // structural, four mixed).  XCII.246 re-admits the ARM bignum_madd row as
    // `ported` (XCII.245 re-emitted the answer — goal 1 zero-trip close):
    // ported 71 -> 72, totals 253 -> 254.  XCII.403 then added the sealed x86
    // bignum_madd row; that row is outside this historical 255-row
    // XCII.564/565 add the two ARM Montgomery reduction closes,
    // whose partial answers measure `lcs_coverage = 0.995305` against their
    // upstream proofs (token_lcs 212 / body 213), i.e. `ported`: 72 -> 74, and
    // the population grows from 255 to 257.  XCII.569 adds the ARM demont_p521
    // XCII.569 adds the ARM demont_p521
    // close, whose partial answer measures `lcs_coverage = 0.137048` (token_lcs
    // 91 / body 664) against its own upstream proof, i.e. `structural`:
    // structural 116 -> 117, population 257 -> 258.  XCII.571 adds the x86
    // demont_p256_alt close, whose answer measures `lcs_coverage = 0.995781`
    // (token_lcs 236 / body 237) against its own upstream proof, i.e. `ported`:
    // ported 74 -> 75, population 258 -> 259.  XCII.584 adds the ARM
    // demont_p256k1 certified-recurrence close, whose answer measures
    // `lcs_coverage = 0.158170` (token_lcs 121 / body 765) against its own
    // upstream proof, i.e. `structural`: structural 117 -> 118, population
    // 259 -> 260.  XCII.592 adds the four XCII.591 development-exposed closes:
    // mod_sm2_4 measures lcs_coverage 0.742188 (structural: 118 -> 119),
    // demont_sm2 0.917749 (mixed: 67 -> 68), optneg_sm2 0.996078 and
    // optneg_p25519 0.996633 (both ported: 75 -> 77); population 260 -> 264.
    // XCII.593 adds x86 optneg_sm2, which measures lcs_coverage 0.996633
    // (ported: 77 -> 78); population 264 -> 265.  XCII.594 adds the six
    // group-moduli closes: x86 mod_{m25519,n256k1,nsm2}_4 measure 0.807843,
    // 0.848837 and 0.848837 (structural: 119 -> 122), and arm
    // mod_{m25519,n256k1,nsm2}_4 measure 0.893443, 0.885714 and 0.893443
    // (mixed: 68 -> 71); population 265 -> 271.  XCII.636 adds x86
    // bignum_cmadd, which measures lcs_coverage 0.683333 (token_lcs 82 / body
    // 120), i.e. structural: structural 122 -> 123, population 271 -> 272.
    // XCII.649 adds x86 bignum_demont_p256, which measures lcs_coverage
    // 0.917749 (token_lcs 212 / body 231), i.e. mixed: mixed 71 -> 72,
    // population 272 -> 273.  XCII.668 adds x86 bignum_demont_p384 and
    // bignum_demont_p384_alt, which measure lcs_coverage 0.701323 (token_lcs
    // 371 / body 529) and 0.716446 (token_lcs 379 / body 529), i.e.
    // structural: structural 123 -> 125, population 273 -> 275.  XCII.682 adds
    // x86 bignum_deamont_p256_alt, bignum_deamont_p384 and
    // bignum_deamont_p384_alt, which measure lcs_coverage 0.151390 (token_lcs
    // 147 / body 971), 0.502222 (226 / 450) and 0.520000 (234 / 450), i.e.
    // structural: structural 125 -> 128, population 275 -> 278.
    for task in DECISION_0042_ADMITTED {
        let row = rows[1..]
            .iter()
            .find(|r| r[0] == task)
            .unwrap_or_else(|| panic!("missing admitted row {task}"));
        assert_eq!(row[4], "official_accepted");
        assert_eq!(row[6], "structural", "{task}: provenance");
        assert!(row[7].starts_with("generated:research/receipts/t11_139_admission_lifecycle.md"));
        let slug = task.replace('.', "__");
        let tp =
            fs::read_to_string(repo().join(format!("research/axis-a/text-provenance/{slug}.json")))
                .unwrap_or_else(|error| panic!("text provenance {task}: {error}"));
        let doc = tekmerion::tools::json::parse(tp.as_bytes()).expect("text provenance json");
        assert_eq!(
            doc.get("status")
                .and_then(tekmerion::tools::json::Json::as_str),
            Some("locked_not_consulted"),
            "{task}: decision 0042 text provenance status"
        );
        assert!(
            doc.get("overlap").map(|v| v.is_null()).unwrap_or(false),
            "{task}: decision 0042 overlap must be null (not measured)"
        );
    }
    assert_eq!(counts.get("structural"), Some(&128), "structural count");
    assert_eq!(counts.get("ported"), Some(&78), "ported count");
    assert_eq!(counts.get("mixed"), Some(&72), "mixed count");
    assert_eq!(
        counts.values().sum::<usize>(),
        278,
        "all 278 rows of the historical measured population are counted"
    );

    // The ledger's provenance column and the machine-readable audit must agree
    // task for task: the column is not hand-maintained.
    let audit_text =
        fs::read_to_string(repo().join("research/receipts/xcii22-provenance-audit.json"))
            .expect("xcii22 audit json");
    let audit = tekmerion::tools::json::parse(audit_text.as_bytes()).expect("audit parses");
    let tasks = audit
        .get("tasks")
        .and_then(tekmerion::tools::json::Json::as_array)
        .expect("audit tasks array");
    let mut audited: BTreeMap<String, String> = BTreeMap::new();
    for entry in tasks {
        let task = entry
            .get("task")
            .and_then(tekmerion::tools::json::Json::as_str)
            .expect("audit task id");
        let provenance = entry
            .get("provenance")
            .and_then(tekmerion::tools::json::Json::as_str)
            .expect("audit provenance");

        // Anti-drift invariant: the class must be recomputable from the
        // recorded token measurements.  `token_run`/`token_coverage` are the
        // mandated contiguous-run values; `token_lcs`/`lcs_coverage` are the
        // ordered-token values the classifier uses (the contiguous run is not
        // a separator: one renamed variable collapses it).
        let number = |key: &str| -> f64 {
            match entry.get(key) {
                Some(tekmerion::tools::json::Json::Num(n)) => *n,
                other => panic!("audit {task} field {key} is not numeric: {other:?}"),
            }
        };
        let body = number("body_tokens");
        assert!(body > 0.0, "{task}: empty token body");
        let token_run = number("token_run");
        let token_coverage = number("token_coverage");
        let token_lcs = number("token_lcs");
        let lcs_coverage = number("lcs_coverage");
        assert!(
            (token_coverage - token_run / body).abs() < 1e-5,
            "{task}: token_coverage {token_coverage} != token_run {token_run} / body {body}"
        );
        assert!(
            (lcs_coverage - token_lcs / body).abs() < 1e-5,
            "{task}: lcs_coverage {lcs_coverage} != token_lcs {token_lcs} / body {body}"
        );
        let derived = tekmerion::tools::provenance::classify_coverage(lcs_coverage).as_str();
        assert_eq!(
            derived, provenance,
            "{task}: provenance {provenance} is not the class derived from lcs_coverage {lcs_coverage}"
        );

        audited.insert(task.to_string(), provenance.to_string());
    }

    // T9.5.1/T10.6.1 (append-only evidence).  The audit is historical evidence:
    // it retains the XCII.81 `superseded` row that an earlier cycle deleted, and
    // the current state is derived as `historical evidence + events`.  An event
    // is *current* only while the ledger does not record the task accepted; a
    // task named by an event but now `official_accepted` is a reinstatement
    // recorded by a later sealed acceptance (here x86.bignum_madd, XCII.403).
    let accepted_ids: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "official_accepted")
        .map(|r| r[0].clone())
        .collect();
    let superseded: BTreeSet<String> = rows[1..]
        .iter()
        .filter(|r| r[4] == "superseded")
        .map(|r| r[0].clone())
        .collect();

    let events_text = fs::read_to_string(repo().join("research/receipts/supersession-events.json"))
        .expect("supersession-events.json");
    let events =
        tekmerion::tools::json::parse(events_text.as_bytes()).expect("supersession events parse");
    let event_tasks: BTreeSet<String> = events
        .get("events")
        .and_then(tekmerion::tools::json::Json::as_array)
        .expect("supersession events array")
        .iter()
        .map(|e| {
            e.get("task")
                .and_then(tekmerion::tools::json::Json::as_str)
                .expect("supersession event task id")
                .to_string()
        })
        .collect();
    let reinstated: BTreeSet<String> = [SEALED_256.to_string()].into_iter().collect();
    let current_superseded: BTreeSet<String> =
        event_tasks.difference(&reinstated).cloned().collect();
    assert_eq!(
        current_superseded, superseded,
        "the supersession events minus the sealed reinstatement must be exactly the superseded rows"
    );
    assert_eq!(
        reinstated
            .intersection(&accepted_ids)
            .cloned()
            .collect::<BTreeSet<_>>(),
        reinstated,
        "x86.bignum_madd (XCII.403) is the reinstated row and must be accepted"
    );
    assert!(
        superseded.is_disjoint(&accepted_ids),
        "a currently superseded task may never also be counted as accepted"
    );

    let audit_ids: BTreeSet<String> = audited.keys().cloned().collect();
    let historically_measured_accepted: BTreeSet<String> = accepted_ids
        .iter()
        .filter(|task| !is_decision_0042_admitted(task))
        .cloned()
        .collect();
    let expected_audit: BTreeSet<String> = historically_measured_accepted
        .union(&event_tasks)
        .cloned()
        .collect();
    assert_eq!(
        audit_ids, expected_audit,
        "the audit's historical rows must be exactly the historically measured accepted set plus the recorded supersession events; the decision 0042 locked_not_consulted rows are not measured and stay outside it"
    );

    // The XCII.22 audit is the prior-population measurement.  The reinstated
    // sealed row has no comparable historical provenance (the audit records the
    // old `ported` answer), so it is excluded from the task-for-task comparison.
    let audited_accepted: BTreeMap<String, String> = audited
        .iter()
        .filter(|(task, _)| {
            !superseded.contains(*task)
                && !reinstated.contains(*task)
                && !is_decision_0042_admitted(task)
        })
        .map(|(task, provenance)| (task.clone(), provenance.clone()))
        .collect();
    let ledger_owned: BTreeMap<String, String> = ledger
        .iter()
        .map(|(task, provenance)| (task.to_string(), provenance.to_string()))
        .collect();
    assert_eq!(
        ledger_owned, audited_accepted,
        "ledger provenance must equal the XCII.22 audit for every historically measured accepted row"
    );
}

#[test]
fn accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports() {
    // T6.1.1: `construction` records the origin actually recorded at generation
    // time, not a similarity class.  Every accepted row must carry one of
    //   generated:research/receipts/<file>      (compiler-built answer)
    //   transplanted:research/receipts/<file>   (disclosed port of the upstream body)
    //   unrecorded                              (no committed receipt establishes it)
    // Non-accepted rows carry the empty string.  The derivation rule is recorded
    // in `research/receipts/xcii65-shift-close.md` §12.
    let rows = csv_rows("research/axis-a/coverage.csv");
    assert_eq!(rows[0].len(), 8, "coverage.csv must have 8 columns");
    assert_eq!(rows[0][7], "construction");

    let mut generated = 0usize;
    let mut transplanted = 0usize;
    let mut unrecorded = 0usize;
    let mut structural_generated = 0usize;
    let mut structural_transplanted: Vec<String> = Vec::new();
    for r in &rows[1..] {
        let accepted = r[4] == "official_accepted";
        let construction = r[7].as_str();
        if accepted {
            let generated_form = construction.starts_with("generated:research/receipts/");
            let transplanted_form = construction.starts_with("transplanted:research/receipts/");
            assert!(
                generated_form || transplanted_form || construction == "unrecorded",
                "accepted row {} has construction {construction:?} (not one of the three forms)",
                r[0]
            );
            // The aggregate counts below are the published 255-row
            // measurements.  XCII.403's sealed x86 bignum_madd row is
            // validated for form above but not folded into them: it is a
            // hand-guided sealed proof, and CLAIMS.md keeps these counts
            // scoped to the prior 255 rows.
            if r[0] != SEALED_256 {
                if generated_form {
                    generated += 1;
                } else if transplanted_form {
                    transplanted += 1;
                } else {
                    unrecorded += 1;
                }
                if r[6] == "structural" {
                    if generated_form {
                        structural_generated += 1;
                    } else if transplanted_form {
                        structural_transplanted.push(r[0].clone());
                    }
                }
            }
        } else {
            assert_eq!(
                construction, "",
                "non-accepted row {} must have an empty construction",
                r[0]
            );
        }
    }

    // Derivation counts (XCII.68; XCII.81 removes the two superseded madd rows
    // from the accepted set, so transplanted falls by two).  `unrecorded` is
    // zero: every accepted row's origin is stated by a committed receipt.  Any
    // change here is a ledger event.
    // XCII.89 adds the generic arm.bignum_sub close (generated): 204 -> 205.
    // XCII.96 adds the x86.bignum_add generic close (generated): 205 -> 206.
    // XCII.98 adds the x86.bignum_sub generic close (generated): 206 -> 207.
    // XCII.100 adds the two Windows x64 generic closes (generated): 207 -> 209.
    // XCII.246 re-admits the ARM bignum_madd close (generated): 209 -> 210.
    // XCII.321 admits the generated x86 muladd10 muladd_const close: 210 -> 211.
    // XCII.403 adds the sealed x86 bignum_madd row, which is outside this
    // prior-255-row census (see the loop above).  XCII.564/565 add the two ARM
    // Montgomery reduction closes, both `generated:` by the XCII.558
    // constructor: 211 -> 213, population 255 -> 257.  XCII.569 adds the ARM
    // demont_p521 close, `generated:` by the XCII.561 constructor: 213 -> 214,
    // population 257 -> 258.  XCII.571 adds the x86 demont_p256_alt close,
    // `generated:` by the XCII.570 constructor: 214 -> 215, population
    // XCII.584 adds the ARM demont_p256k1 certified-recurrence
    // close, `generated:` by the XCII.583 constructor: 215 -> 216, population
    // 259 -> 260.  XCII.592 adds the four XCII.591 development-exposed closes,
    // all `generated:` by the XCII.591 disclosed emission: 216 -> 220,
    // population 260 -> 264.  XCII.593 adds x86 optneg_sm2, `generated:` by
    // the XCII.591 disclosed emission: 220 -> 221, population 264 -> 265.
    // XCII.594 adds the six group-moduli closes, all `generated:` by the
    // XCII.591 disclosed emission: 221 -> 227, population 265 -> 271.  XCII.636
    // adds the x86 cmadd close, `generated:` by the XCII.635 emitter route:
    // 227 -> 228, population 271 -> 272.  XCII.649 adds the x86 demont_p256
    // close, `generated:` by the XCII.649 emitter route: 228 -> 229,
    // population 272 -> 273.  XCII.668 adds the x86 demont_p384 and p384_alt
    // closes, both `generated:` by the XCII.667 emitter route: 229 -> 231,
    // population 273 -> 275.  XCII.682 adds the three x86 deamont reserve2
    // closes, all `generated:` by the XCII.681 emitter route: 231 -> 234,
    // population 275 -> 278.  The four decision-0042/0043 admitted rows are
    // `generated:` by the sanctioned admission lifecycle: 234 -> 238,
    // population 278 -> 282.  The three T11.139.35 admitted rows
    // (x86.bignum_tomont_p256_alt and the two x86 cmul_p256 rows) are
    // `generated:`: 238 -> 241, population 282 -> 285.  The T11.140.1 admitted
    // row x86.bignum_cmul_p384_alt is `generated:`: 241 -> 242, population
    // population 285 -> 286 (the sealed x86 bignum_madd row stays outside this prior
    // census).  The T11.142.5 admitted row x86.bignum_tomont_p384 is
    // `generated:`: 242 -> 243, population 286 -> 287.  The two T11.145
    // admitted rows, the T11.146 admitted row, the T11.149 admitted row and the
    // T11.151.9 admitted row are all `generated:`: 243 -> 248, population
    // 287 -> 292.
    assert_eq!(generated, 248, "generated construction count");
    assert_eq!(transplanted, 44, "transplanted construction count");
    assert_eq!(
        unrecorded, 0,
        "rows whose origin no committed receipt establishes"
    );
    assert_eq!(
        generated + transplanted + unrecorded,
        292,
        "the construction census is the prior 278-row population plus the fourteen decision-0042/0043-era admitted rows"
    );

    // The README's structural headline is the *generated* text-structural set.
    // `construction = transplanted:*` rows are never counted there: the measured
    // token class has 118 structural answers, but exactly one of them
    // (`arm.bignum_mul_4_8`, XCII.13) is a disclosed staged-proof port, so the
    // autonomous headline is the measured structural count minus that port.
    // XCII.594's three generated x86 group-moduli closes move it 118 -> 121;
    // XCII.636's generated x86 cmadd close moves it 121 -> 122; XCII.668's
    // two generated x86 demont_p384 closes move it 122 -> 124; XCII.682's
    // XCII.682's
    // three generated x86 deamont reserve2 closes move it 124 -> 127.  The four
    // decision-0042/0043 admitted rows are generated and recorded `structural`:
    // 127 -> 131; the three T11.139.35 admitted rows move it 131 -> 134; the
    // T11.140.1 admitted row x86.bignum_cmul_p384_alt moves it 134 -> 135.
    // The T11.142.5 admitted row x86.bignum_tomont_p384 moves it 135 -> 136.
    // The two T11.145 admitted rows, the T11.146 admitted row, the T11.149
    // admitted row and the T11.151.9 admitted row are generated and recorded
    // `structural`: 136 -> 141.
    // This assertion is what keeps a port from inflating the structural claim.
    assert_eq!(
        structural_generated, 141,
        "generated text-structural answers (the README headline)"
    );
    assert_eq!(
        structural_transplanted,
        vec!["arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT".to_string()],
        "structural-provenance rows whose construction is a transplant"
    );

    // The README must carry the generated headline, not the raw measured class.
    let readme = fs::read_to_string(repo().join("README.md")).expect("README.md");
    assert!(
        readme.contains("141 / 898"),
        "README must state the generated structural headline (141 / 898)"
    );
}
