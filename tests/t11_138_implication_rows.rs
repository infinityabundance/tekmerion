//! T11.138: generic big-M implication rows for condition bit-valued atoms,
//! per-goal relevance classification, mask-pair timing and the mask-pairs-off
//! switch.  Source-level wiring checks plus the pure classification contract;
//! no routine, modulus, literal or atom-name special case is accepted.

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
fn bridge_has_generic_big_m_implication_wiring() {
    let text = bridge();
    for token in [
        "let FWD_BIG_M_IMPL_ONE = prove",
        "let FWD_BIG_M_IMPL_ZERO = prove",
        "let fwd_condition_classify ~modulus ~goal_atoms ~residual ~fixed ~rows cond_atoms =",
        "let fwd_condition_class_counts classes =",
        "let fwd_try_ineq_row tbl th (xs,c) changed =",
        "let fwd_implication_rows :",
        "let fwd_big_m_rows_of_imp b x v lo hi lo_th hi_th bv imp_th =",
        "let fwd_probe_condition_branch rows atoms tbl b bv =",
        "let fwd_derive_implication_rows rows atoms tbl cond_atoms =",
        "let fwd_condition_atoms_for_state asl w =",
        "let fwd_fixed_atoms_of_tbl tbl atoms =",
        "let fwd_log_relevance goal classes =",
        "fwd_derive_implication_rows rows atoms tbl cond_atoms",
        "fwd_log_relevance \"congruence\" classes",
        "fwd_log_relevance \"range\" cs",
        "fwd_split_limit = 4",
    ] {
        assert!(text.contains(token), "missing bridge token: {token}");
    }
}

#[test]
fn bridge_implication_and_classification_region_is_generic() {
    let text = bridge();
    // The T11.138 additions are two blocks: the generic big-M/classification
    // lemmas and helpers, and the implication-row wiring inserted before the
    // range closer.  Scan only these blocks; surrounding legacy code (e.g.
    // `fwd_expand_bignum_int`) is pre-existing and not part of the new generic
    // inference.
    let blocks = [
        between(
            &text,
            "let FWD_BIG_M_IMPL_ONE = prove",
            "(* Build the exact two-value disjunction",
        ),
        between(
            &text,
            "(* T11.138: big-M implication rows for condition bit-valued atoms.",
            "let fwd_prove_w_lt_p rows tbl atoms forbidden",
        ),
    ];
    for region in blocks {
        for forbidden in [
            "p_384",
            "p_521",
            "bignum_",
            "tomont",
            "carry_s",
            "4294967296",
            "18446744073709551616",
        ] {
            assert!(
                !region.to_lowercase().contains(forbidden),
                "implication/classification region contains target-specific token {forbidden}"
            );
        }
    }
}

#[test]
fn bridge_has_mask_pair_timing_and_disable_switch() {
    let text = bridge();
    for token in [
        "let fwd_branch_seq = ref 0",
        "incr fwd_branch_seq",
        "try Sys.getenv \"TEKMERION_FWD_DISABLE_MASK_PAIRS\" <> \"0\"",
        "with Not_found -> true;",
        "let fwd_disable_mask_pairs =",
        "if fwd_disable_mask_pairs then []",
        "FWD_MASK_PAIRS branch=%d elapsed_s=%.3f records=%d derived=%d disabled=%b",
        "fwd_stat_add \"dm_prove_fail\" 1",
    ] {
        assert!(text.contains(token), "missing mask-pair token: {token}");
    }
    let region = between(
        &text,
        "let fwd_disable_mask_pairs =",
        "let fwd_linearise_decoded rows atoms tbl0",
    );
    for forbidden in ["p_384", "p_521", "bignum_", "tomont", "carry_s"] {
        assert!(
            !region.to_lowercase().contains(forbidden),
            "mask-pair switch contains target-specific token {forbidden}"
        );
    }
}

#[test]
fn selftest_driver_checks_implication_lemmas_and_classification() {
    let text = fs::read_to_string(repo_root().join("tests/bridge_fwd_cert_selftest_driver.ml"))
        .expect("read selftest driver");
    for token in [
        "t138 big-M implication lemmas are theorems",
        "FWD_BIG_M_IMPL_ONE",
        "FWD_BIG_M_IMPL_ZERO",
        "t138 relevance classes: irrelevant/eliminable/dependent/necessary",
        "t138 relevance: modulus-zero residual coefficient is eliminable",
        "fwd_condition_classify ~modulus:None",
    ] {
        assert!(text.contains(token), "missing selftest token: {token}");
    }
}
