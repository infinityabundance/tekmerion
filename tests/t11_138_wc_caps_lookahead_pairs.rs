//! T11.138: generic word-congruence cap handling, residual reduction,
//! one-step lookahead and equal/cancel-mod-p pair inference offline mirror.
//!
//! Native Rust only; no Python, no network.  The offline mirror is a
//! diagnostic model of `tools/bridge_fwd_mont.ml`; the production kernel
//! proof obligations are replayed by the live captures.  The tests assert:
//!   * the 512-row cap is replaced by duplicate/dependent dropping and a
//!     connected-to-undecided-atoms restriction, with every cap recorded;
//!   * on `tomont_p384_refusal_dump.txt` the widest-first residual reduction
//!     over all rows and fixed values leaves exactly one bad atom
//!     (`carry_s126`), and one-step lookahead refutes `carry_s126 = 1` with
//!     `carry_s123` as the bit that can be neither 0 nor 1 (closing to 0);
//!   * on `p256_alt_refusal_dump.txt` the equal/cancel-mod-p pair rule
//!     bounds-proves 14 equal pairs (including `carry_s26 = carry_s30`) and
//!     closes the residual to 0 bad atoms;
//!   * the engine source contains no target, modulus or atom-name special
//!     cases and the sampling loop no longer depends on wall-clock time.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};

const TOMONT_DUMP: &str =
    "research/receipts/t11_138_p384alt_word_congruence_measurements/tomont_p384_refusal_dump.txt";
const TOMONT_SHA256: &str = "a6b165f5dc92ecd9fe463182e0f67a69040bc5b888eafc433a246cd4d438b5d2";
const P256_ALT_DUMP: &str =
    "research/receipts/t11_138_p384alt_word_congruence_measurements/p256_alt_refusal_dump.txt";
const P256_ALT_SHA256: &str = "75b0ba3c67139e4288b5f6d5dce7c0054035dd3a44bd65f3021376865a4404b6";

// Public p384 prime of the development target; passed explicitly to the
// offline mirror because that dump's residual has no non-bad atom from which
// a modulus could be derived.  The engine/bridge source carries no literal.
const P384_MODULUS: &str =
    "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_branch_elim")
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    let output = command.output().expect("run branch_elim");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn i64_field(value: &Json, key: &str) -> Option<i64> {
    value.get(key).and_then(Json::as_i64)
}

fn check_digest(rel: &str, expected: &str) -> Vec<u8> {
    let bytes = fs::read(repo_root().join(rel)).expect("read dump");
    assert_eq!(
        tekmerion::tools::sha256::hex(&bytes),
        expected,
        "dump digest changed: {rel}"
    );
    bytes
}

fn variant<'a>(doc: &'a Json, label: &str) -> &'a Json {
    doc.get("variants")
        .and_then(Json::as_array)
        .expect("variants")
        .iter()
        .find(|entry| str_field(entry, "label") == Some(label))
        .unwrap_or_else(|| panic!("missing variant {label}"))
}

fn atom_names(value: &Json, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("missing array {key}"))
        .iter()
        .map(|entry| str_field(entry, "name").expect("atom name").to_string())
        .collect()
}

#[test]
fn t11_138_tomont_dump_reduces_to_one_atom_and_lookahead_refutes_it() {
    let _ = check_digest(TOMONT_DUMP, TOMONT_SHA256);
    let out = run(&["--mode", "wc", "--modulus", P384_MODULUS, TOMONT_DUMP]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("wc_mirror"));

    let counts = doc.get("row_counts").expect("row counts");
    assert_eq!(u64_field(counts, "dump_rows"), Some(523));
    assert_eq!(u64_field(counts, "fixed_rows"), Some(144));
    assert_eq!(u64_field(counts, "with_fixed"), Some(667));
    assert_eq!(u64_field(counts, "dropped_duplicate_base"), Some(12));
    assert_eq!(u64_field(counts, "dropped_dependent_base"), Some(268));
    assert_eq!(u64_field(counts, "independent_base"), Some(243));
    assert_eq!(u64_field(counts, "connected_base"), Some(239));
    assert_eq!(u64_field(counts, "dropped_duplicate_fixed"), Some(156));
    assert_eq!(u64_field(counts, "dropped_dependent_fixed"), Some(268));
    assert_eq!(u64_field(counts, "independent_fixed"), Some(243));
    assert_eq!(u64_field(counts, "connected_fixed"), Some(239));
    assert_eq!(u64_field(counts, "connected_all_fixed"), Some(655));

    let v = variant(&doc, "fixed_all");
    assert_eq!(str_field(v, "status"), Some("reduced"));
    assert_eq!(u64_field(v, "bad_count_before_parity"), Some(1));
    let before = atom_names(v, "bad_before_parity");
    assert_eq!(before.len(), 1);
    assert!(
        before[0].contains("carry_s126"),
        "expected carry_s126, got {before:?}"
    );

    let lookahead = v.get("lookahead").expect("lookahead");
    let results = lookahead
        .get("results")
        .and_then(Json::as_array)
        .expect("lookahead results");
    let assumed_one = results
        .iter()
        .find(|entry| i64_field(entry, "assumed") == Some(1))
        .expect("assume carry_s126 = 1");
    assert_eq!(bool_field(assumed_one, "direct_feasible"), Some(true));
    assert_eq!(u64_field(assumed_one, "witness_count"), Some(1));
    let witnesses = atom_names(assumed_one, "witnesses");
    assert_eq!(witnesses.len(), 1);
    assert!(witnesses[0].contains("carry_s123"));
    assert_eq!(i64_field(assumed_one, "forced_value"), Some(0));
    assert_eq!(u64_field(assumed_one, "closure_bad_count"), Some(0));
    assert_eq!(bool_field(assumed_one, "closure_constant_bad"), Some(false));

    let assumed_zero = results
        .iter()
        .find(|entry| i64_field(entry, "assumed") == Some(0))
        .expect("assume carry_s126 = 0");
    assert_eq!(bool_field(assumed_zero, "direct_feasible"), Some(true));
    assert_eq!(u64_field(assumed_zero, "witness_count"), Some(0));
}

#[test]
fn t11_138_p256_alt_dump_equal_cancel_pairs_close_to_zero_atoms() {
    let _ = check_digest(P256_ALT_DUMP, P256_ALT_SHA256);
    let out = run(&["--mode", "wc", P256_ALT_DUMP]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("wc_mirror"));

    let v = variant(&doc, "fixed_all");
    assert_eq!(u64_field(v, "bad_count_before_parity"), Some(28));
    let pairs = v.get("pairs").expect("pairs");
    assert_eq!(u64_field(pairs, "proved_equal_pair_count"), Some(14));
    assert_eq!(str_field(pairs, "closure_status"), Some("closed"));
    assert_eq!(u64_field(pairs, "closure_bad_count"), Some(0));
    assert_eq!(bool_field(pairs, "closure_constant_bad"), Some(false));
    let names: Vec<String> = pairs
        .get("proved_equal_pairs")
        .and_then(Json::as_array)
        .expect("proved pairs")
        .iter()
        .map(|entry| {
            let a = str_field(entry.get("a").unwrap(), "name")
                .unwrap()
                .to_string();
            let b = str_field(entry.get("b").unwrap(), "name")
                .unwrap()
                .to_string();
            format!("{a}={b}")
        })
        .collect();
    assert_eq!(names.len(), 14);
    assert!(
        names
            .iter()
            .any(|pair| pair.contains("carry_s26") && pair.contains("carry_s30")),
        "missing carry_s26 = carry_s30: {names:?}"
    );
}

#[test]
fn t11_138_wc_region_records_caps_lookahead_pairs_and_is_deterministic() {
    let text = fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml"))
        .expect("read tools/bridge_fwd_mont.ml");
    let start = text
        .find("let fwd_wc_debug msg =")
        .expect("wc region start");
    let end = text
        .find("let fwd_close_branch_tac_body : tactic")
        .expect("wc region end");
    let region = &text[start..end];
    for token in [
        "let fwd_wc_cap name size =",
        "let fwd_wc_cap_string () =",
        "let fwd_wc_cap_reset () =",
        "let fwd_wc_prepare_rows rows undecided =",
        "let fwd_wc_dedup_indices forms =",
        "let fwd_wc_independent_indices forms =",
        "let fwd_wc_connected_rows rows undecided =",
        "let fwd_wc_mod_rows rows_acc tbl_acc atoms modulus =",
        "while !s < fwd_wc_sim_samples do",
        "let fwd_wc_prove_value_lookahead rows tbl atoms x v =",
        "let fwd_wc_cong_infer rows tbl atoms undecided ~budget =",
        "let fwd_wc_sim_samples_of rows tbl atoms free_atoms undecided =",
        "let fwd_wc_infer_stage rows tbl atoms free_atoms undecided residual modulus ~budget =",
        "fwd_wc_mod_pair_attempts",
        "fwd_wc_lookahead_max_atoms",
        "fwd_wc_lookahead_max_tries",
        "mod_pairs tried=",
        "wc_lookahead",
        "wc_mod_pair",
        "fwd_wc_cap_string ()",
        "cap %s size=%d",
    ] {
        assert!(region.contains(token), "missing wc-region token {token:?}");
    }
    assert!(
        !region.contains("Sys.time ()"),
        "sampling/reduction in the wc region must not depend on wall-clock time"
    );
    for forbidden in [
        "p_384",
        "p_521",
        "bignum_",
        "tomont",
        "carry_s",
        "115792089210356248762697446949407573530086143415290314195533631308867097853951",
        "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319",
    ] {
        assert!(
            !region.to_lowercase().contains(forbidden),
            "wc region contains target-specific token {forbidden:?}"
        );
    }
    for token in [
        "let residual_pre_parity =",
        "fwd_wc_mod_rows rows_acc tbl_acc atoms pnum",
        "let (wc_infer_residual, wc_infer_bad_atoms) =",
        "let lookahead_close () =",
        "w_lt_lookahead_hit",
        "w_lt_lookahead_miss",
        "wc_caps ",
    ] {
        assert!(
            text.contains(token),
            "missing production wiring token {token:?}"
        );
    }
    assert!(text.contains("let fwd_split_limit = 4;;"));
}
