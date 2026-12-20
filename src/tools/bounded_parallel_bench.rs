//! Native port of `tools/bounded_parallel_bench.py` (T11.131.7c).
//!
//! Bounded temporary `rustc` compile/run harness for
//! `tools/bounded_parallel.rs` across 1/2/4 workers.
//! **Not on the verdict path.**

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::bench_common::{
    find_in_path, get_path, parse_json, path_string, repo_root, run, sha256_file, temp_dir, truthy,
};
use crate::tools::py_json::J;

const TOOL_REL: &str = "tools/bounded_parallel.rs";
const DEFAULT_OUT_REL: &str = "research/receipts/xcii738-bounded-parallel-benchmark.json";
const SPARSE_FIXTURES: &[(&str, &str)] = &[
    (
        "sparse_fold4",
        "research/fixtures/sparse-linear/fold4.system",
    ),
    (
        "sparse_montmul_n4",
        "research/fixtures/sparse-linear/montmul_n4.system",
    ),
];
const INCREMENTAL_FIXTURES: &[(&str, &str, &str)] = &[
    (
        "incremental_fold4_missing_terminal",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.system",
        "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates",
    ),
    (
        "incremental_montmul_n4_missing_net_top",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top.candidates",
    ),
    (
        "incremental_montmul_n4_missing_net_top12",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.system",
        "research/fixtures/incremental-dsfb/montmul_n4_missing_net_top12.candidates",
    ),
];
const WORKERS: &[i64] = &[1, 2, 4];

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn make_block_diagonal_montmul(root: &Path, dst: &Path, copies: usize) {
    let source = root.join("research/fixtures/sparse-linear/montmul_n4.system");
    let text = fs::read_to_string(&source).expect("read montmul fixture");
    let lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    assert_eq!(lines[0], "tekmerion-sparse-system/v1");
    assert_eq!(lines[1], "claim=A-transpose-lambda-e");
    assert!(lines[3].starts_with("target "));
    let src_facts = &lines[4..];
    let mut all_facts: Vec<(String, Vec<String>)> = Vec::new();
    let mut target_terms: Vec<(Vec<String>, String)> = Vec::new();
    let mut atom_set: BTreeSet<String> = BTreeSet::new();
    let mut include_constant = false;
    for copy in 0..copies {
        let prefix = format!("b{copy}_");
        let target_body = &lines[3][7..];
        let tokens: Vec<&str> = target_body.split(' ').collect();
        let constant = tokens[0].to_string();
        if constant != "0/1" {
            include_constant = true;
        }
        let mut pieces = Vec::new();
        for token in tokens.iter().skip(1) {
            let (atom, value) = token.split_once('=').expect("target token");
            let name = format!("{prefix}{atom}");
            atom_set.insert(name.clone());
            pieces.push(format!("{name}={value}"));
        }
        target_terms.push((pieces, constant));
        for line in src_facts {
            assert!(line.starts_with("fact=f"));
            let space = line.find(' ').expect("fact space");
            let body = &line[space + 1..];
            let body_tokens: Vec<&str> = body.split(' ').collect();
            let const_value = body_tokens[0].to_string();
            if const_value != "0/1" {
                include_constant = true;
            }
            let mut terms = Vec::new();
            for token in body_tokens.iter().skip(1) {
                let (atom, value) = token.split_once('=').expect("fact token");
                let name = format!("{prefix}{atom}");
                atom_set.insert(name.clone());
                terms.push(format!("{name}={value}"));
            }
            all_facts.push((const_value, terms));
        }
    }
    let mut target_parts = vec!["0/1".to_string()];
    for (pieces, constant) in target_terms {
        if constant != "0/1" {
            target_parts[0] = constant;
        }
        let mut sorted = pieces;
        sorted.sort();
        target_parts.extend(sorted);
    }
    let columns = atom_set.len() + if include_constant { 1 } else { 0 };
    let mut out_lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", all_facts.len(), columns),
        format!("target {}", target_parts.join(" ")),
    ];
    for (index, (constant, terms)) in all_facts.iter().enumerate() {
        let body = if terms.is_empty() {
            constant.clone()
        } else {
            let mut sorted = terms.clone();
            sorted.sort();
            format!("{constant} {}", sorted.join(" "))
        };
        out_lines.push(format!("fact=f{index} {body}"));
    }
    let _ = fs::write(dst, format!("{}\n", out_lines.join("\n")));
}

fn scaling_summary(workers: &J, work_note: &J) -> J {
    let members = workers.as_obj().unwrap_or(&[]);
    let mut medians_members: Vec<(String, J)> = Vec::new();
    let mut medians: Vec<(String, f64)> = Vec::new();
    for (key, value) in members {
        let median = get_path(value, &["timing", "median_ms"])
            .and_then(J::as_f64)
            .unwrap_or(0.0);
        medians.push((key.clone(), median));
        medians_members.push((key.clone(), J::Float(median)));
    }
    let get_median = |key: &str| -> f64 {
        medians
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    };
    let base = get_median("1");
    let speedup_2 = if get_median("2") > 0.0 {
        Some(base / get_median("2"))
    } else {
        None
    };
    let speedup_4 = if get_median("4") > 0.0 {
        Some(base / get_median("4"))
    } else {
        None
    };
    let mut equivalent = true;
    let mut pool_bounds = true;
    for (key, value) in members {
        let eq = if value.get("digests_equal").is_some() {
            truthy(value.get("digests_equal"))
        } else if value.get("all_equal").is_some() {
            truthy(value.get("all_equal"))
        } else {
            true
        };
        equivalent = equivalent && eq;
        let limit = key.parse::<i64>().unwrap_or(0);
        let max_active = get_path(value, &["pool", "max_active"])
            .and_then(J::as_i64)
            .unwrap_or(i64::MAX);
        let spawned = get_path(value, &["pool", "spawned_workers"])
            .and_then(J::as_i64)
            .unwrap_or(i64::MAX);
        let reserved = get_path(value, &["pool", "reserved_worker_memory_mb"])
            .and_then(J::as_i64)
            .unwrap_or(i64::MAX);
        let budget = get_path(value, &["pool", "memory_budget_mb"])
            .and_then(J::as_i64)
            .unwrap_or(i64::MIN);
        pool_bounds = pool_bounds && max_active <= limit && spawned <= limit && reserved <= budget;
    }
    obj(vec![
        ("median_ms", J::Obj(medians_members)),
        (
            "speedup_2",
            match speedup_2 {
                Some(v) => J::Float(v),
                None => J::Null,
            },
        ),
        (
            "speedup_4",
            match speedup_4 {
                Some(v) => J::Float(v),
                None => J::Null,
            },
        ),
        ("equivalent_all", J::Bool(equivalent)),
        ("pool_bounds_all", J::Bool(pool_bounds)),
        ("work_note", work_note.clone()),
    ])
}

fn run_json(root: &Path, command: &[String]) -> Result<J, String> {
    let result = run(command, root, 600)?;
    if result.exit_code != Some(0) {
        return Err(format!(
            "command failed rc={}: {}\nstdout={}\nstderr={}",
            result.exit_code.unwrap_or(-1),
            command.join(" "),
            result.stdout_lossy(),
            result.stderr_lossy()
        ));
    }
    parse_json(&result.stdout_lossy())
}

fn bench_sparse(
    root: &Path,
    binary: &Path,
    system: &str,
    mode: &str,
    workers: i64,
    iterations: i64,
    warmup: i64,
) -> Result<J, String> {
    run_json(
        root,
        &[
            path_string(binary),
            "bench-sparse".to_string(),
            system.to_string(),
            "--mode".to_string(),
            mode.to_string(),
            "--workers".to_string(),
            workers.to_string(),
            "--iterations".to_string(),
            iterations.to_string(),
            "--warmup".to_string(),
            warmup.to_string(),
            "--json".to_string(),
        ],
    )
}

fn bench_incremental(
    root: &Path,
    binary: &Path,
    system: &str,
    candidates: &str,
    workers: i64,
    iterations: i64,
    warmup: i64,
) -> Result<J, String> {
    run_json(
        root,
        &[
            path_string(binary),
            "bench-incremental".to_string(),
            system.to_string(),
            "--candidates".to_string(),
            candidates.to_string(),
            "--schedule".to_string(),
            "cost".to_string(),
            "--workers".to_string(),
            workers.to_string(),
            "--iterations".to_string(),
            iterations.to_string(),
            "--warmup".to_string(),
            warmup.to_string(),
            "--json".to_string(),
        ],
    )
}

fn bench_strategies(
    root: &Path,
    binary: &Path,
    system: &str,
    candidates: &str,
    workers: i64,
    iterations: i64,
    warmup: i64,
) -> Result<J, String> {
    run_json(
        root,
        &[
            path_string(binary),
            "bench-strategies".to_string(),
            system.to_string(),
            "--candidates".to_string(),
            candidates.to_string(),
            "--workers".to_string(),
            workers.to_string(),
            "--iterations".to_string(),
            iterations.to_string(),
            "--warmup".to_string(),
            warmup.to_string(),
            "--json".to_string(),
        ],
    )
}

fn speedup4(scaling: &J) -> Option<f64> {
    match scaling.get("speedup_4") {
        Some(J::Null) | None => None,
        Some(value) => value.as_f64(),
    }
}

fn update_work_note(work_note: &J, kind: &str, reason: Option<&str>) -> J {
    let mut updated = work_note.clone();
    updated.insert("kind", J::str(kind));
    if let Some(reason) = reason {
        updated.insert("reason", J::str(reason));
    }
    updated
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
                eprintln!("bounded_parallel_bench: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(rustc) = find_in_path("rustc") else {
        eprintln!("rustc is not available");
        return 1;
    };
    let available_text = match fs::read_to_string("/proc/meminfo") {
        Ok(text) => text,
        Err(_) => {
            eprintln!("cannot read MemAvailable");
            return 1;
        }
    };
    let mut available_mb: Option<i64> = None;
    for line in available_text.lines() {
        if line.starts_with("MemAvailable:") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                if let Ok(kb) = parts[1].parse::<i64>() {
                    available_mb = Some(kb / 1024);
                }
            }
            break;
        }
    }
    let Some(available_mb) = available_mb else {
        eprintln!("cannot read MemAvailable");
        return 1;
    };
    let tmp = match temp_dir("t1111614_bench_") {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let result = (|| -> Result<(), String> {
        let tool = root.join(TOOL_REL);
        let binary = tmp.join("bounded_parallel");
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
        let plan_probe = run_json(
            &root,
            &[
                path_string(&binary),
                "plan".to_string(),
                "--workers".to_string(),
                "4".to_string(),
                "--memory-budget-mb".to_string(),
                "4096".to_string(),
                "--per-worker-memory-mb".to_string(),
                "1024".to_string(),
                "--heavy-cap-mb".to_string(),
                "4096".to_string(),
                "--json".to_string(),
            ],
        )?;
        let selftest = run_json(
            &root,
            &[
                path_string(&binary),
                "selftest".to_string(),
                "--json".to_string(),
            ],
        )?;
        let mut fixture_reports: Vec<J> = Vec::new();
        for (name, system) in SPARSE_FIXTURES {
            for mode in ["modular-parallel", "blocks-parallel"] {
                let mut workers_data = J::Obj(Vec::new());
                for workers in WORKERS {
                    let data =
                        bench_sparse(&root, &binary, system, mode, *workers, iterations, warmup)?;
                    workers_data.insert(&workers.to_string(), data);
                }
                let blocks = get_path(&workers_data, &["1", "blocks"])
                    .and_then(J::as_i64)
                    .unwrap_or(0);
                let work_note = if mode == "blocks-parallel" {
                    if blocks <= 1 {
                        obj(vec![
                            ("parallel_work_units", J::Int(blocks)),
                            ("kind", J::str("no_gain_null")),
                            (
                                "reason",
                                J::str("committed fixture has a single connected block; no independent block work"),
                            ),
                        ])
                    } else {
                        obj(vec![
                            ("parallel_work_units", J::Int(blocks)),
                            ("kind", J::str("block_parallel")),
                        ])
                    }
                } else {
                    let base_note = obj(vec![
                        (
                            "parallel_work_units",
                            get_path(&workers_data, &["1", "primes_evaluated"])
                                .cloned()
                                .unwrap_or(J::Int(0)),
                        ),
                        ("parallel_work_unit_kind", J::str("modular prime solves")),
                    ]);
                    let scaling = scaling_summary(&workers_data, &base_note);
                    match speedup4(&scaling) {
                        Some(v) if v < 1.5 => update_work_note(
                            &base_note,
                            "limited_scaling",
                            Some("serial CRT/reconstruction/exact-verification phase dominates over per-prime modular solves"),
                        ),
                        _ => update_work_note(&base_note, "prime_parallel", None),
                    }
                };
                let scaling = scaling_summary(&workers_data, &work_note);
                fixture_reports.push(obj(vec![
                    ("name", J::str(*name)),
                    ("system", J::str(*system)),
                    ("system_sha256", J::str(sha256_file(&root.join(system))?)),
                    ("mode", J::str(mode)),
                    ("workers", workers_data),
                    ("scaling", scaling),
                ]));
            }
        }
        for (name, system, candidates) in INCREMENTAL_FIXTURES {
            let mut candidates_data = J::Obj(Vec::new());
            for workers in WORKERS {
                let data = bench_incremental(
                    &root, &binary, system, candidates, *workers, iterations, warmup,
                )?;
                candidates_data.insert(&workers.to_string(), data);
            }
            let mod_base_note = obj(vec![(
                "parallel_work_unit_kind",
                J::str("per-step candidate dot evaluations"),
            )]);
            let mod_preview = scaling_summary(&candidates_data, &mod_base_note);
            let mod_note = match speedup4(&mod_preview) {
                Some(v) if v < 1.5 => update_work_note(
                    &mod_base_note,
                    "no_gain_null",
                    Some("candidate evaluations are tiny relative to exact state updates and worker spawn overhead"),
                ),
                _ => update_work_note(&mod_base_note, "candidate_parallel", None),
            };
            let mod_scaling = scaling_summary(&candidates_data, &mod_note);
            let mut strategy_data = J::Obj(Vec::new());
            for workers in WORKERS {
                let data = bench_strategies(
                    &root, &binary, system, candidates, *workers, iterations, warmup,
                )?;
                strategy_data.insert(&workers.to_string(), data);
            }
            let strat_base_note = obj(vec![
                (
                    "parallel_work_unit_kind",
                    J::str("independent candidate-strategy full solves"),
                ),
                ("parallel_work_units", J::Int(4)),
            ]);
            let strat_preview = scaling_summary(&strategy_data, &strat_base_note);
            let strat_note = match speedup4(&strat_preview) {
                Some(v) if v < 1.5 => update_work_note(
                    &strat_base_note,
                    "no_gain_null",
                    Some("strategy solve is too small for 4-worker thread overhead to pay off"),
                ),
                _ => update_work_note(&strat_base_note, "strategy_parallel", None),
            };
            let strat_scaling = scaling_summary(&strategy_data, &strat_note);
            fixture_reports.push(obj(vec![
                ("name", J::str(*name)),
                ("system", J::str(*system)),
                ("system_sha256", J::str(sha256_file(&root.join(system))?)),
                ("candidates", J::str(*candidates)),
                (
                    "candidates_sha256",
                    J::str(sha256_file(&root.join(candidates))?),
                ),
                ("mode", J::str("candidate-evaluation")),
                ("workers", candidates_data),
                ("scaling", mod_scaling),
            ]));
            fixture_reports.push(obj(vec![
                ("name", J::str(*name)),
                ("system", J::str(*system)),
                ("system_sha256", J::str(sha256_file(&root.join(system))?)),
                ("candidates", J::str(*candidates)),
                (
                    "candidates_sha256",
                    J::str(sha256_file(&root.join(candidates))?),
                ),
                ("mode", J::str("strategy-portfolio")),
                ("workers", strategy_data),
                ("scaling", strat_scaling),
            ]));
        }
        let synthetic_system = tmp.join("synthetic_montmul_n4_blocks4.system");
        make_block_diagonal_montmul(&root, &synthetic_system, 4);
        let mut synthetic_workers = J::Obj(Vec::new());
        for workers in WORKERS {
            let data = run_json(
                &root,
                &[
                    path_string(&binary),
                    "bench-sparse".to_string(),
                    path_string(&synthetic_system),
                    "--mode".to_string(),
                    "blocks-parallel".to_string(),
                    "--workers".to_string(),
                    workers.to_string(),
                    "--iterations".to_string(),
                    iterations.to_string(),
                    "--warmup".to_string(),
                    warmup.to_string(),
                    "--json".to_string(),
                ],
            )?;
            synthetic_workers.insert(&workers.to_string(), data);
        }
        let synthetic_base_note = obj(vec![
            ("parallel_work_units", J::Int(4)),
            ("parallel_work_unit_kind", J::str("connected blocks")),
        ]);
        let synthetic_preview = scaling_summary(&synthetic_workers, &synthetic_base_note);
        let synthetic_note = match speedup4(&synthetic_preview) {
            Some(v) if v < 1.5 => update_work_note(
                &synthetic_base_note,
                "limited_scaling",
                Some("four small block solves overlap, but serial exact final residual/form verification on the full synthetic system dominates"),
            ),
            _ => update_work_note(&synthetic_base_note, "block_parallel", None),
        };
        let synthetic_scaling = scaling_summary(&synthetic_workers, &synthetic_note);
        let synthetic_report = obj(vec![
            ("name", J::str("synthetic_montmul_n4_blocks4")),
            (
                "provenance",
                J::str("formula-generated block-diagonal concatenation of four copies of the committed research/fixtures/sparse-linear/montmul_n4.system; synthetic scaling control, not a committed fixture"),
            ),
            (
                "system_sha256",
                J::str(sha256_file(&synthetic_system)?),
            ),
            ("mode", J::str("blocks-parallel")),
            ("workers", synthetic_workers),
            ("scaling", synthetic_scaling.clone()),
        ]);
        let summarize_entry = |item: &J, include_blocks: bool| -> J {
            let scaling = item.get("scaling").unwrap();
            let kind = get_path(scaling, &["work_note", "kind"])
                .cloned()
                .unwrap_or(J::Null);
            if include_blocks {
                obj(vec![
                    (
                        "blocks",
                        get_path(item, &["workers", "1", "blocks"])
                            .cloned()
                            .unwrap_or(J::Null),
                    ),
                    (
                        "speedup_4",
                        scaling.get("speedup_4").cloned().unwrap_or(J::Null),
                    ),
                    ("kind", kind),
                ])
            } else {
                obj(vec![
                    (
                        "speedup_2",
                        scaling.get("speedup_2").cloned().unwrap_or(J::Null),
                    ),
                    (
                        "speedup_4",
                        scaling.get("speedup_4").cloned().unwrap_or(J::Null),
                    ),
                    ("kind", kind),
                ])
            }
        };
        let build_map = |mode: &str, include_blocks: bool| -> J {
            let mut map = J::Obj(Vec::new());
            for item in &fixture_reports {
                if item.get("mode").and_then(J::as_str) == Some(mode) {
                    let name = item.get("name").and_then(J::as_str).unwrap_or("");
                    map.insert(name, summarize_entry(item, include_blocks));
                }
            }
            map
        };
        let committed_summary = obj(vec![
            ("sparse_modular", build_map("modular-parallel", false)),
            ("sparse_blocks", build_map("blocks-parallel", true)),
            (
                "incremental_candidates",
                build_map("candidate-evaluation", false),
            ),
            (
                "incremental_strategies",
                build_map("strategy-portfolio", false),
            ),
        ]);
        let cpu_count = std::thread::available_parallelism()
            .map(|n| J::Int(n.get() as i64))
            .unwrap_or(J::Null);
        let report = obj(vec![
            ("schema", J::str("tekmerion.bounded-parallel-benchmark/1")),
            ("task", J::str("T11.116.14")),
            ("tool", J::str(TOOL_REL)),
            ("tool_sha256", J::str(tool_sha)),
            (
                "host",
                obj(vec![
                    ("available_memory_mb", J::Int(available_mb)),
                    ("cpu_count", cpu_count),
                ]),
            ),
            (
                "limits",
                obj(vec![
                    ("max_heavy_cap_mb", J::Int(16384)),
                    ("default_memory_budget_mb", J::Int(4096)),
                    ("default_per_worker_memory_mb", J::Int(1024)),
                    ("default_heavy_cap_mb", J::Int(4096)),
                    ("hard_max_workers", J::Int(16)),
                    (
                        "workers_measured",
                        J::Arr(WORKERS.iter().map(|w| J::Int(*w)).collect()),
                    ),
                    ("iterations", J::Int(iterations)),
                    ("warmup", J::Int(warmup)),
                ]),
            ),
            ("plan_probe_workers_4", plan_probe),
            (
                "selftest",
                obj(vec![
                    (
                        "ok",
                        selftest.get("ok").cloned().unwrap_or(J::Null),
                    ),
                    (
                        "checks",
                        selftest.get("checks").cloned().unwrap_or(J::Null),
                    ),
                ]),
            ),
            ("fixtures", J::Arr(fixture_reports)),
            ("synthetic", J::Arr(vec![synthetic_report])),
            ("summary", committed_summary.clone()),
            (
                "claims_scope",
                J::str("exact arithmetic/prototype only; no HOL Light, kernel, coverage, reserve, soundness or hardware-independent claim"),
            ),
        ]);
        let out_path = PathBuf::from(&out_arg);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let encoded = format!("{}\n", report.dumps_pretty(2, true, true));
        fs::write(&out_path, &encoded)
            .map_err(|e| format!("cannot write {}: {e}", path_string(&out_path)))?;
        println!("wrote {} bytes={}", out_arg, encoded.as_bytes().len());
        if let J::Obj(members) = &committed_summary {
            for (key, value) in members {
                println!("{key}:");
                if let J::Obj(entries) = value {
                    for (name, entry) in entries {
                        println!("  {name}: {}", entry.py_repr());
                    }
                }
            }
        }
        println!(
            "synthetic blocks: {} {}",
            synthetic_scaling
                .get("median_ms")
                .map(|v| v.py_repr())
                .unwrap_or_else(|| "None".to_string()),
            synthetic_scaling
                .get("speedup_4")
                .map(|v| v.py_repr())
                .unwrap_or_else(|| "None".to_string()),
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
