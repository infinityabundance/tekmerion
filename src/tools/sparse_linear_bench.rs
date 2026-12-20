//! Native port of `tools/sparse_linear_bench.py` (T11.131.7c).
//!
//! Bounded temporary `rustc` compile/run harness for
//! `tools/sparse_linear_cert.rs` and `tools/native_arith_check.rs`.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::bench_common::{
    find_in_path, parse_json, parse_peak_rss, path_string, repo_root, run, sha256_file, temp_dir,
    temp_file,
};
use crate::tools::big_math::{BigInt, BigRat};
use crate::tools::py_json::J;

const TOOL_REL: &str = "tools/sparse_linear_cert.rs";
const NATIVE_REL: &str = "tools/native_arith_check.rs";
const DEFAULT_OUT_REL: &str = "research/receipts/xcii733-sparse-linear-benchmark.json";
const COMMITTED_FIXTURES: &[&str] = &[
    "research/fixtures/sparse-linear/montmul_n4.system",
    "research/fixtures/sparse-linear/fold4.system",
];

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn fmt_int(d: &BTreeMap<String, i64>) -> String {
    let mut fields = vec!["0/1".to_string()];
    for (atom, value) in d {
        if *value != 0 {
            fields.push(format!("{atom}={value}/1"));
        }
    }
    fields.join(" ")
}

fn fmt_rat(d: &BTreeMap<String, (i64, i64)>) -> String {
    let mut fields = vec!["0/1".to_string()];
    for (atom, (num, den)) in d {
        if *num != 0 {
            fields.push(format!("{atom}={num}/{den}"));
        }
    }
    fields.join(" ")
}

fn fmt_rat_big(d: &BTreeMap<String, BigRat>) -> String {
    let mut fields = vec!["0/1".to_string()];
    for (atom, value) in d {
        if !value.is_zero() {
            fields.push(format!("{atom}={}", value.token()));
        }
    }
    fields.join(" ")
}

fn make_synthetic_systems(tmpdir: &Path) -> Vec<(String, PathBuf, String)> {
    let mut systems = Vec::new();
    // Synthetic sparse 120x120.
    let n = 120i64;
    let mut facts: Vec<BTreeMap<String, i64>> = Vec::new();
    for i in 0..n {
        let mut terms: BTreeMap<String, i64> = BTreeMap::new();
        terms.insert(format!("x{i}"), 2);
        terms.insert(format!("x{}", (i + 1) % n), -1);
        if i % 4 == 0 {
            let key = format!("x{}", (i * 7 + 3) % n);
            let current = terms.get(&key).copied().unwrap_or(0);
            terms.insert(key, current + 3);
        }
        if i % 5 == 0 {
            let key = format!("x{}", (i * 11 + 5) % n);
            let current = terms.get(&key).copied().unwrap_or(0);
            terms.insert(key, current - 2);
        }
        terms.retain(|_, v| *v != 0);
        facts.push(terms);
    }
    let lambdas: Vec<i64> = (0..n).map(|i| ((i * 7) % 5) - 2).collect();
    let mut target: BTreeMap<String, i64> = BTreeMap::new();
    for (coefficient, fact) in lambdas.iter().zip(facts.iter()) {
        for (atom, value) in fact {
            *target.entry(atom.clone()).or_insert(0) += coefficient * value;
        }
    }
    target.retain(|_, v| *v != 0);
    let mut atoms: BTreeSet<String> = target.keys().cloned().collect();
    for fact in &facts {
        for key in fact.keys() {
            atoms.insert(key.clone());
        }
    }
    let mut lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts.len(), atoms.len()),
        format!("target {}", fmt_int(&target)),
    ];
    for (index, fact) in facts.iter().enumerate() {
        lines.push(format!("fact=f{index} {}", fmt_int(fact)));
    }
    let path = tmpdir.join("synthetic_sparse_120.system");
    let _ = fs::write(&path, format!("{}\n", lines.join("\n")));
    systems.push((
        "synthetic_sparse_120".to_string(),
        path,
        "formula-generated deterministic sparse system (n=120, banded + long jumps)".to_string(),
    ));
    // Synthetic rational 20x20.
    let n = 20i64;
    let mut state: u64 = 0x1234_5678_9ABC_DEF0;
    let mut next_mod = |modulus: i64| -> i64 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % (modulus as u64)) as i64
    };
    let mut facts_rat: Vec<BTreeMap<String, (i64, i64)>> = Vec::new();
    for i in 0..n {
        let mut terms_rat: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        for j in 0..n {
            if next_mod(5) == 0 {
                continue;
            }
            let denominator = 2 + next_mod(6);
            let numerator = {
                let raw = next_mod(7) - 3;
                if raw == 0 {
                    1
                } else {
                    raw
                }
            };
            let g = gcd_i64(numerator.abs(), denominator.abs());
            terms_rat.insert(format!("x{j}"), (numerator / g, denominator / g));
        }
        if terms_rat.is_empty() {
            terms_rat.insert(format!("x{i}"), (1, 1));
        }
        facts_rat.push(terms_rat);
    }
    let mut lambdas_rat: Vec<(i64, i64)> = Vec::new();
    for _ in 0..n {
        let num = {
            let raw = next_mod(5) - 2;
            if raw == 0 {
                1
            } else {
                raw
            }
        };
        let den = 1 + next_mod(3);
        lambdas_rat.push((num, den));
    }
    let mut target_frac: BTreeMap<String, BigRat> = BTreeMap::new();
    for ((num, den), fact) in lambdas_rat.iter().zip(facts_rat.iter()) {
        let coefficient = BigRat::new(BigInt::from_i64(*num), BigInt::from_i64(*den));
        for (atom, (fn_, fd)) in fact {
            let value =
                coefficient.mul(&BigRat::new(BigInt::from_i64(*fn_), BigInt::from_i64(*fd)));
            let current = target_frac.get(atom).cloned().unwrap_or_else(BigRat::zero);
            target_frac.insert(atom.clone(), current.add(&value));
        }
    }
    target_frac.retain(|_, value| !value.is_zero());
    let mut atoms_rat: BTreeSet<String> = target_frac.keys().cloned().collect();
    for fact in &facts_rat {
        for key in fact.keys() {
            atoms_rat.insert(key.clone());
        }
    }
    let mut lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts_rat.len(), atoms_rat.len()),
        format!("target {}", fmt_rat_big(&target_frac)),
    ];
    for (index, fact) in facts_rat.iter().enumerate() {
        lines.push(format!("fact=f{index} {}", fmt_rat(fact)));
    }
    let path = tmpdir.join("synthetic_rational_20.system");
    let _ = fs::write(&path, format!("{}\n", lines.join("\n")));
    systems.push((
        "synthetic_rational_20".to_string(),
        path,
        "formula-generated deterministic rational system (n=20, LCG coefficients with denominators 2..7)".to_string(),
    ));
    systems
}

fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.abs()
}

fn parse_kv(output: &str) -> J {
    let mut result = J::Obj(Vec::new());
    for token in output.split_whitespace() {
        if let Some((key, value)) = token.split_once('=') {
            result.insert(key, J::str(value));
        }
    }
    result
}

struct SystemEntry {
    name: String,
    path: PathBuf,
    display: String,
    synthetic: bool,
    provenance: Option<String>,
}

fn benchmark_system(
    root: &Path,
    tool: &Path,
    system_path: &Path,
    display_path: &str,
    synthetic: bool,
    iterations: i64,
    warmup: i64,
) -> Result<J, String> {
    let solvers = "auto,markowitz,bareiss,modular,dense,legacy";
    let (bench_iterations, bench_warmup) = if synthetic && display_path.contains("sparse_120") {
        (1, 0)
    } else {
        (iterations, warmup)
    };
    let bench_result = run(
        &[
            path_string(tool),
            "bench".to_string(),
            path_string(system_path),
            "--solvers".to_string(),
            solvers.to_string(),
            "--iterations".to_string(),
            bench_iterations.to_string(),
            "--warmup".to_string(),
            bench_warmup.to_string(),
            "--json".to_string(),
        ],
        root,
        600,
    )?;
    if bench_result.exit_code != Some(0) {
        return Err(format!(
            "bench failed for {display_path}: {}\n{}",
            bench_result.stdout_lossy(),
            bench_result.stderr_lossy()
        ));
    }
    let bench = parse_json(&bench_result.stdout_lossy())?;
    let mut equivalence: Vec<J> = Vec::new();
    for solver in ["auto", "markowitz", "bareiss", "modular"] {
        let equiv = run(
            &[
                path_string(tool),
                "equiv".to_string(),
                path_string(system_path),
                "--solver".to_string(),
                solver.to_string(),
            ],
            root,
            600,
        )?;
        let rc = equiv.exit_code.unwrap_or(-1);
        let stdout = equiv.stdout_lossy();
        let mut entry = J::Obj(Vec::new());
        entry.insert("solver", J::str(solver));
        entry.insert("returncode", J::Int(rc as i64));
        entry.insert("output", J::str(stdout.trim()));
        if rc == 0 {
            let field_text = stdout.split_once(' ').map(|(_, rest)| rest).unwrap_or("");
            entry.insert("fields", parse_kv(field_text));
        } else {
            entry.insert("stderr", J::str(equiv.stderr_lossy().trim()));
        }
        equivalence.push(entry);
    }
    let mut isolated_rss = J::Obj(Vec::new());
    for solver in ["auto", "markowitz", "bareiss", "modular", "dense"] {
        let cert_path = temp_file(".cert");
        let solved = run(
            &[
                path_string(tool),
                "solve".to_string(),
                path_string(system_path),
                "--solver".to_string(),
                solver.to_string(),
                "--out".to_string(),
                path_string(&cert_path),
            ],
            root,
            600,
        );
        let value = match solved {
            Ok(solved) if solved.exit_code == Some(0) => {
                let verified = run(
                    &[
                        path_string(tool),
                        "verify".to_string(),
                        path_string(&cert_path),
                        "--system".to_string(),
                        path_string(system_path),
                    ],
                    root,
                    600,
                );
                let verified_ok = verified.map(|v| v.exit_code == Some(0)).unwrap_or(false);
                obj(vec![
                    (
                        "peak_rss_kb",
                        match parse_peak_rss(&solved.stderr_lossy()) {
                            Some(v) => J::Int(v),
                            None => J::Null,
                        },
                    ),
                    ("verified", J::Bool(verified_ok)),
                    (
                        "certificate_sha256",
                        J::str(sha256_file(&cert_path).unwrap_or_default()),
                    ),
                ])
            }
            Ok(solved) => obj(vec![
                ("peak_rss_kb", J::Null),
                ("verified", J::Bool(false)),
                ("error", J::str(solved.stderr_lossy().trim())),
            ]),
            Err(error) => obj(vec![
                ("peak_rss_kb", J::Null),
                ("verified", J::Bool(false)),
                ("error", J::str(error)),
            ]),
        };
        let _ = fs::remove_file(&cert_path);
        isolated_rss.insert(solver, value);
    }
    isolated_rss.insert(
        "legacy",
        obj(vec![
            ("peak_rss_kb", J::Null),
            (
                "reason",
                J::str("legacy current-path finder is in-process only in `bench`; it is not exposed as an isolated CLI solve, so no isolated RSS is claimed"),
            ),
        ]),
    );
    Ok(obj(vec![
        ("system", J::str(display_path)),
        ("sha256", J::str(sha256_file(system_path)?)),
        ("rows", bench.get("rows").cloned().unwrap_or(J::Null)),
        ("cols", bench.get("cols").cloned().unwrap_or(J::Null)),
        ("nnz", bench.get("nnz").cloned().unwrap_or(J::Null)),
        (
            "in_process_bench",
            obj(vec![
                ("warmup", bench.get("warmup").cloned().unwrap_or(J::Null)),
                (
                    "iterations",
                    bench.get("iterations").cloned().unwrap_or(J::Null),
                ),
                (
                    "process_peak_rss_kb",
                    bench.get("process_peak_rss_kb").cloned().unwrap_or(J::Null),
                ),
                ("results", bench.get("results").cloned().unwrap_or(J::Null)),
            ]),
        ),
        ("equivalence_to_committed_path", J::Arr(equivalence)),
        ("isolated_cli_solve", isolated_rss),
        (
            "honest_nulls",
            J::Arr(vec![J::str(
                "legacy isolated peak_rss_kb is null: legacy finder is only measured in-process",
            )]),
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let default_out = root.join(DEFAULT_OUT_REL);
    let mut out_arg = path_string(&default_out);
    let mut iterations: i64 = 10;
    let mut warmup: i64 = 1;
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
                eprintln!("sparse_linear_bench: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(rustc) = find_in_path("rustc") else {
        eprintln!("rustc not available");
        return 1;
    };
    let tmp = match temp_dir("t1111611_") {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let result = (|| -> Result<(), String> {
        let tool_src = root.join(TOOL_REL);
        let native_src = root.join(NATIVE_REL);
        let tool_bin = tmp.join("sparse_linear_cert");
        let compile_result = run(
            &[
                path_string(&rustc),
                "--edition=2021".to_string(),
                "-O".to_string(),
                path_string(&tool_src),
                "-o".to_string(),
                path_string(&tool_bin),
            ],
            &root,
            300,
        )?;
        if compile_result.exit_code != Some(0) {
            return Err(compile_result.stderr_lossy());
        }
        let native_bin = tmp.join("native_arith_check");
        let native_compile = run(
            &[
                path_string(&rustc),
                "--edition=2021".to_string(),
                "-O".to_string(),
                path_string(&native_src),
                "-o".to_string(),
                path_string(&native_bin),
            ],
            &root,
            300,
        )?;
        if native_compile.exit_code != Some(0) {
            return Err(native_compile.stderr_lossy());
        }
        let native_digest = sha256_file(&native_src)?;
        let mut systems: Vec<SystemEntry> = Vec::new();
        for rel in COMMITTED_FIXTURES {
            let path = root.join(rel);
            if !path.is_file() {
                return Err(format!("missing committed fixture {rel}"));
            }
            systems.push(SystemEntry {
                name: path.file_stem().unwrap().to_string_lossy().to_string(),
                path,
                display: rel.to_string(),
                synthetic: false,
                provenance: None,
            });
        }
        for (name, path, provenance) in make_synthetic_systems(&tmp) {
            systems.push(SystemEntry {
                display: format!("{name}.system"),
                name,
                path,
                synthetic: true,
                provenance: Some(provenance),
            });
        }
        let mut results: Vec<J> = Vec::new();
        let mut independent_checks: Vec<J> = Vec::new();
        for entry in &systems {
            let display = entry.display.clone();
            let synthetic = entry.synthetic;
            let (iters, warm) = if synthetic && display.contains("sparse_120") {
                (1, 0)
            } else if synthetic {
                (3, 1)
            } else {
                (iterations, warmup)
            };
            let mut result = benchmark_system(
                &root,
                &tool_bin,
                &entry.path,
                &display,
                synthetic,
                iters,
                warm,
            )?;
            let _ = &entry.name;
            if let Some(prov) = &entry.provenance {
                result.insert("provenance", J::str(prov));
            }
            results.push(result);
            if !synthetic {
                let cert_path = temp_file(".cert");
                let solved = run(
                    &[
                        path_string(&tool_bin),
                        "solve".to_string(),
                        path_string(&entry.path),
                        "--solver".to_string(),
                        "auto".to_string(),
                        "--out".to_string(),
                        path_string(&cert_path),
                    ],
                    &root,
                    600,
                );
                if let Ok(solved) = solved {
                    if solved.exit_code == Some(0) {
                        let verified = run(
                            &[
                                path_string(&native_bin),
                                "verify".to_string(),
                                path_string(&cert_path),
                            ],
                            &root,
                            60,
                        );
                        if let Ok(verified) = verified {
                            independent_checks.push(obj(vec![
                                ("system", J::str(&display)),
                                (
                                    "native_arith_check_returncode",
                                    J::Int(verified.exit_code.unwrap_or(-1) as i64),
                                ),
                                (
                                    "native_arith_check_stdout",
                                    J::str(verified.stdout_lossy().trim()),
                                ),
                                ("certificate_sha256", J::str(sha256_file(&cert_path)?)),
                            ]));
                        }
                    }
                }
                let _ = fs::remove_file(&cert_path);
            }
        }
        let document = obj(vec![
            ("schema", J::str("tekmerion.sparse-linear-benchmark/1")),
            ("task", J::str("T11.116.11")),
            ("receipt", J::str("XCII.733")),
            ("tool", J::str(TOOL_REL)),
            ("tool_sha256", J::str(sha256_file(&tool_src)?)),
            ("native_arith_check_path", J::str(NATIVE_REL)),
            ("native_arith_check_sha256", J::str(native_digest)),
            (
                "measurement_note",
                J::str("in_process_bench timings are from the tool's own Instant-based bench subcommand with the stated warmup/iterations; isolated_cli_solve peak_rss_kb is VmHWM reported by a separate single-solve subprocess (includes process startup and input parsing).  No HOL/kernel timing is measured or claimed."),
            ),
            ("systems", J::Arr(results)),
            ("independent_native_checks", J::Arr(independent_checks)),
        ]);
        let out_path = PathBuf::from(&out_arg);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let text = format!("{}\n", document.dumps_pretty(2, false, true));
        fs::write(&out_path, &text)
            .map_err(|e| format!("cannot write {}: {e}", path_string(&out_path)))?;
        let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
        println!("wrote {} ({size} bytes)", out_arg);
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
