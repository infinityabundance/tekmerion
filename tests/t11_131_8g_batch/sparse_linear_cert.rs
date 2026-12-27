//! Native port of `tests/test_sparse_linear_cert.py` (12 tests).
//!
//! Compiles the committed native Rust prototypes `tools/sparse_linear_cert.rs`
//! and `tools/native_arith_check.rs` with `rustc` into a bounded shared temp
//! directory and exercises them directly. No Python runtime is invoked.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::support::*;

const DIGEST_PREFIX: &str = "digest=sha256:";
const MONTMUL_SYSTEM_REL: &str = "research/fixtures/sparse-linear/montmul_n4.system";
const FOLD4_SYSTEM_REL: &str = "research/fixtures/sparse-linear/fold4.system";
const MONTMUL_CERT_REL: &str = "research/fixtures/native-arith/montmul_n4.cert";

struct Tools {
    _guards: (SharedBuildGuard, SharedBuildGuard, SharedBuildGuard),
    binary: PathBuf,
    test_binary: PathBuf,
    native_binary: PathBuf,
}

fn tools() -> Tools {
    let (g1, binary) =
        shared_rustc_binary("sparse_linear_cert", "tools/sparse_linear_cert.rs", false);
    let (g2, test_binary) = shared_rustc_binary(
        "sparse_linear_cert_test",
        "tools/sparse_linear_cert.rs",
        true,
    );
    let (g3, native_binary) =
        shared_rustc_binary("native_arith_check", "tools/native_arith_check.rs", false);
    Tools {
        _guards: (g1, g2, g3),
        binary,
        test_binary,
        native_binary,
    }
}

fn run_binary(tools: &Tools, args: &[String]) -> Run {
    let mut argv = vec![tools.binary.to_string_lossy().into_owned()];
    argv.extend(args.iter().cloned());
    run_args(&argv, &repo_root(), &[])
}

fn run_native(tools: &Tools, args: &[String]) -> Run {
    let mut argv = vec![tools.native_binary.to_string_lossy().into_owned()];
    argv.extend(args.iter().cloned());
    run_args(&argv, &repo_root(), &[])
}

fn parse_kv(line: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for token in line.split_whitespace() {
        if let Some((key, value)) = token.split_once('=') {
            out.insert(key.to_string(), value.to_string());
        }
    }
    out
}

fn kv<'a>(fields: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    fields
        .get(key)
        .map(String::as_str)
        .unwrap_or_else(|| panic!("missing key {key} in {fields:?}"))
}

fn format_int_form(terms: &BTreeMap<String, i64>) -> String {
    let mut fields = vec!["0/1".to_string()];
    for (atom, value) in terms {
        if *value != 0 {
            fields.push(format!("{atom}={value}/1"));
        }
    }
    fields.join(" ")
}

fn write_int_system(path: &Path, facts: &[BTreeMap<String, i64>], target: &BTreeMap<String, i64>) {
    let mut atoms: BTreeSet<String> = target.keys().cloned().collect();
    for fact in facts {
        for atom in fact.keys() {
            atoms.insert(atom.clone());
        }
    }
    let mut lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts.len(), atoms.len()),
        format!("target {}", format_int_form(target)),
    ];
    for (index, fact) in facts.iter().enumerate() {
        lines.push(format!("fact=f{index} {}", format_int_form(fact)));
    }
    fs::write(path, format!("{}\n", lines.join("\n"))).unwrap();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fr {
    n: i64,
    d: i64,
}

fn gcd(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

impl Fr {
    fn new(n: i64, d: i64) -> Fr {
        let mut n = n;
        let mut d = d;
        if d < 0 {
            n = -n;
            d = -d;
        }
        let g = gcd(n, d);
        Fr { n: n / g, d: d / g }
    }
    fn zero() -> Fr {
        Fr { n: 0, d: 1 }
    }
    fn add(self, other: Fr) -> Fr {
        Fr::new(self.n * other.d + other.n * self.d, self.d * other.d)
    }
    fn mul_int(self, value: i64) -> Fr {
        Fr::new(self.n * value, self.d)
    }
}

fn format_rational_form(terms: &BTreeMap<String, Fr>) -> String {
    let mut fields = vec!["0/1".to_string()];
    for (atom, value) in terms {
        if value.n != 0 {
            fields.push(format!("{atom}={}/{}", value.n, value.d));
        }
    }
    fields.join(" ")
}

fn write_rational_system(
    path: &Path,
    facts: &[BTreeMap<String, Fr>],
    target: &BTreeMap<String, Fr>,
) {
    let mut atoms: BTreeSet<String> = target.keys().cloned().collect();
    for fact in facts {
        for atom in fact.keys() {
            atoms.insert(atom.clone());
        }
    }
    let mut lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts.len(), atoms.len()),
        format!("target {}", format_rational_form(target)),
    ];
    for (index, fact) in facts.iter().enumerate() {
        lines.push(format!("fact=f{index} {}", format_rational_form(fact)));
    }
    fs::write(path, format!("{}\n", lines.join("\n"))).unwrap();
}

fn generate_large_sparse(n: i64) -> (Vec<BTreeMap<String, i64>>, BTreeMap<String, i64>) {
    let mut facts = Vec::new();
    for i in 0..n {
        let mut d: BTreeMap<String, i64> = BTreeMap::new();
        d.insert(format!("x{i}"), 2);
        let next = format!("x{}", (i + 1) % n);
        *d.entry(next).or_insert(0) -= 1;
        if i % 4 == 0 {
            let key = format!("x{}", (i * 7 + 3) % n);
            *d.entry(key).or_insert(0) += 3;
        }
        if i % 5 == 0 {
            let key = format!("x{}", (i * 11 + 5) % n);
            *d.entry(key).or_insert(0) -= 2;
        }
        d.retain(|_, v| *v != 0);
        facts.push(d);
    }
    let lambdas: Vec<i64> = (0..n).map(|i| ((i * 7) % 5) - 2).collect();
    let mut target: BTreeMap<String, i64> = BTreeMap::new();
    for (coefficient, fact) in lambdas.iter().zip(facts.iter()) {
        for (atom, value) in fact {
            *target.entry(atom.clone()).or_insert(0) += coefficient * value;
        }
    }
    target.retain(|_, v| *v != 0);
    (facts, target)
}

fn generate_medium_sparse(n: i64) -> (Vec<BTreeMap<String, i64>>, BTreeMap<String, i64>) {
    let mut facts = Vec::new();
    for i in 0..n {
        let mut d: BTreeMap<String, i64> = BTreeMap::new();
        d.insert(format!("x{i}"), 2);
        let next = format!("x{}", (i + 1) % n);
        *d.entry(next).or_insert(0) -= 1;
        if i % 5 == 0 {
            let key = format!("x{}", (i + 7) % n);
            *d.entry(key).or_insert(0) += 1;
        }
        facts.push(d);
    }
    let mut target: BTreeMap<String, i64> = BTreeMap::new();
    for (i, fact) in facts.iter().enumerate() {
        let coefficient = if i % 3 == 0 { -2 } else { 1 };
        for (atom, value) in fact {
            *target.entry(atom.clone()).or_insert(0) += coefficient * value;
        }
    }
    target.retain(|_, v| *v != 0);
    (facts, target)
}

fn reseal(text: &str) -> String {
    let index = text.rfind(DIGEST_PREFIX).expect("digest prefix");
    let payload = &text[..index];
    let digest = sha256_text(payload);
    format!("{payload}{DIGEST_PREFIX}{digest}\n")
}

fn solve(
    tools: &Tools,
    tmp: &TempDir,
    system: &Path,
    solver: &str,
    extra: &[&str],
) -> (Run, Option<PathBuf>) {
    let stem = system
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("system");
    let out = tmp.path().join(format!("out_{stem}_{solver}.cert"));
    let _ = fs::remove_file(&out);
    let mut args = vec![
        "solve".to_string(),
        system.to_string_lossy().into_owned(),
        "--solver".to_string(),
        solver.to_string(),
        "--out".to_string(),
        out.to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(|s| (*s).to_string()));
    let result = run_binary(tools, &args);
    let path = if result.code == 0 { Some(out) } else { None };
    (result, path)
}

fn run_equiv(tools: &Tools, system_rel: &str, solver: &str) -> BTreeMap<String, String> {
    let system = repo_root().join(system_rel);
    let result = run_binary(
        tools,
        &[
            "equiv".to_string(),
            system.to_string_lossy().into_owned(),
            "--solver".to_string(),
            solver.to_string(),
        ],
    );
    assert_eq!(result.code, 0, "equiv {solver}: {}", result.stderr);
    parse_kv(&result.stdout)
}

#[test]
fn rust_unit_tests_pass() {
    let tools = tools();
    let result = run_args(
        &[tools.test_binary.to_string_lossy().into_owned()],
        &repo_root(),
        &[],
    );
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result
            .stdout
            .contains("test result: ok. 13 passed; 0 failed"),
        "stdout: {}",
        result.stdout
    );
}

#[test]
fn committed_montmul_fixture_is_byte_identical_and_equivalent() {
    let tools = tools();
    let tmp = TempDir::new("slc-montmul");
    let system = repo_root().join(MONTMUL_SYSTEM_REL);
    let (result, out) = solve(&tools, &tmp, &system, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let out = out.expect("certificate output");
    assert_eq!(
        fs::read(&out).unwrap(),
        fs::read(repo_root().join(MONTMUL_CERT_REL)).unwrap()
    );
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let fields = run_equiv(&tools, MONTMUL_SYSTEM_REL, solver);
        assert_eq!(kv(&fields, "same_scale"), "true", "{solver}");
        assert_eq!(kv(&fields, "same_coeffs"), "true", "{solver}");
        assert_eq!(kv(&fields, "new_verified"), "true", "{solver}");
        assert_eq!(kv(&fields, "legacy_verified"), "true", "{solver}");
    }
    let native = run_native(
        &tools,
        &["verify".to_string(), out.to_string_lossy().into_owned()],
    );
    assert_eq!(native.code, 0, "{}", native.stderr);
    assert!(
        native
            .stdout
            .contains("VERIFIED kind=scaled-linear-identity facts=124"),
        "{}",
        native.stdout
    );
}

#[test]
fn fold4_fixture_equivalent_and_native_verified() {
    let tools = tools();
    let tmp = TempDir::new("slc-fold4");
    let system = repo_root().join(FOLD4_SYSTEM_REL);
    let (result, out) = solve(&tools, &tmp, &system, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let out = out.expect("certificate output");
    let summary = parse_kv(&result.stderr);
    assert_eq!(kv(&summary, "solver"), "auto:markowitz");
    assert_eq!(kv(&summary, "blocks"), "1");
    assert_eq!(kv(&summary, "scale"), "1");
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let fields = run_equiv(&tools, FOLD4_SYSTEM_REL, solver);
        assert_eq!(kv(&fields, "same_scale"), "true", "{solver}");
        assert_eq!(kv(&fields, "same_coeffs"), "true", "{solver}");
    }
    let native = run_native(
        &tools,
        &["verify".to_string(), out.to_string_lossy().into_owned()],
    );
    assert_eq!(native.code, 0, "{}", native.stderr);
    assert!(native.stdout.contains("facts=11"), "{}", native.stdout);
    let verify = run_binary(
        &tools,
        &[
            "verify".to_string(),
            out.to_string_lossy().into_owned(),
            "--system".to_string(),
            system.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(verify.code, 0, "{}", verify.stderr);
    assert!(
        verify.stdout.contains("residual_nonzero=0"),
        "{}",
        verify.stdout
    );
}

#[test]
fn small_rational_and_integer_systems() {
    let tools = tools();
    let tmp = TempDir::new("slc-small");
    let system = tmp.path().join("small_rational.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("a".to_string(), 2), ("b".to_string(), 3)]
            .into_iter()
            .collect(),
        [("a".to_string(), 1), ("b".to_string(), -1)]
            .into_iter()
            .collect(),
    ];
    let target: BTreeMap<String, i64> = [("a".to_string(), 7), ("b".to_string(), -1)]
        .into_iter()
        .collect();
    write_int_system(&system, &facts, &target);
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let (result, out) = solve(&tools, &tmp, &system, solver, &[]);
        assert_eq!(result.code, 0, "{solver}: {}", result.stderr);
        let summary = parse_kv(&result.stderr);
        assert_eq!(kv(&summary, "scale"), "5", "{solver}");
        let out = out.unwrap();
        let text = fs::read_to_string(&out).unwrap();
        assert!(text.contains("coeff=f0 6\n"), "{}", text);
        assert!(text.contains("coeff=f1 23\n"), "{}", text);
        let native = run_native(
            &tools,
            &["verify".to_string(), out.to_string_lossy().into_owned()],
        );
        assert_eq!(native.code, 0, "{}", native.stderr);
    }
    let integral = tmp.path().join("small_integer.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("a".to_string(), 2), ("b".to_string(), 1)]
            .into_iter()
            .collect(),
        [("a".to_string(), 1), ("b".to_string(), 3)]
            .into_iter()
            .collect(),
    ];
    let target: BTreeMap<String, i64> = [("a".to_string(), 3), ("b".to_string(), 4)]
        .into_iter()
        .collect();
    write_int_system(&integral, &facts, &target);
    let (result, out) = solve(&tools, &tmp, &integral, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(kv(&parse_kv(&result.stderr), "scale"), "1");
    let text = fs::read_to_string(out.unwrap()).unwrap();
    assert!(text.contains("coeff=f0 1\n"), "{}", text);
    assert!(text.contains("coeff=f1 1\n"), "{}", text);
}

#[test]
fn rational_input_system_certificate() {
    let tools = tools();
    let tmp = TempDir::new("slc-rat");
    let system = tmp.path().join("rational_input.system");
    let facts: Vec<BTreeMap<String, Fr>> = vec![
        [
            ("a".to_string(), Fr::new(1, 2)),
            ("b".to_string(), Fr::new(1, 3)),
        ]
        .into_iter()
        .collect(),
        [
            ("a".to_string(), Fr::new(-1, 5)),
            ("b".to_string(), Fr::new(2, 7)),
        ]
        .into_iter()
        .collect(),
    ];
    let mut target: BTreeMap<String, Fr> = BTreeMap::new();
    for (coefficient, fact) in [2i64, -3].iter().zip(facts.iter()) {
        for (atom, value) in fact {
            let current = target.get(atom).copied().unwrap_or_else(Fr::zero);
            target.insert(atom.clone(), current.add(value.mul_int(*coefficient)));
        }
    }
    write_rational_system(&system, &facts, &target);
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let (result, out) = solve(&tools, &tmp, &system, solver, &[]);
        assert_eq!(result.code, 0, "{solver}: {}", result.stderr);
        let summary = parse_kv(&result.stderr);
        assert_eq!(kv(&summary, "scale"), "1", "{solver}");
        assert_eq!(kv(&summary, "residual_rows"), "2", "{solver}");
        let out = out.unwrap();
        let native = run_native(
            &tools,
            &["verify".to_string(), out.to_string_lossy().into_owned()],
        );
        assert_eq!(native.code, 0, "{}", native.stderr);
    }
}

#[test]
fn medium_and_large_sparse_systems_all_paths_agree() {
    let tools = tools();
    let tmp = TempDir::new("slc-sparse");
    let medium_path = tmp.path().join("medium20.system");
    let (facts, target) = generate_medium_sparse(20);
    write_int_system(&medium_path, &facts, &target);
    let mut certs: BTreeSet<Vec<u8>> = BTreeSet::new();
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let (result, out) = solve(&tools, &tmp, &medium_path, solver, &[]);
        assert_eq!(result.code, 0, "{solver}: {}", result.stderr);
        assert_eq!(kv(&parse_kv(&result.stderr), "residual_rows"), "20");
        let out = out.unwrap();
        certs.insert(fs::read(&out).unwrap());
        let native = run_native(
            &tools,
            &["verify".to_string(), out.to_string_lossy().into_owned()],
        );
        assert_eq!(native.code, 0, "{}", native.stderr);
    }
    assert_eq!(certs.len(), 1, "all exact paths emit identical certificate");
    let large_path = tmp.path().join("large120.system");
    let (facts, target) = generate_large_sparse(120);
    write_int_system(&large_path, &facts, &target);
    let mut large_certs: BTreeSet<Vec<u8>> = BTreeSet::new();
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let (result, out) = solve(&tools, &tmp, &large_path, solver, &[]);
        assert_eq!(result.code, 0, "{solver}: {}", result.stderr);
        let summary = parse_kv(&result.stderr);
        assert_eq!(kv(&summary, "residual_rows"), "120", "{solver}");
        if solver == "auto" {
            assert!(kv(&summary, "solver").starts_with("auto:"), "{summary:?}");
        }
        let out = out.unwrap();
        large_certs.insert(fs::read(&out).unwrap());
        let native = run_native(
            &tools,
            &["verify".to_string(), out.to_string_lossy().into_owned()],
        );
        assert_eq!(native.code, 0, "{}", native.stderr);
    }
    assert_eq!(large_certs.len(), 1);
}

#[test]
fn block_decomposition_reports_two_blocks_and_exact_certificate() {
    let tools = tools();
    let tmp = TempDir::new("slc-blocks");
    let path = tmp.path().join("blocks.system");
    let facts = vec![
        [("a0".to_string(), 2), ("a1".to_string(), 1)]
            .into_iter()
            .collect(),
        [("a0".to_string(), 1), ("a1".to_string(), 3)]
            .into_iter()
            .collect(),
        [("b0".to_string(), 2), ("b1".to_string(), 1)]
            .into_iter()
            .collect(),
        [("b0".to_string(), 1), ("b1".to_string(), 3)]
            .into_iter()
            .collect(),
    ];
    let target: BTreeMap<String, i64> = [
        ("a0".to_string(), 4),
        ("a1".to_string(), 7),
        ("b0".to_string(), 8),
        ("b1".to_string(), 14),
    ]
    .into_iter()
    .collect();
    write_int_system(&path, &facts, &target);
    let (result, out) = solve(&tools, &tmp, &path, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let summary = parse_kv(&result.stderr);
    assert_eq!(kv(&summary, "blocks"), "2");
    assert_eq!(kv(&summary, "scale"), "1");
    let out = out.unwrap();
    let native = run_native(
        &tools,
        &["verify".to_string(), out.to_string_lossy().into_owned()],
    );
    assert_eq!(native.code, 0, "{}", native.stderr);
}

#[test]
fn inconsistent_and_obstructed_systems_refused() {
    let tools = tools();
    let tmp = TempDir::new("slc-inconsistent");
    let path = tmp.path().join("inconsistent.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("x".to_string(), 4)].into_iter().collect(),
        [("y".to_string(), 2)].into_iter().collect(),
    ];
    let target: BTreeMap<String, i64> = [("x".to_string(), 1), ("z".to_string(), 1)]
        .into_iter()
        .collect();
    write_int_system(&path, &facts, &target);
    for solver in ["markowitz", "bareiss", "modular", "auto"] {
        let (result, _) = solve(&tools, &tmp, &path, solver, &[]);
        assert_eq!(result.code, 1, "{solver}");
        assert!(
            result.stderr.contains("REFUSED inconsistent:"),
            "{solver}: {}",
            result.stderr
        );
    }
    let montmul_path = repo_root().join(MONTMUL_SYSTEM_REL);
    let text = fs::read_to_string(&montmul_path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let target_line = lines[3];
    let mut retained: Vec<String> = Vec::new();
    for line in &lines[4..] {
        let rest = line.split_once(' ').map(|(_, r)| r).unwrap_or(line);
        let tokens: Vec<&str> = rest.split(' ').collect();
        let mut drop_row = false;
        for token in tokens.iter().skip(1) {
            let atom = token.split('=').next().unwrap_or("");
            if (atom.starts_with("acarry_") || atom.starts_with("borrow_")) && atom.ends_with("_7")
            {
                drop_row = true;
            }
        }
        if !drop_row {
            retained.push(rest.to_string());
        }
    }
    let mut atoms_union: BTreeSet<String> = BTreeSet::new();
    for token in target_line.split_whitespace().skip(2) {
        atoms_union.insert(token.split('=').next().unwrap_or("").to_string());
    }
    for rest in &retained {
        for token in rest.split(' ').skip(1) {
            atoms_union.insert(token.split('=').next().unwrap_or("").to_string());
        }
    }
    let dropped_path = tmp.path().join("montmul_dropped_top.system");
    let mut out_lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", retained.len(), atoms_union.len()),
        target_line.to_string(),
    ];
    for (index, rest) in retained.iter().enumerate() {
        out_lines.push(format!("fact=f{index} {rest}"));
    }
    fs::write(&dropped_path, format!("{}\n", out_lines.join("\n"))).unwrap();
    let (result, _) = solve(&tools, &tmp, &dropped_path, "auto", &[]);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("REFUSED inconsistent:"),
        "{}",
        result.stderr
    );
}

#[test]
fn nonintegral_refusal_when_integrality_required() {
    let tools = tools();
    let tmp = TempDir::new("slc-nonintegral");
    let path = tmp.path().join("nonintegral.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![[("a".to_string(), 2)].into_iter().collect()];
    let target: BTreeMap<String, i64> = [("a".to_string(), 1)].into_iter().collect();
    write_int_system(&path, &facts, &target);
    let (result, _) = solve(&tools, &tmp, &path, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(kv(&parse_kv(&result.stderr), "scale"), "2");
    let (refused, _) = solve(&tools, &tmp, &path, "auto", &["--require-integral"]);
    assert_eq!(refused.code, 1);
    assert!(
        refused
            .stderr
            .contains("REFUSED nonintegral: solution denominator D=2"),
        "{}",
        refused.stderr
    );
    let path2 = tmp.path().join("integral.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("a".to_string(), 2), ("b".to_string(), 1)]
            .into_iter()
            .collect(),
        [("a".to_string(), 1), ("b".to_string(), 3)]
            .into_iter()
            .collect(),
    ];
    let target: BTreeMap<String, i64> = [("a".to_string(), 3), ("b".to_string(), 4)]
        .into_iter()
        .collect();
    write_int_system(&path2, &facts, &target);
    let (ok, _) = solve(&tools, &tmp, &path2, "auto", &["--require-integral"]);
    assert_eq!(ok.code, 0, "{}", ok.stderr);
}

#[test]
fn exhausted_limits_are_refusals_not_acceptances() {
    let tools = tools();
    let tmp = TempDir::new("slc-limits");
    let path = tmp.path().join("elim_limit.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("a".to_string(), 2), ("b".to_string(), 1)]
            .into_iter()
            .collect(),
        [("a".to_string(), 1), ("b".to_string(), 3)]
            .into_iter()
            .collect(),
    ];
    let target: BTreeMap<String, i64> = [("a".to_string(), 3), ("b".to_string(), 4)]
        .into_iter()
        .collect();
    write_int_system(&path, &facts, &target);
    let (result, _) = solve(&tools, &tmp, &path, "markowitz", &["--max-elim", "0"]);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("REFUSED exhausted: stage=markowitz"),
        "{}",
        result.stderr
    );
    let (result, _) = solve(&tools, &tmp, &path, "bareiss", &["--max-elim", "0"]);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("REFUSED exhausted: stage=bareiss"),
        "{}",
        result.stderr
    );
}

#[test]
fn single_prime_modular_speculation_is_refused_as_exhausted() {
    let tools = tools();
    let tmp = TempDir::new("slc-prime");
    let huge = format!("1{}", "0".repeat(70));
    let path = tmp.path().join("huge_coefficient.system");
    fs::write(
        &path,
        format!(
            "tekmerion-sparse-system/v1\nclaim=A-transpose-lambda-e\ndims=1x1\ntarget 0/1 a=1/1\nfact=f0 0/1 a={huge}/1\n"
        ),
    )
    .unwrap();
    let (result, _) = solve(&tools, &tmp, &path, "modular", &["--max-primes", "1"]);
    assert_eq!(result.code, 1);
    assert!(
        result.stderr.contains("REFUSED exhausted: stage=modular"),
        "{}",
        result.stderr
    );
    let (result, out) = solve(&tools, &tmp, &path, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let out = out.unwrap();
    let native = run_native(
        &tools,
        &["verify".to_string(), out.to_string_lossy().into_owned()],
    );
    assert_eq!(native.code, 0, "{}", native.stderr);
}

#[test]
fn adversarial_corrupted_certificates_and_system_formats() {
    let tools = tools();
    let tmp = TempDir::new("slc-adversarial");
    let path = tmp.path().join("tamper_base.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("a".to_string(), 2), ("b".to_string(), 1)]
            .into_iter()
            .collect(),
        [("a".to_string(), 1), ("b".to_string(), 3)]
            .into_iter()
            .collect(),
    ];
    let target: BTreeMap<String, i64> = [("a".to_string(), 3), ("b".to_string(), 4)]
        .into_iter()
        .collect();
    write_int_system(&path, &facts, &target);
    let (result, out) = solve(&tools, &tmp, &path, "auto", &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let out = out.unwrap();
    let valid = fs::read_to_string(&out).unwrap();

    let semantic_cases = [
        (
            "wrong coefficient",
            valid.replace("coeff=f0 1\n", "coeff=f0 2\n"),
        ),
        ("wrong scale", valid.replace("scale=1\n", "scale=2\n")),
        ("wrong target", valid.replace("a=3/1", "a=4/1")),
    ];
    for (name, mutated) in semantic_cases {
        let tampered = tmp
            .path()
            .join(format!("tamper_{}.cert", name.replace(' ', "_")));
        fs::write(&tampered, reseal(&mutated)).unwrap();
        let verify = run_binary(
            &tools,
            &[
                "verify".to_string(),
                tampered.to_string_lossy().into_owned(),
                "--system".to_string(),
                path.to_string_lossy().into_owned(),
            ],
        );
        assert_eq!(verify.code, 1, "{name}");
        assert!(
            verify.stderr.contains("REFUSED verification_failed:"),
            "{name}: {}",
            verify.stderr
        );
    }

    let digest_line = valid.lines().last().unwrap().to_string();
    let replacement = if digest_line.ends_with('0') { "1" } else { "0" };
    let bad_digest = format!(
        "{}{}{}\n",
        &valid[..valid.len() - digest_line.len() - 1],
        &digest_line[..digest_line.len() - 1],
        replacement
    );
    let format_cases: Vec<(&str, String, &str)> = vec![
        ("tampered digest", bad_digest, "digest_mismatch"),
        ("crlf", valid.replace('\n', "\r\n"), "malformed"),
        (
            "missing trailing newline",
            valid[..valid.len() - 1].to_string(),
            "malformed",
        ),
        (
            "wrong header",
            valid.replacen(
                "tekmerion-native-arith-cert/v1",
                "tekmerion-native-arith-cert/v2",
                1,
            ),
            "unsupported_header",
        ),
        (
            "wrong claim",
            valid.replacen("claim=scaled-linear-identity", "claim=other", 1),
            "unsupported_claim",
        ),
        (
            "blank line",
            valid.replacen(
                "claim=scaled-linear-identity\n",
                "claim=scaled-linear-identity\n\n",
                1,
            ),
            "malformed",
        ),
        (
            "dropped coeff line",
            valid.replacen("coeff=f1 1\n", "", 1),
            "dimension_mismatch",
        ),
        (
            "extra line",
            valid.replacen(&digest_line, &format!("extra=1\n{digest_line}"), 1),
            "malformed",
        ),
        (
            "unreduced rational",
            valid.replacen("a=3/1", "a=6/2", 1),
            "malformed",
        ),
        (
            "zero term",
            valid.replacen("a=3/1", "a=0/1", 1),
            "malformed",
        ),
        (
            "unsorted atoms",
            valid.replacen("a=3/1 b=4/1", "b=4/1 a=3/1", 1),
            "malformed",
        ),
        (
            "leading-zero coefficient",
            valid.replacen("coeff=f0 1\n", "coeff=f0 01\n", 1),
            "malformed",
        ),
        (
            "negative-zero coefficient",
            valid.replacen("coeff=f0 1\n", "coeff=f0 -0\n", 1),
            "malformed",
        ),
        (
            "unknown coefficient",
            valid.replacen("coeff=f1 1\n", "coeff=f9 1\n", 1),
            "malformed",
        ),
    ];
    for (name, text, kind) in format_cases {
        let tampered = tmp
            .path()
            .join(format!("fmt_{}.cert", name.replace(' ', "_")));
        fs::write(&tampered, text).unwrap();
        let verify = run_binary(
            &tools,
            &[
                "verify".to_string(),
                tampered.to_string_lossy().into_owned(),
            ],
        );
        assert_eq!(verify.code, 1, "{name}");
        assert!(
            verify.stderr.contains(&format!("REFUSED {kind}:")),
            "{name}: {}",
            verify.stderr
        );
    }

    let valid_system = fs::read_to_string(&path).unwrap();
    let system_cases: Vec<(&str, String, &str)> = vec![
        (
            "dims mismatch",
            valid_system.replacen("dims=2x2", "dims=3x2", 1),
            "dimension_mismatch",
        ),
        (
            "system crlf",
            valid_system.replace('\n', "\r\n"),
            "malformed",
        ),
        (
            "system wrong header",
            valid_system.replacen(
                "tekmerion-sparse-system/v1",
                "tekmerion-sparse-system/v2",
                1,
            ),
            "unsupported_header",
        ),
        (
            "system wrong claim",
            valid_system.replacen("claim=A-transpose-lambda-e", "claim=other", 1),
            "unsupported_claim",
        ),
        (
            "system gap in fact ids",
            valid_system.replacen("fact=f1 ", "fact=f2 ", 1),
            "malformed",
        ),
        (
            "system double space",
            valid_system.replacen("target 0/1 ", "target 0/1  ", 1),
            "malformed",
        ),
        (
            "system unreduced rational",
            valid_system.replacen("a=3/1", "a=6/2", 1),
            "malformed",
        ),
    ];
    for (name, text, kind) in system_cases {
        let bad = tmp
            .path()
            .join(format!("badsys_{}.system", name.replace(' ', "_")));
        fs::write(&bad, text).unwrap();
        let result = run_binary(
            &tools,
            &["solve".to_string(), bad.to_string_lossy().into_owned()],
        );
        assert_eq!(result.code, 1, "{name}");
        assert!(
            result.stderr.contains(&format!("REFUSED {kind}:")),
            "{name}: {}",
            result.stderr
        );
    }

    let missing = run_binary(
        &tools,
        &[
            "solve".to_string(),
            "/nonexistent/sparse.system".to_string(),
        ],
    );
    assert_eq!(missing.code, 2);
    assert!(
        missing.stderr.contains("REFUSED io_error:"),
        "{}",
        missing.stderr
    );
    let bad_flag = run_binary(
        &tools,
        &[
            "solve".to_string(),
            path.to_string_lossy().into_owned(),
            "--solver".to_string(),
            "bogus".to_string(),
        ],
    );
    assert_eq!(bad_flag.code, 2);
    assert!(
        bad_flag.stderr.contains("REFUSED malformed:"),
        "{}",
        bad_flag.stderr
    );
    let other = tmp.path().join("other.system");
    let facts: Vec<BTreeMap<String, i64>> = vec![
        [("a".to_string(), 1)].into_iter().collect(),
        [("b".to_string(), 1)].into_iter().collect(),
    ];
    let target: BTreeMap<String, i64> = [("a".to_string(), 1), ("b".to_string(), 1)]
        .into_iter()
        .collect();
    write_int_system(&other, &facts, &target);
    let mismatch = run_binary(
        &tools,
        &[
            "verify".to_string(),
            out.to_string_lossy().into_owned(),
            "--system".to_string(),
            other.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(mismatch.code, 1);
    assert!(
        mismatch.stderr.contains("REFUSED verification_failed:"),
        "{}",
        mismatch.stderr
    );
}
