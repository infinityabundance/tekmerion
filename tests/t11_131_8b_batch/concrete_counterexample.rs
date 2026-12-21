//! Ported `test_concrete_counterexample` (T11.131.8b).
//!
//! Exercises the native concrete-counterexample search library and CLI on
//! bounded width-2/3 routines. No network, no HOL, no Python.

use std::collections::{BTreeMap, BTreeSet};

use tekmerion::tools::concrete_counterexample::{
    compile_routine, execute, search_counterexample, AddModMersenneTask, Refusal, SearchConfig,
    SCHEMA,
};
use tekmerion::tools::py_json::J;

use crate::support::*;

fn gi(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("field {key} is not an integer"))
}

fn gb(value: &J, key: &str) -> bool {
    value
        .get(key)
        .and_then(J::as_bool)
        .unwrap_or_else(|| panic!("field {key} is not a boolean"))
}

fn gs<'a>(value: &'a J, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(J::as_str)
        .unwrap_or_else(|| panic!("field {key} is not a string"))
}

fn values_u64(value: &J, key: &str) -> Vec<u64> {
    value
        .get(key)
        .and_then(J::as_arr)
        .unwrap_or_else(|| panic!("field {key} is not an array"))
        .iter()
        .map(|v| {
            v.as_u64()
                .unwrap_or_else(|| panic!("{key} contains non-u64"))
        })
        .collect()
}

fn reproduce(
    task: &AddModMersenneTask,
    values: &[u64],
    alias_mode: &str,
    input_kind: &str,
) -> (Vec<u64>, Vec<u64>, usize) {
    let case = task.build_case(values, alias_mode, input_kind).unwrap();
    let execution = execute(
        &task.routine,
        &case.registers,
        &case.memory,
        None,
        case.flags.as_ref(),
    )
    .unwrap();
    let observed = task.observe(&execution, &case);
    let expected = task.reference(values);
    (observed, expected, execution.steps)
}

fn strip_timing(result: &J) -> J {
    match result {
        J::Obj(members) => J::Obj(
            members
                .iter()
                .filter(|(key, _)| {
                    !matches!(
                        key.as_str(),
                        "elapsed_ms" | "detection_ms" | "minimization_ms" | "total_ms"
                    )
                })
                .cloned()
                .collect(),
        ),
        other => other.clone(),
    }
}

#[test]
fn test_concrete_correct_routine_finds_no_counterexample_with_coverage() {
    let task = AddModMersenneTask::new(2, "correct", "true", None).unwrap();
    let result = search_counterexample(
        &task,
        &SearchConfig {
            seed: 11609,
            random_cases: 16,
            ..SearchConfig::default()
        },
    )
    .unwrap();
    assert_eq!(gs(&result, "schema"), SCHEMA);
    assert_eq!(gs(&result, "status"), "no_counterexample_found");
    assert!(!gb(&result, "rejected"));
    assert!(!gb(&result, "proves_correct"));
    assert!(gb(&result, "bounded"));
    assert!(gb(&result, "coverage_limited"));
    assert!(!gb(&result, "budget_exhausted"));
    assert!(result.get("counterexample").unwrap().is_null());
    assert_eq!(gi(&result, "cases_run"), gi(&result, "cases_planned"));
    let coverage = result.get("coverage").unwrap();
    let by_kind = coverage.get("by_input_kind").unwrap();
    assert!(gi(by_kind, "boundary") > 0);
    assert!(gi(by_kind, "carry") > 0);
    assert!(gi(by_kind, "random") > 0);
    assert!(gi(coverage, "non_disjoint_alias_cases") > 0);
    let modes: BTreeSet<String> = coverage
        .get("alias_modes")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert!(modes.contains("disjoint"));
    assert!(modes.contains("forward_a"));
    let kind_keys: BTreeSet<String> = by_kind
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    assert_eq!(
        kind_keys,
        ["boundary", "carry", "random"]
            .into_iter()
            .map(String::from)
            .collect()
    );
    assert!(result.get("total_ms").and_then(J::as_f64).unwrap() >= 0.0);
    assert_eq!(gs(&result, "routine_sha256").len(), 64);
}

#[test]
fn test_concrete_known_false_mutant_rejected_quickly() {
    let task = AddModMersenneTask::new(2, "missing_carry", "true", None).unwrap();
    let result = search_counterexample(
        &task,
        &SearchConfig {
            seed: 11609,
            random_cases: 32,
            ..SearchConfig::default()
        },
    )
    .unwrap();
    assert_eq!(gs(&result, "status"), "counterexample");
    assert!(gb(&result, "rejected"));
    let detection = result
        .get("detection_ms")
        .and_then(J::as_f64)
        .expect("detection_ms recorded");
    assert!(detection < 1000.0, "detection_ms={detection}");
    assert!(!gb(&result, "proves_correct"));
    let cex = result.get("counterexample").unwrap();
    assert!(!cex.is_null());
    assert!(gb(cex, "minimized"));
    let minimization = cex.get("minimization").unwrap();
    assert!(!gb(minimization, "global_minimum_claimed"));
    assert!(gi(minimization, "trials") > 0);
    let values = values_u64(cex, "values_u64");
    let alias_mode = gs(cex, "alias_mode");
    let input_kind = gs(cex, "input_kind");
    let (observed, expected, steps) = reproduce(&task, &values, alias_mode, input_kind);
    assert_eq!(observed, values_u64(cex, "observed_u64"));
    assert_eq!(expected, values_u64(cex, "expected_u64"));
    assert_ne!(observed, expected);
    assert!(steps > 0);
    assert!(
        values.iter().map(|v| *v as u128).sum::<u128>() >= 1,
        "a non-zero values list is expected"
    );
    assert!(!values_u64(cex.get("original").unwrap(), "values_u64").is_empty());
}

#[test]
fn test_concrete_alias_mutant_rejected_and_correct_routine_agrees_on_same_case() {
    let mutant = AddModMersenneTask::new(2, "interleaved", "true", None).unwrap();
    let result = search_counterexample(
        &mutant,
        &SearchConfig {
            seed: 11609,
            random_cases: 8,
            ..SearchConfig::default()
        },
    )
    .unwrap();
    assert_eq!(gs(&result, "status"), "counterexample");
    let cex = result.get("counterexample").unwrap();
    assert!(gs(cex, "alias_mode").starts_with("forward"));
    assert_eq!(gs(cex.get("original").unwrap(), "alias_mode"), "forward_a");
    assert!(gi(result.get("coverage").unwrap(), "non_disjoint_alias_cases") > 0);
    let values = values_u64(cex, "values_u64");
    let alias_mode = gs(cex, "alias_mode");
    let input_kind = gs(cex, "input_kind");
    let (observed, expected, _) = reproduce(&mutant, &values, alias_mode, input_kind);
    assert_ne!(observed, expected);
    let correct = AddModMersenneTask::new(2, "correct", "true", None).unwrap();
    let (good_observed, good_expected, _) = reproduce(&correct, &values, alias_mode, "constructed");
    assert_eq!(good_observed, good_expected);
}

#[test]
fn test_concrete_false_lemma_rejected() {
    let task = AddModMersenneTask::new(2, "correct", "no_reduction", None).unwrap();
    let result = search_counterexample(
        &task,
        &SearchConfig {
            seed: 11609,
            random_cases: 8,
            ..SearchConfig::default()
        },
    )
    .unwrap();
    assert_eq!(gs(&result, "status"), "counterexample");
    assert!(gb(&result, "rejected"));
    let detection = result
        .get("detection_ms")
        .and_then(J::as_f64)
        .expect("detection_ms recorded");
    assert!(detection < 1000.0, "detection_ms={detection}");
    let cex = result.get("counterexample").unwrap();
    assert_ne!(
        values_u64(cex, "expected_u64"),
        values_u64(cex, "observed_u64")
    );
    assert_eq!(
        gs(cex.get("spec").unwrap(), "reference_kind"),
        "no_reduction"
    );
}

#[test]
fn test_concrete_malformed_and_unsupported_refused() {
    let cases: Vec<(&str, Vec<&str>, &str)> = vec![
        ("arm", vec![], "empty-routine"),
        ("arm", vec!["mov x0, #1"], "missing-ret"),
        (
            "arm",
            vec!["sdiv x0, x1, x2", "ret"],
            "unsupported-instruction",
        ),
        (
            "arm",
            vec!["b.eq somewhere", "ret"],
            "unsupported-instruction",
        ),
        ("x86", vec!["mov x0, #1", "ret"], "unsupported-arch"),
        ("arm", vec!["ldr x0", "ret"], "malformed-operand-count"),
        ("arm", vec!["mov x99, #1", "ret"], "malformed-register"),
        (
            "arm",
            vec!["mov w0, #1", "ret"],
            "unsupported-register-width",
        ),
        ("arm", vec!["ldr x0, [x1, #4]", "ret"], "malformed-memory"),
        (
            "arm",
            vec!["csel x0, x1, x2, al", "ret"],
            "unsupported-condition",
        ),
        (
            "arm",
            vec!["mov x0, #1", "ret", "nop", "ret"],
            "instruction-after-ret",
        ),
        (
            "arm",
            vec!["movz x0, #0x10000", "ret"],
            "malformed-immediate",
        ),
    ];
    for (arch, lines, reason) in cases {
        let owned: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        let error: Refusal = compile_routine("bad", arch, &owned)
            .err()
            .unwrap_or_else(|| panic!("expected refusal {reason} for {lines:?}"));
        assert_eq!(error.reason, reason, "lines={lines:?}");
    }
    assert!(AddModMersenneTask::new(5, "correct", "true", None).is_err());
    assert!(AddModMersenneTask::new(2, "unknown", "true", None).is_err());
    let task = AddModMersenneTask::new(2, "correct", "true", None).unwrap();
    let error = search_counterexample(
        &task,
        &SearchConfig {
            alias_modes: Some(vec!["not_a_mode".to_string()]),
            ..SearchConfig::default()
        },
    )
    .err()
    .expect("bad alias mode refused");
    assert_eq!(error.reason, "bad-alias-mode");
}

#[test]
fn test_concrete_determinism_and_budget_limit_never_accept() {
    let task = AddModMersenneTask::new(2, "missing_carry", "true", None).unwrap();
    let config = SearchConfig {
        seed: 77,
        random_cases: 8,
        ..SearchConfig::default()
    };
    let first = search_counterexample(&task, &config).unwrap();
    let second = search_counterexample(&task, &config).unwrap();
    assert_eq!(strip_timing(&first), strip_timing(&second));

    let correct = AddModMersenneTask::new(2, "correct", "true", None).unwrap();
    let limited = search_counterexample(
        &correct,
        &SearchConfig {
            seed: 77,
            random_cases: 8,
            max_cases: Some(5),
            ..SearchConfig::default()
        },
    )
    .unwrap();
    assert_eq!(gs(&limited, "status"), "no_counterexample_found");
    assert!(gb(&limited, "budget_exhausted"));
    assert!(gb(&limited, "bounded"));
    assert!(gb(&limited, "coverage_limited"));
    assert!(!gb(&limited, "proves_correct"));
    assert_eq!(gi(&limited, "cases_run"), 5);
}

#[test]
fn test_concrete_width_parameterisation() {
    for width in [2i64, 3] {
        let correct = AddModMersenneTask::new(width, "correct", "true", None).unwrap();
        let good = search_counterexample(
            &correct,
            &SearchConfig {
                seed: 5,
                random_cases: 6,
                ..SearchConfig::default()
            },
        )
        .unwrap();
        assert_eq!(
            gs(&good, "status"),
            "no_counterexample_found",
            "width {width}"
        );
        let mutant = AddModMersenneTask::new(width, "missing_carry", "true", None).unwrap();
        let bad = search_counterexample(
            &mutant,
            &SearchConfig {
                seed: 5,
                random_cases: 6,
                ..SearchConfig::default()
            },
        )
        .unwrap();
        assert_eq!(gs(&bad, "status"), "counterexample", "width {width}");
        assert!(
            bad.get("detection_ms").and_then(J::as_f64).unwrap() < 1000.0,
            "width {width}"
        );
    }
}

#[test]
fn test_concrete_cli_demo_search_and_refusal_exit_codes() {
    let run = |args: &[&str]| {
        run_bin(
            "concrete_counterexample",
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
    };

    let demo = run(&["demo", "--width", "2", "--random-cases", "4"]);
    assert_eq!(demo.code, 0, "{}", demo.combined());
    let demo_doc = parse_j(&demo.stdout);
    assert!(gb(&demo_doc, "all_expectations_met"));
    let mut statuses = BTreeMap::new();
    for row in demo_doc
        .get("scenarios")
        .and_then(J::as_arr)
        .expect("scenarios")
    {
        statuses.insert(
            gs(row, "scenario").to_string(),
            gs(row.get("result").unwrap(), "status").to_string(),
        );
    }
    assert_eq!(statuses["correct"], "no_counterexample_found");
    assert_eq!(statuses["missing_carry"], "counterexample");
    assert_eq!(statuses["interleaved_alias"], "counterexample");
    assert_eq!(statuses["false_lemma_no_reduction"], "counterexample");
    for row in demo_doc
        .get("refusals")
        .and_then(J::as_arr)
        .expect("refusals")
    {
        assert!(gb(row, "refused"));
    }

    let search_missing = run(&[
        "search",
        "--width",
        "2",
        "--variant",
        "missing_carry",
        "--random-cases",
        "4",
    ]);
    assert_eq!(search_missing.code, 1, "{}", search_missing.combined());
    assert_eq!(
        gs(&parse_j(&search_missing.stdout), "status"),
        "counterexample"
    );

    let search_correct = run(&[
        "search",
        "--width",
        "2",
        "--variant",
        "correct",
        "--random-cases",
        "4",
    ]);
    assert_eq!(search_correct.code, 0, "{}", search_correct.combined());
    assert_eq!(
        gs(&parse_j(&search_correct.stdout), "status"),
        "no_counterexample_found"
    );

    let refused = run(&["search", "--width", "1", "--variant", "missing_carry"]);
    assert_eq!(refused.code, 2, "{}", refused.combined());
    let refused_doc = parse_j(&refused.stdout);
    assert!(gb(&refused_doc, "refused"));
    assert_eq!(gs(&refused_doc, "reason"), "bad-variant");

    let benchmark = run(&[
        "benchmark",
        "--width",
        "2",
        "--repeats",
        "3",
        "--random-cases",
        "4",
    ]);
    assert_eq!(benchmark.code, 0, "{}", benchmark.combined());
    let benchmark_doc = parse_j(&benchmark.stdout);
    let rows = benchmark_doc
        .get("scenarios")
        .and_then(J::as_arr)
        .expect("benchmark scenarios");
    assert_eq!(rows.len(), 4);
    for row in rows {
        assert!(gi(row.get("first_failure_or_full_search").unwrap(), "n") >= 1);
        assert!(
            row.get("total_including_minimisation")
                .unwrap()
                .get("max_ms")
                .and_then(J::as_f64)
                .unwrap()
                < 1000.0
        );
    }
}
