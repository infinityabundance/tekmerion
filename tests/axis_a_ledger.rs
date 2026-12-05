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
    assert_eq!(ledger_ok.len(), 253, "exactly 253 official_accepted rows");

    // The accepted set is the union of every frozen official-eval receipt, minus
    // the rows the current tree can no longer emit. `superseded` is the only
    // escape from that union: it is pinned to the two `bignum_madd` rows
    // (XCII.81), and every superseded row must still carry an official `OK`
    // verdict, so an accepted row cannot be dropped without a real receipt.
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
    ] {
        for r in csv_rows(receipt) {
            if r.len() == 2 && r[1] == "OK" {
                csv_ok.insert(r[0].clone());
            }
        }
    }
    assert_eq!(
        csv_ok.len(),
        255,
        "the verdict CSVs have 255 OK rows in total"
    );
    let expected_superseded: BTreeSet<String> = [
        "arm.bignum_madd.BIGNUM_MADD_CORRECT",
        "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(
        superseded, expected_superseded,
        "the superseded set is pinned to the two bignum_madd rows"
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
    let accepted = 253.0;
    let failed = 0.0;
    let superseded = 2.0;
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
            "x86.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT",
            "arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT",
            "x86.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT",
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
         (`{{arm,x86}}.bignum_{{shl_small,shr_small}}`; the two `madd` rows are \
         `superseded` and not accepted) — none invokes \
         CSAT/BRIDGE_FINISH in its applied tactic",
    );
    assert_eq!(
        free.len() + assisted,
        253,
        "all 253 accepted rows are labelled"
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
            *counts.entry(provenance.to_string()).or_insert(0) += 1;
            ledger.insert(r[0].as_str(), provenance);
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
    // XCII.55 scan closes and the six XCII.58 madd/small-shift ports (249
    // rows measured against the earlier upstream tree; 247 remained accepted after
    // XCII.81, and XCII.85 adds the arm.bignum_add close, so the audit now covers
    // the 248 currently accepted rows).  The pre-XCII.37
    // line detector
    // counted 143 structural / 27 ported / 1 mixed; the token detector shows
    // that many short formulaic proofs are verbatim token copies that the
    // 15-line threshold could not see, and that a single renamed variable can
    // collapse the contiguous run, so it classifies on ordered-token coverage:
    //   ported    = lcs_coverage >= 0.99
    //   structural = lcs_coverage <  0.88
    //   mixed      = in between (ambiguous, never forced).
    // The historical measured totals are 114 structural / 73 ported / 62 mixed;
    // after XCII.81 the accepted ledger was 114 / 71 / 62.  XCII.85 adds the
    // arm.bignum_add close as structural, so the current accepted ledger is
    // 115 / 71 / 62.  T9.5.1 restores the two superseded madd rows to the audit
    // as historical evidence (an event, not an accepted class), so the audit's
    // `tasks` array is larger than the accepted set.  The
    // classification is no longer hand-maintained: the audit records both the
    // contiguous run and the ordered-token overlap, and the loop below
    // re-derives every class from those measurements.  XCII.66 moved the two
    // generated `shl_small` answers from `ported` (lcs 1.0 on the port bytes) to
    // `mixed` (lcs 0.974832 / 0.975120 on the generated bytes): 76 -> 74 ported,
    // 59 -> 61 mixed; the structural count is unchanged.  XCII.68 re-bound the two
    //   generated `shr_small` answers (arm 0.990299 ported -> 0.987509 mixed; x86
    //   0.987643 -> 0.976723 stays mixed): 74 -> 73 ported, 61 -> 62 mixed; the
    //   structural count is unchanged. XCII.81 moves the two `bignum_madd` rows to
    //   `superseded`, so they no longer carry a provenance class in the ledger:
    //   73 -> 71 ported, structural (114) and mixed (62) unchanged. XCII.85 adds
    //   arm.bignum_add as structural: 114 -> 115 structural, totals 248.  The
    //   two superseded rows remain in the audit array (append-only) but are not
    //   counted here because this test reads only `official_accepted` ledger rows.
    // XCII.89 adds the generic arm.bignum_sub close as mixed (lcs_coverage
    // 0.942679, between the 0.88/0.99 bounds): structural 115, ported 71,
    // mixed 62 -> 63, totals 249.  XCII.96 adds the x86.bignum_add generic close
    // as mixed (lcs_coverage 0.968780): mixed 63 -> 64, totals 250.  XCII.98 adds
    // the x86.bignum_sub generic close as mixed (lcs_coverage 0.970266):
    // mixed 64 -> 65, totals 251.  XCII.100 adds the two Windows x64 generic
    // closes as mixed (lcs_coverage 0.952871 / 0.957343): mixed 65 -> 67,
    // totals 253.
    assert_eq!(counts.get("structural"), Some(&115), "structural count");
    assert_eq!(counts.get("ported"), Some(&71), "ported count");
    assert_eq!(counts.get("mixed"), Some(&67), "mixed count");
    assert_eq!(
        counts.values().sum::<usize>(),
        253,
        "all accepted rows counted"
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
    // it retains the two XCII.81 `superseded` rows that an earlier cycle deleted,
    // and the current state is derived as `historical evidence + events`.  The
    // only tolerated extra rows are the tasks the supersession event file names;
    // a superseded task may never be counted as accepted.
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
    assert_eq!(
        superseded.len(),
        2,
        "the two bignum_madd rows are superseded"
    );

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
    assert_eq!(
        event_tasks, superseded,
        "the supersession event file must name exactly the superseded rows"
    );
    assert!(
        event_tasks.is_disjoint(&accepted_ids),
        "a superseded task may never also be counted as accepted"
    );

    let audit_ids: BTreeSet<String> = audited.keys().cloned().collect();
    let expected_audit: BTreeSet<String> = accepted_ids.union(&event_tasks).cloned().collect();
    assert_eq!(
        audit_ids, expected_audit,
        "the audit's historical rows must be exactly the accepted set plus the recorded supersession events"
    );

    let audited_accepted: BTreeMap<String, String> = audited
        .iter()
        .filter(|(task, _)| !superseded.contains(*task))
        .map(|(task, provenance)| (task.clone(), provenance.clone()))
        .collect();
    let ledger_owned: BTreeMap<String, String> = ledger
        .iter()
        .map(|(task, provenance)| (task.to_string(), provenance.to_string()))
        .collect();
    assert_eq!(
        ledger_owned, audited_accepted,
        "ledger provenance must equal the XCII.22 audit for every accepted row"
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
    assert_eq!(generated, 209, "generated construction count");
    assert_eq!(transplanted, 44, "transplanted construction count");
    assert_eq!(
        unrecorded, 0,
        "rows whose origin no committed receipt establishes"
    );

    // The README's structural headline is the *generated* text-structural set.
    // `construction = transplanted:*` rows are never counted there: the measured
    // token class has 115 structural answers, but exactly one of them
    // (`arm.bignum_mul_4_8`, XCII.13) is a disclosed staged-proof port, so the
    // autonomous headline is 114.  This assertion is what keeps a port from
    // inflating the structural claim.
    assert_eq!(
        structural_generated, 114,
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
        readme.contains("114 / 898"),
        "README must state the generated structural headline (114 / 898)"
    );
}
