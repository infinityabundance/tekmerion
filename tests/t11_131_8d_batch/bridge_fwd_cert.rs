//! Ported `tests/test_bridge_fwd_cert.py` (T11.131.8d).
//!
//! Structural assertions over the committed OCaml bridge source, selftest
//! assets and native trace-harness anchors. No HOL Light and no Python runtime.

use std::fs;

use tekmerion::tools::tomont_memory_diagnosis as tmd;

use crate::support::*;

fn read(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn extract_named_block(text: &str, name: &str) -> String {
    let begin = format!("(* BEGIN {name} *)");
    let end = format!("(* END {name} *)");
    let start = text
        .find(&begin)
        .unwrap_or_else(|| panic!("{name} block not found"));
    let stop = text
        .find(&end)
        .unwrap_or_else(|| panic!("{name} end not found"));
    assert!(stop > start);
    text[start + begin.len()..stop.min(text.len())].to_string()
}

fn strip_ocaml_comments(mut text: String) -> String {
    loop {
        let Some(start) = text.find("(*") else { break };
        let Some(rel_end) = text[start..].find("*)") else {
            break;
        };
        let end = start + rel_end + 2;
        text.replace_range(start..end, "");
    }
    text
}

fn strip_ocaml_strings(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            out.push_str("\"\"");
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

struct Source {
    text: String,
    block: String,
    word_block: String,
    word_code: String,
    code: String,
}

fn source() -> Source {
    let text = read("tools/bridge_fwd_mont.ml");
    let block = extract_named_block(&text, "FWD_CERT_STANDALONE");
    let word_block = extract_named_block(&text, "FWD_WORD_STANDALONE");
    let word_code = strip_ocaml_strings(&strip_ocaml_comments(word_block.clone()));
    let code = strip_ocaml_strings(&strip_ocaml_comments(block.clone()));
    Source {
        text,
        block,
        word_block,
        word_code,
        code,
    }
}

fn slice_between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let s = text
        .find(start)
        .unwrap_or_else(|| panic!("missing start anchor {start:?}"));
    let rest = &text[s..];
    let e = rest
        .find(end)
        .unwrap_or_else(|| panic!("missing end anchor {end:?}"));
    &rest[..e]
}

#[test]
fn markers_are_unique_and_ordered() {
    let s = source();
    assert_eq!(s.text.matches("(* BEGIN FWD_CERT_STANDALONE *)").count(), 1);
    assert_eq!(s.text.matches("(* END FWD_CERT_STANDALONE *)").count(), 1);
    assert_eq!(s.text.matches("(* BEGIN FWD_LP_STANDALONE *)").count(), 1);
    assert_eq!(s.text.matches("(* END FWD_LP_STANDALONE *)").count(), 1);
    let begin = s.text.find("(* BEGIN FWD_CERT_STANDALONE *)").unwrap();
    let end = s.text.find("(* END FWD_CERT_STANDALONE *)").unwrap();
    let lp_begin = s.text.find("(* BEGIN FWD_LP_STANDALONE *)").unwrap();
    let lp_end = s.text.find("(* END FWD_LP_STANDALONE *)").unwrap();
    assert!(begin < lp_begin);
    assert!(lp_begin < lp_end);
    assert!(lp_end < end);
}

#[test]
fn guard_threshold_and_diagnostics() {
    let s = source();
    assert!(s.code.contains("let fwd_int_arith_guard_limit = 8"));
    assert!(s.block.contains("FWD_ARITH_GUARD"));
    assert!(s.block.contains("FWD_CERT_NOMATCH"));
    assert!(s
        .block
        .contains("refusing general INT_ARITH_TAC for %s on %d assumptions (limit %d)"));
}

#[test]
fn general_int_arith_only_behind_guard() {
    let s = source();
    assert_eq!(s.code.matches("INT_ARITH_TAC").count(), 2);
    let guarded = slice_between(&s.block, "let fwd_guarded_int_arith", ";;");
    assert!(guarded.contains("prove(bridge_mk_imps ths goal, INT_ARITH_TAC)"));
    assert!(s.block.contains("~(&0 <= --G - &1) <=> (&0 <= G)"));
    let full_start = s.text.find("let fwd_guarded_int_arith").unwrap();
    let rel_end = s.text[full_start..].find(";;").unwrap();
    let guarded_full = &s.text[full_start..full_start + rel_end + 2];
    let without_guarded = s.text.replace(guarded_full, "");
    assert!(!without_guarded.contains("prove(bridge_mk_imps"));
    assert_eq!(
        s.text
            .matches("prove(bridge_mk_imps ths goal, INT_ARITH_TAC)")
            .count(),
        1
    );
}

#[test]
fn certificate_block_is_generic() {
    let s = source();
    for word in [
        "tomont", "p384", "p_384", "bitval", "x25", "bignum", "register",
    ] {
        assert!(
            !s.code.to_lowercase().contains(word),
            "generic certificate block contains {word}"
        );
    }
    for token in [
        "fwd_cert_lp_feasible",
        "fwd_cert_nonneg",
        "fwd_linear_cert_prove",
        "fwd_prove_imps",
        "max_iterations = 20000",
    ] {
        assert!(s.code.contains(token), "missing {token}");
    }
    for rule in [
        "INT_SUB_LE",
        "INT_LT_DISCRETE",
        "INT_LE_MUL",
        "INT_LE_ADD",
        "INT_LE_ANTISYM",
        "INT_RING",
        "INT_LE_CONV",
        "INT_LT_RADD",
        "INT_LT_LMUL_EQ",
        "INT_LET_TRANS",
        "INT_REDUCE_CONV",
        "FWD_INT_LT_SUC_LE",
    ] {
        assert!(s.code.contains(rule), "missing kernel rule {rule}");
    }
}

#[test]
fn integer_rounding_and_decide_are_generic() {
    let s = source();
    assert!(s.code.contains("FWD_INT_LT_SUC_LE"));
    for name in [
        "fwd_lc_rref",
        "fwd_lc_contradiction",
        "fwd_lc_vaddc",
        "fwd_lc_row_limit",
        "fwd_lc_atom_limit",
        "fwd_lc_free_limit",
        "fwd_lc_constraint_limit",
        "fwd_lc_cell_limit",
        "fwd_cert_probe_binary",
    ] {
        assert!(s.code.contains(name), "missing {name}");
    }
    for token in [
        "floor_num",
        "ceiling_num",
        "fwd_cert_interval_narrow",
        "fwd_cert_decide_atom",
        "fwd_cg_node",
        "max_cuts = 64",
        "max_pairs = 512",
        "max_rounds = 3",
    ] {
        assert!(s.code.contains(token), "missing {token}");
    }
    for tag in ["decided", "binary", "uncertifiable", "infeasible"] {
        assert!(s.block.contains(tag), "missing decision tag {tag}");
    }
}

#[test]
fn failed_proof_reclaims_transient_heap_and_bounds_message() {
    let s = source();
    assert!(s.block.contains("fwd_reclaim_after_failure"));
    assert!(s.block.contains("fwd_truncate_failure_message"));
    assert!(s.block.contains("Gc.full_major ()"));
    let guarded = slice_between(&s.block, "let fwd_guarded_int_arith", "let FWD_NOT_NEG_GE");
    assert!(guarded.contains("fwd_reclaim_after_failure before"));
    assert!(guarded.contains("fwd_truncate_failure_message s"));
    assert!(s.block.contains("let fwd_failure_message_limit = 512"));
    assert!(s
        .block
        .contains("let fwd_reclaim_growth_bytes = 32 * 1024 * 1024"));
}

#[test]
fn force_atom_decides_outside_and_never_probes() {
    let s = source();
    let fn_text = slice_between(
        &s.text,
        "let fwd_try_force_atom ",
        "let fwd_try_force_bound ",
    );
    assert!(fn_text.contains("fwd_cert_decide_atom"));
    assert!(fn_text.contains("try_val v"));
    assert!(!fn_text.contains("try_val fwd_zero"));
    assert!(!fn_text.contains("try_val fwd_one"));
    assert!(fn_text.contains("FWD_UNCERTIFIABLE_ATOM"));
    assert!(s.text.contains("FWD_UNCERTIFIABLE_ATOM"));
    assert!(s.text.contains("not decidable to 0/1"));
}

#[test]
fn bounded_binary_force_aggregate_is_generic_and_capped() {
    let s = source();
    for token in [
        "fwd_binary_probe_cap = 24",
        "fwd_binary_probe_rows = 24",
        "fwd_binary_probe_fuel = 6",
        "fwd_binary_probe_closure",
        "fwd_try_prove_binary_force",
        "fwd_cert_probe_binary",
        "fwd_extra_ineq_ths",
    ] {
        assert!(s.text.contains(token), "missing {token}");
    }
    let body = slice_between(
        &s.text,
        "let fwd_try_prove_binary_force ",
        "let fwd_try_force_bound ",
    );
    assert!(body.contains("fwd_cert_probe_binary"));
    assert!(body.contains("Some v when Num.eq_num v fwd_zero -> [fwd_zero]"));
    assert!(body.contains("fwd_prove_imps \"fwd_binary_force\""));
    assert!(!body.to_lowercase().contains("tomont"));
    assert!(!body.to_lowercase().contains("p384"));
    let call = slice_between(&s.text, "let try_probe_restart ()", "let uncertifiable ()");
    assert!(call.contains("!binary_probe_left <= 0"));
    assert!(call.contains("fwd_try_prove_binary_force"));
    assert!(call.contains("decr binary_probe_left"));
    assert!(s.text.contains("FWD_SPLIT_LIMIT"));
    assert_eq!(s.text.matches("try_probe_restart ()").count(), 3);
}

#[test]
fn bounded_proof_interval_contradiction_is_generic_and_capped() {
    let s = source();
    for token in [
        "fwd_cert_int_row_limit = 1024",
        "fwd_cert_int_atom_limit = 1024",
        "fwd_cert_int_fact_limit = 4096",
        "fwd_cert_int_round_limit = 100",
        "fwd_cert_int_plan",
        "fwd_cert_interval_contradiction",
        "fwd_cert_force_value_from_contradiction",
        "FWD_INT_PLAN_LIMIT",
    ] {
        assert!(s.text.contains(token), "missing {token}");
    }
    let plan = slice_between(
        &s.block,
        "let fwd_cert_int_plan ",
        "let fwd_cert_interval_contradiction ",
    );
    for token in [
        "fwd_cert_int_row_limit",
        "fwd_cert_int_atom_limit",
        "fwd_cert_int_fact_limit",
        "fwd_cert_int_round_limit",
        "FWD_INT_PLAN_LIMIT",
        "Num.ceiling_num",
        "Num.floor_num",
    ] {
        assert!(plan.contains(token), "plan missing {token}");
    }
    let contra = &s.block[s
        .block
        .find("let fwd_cert_interval_contradiction ")
        .unwrap()..];
    for token in [
        "fwd_prove_imps",
        "fwd_guarded_int_arith",
        "NOT_INTRO",
        "DISCH pin_eq_tm",
        "FWD_INT_PROOF_ID",
    ] {
        assert!(contra.contains(token), "contradiction missing {token}");
    }
    let force = &s.word_block[s
        .word_block
        .find("let fwd_cert_force_value_from_contradiction ")
        .unwrap()..];
    for token in [
        "FWD_INT_BINARY_CASES",
        "DISJ_CASES",
        "Num.eq_num v fwd_zero",
        "Num.sub_num fwd_one v",
    ] {
        assert!(force.contains(token), "force missing {token}");
    }
    for forbidden in ["tomont", "p384", "carry_s", "385"] {
        assert!(!plan.to_lowercase().contains(forbidden));
        assert!(!force.to_lowercase().contains(forbidden));
    }
    let body = slice_between(
        &s.text,
        "let fwd_try_prove_binary_force ",
        "let fwd_try_force_bound ",
    );
    assert!(body.contains("fwd_cert_interval_contradiction rows tbl target pin"));
    assert!(body.contains("fwd_cert_force_value_from_contradiction"));
    assert!(!body.to_lowercase().contains("tomont"));
    assert!(!body.to_lowercase().contains("p384"));
}

#[test]
fn bridge_call_sites_route_through_dispatcher() {
    let s = source();
    let after = &s.text[s.text.find("(* END FWD_CERT_STANDALONE *)").unwrap()..];
    // No direct general `INT_ARITH_TAC` may appear in an executable function
    // after the standalone block.  The closed helper lemmas (upper-case
    // constants proved at load time) may use it as a theorem proof; every
    // call-site function must route through the guarded dispatcher.
    let code = strip_ocaml_strings(&strip_ocaml_comments(after.to_string()));
    let mut current_binding = String::new();
    for line in code.lines() {
        if let Some(rest) = line.strip_prefix("let ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                current_binding = name;
            }
        }
        if line.contains("INT_ARITH_TAC") {
            assert!(
                current_binding
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase()),
                "direct INT_ARITH_TAC outside a closed lemma after END FWD_CERT_STANDALONE: {} :: {}",
                current_binding,
                line.trim()
            );
        }
    }
    for label in [
        "fwd_val_hi_le",
        "fwd_prove_bound",
        "fwd_forced_eqs",
        "fwd_try_force_atom",
        "fwd_try_force_bound",
        "update_tbl_eq",
        "fwd_final_certificate",
        "fwd_linear_contradiction",
        "fwd_binary_force",
    ] {
        assert!(
            after.contains(&format!("fwd_prove_imps \"{label}\"")),
            "missing dispatcher call site {label}"
        );
    }
}

#[test]
fn trace_harness_anchors_match_once() {
    let s = source();
    assert_eq!(
        s.text.matches(tmd::PROVE_BOUND_OLD).count(),
        1,
        "PROVE_BOUND_OLD"
    );
    assert_eq!(
        s.text.matches(tmd::PROPAGATE_OLD).count(),
        1,
        "PROPAGATE_OLD"
    );
    for (what, old, _new) in tmd::solve_trace_patches() {
        assert_eq!(s.text.matches(old).count(), 1, "{what}");
    }
    for (what, anchor, replacement) in tmd::bridge_stage_patches() {
        assert_eq!(s.text.matches(anchor).count(), 1, "{what}");
        assert!(replacement.contains(anchor), "{what}");
    }
}

#[test]
fn linear_contradiction_is_bounded_and_fail_closed() {
    let s = source();
    assert!(s.text.contains("fwd_try_linear_contradiction"));
    for token in [
        "let fwd_lc_cell_limit = 50000",
        "let fwd_lc_row_limit = 512",
        "let fwd_lc_atom_limit = 512",
        "let fwd_lc_free_limit = 128",
        "let fwd_lc_constraint_limit = 2048",
    ] {
        assert!(s.code.contains(token), "missing {token}");
    }
    assert!(s
        .text
        .contains("match fwd_try_linear_contradiction rows_acc tbl_acc with"));
    assert!(s
        .text
        .contains("FWD_UNCERTIFIABLE_ATOM: residual not divisible by modulus after forcing"));
    assert!(s
        .text
        .contains("fwd_try_linear_contradiction !rows_acc !tbl_ref"));
}

#[test]
fn word_linearisation_structural() {
    let s = source();
    assert_eq!(s.text.matches("(* BEGIN FWD_WORD_STANDALONE *)").count(), 1);
    assert_eq!(s.text.matches("(* END FWD_WORD_STANDALONE *)").count(), 1);
    for rule in [
        "FWD_VAL_WORD_NOT_ZERO",
        "FWD_VAL_WORD_NOT_CONST",
        "FWD_VAL_WORD_AND_BINARY",
        "FWD_BITVAL_TRUE",
        "FWD_BITVAL_FALSE",
        "FWD_INT_QUOTIENT_NONNEG",
        "FWD_MASK_AND_EQ",
        "FWD_VAL_DIVMOD_SUBWORD",
        "FWD_VAL_SHL_LOW",
        "FWD_VAL_SUBWORD_JOIN_SPLIT",
        "FWD_VAL_WORD_SUB_ZERO",
        "FWD_VAL_USHR_HI_INT",
        "FWD_MASK_AND_WORD_SYM",
    ] {
        assert!(s.word_code.contains(rule), "word block missing {rule}");
    }
    for token in [
        "let fwd_split_limit = 4",
        "fwd_split_plan",
        "fwd_word_op_shape",
        "fwd_is_word_const_tm",
        "FWD_INT_BINARY_CASES",
    ] {
        assert!(s.word_code.contains(token), "word code missing {token}");
    }
    assert!(s.text.contains("FWD_SPLIT_LIMIT"));
    assert!(s.text.contains("FWD_WORD_OP_REFUSED"));
    assert!(s.text.contains("FWD_UNCERTIFIABLE_ATOM"));

    // Behavioural assertions (not identifier presence for the hand-written
    // telescopes): the generic binary-atom elimination exists with bounded
    // caps, is used by the bridge, and contains no target/modulus/atom
    // special cases. Short chains are covered by the selftest driver below.
    for token in [
        "let fwd_elim_max_columns =",
        "let fwd_elim_max_rows =",
        "let fwd_elim_max_added =",
        "let fwd_elim_max_total_rows =",
        "let fwd_elim_max_rounds =",
        "let fwd_elim_normalize_row",
        "let fwd_eliminate_binary_rows",
        "FWD_ELIM_MUL_CANCEL",
    ] {
        assert!(s.word_code.contains(token), "word code missing {token}");
    }
    let elim_start = s
        .word_code
        .find("let fwd_eliminate_binary_rows")
        .expect("generic elimination present");
    let elimination = &s.word_code[elim_start..];
    for forbidden in ["tomont", "p384", "p_384", "carry_s", "385", "bignum"] {
        assert!(
            !elimination.to_lowercase().contains(forbidden),
            "generic elimination contains target/modulus special case {forbidden}"
        );
    }
    assert!(s
        .text
        .contains("fwd_eliminate_binary_rows ~max_added:budget"));
    let driver = read("tests/bridge_fwd_cert_selftest_driver.ml");
    for token in [
        "for n = 2 to 9 do check_chain kind n with_select done",
        "[\"add\"; \"sub\"]",
        "chain: %s n=%d %s",
        " elimination status",
        " derived row target columns zero",
        "fwd_eliminate_binary_rows rows targets",
        "fwd_eliminate_binary_rows ~max_added",
        "elim: scaled rows normalize to primitive row",
    ] {
        assert!(driver.contains(token), "selftest driver missing {token}");
    }
}

#[test]
fn offset_two_value_qr_columns_and_default_dump_are_generic() {
    let s = source();
    for token in [
        "let fwd_elim_two_value_bounds",
        "let fwd_elim_offset_base",
        "let fwd_elim_is_pow2_gt1",
        "let fwd_elim_qr_column_atoms",
        "let fwd_elim_binary_targets",
        "let fwd_elim_qr_targets",
        "let fwd_unit_elim",
        "let fwd_dump_default_path =",
        "let fwd_dump_resolve env_opt =",
        "let fwd_dump_select_path ()",
        "let fwd_root_dump_resolve env_opt =",
        "let fwd_root_dump_select_path ()",
        "let fwd_root_dump_only ()",
        "let fwd_dump_write_to path",
        "let fwd_root_dump ~atoms",
    ] {
        assert!(s.word_code.contains(token), "word code missing {token}");
    }
    assert!(s.word_block.contains(".bench/fwd_refusal_dump.txt"));
    assert!(s.word_block.contains("research/axis-a/observations"));
    assert!(s.word_block.contains("answer.fed"));
    assert!(s.word_block.contains("answer.txt"));
    assert!(s.word_block.contains("research/sealed"));
    assert!(s.word_block.contains("proof-consultations.jsonl"));
    let qr_start = s
        .word_code
        .find("let fwd_elim_qr_column_atoms")
        .expect("generic qr column selection present");
    let qr_end = s.word_code[qr_start..]
        .find("let fwd_elim_mask_exponent")
        .expect("next helper present");
    let qr = &s.word_code[qr_start..qr_start + qr_end];
    for forbidden in ["tomont", "p384", "p_384", "carry_s", "385", "bignum"] {
        assert!(
            !qr.to_lowercase().contains(forbidden),
            "qr column selector contains special case {forbidden}"
        );
    }
    let driver = read("tests/bridge_fwd_cert_selftest_driver.ml");
    for token in [
        "offset_bounds: [2^32-1,2^32] is two-value",
        "offset_bounds: [2^32-1,2^32] offset base is low endpoint",
        "qr_cols: quotient/remainder columns detected from defining row",
        "qr_cols: elimination cancels quotient column",
        "offset_bounds: adjacent atom eliminated as binary column",
        "dump: default path resolves when env unset or empty",
        "dump: env override path is honored",
        "dump: root path resolves unset/empty to no destination",
        "dump: root env override is honored",
        "dump: protected paths refused by guard",
        "dump: refusal writer writes bounded default-format file",
        "dump: root writer writes bounded root_state file",
        "dump: root writer refuses protected destination",
    ] {
        assert!(driver.contains(token), "driver missing {token}");
    }
}

#[test]
fn bool_fact_rows_and_inequalities_are_threaded() {
    let s = source();
    for token in [
        "fwd_bool_fact_rows",
        "fwd_ineq_ths",
        "fwd_bool_ty",
        "fwd_int_ty",
        "fwd_extra_ineq_ths",
        "FWD_BITVAL_TRUE",
        "FWD_BITVAL_FALSE",
    ] {
        assert!(s.text.contains(token), "missing {token}");
    }
}

#[test]
fn selftest_assets() {
    for rel in [
        "tests/bridge_fwd_cert_selftest.sh",
        "tests/bridge_fwd_cert_shim.ml",
        "tests/bridge_fwd_cert_selftest_driver.ml",
    ] {
        assert!(repo_root().join(rel).is_file(), "missing asset {rel}");
    }
    let script = read("tests/bridge_fwd_cert_selftest.sh");
    for token in [
        "BEGIN FWD_CERT_STANDALONE",
        "END FWD_CERT_STANDALONE",
        "BEGIN FWD_WORD_STANDALONE",
        "END FWD_WORD_STANDALONE",
        "needs \"Library/words.ml\"",
        "BRIDGE_FWD_CERT_OK",
        "tools/cap.sh",
        "LINE_EDITOR=env",
    ] {
        assert!(script.contains(token), "selftest script missing {token}");
    }
    let driver = read("tests/bridge_fwd_cert_selftest_driver.ml");
    for token in [
        "fwd_cert_lp_feasible",
        "fwd_guarded_int_arith",
        "fwd_prove_imps",
        "fwd_int_arith_guard_limit",
        "FWD_ARITH_GUARD",
        "FWD_CERT_NOMATCH",
        "BRIDGE_FWD_CERT_OK",
        "fwd_cert_decide_atom",
        "fwd_reclaim_after_failure",
        "fwd_truncate_failure_message",
        "reclaim: helper triggers",
        "round: 2*x<=1",
        "round: 2*x<=3",
        "round: 2*x<=-1",
        "round: 2*x=1 equality contradiction",
        "round: 3*x=y",
        "decide: binary range",
        "decide: 3*x=y",
        "decide: non-binary range",
        "decide: 2*x=1 is infeasible",
        "FWD_VAL_WORD_NOT_CONST",
        "FWD_VAL_WORD_AND_BINARY",
        "FWD_MASK_AND_EQ",
        "FWD_VAL_SHL_LOW",
        "FWD_VAL_SUBWORD_JOIN_SPLIT",
        "word_op: not shape",
        "word_op: and_const_left",
        "word_op: symbolic and shape",
        "word_op: xor_and_self shape",
        "word_op: xor_const shape",
        "word_op: xor_symbolic shape",
        "word_op: shl shape",
        "word_op: ushr shape",
        "word_op: subword shape",
        "split: limit is 4",
        "split: 3 bit atoms plans split",
        "split: 5 bit atoms refused",
        "split: non-bit atoms plan none",
        "word: quotient_signed",
        "lc: limits positive",
        "lc: atom limit refuses",
        "lc: rref free/pivot split",
        "lc: infeasible box yields certificate",
        "lc: feasible box yields none",
        "lc: contradictory free bounds yield certificate",
        "lc: consistent free bounds yield none",
        "probe: x=1 forces 1 under 0..1 bounds",
        "probe: x=0 forces 0 under 0..1 bounds",
        "probe: free binary target has no forced value",
        "probe: non-binary bounds refused",
        "int_plan: limits positive",
        "int_plan: row limit refuses",
        "int_plan: infeasible pin yields contradiction plan",
        "int_plan: feasible pin yields no plan",
        "int_contra: infeasible pin yields negation theorem",
        "int_contra: hypotheses drawn from inputs",
        "int_contra: stamps bounded",
        "int_contra: feasible pin yields none",
        "int_force: derives forced binary value",
        "int_force: hypotheses drawn from inputs",
        "int_force: stamps bounded",
        "int_force: non-binary value refused",
    ] {
        assert!(driver.contains(token), "driver missing {token}");
    }
    let shim = read("tests/bridge_fwd_cert_shim.ml");
    for token in [
        "fwd_zero",
        "fwd_one",
        "bridge_int_lit",
        "bridge_lf_of_term",
        "bridge_lf_term",
        "bridge_mk_imps",
        "BRIDGE_INT_LE",
    ] {
        assert!(shim.contains(token), "shim missing {token}");
    }
}

#[test]
fn root_state_dump_is_generic_guarded_and_before_first_split() {
    let s = source();
    let text = read("tools/bridge_fwd_mont.ml");
    for token in [
        "let fwd_root_dump_resolve env_opt =",
        "let fwd_root_dump_select_path ()",
        "let fwd_root_dump_only ()",
        "TEKMERION_FWD_ROOT_DUMP",
        "TEKMERION_FWD_ROOT_DUMP_ONLY",
        "let fwd_dump_write_to path",
        "let fwd_root_dump ~atoms",
        "fwd_dump_contains path \"research/sealed\"",
        "fwd_dump_contains path \"proof-consultations.jsonl\"",
        "let root_branch = (extra = []) in",
        "let root_dump_written = ref false in",
        "if root_branch && not !root_dump_written then begin",
        "~split:split_cands ~residual ~tag:\"root_state\" in",
        "if wrote && fwd_root_dump_only () then",
        "failwith \"FWD_ROOT_DUMP_ONLY\"",
    ] {
        assert!(
            text.contains(token),
            "bridge missing root dump token {token}"
        );
    }
    let root_code = strip_ocaml_strings(&strip_ocaml_comments(
        slice_between(
            &text,
            "let fwd_root_dump_resolve env_opt =",
            "(* Unit elimination for the quotient residual",
        )
        .to_string(),
    ));
    for forbidden in ["tomont", "p384", "p_384", "carry_s", "385", "bignum"] {
        assert!(
            !root_code.to_lowercase().contains(forbidden),
            "root dump helper contains target/modulus/atom special case {forbidden}"
        );
    }
    let call = slice_between(
        &text,
        "if root_branch && not !root_dump_written then begin",
        "match fwd_split_plan fwd_split_limit bad_atoms with",
    );
    for forbidden in ["tomont", "p384", "p_384", "carry_s", "385", "bignum"] {
        assert!(
            !call.to_lowercase().contains(forbidden),
            "root dump call contains target/modulus/atom special case {forbidden}"
        );
    }
    assert!(s.word_code.contains("fwd_root_dump_resolve"));
    assert!(s.word_code.contains("fwd_root_dump_only"));
    assert!(s.word_code.contains("fwd_dump_write_to"));
}
