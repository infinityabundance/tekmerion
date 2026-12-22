//! Ported `tests/test_failed_construction_benchmark.py` (T11.131.8d).
//!
//! Exercises the native `failed_construction_benchmark` library and parse-only
//! CLI on synthetic FCB logs. No HOL Light, kernel build or Python runtime.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tekmerion::tools::failed_construction_benchmark as fcb;
use tekmerion::tools::measurement_util::PValue;

use crate::support::*;

#[allow(clippy::too_many_arguments)]
fn make_step(
    case: &str,
    kind: &str,
    n: i64,
    step: i64,
    feature: &str,
    baseline: i64,
    post: i64,
    post_full: Option<i64>,
    peak: Option<i64>,
    prefix: &str,
    msg_len: i64,
    success_checked: i64,
    verified: i64,
    retained: i64,
    knowledge_thms: i64,
) -> String {
    let post_full = post_full.unwrap_or(post);
    let peak = peak.unwrap_or_else(|| {
        baseline
            .max(post)
            .max(if post_full >= 0 { post_full } else { baseline })
    });
    format!(
        "FCB_STEP case={case} kind={kind} n={n} step={step} feature={feature} \
baseline_live_bytes={baseline} post_live_bytes={post} \
post_full_live_bytes={post_full} peak_live_bytes={peak} \
post_rss_kb=130000 post_hwm_kb=130000 heap_bytes={} \
top_heap_bytes={} alloc_bytes={} \
step_alloc_bytes=1000 elapsed_s={:.6} fail_msg_len={msg_len} \
fail_prefix={prefix} success_checked={success_checked} verified={verified} \
retained={retained} reclaimed=0 knowledge_thms={knowledge_thms} \
construction_nodes=60 full_gc=1 major_collections={step}",
        baseline + 4096,
        baseline + 65536,
        1000000 + step,
        0.001
    )
}

#[allow(clippy::too_many_arguments)]
fn add_case(
    lines: &mut Vec<String>,
    case: &str,
    kind: &str,
    n: i64,
    steps: &[String],
    begin_live: i64,
    end_live: i64,
    fail_count: i64,
    success_count: i64,
    restore_count: i64,
    retained_thms: i64,
    snapshot_verified: i64,
    probe_nodes: (i64, i64),
) {
    lines.push(format!(
        "#   TEK_MEM label=fcb:{case}:begin seq=1 wall_s=0.1 gc_live_bytes={begin_live} \
gc_full_live_bytes={begin_live} gc_heap_words=11324481 \
gc_top_heap_words=13830388 gc_alloc_bytes=1000000 gc_major_collections=10 \
rss_kb=130000 vmhwm_kb=130000 unique_nodes={} \
total_nodes={} unique_node_bytes={} \
tree_node_bytes={} sharing_ratio=1.0 max_term_depth=5 truncated=0",
        probe_nodes.0,
        probe_nodes.1,
        probe_nodes.0 * 24,
        probe_nodes.1 * 24
    ));
    lines.push(format!(
        "FCB_CASE_BEGIN case={case} kind={kind} n={n} workload=hyps=9;vars=1 \
baseline_live_bytes={begin_live} baseline_heap_bytes={} \
baseline_top_heap_bytes={} baseline_rss_kb=130000 \
baseline_hwm_kb=130000 baseline_alloc_bytes=1000000",
        begin_live + 4096,
        begin_live + 65536
    ));
    lines.extend(steps.iter().cloned());
    lines.push(format!(
        "TEK_MEM label=fcb:{case}:end seq=2 wall_s=0.2 gc_live_bytes={end_live} \
gc_full_live_bytes={end_live} gc_heap_words=11324481 \
gc_top_heap_words=13830388 gc_alloc_bytes=2000000 gc_major_collections=20 \
rss_kb=130000 vmhwm_kb=130000 unique_nodes={} \
total_nodes={} unique_node_bytes={} \
tree_node_bytes={} sharing_ratio=1.0 max_term_depth=5 truncated=0",
        probe_nodes.0,
        probe_nodes.1,
        probe_nodes.0 * 24,
        probe_nodes.1 * 24
    ));
    lines.push(format!(
        "FCB_CASE_END case={case} kind={kind} n={n} steps={} \
fail_count={fail_count} success_count={success_count} \
restore_count={restore_count} fail_class_bad=0 success_bad=0 \
retained_thms={retained_thms} end_live_bytes={end_live} \
end_heap_bytes={} end_top_heap_bytes={} \
end_rss_kb=130000 end_hwm_kb=130000 end_alloc_bytes=5000000 \
case_alloc_bytes=4000000 elapsed_s=0.100000 reclaim_count=0 \
snapshot_verified={snapshot_verified}",
        steps.len(),
        end_live + 4096,
        end_live + 65536
    ));
}

struct LogConfig {
    fail_live_deltas: BTreeMap<i64, i64>,
    mixed_retain_delta: i64,
    mixed_drop_delta: i64,
    mixed_n: i64,
    restore_count: i64,
    restore_abs_delta: i64,
    fail_prefix: String,
    fail_msg_len: i64,
    bad_success: bool,
    snapshot_verified: i64,
    kernel_fp_unchanged: i64,
    errors: i64,
}

impl Default for LogConfig {
    fn default() -> Self {
        let mut fail_live_deltas = BTreeMap::new();
        fail_live_deltas.insert(1, 0);
        fail_live_deltas.insert(10, 32);
        fail_live_deltas.insert(100, 64);
        LogConfig {
            fail_live_deltas,
            mixed_retain_delta: 100000,
            mixed_drop_delta: 100,
            mixed_n: 100,
            restore_count: 3,
            restore_abs_delta: 128,
            fail_prefix: "FWD_CERT_NOMATCH".into(),
            fail_msg_len: 77,
            bad_success: false,
            snapshot_verified: 1,
            kernel_fp_unchanged: 1,
            errors: 0,
        }
    }
}

fn build_log(cfg: &LogConfig) -> String {
    let mut lines = vec![
        "cap.sh: preflight memory available_gb=16 requested_cap_kb=4194304 \
required_available_kb=12582912 safety_factor=3 verdict=allow override=0"
            .to_string(),
        format!(
            "#   FCB_BEGIN schema=1 kernel_constants=303 kernel_axioms=3 \
kernel_definitions=263 kernel_fp=c=303,a=3,d=263,cd=x,dd=y \
n_list={} mixed_n_list={} restore_iterations={} fail_hyps=9 success_hyps=9 vars=1",
            cfg.fail_live_deltas
                .keys()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(","),
            cfg.mixed_n,
            cfg.restore_count
        ),
    ];
    let base = 50_000_000i64;
    for (n, delta) in &cfg.fail_live_deltas {
        let case = format!("fail_{n}");
        let steps: Vec<String> = (1..=*n)
            .map(|i| {
                make_step(
                    &case,
                    "fail",
                    *n,
                    i,
                    "failed_construction",
                    base,
                    base + 1024,
                    Some(base),
                    Some(base + 1024),
                    &cfg.fail_prefix,
                    cfg.fail_msg_len,
                    0,
                    0,
                    0,
                    0,
                )
            })
            .collect();
        add_case(
            &mut lines,
            &case,
            "fail",
            *n,
            &steps,
            base,
            base + delta,
            *n,
            0,
            0,
            0,
            0,
            (11, 11),
        );
    }
    let retain_case = format!("mixed_retain_{}", cfg.mixed_n);
    let mut retain_steps = Vec::new();
    let mut successes = 0i64;
    for i in 1..=cfg.mixed_n {
        if i % 2 == 0 {
            successes += 1;
            retain_steps.push(make_step(
                &retain_case,
                "mixed",
                cfg.mixed_n,
                i,
                "success",
                base,
                base + 1024,
                Some(base),
                None,
                "-",
                0,
                if cfg.bad_success { 0 } else { 1 },
                0,
                1,
                successes,
            ));
        } else {
            retain_steps.push(make_step(
                &retain_case,
                "mixed",
                cfg.mixed_n,
                i,
                "failed_construction",
                base,
                base + 1024,
                Some(base),
                None,
                &cfg.fail_prefix,
                cfg.fail_msg_len,
                0,
                0,
                0,
                successes,
            ));
        }
    }
    add_case(
        &mut lines,
        &retain_case,
        "mixed_retain",
        cfg.mixed_n,
        &retain_steps,
        base,
        base + cfg.mixed_retain_delta,
        cfg.mixed_n / 2,
        successes,
        0,
        if cfg.bad_success {
            (successes - 1).max(0)
        } else {
            successes
        },
        0,
        (300 + successes * 10, 400 + successes * 20),
    );
    let drop_case = format!("mixed_drop_{}", cfg.mixed_n);
    let mut drop_steps = Vec::new();
    for i in 1..=cfg.mixed_n {
        if i % 2 == 0 {
            drop_steps.push(make_step(
                &drop_case,
                "mixed",
                cfg.mixed_n,
                i,
                "success",
                base,
                base + 1024,
                Some(base),
                None,
                "-",
                0,
                if cfg.bad_success { 0 } else { 1 },
                0,
                0,
                0,
            ));
        } else {
            drop_steps.push(make_step(
                &drop_case,
                "mixed",
                cfg.mixed_n,
                i,
                "failed_construction",
                base,
                base + 1024,
                Some(base),
                None,
                &cfg.fail_prefix,
                cfg.fail_msg_len,
                0,
                0,
                0,
                0,
            ));
        }
    }
    add_case(
        &mut lines,
        &drop_case,
        "mixed_drop",
        cfg.mixed_n,
        &drop_steps,
        base,
        base + cfg.mixed_drop_delta,
        cfg.mixed_n / 2,
        cfg.mixed_n / 2,
        0,
        0,
        0,
        (11, 11),
    );
    let restore_case = format!("restore_{}", cfg.restore_count);
    let mut restore_steps = Vec::new();
    for cycle in 1..=cfg.restore_count {
        restore_steps.push(make_step(
            &restore_case,
            "restore",
            cfg.restore_count,
            cycle,
            "failed_construction",
            base,
            base + 1024,
            Some(base),
            None,
            &cfg.fail_prefix,
            cfg.fail_msg_len,
            0,
            0,
            0,
            1,
        ));
        restore_steps.push(make_step(
            &restore_case,
            "restore",
            cfg.restore_count,
            cycle,
            "success",
            base,
            base + 2048,
            Some(base),
            None,
            "-",
            0,
            if cfg.bad_success { 0 } else { 1 },
            0,
            1,
            2,
        ));
        restore_steps.push(make_step(
            &restore_case,
            "restore",
            cfg.restore_count,
            cycle,
            "snapshot_restore",
            base + 2048,
            base + cfg.restore_abs_delta,
            Some(base + cfg.restore_abs_delta),
            None,
            "-",
            0,
            0,
            1,
            0,
            1,
        ));
    }
    add_case(
        &mut lines,
        &restore_case,
        "restore",
        cfg.restore_count,
        &restore_steps,
        base,
        base,
        cfg.restore_count,
        cfg.restore_count,
        cfg.restore_count,
        1,
        cfg.snapshot_verified,
        (11, 11),
    );
    lines.push(format!(
        "FCB_RESTORE_VERIFIED case={restore_case} verified={} total={}",
        cfg.restore_count, cfg.restore_count
    ));
    lines.push(format!(
        "FCB_DONE errors={} kernel_fp_unchanged={} kernel_fp=c=303,a=3,d=263,cd=x,dd=y",
        cfg.errors, cfg.kernel_fp_unchanged
    ));
    lines.push(
        "cap.sh: group=123 rc=0 sampled_group_peak_rss_kb=138184 \
max_process_vmhwmm_kb=132140 elapsed_s=42.000"
            .replace("vmhwmm", "vmhwm"),
    );
    lines.join("\n")
}

fn default_log() -> String {
    build_log(&LogConfig::default())
}

fn failure_texts(report: &PValue) -> Vec<String> {
    pv_arr(report, &["gate", "failures"])
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect()
}

#[test]
fn kv_parser_parses_values() {
    let rec = fcb::parse_kv_line(
        "FCB_STEP case=fail_10 kind=fail n=10 step=1 feature=failed_construction \
post_live_bytes=52725464 elapsed_s=0.002858 fail_prefix=FWD_CERT_NOMATCH",
        "FCB_STEP ",
    );
    assert_eq!(pv_str(&rec, &["case"]), "fail_10");
    assert_eq!(pv_i64(&rec, &["n"]), 10);
    assert_eq!(pv_i64(&rec, &["post_live_bytes"]), 52725464);
    assert!((pv_f64(&rec, &["elapsed_s"]) - 0.002858).abs() < 1e-12);
    assert_eq!(pv_str(&rec, &["fail_prefix"]), "FWD_CERT_NOMATCH");
}

#[test]
fn parser_handles_hol_prompt_and_cap_lines() {
    let parsed = fcb::parse_log_text(&default_log());
    assert!(!matches!(pv_path(&parsed, &["begin"]), PValue::Null));
    assert_eq!(pv_str(&parsed, &["begin", "n_list"]), "1,10,100");
    assert_eq!(pv_i64(&parsed, &["done", "kernel_fp_unchanged"]), 1);
    assert!(pv_path(&parsed, &["case_begins"]).get("fail_1").is_some());
    assert!(pv_path(&parsed, &["case_ends"]).get("fail_100").is_some());
    assert!(!pv_arr(&parsed, &["steps"]).is_empty());
    assert!(pv_path(&parsed, &["probe"])
        .get("fcb:fail_1:begin")
        .is_some());
    assert_eq!(pv_str(&parsed, &["cap_preflight", "verdict"]), "allow");
    assert!(!matches!(pv_path(&parsed, &["cap_summary"]), PValue::Null));
    assert_eq!(pv_i64(&parsed, &["cap_summary", "rc"]), 0);
}

#[test]
fn linear_regression_and_bounded_slope() {
    let reg = fcb::linear_regression(&[0.0, 1.0, 2.0], &[1.0, 3.0, 5.0]).unwrap();
    assert!((pv_f64(&reg, &["slope"]) - 2.0).abs() < 1e-12);
    assert!((pv_f64(&reg, &["intercept"]) - 1.0).abs() < 1e-12);
    assert!((pv_f64(&reg, &["r2"]) - 1.0).abs() < 1e-12);
    let reg0 = fcb::linear_regression(&[1.0, 2.0, 3.0], &[5.0, 5.0, 5.0]).unwrap();
    assert!((pv_f64(&reg0, &["slope"]) - 0.0).abs() < 1e-12);
    assert!((pv_f64(&reg0, &["r2"]) - 1.0).abs() < 1e-12);
}

#[test]
fn analyze_and_gate_pass_bounded() {
    let parsed = fcb::parse_log_text(&default_log());
    let report = fcb::analyze_log(&parsed);
    assert!(
        pv_bool(&report, &["gate", "passed"]),
        "{:?}",
        failure_texts(&report)
    );
    let scaling = pv_path(&report, &["scaling", "failed_construction"]);
    assert!(pv_f64(scaling, &["slope_bytes_per_failure", "slope"]) <= 1.0);
    let pair = &pv_arr(&report, &["scaling", "abandoned_vs_legitimate"])[0];
    assert_eq!(pv_i64(pair, &["retained_thms"]), 50);
    assert!(pv_i64(pair, &["legit_growth_bytes"]) > 0);
    assert!(pv_i64(pair, &["legit_bytes_per_retained_theorem"]) > 0);
    let rest = pv_path(&report, &["cases", "restore_3", "restoration"]);
    assert_eq!(pv_i64(rest, &["verified_count"]), 3);
    assert_eq!(pv_i64(rest, &["max_abs_delta_bytes"]), 128);
}

#[test]
fn gate_rejects_unbounded_abandoned_growth() {
    let mut cfg = LogConfig::default();
    cfg.fail_live_deltas.insert(1, 0);
    cfg.fail_live_deltas.insert(10, 100000);
    cfg.fail_live_deltas.insert(100, 10_000_000);
    let report = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg)));
    assert!(!pv_bool(&report, &["gate", "passed"]));
    let failures = failure_texts(&report);
    assert!(failures
        .iter()
        .any(|f| f.contains("retained live delta") || f.contains("live slope")));
    let mut cfg_drop = LogConfig::default();
    cfg_drop.mixed_drop_delta = 10_000_000;
    let report_drop = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg_drop)));
    assert!(!pv_bool(&report_drop, &["gate", "passed"]));
    assert!(failure_texts(&report_drop)
        .iter()
        .any(|f| f.contains("mixed-drop")));
}

#[test]
fn gate_rejects_failure_unbounded_or_wrong_class() {
    let mut cfg = LogConfig::default();
    cfg.fail_prefix = "NOFAIL".into();
    let report = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg)));
    assert!(!pv_bool(&report, &["gate", "passed"]));
    assert!(!pv_bool(
        &report,
        &["cases", "fail_1", "failure_steps_classified"]
    ));
    let mut cfg_long = LogConfig::default();
    cfg_long.fail_msg_len = 2000;
    let report_long = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg_long)));
    assert!(!pv_bool(&report_long, &["gate", "passed"]));
    let mut cfg_guard = LogConfig::default();
    cfg_guard.fail_prefix = "FWD_ARITH_GUARD".into();
    let report_guard = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg_guard)));
    assert!(!pv_bool(&report_guard, &["gate", "passed"]));
    assert!(failure_texts(&report_guard)
        .iter()
        .any(|f| f.contains("FWD_CERT_NOMATCH")));
}

#[test]
fn gate_rejects_missing_success_verification_and_restore() {
    let mut cfg = LogConfig::default();
    cfg.bad_success = true;
    let report = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg)));
    assert!(!pv_bool(&report, &["gate", "passed"]));
    assert!(failure_texts(&report)
        .iter()
        .any(|f| f.contains("successes") || f.contains("retained")));
    let mut cfg_restore = LogConfig::default();
    cfg_restore.restore_abs_delta = 50_000_000;
    let report_restore = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg_restore)));
    assert!(!pv_bool(&report_restore, &["gate", "passed"]));
    assert!(failure_texts(&report_restore)
        .iter()
        .any(|f| f.contains("post-restore")));
    let mut cfg_snap = LogConfig::default();
    cfg_snap.snapshot_verified = 0;
    let report_snap = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg_snap)));
    assert!(!pv_bool(&report_snap, &["gate", "passed"]));
    assert!(failure_texts(&report_snap)
        .iter()
        .any(|f| f.contains("snapshot verification")));
}

#[test]
fn gate_rejects_kernel_fingerprint_change_and_errors() {
    let mut cfg = LogConfig::default();
    cfg.kernel_fp_unchanged = 0;
    let report_fp = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg)));
    assert!(!pv_bool(&report_fp, &["gate", "passed"]));
    assert!(failure_texts(&report_fp)
        .iter()
        .any(|f| f.contains("kernel fingerprint")));
    let mut cfg_err = LogConfig::default();
    cfg_err.errors = 1;
    let report_err = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg_err)));
    assert!(!pv_bool(&report_err, &["gate", "passed"]));
}

#[test]
fn legitimate_growth_is_reported_not_failed() {
    let mut cfg = LogConfig::default();
    cfg.mixed_retain_delta = 500_000;
    cfg.mixed_drop_delta = 100;
    let report = fcb::analyze_log(&fcb::parse_log_text(&build_log(&cfg)));
    assert!(
        pv_bool(&report, &["gate", "passed"]),
        "{:?}",
        failure_texts(&report)
    );
    let pair = &pv_arr(&report, &["scaling", "abandoned_vs_legitimate"])[0];
    assert_eq!(pv_i64(pair, &["legit_growth_bytes"]), 499_900);
    assert!((pv_f64(pair, &["abandoned_delta_bytes"]) - 100.0).abs() < 1e-9);
    assert!(pv_i64(pair, &["legit_bytes_per_retained_theorem"]) > 0);
}

#[test]
fn script_assembly_uses_real_block_probe_and_driver() {
    let script = fcb::build_script(&[1, 10], &[10], true, 2, 1, 1, 1, true, 9, 9, 1).unwrap();
    for token in [
        "#load \"unix.cma\";;",
        "module Tek_mem_probe = struct",
        "open Hol_lib",
        "let fcb_n_list = [1; 10];;",
        "let fcb_mixed_n_list = [10];;",
        "let fcb_restore_iterations = 2;;",
        "fwd_prove_imps",
        "fwd_reclaim_after_failure",
        "fcb_restore_snapshot",
        "FCB_STEP",
        "FCB_DONE",
        "stage_terms",
    ] {
        assert!(script.contains(token), "missing token {token}");
    }
    let driver =
        fs::read_to_string(repo_root().join("tests/failed_construction_benchmark_driver.ml"))
            .unwrap();
    for token in [
        "fwd_prove_imps",
        "fcb_check_theorem",
        "hyp th = []",
        "aconv (concl th) (bridge_mk_imps ths goal)",
        "stamp_of th",
        "MP acc h",
        "fcb_restore_snapshot",
        "fcb_kernel_fp",
        "Gc.full_major",
        "FCB_STEP",
        "FCB_CASE_END",
        "FCB_DONE",
    ] {
        assert!(driver.contains(token), "driver missing token {token}");
    }
    assert!(driver.contains("fcb_attempt_fail"));
    assert!(driver.contains("\"fcb_fail\""));
    let bridge = fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml")).unwrap();
    let block = fcb::extract_named_block(&bridge, "FWD_CERT_STANDALONE").unwrap();
    for token in [
        "fwd_prove_imps",
        "fwd_reclaim_after_failure",
        "FWD_CERT_NOMATCH",
        "fwd_truncate_failure_message",
    ] {
        assert!(block.contains(token), "block missing token {token}");
    }
}

#[test]
fn extract_named_block_refuses_missing_or_duplicate() {
    assert!(fcb::extract_named_block("(* BEGIN X *)a(* END Y *)", "X").is_err());
    assert!(
        fcb::extract_named_block("(* BEGIN X *)(* END X *)(* BEGIN X *)(* END X *)", "X").is_err()
    );
}

#[test]
fn declared_tolerances_and_failure_prefix() {
    assert!(fcb::tolerance_i64("max_live_bytes_per_failure") > 0);
    assert!(fcb::tolerance_i64("max_total_live_bytes") > 0);
    assert!(fcb::tolerance_i64("max_fail_message_bytes") >= 512);
    assert_eq!(fcb::EXPECTED_FAIL_PREFIX, "FWD_CERT_NOMATCH");
    assert!(fcb::ALLOWED_FAIL_PREFIXES.contains(&fcb::EXPECTED_FAIL_PREFIX));
}

#[test]
fn summarize_report_contains_table_and_gate() {
    let report = fcb::analyze_log(&fcb::parse_log_text(&default_log()));
    let text = fcb::summarize_report(&report);
    assert!(text.contains("fail_1"));
    assert!(text.contains("mixed_retain_100"));
    assert!(text.contains("restoration restore_3"));
    assert!(text.contains("gate: PASS"));
}

#[test]
fn probe_roots_are_bounded_in_driver() {
    let driver =
        fs::read_to_string(repo_root().join("tests/failed_construction_benchmark_driver.ml"))
            .unwrap();
    assert!(driver.contains("fcb_probe_roots !knowledge 64"));
    assert_eq!(driver.matches("fcb_probe_roots !knowledge 64").count(), 4);
    assert!(driver.contains("knowledge_nodes"));
}

#[test]
fn cli_parse_only_gate_exit_codes() {
    let tmp = TempDir::new("fcb-cli");
    let good = write_text(tmp.path(), "good.log", &default_log());
    let out_good = tmp.path().join("good.json");
    let result = run_bin(
        "failed_construction_benchmark",
        &[
            "--parse-only".into(),
            good.to_string_lossy().into_owned(),
            "--out".into(),
            out_good.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(result.code, 0, "{}", result.combined());
    assert!(out_good.is_file());

    let mut cfg = LogConfig::default();
    cfg.fail_live_deltas.insert(1, 0);
    cfg.fail_live_deltas.insert(10, 100000);
    cfg.fail_live_deltas.insert(100, 10_000_000);
    let bad = write_text(tmp.path(), "bad.log", &build_log(&cfg));
    let out_bad = tmp.path().join("bad.json");
    let result = run_bin(
        "failed_construction_benchmark",
        &[
            "--parse-only".into(),
            bad.to_string_lossy().into_owned(),
            "--out".into(),
            out_bad.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(result.code, 3, "{}", result.combined());
    assert!(result.stdout.contains("gate: FAIL"), "{}", result.stdout);
    let doc = parse_j_file(&out_bad);
    assert_eq!(j_bool(&doc, &["gate", "passed"]), false);
}
