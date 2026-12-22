//! Ported `tests/test_bounded_parallel.py` (T11.131.8d).
//!
//! Compiles the standalone native `tools/bounded_parallel.rs` with `rustc`,
//! runs its built-in unit tests and exercises determinism, plan bounds,
//! committed sparse/incremental fixtures, strategy portfolios, benchmarks and
//! malformed inputs. No Python runtime and no HOL Light.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use tekmerion::tools::py_json::J;

use crate::support::*;

struct Tools {
    _tmp: TempDir,
    binary: PathBuf,
    test_binary: PathBuf,
    montmul_digest: String,
}

fn tools() -> &'static Tools {
    static TOOLS: OnceLock<Tools> = OnceLock::new();
    TOOLS.get_or_init(|| {
        let tmp = TempDir::new("bounded-parallel");
        let binary = tmp.path().join("bounded_parallel");
        let test_binary = tmp.path().join("bounded_parallel_test");
        let source = repo_root().join("tools/bounded_parallel.rs");
        compile_rust(&source, &binary, false);
        compile_rust(&source, &test_binary, true);
        let cert =
            fs::read_to_string(repo_root().join("research/fixtures/native-arith/montmul_n4.cert"))
                .unwrap();
        let montmul_digest = cert
            .trim()
            .lines()
            .last()
            .unwrap()
            .split("digest=sha256:")
            .nth(1)
            .unwrap()
            .to_string();
        Tools {
            _tmp: tmp,
            binary,
            test_binary,
            montmul_digest,
        }
    })
}

fn run_tool(args: &[&str]) -> Run {
    let output = Command::new(&tools().binary)
        .args(args)
        .current_dir(repo_root())
        .output()
        .unwrap_or_else(|e| panic!("run bounded_parallel: {e}"));
    output_to_run(output)
}

fn run_json(args: &[&str]) -> J {
    let result = run_tool(args);
    assert_eq!(result.code, 0, "{}", result.combined());
    assert!(!result.stdout.trim().is_empty(), "{}", result.stderr);
    parse_j(&result.stdout)
}

fn assert_refused(result: &Run, label: &str) {
    assert_ne!(result.code, 0, "{label}: {}", result.combined());
    assert!(
        result.stderr.contains("REFUSED"),
        "{label}: {}",
        result.combined()
    );
}

fn write_system(path: &Path, blocks: usize) {
    let mut facts = Vec::new();
    let mut target_parts: Vec<(String, i64)> = Vec::new();
    let mut atoms: BTreeSet<String> = BTreeSet::new();
    for block in 0..blocks {
        let a = format!("a{block}_0");
        let b = format!("a{block}_1");
        atoms.insert(a.clone());
        atoms.insert(b.clone());
        facts.push(format!("fact=f{} 0/1 {a}=2/1 {b}=1/1", facts.len()));
        facts.push(format!("fact=f{} 0/1 {a}=1/1 {b}=3/1", facts.len()));
        target_parts.push((a, 3));
        target_parts.push((b, -1));
    }
    target_parts.sort();
    let target = format!(
        "0/1 {}",
        target_parts
            .iter()
            .map(|(atom, coeff)| format!("{atom}={coeff}/1"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut lines = vec![
        "tekmerion-sparse-system/v1".to_string(),
        "claim=A-transpose-lambda-e".to_string(),
        format!("dims={}x{}", facts.len(), atoms.len()),
        format!("target {target}"),
    ];
    lines.extend(facts);
    fs::write(path, format!("{}\n", lines.join("\n"))).unwrap();
}

fn expected_incremental() -> Vec<(&'static str, &'static str, Vec<i64>, i64)> {
    vec![
        (
            "fold4_missing_terminal",
            "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9",
            vec![2],
            220,
        ),
        (
            "montmul_n4_missing_net_top",
            "a45084a0dc14cafbcf14da7d988795f1bd092afd8d46b634beee93edd8053199",
            vec![1, 7, 8, 6, 5, 2, 4],
            3617,
        ),
        (
            "montmul_n4_missing_net_top12",
            "c450187c5eadbd53cafd1a0e2c5f760e6f9aa0c14f3ab2363cef5aa79c38ea5d",
            vec![1, 5, 2, 3, 4, 11, 12, 10, 9, 6, 7, 8],
            3715,
        ),
    ]
}

#[test]
fn rust_unit_tests_pass() {
    let output = Command::new(&tools().test_binary)
        .output()
        .unwrap_or_else(|e| panic!("run unit tests: {e}"));
    let run = output_to_run(output);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(run.stdout.contains("test result: ok."), "{}", run.stdout);
    assert!(run.stdout.contains("0 failed"), "{}", run.stdout);
}

#[test]
fn selftest_all_checks_and_determinism() {
    let first = run_tool(&["selftest", "--json"]);
    let second = run_tool(&["selftest", "--json"]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(first.stdout, second.stdout);
    let data = parse_j(&first.stdout);
    assert_eq!(
        j_str(&data, &["schema"]),
        "tekmerion.bounded-parallel-selftest/1"
    );
    assert_eq!(j_bool(&data, &["ok"]), true);
    assert!(j_i64(&data, &["checks"]) >= 11);
    let results = j_arr(&data, &["results"]);
    for item in results {
        assert_eq!(item.get("ok").and_then(J::as_bool), Some(true), "{item:?}");
    }
    let names: BTreeSet<String> = results
        .iter()
        .map(|item| item.get("name").and_then(J::as_str).unwrap().to_string())
        .collect();
    for name in [
        "pool_deterministic_under_out_of_order_completion",
        "pool_task_local_state_no_cross_worker_leak",
        "pool_memory_reservation_within_budget",
        "sparse_modular_parallel_equals_serial",
        "sparse_multi_block_parallel_equals_serial",
        "incremental_candidate_parallel_equals_serial",
        "strategy_portfolio_ordered_equals_serial",
    ] {
        assert!(names.contains(name), "missing check {name}");
    }
}

#[test]
fn max_active_never_exceeds_limit_under_any_scheduling() {
    let tmp = TempDir::new("bp-max-active");
    let path = tmp.path().join("blocks4.system");
    write_system(&path, 4);
    for workers in [1i64, 2, 4] {
        for stagger in [None, Some("100"), Some("2000")] {
            let mut args = vec![
                "solve".to_string(),
                path.to_string_lossy().into_owned(),
                "--mode".into(),
                "blocks-parallel".into(),
                "--workers".into(),
                workers.to_string(),
            ];
            if let Some(value) = stagger {
                args.push("--stagger-test".into());
                args.push(value.into());
            }
            args.push("--json".into());
            let argv: Vec<&str> = args.iter().map(String::as_str).collect();
            let data = run_json(&argv);
            let max_active = j_i64(&data, &["pool", "max_active"]);
            assert!(max_active >= 1, "workers={workers} stagger={stagger:?}");
            assert!(
                max_active <= workers,
                "workers={workers} stagger={stagger:?} max_active={max_active}"
            );
            assert!(j_i64(&data, &["pool", "spawned_workers"]) <= workers);
        }
    }
    // The explicit test hook publishes deterministic reverse order; the
    // selftest remains byte-deterministic across repeated runs.
    let first = run_tool(&["selftest", "--json"]);
    let second = run_tool(&["selftest", "--json"]);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(first.stdout, second.stdout);
    let staggered = run_json(&[
        "solve",
        path.to_str().unwrap(),
        "--mode",
        "blocks-parallel",
        "--workers",
        "4",
        "--stagger-test",
        "300",
        "--json",
    ]);
    let order: Vec<i64> = j_arr(&staggered, &["pool", "completion_order"])
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_ne!(order, sorted);
}

#[test]
fn plan_bounds_clamp_and_fail_closed() {
    for (workers, expected) in [(1i64, 1i64), (2, 2), (4, 4), (99, 4)] {
        let w = workers.to_string();
        let plan = run_json(&[
            "plan",
            "--workers",
            &w,
            "--available-memory-mb",
            &(43 * 1024).to_string(),
            "--memory-budget-mb",
            "4096",
            "--per-worker-memory-mb",
            "1024",
            "--heavy-cap-mb",
            "4096",
            "--json",
        ]);
        assert_eq!(j_i64(&plan, &["max_workers"]), expected);
        assert_eq!(j_bool(&plan, &["clamped"]), workers > 4);
        assert!(
            j_i64(&plan, &["max_workers"]) * j_i64(&plan, &["per_worker_memory_mb"])
                <= j_i64(&plan, &["memory_budget_mb"])
        );
    }
    let over = run_tool(&[
        "plan",
        "--workers",
        "4",
        "--memory-budget-mb",
        "16385",
        "--json",
    ]);
    assert_refused(&over, "over budget");
    let over_heavy = run_tool(&[
        "plan",
        "--workers",
        "4",
        "--heavy-cap-mb",
        "16385",
        "--json",
    ]);
    assert_refused(&over_heavy, "over heavy cap");
    let low_mem = run_tool(&[
        "plan",
        "--workers",
        "4",
        "--available-memory-mb",
        "12287",
        "--memory-budget-mb",
        "4096",
        "--heavy-cap-mb",
        "4096",
        "--json",
    ]);
    assert_refused(&low_mem, "low memory");
    let bad_per = run_tool(&[
        "plan",
        "--workers",
        "4",
        "--per-worker-memory-mb",
        "8192",
        "--memory-budget-mb",
        "4096",
        "--json",
    ]);
    assert_refused(&bad_per, "bad per worker");
    let zero_workers = run_tool(&["plan", "--workers", "0", "--json"]);
    assert_refused(&zero_workers, "zero workers");
}

#[test]
fn sparse_committed_fixtures_parallel_serial_equivalence() {
    let sparse = repo_root().join("research/fixtures/sparse-linear");
    let fixtures = vec![
        (
            "fold4.system",
            "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9".to_string(),
        ),
        ("montmul_n4.system", tools().montmul_digest.clone()),
    ];
    for (name, expected_digest) in fixtures {
        let system = sparse.join(name);
        for mode in ["modular-parallel", "blocks-parallel"] {
            for workers in [1i64, 2, 4] {
                let data = run_json(&[
                    "solve",
                    system.to_str().unwrap(),
                    "--mode",
                    mode,
                    "--workers",
                    &workers.to_string(),
                    "--memory-budget-mb",
                    "4096",
                    "--per-worker-memory-mb",
                    "1024",
                    "--heavy-cap-mb",
                    "4096",
                    "--json",
                ]);
                assert_eq!(
                    j_str(&data, &["schema"]),
                    "tekmerion.bounded-parallel-sparse/1"
                );
                assert_eq!(
                    j_str(&data, &["digest"]),
                    expected_digest,
                    "{name}/{mode}/{workers}"
                );
                assert_eq!(
                    j_str(&data, &["serial_auto_digest"]),
                    expected_digest,
                    "{name}/{mode}/{workers}"
                );
                for flag in [
                    "digests_equal_auto",
                    "evidence_equal_auto",
                    "digests_equal_modular",
                    "evidence_equal_modular",
                ] {
                    assert_eq!(
                        j_bool(&data, &[flag]),
                        true,
                        "{name}/{mode}/{workers}: {flag}"
                    );
                }
                assert_eq!(j_i64(&data, &["blocks"]), 1);
                assert!(j_i64(&data, &["pool", "max_active"]) <= workers);
                assert!(j_i64(&data, &["pool", "spawned_workers"]) <= workers);
                assert!(
                    j_i64(&data, &["pool", "reserved_worker_memory_mb"])
                        <= j_i64(&data, &["pool", "memory_budget_mb"])
                );
                if mode == "modular-parallel" {
                    assert_eq!(j_i64(&data, &["primes_used"]), 8);
                    assert_eq!(j_i64(&data, &["primes_evaluated"]), 8);
                }
                assert!(j_i64(&data, &["workers_effective"]) <= workers);
            }
        }
    }
}

#[test]
fn sparse_multi_block_parallel_and_stagger_determinism() {
    let tmp = TempDir::new("bp-multiblock");
    let path = tmp.path().join("blocks4.system");
    write_system(&path, 4);
    let mut digests = BTreeSet::new();
    for workers in [1i64, 2, 4] {
        let mut args = vec![
            "solve".to_string(),
            path.to_string_lossy().into_owned(),
            "--mode".into(),
            "blocks-parallel".into(),
            "--workers".into(),
            workers.to_string(),
        ];
        if workers >= 2 {
            args.push("--stagger-test".into());
            args.push("2000".into());
        }
        args.push("--json".into());
        let argv: Vec<&str> = args.iter().map(String::as_str).collect();
        let data = run_json(&argv);
        assert_eq!(j_bool(&data, &["digests_equal_auto"]), true);
        assert_eq!(j_bool(&data, &["evidence_equal_auto"]), true);
        assert_eq!(j_i64(&data, &["blocks"]), 4);
        assert!(j_i64(&data, &["pool", "max_active"]) <= workers);
        assert!(j_i64(&data, &["pool", "spawned_workers"]) <= workers);
        if workers >= 2 {
            assert!(j_i64(&data, &["pool", "max_active"]) >= 2);
        }
        digests.insert(j_str(&data, &["digest"]).to_string());
    }
    assert_eq!(digests.len(), 1);
    let staggered = run_json(&[
        "solve",
        path.to_str().unwrap(),
        "--mode",
        "blocks-parallel",
        "--workers",
        "4",
        "--stagger-test",
        "300",
        "--json",
    ]);
    assert_eq!(j_bool(&staggered, &["digests_equal_auto"]), true);
    assert!(digests.contains(j_str(&staggered, &["digest"])));
    let order: Vec<i64> = j_arr(&staggered, &["pool", "completion_order"])
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_ne!(order, sorted);
}

#[test]
fn worker_clamp_and_memory_refusal_in_solve() {
    let system = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let clamped = run_json(&[
        "solve",
        system.to_str().unwrap(),
        "--mode",
        "modular-parallel",
        "--workers",
        "99",
        "--available-memory-mb",
        &(43 * 1024).to_string(),
        "--memory-budget-mb",
        "4096",
        "--per-worker-memory-mb",
        "1024",
        "--heavy-cap-mb",
        "4096",
        "--json",
    ]);
    assert_eq!(j_i64(&clamped, &["workers_requested"]), 99);
    assert_eq!(j_i64(&clamped, &["workers_effective"]), 4);
    assert!(j_i64(&clamped, &["pool", "spawned_workers"]) <= 4);
    let over = run_tool(&[
        "solve",
        system.to_str().unwrap(),
        "--mode",
        "modular-parallel",
        "--workers",
        "4",
        "--memory-budget-mb",
        "16385",
        "--json",
    ]);
    assert_refused(&over, "over budget");
    let low = run_tool(&[
        "solve",
        system.to_str().unwrap(),
        "--mode",
        "modular-parallel",
        "--workers",
        "4",
        "--available-memory-mb",
        "1000",
        "--json",
    ]);
    assert_refused(&low, "low memory");
}

#[test]
fn incremental_committed_fixtures_parallel_serial_equivalence() {
    let dsfb = repo_root().join("research/fixtures/incremental-dsfb");
    for (stem, expected_digest, expected_accepted, expected_terms) in expected_incremental() {
        let system = dsfb.join(format!("{stem}.system"));
        let candidates = dsfb.join(format!("{stem}.candidates"));
        for workers in [1i64, 2, 4] {
            let data = run_json(&[
                "incremental",
                system.to_str().unwrap(),
                "--candidates",
                candidates.to_str().unwrap(),
                "--schedule",
                "cost",
                "--workers",
                &workers.to_string(),
                "--memory-budget-mb",
                "4096",
                "--per-worker-memory-mb",
                "1024",
                "--heavy-cap-mb",
                "4096",
                "--json",
            ]);
            assert_eq!(
                j_str(&data, &["schema"]),
                "tekmerion.bounded-parallel-incremental/1"
            );
            assert_eq!(j_str(&data, &["digest"]), expected_digest);
            assert_eq!(j_str(&data, &["reference_digest"]), expected_digest);
            for flag in ["digests_equal", "evidence_equal", "verified"] {
                assert_eq!(j_bool(&data, &[flag]), true, "{stem}/{workers}: {flag}");
            }
            let accepted: Vec<i64> = j_arr(&data, &["accepted"])
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            assert_eq!(accepted, expected_accepted);
            assert_eq!(j_i64(&data, &["ops_total_terms"]), expected_terms);
            assert!(j_i64(&data, &["pool", "max_active"]) <= workers);
            assert!(j_i64(&data, &["pool", "spawned_workers"]) <= workers);
            assert!(
                j_i64(&data, &["pool", "reserved_worker_memory_mb"])
                    <= j_i64(&data, &["pool", "memory_budget_mb"])
            );
        }
    }
}

#[test]
fn incremental_stagger_completion_order_does_not_change_evidence() {
    let dsfb = repo_root().join("research/fixtures/incremental-dsfb");
    let system = dsfb.join("montmul_n4_missing_net_top12.system");
    let candidates = dsfb.join("montmul_n4_missing_net_top12.candidates");
    let base = [
        "incremental",
        system.to_str().unwrap(),
        "--candidates",
        candidates.to_str().unwrap(),
        "--schedule",
        "cost",
        "--workers",
        "4",
        "--json",
    ];
    let normal = run_json(&base);
    let mut staggered_args = base.to_vec();
    staggered_args.insert(staggered_args.len() - 1, "--stagger-test");
    staggered_args.insert(staggered_args.len() - 1, "300");
    let staggered = run_json(&staggered_args);
    assert_eq!(j_str(&normal, &["digest"]), j_str(&staggered, &["digest"]));
    assert_eq!(
        j_str(&normal, &["evidence_digest"]),
        j_str(&staggered, &["evidence_digest"])
    );
    assert_eq!(
        j_arr(&normal, &["accepted"]),
        j_arr(&staggered, &["accepted"])
    );
    assert_eq!(j_bool(&staggered, &["evidence_equal"]), true);
    let order: Vec<i64> = j_arr(&staggered, &["pool", "completion_order"])
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_ne!(order, sorted);
}

#[test]
fn incremental_repeated_runs_are_byte_deterministic() {
    let dsfb = repo_root().join("research/fixtures/incremental-dsfb");
    let system = dsfb.join("montmul_n4_missing_net_top.system");
    let candidates = dsfb.join("montmul_n4_missing_net_top.candidates");
    let args = [
        "incremental",
        system.to_str().unwrap(),
        "--candidates",
        candidates.to_str().unwrap(),
        "--schedule",
        "cost",
        "--workers",
        "4",
        "--json",
    ];
    let first = run_tool(&args);
    let second = run_tool(&args);
    assert_eq!(first.code, 0, "{}", first.stderr);
    assert_eq!(first.code, second.code);
    let a = parse_j(&first.stdout);
    let b = parse_j(&second.stdout);
    for key in [
        "digest",
        "evidence_digest",
        "accepted",
        "ops_total_terms",
        "steps",
    ] {
        assert_eq!(a.get(key), b.get(key), "{key}");
    }
}

#[test]
fn strategy_portfolio_parallel_deterministic_and_ordered() {
    let dsfb = repo_root().join("research/fixtures/incremental-dsfb");
    let system = dsfb.join("montmul_n4_missing_net_top12.system");
    let candidates = dsfb.join("montmul_n4_missing_net_top12.candidates");
    let expected_schedules = ["input", "cost", "effect", "ratio"];
    let expected_digest = "c450187c5eadbd53cafd1a0e2c5f760e6f9aa0c14f3ab2363cef5aa79c38ea5d";
    for workers in [1i64, 2, 4] {
        let data = run_json(&[
            "strategies",
            system.to_str().unwrap(),
            "--candidates",
            candidates.to_str().unwrap(),
            "--workers",
            &workers.to_string(),
            "--json",
        ]);
        assert_eq!(
            j_str(&data, &["schema"]),
            "tekmerion.bounded-parallel-strategies/1"
        );
        assert_eq!(j_bool(&data, &["all_equal"]), true);
        let results = j_arr(&data, &["results"]);
        let schedules: Vec<&str> = results
            .iter()
            .map(|item| item.get("schedule").and_then(J::as_str).unwrap())
            .collect();
        assert_eq!(schedules, expected_schedules);
        for item in results {
            assert_eq!(item.get("digests_equal").and_then(J::as_bool), Some(true));
            assert_eq!(item.get("evidence_equal").and_then(J::as_bool), Some(true));
            assert_eq!(item.get("verified").and_then(J::as_bool), Some(true));
            assert_eq!(
                item.get("digest").and_then(J::as_str),
                Some(expected_digest)
            );
        }
        assert!(j_i64(&data, &["pool", "max_active"]) <= workers);
        assert!(j_i64(&data, &["pool", "spawned_workers"]) <= workers);
    }
    let staggered = run_json(&[
        "strategies",
        system.to_str().unwrap(),
        "--candidates",
        candidates.to_str().unwrap(),
        "--workers",
        "4",
        "--stagger-test",
        "300",
        "--json",
    ]);
    assert_eq!(j_bool(&staggered, &["all_equal"]), true);
    let schedules: Vec<&str> = j_arr(&staggered, &["results"])
        .iter()
        .map(|item| item.get("schedule").and_then(J::as_str).unwrap())
        .collect();
    assert_eq!(schedules, expected_schedules);
    let order: Vec<i64> = j_arr(&staggered, &["pool", "completion_order"])
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_ne!(order, sorted);
}

#[test]
fn bench_subcommands_digests_timings_bounds_and_rss() {
    let fold4 = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let sparse = run_json(&[
        "bench-sparse",
        fold4.to_str().unwrap(),
        "--mode",
        "modular-parallel",
        "--workers",
        "2",
        "--iterations",
        "2",
        "--warmup",
        "1",
        "--json",
    ]);
    assert_eq!(
        j_str(&sparse, &["schema"]),
        "tekmerion.bounded-parallel-sparse-bench/1"
    );
    assert_eq!(j_bool(&sparse, &["digests_equal"]), true);
    assert_eq!(j_bool(&sparse, &["verified"]), true);
    assert!(j_i64(&sparse, &["process_peak_rss_kb"]) > 0);
    for key in ["min_ms", "median_ms", "mean_ms", "p95_ms", "max_ms"] {
        assert!(j_f64(&sparse, &["timing", key]) >= 0.0, "{key}");
    }
    assert!(j_i64(&sparse, &["pool", "max_active"]) <= 2);
    assert!(j_i64(&sparse, &["pool", "spawned_workers"]) <= 2);
    assert!(
        j_i64(&sparse, &["pool", "reserved_worker_memory_mb"])
            <= j_i64(&sparse, &["pool", "memory_budget_mb"])
    );

    let dsfb = repo_root().join("research/fixtures/incremental-dsfb");
    let base = dsfb.join("fold4_missing_terminal.system");
    let candidates = dsfb.join("fold4_missing_terminal.candidates");
    let inc = run_json(&[
        "bench-incremental",
        base.to_str().unwrap(),
        "--candidates",
        candidates.to_str().unwrap(),
        "--schedule",
        "cost",
        "--workers",
        "2",
        "--iterations",
        "2",
        "--warmup",
        "1",
        "--json",
    ]);
    assert_eq!(
        j_str(&inc, &["schema"]),
        "tekmerion.bounded-parallel-incremental-bench/1"
    );
    assert_eq!(j_bool(&inc, &["digests_equal"]), true);
    assert_eq!(j_bool(&inc, &["evidence_equal"]), true);
    assert_eq!(
        j_str(&inc, &["digest"]),
        "7040e9acd55f90bff238c3233b38f137f3f1f7dcbcd34a7af7d43ed8712822a9"
    );
    assert_eq!(j_bool(&inc, &["verified"]), true);
    assert!(j_i64(&inc, &["max_active_overall"]) <= 2);
    assert!(j_i64(&inc, &["spawned_workers_max"]) <= 2);
    assert!(j_i64(&inc, &["process_peak_rss_kb"]) > 0);

    let strat = run_json(&[
        "bench-strategies",
        base.to_str().unwrap(),
        "--candidates",
        candidates.to_str().unwrap(),
        "--workers",
        "2",
        "--iterations",
        "2",
        "--warmup",
        "1",
        "--json",
    ]);
    assert_eq!(
        j_str(&strat, &["schema"]),
        "tekmerion.bounded-parallel-strategies-bench/1"
    );
    assert_eq!(j_arr(&strat, &["results"]).len(), 4);
    assert!(j_i64(&strat, &["max_active_overall"]) <= 2);
    assert!(j_i64(&strat, &["spawned_workers_max"]) <= 2);
    assert!(j_f64(&strat, &["timing", "median_ms"]) >= 0.0);
    assert!(j_i64(&strat, &["process_peak_rss_kb"]) > 0);
}

#[test]
fn malformed_inputs_and_options_are_refused() {
    let tmp = TempDir::new("bp-malformed");
    let fold4 = repo_root().join("research/fixtures/sparse-linear/fold4.system");
    let dsfb = repo_root().join("research/fixtures/incremental-dsfb");
    let bad_system = tmp.path().join("bad.system");
    fs::write(&bad_system, "not-a-system\n").unwrap();
    let fold4_s = fold4.to_string_lossy().into_owned();
    let fold4_trim = fold4_s.as_str();
    let bad_s = bad_system.to_string_lossy().into_owned();
    let candidates = dsfb.join("fold4_missing_terminal.candidates");
    let candidates_s = candidates.to_string_lossy().into_owned();
    let cases: Vec<Vec<&str>> = vec![
        vec!["unknown-command"],
        vec!["solve"],
        vec!["solve", fold4_trim, "--mode", "nope", "--json"],
        vec!["solve", fold4_trim, "--workers", "0", "--json"],
        vec!["solve", fold4_trim, "--workers", "abc", "--json"],
        vec!["solve", fold4_trim, "--memory-budget-mb", "16385", "--json"],
        vec![
            "solve",
            fold4_trim,
            "--per-worker-memory-mb",
            "8192",
            "--memory-budget-mb",
            "4096",
            "--json",
        ],
        vec!["solve", fold4_trim, "--bogus", "1", "--json"],
        vec!["solve", "/nonexistent/system", "--mode", "serial", "--json"],
        vec!["solve", &bad_s, "--mode", "serial", "--json"],
        vec!["incremental", fold4_trim, "--json"],
        vec![
            "incremental",
            fold4_trim,
            "--candidates",
            "/nonexistent/candidates",
            "--json",
        ],
        vec![
            "incremental",
            fold4_trim,
            "--candidates",
            &candidates_s,
            "--schedule",
            "bogus",
            "--json",
        ],
        vec![
            "strategies",
            fold4_trim,
            "--candidates",
            &candidates_s,
            "--schedules",
            "bogus",
            "--json",
        ],
        vec!["bench-sparse", fold4_trim, "--mode", "serial", "--json"],
        vec![
            "bench-sparse",
            fold4_trim,
            "--mode",
            "modular-parallel",
            "--iterations",
            "0",
            "--json",
        ],
        vec![
            "bench-incremental",
            fold4_trim,
            "--candidates",
            &candidates_s,
            "--schedule",
            "bogus",
            "--json",
        ],
        vec!["selftest", "--bogus"],
    ];
    for args in cases {
        let result = run_tool(&args);
        assert_refused(&result, &format!("{args:?}"));
    }
}
