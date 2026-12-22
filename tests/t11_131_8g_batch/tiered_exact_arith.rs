//! Native port of `tests/test_tiered_exact_arith.py` (10 tests).
//!
//! Compiles the committed native Rust prototype `tools/tiered_exact_arith.rs`
//! with `rustc` into a bounded shared temp directory and exercises it directly.
//! No Python runtime is invoked.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::py_json::J;

use crate::support::*;

type Form = BTreeMap<String, BigRat>;

struct Tool {
    _guard: SharedBuildGuard,
    binary: PathBuf,
}

fn tool() -> Tool {
    let (guard, binary) =
        shared_rustc_binary("tiered_exact_arith", "tools/tiered_exact_arith.rs", false);
    Tool {
        _guard: guard,
        binary,
    }
}

fn run_tool(tool: &Tool, args: &[String]) -> Run {
    let mut argv = vec![tool.binary.to_string_lossy().into_owned()];
    argv.extend(args.iter().cloned());
    run_args(&argv, &repo_root(), &[])
}

fn run_json(tool: &Tool, args: &[String]) -> (Run, J) {
    let result = run_tool(tool, args);
    assert!(
        !result.stdout.trim().is_empty(),
        "empty stdout; stderr={}",
        result.stderr
    );
    let data = parse_j(&result.stdout);
    (result, data)
}

fn verify(tool: &Tool, system: &Path, candidates: Option<&Path>) -> J {
    let mut args = vec!["verify".to_string(), system.to_string_lossy().into_owned()];
    if let Some(candidates) = candidates {
        args.push("--candidates".to_string());
        args.push(candidates.to_string_lossy().into_owned());
    }
    args.push("--json".to_string());
    let (result, data) = run_json(tool, &args);
    assert_eq!(result.code, 0, "{}", result.stderr);
    data
}

fn fmt_form(terms: &Form) -> String {
    let mut fields = vec!["0/1".to_string()];
    for (atom, value) in terms {
        if !value.is_zero() {
            fields.push(format!("{atom}={}", value.token()));
        }
    }
    fields.join(" ")
}

fn write_system(path: &Path, facts: &[Form], target: &Form) {
    let mut atoms: std::collections::BTreeSet<String> = target.keys().cloned().collect();
    for fact in facts {
        for key in fact.keys() {
            atoms.insert(key.clone());
        }
    }
    let mut lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts.len(), atoms.len()),
        format!("target {}", fmt_form(target)),
    ];
    for (index, fact) in facts.iter().enumerate() {
        lines.push(format!("fact=f{index} {}", fmt_form(fact)));
    }
    fs::write(path, format!("{}\n", lines.join("\n"))).unwrap();
}

fn linear_target(facts: &[Form], coefficients: &[BigRat]) -> Form {
    let mut target: Form = BTreeMap::new();
    for (coefficient, fact) in coefficients.iter().zip(facts.iter()) {
        for (atom, value) in fact {
            let current = target.get(atom).cloned().unwrap_or_else(BigRat::zero);
            target.insert(atom.clone(), current.add(&coefficient.mul(value)));
        }
    }
    target.retain(|_, value| !value.is_zero());
    target
}

fn rat_i64(value: i64) -> BigRat {
    BigRat::from_i64(value)
}

fn dense_integer_system(path: &Path) {
    let n = 8i64;
    let mut facts: Vec<Form> = Vec::new();
    for i in 0..n {
        let mut terms: Form = BTreeMap::new();
        for j in 0..n {
            let mut value = ((i * 5 + j * 3) % 9) - 4;
            if value == 0 {
                value = 1;
            }
            terms.insert(format!("x{j}"), rat_i64(value));
        }
        facts.push(terms);
    }
    let coeffs: Vec<BigRat> = (0..n)
        .map(|i| {
            let mut value = (i % 5) - 2;
            if value == 0 {
                value = 1;
            }
            rat_i64(value)
        })
        .collect();
    let target = linear_target(&facts, &coeffs);
    write_system(path, &facts, &target);
}

fn wide_integer_system(path: &Path) {
    let n = 4i64;
    let base = BigInt::one().shl(70);
    let mut facts: Vec<Form> = Vec::new();
    for i in 0..n {
        let mut terms: Form = BTreeMap::new();
        for j in 0..n {
            let value = if (i + j) % 2 == 0 {
                let inner = base.add(&BigInt::from_i64(i * (1 << 12) + j));
                if (i + j) % 4 == 0 {
                    inner
                } else {
                    inner.neg()
                }
            } else {
                BigInt::one()
                    .shl(80)
                    .neg()
                    .add(&BigInt::from_i64(i * 97 - j * 13))
            };
            terms.insert(format!("y{j}"), BigRat::from_int(&value));
        }
        facts.push(terms);
    }
    let coeffs: Vec<BigRat> = (0..n).map(|i| rat_i64((i % 3) - 1)).collect();
    let target = linear_target(&facts, &coeffs);
    write_system(path, &facts, &target);
}

fn sparse_integer_system(path: &Path) {
    let n = 16i64;
    let mut facts: Vec<Form> = Vec::new();
    for i in 0..n {
        let mut terms: Form = BTreeMap::new();
        terms.insert(format!("z{i}"), rat_i64(2));
        terms.insert(format!("z{}", (i + 1) % n), rat_i64(-1));
        if i % 4 == 0 {
            let key = format!("z{}", (i + 5) % n);
            let current = terms.get(&key).cloned().unwrap_or_else(BigRat::zero);
            terms.insert(key, current.add(&rat_i64(1)));
        }
        terms.retain(|_, value| !value.is_zero());
        facts.push(terms);
    }
    let coeffs: Vec<BigRat> = (0..n)
        .map(|i| {
            let mut value = ((i * 3) % 5) - 2;
            if value == 0 {
                value = 1;
            }
            rat_i64(value)
        })
        .collect();
    let target = linear_target(&facts, &coeffs);
    write_system(path, &facts, &target);
}

fn rational_system(path: &Path) {
    let n = 8i64;
    let mut facts: Vec<Form> = Vec::new();
    for i in 0..n {
        let mut terms: Form = BTreeMap::new();
        for j in 0..n {
            let mut numerator = ((i * 3 + j * 5) % 7) - 3;
            if numerator == 0 {
                numerator = 1;
            }
            let denominator = 2 + ((i + j) % 6);
            terms.insert(
                format!("q{j}"),
                BigRat::new(BigInt::from_i64(numerator), BigInt::from_i64(denominator)),
            );
        }
        facts.push(terms);
    }
    let coeffs: Vec<BigRat> = (0..n)
        .map(|i| {
            let mut numerator = (i % 5) - 2;
            if numerator == 0 {
                numerator = 1;
            }
            let denominator = (i % 4) + 2;
            BigRat::new(BigInt::from_i64(numerator), BigInt::from_i64(denominator))
        })
        .collect();
    let target = linear_target(&facts, &coeffs);
    write_system(path, &facts, &target);
}

fn large_integer_system(path: &Path) {
    let big = BigInt::one().shl(200);
    let mut f0: Form = BTreeMap::new();
    f0.insert("a".to_string(), BigRat::from_int(&big.add(&BigInt::one())));
    f0.insert("b".to_string(), BigRat::one());
    let mut f1: Form = BTreeMap::new();
    f1.insert("a".to_string(), BigRat::one());
    f1.insert(
        "b".to_string(),
        BigRat::from_int(&big.add(&BigInt::from_i64(3))),
    );
    let facts = vec![f0, f1];
    let target = linear_target(&facts, &[rat_i64(3), rat_i64(-2)]);
    write_system(path, &facts, &target);
}

#[test]
fn rust_unit_tests_pass() {
    let tool = tool();
    let (guard, test_binary) = shared_rustc_binary(
        "tiered_exact_arith_test",
        "tools/tiered_exact_arith.rs",
        true,
    );
    let result = run_args(
        &[test_binary.to_string_lossy().into_owned()],
        &repo_root(),
        &[],
    );
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result
            .stdout
            .contains("test result: ok. 9 passed; 0 failed"),
        "stdout: {}",
        result.stdout
    );
    drop(guard);
    drop(tool);
}

#[test]
fn selftest_promotions_overflow_and_no_precision_loss() {
    let tool = tool();
    let first = run_tool(&tool, &["selftest".into(), "--json".into()]);
    let second = run_tool(&tool, &["selftest".into(), "--json".into()]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(first.stdout, second.stdout);
    let data = parse_j(&first.stdout);
    assert!(j_bool(&data, &["ok"]));
    assert!(j_i64(&data, &["checks"]) >= 13);
    let mut promotions = BTreeMap::new();
    for item in j_arr(&data, &["promotions"]) {
        promotions.insert(
            item.get_str("label").unwrap_or("").to_string(),
            item.get_str("kind").unwrap_or("").to_string(),
        );
    }
    assert_eq!(
        promotions.get("i64::MAX + 1").map(String::as_str),
        Some("wide")
    );
    assert_eq!(
        promotions.get("i128::MAX + 1").map(String::as_str),
        Some("big")
    );
}

#[test]
fn committed_sparse_linear_fixtures_equivalent_and_deterministic() {
    let tool = tool();
    for name in ["fold4.system", "montmul_n4.system"] {
        let system = repo_root()
            .join("research/fixtures/sparse-linear")
            .join(name);
        let args = vec![
            "verify".to_string(),
            system.to_string_lossy().into_owned(),
            "--json".to_string(),
        ];
        let first = run_tool(&tool, &args);
        let second = run_tool(&tool, &args);
        assert_eq!(first.code, 0, "{name}: {}", first.stderr);
        assert_eq!(first.stdout, second.stdout, "{name}");
        let data = parse_j(&first.stdout);
        let eq = j_path(&data, &["equivalence"]);
        assert!(j_bool(eq, &["all_ok"]), "{name}");
        assert!(j_bool(eq, &["int_big_vs_tiered"]), "{name}");
        assert!(j_bool(eq, &["rational_big_vs_tiered_vs_lazy"]), "{name}");
        assert!(j_bool(eq, &["arena_vs_baseline_forms"]), "{name}");
        assert!(j_bool(eq, &["layouts_vs_baseline"]), "{name}");
        assert!(j_bool(eq, &["scratch_reuse_vs_fresh"]), "{name}");
        assert!(!j_bool(eq, &["int_i64_applicable"]), "{name}");
        assert!(!j_bool(eq, &["int_i128_applicable"]), "{name}");
        assert!(
            j_str(eq, &["int_i64_reason"]).contains("does not fit"),
            "{name}"
        );
        assert!(
            j_str(eq, &["int_i128_reason"]).contains("does not fit"),
            "{name}"
        );
        let digests = j_path(&data, &["digests"]);
        assert_eq!(
            j_str(digests, &["int_big"]),
            j_str(digests, &["int_tiered"]),
            "{name}"
        );
        assert_eq!(
            j_str(digests, &["rat_big"]),
            j_str(digests, &["rat_tiered"]),
            "{name}"
        );
        assert_eq!(
            j_str(digests, &["rat_big"]),
            j_str(digests, &["rat_lazy_end"]),
            "{name}"
        );
        assert_eq!(
            j_str(digests, &["rat_big"]),
            j_str(digests, &["rat_lazy_batch8"]),
            "{name}"
        );
        assert_eq!(
            j_str(digests, &["baseline_forms"]),
            j_str(digests, &["arena"]),
            "{name}"
        );
        let layouts = j_path(&data, &["layouts"]).as_obj().unwrap();
        for (layout_name, layout) in layouts {
            assert_eq!(
                j_str(layout, &["digest"]),
                j_str(digests, &["matvec_baseline"]),
                "{name}:{layout_name}"
            );
            assert!(
                j_i64(layout, &["storage_bytes"]) > 0,
                "{name}:{layout_name}"
            );
        }
        assert!(
            j_str(j_path(&data, &["layouts", "adaptive"]), &["kind"]).starts_with("csc:"),
            "{name}"
        );
    }
}

#[test]
fn incremental_dsfb_fixtures_with_candidates() {
    let tool = tool();
    for stem in [
        "fold4_missing_terminal",
        "montmul_n4_missing_net_top",
        "montmul_n4_missing_net_top12",
    ] {
        let dir = repo_root().join("research/fixtures/incremental-dsfb");
        let system = dir.join(format!("{stem}.system"));
        let candidates = dir.join(format!("{stem}.candidates"));
        let data = verify(&tool, &system, Some(&candidates));
        assert!(j_bool(&data, &["equivalence", "all_ok"]), "{stem}");
        let candidate_rows = j_i64(&data, &["candidate_rows"]);
        assert!(candidate_rows > 0, "{stem}");
        assert_eq!(
            j_i64(&data, &["rows"]),
            j_i64(&data, &["base_rows"]) + candidate_rows,
            "{stem}"
        );
        assert_eq!(
            j_str(&data, &["digests", "matvec_adaptive"]),
            j_str(&data, &["digests", "matvec_baseline"]),
            "{stem}"
        );
        assert!(
            j_str(&data, &["layouts", "adaptive", "kind"]).starts_with("csc:"),
            "{stem}"
        );
    }
}

#[test]
fn small_systems_native_paths_and_adaptive_dense_sparse() {
    let tool = tool();
    let tmp = TempDir::new("tiered-small");

    let dense = tmp.path().join("dense_int_8.system");
    dense_integer_system(&dense);
    let data = verify(&tool, &dense, None);
    assert!(j_bool(&data, &["equivalence", "all_ok"]));
    assert!(j_bool(&data, &["equivalence", "int_i64_applicable"]));
    assert!(j_bool(&data, &["equivalence", "int_i64_checked"]));
    assert!(j_bool(&data, &["equivalence", "int_i128_applicable"]));
    assert!(j_bool(&data, &["equivalence", "int_i128_checked"]));
    assert!(j_str(&data, &["layouts", "adaptive", "kind"]).starts_with("dense:"));
    assert_eq!(
        j_str(&data, &["digests", "int_big"]),
        j_str(&data, &["digests", "int_tiered"])
    );
    assert_eq!(
        j_str(&data, &["digests", "rat_big"]),
        j_str(&data, &["digests", "rat_lazy_end"])
    );

    let wide = tmp.path().join("wide_int_4.system");
    wide_integer_system(&wide);
    let data = verify(&tool, &wide, None);
    assert!(j_bool(&data, &["equivalence", "all_ok"]));
    assert!(!j_bool(&data, &["equivalence", "int_i64_applicable"]));
    assert!(j_bool(&data, &["equivalence", "int_i128_applicable"]));
    assert!(j_bool(&data, &["equivalence", "int_i128_checked"]));
    assert_eq!(
        j_str(&data, &["digests", "int_big"]),
        j_str(&data, &["digests", "int_i128_checked"])
    );
    assert!(j_path(&data, &["digests", "int_i64_checked"]).is_null());

    let sparse = tmp.path().join("sparse_int_16.system");
    sparse_integer_system(&sparse);
    let data = verify(&tool, &sparse, None);
    assert!(j_bool(&data, &["equivalence", "all_ok"]));
    assert!(j_bool(&data, &["equivalence", "int_i64_applicable"]));
    assert!(j_str(&data, &["layouts", "adaptive", "kind"]).starts_with("csc:"));

    let rational = tmp.path().join("rational_8.system");
    rational_system(&rational);
    let data = verify(&tool, &rational, None);
    assert!(j_bool(&data, &["equivalence", "all_ok"]));
    assert!(j_bool(
        &data,
        &["equivalence", "rational_big_vs_tiered_vs_lazy"]
    ));
    assert!(j_bool(&data, &["equivalence", "arena_vs_baseline_forms"]));
    assert!(j_bool(&data, &["equivalence", "layouts_vs_baseline"]));
    assert_eq!(
        j_str(&data, &["digests", "rat_big"]),
        j_str(&data, &["digests", "rat_lazy_end"])
    );
}

#[test]
fn large_values_exact_equivalence() {
    let tool = tool();
    let tmp = TempDir::new("tiered-large");
    let path = tmp.path().join("large_int_2.system");
    large_integer_system(&path);
    let data = verify(&tool, &path, None);
    assert!(j_bool(&data, &["equivalence", "all_ok"]));
    assert!(j_bool(&data, &["equivalence", "int_big_vs_tiered"]));
    assert!(!j_bool(&data, &["equivalence", "int_i64_applicable"]));
    assert!(!j_bool(&data, &["equivalence", "int_i128_applicable"]));
}

#[test]
fn bench_subcommand_timings_digests_and_peak_rss() {
    let tool = tool();
    let system = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let (result, data) = run_json(
        &tool,
        &[
            "bench".to_string(),
            system.to_string_lossy().into_owned(),
            "--iterations".to_string(),
            "3".to_string(),
            "--warmup".to_string(),
            "1".to_string(),
            "--only".to_string(),
            "all".to_string(),
            "--json".to_string(),
        ],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(
        j_str(&data, &["schema"]),
        "tekmerion.tiered-exact-arith-bench/1"
    );
    assert!(j_i64(&data, &["process_peak_rss_kb"]) > 0);
    assert_eq!(j_str(&data, &["adaptive_choice"]), "csc");
    let modes = j_path(&data, &["modes"]);
    for mode in [
        "int_big",
        "int_tiered",
        "rat_norm",
        "rat_tiered",
        "rat_lazy_end",
        "rat_lazy_batch8",
        "baseline_forms",
        "arena",
        "layout_aos",
        "layout_soa",
        "layout_csr",
        "layout_csc",
        "layout_dense",
        "layout_adaptive",
        "matvec_fresh",
        "matvec_scratch",
    ] {
        let entry = j_path(modes, &[mode]);
        for key in ["min_ms", "median_ms", "mean_ms", "p95_ms", "max_ms"] {
            let value = entry
                .get(key)
                .and_then(J::as_f64)
                .unwrap_or_else(|| panic!("{mode}:{key} missing/non-number"));
            assert!(value >= 0.0, "{mode}:{key}={value}");
        }
    }
    assert_eq!(
        j_str(modes, &["int_big", "digest"]),
        j_str(modes, &["int_tiered", "digest"])
    );
    let rat_digest = j_str(modes, &["rat_norm", "digest"]);
    for mode in ["rat_tiered", "rat_lazy_end", "rat_lazy_batch8"] {
        assert_eq!(j_str(modes, &[mode, "digest"]), rat_digest, "{mode}");
    }
    assert_eq!(
        j_str(modes, &["baseline_forms", "digest"]),
        j_str(modes, &["arena", "digest"])
    );
    let baseline_digest = j_str(modes, &["layout_csr", "baseline_digest"]);
    for mode in [
        "layout_aos",
        "layout_soa",
        "layout_csr",
        "layout_csc",
        "layout_dense",
        "layout_adaptive",
        "matvec_fresh",
        "matvec_scratch",
    ] {
        assert_eq!(j_str(modes, &[mode, "digest"]), baseline_digest, "{mode}");
    }
    assert_eq!(
        j_str(modes, &["matvec_fresh", "digest"]),
        j_str(modes, &["matvec_scratch", "digest"])
    );
    assert!(!j_bool(modes, &["int_i64_checked", "applicable"]));
    assert!(!j_bool(modes, &["int_i128_checked", "applicable"]));

    let only = run_json(
        &tool,
        &[
            "bench".to_string(),
            system.to_string_lossy().into_owned(),
            "--iterations".to_string(),
            "1".to_string(),
            "--warmup".to_string(),
            "0".to_string(),
            "--only".to_string(),
            "layout_csr".to_string(),
            "--json".to_string(),
        ],
    )
    .1;
    let keys: Vec<String> = j_path(&only, &["modes"])
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(keys, vec!["layout_csr".to_string()]);
}

#[test]
fn bench_native_paths_on_small_dense_system() {
    let tool = tool();
    let tmp = TempDir::new("tiered-bench-dense");
    let dense = tmp.path().join("bench_dense_8.system");
    dense_integer_system(&dense);
    let dense_arg = dense.to_string_lossy().into_owned();
    let (result, data) = run_json(
        &tool,
        &[
            "bench".to_string(),
            dense_arg.clone(),
            "--iterations".to_string(),
            "2".to_string(),
            "--warmup".to_string(),
            "1".to_string(),
            "--only".to_string(),
            "int_i64_checked".to_string(),
            "--json".to_string(),
        ],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    let mode = j_path(&data, &["modes", "int_i64_checked"]);
    assert!(j_bool(mode, &["applicable"]));
    let mode_digest = mode
        .get("digest")
        .and_then(J::as_str)
        .expect("small dense int_i64 digest")
        .to_string();
    let (_, full) = run_json(
        &tool,
        &[
            "bench".to_string(),
            dense_arg,
            "--iterations".to_string(),
            "1".to_string(),
            "--warmup".to_string(),
            "0".to_string(),
            "--only".to_string(),
            "int_big".to_string(),
            "--json".to_string(),
        ],
    );
    assert_eq!(mode_digest, j_str(&full, &["modes", "int_big", "digest"]));
}

#[test]
fn malformed_inputs_and_options_are_refused() {
    let tool = tool();
    let tmp = TempDir::new("tiered-malformed");
    let good_system = "tekmerion-sparse-system/v1\n\
claim=A-transpose-lambda-e\n\
dims=1x1\n\
target 0/1 x=1/1\n\
fact=f0 0/1 x=1/1\n";
    let good_candidates = "tekmerion-incremental-candidates/v1\n\
claim=obstruction-directed-relationships\n\
count=1\n\
candidate=c0 cost=1 0/1 x=1/1\n";
    let good_system_path = tmp.path().join("good.system");
    let good_candidates_path = tmp.path().join("good.candidates");
    fs::write(&good_system_path, good_system).unwrap();
    fs::write(&good_candidates_path, good_candidates).unwrap();

    let bad_systems: Vec<(&str, String)> = vec![
        ("crlf", good_system.replace('\n', "\r\n")),
        (
            "missing_newline",
            good_system.trim_end_matches('\n').to_string(),
        ),
        (
            "bad_header",
            good_system.replacen(
                "tekmerion-sparse-system/v1",
                "tekmerion-sparse-system/v2",
                1,
            ),
        ),
        (
            "bad_claim",
            good_system.replacen("claim=A-transpose-lambda-e", "claim=other", 1),
        ),
        (
            "wrong_dims",
            good_system.replacen("dims=1x1", "dims=1x2", 1),
        ),
        (
            "blank_line",
            good_system.replacen("\ntarget", "\n\ntarget", 1),
        ),
        ("bad_fact_id", good_system.replacen("fact=f0", "fact=f1", 1)),
        ("bad_denominator", good_system.replacen("x=1/1", "x=1/0", 1)),
        (
            "noncanonical_plus",
            good_system.replacen("x=1/1", "x=+1/1", 1),
        ),
        (
            "zero_coefficient",
            good_system.replacen("x=1/1", "x=0/1", 1),
        ),
        ("negative_zero", good_system.replacen("0/1", "-0/1", 1)),
        (
            "unsorted_atoms",
            good_system.replacen("fact=f0 0/1 x=1/1", "fact=f0 0/1 y=1/1 x=1/1", 1),
        ),
        (
            "duplicate_atom",
            good_system.replacen("fact=f0 0/1 x=1/1", "fact=f0 0/1 x=1/1 x=2/1", 1),
        ),
        (
            "tab_whitespace",
            good_system.replacen("target 0/1", "target\t0/1", 1),
        ),
        (
            "double_space",
            good_system.replacen("fact=f0 0/1", "fact=f0  0/1", 1),
        ),
    ];
    for (name, text) in bad_systems {
        let path = tmp.path().join(format!("bad_{name}.system"));
        fs::write(&path, text).unwrap();
        let result = run_tool(
            &tool,
            &[
                "verify".to_string(),
                path.to_string_lossy().into_owned(),
                "--json".to_string(),
            ],
        );
        assert_ne!(result.code, 0, "{name}");
        assert!(
            result.stderr.contains("REFUSED"),
            "{name}: {}",
            result.stderr
        );
    }

    let bad_candidates: Vec<(&str, String)> = vec![
        ("crlf", good_candidates.replace('\n', "\r\n")),
        (
            "missing_newline",
            good_candidates.trim_end_matches('\n').to_string(),
        ),
        (
            "bad_header",
            good_candidates.replacen(
                "tekmerion-incremental-candidates/v1",
                "tekmerion-incremental-candidates/v2",
                1,
            ),
        ),
        (
            "bad_claim",
            good_candidates.replacen("claim=obstruction-directed-relationships", "claim=other", 1),
        ),
        (
            "count_mismatch",
            good_candidates.replacen("count=1", "count=2", 1),
        ),
        ("zero_cost", good_candidates.replacen("cost=1", "cost=0", 1)),
        (
            "leading_zero_cost",
            good_candidates.replacen("cost=1", "cost=01", 1),
        ),
        (
            "negative_cost",
            good_candidates.replacen("cost=1", "cost=-1", 1),
        ),
        (
            "bad_candidate_id",
            good_candidates.replacen("candidate=c0", "candidate=c1", 1),
        ),
        (
            "bad_denominator",
            good_candidates.replacen("x=1/1", "x=1/0", 1),
        ),
        (
            "zero_coefficient",
            good_candidates.replacen("x=1/1", "x=0/1", 1),
        ),
        (
            "missing_form",
            "tekmerion-incremental-candidates/v1\n\
claim=obstruction-directed-relationships\n\
count=1\n\
candidate=c0 cost=1\n"
                .to_string(),
        ),
        (
            "double_space",
            good_candidates.replacen("cost=1 0/1", "cost=1  0/1", 1),
        ),
    ];
    for (name, text) in bad_candidates {
        let path = tmp.path().join(format!("bad_{name}.candidates"));
        fs::write(&path, text).unwrap();
        let result = run_tool(
            &tool,
            &[
                "verify".to_string(),
                good_system_path.to_string_lossy().into_owned(),
                "--candidates".to_string(),
                path.to_string_lossy().into_owned(),
                "--json".to_string(),
            ],
        );
        assert_ne!(result.code, 0, "{name}");
        assert!(
            result.stderr.contains("REFUSED"),
            "{name}: {}",
            result.stderr
        );
    }

    let missing = run_tool(
        &tool,
        &[
            "verify".to_string(),
            tmp.path()
                .join("missing.system")
                .to_string_lossy()
                .into_owned(),
        ],
    );
    assert_ne!(missing.code, 0);
    assert!(missing.stderr.contains("REFUSED"), "{}", missing.stderr);
    let unknown_option = run_tool(
        &tool,
        &[
            "verify".to_string(),
            good_system_path.to_string_lossy().into_owned(),
            "--nope".to_string(),
        ],
    );
    assert_ne!(unknown_option.code, 0);
    assert!(unknown_option.stderr.contains("REFUSED"));
    let bad_mode = run_tool(
        &tool,
        &[
            "bench".to_string(),
            good_system_path.to_string_lossy().into_owned(),
            "--only".to_string(),
            "nope".to_string(),
        ],
    );
    assert_ne!(bad_mode.code, 0);
    assert!(bad_mode.stderr.contains("REFUSED"));
    let bad_iter = run_tool(
        &tool,
        &[
            "bench".to_string(),
            good_system_path.to_string_lossy().into_owned(),
            "--iterations".to_string(),
            "0".to_string(),
        ],
    );
    assert_ne!(bad_iter.code, 0);
    assert!(bad_iter.stderr.contains("REFUSED"));
    let missing_value = run_tool(
        &tool,
        &[
            "verify".to_string(),
            good_system_path.to_string_lossy().into_owned(),
            "--candidates".to_string(),
        ],
    );
    assert_ne!(missing_value.code, 0);
    assert!(missing_value.stderr.contains("REFUSED"));
    let _ = good_candidates_path;
}

#[test]
fn verify_deterministic_across_runs_for_generated_rational() {
    let tool = tool();
    let tmp = TempDir::new("tiered-det");
    let path = tmp.path().join("det_rational_8.system");
    rational_system(&path);
    let args = vec![
        "verify".to_string(),
        path.to_string_lossy().into_owned(),
        "--json".to_string(),
    ];
    let first = run_tool(&tool, &args);
    let second = run_tool(&tool, &args);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(sha256_text(&first.stdout), sha256_text(&second.stdout));
}
