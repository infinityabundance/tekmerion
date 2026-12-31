//! Tests for the Slice D Rust ports of the remaining receipt scripts:
//! `curve_check`, `instrument`, `inline_answer`, `sealed_court`, and the
//! `dropin sweep` driver.
//!
//! The rule-level tests use synthetic inputs and need nothing outside the
//! repository. The differential tests compare against artefacts recorded from
//! the Python originals; the `inline_answer` one skips cleanly when the pinned
//! `.bench` sources are absent.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::inline_answer;
use tekmerion::tools::instrument;
use tekmerion::tools::json;
use tekmerion::tools::sealed_court;
use tekmerion::tools::{curve_check, dropin};

/// sha256 of `tools/bridge.ml` when the recorded goldens were captured.
///
/// A mismatch is a **failure**, not a skip: the goldens below were measured
/// against this exact text, and silently passing while comparing nothing is the
/// defect XVI.A2 removed. Re-record deliberately and update both the digest and
/// the goldens in the same commit, stating why the library moved.
///
/// Boundaries so far: `ca300bd2…` (recorded with the Python-era goldens),
/// `0a135381…` (after IX.69 slicing and IX.70's opt-in algebraic route),
/// `deafeb4d…` (after XVI.D's failure taxonomy), `ace0b868…` (after XVII.A5's
/// mathematical-failure allow-list), `c4b52cc7…` (after XIX.A's interval-sum
/// fix), `65ced317…` (after XIX.C1's weighted-sum aggregate: the chain/weight
/// builder, the negated-literal linear parser, and the aggregate-band fact),
/// `070ed5b4…` (after IX.83's generalisation: the top-bit mask split, the
/// zero-test/OR fold, the x86 `bit` bound, the shared sub/neg entry points,
/// and the non-chain-equality close set), `6c5bc534…` (after XXIII.B1's
/// per-carrier aggregate premise fast path (bridge.ml)), `895a5105…` (after
/// XXIII.B1's per-carrier aggregate premise fast path with `bridge_lf_vars`
/// returning a term list and the band/finish proof shapes restored to the IX.89
/// `a37b4f1c…` (after XXIII.B3's direct-bound slim close: the oracle
/// close first tries the antecedent set without the `bridge_is_direct_bound`
/// members, then falls back to the exact full-set close), `c59985e5…` (after
/// XXIII.G's propositional-refutation fast path: the oracle close first tries
/// to close a branch from an antecedent conjunction `P` and its AC-equivalent
/// negation `~Q`, then falls back to the slim and full closes unchanged),
/// `47eee00a…` (after XXIII.G's range-refutation fast path: the oracle close
/// next tries to refute a branch from `&0 <= &(val x)` and `&(val x) + &k = &0`
/// (or `&(val x) = -- &k`) with numeral `k > 0`, by a hand chain of order rules;
/// detection constructs nothing, so a no-match costs no inferences and falls
/// through to the slim and full closes unchanged), `b9a19268…` (after
/// XXVII.B5's complement and identity fast paths: the propositional matcher now
/// also sees a literal complement `P` / `~P` and a polynomial-AC complement
/// `P` / `~Q` decided by `INT_POLY_CONV`, and a branch whose goal is an exact
/// integer combination of antecedent equations closes from a verified weight
/// certificate instead of an `INT_ARITH` search.  All three are derived-rule
/// only, so the phrase count and the `prove` count are unchanged; the inlined
/// answer text moved because the library text did), `7f686bbd…` (after
/// XXVII.B9's order-antisymmetry refutation and mask-substitution identity
/// search: a branch carrying both `a <= b` and `b < a` (also when a condition
/// arrives negated) is refuted by `INT_LET_ANTISYM`/`INT_LT_ANTISYM` in a
/// handful of derived-rule inferences, and the linear-certificate greedy gains
/// a bounded backtracking search that accepts a step which moves support from a
/// masked atom to its raw form.  Both are derived-rule only; `prove` count and
/// phrase count are unchanged, the inlined answer text moved.  `cae44c88…` is
/// the lazy-negation/reordered final form (literal before order, so `neg`'s
/// literal branches keep their 15-inference route).  `2182ef78…` (after
/// XXVII.B11's sparse Farkas refutation: the oracle close detects a
/// non-negative integer combination of at most three relational facts whose
/// `&(val ..) >= &0` cancellation leaves a negative constant, and proves `F` by
/// hand with `INT_LE_MUL`/`INT_LE_ADD` plus one `INT_RING` identity.  Detection
/// is pure linear-form arithmetic, so a no-match spends no inference; the two
/// new `prove` calls (the ring identity and the ground `&c < &0`) move the
/// statement count 92 -> 94).  `a1b9a1e0…` (after XXVIII.C5's pre-split
/// aggregate-fact hoist: `bridge_aggregate_carriers` and
/// `BRIDGE_HOIST_AGG_FACTS_TAC` derive the branch-independent aggregate fact
/// once per pre-split goal and assume it, and `bridge_aggregate_facts` reuses a
/// matching antecedent instead of re-proving it; the per-branch proof is still
/// the fallback and is unchanged when the hoist does not fire).
/// `00ff20c5…` (after XXIX.B's generic carry-bound certificate: the aggregate's
/// top carry is decided from the aggregate(s), the interval bounds already in
/// scope and the weighted modulus bound, by exact `Num` arithmetic first and a
/// kernel-checked `INT_ARITH` over only the premises that bound used; the old
/// band/fact provers remain the unchanged fallback).
/// `576316b6…` (after XXX.A's bound-arithmetic fixes: `bridge_cert_join_lo`
/// takes the maximum lower bound, `bridge_cert_bound` rounds a rational
/// division to the exact integer endpoint, and `bridge_cert_hi` tightens a
/// strict bound with `ceil(q)-1`/`floor(q)` on an integer-valued form instead
/// of a blanket `-1`.  The numeric core is now a standalone block
/// (`BRIDGE_CERT_STANDALONE`) so it can be tested outside HOL Light.)
/// `9f003c54…` (after XXX.C's entry hoist: `BRIDGE_FINISH_KEEP_ALG_TAC` runs the
/// assumption-to-integer conversion and `BRIDGE_HOIST_AGG_FACTS_TAC` above its
/// written-value split, and `bridge_oracle_facts` reuses an assumed
/// `v = &0`/`v = &1` fact instead of re-proving it by relaxation.  No new
/// `prove` call and no new top-level phrase: the library text moved, the
/// statement/phrase counts did not.)
/// `a901ea4c…` (after XXX.D's canonical-row replay: the carry certificate's
/// aggregate combination is normalised into a cached carrier kit and each fire
/// bounds the target by scaling and adding the literal-bound/relational
/// theorems, with the IX.99 `INT_ARITH` route as the unchanged fallback.  Adds
/// twenty top-level `let` phrases, no new axiom; the emitted tactics change only
/// in `bridge_carry_certificate`.)
/// `a14b1ff0…` (after XXVIII.D's zero-selector canonicalisation:
/// `BRIDGE_CANON_ZERO_SELECT_TAC` runs at the head of
/// `BRIDGE_FINISH_KEEP_ALG_TAC` -- before the first conditional split and before
/// arithmetic normalisation -- and rewrites the machine's
/// `val (word_sub V (word 0)) = 0` select condition to the per-limb zero test
/// (`VAL_EQ_0`, `WORD_SUB_EQ_0`, `WORD_OR_EQ_0`, the join fold, `CONJ_ACI`), so
/// `INT_VAL_WORD_SUB_CASES` never exposes the impossible `V + 2^64 = 0` branch.
/// Additive: nine top-level phrases, no new `prove`, no new axiom; a goal with
/// no zero selector is left untouched.)
/// `839c3472…` (after XXXIII.1.4/XXXIII.2.1's straight-line restriction and
/// full-context cache validation: `TEKMERION_IS_CONTROL_FLOW` disables the
/// liveness filter on non-straight-line code, and the aggregate cache is reused
/// only when every carried hypothesis is present in the current proof context.
/// Additive: one new top-level `let` phrase, no new `prove`.)
/// `b6f96d17…` (after XXXVII's direct-residue close: ten top-level phrases
/// appended at the end of `tools/bridge.ml` -- the digit-sum parser, the
/// borrow/correction readers, the residue planner and
/// `BRIDGE_SUB_RESIDUE_ALG_TAC`.  Additive: no existing tactic changed, no new
/// `prove` (the mask equality is an `EQT_ELIM` of `NUM_REDUCE_CONV`), so the
/// curve_check statement count and hits are unchanged.)
/// `7b514cf8…` (after LV's folded additive residue close: section 11 appends
/// the additive analogue -- six `prove` lemmas (`VAL_WORD_EQ_64`,
/// `ADD_ACC_NUM_CONST_W`, `ADD_ACC_NUM_CONST_W0`, `ADD_ACC_BIT_WORD`,
/// `ADD_TOP_FLAG_NONE`, `ADD_RESIDUE_FOLD`) and the recognition/plan code --
/// and turns `BRIDGE_ADD_REF_ALG_TAC` into the residue close with the aggregate
/// algebra close as its fallback.  Additive: no other task's emitted tactic
/// changed.)
/// `a24ac4c6…` (after T11.126.14's bridge cache retention fix: the three
/// process-global memo tables (`bridge_aggregate_cache`,
/// `bridge_aggregate_context`, `bridge_cert_carrier_cache`) are now bounded
/// at 64 entries where they grow, the aggregate context is consumed and
/// cleared on every `bridge_aggregates` call, and the public algebraic entry
/// points plus `BRIDGE_FINISH_KEEP_ALG_TAC` wrap their tactic in
/// `bridge_attempt_tac` to clear all three on entry and on normal or exception
/// exit.  Five new top-level phrases; no new `prove` and no change to proof
/// semantics; the library text and every inlined answer text moved.
/// `d361e6a4…` (after T11.139.29's domain-specific certificate substitution:
/// the unguarded runtime `INT_ARITH_TAC` closures in `bridge_prove_from`,
/// `bridge_try_value`, `bridge_carry_certificate`, the aggregate band/fact
/// provers and `BRIDGE_ORACLE_TAC` are replaced by the exact rational
/// Farkas + bounded Chvatal-Gomory linear-certificate replay `blc_prove_imps`,
/// which falls back to the guarded `INT_ARITH_TAC` only at up to 8
/// assumptions and fails closed above that.  The new standalone block adds
/// two fixed kernel lemmas and thirty-one top-level phrases; the library text
/// and every inlined answer text moved.
/// `b3f01a77…` (after T11.141.1's mathematically equivalent zero-skipping in the
/// three exact simplex bridges: in `tools/bridge.ml` the dense row update inside
/// `blc_cert_lp_feasible` leaves an exact-zero pivot-row entry unchanged and
/// iterates only the nonzero columns collected from the normalised pivot row;
/// pivot selection, tie-breaking, the Bland transition, iteration limit,
/// objective construction and every failure message are unchanged.  No
/// top-level phrase and no `prove` call was added, so the curve_check statement
/// count stays 120 with 0 hits and the instrumented phrase count stays 384; the
/// library text and line numbers moved, and every inlined answer text moved.
/// `c5724d0e…` (after T11.143.1's redundant second exact LP solve removal and
/// gated LP timing instrumentation: `blc_cert_nonneg` refuses a failed search
/// with no Chvatal-Gomory cuts before the second identical LP solve, the LP
/// timing accumulation is exception-safe, and a default-off `TEKMERION_BLC_STATS`
/// counter block (seven top-level phrases) is added inside
/// `BRIDGE_LC_STANDALONE`; no proof behavior changes, the library text and every
/// inlined answer text moved).
const BRIDGE_DIGEST: &str = "c5724d0eb1e2ae737bddc0d75e2f8f6c3f6f4a175aa84f52528939cf8ecddf8e";

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn bridge_source() -> Option<String> {
    let path = manifest_dir().join("tools/bridge.ml");
    let src = fs::read_to_string(&path).ok()?;
    let got = sha256(src.as_bytes());
    assert_eq!(
        got, BRIDGE_DIGEST,
        "tools/bridge.ml moved away from the digest the goldens were recorded at.\n\
         Re-record the goldens deliberately and update BRIDGE_DIGEST in the same commit,\n\
         stating in the receipt why the library changed (see TODO.md XVI.A2)."
    );
    Some(src)
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tek-receipt-{}-{}", std::process::id(), tag));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

// ---------------------------------------------------------------------------
// curve_check
// ---------------------------------------------------------------------------

#[test]
fn curve_check_strips_comments_before_reporting() {
    let clean = "(* p_256 and 123456 live only in a comment *)\n\
                 let T = prove (`!x. x + 0 = x`, REWRITE_TAC[]);;\n";
    let (text, statements, hits) = curve_check::check_text(clean);
    assert_eq!(statements, 1);
    assert_eq!(hits, 0, "{text}");
    assert!(text.contains("line 2: CLEAN"), "{text}");
    assert!(text.contains("statements=1 hits=0"), "{text}");

    let hidden = "(* outer (* inner *) still p_384 *) let T = prove (`!x. x = x`, T);;";
    assert_eq!(
        curve_check::strip_comments(hidden),
        " let T = prove (`!x. x = x`, T);;"
    );
}

#[test]
fn curve_check_hit_changes_the_exit_code() {
    let dir = scratch("curve-exit");
    let clean = dir.join("clean.ml");
    fs::write(
        &clean,
        "(* 99999 *)\nlet T = prove (`!x. x = x`, REWRITE_TAC[]);;\n",
    )
    .unwrap();
    let hit = dir.join("hit.ml");
    fs::write(
        &hit,
        "let T = prove (`!x. x MOD p_256 = x`, REWRITE_TAC[]);;\n",
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_curve_check");
    let ok = std::process::Command::new(bin)
        .arg(&clean)
        .output()
        .unwrap();
    assert!(ok.status.success(), "clean file should exit 0");
    let bad = std::process::Command::new(bin).arg(&hit).output().unwrap();
    assert_eq!(bad.status.code(), Some(1), "a hit should exit 1");
    assert!(String::from_utf8_lossy(&bad.stdout).contains("HIT curve:p_256"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn curve_check_reproduces_the_recorded_report() {
    let Some(src) = bridge_source() else {
        return;
    };
    let (text, statements, hits) = curve_check::check_text(&src);
    // 76 after IX.77.  IX.78 added five `prove` calls (81) and, in the same
    // commit, the quotation `` `(*):int->int->int` `` which the scanner read as
    // a block-comment opener; it then deleted the rest of the file and the
    // count was silently pinned to 33.  XIX.B4 fixes the scanner (quotations
    // and strings are opaque), so the honest count is 81 again.  XIX.C1's
    // aggregate block adds five `prove` calls: 81 -> 86, hits still 0.
    // XXIII.B3's direct-bound slim close adds one `prove` call (the slim
    // attempt; the full-set close below it is the fallback and was already
    // there): 91 -> 92, hits still 0.  (The library's `prove` word-boundary
    // occurrences go 95 -> 96.)  XXIII.G's propositional-refutation fast path
    // adds no `prove` call (it uses only derived rules), so the count stays at
    // 92; only the recorded line numbers shift.  XXIII.G's range-refutation
    // fast path is likewise derived-rule only (no `prove`), so the count is
    // still 92; its inserted lines shift the recorded line numbers again.
    // XXVII.B5's literal and polynomial-AC complement matchers and the
    // linear-identity certificate call no new `prove` either (`INT_POLY_CONV`
    // is a conversion, and the certificate's identity is a `TRANS` of two of
    // its results), so the statement count is still 92 and hits are still 0;
    // only the reported line numbers move.  XXVII.B11's sparse Farkas refutation
    // adds two `prove` calls (the `INT_RING` sum identity and the ground
    // `&c < &0`), so the count is 94 and hits remain 0.  XXVIII.C5 hoists the
    // branch-independent aggregate fact before the conditional split; it adds
    // `bridge_aggregate_carriers` and `BRIDGE_HOIST_AGG_FACTS_TAC` and calls the
    // existing bound helpers, so the `prove` count is still 94 and hits 0; only
    // the reported line numbers move.  XXIX.B's carry-bound certificate adds one
    // XXIX.B's carry-bound certificate adds one
    // `prove` call (the certificate's small `INT_ARITH`), so the count is 95 and
    // hits remain 0.  XXX.D's canonical-row replay adds five `prove` calls (the
    // two cached ring identities, the top-level canonical bridge, and the two
    // ground numeral comparisons), so the count is 100 and hits remain 0.
    // XXXIX's two-sided borrow certificate adds two `prove` calls (the
    // bignum/digit-sum identity and the limb-count equality), so the count is
    // 102 and hits remain 0.
    // XXXV.5's explicit `LEVER` events add no `prove`, so the statement count
    // is still 102 and hits remain 0; only the reported line numbers move.
    // LV's folded additive residue close adds sixteen `prove` calls: six lemma
    // `prove`s in the new section 11 and ten plan-time `prove`s (the constant-limb
    // bounds, the digit-sum connections, the correction-sum evaluation, the two
    // `BIGNUM_BOUND` length facts, the selector equation and the base offset),
    // so 102 -> 118; hits remain 0 (no curve name and no 5+ digit numeral).
    // T11.139.29's certificate substitution adds two fixed kernel lemma
    // `prove`s (`BLC_NOT_NEG_GE`, `BLC_INT_LT_SUC_LE`), so 118 -> 120; hits
    // remain 0.  T11.141.1's zero-skipping rewrites the dense row update inside
    // `blc_cert_lp_feasible` without adding a `prove`, so the count stays 120
    // and hits remain 0; only the reported line numbers moved.
    assert_eq!(statements, 120);
    assert_eq!(hits, 0);
    let expected =
        fs::read_to_string(manifest_dir().join("tests/fixtures/curve_check_bridge.txt")).unwrap();
    assert_eq!(text, expected, "curve_check report differs");
}

// ---------------------------------------------------------------------------
// instrument
// ---------------------------------------------------------------------------

#[test]
fn instrument_wraps_a_three_phrase_fixture() {
    let src = "let a = 1;;\n\nlet rec b = 2;;\nprint_string \"x\";;\n";
    let (out, phrases) = instrument::instrument_text(src, "sample.ml");
    assert_eq!(phrases, 3);
    assert!(out.contains("let a =\n  bridge_check \"a\" (fun () -> (\nlet a = 1\n   in a));;\n"));
    assert!(
        out.contains("let b =\n  bridge_check \"b\" (fun () -> (\n\nlet rec b = 2\n   in b));;\n")
    );
    assert!(out.ends_with("print_string \"x\";;\n"));
    // The header records the digest of the source, not of the output.
    assert!(out.contains(&format!("sha256(source) = {}", sha256(src.as_bytes()))));
}

#[test]
fn instrument_reproduces_the_recorded_output() {
    let Some(src) = bridge_source() else {
        return;
    };
    let (out, phrases) = instrument::instrument_text(&src, "tools/bridge.ml");
    // Boundaries: 119 (Python-era) -> 127 (IX.69 slicing) -> 154 (IX.70 adds
    // the opt-in algebraic close, BRIDGE_ALGEBRA_TAC and its helpers) -> 157
    // (XVI.D adds bridge_failure_class, bridge_fallback_count and
    // bridge_slice_retry) -> 160 (XVII.A5 adds bridge_failure_has_prefix,
    // bridge_failure_contains and bridge_math_failure_shape, the allow-list)
    // -> 217 (IX.78 adds the oracle close) -> 221 (XIX.A adds the four sum
    // bound helpers) -> 232 (XIX.C1 adds the aggregate builder, its chain and
    // -> 232 (XIX.C1 adds the aggregate builder, its chain and
    // weight helpers, the linear-combination proof and the aggregate-band fact).
    // 249 after XXIII.B1's per-carrier aggregate premise fast path in
    // `bridge_aggregate_facts` (the phrase count is unchanged; only the body of
    // the two fact provers moved).  Still 249 after XXIII.B3's direct-bound
    // slim close, which adds phrases inside the existing `BRIDGE_ORACLE_TAC`
    // phrase.  Still 249 after XXIII.G's propositional-refutation fast path,
    // which adds local `let ... in` bindings inside the same phrase (no new
    // `;;`).  Still 249 after XXIII.G's range-refutation fast path, which adds
    // only local `let` bindings and derived rules in that same phrase.
    // XXIII.G range boundary. The propositional-path digest was
    //   ec2c6c32d7f2f6e2a43904074f364c0254291b12d6ca6a8585bc3e37d479a97d
    // The first range-path draft digest was
    //   eada667fd90522825a62d90a154781396eb9239ac0d5e6f90141e9c49d5cabb0
    // (before the hand proof was completed; kept only as a boundary).
    // XXVII.B5 boundary.  The XXIII.G range-path digest was
    //   e3370c08e02a0f41a600b2f9351541aed36a612c5076859db0b7b44e5931ab90
    // The literal/AC-complement and linear-certificate fast paths add only
    // local `let ... in` bindings inside `BRIDGE_ORACLE_TAC` (no new `;;`
    // phrase), so the phrase count is still 249.
    // XXVII.B9 boundary.  The XXVII.B5 digest was
    //   25b47f58b76f85857447c69da011efe402c45a1be845f76bca26af615f65a6be
    // The order-antisymmetry refutation and the mask-substitution search are
    // likewise locals inside the existing `BRIDGE_ORACLE_TAC` phrase.
    // XXVII.B11 adds ten top-level helper phrases for the sparse Farkas
    // refutation (the shape parser, the positive-term builders, the scaling and
    // addition rules, and the non-negativity rule), so 249 -> 260 and the output
    // digest moved to `f95a579c...`.
    // XXVIII.C5 adds two top-level phrases (`bridge_aggregate_carriers` and
    // `BRIDGE_HOIST_AGG_FACTS_TAC`), so 260 -> 262 and the output digest moved to
    // `dc218bd4...`.  XXIX.B's carry-bound certificate adds fourteen top-level
    // phrases (the bound reader, the interval table, the recursive relational
    // bound, the exact elimination, the shape derivation and the certificate),
    // 262 -> 276 and the output digest moved `dc218bd4...` -> `0163d207...`.
    // XXX.A's bound-arithmetic fixes add three top-level phrases (the exact
    // endpoint core, the integer-form test and the endpoint tightening), so
    // 276 -> 279 and the output digest moved `0163d207...` -> `19fb6f94...`.
    // XXX.C moves text inside existing phrases (the entry hoist and the oracle
    // reuse add no `;;`), so the phrase count stays 279 and the output digest
    // moved to `280c60a8...`.  XXX.D's canonical-row replay adds twenty
    // top-level phrases, so 279 -> 299 and the output digest moved.
    // XXVIII.D's zero-selector canonicalisation adds nine more (the word-zero
    // test, the deep join fold, the zero-sub selector test, the shape
    // test/nominator, the conversion, its rule wrapper and the tactic), so
    // 299 -> 308 and the output digest moved.
    // XXXIII.2.1 adds one top-level `let` phrase (`bridge_aggregate_context`),
    // so 309 -> 310 and the output digest moved.
    // XXXVII appends ten top-level phrases (the direct-residue close), so
    // 310 -> 320 and the output digest moved again.
    // XXXIX's two-sided borrow certificate adds four top-level phrases
    // (`bridge_borrow_flat_words`, `bridge_borrow_same_words`,
    // `bridge_borrow_connect` and `BRIDGE_BORROW_FLAG_TAC`), so 320 -> 324 and
    // the output digest moved again.
    // XXXV.5's explicit `LEVER` events live inside existing phrases, so the
    // count stays 324; the output digest moved `c32d5718...` -> `5c843ac0...`.
    // LV's folded additive residue close appends twenty-two top-level phrases
    // (section 11: six lemmas, three patterns, the matchers, the telescope
    // helpers, the plan, the dispatcher and the two entry points) and renames
    // the old algebra body to `bridge_add_ref_alg_close`, so 324 -> 346 and the
    // output digest moved.
    // LXXIII: the seeded close moved to tools/bridge_seeded.ml, so the
    // inlined bridge.ml is byte-identical to the pre-LXXI one.
    // T11.126.14's bounded attempt-scoped bridge caches add five top-level
    // phrases (`bridge_cache_limit`, `bridge_cache_bounded_cons`,
    // `bridge_clear_attempt_caches`, `bridge_attempt_depth`,
    // `bridge_attempt_tac`) and wrap the existing entry points, so 346 -> 351
    // and wraps the existing entry points, so 346 -> 351
    // and the instrumented-output digest moved.
    // T11.139.29's exact linear-certificate block adds thirty-three top-level
    // phrases (the certificate calculus, the parser, the LP/CG engine and the
    // guarded `blc_prove_imps`), so 351 -> 384 and the digest moved.
    // T11.141.1's zero-skipping is a body rewrite inside `blc_cert_lp_feasible`
    // (no new top-level phrase), so the phrase count stays 384 and only the
    // instrumented-output digest moved.
    // T11.143.1's gated LP timing instrumentation adds seven top-level phrases
    // (`blc_stat_enabled`, the four counters, `blc_stat_reset` and
    // `blc_stat_add_elapsed`), so 384 -> 391 and the instrumented-output digest
    // moved.
    assert_eq!(phrases, 391);
    assert_eq!(
        sha256(out.as_bytes()),
        "7affd29272ec864a027f9fb26a03346591c53820a6ff28c8fb826a4c1610c788"
    );
}

// ---------------------------------------------------------------------------
// inline_answer
// ---------------------------------------------------------------------------

#[test]
fn inline_answer_splits_phrases_and_skips_directives() {
    let src = "#use \"x\";;\nneeds \"base.ml\";;\nloadt \"y.ml\";;\n\
               let a = 1;;\n\nlet b = 2;;\nneedsome = 3;;\n";
    assert_eq!(
        inline_answer::phrases_from(src),
        vec![
            "let a = 1".to_string(),
            "let b = 2".to_string(),
            "needsome = 3".to_string(),
        ]
    );
}

#[test]
fn inline_answer_reproduces_all_four_recorded_digests() {
    let repo = manifest_dir();
    if !repo.join(".bench/hol-light/Cadical/dimacs.ml").is_file() {
        eprintln!("skipping: .bench sources are absent");
        return;
    }
    let parts = inline_answer::collect(&repo).unwrap();
    // 155 before IX.63; the trimmer adds five `let` phrases to csat_lib.ml.
    // 160 after IX.63; the IX.65 phase markers add three more `let` phrases.
    // 163 after IX.65; IX.69 adds eight `let` phrases to bridge.ml (the slice,
    // its diagnostics, and the S3 controls). 171 after IX.69; IX.70 adds
    // twenty-seven `let`/`let rec` phrases (the algebraic close, its
    // normalisation, the integrality split, the bounds, and the entry point).
    // 198 after IX.70; XVI.D adds three (bridge_failure_class,
    // bridge_fallback_count, bridge_slice_retry); XVII.A5 adds three
    // (bridge_failure_has_prefix, bridge_failure_contains and
    // bridge_math_failure_shape); XIX.A adds four to bridge.ml
    // (bridge_bound_add_lo, bridge_bound_add_hi, bridge_bound_contrib and
    // bridge_bounds_of_terms): 261 -> 265.  XIX.C1 adds eleven `let` phrases to
    // bridge.ml (the aggregate builder, its chain/weight helpers, the
    // linear-combination proof, and the aggregate-band fact): 265 -> 276.
    // XXVII.B11 boundary.  The ten new top-level helper phrases in bridge.ml
    // take the inlined count 293 -> 304; every answer carries the new text.
    // XXVIII.C5 adds the carrier helper and the hoist tactic: 304 -> 306.
    // XXIX.B adds fourteen top-level `let` phrases to bridge.ml (the carry-bound
    // certificate and its interval/shape/elimination helpers): 306 -> 320.
    // XXX.A adds three top-level `let` phrases to bridge.ml (the exact endpoint
    // core, the integer-form test and the endpoint tightening): 320 -> 323.
    // XXX.D adds twenty top-level `let` phrases (the canonical-row replay:
    // literal-bound table and leaf, carrier kit and equation assembly, the
    // relation/step search, and the combination theorem): 323 -> 343.
    // XXVIII.D's zero-selector canonicalisation adds nine: 343 -> 352.
    // XXXIII.2.1 adds one top-level `let` phrase (`bridge_aggregate_context`):
    // 353 -> 354.
    // XXXVII appends ten top-level phrases to bridge.ml (the residue close),
    // so the inlined part count is 354 -> 364 and each digest moved.
    // XXXIX adds four top-level phrases to bridge.ml (the two-sided borrow
    // certificate and its three helpers), so 364 -> 368 and each digest moved.
    // XXXV.5 boundary. The XXXIX digests are retired: the explicit `LEVER`
    // events move every inlined answer; the part count stays 368.
    // LV boundary. The folded additive residue close appends twenty-two
    // top-level phrases to bridge.ml, so the inlined part count is 368 -> 390
    // and each digest moved.
    // LXXI boundary. The seeded (biased) additive residue close appends
    // thirty-seven top-level phrases to bridge.ml (the certificate, the borrow
    // identity, the top-limb test, the seeded matcher and the entry point), so
    // the inlined part count is 390 -> 427 and each digest moved.
    // LXXIII boundary. The seeded close moved to `tools/bridge_seeded.ml` and
    // is inlined only into an answer that calls its entry point, so the
    // inlined `bridge.ml` is byte-identical to the pre-LXXI one again: 427 ->
    // 390 and every digest returned to its pre-LXXI value.
    // T11.126.14 boundary. The bounded attempt-scoped bridge-cache fix adds
    // five top-level phrases to bridge.ml, so the inlined part count is
    // 390 -> 395 and every inlined answer digest moved; the emitted tactics
    // and proof semantics are unchanged.
    // T11.139.29 boundary. The exact rational/Farkas + Chvatal-Gomory
    // certificate block adds thirty-three top-level phrases to bridge.ml, so
    // the inlined part count is 395 -> 428 and every inlined answer digest
    // moved; the emitted tactics changed only at the replaced closures.
    // T11.141.1's zero-skipping adds no top-level phrase to bridge.ml (it is a
    // body rewrite inside `blc_cert_lp_feasible`), so the part count stays 428
    // and every inlined answer digest moved because the library text moved.
    // T11.143.1's gated LP timing instrumentation adds seven top-level phrases
    // (`blc_stat_enabled`, the four counters, `blc_stat_reset` and
    // `blc_stat_add_elapsed`), so the part count is 428 -> 435 and every inlined
    // answer digest moved; the emitted tactics are unchanged.
    assert_eq!(parts.len(), 435);
    // IX.63 boundary. These were the Python-era digests and no longer hold:
    //   add-ref   39fd3d64c65063410c02f0a879d505632b4d82042ac3a64f26c137426e23264f
    //   sub       b36a7fd0274396d72bdbe87f6cd8810888ad308bfe415e952f9bfed015c9e176
    //   neg       b5a674d51aeb621f11611200a7e47451b4d6ada2e434728bf60e6eb49143cb6e
    //   add-p384  83d90067847d411d3eee7fb7b6ca6b532d790ab262341e6ba5d248d54db15044
    // tools/csat_lib.ml gained the backward-closure LRAT trim, so the inlined
    // answer text changed. Byte identity with the Python originals is retired
    // as of IX.63.
    //
    // IX.65 boundary. The IX.63 digests were:
    //   add-ref   9e869067312631a3d43c869d6d031209e7a01e793557b25dfe5f6e76233b93c7
    //   sub       4b387ca42073cfbd25c40817b2bcb071da874fbadd1dc7b7454f6cfc33298736
    //   neg       3c57f6e67d72a6b03b3d53213a82a2dabea12afe7cb107292c58fdf8a8127c9d
    //   add-p384  7893ac4a7a2b7245b9661c3932f56def5f6c7cd19ba5b10bf397a11cc5b7ae48
    // `tools/csat_lib.ml` gained the guarded `csat_mark` phrases (IX.65). The
    // tactics are unchanged (the marker block is a no-op unless a measurement
    // answer sets `csat_mark_enabled`), so the change is the appended library
    // text only. The IX.63 values stay here as the boundary, not an assertion.
    // IX.69 boundary. The IX.65 digests were:
    //   add-ref   ce830bce4eea32d0e6e20b25d17bcc2003f39eda44b3fefc45eeebbded7f17f0
    //   sub       0f6d299d9ff7ccd0d3183a7866e6aab2d74ccbf65507cffaa6f5963aca8884c6
    //   neg       a22340aad872514a0cb869982ec8fcc817d5297091481b6d06b74c49f10cace0
    //   add-p384  0de579654cb3e618cd25a80cc7f2cab3a7109967570928c1ed6f8fefaac105ed
    // `tools/bridge.ml` gained the hypothesis-cone slice (XV.B); every inlined
    // answer carries the new library text, exactly as the IX.63 trimmer and the
    // IX.65 markers did. The tactics are unchanged, so the change is the
    // appended library text only.
    // IX.70 boundary. The IX.69 digests were:
    //   add-ref   c0bf89af740d442826a17c0ac8a9b1db04db69333c5a490535203921447fd183
    //   sub       84c13e28b9e944a74ca444b25b9f84b6735d928d631b73784c2321b3c955f894
    //   neg       38792791e9bab492c4644e9d3f29fca3751255a949fc652fa9832a1f483fc884
    //   add-p384  37095cc23aed03d1b19414f7af79c1cbf43604741849d68e417811234d181f5c
    // `tools/bridge.ml` gained the (opt-in, and for now non-closing) algebraic
    // close (IX.70) and the `full` slice control; the shipped tactics are still
    // the SAT ones, so again the change is the appended library text only.
    // XVI.D boundary. The IX.70 digests were:
    //   add-ref   c8b1ca265e8d96bb750726118f7bd5acec2658a1cbcf420a2b06ace512bc9660
    //   sub       18ace53d924feb26a18babd18208a277399cfccd34d060234289742cf2d13e86
    //   neg       30a98a1e679c772390c56883e1f54a5f16edad69233bcbe79237571952abdece
    //   add-p384  1cffe2f64f58d702a416b3326392f81baf3b3194450ed0b6020f09ffb014feb4
    // `tools/bridge.ml` gained the XVI.D failure taxonomy (the classifier, the
    // tested fallback counter, and the retry policy). The shipped SAT tactics
    // are unchanged; the fallback now runs only for a mathematical failure and
    // resource exhaustion is re-raised, so the change is the appended library
    // text plus the rewritten fallback block.
    // XVII.A5 boundary. The XVI.D digests were:
    //   add-ref   8090b1a9f9de4a1a42cfee4d54072c013b64d1a48e4ea02847ecb4d06fea1df7
    //   sub       d2b93b6dab4a1a39ce5b6b549d24ded367234af5b66d547799ab7d76b3bf8d4d
    //   neg       93c457d6de3e754fe822d76b32e02d41edabfdedd99e84060bc716565d75476c
    //   add-p384  3d9547195cb84b7701d313a3953fa195926c604bb7588c5577a3aecb1a66aed6
    // `tools/bridge.ml` gained the XVII.A5 allow-list (bridge_failure_has_prefix,
    // bridge_failure_contains, bridge_math_failure_shape) and the classifier now
    // sends an unrecognised Failure to `internal` instead of `Mathematical`.
    // The shipped SAT tactics are unchanged; only the appended library text and
    // the classifier body moved.
    //
    // XIX.A boundary.  The XVII.A5 digests were:
    //   add-ref   c26c0080c3db52e5f62ba0aa4175d74ef461d50f4de9e575f5daa5923925f1f7
    //   sub       f600e09a4dd9be44cc935ce1386e4613436816cd403a73aba89a746514d01546
    //   neg       821f71d16ad4c8b0620804f5451ffd188a9a5671ed94bf60215f2ecdc8add5ac
    //   add-p384  91083c8163cca271005806aea20d9a7147adbbf247db33f39c93994412a3c640
    // `tools/bridge.ml` gained the four sum-bound helpers (XIX.A), so every
    // inlined answer carries new library text.  The SAT tactics are unchanged.
    // XXIII.B1 boundary. The XIX.C1 digests were:
    //   add-ref   55920f3e4b9cc42d075c22be8d3ad156c20dd2ff191e7d49882a357c8984ee2c
    //   sub       78a05032259a798c035adb9a6b8bd5926bb11ade48835456025cbf891048b50c
    //   neg       f67d0350a4f1ebab2af9e1c62e841a71d8d24188c3f91b8268c531b2dfb18cbe
    //   add-p384  a50237816f2236d585ae80e0a467d3f1e7eff927bc2d8118210e55c6072fbc6d
    // XXIII.B1 changed `bridge_aggregate_facts` to try only the aggregate(s) that
    // mention a carrier before falling back to the full list. The library text
    // moved, so every inlined answer moved; the tactics are unchanged.
    // XXIII.B3 boundary. The XXIII.B1 digests were:
    //   add-ref   813e6af7ed2827139b6e1ba714878bd035bf34ad56c7a605f48f91db6480ec3c
    //   sub       9ca6b923b95771c1f8e1b671af6f73b4f20f90c59108f1db8aeb39ddb9ef7409
    //   neg       e2d676a2c22e6222dfcf0180239ccccd73e7275f85058ff9a836538c436ec802
    //   add-p384  788472d9279b48fb27a615a45f0b1b41fa9db7e1ab343df6563d0e053c3a31a8
    // XXIII.B3's direct-bound slim close adds the slim/fallback attempt pair
    // inside `BRIDGE_ORACLE_TAC`, so every inlined answer carries the new
    // library text. The phrase count is unchanged (249); the tactics are
    // unchanged.
    // XXIII.G boundary. The XXIII.B3 digests were:
    //   add-ref   b4c7b1f990cf397d360f5da6711fa4e2e0da7c7ed7d81f9a0cbd44da59a4c7db
    //   sub       cd64fbf28cf41ad258fb9424802e2a3df7f0e1d4e41ef768989e0d930956d88d
    //   neg       57e3fb43d6e105bac6e95a221afcf5c0857311f372f3ce1c315398018f2542a3
    //   add-p384  2693d797a0ff8b9497e92f14e828a7b6b27000ad56c661e627f9bc602b8a33a9
    // XXIII.G's propositional-refutation fast path adds a block inside
    // `BRIDGE_ORACLE_TAC`, so every inlined answer carries the new library
    // text. The phrase count is unchanged (293); the tactics are unchanged for
    // a branch whose antecedents hold no propositional contradiction.
    // XXIII.G range boundary. The propositional-path digests were:
    //   add-ref   bc3ff5c510352d957fe77f5f283fb8ae90c51f5bb5e793ffcc459444dde69d5f
    //   sub       8d589eced7935e0685db64a269a90fec0b95080b789c993feb6bb52ac0a33589
    //   neg       222bc7267e8efafd79df87aac285563f369843c6945b53d53c112a2a6992945b
    //   add-p384  ed8397b94a58692856a00a65be9671ad5ae7be6d9d04840e5e2ba7afac3cc10b
    // The range-refutation fast path adds derived-rule-only lines inside
    // `BRIDGE_ORACLE_TAC`; the phrase count is unchanged (293).
    // XXVII.B5 boundary.  The range-path digests were the four above.  The
    // complement and certificate fast paths are locals inside the existing
    // `BRIDGE_ORACLE_TAC` phrase, so the count is still 293 and only the
    // inlined library text moved: every answer now carries the new close code.
    // XXVII.B9 boundary.  The XXVII.B5 digests were the four above.  The
    // order-refutation and mask-substitution search are locals inside that
    // phrase, so the count is still 293.  The values below are the lazy-
    // negation/reordered final form.
    // XXVIII.C5 boundary.  The XXVII.B9 digests are retired: the hoist adds two
    // top-level phrases to bridge.ml, so every inlined answer carries the new
    // library text (the emitted tactics are byte-identical).
    // XXIX.B boundary.  The XXVIII.C5 digests are retired: the carry-bound
    // certificate adds fourteen top-level phrases to bridge.ml, so every
    // inlined answer carries the new library text (the emitted tactics are
    // byte-identical; only `bridge_aggregate_facts` gained a fast path).
    // XXX.A boundary.  The XXIX.B digests are retired: the bound-arithmetic
    // fixes add three top-level phrases (and rewrite two), so every inlined
    // answer carries the new library text; the emitted tactics are unchanged.
    // XXX.C boundary.  The entry hoist and the oracle `aconv` reuse add no
    // top-level phrase (323 stays), but every inlined answer carries the new
    // `BRIDGE_FINISH_KEEP_ALG_TAC` and `bridge_oracle_facts` text.
    // XXX.D boundary.  The XXX.C digests are retired: the canonical-row replay
    // adds twenty top-level phrases (323 -> 343), so every inlined answer
    // carries the new library text; the emitted tactics change only in
    // `bridge_carry_certificate`.
    // XXVIII.D boundary.  The XXX.D digests are retired: the zero-selector
    // canonicalisation adds nine top-level phrases (343 -> 352) and the emitted
    // algebraic tactics gain one step at the head of `BRIDGE_ALGEBRA_TAC` and
    // `BRIDGE_FINISH_KEEP_ALG_TAC`, so every inlined answer carries new library
    // text and the `add-ref`/`sub`/`neg` answer text changes only where that
    // step is emitted.
    // XXXIII.2.1 boundary.  The XXVIII.D digests are retired: the
    // full-context cache validation adds one top-level phrase
    // (`bridge_aggregate_context`) to bridge.ml, so every inlined answer carries
    // the new library text; the emitted tactics are unchanged.
    // XXXVIII.1 boundary.  The XXXIII.2.1 digests were:
    //   add-ref   58974febc08b36cef39137db6fe0d27e698de19d3fbd989c74960945d64f5484
    //   sub       c2cface468714dcfa56e853a95fd632a03b24763a759bc77eab3dc2af295ce88
    //   neg       b4117f6a9511d5b33bc63cabe97b357eb828f714f75d7dc94030aefa87d6be86
    //   add-p384  bffa35c3fc3707c8a4608ad818cfff913bfda5cd819533deebadb86ac5c1db58
    // The portable measurement hooks rewrite the `csat_lib.ml` phase-marker note
    // so the official answer names no `inference_count` (absent from the
    // benchmark HOL Light); the part count stays 368 and the emitted tactics
    // are unchanged.
    // LV boundary.  The folded additive residue close appends twenty-two
    // top-level phrases to bridge.ml, so the part count is 390 and every digest
    // moved; the four tactics are byte-identical.
    // T11.143.1 boundary.  The gated LP timing instrumentation appends seven
    // top-level phrases to bridge.ml (428 -> 435), so every inlined answer digest
    // moved; the emitted tactics are byte-identical.
    for (mode, digest) in [
        (
            "add-ref",
            "75147bb232a270448d47a43e2d05328f70151140b3ad7d29c7739b994fb27af4",
        ),
        (
            "sub",
            "07e73633f201e8e2cac2c5904f7fe19fec69470c8f9587071f5525f5720a1408",
        ),
        (
            "neg",
            "1c670d5d7b0f26802039095a1de5726a6eafc2e2e64c0d021102165abbf00991",
        ),
        (
            "add-p384",
            "3b96abb1064114c8334e9204b20dfe3fce6d5eb4bcd3bd75dba7fdccffe3bf07",
        ),
    ] {
        let body = inline_answer::render(&parts, mode).unwrap();
        let got = sha256(body.as_bytes());
        eprintln!("inline_answer mode {mode}: sha256 {got}");
        assert_eq!(got, digest, "mode {mode} differs: {got}");
    }
}

// ---------------------------------------------------------------------------
// sealed_court
// ---------------------------------------------------------------------------

fn synthetic_problems() -> json::Json {
    let entries: Vec<String> = sealed_court::TASK_IDS
        .iter()
        .enumerate()
        .map(|(i, task)| {
            format!(
                "\"{task}\": {{\"inlined_locations\": [[\"ml_files/t{i}.ml\", {}]]}}",
                i + 1
            )
        })
        .collect();
    json::parse(format!("{{{}}}", entries.join(",")).as_bytes()).unwrap()
}

#[test]
fn sealed_court_reads_linenum_from_the_first_inlined_location() {
    let plan = sealed_court::template_plan(&synthetic_problems()).unwrap();
    assert_eq!(plan.len(), 9);
    assert_eq!(plan[0].rel, "ml_files/t0.ml");
    assert_eq!(plan[0].linenum, 1);
    assert_eq!(plan[8].linenum, 9);
}

#[test]
fn sealed_court_truncates_templates_to_the_prefix() {
    let (prefix, count) = sealed_court::prefix_bytes(b"l1\nl2\nl3\n", 2);
    assert_eq!(count, 2);
    assert_eq!(prefix.as_slice(), b"l1\nl2\n".as_slice());

    // A prefix longer than the file keeps everything, including the final
    // fragment that has no newline.
    let (all, n) = sealed_court::prefix_bytes(b"l1\nl2\nl3", 10);
    assert_eq!(n, 3);
    assert_eq!(all.as_slice(), b"l1\nl2\nl3".as_slice());

    let (none, zero) = sealed_court::prefix_bytes(b"l1\nl2\n", 0);
    assert!(none.is_empty());
    assert_eq!(zero, 0);
}

// ---------------------------------------------------------------------------
// dropin sweep
// ---------------------------------------------------------------------------

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn dropin_sweep_argument_parsing() {
    assert!(dropin::parse_sweep_args(&[]).is_err());
    assert!(dropin::parse_sweep_args(&args(&["--arch", "riscv"])).is_err());
    assert!(dropin::parse_sweep_args(&args(&["--arch", "x86", "--bogus"])).is_err());
    assert!(dropin::parse_sweep_args(&args(&["--arch"])).is_err());
    // Both architectures, and the pair, are now in scope.
    assert_eq!(
        dropin::parse_sweep_args(&args(&["--arch", "arm"]))
            .unwrap()
            .arch,
        "arm"
    );
    assert_eq!(
        dropin::parse_sweep_args(&args(&["--arch", "all"]))
            .unwrap()
            .arch,
        "all"
    );

    let parsed = dropin::parse_sweep_args(&args(&[
        "--arch",
        "x86",
        "--dir",
        "/d",
        "--gen",
        "/g",
        "--hol",
        "/h",
        "--answers",
        "/a",
        "--force",
        "--timeout",
        "120",
        "--dry-run",
    ]))
    .unwrap();
    assert_eq!(parsed.arch, "x86");
    assert_eq!(parsed.dropin, PathBuf::from("/d"));
    assert_eq!(parsed.gen, PathBuf::from("/g"));
    assert_eq!(parsed.hol, PathBuf::from("/h"));
    assert_eq!(parsed.answers, Some(PathBuf::from("/a")));
    assert!(parsed.force);
    assert_eq!(parsed.timeout, 120);
    assert!(parsed.dry_run);
}
