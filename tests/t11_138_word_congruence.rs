//! T11.138: generic word-congruence, simulation-proposed fact loop and
//! negation-mask inference in the production OCaml bridge.
//!
//! Source-level wiring and genericity checks only; the kernel proofs are
//! replayed by the bridge selftest and the live captures.  The inference
//! region is scanned for target, modulus and register/atom special cases.

use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bridge() -> String {
    fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml"))
        .expect("read tools/bridge_fwd_mont.ml")
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let s = text
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let rest = &text[s..];
    let e = rest.find(end).unwrap_or_else(|| panic!("missing {end}"));
    &rest[..e]
}

#[test]
fn bridge_has_generic_word_congruence_and_simulation_wiring() {
    let text = bridge();
    for token in [
        "let FWD_INT_PEEL_HI = prove",
        "let FWD_INT_PEEL_LO = prove",
        "let FWD_INT_CONG_EQ_DIFF = prove",
        "let FWD_INT_MUL_NZ_ZERO = prove",
        "let FWD_INT_ABS_LT_B = prove",
        "let FWD_VAL_WORD_NEG_NEG_BITVAL = prove",
        "let FWD_VAL_WORD_AND_NEG_BINARY = prove",
        "let FWD_VAL_WORD_AND_NEG_BINARY_SYM = prove",
        "let fwd_wc_prove_cong_zero rows_list tbl weights target =",
        "let fwd_wc_cong_infer rows tbl atoms undecided ~budget =",
        "let fwd_wc_prove_const rows tbl a v =",
        "let fwd_wc_prove_pair rows tbl x y =",
        "let fwd_wc_mask_neg_rows rows tbl atoms ~budget =",
        "let fwd_wc_sim_samples_of rows tbl atoms free_atoms undecided =",
        "let fwd_wc_infer_stage rows tbl atoms free_atoms undecided residual modulus ~budget =",
        "fwd_wc_infer_stage !rows_acc !tbl_ref atoms free_atoms",
        "let fwd_wc_cap name size =",
        "let fwd_wc_cap_string () =",
        "let fwd_wc_prepare_rows rows undecided =",
        "let fwd_wc_prove_value_lookahead rows tbl atoms x v =",
        "let fwd_wc_mod_rows rows_acc tbl_acc atoms modulus =",
        "let fwd_wc_hint_reset () =",
        "let fwd_wc_pair_hints : (term * term) list ref = ref [];",
        "let fwd_wc_const_hints : (term * Num.num) list ref = ref [];",
        "fwd_split_limit = 4",
        "let fwd_linear_rows_contradiction rows =",
        "let fwd_propagate_checked_or rows tbl fallback =",
    ] {
        assert!(text.contains(token), "missing bridge token: {token}");
    }
}

#[test]
fn bridge_word_congruence_region_is_generic() {
    let text = bridge();
    let region = between(
        &text,
        "let fwd_wc_debug msg =",
        "let fwd_close_branch_tac_body : tactic",
    );
    for forbidden in ["p_384", "p_521", "bignum_", "tomont", "carry_s"] {
        assert!(
            !region.to_lowercase().contains(forbidden),
            "word-congruence region contains target-specific token {forbidden}"
        );
    }
}

#[test]
fn bridge_word_congruence_does_not_increase_split_limit() {
    let text = bridge();
    assert!(text.contains("let fwd_split_limit = 4;;"));
}
