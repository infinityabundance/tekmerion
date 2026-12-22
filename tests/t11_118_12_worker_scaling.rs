//! T11.118.12 tests: recalibrated per-worker memory and core-aware bounded
//! worker planning.  The legacy planner output is kept byte-compatible with the
//! recorded fixtures; the new core-aware planner scales workers to cores while
//! preserving the fail-closed aggregate-memory preflight.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sealed_clean_capture as scc;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn jint(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("missing integer field {key}"))
}

#[test]
fn per_worker_defaults_are_recalibrated_under_the_aggregate_budget() {
    assert_eq!(scc::DEFAULT_PER_WORKER_MEMORY_GB, 1);
    assert_eq!(scc::DEFAULT_PER_WORKER_MEMORY_MARGIN_MB, 512);
    assert_eq!(scc::CAP_DEFAULT, "16G");
    assert!(scc::available_cores() >= 1);
    let plan = scc::compute_worker_plan_with_cores(105, 16, 0, 16, 1, 16, 64).unwrap();
    assert_eq!(jint(&plan, "per_worker_gb"), 1);
    assert_eq!(jint(&plan, "per_worker_memory_mb"), 1024);
    assert_eq!(jint(&plan, "available_cores"), 16);
    assert_eq!(jint(&plan, "core_workers"), 16);
    assert_eq!(jint(&plan, "budget_workers"), 16);
    assert_eq!(jint(&plan, "memory_safe_workers"), 35);
    assert_eq!(jint(&plan, "max_workers"), 16);
    let workers = jint(&plan, "max_workers");
    let per_worker = jint(&plan, "per_worker_gb");
    let budget = jint(&plan, "memory_budget_gb");
    assert!(workers * per_worker <= budget);
}

#[test]
fn legacy_worker_plan_stays_compatible_with_recorded_function_fixtures() {
    let root = repo_root();
    let path = root.join("tests/fixtures/t11_131_6g/batch/functions_expected.json");
    let text = fs::read_to_string(&path).unwrap();
    let doc = py_json::parse(&text, ParseOptions::relaxed()).unwrap();
    let cases = doc.get("worker_plan").and_then(J::as_arr).unwrap();
    assert_eq!(cases.len(), 8);
    for entry in cases {
        let inputs: Vec<i64> = entry
            .get("inputs")
            .and_then(J::as_arr)
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap())
            .collect();
        let result = entry.get("result").unwrap();
        let actual =
            scc::compute_worker_plan(inputs[0], inputs[1], inputs[2], inputs[3], inputs[4], 64);
        if result.get("ok").and_then(J::as_bool) == Some(true) {
            let value = actual.unwrap_or_else(|e| panic!("worker_plan {inputs:?}: {e}"));
            assert_eq!(
                value.dumps_canonical(true),
                result.get("value").unwrap().dumps_canonical(true),
                "legacy worker_plan {inputs:?}"
            );
            assert!(value.get("available_cores").is_none());
            assert!(value.get("core_workers").is_none());
        } else {
            assert_eq!(
                format!("ValueError:{}", actual.expect_err("expected refusal")),
                result.get("error").and_then(J::as_str).unwrap()
            );
        }
    }
}

#[test]
fn core_aware_plan_scales_with_cores_budget_request_and_hard_limit() {
    // Core scaling: 4 available cores caps 16 memory-budget workers at 4.
    let by_cores = scc::compute_worker_plan_with_cores(105, 4, 0, 16, 1, 16, 64).unwrap();
    assert_eq!(jint(&by_cores, "core_workers"), 4);
    assert_eq!(jint(&by_cores, "budget_workers"), 16);
    assert_eq!(jint(&by_cores, "max_workers"), 4);

    // Aggregate budget caps cores when the per-worker reservation is larger.
    let by_budget = scc::compute_worker_plan_with_cores(105, 16, 0, 4, 1, 4, 64).unwrap();
    assert_eq!(jint(&by_budget, "budget_workers"), 4);
    assert_eq!(jint(&by_budget, "max_workers"), 4);
    let by_per_worker = scc::compute_worker_plan_with_cores(105, 16, 0, 16, 2, 16, 64).unwrap();
    assert_eq!(jint(&by_per_worker, "budget_workers"), 8);
    assert_eq!(jint(&by_per_worker, "max_workers"), 8);

    // Explicit request caps the plan.
    let requested = scc::compute_worker_plan_with_cores(105, 16, 2, 16, 1, 16, 64).unwrap();
    assert_eq!(jint(&requested, "requested_workers"), 2);
    assert_eq!(jint(&requested, "max_workers"), 2);

    // Hard limit caps both workers and core_workers.
    let hard = scc::compute_worker_plan_with_cores(105, 16, 0, 16, 1, 16, 3).unwrap();
    assert_eq!(jint(&hard, "core_workers"), 3);
    assert_eq!(jint(&hard, "max_workers"), 3);

    // The legacy planner ignores cores and keeps its exact old shape.
    let legacy = scc::compute_worker_plan(70, 0, 16, 1, 16, 64).unwrap();
    assert_eq!(jint(&legacy, "max_workers"), 16);
    assert!(legacy.get("available_cores").is_none());
}

#[test]
fn worker_plan_enforces_aggregate_budget_and_fails_closed() {
    let combos = [
        (105, 1, 0, 16, 1, 16, 64),
        (105, 4, 0, 16, 1, 16, 64),
        (105, 16, 0, 16, 1, 16, 64),
        (105, 32, 0, 8, 1, 8, 64),
        (64, 8, 3, 16, 2, 16, 64),
        (48, 64, 0, 16, 4, 16, 64),
        (105, 16, 0, 12, 3, 12, 64),
    ];
    for (available, cores, requested, budget, per, heavy, hard) in combos {
        let plan = scc::compute_worker_plan_with_cores(
            available, cores, requested, budget, per, heavy, hard,
        )
        .unwrap_or_else(|e| panic!("plan {available},{cores},{budget},{per}: {e}"));
        let workers = jint(&plan, "max_workers");
        assert!(workers >= 1);
        assert!(workers <= hard);
        assert!(workers <= cores);
        if requested > 0 {
            assert!(workers <= requested);
        }
        assert!(workers * per <= budget, "aggregate budget exceeded");
    }
    // Fail-closed host memory preflights remain.
    assert_eq!(
        scc::compute_worker_plan_with_cores(20, 8, 0, 16, 1, 16, 64).unwrap_err(),
        "insufficient-available-memory:available=20G requires>=48G for cap=16G"
    );
    assert_eq!(
        scc::compute_worker_plan_with_cores(40, 8, 0, 16, 1, 8, 64).unwrap_err(),
        "insufficient-available-memory-for-budget:available=40G requires>=48G for budget=16G"
    );
    assert_eq!(
        scc::compute_worker_plan_with_cores(105, 0, 0, 16, 1, 16, 64).unwrap_err(),
        "bad-available-cores:0"
    );
    assert_eq!(
        scc::compute_worker_plan_with_cores(105, 8, 0, 16, 0, 16, 64).unwrap_err(),
        "bad-per_worker_gb:0"
    );
    assert_eq!(
        scc::compute_worker_plan_with_cores(105, 8, -1, 16, 1, 16, 64).unwrap_err(),
        "bad-requested-workers:-1"
    );
    assert_eq!(
        scc::compute_worker_plan_with_cores(105, 8, 0, 2, 4, 2, 64).unwrap_err(),
        "worker-budget-zero"
    );
}
