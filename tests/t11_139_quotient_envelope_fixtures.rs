//! T11.139.38 Stage B — fixtures for the generic quotient-envelope and
//! word-and linearisation mechanism in `tools/bridge_cmul.ml`.
//!
//! The kernel proofs and shape recognisers live in the OCaml bridge and are
//! exercised in the real HOL Light kernel by `tests/bridge_cmul_quot_selftest.sh`.
//! This Rust fixture pins the source-level contract:
//!   - the abstract kernel lemmas and their zero-hypothesis statements exist;
//!   - the generic bitwise-and lineariser is shape driven and skips constant
//!     masks;
//!   - the four envelope classes are present and the derived interval is
//!     connected to the machine correction;
//!   - the standalone quotient block contains no modulus, register, atom or
//!     task literals (negative controls).

const BRIDGE: &str = include_str!("../tools/bridge_cmul.ml");

fn quot_block() -> String {
    let start = BRIDGE
        .find("(* BEGIN CMR_QUOT_STANDALONE *)")
        .expect("BEGIN CMR_QUOT_STANDALONE marker");
    let end = BRIDGE
        .find("(* END CMR_QUOT_STANDALONE *)")
        .expect("END CMR_QUOT_STANDALONE marker");
    assert!(start < end);
    BRIDGE[start..end].to_string()
}

#[test]
fn abstract_envelope_and_correction_lemmas_are_present() {
    let block = quot_block();
    for name in [
        "CMQ_COND_WRAP_BOUND",
        "CMQ_COND_WRAP_EQ",
        "CMQ_COND_WRAP_GE",
        "CMQ_HIGH_WORD_LT_BASE",
        "CMQ_HIGH_WORD_LT_DIVIDEND",
        "CMQ_QUOTIENT_RESIDUAL_DECOMP",
        "CMQ_REM_ADD_ENVELOPE",
        "CMQ_REM_SUB_ENVELOPE",
        "CMQ_REM_EITHER_ENVELOPE",
        "CMQ_VAL_WORD_AND_LE",
        "CMQ_VAL_WORD_ADD_AND_OR",
    ] {
        assert!(block.contains(name), "missing kernel lemma {name}");
    }
    // The new word-and lemmas are abstract in `N` and state both directions.
    let and_le = block
        .split("let CMQ_VAL_WORD_AND_LE")
        .nth(1)
        .expect("CMQ_VAL_WORD_AND_LE definition");
    assert!(and_le.contains("&(val(word_and x y)):int <= &(val x)"));
    assert!(and_le.contains("&(val(word_and x y)):int <= &(val y)"));
    let add_and_or = block
        .split("let CMQ_VAL_WORD_ADD_AND_OR")
        .nth(1)
        .expect("CMQ_VAL_WORD_ADD_AND_OR definition");
    assert!(add_and_or.contains("&(val x):int) + &(val y)"));
    assert!(add_and_or.contains("&(val(word_and x y)) + &(val(word_or x y))"));
}

#[test]
fn word_and_lineariser_is_generic_and_skips_constant_masks() {
    let block = quot_block();
    let helper = block
        .split("let cmr_q_word_and_linearise")
        .nth(1)
        .expect("cmr_q_word_and_linearise helper");
    assert!(helper.contains("match cmr_q_word_binary \"word_and\" w with"));
    assert!(helper.contains("not (is_const a || is_const b)"));
    assert!(helper.contains("CMQ_VAL_WORD_ADD_AND_OR"));
    assert!(helper.contains("CMQ_VAL_WORD_AND_LE"));
    assert!(helper.contains("CMQ_VAL_WORD_AND_LE"));
    // It is shape driven: no task, register or modulus names.
    for forbidden in [
        "p_384",
        "p_521",
        "p256k1",
        "sm2",
        "25519",
        "carry_s",
        "sum_s",
        "mulhi_",
        "mullo_",
        "cmul_p384",
        "cmul_p521",
        "cmul_p256",
    ] {
        assert!(
            !helper.contains(forbidden),
            "word-and lineariser mentions target literal {forbidden}"
        );
    }
}

#[test]
fn envelope_classes_and_correction_connections_are_wired() {
    let all = BRIDGE;
    for shape in ["try_add ()", "try_none ()", "try_sub ()", "try_either ()"] {
        assert!(
            all.contains(shape),
            "missing envelope class attempt {shape}"
        );
    }
    for fact in [
        "cmr_q_cond_wrap_info",
        "cmr_q_wrap_pass",
        "cmr_q_high_word_bound_facts",
        "cmr_q_quotient_candidates",
        "cmr_q_branch_force",
        "cmr_q_force_endpoint_pass",
        "cmr_q_word_and_linearise",
        "cmr_q_wrap_pass label rows extra_facts tbl",
    ] {
        assert!(
            all.contains(fact),
            "missing quotient mechanism element {fact}"
        );
    }
    // The mask/correction connection stays on the existing shared lemmas.
    for lemma in [
        "CMQ_VAL_WORD_NOT_NEG_BITVAL",
        "CMQ_VAL_WORD_OR_HIGH_MASK",
        "CMQ_VAL_MASK_LOW_HALF",
        "CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN",
        "CMR_MOD_UNIQ",
    ] {
        assert!(
            all.contains(lemma),
            "missing shared correction lemma {lemma}"
        );
    }
    // No split/guard/resource-limit increase was introduced as a substitute.
    assert!(all.contains("let cmr_int_arith_guard_limit = 8;"));
}

#[test]
fn standalone_quotient_block_has_no_target_or_modulus_literals() {
    let block = quot_block();
    for forbidden in [
        "p_384",
        "p_521",
        "p256k1",
        "sm2",
        "25519",
        "carry_s",
        "sum_s",
        "mulhi_",
        "mullo_",
        "p_256",
        "p_256",
        "bignum_cmul",
    ] {
        assert!(
            !block.contains(forbidden),
            "standalone quotient block contains target literal {forbidden}"
        );
    }
}
