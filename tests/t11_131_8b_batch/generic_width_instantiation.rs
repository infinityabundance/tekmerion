//! Ported `test_generic_width_instantiation` (T11.131.8b).
//!
//! Checks the committed width-generic HOL statements, the committed width
//! instantiations, the native deterministic generator and the refusal harness
//! assets. No HOL Light and no Python.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::dev_corpus_generators;

use crate::support::*;

fn mont_dir() -> std::path::PathBuf {
    repo_root().join("research/dev-corpus/mont")
}

fn block<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let a = source
        .find(start)
        .unwrap_or_else(|| panic!("missing block start {start:?}"));
    let b = source[a..]
        .find(end)
        .unwrap_or_else(|| panic!("missing block end {end:?} after {start:?}"));
    &source[a..a + b]
}

fn width_values(n: u64) -> (String, String, String) {
    let r_big = BigInt::one().shl(64 * n);
    let c_val: i64 = 0x1_0000_0000i64 + (2 * n as i64 + 1);
    let c = c_val.to_string();
    let p_big = r_big.sub(&BigInt::from_i64(c_val));
    (r_big.to_string(), c, p_big.to_string())
}

fn has_long_numeral(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let length = i - start;
            let prev_ok = start == 0 || !is_word(chars[start - 1]);
            let next_ok = i >= chars.len() || !is_word(chars[i]);
            if length >= 8 && prev_ok && next_ok {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

#[test]
fn test_generic_width_generic_lemmas_are_width_and_task_generic() {
    let text = fs::read_to_string(mont_dir().join("mont_help_extra.ml")).unwrap();
    for (name, next) in [
        ("mont_coprime_shift", "let mont_coprime_r_pow2"),
        ("mont_coprime_r_pow2", "let mont_t_lt_2p_gen"),
        ("mont_t_lt_2p_gen", "let mont_select_mod_gen"),
        ("mont_select_mod_gen", "let mont_require_conv"),
        ("mont_correction_gen", "let mont_inst_correction"),
    ] {
        let body = block(&text, &format!("let {name} = prove("), next);
        assert!(body.trim_end().ends_with(";;"), "{name}");
        for forbidden in [
            "p_25519", "p_256", "p_384", "p_521", "p_sm2", "p_dev_", "dev_", "bignum_", "X0", "X1",
            "montmul",
        ] {
            assert!(!body.contains(forbidden), "{name}: forbidden {forbidden}");
        }
        assert!(!has_long_numeral(body), "concrete numeral in {name}");
    }
    let sel = block(
        &text,
        "let mont_select_mod_gen = prove(",
        "let mont_require_conv",
    );
    let corr = block(
        &text,
        "let mont_correction_gen = prove(",
        "let mont_inst_correction",
    );
    for letter in ["R", "C", "P"] {
        assert!(sel.contains(&format!(" {letter} ")), "select {letter}");
        assert!(corr.contains(&format!(" {letter} ")), "correction {letter}");
    }
    assert!(corr.contains("coprime(C,R)"));
    assert!(corr.contains("inverse_mod P R"));
}

#[test]
fn test_generic_width_widths_4_to_9_are_instantiations_not_reproofs() {
    let extra = fs::read_to_string(mont_dir().join("mont_help_extra.ml")).unwrap();
    let widths = fs::read_to_string(mont_dir().join("mont_help_widths.ml")).unwrap();
    let (r4, c4, p4) = width_values(4);
    let n4_sel = block(
        &extra,
        "let MONT_SELECT_MOD = mont_inst_select_mod",
        "let MONT_CONG_CANCEL",
    );
    let n4_corr = block(
        &extra,
        "let MONT_CORRECTION_N4 = mont_inst_correction",
        "let SUM4_WORDLIST",
    );
    for token in [
        r4.as_str(),
        c4.as_str(),
        p4.as_str(),
        "mont_inst_select_mod",
    ] {
        assert!(n4_sel.contains(token), "N4 select missing {token}");
    }
    for token in [
        r4.as_str(),
        c4.as_str(),
        p4.as_str(),
        "mont_inst_correction",
        "4",
    ] {
        assert!(n4_corr.contains(token), "N4 correction missing {token}");
    }
    for n in 5..10u64 {
        let (r, c, p) = width_values(n);
        let sel_head = format!("let MONT_SELECT_MOD_N{n} =\n  mont_inst_select_mod");
        let corr_head = format!("let MONT_CORRECTION_N{n} =\n  mont_inst_correction");
        assert!(widths.contains(&sel_head), "N{n} select head");
        assert!(widths.contains(&corr_head), "N{n} correction head");
        assert!(
            widths.contains(&format!("mont_inst_select_mod \"{r}\" \"{c}\" \"{p}\"")),
            "N{n} select instantiation"
        );
        assert!(
            widths.contains(&format!("mont_inst_correction \"{r}\" \"{c}\" \"{p}\" {n}")),
            "N{n} correction instantiation"
        );
        assert!(!widths.contains(&format!("let MONT_SELECT_MOD_N{n} = prove(")));
        assert!(!widths.contains(&format!("let MONT_CORRECTION_N{n} = prove(")));
    }
    assert_eq!(widths.matches("= prove(").count(), 40);
    assert!(widths.lines().count() < 500);
}

#[test]
fn test_generic_width_generator_is_deterministic_and_matches_committed_output() {
    let widths_path = mont_dir().join("mont_help_widths.ml");
    let before = sha256_file(&widths_path);
    let first = run_bin(
        "dev_corpus_mont_gen_mont_help_widths",
        &["--check".to_string()],
    );
    assert_eq!(first.code, 0, "{}", first.combined());
    assert_eq!(first.stderr, "");
    let second = run_bin(
        "dev_corpus_mont_gen_mont_help_widths",
        &["--check".to_string()],
    );
    assert_eq!(second.code, 0, "{}", second.combined());
    let after = sha256_file(&widths_path);
    assert_eq!(before, after);
    assert!(first.stdout.contains("gen_mont_help_widths: OK"));
    assert!(first.stdout.contains(&format!("sha256={before}")));
    assert_eq!(
        dev_corpus_generators::render_mont_help_widths(),
        fs::read_to_string(&widths_path).unwrap()
    );
}

#[test]
fn test_generic_width_refusal_harness_and_runner_are_present() {
    let harness = mont_dir().join("generic_inst_check.ml");
    let runner = mont_dir().join("run_generic_inst_check.sh");
    assert!(harness.is_file());
    assert!(runner.is_file());
    assert_ne!(
        fs::metadata(&runner).unwrap().permissions().mode() & 0o111,
        0,
        "runner must be executable"
    );
    let harness_text = fs::read_to_string(&harness).unwrap();
    for needle in [
        "expect_refusal \"select P+C!=R\"",
        "expect_refusal \"select 0<P\"",
        "expect_refusal \"correction odd C\"",
        "expect_refusal \"correction radix\"",
        "expect_refusal \"correction width\"",
        "GENERIC_INST_CHECK_OK",
    ] {
        assert!(harness_text.contains(needle), "{needle}");
    }
    let runner_text = fs::read_to_string(&runner).unwrap();
    assert!(runner_text.contains("tools/cap.sh"));
    assert!(runner_text.contains("build_mont_help.sh"));
    assert!(runner_text.contains("--timeout"));
}
