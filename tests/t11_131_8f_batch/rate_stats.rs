//! Ported `tests/test_rate_stats.py` (T11.131.8f).
//!
//! Exercises the native `rate_stats` library and CLI: Wilson intervals,
//! sequential stopping decisions, fail-closed plans/observations, checkpoint
//! intervals, the committed protocol template and deterministic CLI output.
//! No Python runtime.

use std::fs;
use std::path::Path;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::rate_stats as rs;

use crate::support::*;

const PROTOCOL_REL: &str = "research/sealed/sequential-stopping-rule.json";

fn cp(after: i64, success: Option<i64>, refusal: Option<i64>) -> PValue {
    let mut members = vec![("after_targets", PValue::Int(after))];
    if let Some(s) = success {
        members.push(("stop_success_if_successes_at_least", PValue::Int(s)));
    }
    if let Some(r) = refusal {
        members.push(("stop_refusal_if_failures_at_least", PValue::Int(r)));
    }
    PValue::obj(members)
}

fn stopping_policy() -> PValue {
    PValue::obj(vec![
        ("allow_extension_beyond_budget", PValue::Bool(false)),
        ("allow_target_reordering", PValue::Bool(false)),
        ("allow_post_hoc_checkpoint", PValue::Bool(false)),
        ("allow_target_selection_after_results", PValue::Bool(false)),
        ("stop_on_first_preregistered_trigger", PValue::Bool(true)),
    ])
}

fn base_rule() -> PValue {
    PValue::obj(vec![
        ("schema", PValue::str(rs::RULE_SCHEMA)),
        ("rule_id", PValue::str("test-plan-v1")),
        ("target_mode", PValue::str("fixed_ordered_list")),
        (
            "targets",
            PValue::Arr(vec![
                PValue::str("T1"),
                PValue::str("T2"),
                PValue::str("T3"),
            ]),
        ),
        ("per_target_attempt_budget", PValue::Int(1)),
        (
            "checkpoints",
            PValue::Arr(vec![cp(2, Some(2), Some(2)), cp(3, Some(2), Some(2))]),
        ),
        ("stopping_policy", stopping_policy()),
        ("confidence_level", PValue::Float(0.95)),
    ])
}

fn obs(target: &str, outcome: &str, attempt: i64) -> PValue {
    PValue::obj(vec![
        ("target", PValue::str(target)),
        ("attempt", PValue::Int(attempt)),
        ("outcome", PValue::str(outcome)),
    ])
}

fn observations(items: Vec<PValue>) -> PValue {
    PValue::Arr(items)
}

fn base_rule_budget_pool(pool: &[&str], budget: i64, cps: Vec<PValue>) -> PValue {
    PValue::obj(vec![
        ("schema", PValue::str(rs::RULE_SCHEMA)),
        ("rule_id", PValue::str("budget-plan-v1")),
        ("target_mode", PValue::str("fixed_target_budget")),
        (
            "target_pool",
            PValue::Arr(pool.iter().map(|s| PValue::str(*s)).collect()),
        ),
        ("target_budget", PValue::Int(budget)),
        ("per_target_attempt_budget", PValue::Int(1)),
        ("checkpoints", PValue::Arr(cps)),
        ("stopping_policy", stopping_policy()),
    ])
}

fn set_rule(rule: &mut PValue, key: &str, value: PValue) {
    rule.set(key, value);
}

fn assert_violation(code: &str, rule: &PValue, obs_value: &PValue, requested: Option<i64>) {
    match rs::evaluate(rule, obs_value, requested) {
        Err(e) => assert_eq!(e.code(), code, "{}", e.message()),
        Ok(v) => panic!("expected violation {code}, got {}", v.dumps_canonical(true)),
    }
}

fn assert_plan_code(code: &str, rule: &PValue) {
    match rs::validate_rule(rule) {
        Err(e) => assert_eq!(e.code(), code, "{}", e.message()),
        Ok(_) => panic!("expected plan violation {code}"),
    }
}

// ---------------------------------------------------------------------------
// Wilson reference values
// ---------------------------------------------------------------------------

#[test]
fn reference_five_of_ten() {
    let r = rs::wilson_interval(5, 10, 0.95).unwrap();
    assert_eq!(pv_i64(&r, &["k"]), 5);
    assert_eq!(pv_i64(&r, &["n"]), 10);
    assert_eq!(pv_f64(&r, &["estimate"]), 0.5);
    assert!((pv_f64(&r, &["z"]) - 1.959963984540054).abs() < 1e-11);
    assert!((pv_f64(&r, &["low"]) - 0.236593).abs() < 1e-6);
    assert!((pv_f64(&r, &["high"]) - 0.763407).abs() < 1e-6);
    assert!(pv_bool(&r, &["defined"]));
    assert!(pv_path(&r, &["reason"]).is_null());
}

#[test]
fn reference_zero_successes() {
    let r = rs::wilson_interval(0, 10, 0.95).unwrap();
    assert_eq!(pv_f64(&r, &["estimate"]), 0.0);
    assert_eq!(pv_f64(&r, &["low"]), 0.0);
    assert!((pv_f64(&r, &["high"]) - 0.277532799863).abs() < 1e-9);
    assert!(pv_f64(&r, &["high"]) > 0.0);
}

#[test]
fn reference_all_successes() {
    let r = rs::wilson_interval(10, 10, 0.95).unwrap();
    assert_eq!(pv_f64(&r, &["estimate"]), 1.0);
    assert!((pv_f64(&r, &["low"]) - 0.722467200137).abs() < 1e-9);
    assert_eq!(pv_f64(&r, &["high"]), 1.0);
    assert!(pv_f64(&r, &["low"]) < 1.0);
}

#[test]
fn reference_twenty_of_twenty() {
    let r = rs::wilson_interval(20, 20, 0.95).unwrap();
    assert!((pv_f64(&r, &["low"]) - 0.838875).abs() < 1e-6);
    assert_eq!(pv_f64(&r, &["high"]), 1.0);
}

#[test]
fn reference_91_of_100() {
    let r = rs::wilson_interval(91, 100, 0.95).unwrap();
    assert_eq!(pv_f64(&r, &["estimate"]), 0.91);
    assert!((pv_f64(&r, &["low"]) - 0.837738).abs() < 1e-6);
    assert!((pv_f64(&r, &["high"]) - 0.951927).abs() < 1e-6);
}

#[test]
fn reference_246_of_279() {
    let r = rs::wilson_interval(246, 279, 0.95).unwrap();
    assert!((pv_f64(&r, &["estimate"]) - 0.881720430108).abs() < 1e-12);
    assert!((pv_f64(&r, &["low"]) - 0.838545194689).abs() < 1e-12);
    assert!((pv_f64(&r, &["high"]) - 0.914526865143).abs() < 1e-12);
}

#[test]
fn confidence_levels_widen_with_confidence() {
    let r90 = rs::wilson_interval(5, 10, 0.90).unwrap();
    let r95 = rs::wilson_interval(5, 10, 0.95).unwrap();
    let r99 = rs::wilson_interval(5, 10, 0.99).unwrap();
    assert!(pv_f64(&r95, &["low"]) < pv_f64(&r90, &["low"]));
    assert!(pv_f64(&r95, &["high"]) > pv_f64(&r90, &["high"]));
    assert!(pv_f64(&r99, &["low"]) < pv_f64(&r90, &["low"]));
    assert!(pv_f64(&r99, &["high"]) > pv_f64(&r90, &["high"]));
}

#[test]
fn explicit_z_and_default_agree() {
    let z = rs::normal_quantile_checked(0.95).unwrap();
    let a = rs::wilson_interval(91, 100, 0.95).unwrap();
    let b = rs::wilson_interval_checked(91, 100, 0.95, Some(z)).unwrap();
    assert_eq!(pv_f64(&a, &["low"]), pv_f64(&b, &["low"]));
    assert_eq!(pv_f64(&a, &["high"]), pv_f64(&b, &["high"]));
    assert_eq!(pv_f64(&a, &["estimate"]), pv_f64(&b, &["estimate"]));
}

// ---------------------------------------------------------------------------
// Wilson properties
// ---------------------------------------------------------------------------

#[test]
fn symmetry_k_and_n_minus_k() {
    for (k, n) in [
        (0, 10),
        (1, 10),
        (5, 10),
        (9, 10),
        (10, 10),
        (246, 279),
        (91, 100),
    ] {
        let lo = rs::wilson_interval(k, n, 0.95).unwrap();
        let hi = rs::wilson_interval(n - k, n, 0.95).unwrap();
        let a = pv_f64(&lo, &["low"]);
        let b = (1.0 - pv_f64(&hi, &["high"])) * 1e12;
        let b = b.round() / 1e12;
        assert!((a - b).abs() < 1e-10, "k={k} n={n}: {a} vs {b}");
        let c = pv_f64(&lo, &["high"]);
        let d = (1.0 - pv_f64(&hi, &["low"])) * 1e12;
        let d = d.round() / 1e12;
        assert!((c - d).abs() < 1e-10, "k={k} n={n}: {c} vs {d}");
    }
}

#[test]
fn interval_contains_estimate_and_is_clamped() {
    for (k, n) in [
        (0, 1),
        (0, 100),
        (1, 100),
        (279, 898),
        (246, 279),
        (20, 20),
        (100, 100),
    ] {
        for conf in [0.5, 0.8, 0.95, 0.999999] {
            let r = rs::wilson_interval(k, n, conf).unwrap();
            let low = pv_f64(&r, &["low"]);
            let high = pv_f64(&r, &["high"]);
            let est = pv_f64(&r, &["estimate"]);
            assert!(low >= 0.0);
            assert!(high <= 1.0);
            assert!(low <= est);
            assert!(est <= high);
        }
    }
}

#[test]
fn huge_z_still_clamped() {
    let r = rs::wilson_interval_checked(1, 2, 0.95, Some(1e6)).unwrap();
    assert!(pv_f64(&r, &["low"]) >= 0.0);
    assert!(pv_f64(&r, &["high"]) <= 1.0);
}

#[test]
fn deterministic_output() {
    let a = rs::wilson_interval(91, 100, 0.95).unwrap();
    let b = rs::wilson_interval(91, 100, 0.95).unwrap();
    assert_eq!(a.dumps_canonical(true), b.dumps_canonical(true));
}

#[test]
fn zero_trials_is_explicitly_undefined() {
    let r = rs::wilson_interval(0, 0, 0.95).unwrap();
    assert!(!pv_bool(&r, &["defined"]));
    assert_eq!(pv_str(&r, &["reason"]), "no_trials");
    assert!(pv_path(&r, &["estimate"]).is_null());
    assert!(pv_path(&r, &["low"]).is_null());
    assert!(pv_path(&r, &["high"]).is_null());
}

// ---------------------------------------------------------------------------
// Invalid inputs
// ---------------------------------------------------------------------------

fn assert_invalid(k: i64, n: i64, confidence: f64) {
    match rs::wilson_interval(k, n, confidence) {
        Err(e) => assert_eq!(e.code(), "invalid-input"),
        Ok(v) => panic!(
            "expected invalid input for {k}/{n}@{confidence}: {}",
            v.dumps_canonical(true)
        ),
    }
}

#[test]
fn negative_n() {
    assert_invalid(0, -1, 0.95);
}

#[test]
fn negative_k() {
    assert_invalid(-1, 10, 0.95);
}

#[test]
fn k_greater_than_n() {
    let err = rs::wilson_interval(11, 10, 0.95).unwrap_err();
    assert_eq!(err.code(), "invalid-input");
    assert_invalid(1, 0, 0.95);
}

#[test]
fn non_integer_and_bool_counts() {
    // Non-integer and bool counts are rejected by the CLI argument parser.
    for args in [
        ["wilson", "1.0", "10"],
        ["wilson", "True", "1"],
        ["wilson", "0", "False"],
    ] {
        let run = run_bin_strings("rate_stats", &args, &repo_root(), &[]);
        assert_ne!(run.code, 0, "{args:?}");
    }
}

#[test]
fn confidence_outside_open_unit_interval() {
    for conf in [0.0, 1.0, -0.1, 1.1, f64::NAN, f64::INFINITY] {
        assert_invalid(1, 2, conf);
    }
}

#[test]
fn confidence_bool_rejected() {
    let run = run_bin_strings(
        "rate_stats",
        &["wilson", "1", "2", "--confidence", "True"],
        &repo_root(),
        &[],
    );
    assert_ne!(run.code, 0);
}

#[test]
fn non_finite_or_negative_z_rejected() {
    for z in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        let err = rs::wilson_interval_checked(1, 2, 0.95, Some(z)).unwrap_err();
        assert_eq!(err.code(), "invalid-input");
    }
    let run = run_bin_strings(
        "rate_stats",
        &["wilson", "1", "2", "--z", "True"],
        &repo_root(),
        &[],
    );
    assert_ne!(run.code, 0);
}

#[test]
fn zero_z_allowed_and_degenerate_but_valid() {
    let r = rs::wilson_interval_checked(1, 2, 0.95, Some(0.0)).unwrap();
    assert!(pv_bool(&r, &["defined"]));
    assert_eq!(pv_f64(&r, &["low"]), 0.5);
    assert_eq!(pv_f64(&r, &["high"]), 0.5);
}

// ---------------------------------------------------------------------------
// Sequential decisions
// ---------------------------------------------------------------------------

#[test]
fn continue_with_no_observations() {
    let out = rs::evaluate(&base_rule(), &observations(vec![]), None).unwrap();
    assert_eq!(pv_str(&out, &["decision"]), "continue");
    assert_eq!(pv_str(&out, &["reason"]), "no-observations-yet");
    assert_eq!(pv_i64(&out, &["completed_targets"]), 0);
    assert!(!pv_bool(&out, &["completed_target_rate", "defined"]));
}

#[test]
fn continue_below_checkpoint_criteria() {
    let out = rs::evaluate(
        &base_rule(),
        &observations(vec![obs("T1", "success", 1)]),
        None,
    )
    .unwrap();
    assert_eq!(pv_str(&out, &["decision"]), "continue");
    assert_eq!(pv_i64(&out, &["completed_targets"]), 1);
    assert!(pv_bool(&out, &["completed_target_rate", "defined"]));
    assert!((pv_f64(&out, &["completed_target_rate", "low"]) - 0.206549314377).abs() < 1e-9);
}

#[test]
fn continue_mixed_first_two_then_third_decides() {
    let first = rs::evaluate(
        &base_rule(),
        &observations(vec![obs("T1", "success", 1), obs("T2", "failure", 1)]),
        None,
    )
    .unwrap();
    assert_eq!(pv_str(&first, &["decision"]), "continue");
    assert_eq!(pv_i64(&first, &["completed_successes"]), 1);
    assert_eq!(pv_i64(&first, &["completed_failures"]), 1);
    let stopped = rs::evaluate(
        &base_rule(),
        &observations(vec![
            obs("T1", "success", 1),
            obs("T2", "failure", 1),
            obs("T3", "success", 1),
        ]),
        None,
    )
    .unwrap();
    assert_eq!(
        pv_str(&stopped, &["decision"]),
        "stop-success-with-preregistered-evidence"
    );
    assert_eq!(pv_i64(&stopped, &["checkpoint"]), 3);
}

#[test]
fn stop_success_at_preregistered_checkpoint() {
    let out = rs::evaluate(
        &base_rule(),
        &observations(vec![obs("T1", "success", 1), obs("T2", "success", 1)]),
        None,
    )
    .unwrap();
    assert_eq!(
        pv_str(&out, &["decision"]),
        "stop-success-with-preregistered-evidence"
    );
    assert_eq!(
        pv_str(&out, &["reason"]),
        "checkpoint-success-criterion-met"
    );
    assert_eq!(pv_i64(&out, &["checkpoint"]), 2);
    assert_eq!(pv_i64(&out, &["checkpoint_rate", "k"]), 2);
    assert_eq!(pv_i64(&out, &["checkpoint_rate", "n"]), 2);
    assert!(pv_f64(&out, &["checkpoint_rate", "low"]) < 1.0);
}

#[test]
fn stop_refusal_at_preregistered_checkpoint() {
    let out = rs::evaluate(
        &base_rule(),
        &observations(vec![obs("T1", "failure", 1), obs("T2", "failure", 1)]),
        None,
    )
    .unwrap();
    assert_eq!(pv_str(&out, &["decision"]), "stop-refusal");
    assert_eq!(
        pv_str(&out, &["reason"]),
        "checkpoint-refusal-criterion-met"
    );
    assert_eq!(pv_i64(&out, &["checkpoint"]), 2);
    assert_eq!(pv_i64(&out, &["completed_failures"]), 2);
}

#[test]
fn stop_exhausted_without_trigger() {
    let mut rule = base_rule();
    set_rule(
        &mut rule,
        "checkpoints",
        PValue::Arr(vec![cp(3, Some(3), Some(3))]),
    );
    let out = rs::evaluate(
        &rule,
        &observations(vec![
            obs("T1", "success", 1),
            obs("T2", "failure", 1),
            obs("T3", "success", 1),
        ]),
        None,
    )
    .unwrap();
    assert_eq!(pv_str(&out, &["decision"]), "stop-exhausted");
    assert_eq!(pv_str(&out, &["reason"]), "target-budget-exhausted");
    assert_eq!(pv_i64(&out, &["completed_targets"]), 3);
    assert!(pv_path(&out, &["checkpoint"]).is_null());
}

#[test]
fn multi_attempt_budget_continue_then_complete() {
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Int(2));
    set_rule(
        &mut rule,
        "checkpoints",
        PValue::Arr(vec![cp(3, Some(1), None)]),
    );
    let out = rs::evaluate(&rule, &observations(vec![obs("T1", "failure", 1)]), None).unwrap();
    assert_eq!(pv_str(&out, &["decision"]), "continue");
    assert_eq!(pv_str(&out, &["reason"]), "target-attempts-remaining");
    let out2 = rs::evaluate(
        &rule,
        &observations(vec![obs("T1", "failure", 1), obs("T1", "success", 2)]),
        None,
    )
    .unwrap();
    assert_eq!(pv_str(&out2, &["decision"]), "continue");
    assert_eq!(pv_i64(&out2, &["completed_targets"]), 1);
    assert_eq!(pv_i64(&out2, &["observed_attempts"]), 2);
}

#[test]
fn multi_attempt_exhausted_target_counts_failure() {
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Int(2));
    set_rule(
        &mut rule,
        "checkpoints",
        PValue::Arr(vec![cp(3, None, Some(1))]),
    );
    let out = rs::evaluate(
        &rule,
        &observations(vec![obs("T1", "failure", 1), obs("T1", "failure", 2)]),
        None,
    )
    .unwrap();
    assert_eq!(pv_str(&out, &["decision"]), "continue");
    assert_eq!(pv_i64(&out, &["completed_failures"]), 1);
}

#[test]
fn fixed_target_budget_mode() {
    let rule = base_rule_budget_pool(&["A", "B", "C", "D"], 2, vec![cp(2, Some(2), None)]);
    let out = rs::evaluate(
        &rule,
        &observations(vec![obs("A", "success", 1), obs("B", "success", 1)]),
        None,
    )
    .unwrap();
    assert_eq!(
        pv_str(&out, &["decision"]),
        "stop-success-with-preregistered-evidence"
    );
    assert_eq!(pv_i64(&out, &["target_budget"]), 2);
}

// ---------------------------------------------------------------------------
// Adversarial observations/plans
// ---------------------------------------------------------------------------

#[test]
fn extension_beyond_fixed_list_refused() {
    let mut rule = base_rule();
    set_rule(
        &mut rule,
        "checkpoints",
        PValue::Arr(vec![cp(3, Some(3), None)]),
    );
    assert_violation(
        "plan-extension",
        &rule,
        &observations(vec![
            obs("T1", "success", 1),
            obs("T2", "failure", 1),
            obs("T3", "failure", 1),
            obs("T4", "success", 1),
        ]),
        None,
    );
}

#[test]
fn extension_beyond_target_budget_refused() {
    let budget_rule = base_rule_budget_pool(&["A", "B", "C", "D"], 2, vec![cp(2, None, Some(2))]);
    assert_violation(
        "plan-extension",
        &budget_rule,
        &observations(vec![
            obs("A", "success", 1),
            obs("B", "failure", 1),
            obs("C", "success", 1),
        ]),
        None,
    );
}

#[test]
fn target_selected_after_results_refused() {
    assert_violation(
        "target-not-preregistered",
        &base_rule(),
        &observations(vec![obs("T1", "success", 1), obs("Z9", "success", 1)]),
        None,
    );
}

#[test]
fn target_reordering_refused() {
    assert_violation(
        "target-reorder",
        &base_rule(),
        &observations(vec![obs("T2", "success", 1)]),
        None,
    );
    assert_violation(
        "target-reorder",
        &base_rule(),
        &observations(vec![obs("T2", "success", 1), obs("T1", "success", 1)]),
        None,
    );
}

#[test]
fn attempt_after_target_completed_refused() {
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Int(2));
    assert_violation(
        "attempt-after-target-completed",
        &rule,
        &observations(vec![obs("T1", "success", 1), obs("T1", "success", 2)]),
        None,
    );
}

#[test]
fn per_target_attempt_budget_exceeded_refused() {
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Int(1));
    assert_violation(
        "per-target-attempt-budget-exceeded",
        &rule,
        &observations(vec![obs("T1", "failure", 1), obs("T1", "failure", 2)]),
        None,
    );
    assert_violation(
        "per-target-attempt-budget-exceeded",
        &rule,
        &observations(vec![obs("T1", "success", 1), obs("T1", "success", 2)]),
        None,
    );
}

#[test]
fn attempt_sequence_must_be_sequential() {
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Int(3));
    assert_violation(
        "attempt-sequence-invalid",
        &rule,
        &observations(vec![obs("T1", "failure", 2)]),
        None,
    );
}

#[test]
fn continue_after_deterministic_stop_refused() {
    assert_violation(
        "continued-after-stop",
        &base_rule(),
        &observations(vec![
            obs("T1", "success", 1),
            obs("T2", "success", 1),
            obs("T3", "success", 1),
        ]),
        None,
    );
}

#[test]
fn stop_at_unpreregistered_checkpoint_refused() {
    assert_violation(
        "checkpoint-not-preregistered",
        &base_rule(),
        &observations(vec![obs("T1", "success", 1)]),
        Some(1),
    );
    assert_violation(
        "checkpoint-not-preregistered",
        &base_rule(),
        &observations(vec![obs("T1", "success", 1), obs("T2", "success", 1)]),
        Some(1),
    );
}

#[test]
fn requested_stop_checkpoint_not_reached_or_not_met() {
    assert_violation(
        "checkpoint-not-reached",
        &base_rule(),
        &observations(vec![obs("T1", "success", 1)]),
        Some(2),
    );
    let mut rule = base_rule();
    set_rule(
        &mut rule,
        "checkpoints",
        PValue::Arr(vec![cp(2, Some(2), Some(2))]),
    );
    assert_violation(
        "stop-criterion-not-met",
        &rule,
        &observations(vec![obs("T1", "success", 1), obs("T2", "failure", 1)]),
        Some(2),
    );
}

#[test]
fn requested_stop_checkpoint_in_plan_and_met_allowed() {
    let out = rs::evaluate(
        &base_rule(),
        &observations(vec![obs("T1", "success", 1), obs("T2", "success", 1)]),
        Some(2),
    )
    .unwrap();
    assert_eq!(
        pv_str(&out, &["decision"]),
        "stop-success-with-preregistered-evidence"
    );
    assert_eq!(pv_i64(&out, &["requested_stop_checkpoint"]), 2);
    assert_eq!(pv_i64(&out, &["checkpoint"]), 2);
}

#[test]
fn invalid_observation_shapes_refused() {
    assert_violation(
        "attempt-sequence-invalid",
        &base_rule(),
        &observations(vec![PValue::obj(vec![("target", PValue::str("T1"))])]),
        None,
    );
    assert_violation(
        "invalid-observation",
        &base_rule(),
        &observations(vec![obs("T1", "maybe", 1)]),
        None,
    );
    assert_violation(
        "invalid-observation",
        &base_rule(),
        &observations(vec![PValue::obj(vec![
            ("target", PValue::str("T1")),
            ("attempt", PValue::Int(1)),
            ("outcome", PValue::str("success")),
            ("extra", PValue::Int(1)),
        ])]),
        None,
    );
    assert_violation(
        "attempt-sequence-invalid",
        &base_rule(),
        &observations(vec![obs("T1", "success", 0)]),
        None,
    );
    assert_violation(
        "attempt-sequence-invalid",
        &base_rule(),
        &observations(vec![PValue::obj(vec![
            ("target", PValue::str("T1")),
            ("attempt", PValue::Bool(true)),
            ("outcome", PValue::str("success")),
        ])]),
        None,
    );
}

// ---------------------------------------------------------------------------
// Plan validation
// ---------------------------------------------------------------------------

#[test]
fn base_rule_valid() {
    let norm = rs::validate_rule(&base_rule()).unwrap();
    assert_eq!(norm.target_budget, 3);
    assert_eq!(norm.allowed_targets, vec!["T1", "T2", "T3"]);
}

#[test]
fn post_hoc_extension_policy_refused() {
    for (key, code) in [
        ("allow_extension_beyond_budget", "plan-allows-extension"),
        ("allow_target_reordering", "plan-allows-reordering"),
        (
            "allow_post_hoc_checkpoint",
            "plan-allows-post-hoc-checkpoint",
        ),
        (
            "allow_target_selection_after_results",
            "plan-allows-post-result-selection",
        ),
        (
            "stop_on_first_preregistered_trigger",
            "plan-allows-continuation-after-trigger",
        ),
    ] {
        let mut rule = base_rule();
        let current = rule
            .get("stopping_policy")
            .unwrap()
            .get(key)
            .unwrap()
            .as_bool()
            .unwrap();
        rule.get_mut("stopping_policy")
            .unwrap()
            .set(key, PValue::Bool(!current));
        assert_plan_code(code, &rule);
    }
}

#[test]
fn missing_or_unknown_policy_field_refused() {
    let mut rule = base_rule();
    if let PValue::Obj(members) = rule.get_mut("stopping_policy").unwrap() {
        members.retain(|(k, _)| k != "allow_extension_beyond_budget");
    }
    assert_plan_code("invalid-plan", &rule);
    let mut rule = base_rule();
    rule.get_mut("stopping_policy")
        .unwrap()
        .set("extra", PValue::Bool(false));
    assert_plan_code("invalid-plan", &rule);
}

#[test]
fn bad_target_lists_refused() {
    for targets in [
        PValue::Arr(vec![]),
        PValue::Arr(vec![PValue::str("T1"), PValue::str("T1")]),
        PValue::Arr(vec![PValue::str("")]),
        PValue::str("T1"),
    ] {
        let mut rule = base_rule();
        set_rule(&mut rule, "targets", targets);
        assert_plan_code("invalid-plan", &rule);
    }
}

#[test]
fn conflicting_modes_refused() {
    let mut rule = base_rule();
    set_rule(&mut rule, "target_budget", PValue::Int(3));
    assert_plan_code("invalid-plan", &rule);
    let rule2 = base_rule_budget_pool(&["A", "B"], 3, vec![cp(2, Some(2), None)]);
    assert_plan_code("invalid-plan", &rule2);
}

#[test]
fn bad_checkpoints_refused() {
    let cases = vec![
        vec![],
        vec![cp(0, Some(1), None)],
        vec![cp(4, Some(1), None)],
        vec![cp(2, Some(1), None), cp(2, Some(2), None)],
        vec![cp(2, None, None)],
        vec![cp(2, Some(3), None)],
    ];
    for cps in cases {
        let mut rule = base_rule();
        set_rule(&mut rule, "checkpoints", PValue::Arr(cps));
        assert_plan_code("invalid-plan", &rule);
    }
}

#[test]
fn ambiguous_checkpoint_refused() {
    let mut rule = base_rule();
    set_rule(
        &mut rule,
        "checkpoints",
        PValue::Arr(vec![cp(2, Some(1), Some(1))]),
    );
    assert_plan_code("invalid-plan-ambiguous-checkpoint", &rule);
}

#[test]
fn bad_schema_and_attempt_budget_refused() {
    let mut rule = base_rule();
    set_rule(&mut rule, "schema", PValue::str("wrong"));
    assert_plan_code("invalid-plan", &rule);
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Int(0));
    assert_plan_code("invalid-plan", &rule);
    let mut rule = base_rule();
    set_rule(&mut rule, "per_target_attempt_budget", PValue::Bool(true));
    assert_plan_code("invalid-plan", &rule);
}

// ---------------------------------------------------------------------------
// Checkpoint interval
// ---------------------------------------------------------------------------

#[test]
fn preregistered_checkpoint_interval() {
    let out = rs::checkpoint_wilson(&base_rule(), 2, 1, Some(2), None).unwrap();
    assert!(pv_bool(&out, &["preregistered_checkpoint"]));
    assert_eq!(pv_i64(&out, &["checkpoint"]), 2);
    assert_eq!(pv_i64(&out, &["interval", "k"]), 1);
    assert_eq!(pv_i64(&out, &["interval", "n"]), 2);
    assert!(pv_bool(&out, &["interval", "defined"]));
}

#[test]
fn default_n_is_checkpoint() {
    let out = rs::checkpoint_wilson(&base_rule(), 3, 2, None, None).unwrap();
    assert_eq!(pv_i64(&out, &["interval", "n"]), 3);
    assert!(pv_f64(&out, &["interval", "high"]) < 1.0);
}

#[test]
fn unpreregistered_checkpoint_refused() {
    for cp_value in [0, 1, 4] {
        let err = rs::checkpoint_wilson(&base_rule(), cp_value, 1, Some(2), None).unwrap_err();
        assert_eq!(err.code(), "checkpoint-not-preregistered");
    }
}

#[test]
fn checkpoint_interval_zero_trials_explicit() {
    let out = rs::checkpoint_wilson(&base_rule(), 2, 0, Some(0), None).unwrap();
    assert!(!pv_bool(&out, &["interval", "defined"]));
    assert!(pv_path(&out, &["interval", "low"]).is_null());
}

// ---------------------------------------------------------------------------
// Protocol
// ---------------------------------------------------------------------------

#[test]
fn committed_protocol_exists_and_validates() {
    let path = repo_root().join(PROTOCOL_REL);
    assert!(path.is_file());
    let protocol = rs::load_protocol(&path).unwrap();
    let norm = rs::validate_protocol(&protocol).unwrap();
    assert_eq!(pv_str(&norm, &["schema"]), rs::PROTOCOL_SCHEMA);
    assert!(!pv_bool(&norm, &["retroactive"]));
    assert_eq!(pv_i64(&norm, &["per_target_attempt_budget"]), 1);
    assert!(pv_i64(&norm, &["max_targets_per_sequence"]) <= 3);
    assert_eq!(pv_f64(&norm, &["confidence_level"]), 0.95);
}

#[test]
fn protocol_instantiation_and_extension_refusal() {
    let path = repo_root().join(PROTOCOL_REL);
    let protocol = rs::load_protocol(&path).unwrap();
    let max_targets = pv_i64(&protocol, &["max_targets_per_sequence"]);
    let targets: Vec<PValue> = (1..=max_targets)
        .map(|i| PValue::str(format!("T{i}")))
        .collect();
    let rule = rs::protocol_to_rule(&protocol, &PValue::Arr(targets.clone())).unwrap();
    let norm = rs::validate_rule(&rule).unwrap();
    assert_eq!(norm.target_budget, max_targets);
    assert_eq!(norm.per_target_attempt_budget, 1);
    let mut extended = targets;
    extended.push(PValue::str("T-extra"));
    let err = rs::protocol_to_rule(&protocol, &PValue::Arr(extended)).unwrap_err();
    assert_eq!(err.code(), "plan-extension");
}

#[test]
fn protocol_rejects_retroactivity_and_missing_interval_requirement() {
    let path = repo_root().join(PROTOCOL_REL);
    let mut protocol = rs::load_protocol(&path).unwrap();
    set_rule(&mut protocol, "retroactive", PValue::Bool(true));
    assert!(rs::validate_protocol(&protocol).is_err());
    let mut protocol = rs::load_protocol(&path).unwrap();
    if let Some(rate) = protocol.get_mut("rate_reporting") {
        rate.set("require_interval_on_every_rate", PValue::Bool(false));
    }
    assert!(rs::validate_protocol(&protocol).is_err());
    let mut protocol = rs::load_protocol(&path).unwrap();
    if let Some(selection) = protocol.get_mut("target_selection") {
        selection.set("post_result_selection_allowed", PValue::Bool(true));
    }
    assert!(rs::validate_protocol(&protocol).is_err());
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn run_cli(args: &[String]) -> Run {
    run_bin_in("rate_stats", args, &repo_root(), &[])
}

#[test]
fn wilson_cli_deterministic() {
    let a = run_cli(&strings(&["wilson", "91", "100"]));
    let b = run_cli(&strings(&["wilson", "91", "100"]));
    assert_eq!(a.code, 0, "{}", a.stderr);
    assert_eq!(a.stdout, b.stdout);
    let data = parse_j(&a.stdout);
    assert_eq!(data.get("k").and_then(|v| v.as_i64()), Some(91));
    assert_eq!(data.get("n").and_then(|v| v.as_i64()), Some(100));
    assert_eq!(data.get("defined").and_then(|v| v.as_bool()), Some(true));
}

#[test]
fn wilson_cli_invalid_input_nonzero() {
    let r = run_cli(&strings(&["wilson", "11", "10"]));
    assert_eq!(r.code, 2, "{}", r.stderr);
    let data = parse_j(&r.stdout);
    assert_eq!(data.get("ok").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(j_str(&data, &["error", "code"]), "invalid-input");
}

#[test]
fn evaluate_and_validate_protocol_cli() {
    let tmp = TempDir::new("rate-cli");
    let root = tmp.path();
    let plan = root.join("plan.json");
    let observations_path = root.join("obs.json");
    fs::write(&plan, base_rule().dumps_canonical(true)).unwrap();
    fs::write(
        &observations_path,
        observations(vec![obs("T1", "success", 1), obs("T2", "success", 1)]).dumps_canonical(true),
    )
    .unwrap();
    let args = strings(&[
        "evaluate",
        "--rule",
        plan.to_str().unwrap(),
        "--observations",
        observations_path.to_str().unwrap(),
    ]);
    let r1 = run_cli(&args);
    let r2 = run_cli(&args);
    assert_eq!(r1.code, 0, "{}", r1.combined());
    assert_eq!(r1.stdout, r2.stdout);
    let data = parse_j(&r1.stdout);
    assert_eq!(data.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        data.get("decision").and_then(|v| v.as_str()),
        Some("stop-success-with-preregistered-evidence")
    );
    let bad_args = strings(&[
        "evaluate",
        "--rule",
        plan.to_str().unwrap(),
        "--observations",
        observations_path.to_str().unwrap(),
        "--requested-stop",
        "1",
    ]);
    let bad = run_cli(&bad_args);
    assert_eq!(bad.code, 2);
    let bad_data = parse_j(&bad.stdout);
    assert_eq!(bad_data.get("ok").and_then(|v| v.as_bool()), Some(false));
    assert_eq!(
        j_str(&bad_data, &["error", "code"]),
        "checkpoint-not-preregistered"
    );

    let proto = run_cli(&strings(&[
        "validate-protocol",
        "--protocol",
        repo_root().join(PROTOCOL_REL).to_str().unwrap(),
    ]));
    assert_eq!(proto.code, 0, "{}", proto.combined());
    let pdata = parse_j(&proto.stdout);
    assert_eq!(pdata.get("ok").and_then(|v| v.as_bool()), Some(true));
}
