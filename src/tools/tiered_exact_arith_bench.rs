//! Native port of `tools/tiered_exact_arith_bench.py` (T11.131.7c).
//!
//! Bounded temporary `rustc` compile/run harness for `tools/tiered_exact_arith.rs`.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::bench_common::{
    find_in_path, get_path, get_path_clone, parse_json, parse_peak_rss, path_string, py_bool_j,
    py_opt_str, repo_root, run, sha256_file, temp_dir, truthy,
};
use crate::tools::big_math::{BigInt, BigRat};
use crate::tools::py_json::{self, J};

const ROOT_TOOL: &str = "tools/tiered_exact_arith.rs";
const DEFAULT_OUT_REL: &str = "research/receipts/xcii737-tiered-exact-arith-benchmark.json";

struct FixtureSpec {
    name: &'static str,
    system: &'static str,
    candidates: Option<&'static str>,
    provenance: &'static str,
}

const FIXTURES: &[FixtureSpec] = &[
    FixtureSpec {
        name: "sparse_fold4",
        system: "research/fixtures/sparse-linear/fold4.system",
        candidates: None,
        provenance: "committed fold4.system (11x26, 43 structural nonzeros); integral certificate, largest coefficient 2^448",
    },
    FixtureSpec {
        name: "sparse_montmul_n4",
        system: "research/fixtures/sparse-linear/montmul_n4.system",
        candidates: None,
        provenance: "committed montmul_n4.system (124x224, 420 structural nonzeros); integral certificate D=1",
    },
    FixtureSpec {
        name: "incremental_fold4_missing_terminal",
        system: "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        candidates: Some("research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates"),
        provenance: "committed incremental fixture: fold4 base (10x26) plus dropped f10 and decoy candidates",
    },
    FixtureSpec {
        name: "incremental_montmul_n4_missing_net_top",
        system: "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system",
        candidates: Some("research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates"),
        provenance: "committed incremental fixture: montmul_n4 base (116x218) plus 11 candidates (including decoys)",
    },
    FixtureSpec {
        name: "incremental_montmul_n4_missing_net_top12",
        system: "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system",
        candidates: Some("research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates"),
        provenance: "committed incremental fixture: montmul_n4 base (112x212) plus 12 candidates (including decoys)",
    },
];

const ISOLATED_MODES: &[&str] = &[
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
];

type Form = BTreeMap<String, BigRat>;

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
    let mut atoms: BTreeSet<String> = target.keys().cloned().collect();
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
    let _ = fs::write(path, format!("{}\n", lines.join("\n")));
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

fn small_system(path: &Path, facts: &[Form], target: &Form) -> J {
    write_system(path, facts, target);
    let system_sha = sha256_file(path).unwrap_or_default();
    obj(vec![
        ("name", J::str(path.file_stem().unwrap().to_string_lossy())),
        ("system_sha256", J::str(system_sha)),
    ])
}

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn make_small_systems(tmpdir: &Path) -> Vec<(String, String, PathBuf)> {
    let mut systems = Vec::new();
    // 1. small_dense_int_8
    {
        let n = 8i64;
        let mut facts = Vec::new();
        for i in 0..n {
            let mut terms: Form = BTreeMap::new();
            for j in 0..n {
                let mut value = ((i * 5 + j * 3) % 9) - 4;
                if value == 0 {
                    value = 1;
                }
                terms.insert(format!("x{j}"), BigRat::from_i64(value));
            }
            facts.push(terms);
        }
        let coeffs: Vec<BigRat> = (0..n)
            .map(|i| {
                let v = (i % 5) - 2;
                BigRat::from_i64(if v == 0 { 1 } else { v })
            })
            .collect();
        let target = linear_target(&facts, &coeffs);
        let path = tmpdir.join("small_dense_int_8.system");
        write_system(&path, &facts, &target);
        systems.push((
            "small_dense_int_8".to_string(),
            "formula-generated deterministic dense integer system (8x8, every cell nonzero, small coefficients)".to_string(),
            path,
        ));
    }
    // 2. small_wide_int_4
    {
        let n = 4i64;
        let base = BigInt::one().shl(70);
        let mut facts = Vec::new();
        for i in 0..n {
            let mut terms: Form = BTreeMap::new();
            for j in 0..n {
                let value = if (i + j) % 2 == 0 {
                    let raw = base.add(&BigInt::from_i64(i * (1 << 12) + j));
                    if (i + j) % 4 == 0 {
                        raw
                    } else {
                        raw.neg()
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
        let coeffs: Vec<BigRat> = (0..n).map(|i| BigRat::from_i64((i % 3) - 1)).collect();
        let target = linear_target(&facts, &coeffs);
        let path = tmpdir.join("small_wide_int_4.system");
        write_system(&path, &facts, &target);
        systems.push((
            "small_wide_int_4".to_string(),
            "formula-generated deterministic wide integer system (4x4, coefficients about 2^70..2^80, fit i128 not i64)".to_string(),
            path,
        ));
    }
    // 3. small_sparse_int_16
    {
        let n = 16i64;
        let mut facts = Vec::new();
        for i in 0..n {
            let mut terms: Form = BTreeMap::new();
            terms.insert(format!("z{i}"), BigRat::from_i64(2));
            terms.insert(format!("z{}", (i + 1) % n), BigRat::from_i64(-1));
            if i % 4 == 0 {
                let key = format!("z{}", (i + 5) % n);
                let cur = terms.get(&key).cloned().unwrap_or_else(BigRat::zero);
                terms.insert(key, cur.add(&BigRat::one()));
            }
            terms.retain(|_, v| !v.is_zero());
            facts.push(terms);
        }
        let coeffs: Vec<BigRat> = (0..n)
            .map(|i| {
                let v = ((i * 3) % 5) - 2;
                BigRat::from_i64(if v == 0 { 1 } else { v })
            })
            .collect();
        let target = linear_target(&facts, &coeffs);
        let path = tmpdir.join("small_sparse_int_16.system");
        write_system(&path, &facts, &target);
        systems.push((
            "small_sparse_int_16".to_string(),
            "formula-generated deterministic sparse integer system (16x16, banded ~14% density)"
                .to_string(),
            path,
        ));
    }
    // 4. small_rational_8
    {
        let n = 8i64;
        let mut facts = Vec::new();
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
                let num = (i % 5) - 2;
                let num = if num == 0 { 1 } else { num };
                let den = (i % 4) + 2;
                BigRat::new(BigInt::from_i64(num), BigInt::from_i64(den))
            })
            .collect();
        let target = linear_target(&facts, &coeffs);
        let path = tmpdir.join("small_rational_8.system");
        write_system(&path, &facts, &target);
        systems.push((
            "small_rational_8".to_string(),
            "formula-generated deterministic rational system (8x8, reduced denominators 2..7, dense)".to_string(),
            path,
        ));
    }
    // 5. small_large_int_2
    {
        let big = BigInt::one().shl(200);
        let mut fact0: Form = BTreeMap::new();
        fact0.insert("a".to_string(), BigRat::from_int(&big.add(&BigInt::one())));
        fact0.insert("b".to_string(), BigRat::one());
        let mut fact1: Form = BTreeMap::new();
        fact1.insert("a".to_string(), BigRat::one());
        fact1.insert(
            "b".to_string(),
            BigRat::from_int(&big.add(&BigInt::from_i64(3))),
        );
        let facts = vec![fact0, fact1];
        let target = linear_target(&facts, &[BigRat::from_i64(3), BigRat::from_i64(-2)]);
        let path = tmpdir.join("small_large_int_2.system");
        write_system(&path, &facts, &target);
        systems.push((
            "small_large_int_2".to_string(),
            "formula-generated deterministic large integer system (2x2, coefficients around 2^200)"
                .to_string(),
            path,
        ));
    }
    let _ = small_system; // helper retained for symmetry with future extensions
    systems
}

fn run_verify(
    root: &Path,
    binary: &Path,
    system: &Path,
    candidates: Option<&Path>,
) -> Result<(J, String), String> {
    let mut command = vec![
        path_string(binary),
        "verify".to_string(),
        path_string(system),
    ];
    if let Some(cands) = candidates {
        command.push("--candidates".to_string());
        command.push(path_string(cands));
    }
    command.push("--json".to_string());
    let result = run(&command, root, 300)?;
    if result.exit_code != Some(0) {
        return Err(format!(
            "verify failed for {}: rc={}\n{}\n{}",
            path_string(system),
            result.exit_code.unwrap_or(-1),
            result.stdout_lossy(),
            result.stderr_lossy()
        ));
    }
    let stdout = result.stdout_lossy();
    let parsed = parse_json(&stdout)?;
    let sha = crate::tools::sha256::hex(stdout.as_bytes());
    Ok((parsed, sha))
}

fn run_bench(
    root: &Path,
    binary: &Path,
    system: &Path,
    candidates: Option<&Path>,
    iterations: i64,
    warmup: i64,
    only: &str,
) -> Result<J, String> {
    let mut command = vec![
        path_string(binary),
        "bench".to_string(),
        path_string(system),
    ];
    if let Some(cands) = candidates {
        command.push("--candidates".to_string());
        command.push(path_string(cands));
    }
    command.extend([
        "--iterations".to_string(),
        iterations.to_string(),
        "--warmup".to_string(),
        warmup.to_string(),
        "--only".to_string(),
        only.to_string(),
        "--json".to_string(),
    ]);
    let result = run(&command, root, 600)?;
    if result.exit_code != Some(0) {
        return Err(format!(
            "bench failed for {} mode={only}: rc={}\n{}\n{}",
            path_string(system),
            result.exit_code.unwrap_or(-1),
            result.stdout_lossy(),
            result.stderr_lossy()
        ));
    }
    parse_json(&result.stdout_lossy()).map_err(|e| e.to_string())
}

fn parse_metric(stderr: &str, label: &str) -> Option<i64> {
    for line in stderr.lines() {
        if let Some(pos) = line.find(label) {
            let rest = line[pos + label.len()..].trim_start();
            let digits: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == ',')
                .filter(|c| *c != ',')
                .collect();
            if !digits.is_empty() {
                return digits.parse::<i64>().ok();
            }
        }
    }
    None
}

fn cache_metrics(root: &Path, binary: &Path, system: &Path) -> J {
    let Some(valgrind) = find_in_path("valgrind") else {
        return obj(vec![
            ("available", J::Bool(false)),
            ("tool", J::Null),
            ("reason", J::str("valgrind not present")),
            ("attempts", J::Arr(Vec::new())),
        ]);
    };
    let version = run(
        &[
            path_string(&valgrind),
            "--tool=cachegrind".to_string(),
            "--version".to_string(),
        ],
        root,
        60,
    );
    let version_line: Vec<String> = match version {
        Ok(output) => {
            let text = if !output.stdout_lossy().is_empty() {
                output.stdout_lossy()
            } else {
                output.stderr_lossy()
            };
            text.trim().lines().map(|l| l.to_string()).collect()
        }
        Err(_) => Vec::new(),
    };
    let tool_desc = version_line
        .first()
        .cloned()
        .unwrap_or_else(|| "valgrind --tool=cachegrind".to_string());
    let mut attempts: Vec<J> = Vec::new();
    let mut metrics: Option<J> = None;
    for mode in ["layout_csr", "layout_soa", "arena"] {
        let command = vec![
            path_string(&valgrind),
            "--tool=cachegrind".to_string(),
            "--cache-sim=yes".to_string(),
            "--cachegrind-out-file=/dev/null".to_string(),
            path_string(binary),
            "bench".to_string(),
            path_string(system),
            "--iterations".to_string(),
            "1".to_string(),
            "--warmup".to_string(),
            "0".to_string(),
            "--only".to_string(),
            mode.to_string(),
            "--json".to_string(),
        ];
        let mut full = vec![
            "sh".to_string(),
            "-c".to_string(),
            "ulimit -c 0; exec \"$@\"".to_string(),
            "sh".to_string(),
        ];
        full.extend(command);
        let result = match run(&full, root, 300) {
            Ok(output) => output,
            Err(error) => {
                attempts.push(obj(vec![
                    ("mode", J::str(mode)),
                    ("returncode", J::Int(1)),
                    ("stderr_excerpt", J::str(error)),
                ]));
                continue;
            }
        };
        let rc = result.exit_code.unwrap_or(-1) as i64;
        let mut attempt = obj(vec![("mode", J::str(mode)), ("returncode", J::Int(rc))]);
        if rc == 0 {
            let stderr = result.stderr_lossy();
            let mut parsed_members: Vec<(&str, J)> = Vec::new();
            for (key, label) in [
                ("i_refs", "I refs:"),
                ("i1_misses", "I1 misses:"),
                ("d_refs", "D refs:"),
                ("d1_misses", "D1 misses:"),
                ("ll_misses", "LL misses:"),
            ] {
                if let Some(value) = parse_metric(&stderr, label) {
                    parsed_members.push((key, J::Int(value)));
                }
            }
            attempt.insert(
                "metrics",
                J::Obj(
                    parsed_members
                        .into_iter()
                        .map(|(k, v)| (k.to_string(), v))
                        .collect(),
                ),
            );
            metrics = Some(obj(vec![
                ("available", J::Bool(true)),
                ("tool", J::str(&tool_desc)),
                ("system", J::str(path_string(system))),
                ("attempt", attempt.clone()),
            ]));
        } else {
            let stderr = result.stderr_lossy();
            let lines: Vec<String> = stderr
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            let excerpt = lines
                .iter()
                .find(|l| {
                    l.contains("Unrecognised instruction") || l.to_lowercase().contains("error")
                })
                .cloned()
                .or_else(|| lines.last().cloned())
                .unwrap_or_default();
            attempt.insert("stderr_excerpt", J::str(excerpt));
        }
        attempts.push(attempt);
    }
    if let Some(mut metrics) = metrics {
        metrics.insert("attempts", J::Arr(attempts));
        metrics
    } else {
        obj(vec![
            ("available", J::Bool(false)),
            ("tool", J::str(&tool_desc)),
            (
                "reason",
                J::str("cachegrind did not complete on this host; no cache-simulation metric is claimed"),
            ),
            ("attempts", J::Arr(attempts)),
        ])
    }
}

fn ratios_for(bench: &J) -> J {
    let modes = bench.get("modes");
    let median = |mode: &str| -> Option<f64> {
        let value = modes?.get(mode)?;
        if value.as_obj().is_none() {
            return None;
        }
        value.get("median_ms").and_then(J::as_f64)
    };
    let ratio = |numerator: &str, denominator: &str| -> Option<f64> {
        let a = median(numerator)?;
        let b = median(denominator)?;
        if b <= 0.0 {
            return None;
        }
        Some(a / b)
    };
    let opt = |value: Option<f64>| match value {
        Some(v) => J::Float(v),
        None => J::Null,
    };
    let mut members: Vec<(&str, J)> = vec![
        (
            "int_tiered_vs_big_speedup",
            opt(ratio("int_big", "int_tiered")),
        ),
        (
            "rat_lazy_end_vs_norm_speedup",
            opt(ratio("rat_norm", "rat_lazy_end")),
        ),
        (
            "rat_lazy_batch8_vs_norm_speedup",
            opt(ratio("rat_norm", "rat_lazy_batch8")),
        ),
        (
            "arena_vs_baseline_forms_speedup",
            opt(ratio("baseline_forms", "arena")),
        ),
        (
            "layout_csr_vs_aos_speedup",
            opt(ratio("layout_aos", "layout_csr")),
        ),
        (
            "layout_csc_vs_aos_speedup",
            opt(ratio("layout_aos", "layout_csc")),
        ),
        (
            "layout_csc_vs_soa_speedup",
            opt(ratio("layout_soa", "layout_csc")),
        ),
        (
            "layout_csr_vs_dense_speedup",
            opt(ratio("layout_dense", "layout_csr")),
        ),
        (
            "layout_adaptive_vs_dense_speedup",
            opt(ratio("layout_dense", "layout_adaptive")),
        ),
        (
            "matvec_scratch_vs_fresh_speedup",
            opt(ratio("matvec_fresh", "matvec_scratch")),
        ),
    ];
    if modes
        .and_then(|m| m.get("int_i64_checked"))
        .map(|v| v.as_obj().is_some() && truthy(v.get("applicable")))
        .unwrap_or(false)
    {
        members.push((
            "int_i64_checked_vs_tiered_speedup",
            opt(ratio("int_tiered", "int_i64_checked")),
        ));
    }
    if modes
        .and_then(|m| m.get("int_i128_checked"))
        .map(|v| v.as_obj().is_some() && truthy(v.get("applicable")))
        .unwrap_or(false)
    {
        members.push((
            "int_i128_checked_vs_tiered_speedup",
            opt(ratio("int_tiered", "int_i128_checked")),
        ));
    }
    J::Obj(
        members
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let default_out = root.join(DEFAULT_OUT_REL);
    let mut out_arg = path_string(&default_out);
    let mut iterations: i64 = 10;
    let mut warmup: i64 = 2;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                out_arg = argv[i].clone();
            }
            "--iterations" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                iterations = match argv[i].parse::<i64>() {
                    Ok(v) => v,
                    Err(_) => return 2,
                };
            }
            "--warmup" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                warmup = match argv[i].parse::<i64>() {
                    Ok(v) => v,
                    Err(_) => return 2,
                };
            }
            other => {
                eprintln!("tiered_exact_arith_bench: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(rustc) = find_in_path("rustc") else {
        eprintln!("rustc is not available");
        return 1;
    };
    let tmp = match temp_dir("t1111613_bench_") {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let result = (|| -> Result<(), String> {
        let tool = root.join(ROOT_TOOL);
        let binary = tmp.join("tiered_exact_arith");
        let compiled = run(
            &[
                path_string(&rustc),
                "--edition=2021".to_string(),
                "-O".to_string(),
                path_string(&tool),
                "-o".to_string(),
                path_string(&binary),
            ],
            &root,
            600,
        )?;
        if compiled.exit_code != Some(0) {
            return Err(format!(
                "rustc failed rc={}\n{}\n{}",
                compiled.exit_code.unwrap_or(-1),
                compiled.stdout_lossy(),
                compiled.stderr_lossy()
            ));
        }
        let tool_sha = sha256_file(&tool)?;
        let mut fixture_reports: Vec<J> = Vec::new();
        for fixture in FIXTURES {
            let system = root.join(fixture.system);
            let candidates = fixture.candidates.map(|rel| root.join(rel));
            if !system.is_file() {
                return Err(format!("missing fixture {}", path_string(&system)));
            }
            if let Some(cands) = &candidates {
                if !cands.is_file() {
                    return Err(format!("missing candidates {}", path_string(cands)));
                }
            }
            let (verify, verify_sha) = run_verify(&root, &binary, &system, candidates.as_deref())?;
            let bench = run_bench(
                &root,
                &binary,
                &system,
                candidates.as_deref(),
                iterations,
                warmup,
                "all",
            )?;
            let mut isolated_members: Vec<(String, J)> = Vec::new();
            for mode in ISOLATED_MODES {
                let isolated_data =
                    run_bench(&root, &binary, &system, candidates.as_deref(), 1, 0, mode)?;
                isolated_members.push((
                    mode.to_string(),
                    obj(vec![
                        (
                            "process_peak_rss_kb",
                            get_path_clone(&isolated_data, &["process_peak_rss_kb"]),
                        ),
                        (
                            "mode",
                            get_path(&isolated_data, &["modes", mode])
                                .cloned()
                                .unwrap_or(J::Null),
                        ),
                    ]),
                ));
            }
            fixture_reports.push(obj(vec![
                ("name", J::str(fixture.name)),
                ("system", J::str(fixture.system)),
                (
                    "candidates",
                    match fixture.candidates {
                        Some(c) => J::str(c),
                        None => J::Null,
                    },
                ),
                ("system_sha256", J::str(sha256_file(&system)?)),
                (
                    "candidates_sha256",
                    match &candidates {
                        Some(c) => J::str(sha256_file(c)?),
                        None => J::Null,
                    },
                ),
                ("provenance", J::str(fixture.provenance)),
                ("verify", verify),
                ("verify_stdout_sha256", J::str(verify_sha)),
                ("bench", bench.clone()),
                ("ratios", ratios_for(&bench)),
                ("isolated_peak_rss", J::Obj(isolated_members)),
            ]));
        }
        let mut small_reports: Vec<J> = Vec::new();
        for (name, provenance, path) in make_small_systems(&tmp) {
            let (verify, verify_sha) = run_verify(&root, &binary, &path, None)?;
            let bench = run_bench(&root, &binary, &path, None, 20, 2, "all")?;
            small_reports.push(obj(vec![
                ("name", J::str(name)),
                ("provenance", J::str(provenance)),
                ("system_sha256", J::str(sha256_file(&path)?)),
                ("verify", verify),
                ("verify_stdout_sha256", J::str(verify_sha)),
                ("bench", bench.clone()),
                ("ratios", ratios_for(&bench)),
            ]));
        }
        let fold4 = root.join("research/fixtures/sparse-linear/fold4.system");
        let cache = cache_metrics(&root, &binary, &fold4);
        let report = obj(vec![
            ("schema", J::str("tekmerion-tiered-exact-arith-report/1")),
            ("tool", J::str(ROOT_TOOL)),
            ("tool_sha256", J::str(tool_sha)),
            ("harness", J::str("tools/tiered_exact_arith_bench.py")),
            ("iterations", J::Int(iterations)),
            ("warmup", J::Int(warmup)),
            ("fixtures", J::Arr(fixture_reports.clone())),
            ("small_systems", J::Arr(small_reports.clone())),
            ("cache_metrics", cache.clone()),
            (
                "notes",
                J::Arr(vec![
                    J::str("All timings are this tool's in-process Instant measurements in milliseconds; isolated_peak_rss_kb is VmHWM from one benchmark subprocess per mode."),
                    J::str("all results are exact and compared against the arbitrary-precision string-keyed baseline; see verify.equivalence and result digests."),
                    J::str("no external crate, trusted code, HOL process, human proof file or kernel/coverage/soundness claim is involved."),
                ]),
            ),
        ]);
        let out_path = PathBuf::from(&out_arg);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let text = format!("{}\n", report.dumps_pretty(2, true, true));
        fs::write(&out_path, &text)
            .map_err(|e| format!("cannot write {}: {e}", path_string(&out_path)))?;
        println!("wrote {} bytes={}", out_arg, text.as_bytes().len());
        for item in fixture_reports.iter().chain(small_reports.iter()) {
            let bench = item.get("bench").unwrap();
            let mode_median = |mode: &str| -> f64 {
                get_path(bench, &["modes", mode, "median_ms"])
                    .and_then(J::as_f64)
                    .unwrap_or(0.0)
            };
            println!(
                "{}: rows={} cols={} nnz={} adaptive={} int_big={:.6}ms int_tiered={:.6}ms rat_norm={:.6}ms rat_lazy_end={:.6}ms baseline_forms={:.6}ms arena={:.6}ms aos={:.6}ms soa={:.6}ms csr={:.6}ms csc={:.6}ms dense={:.6}ms adaptive={:.6}ms fresh={:.6}ms scratch={:.6}ms rss={}KiB",
                item.get("name").and_then(J::as_str).unwrap_or(""),
                bench.get("rows").and_then(J::as_i64).unwrap_or(0),
                bench.get("cols").and_then(J::as_i64).unwrap_or(0),
                bench.get("nnz").and_then(J::as_i64).unwrap_or(0),
                py_opt_str(bench.get("adaptive_choice")),
                mode_median("int_big"),
                mode_median("int_tiered"),
                mode_median("rat_norm"),
                mode_median("rat_lazy_end"),
                mode_median("baseline_forms"),
                mode_median("arena"),
                mode_median("layout_aos"),
                mode_median("layout_soa"),
                mode_median("layout_csr"),
                mode_median("layout_csc"),
                mode_median("layout_dense"),
                mode_median("layout_adaptive"),
                mode_median("matvec_fresh"),
                mode_median("matvec_scratch"),
                py_opt_str(bench.get("process_peak_rss_kb")),
            );
        }
        println!(
            "cache_metrics available={} reason={}",
            py_opt_str(cache.get("available")),
            py_opt_str(cache.get("reason")),
        );
        Ok(())
    })();
    let _ = fs::remove_dir_all(&tmp);
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}
