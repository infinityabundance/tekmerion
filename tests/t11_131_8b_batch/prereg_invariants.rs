//! Ported `test_t111120_final_prereg` and `test_t111121_outcome_labels`
//! (T11.131.8b).
//!
//! Permanent committed-data invariants. OTS anchors are verified offline with
//! the native `ots_status::parse_ots` parser rather than spawning an external
//! Python OTS client.

use std::collections::BTreeSet;
use std::fs;

use tekmerion::tools::ots_status;
use tekmerion::tools::py_json::J;

use crate::support::*;

const ANSWER_SHA256: &str = "7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901";
const ANSWER_BYTES: i64 = 428057;

// ---------------------------------------------------------------------------
// test_t111120_final_prereg
// ---------------------------------------------------------------------------

const PREREG_SHA256: &str = "8fd6ef6c156088a44984fe54dc09565056048bd29033a177e67ec4645e3ad666";
const PREREG_OTS_SHA256: &str = "32ce867e2caeb31de979408dfe597e9034aebcae6f42abeddb909dda1b1aa7f8";
const DECISION_0025_SHA256: &str =
    "1ec6e5a69a4d13838cc363352a186ad993758c7c7915399c10ecbfbccd5b13ec";

fn final_dir() -> std::path::PathBuf {
    repo_root().join("research/sealed/reserve3/attempt2/reexecution/final")
}

fn machine_line_int(text: &str, key: &str) -> Option<i64> {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(value) = rest.strip_prefix(':') {
                return value.trim().parse::<i64>().ok();
            }
        }
    }
    None
}

#[test]
fn test_t111120_decision_authorization_and_hash() {
    let decision = repo_root().join("research/decisions/0025-attempt2-final-memory-cap.md");
    assert!(decision.is_file());
    assert_eq!(sha256_file(&decision), DECISION_0025_SHA256);
    let text = fs::read_to_string(&decision).unwrap();
    let value =
        machine_line_int(&text, "authorized-max-gb").expect("decision 0025 machine line missing");
    assert_eq!(value, 28);
}

#[test]
fn test_t111120_preregistration_frozen_fields() {
    let p = parse_j_file(&final_dir().join("preregistration.json"));
    assert_eq!(
        j_str(&p, &["schema"]),
        "tekmerion.reserve3-attempt2-final-preregistration/v1"
    );
    assert_eq!(j_str(&p, &["task"]), "T11.120.1");
    assert!(j_bool(&p, &["not_a_new_attempt"]));
    assert!(j_bool(&p, &["target_remains_spent"]));
    assert!(!j_bool(&p, &["answer", "answer_text_read"]));
    assert_eq!(j_str(&p, &["answer", "sha256"]), ANSWER_SHA256);
    assert_eq!(j_i64(&p, &["answer", "bytes"]), ANSWER_BYTES);
    let cap = j_path(&p, &["resource_limit", "final_cap"]);
    assert_eq!(j_str(cap, &["spec"]), "23G");
    assert_eq!(j_i64(cap, &["bytes"]), 23 * 1024i64.pow(3));
    let spec_gb: i64 = j_str(cap, &["spec"]).trim_end_matches('G').parse().unwrap();
    assert!(spec_gb <= 28);
    assert_eq!(j_i64(cap, &["memory_swap_max"]), 0);
    assert_eq!(j_str(cap, &["oom_policy"]), "continue");
    assert_eq!(j_i64(cap, &["required_available_gb"]), 69);
    assert_eq!(
        j_i64(&p, &["resource_limit", "decision", "authorized_max_gb"]),
        28
    );
    assert!(j_str(&p, &["resource_limit", "why_28g_not_run"]).contains("28G"));
    assert_eq!(j_f64(&p, &["rss_sampling", "interval_s"]), 1.0);
    assert_eq!(
        j_str(&p, &["rss_sampling", "log", "path"]),
        "research/experiments/xcii773/rss-samples.jsonl"
    );
    assert!(j_bool(&p, &["outcome_policy", "one_final_run_only"]));
    assert_eq!(j_i64(&p, &["outcome_policy", "retries_permitted"]), 0);
    assert!(!j_bool(&p, &["outcome_policy", "second_cap_permitted"]));
    assert!(j_bool(
        &p,
        &["outcome_policy", "no_coverage_or_admission_claim"]
    ));
    let command = j_str(&p, &["exact_command", "command"]);
    assert_eq!(command.matches("23G").count(), 3);
    assert!(command.contains("--rss-log research/experiments/xcii773/rss-samples.jsonl"));
    assert!(command.contains("--decision research/decisions/0025-attempt2-final-memory-cap.md"));
}

#[test]
fn test_t111120_preregistration_anchored_to_ots_and_preflight() {
    let prereg_path = final_dir().join("preregistration.json");
    let ots_path = final_dir().join("preregistration.json.ots");
    let preflight_path = final_dir().join("preflight-verification.json");
    let prereg = parse_j_file(&prereg_path);
    assert_eq!(sha256_file(&prereg_path), PREREG_SHA256);
    assert_eq!(sha256_file(&ots_path), PREREG_OTS_SHA256);
    assert_eq!(
        j_str(&prereg, &["preregistration_preflight", "sha256"]),
        sha256_file(&preflight_path)
    );
    assert_eq!(
        j_str(&prereg, &["resource_limit", "decision", "sha256"]),
        DECISION_0025_SHA256
    );
    // Native offline OTS parse replaces the external Python OTS client used by
    // the prototype test: the anchored file digest must equal the prereg hash.
    let parsed = ots_status::parse_ots(&fs::read(&ots_path).unwrap()).unwrap();
    assert_eq!(parsed.get_str("file_hash_algorithm"), Some("sha256"));
    assert_eq!(parsed.get_str("anchored_file_digest"), Some(PREREG_SHA256));
}

#[test]
fn test_t111120_run_result_honest_no_verdict_and_no_retry() {
    let r = parse_j_file(&final_dir().join("run-result.json"));
    assert_eq!(j_str(&r, &["preregistration", "sha256"]), PREREG_SHA256);
    assert_eq!(
        j_str(&r, &["preregistration", "ots_sha256"]),
        PREREG_OTS_SHA256
    );
    assert!(j_bool(&r, &["preregistration", "ots_hash_matches_prereg"]));
    assert_eq!(j_str(&r, &["answer", "sha256"]), ANSWER_SHA256);
    assert_eq!(j_i64(&r, &["answer", "bytes_after_result"]), ANSWER_BYTES);
    assert!(!j_bool(&r, &["answer", "changed_after_result"]));
    assert_eq!(
        j_str(&r, &["outcome", "status"]),
        "no verdict: resource limit"
    );
    assert_eq!(j_i64(&r, &["outcome", "kernel_rc"]), 134);
    assert!(!j_bool(&r, &["outcome", "verdict_reached"]));
    assert!(j_path(&r, &["outcome", "conclusion_sha256"]).is_null());
    assert!(j_str(&r, &["outcome", "spend_attempt_bookkeeping", "label"]).contains("no verdict"));
    assert!(j_bool(
        &r,
        &["outcome", "spend_attempt_bookkeeping", "not_refused"]
    ));
    assert!(j_bool(
        &r,
        &[
            "outcome",
            "spend_attempt_bookkeeping",
            "not_a_failure_of_the_target"
        ]
    ));
    assert!(!j_bool(
        &r,
        &[
            "outcome",
            "spend_attempt_bookkeeping",
            "new_attempt_claimed"
        ]
    ));
    assert_eq!(
        j_i64(&r, &["memory", "cgroup", "memory_max_bytes"]),
        23 * 1024i64.pow(3)
    );
    assert_eq!(j_i64(&r, &["memory", "cgroup", "memory_swap_max"]), 0);
    assert_eq!(j_i64(&r, &["memory", "cgroup", "events", "oom_kill"]), 0);
    assert_eq!(j_i64(&r, &["memory", "cgroup", "events", "max"]), 0);
    assert!(!j_bool(&r, &["memory", "cgroup", "memory_peak_equals_max"]));
    assert!(!j_bool(&r, &["memory", "cgroup_cap_fired"]));
    assert!(j_bool(&r, &["stopping_rule_observed"]));
    let evidence_files = j_path(&r, &["evidence_files"])
        .as_obj()
        .expect("evidence_files object");
    for (path, _) in evidence_files {
        assert!(repo_root().join(path).is_file(), "missing evidence {path}");
    }
}

#[test]
fn test_t111120_referenced_evidence_paths_exist_and_answer_not_copied() {
    let evidence_dir = repo_root().join("research/experiments/xcii773");
    for name in [
        "rss-samples.jsonl",
        "rss-summary.json",
        "reexecution.stdout.txt",
        "reexecution.stderr.txt",
        "reexecution.rc.txt",
        "verdict.transcript",
        "ots-info.txt",
        "pre-run-checks.txt",
        "post-run-checks.txt",
    ] {
        assert!(evidence_dir.join(name).is_file(), "{name}");
    }
    for entry in fs::read_dir(&evidence_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_file() {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                path.metadata().unwrap().len() < 8 * 1024 * 1024,
                "{name} exceeds 8 MiB"
            );
            assert!(!name.contains("answer.fed"), "{name}");
        }
    }
}

// ---------------------------------------------------------------------------
// test_t111121_outcome_labels
// ---------------------------------------------------------------------------

const FINAL_RUN_RESULT_ORIGINAL_SHA256: &str =
    "fb04b896ce0542f95e7ad34a344a06d56e23ea2cef0a3b13f72d05697fbae173";
const CONT_PREREG_SHA256: &str = "16252b044092d905740b911d79a6bbc65d741a575fb3ab95d4494b3ca4ee6279";
const CONT_PREREG_OTS_SHA256: &str =
    "af4347cbe6681a3ae0af9b490e81c63aaadd441f4fc64c0210bf30c4c92864a8";
const DECISION_0026_SHA256: &str =
    "bc03ab2d1a953d8f6d101a02e43a1e272fe3c6e1c1d081e688af52ed1c2ff8df";
const CANONICAL_RESOURCE_LABEL: &str = "no_verdict_resource";

fn continuation_dir() -> std::path::PathBuf {
    repo_root().join("research/sealed/reserve3/attempt2/reexecution/continuation")
}

#[test]
fn test_t111121_resource_limited_outcome_class_is_canonical() {
    let final_result = parse_j_file(&final_dir().join("run-result.json"));
    let outcome = j_path(&final_result, &["outcome"]);
    assert_eq!(j_str(outcome, &["outcome_class"]), CANONICAL_RESOURCE_LABEL);
    assert_ne!(j_str(outcome, &["outcome_class"]), "failed");
    assert_ne!(j_str(outcome, &["outcome_class"]), "refused");
    assert_eq!(j_str(outcome, &["status"]), "no verdict: resource limit");
    assert!(!j_bool(outcome, &["verdict_reached"]));
    assert!(j_bool(outcome, &["resource_limit_hit"]));
    assert!(j_bool(
        outcome,
        &["spend_attempt_bookkeeping", "not_refused"]
    ));
    assert!(j_bool(
        outcome,
        &["spend_attempt_bookkeeping", "not_a_failure_of_the_target"]
    ));

    let erratum = j_path(&final_result, &["outcome_label_erratum"]);
    assert_eq!(j_str(erratum, &["task"]), "T11.121.2");
    assert_eq!(j_str(erratum, &["original_outcome_class"]), "failed");
    assert_eq!(
        j_str(erratum, &["canonical_value"]),
        CANONICAL_RESOURCE_LABEL
    );
    assert_eq!(
        j_str(erratum, &["original_run_result_sha256"]),
        FINAL_RUN_RESULT_ORIGINAL_SHA256
    );
    assert_eq!(
        j_str(erratum, &["receipt"]),
        "research/receipts/xcii775-resource-corrected-continuation-prereg.md"
    );

    let prereg_path = final_dir().join("preregistration.json");
    assert_eq!(sha256_file(&prereg_path), PREREG_SHA256);
    assert_eq!(
        sha256_file(&final_dir().join("preregistration.json.ots")),
        PREREG_OTS_SHA256
    );
    let final_prereg = parse_j_file(&prereg_path);
    assert_eq!(j_str(&final_prereg, &["answer", "sha256"]), ANSWER_SHA256);
    assert_eq!(j_i64(&final_prereg, &["answer", "bytes"]), ANSWER_BYTES);
}

#[test]
fn test_t111121_decision_0026_authorization_lines_and_hash() {
    let decision = repo_root()
        .join("research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md");
    assert!(decision.is_file());
    assert_eq!(sha256_file(&decision), DECISION_0026_SHA256);
    let text = fs::read_to_string(&decision).unwrap();
    assert_eq!(machine_line_int(&text, "authorized-max-gb"), Some(200));
    assert_eq!(machine_line_int(&text, "authorized-hard-max-gb"), Some(200));
}

#[test]
fn test_t111121_continuation_preregistration_frozen_fields() {
    let p = parse_j_file(&continuation_dir().join("preregistration.json"));
    assert_eq!(
        j_str(&p, &["schema"]),
        "tekmerion.reserve3-attempt2-continuation-preregistration/v1"
    );
    assert_eq!(j_str(&p, &["task"]), "T11.121.1");
    assert!(j_bool(&p, &["not_a_new_attempt"]));
    assert!(j_bool(&p, &["target_remains_spent"]));
    let exec = j_path(&p, &["execution_status"]);
    assert!(!j_bool(exec, &["executed"]));
    assert!(!j_bool(exec, &["witness_check_run"]));
    assert!(!j_bool(exec, &["pinned_kernel_run"]));
    assert!(j_str(exec, &["reason"]).contains("hardware/credential blocker"));

    let answer = j_path(&p, &["frozen_inputs", "answer"]);
    assert_eq!(j_str(answer, &["sha256"]), ANSWER_SHA256);
    assert_eq!(j_i64(answer, &["bytes"]), ANSWER_BYTES);
    assert_eq!(j_str(answer, &["repin_sha256"]), ANSWER_SHA256);
    assert!(!j_bool(answer, &["answer_text_read"]));
    assert!(j_str(answer, &["privacy"]).contains("hash/size only"));

    let enforcement = j_path(&p, &["resource_enforcement"]);
    assert!(j_str(enforcement, &["mechanism"]).contains("cgroup v2 memory.max only"));
    assert_eq!(j_str(enforcement, &["cgroup_memory_max", "spec"]), "200G");
    assert_eq!(
        j_i64(enforcement, &["cgroup_memory_max", "bytes"]),
        200 * 1024i64.pow(3)
    );
    assert_eq!(j_i64(enforcement, &["memory_swap_max"]), 0);
    assert!(j_bool(
        enforcement,
        &["nested_cap_sh", "must_not_apply_rlimit_as"]
    ));
    assert!(j_bool(
        enforcement,
        &["nested_cap_sh", "normal_cap_sh_unchanged"]
    ));
    assert_eq!(
        j_i64(enforcement, &["authorization", "authorized_max_gb"]),
        200
    );
    assert_eq!(
        j_i64(enforcement, &["authorization", "authorized_hard_max_gb"]),
        200
    );

    assert_eq!(j_f64(&p, &["measurement_protocol", "interval_s"]), 1.0);
    let phases: Vec<String> =
        j_str_array(&p, &["measurement_protocol", "per_phase_markers", "phases"]);
    for phase in ["simulation", "bridge_arithmetic", "final_justification"] {
        assert!(phases.iter().any(|p| p == phase), "{phase}");
    }
    let outcome_policy = j_path(&p, &["outcome_policy"]);
    let classes: Vec<String> = j_str_array(outcome_policy, &["outcome_classes"]);
    assert!(classes.iter().any(|c| c == CANONICAL_RESOURCE_LABEL));
    assert_eq!(
        j_str(outcome_policy, &["resource_limit_label"]),
        CANONICAL_RESOURCE_LABEL
    );
    assert!(j_bool(
        outcome_policy,
        &["not_failed_or_refused_when_resource_limited"]
    ));
    assert!(j_bool(outcome_policy, &["one_primary_run_only"]));
    assert_eq!(j_i64(outcome_policy, &["retries_permitted"]), 0);
    assert!(!j_bool(outcome_policy, &["second_cap_permitted"]));
    assert!(j_str(&p, &["remediation_if_resources_exhaust", "linked_task"]).contains("T11.121.3"));

    let exact = j_str(&p, &["exact_command", "command"]);
    assert!(exact.contains("tools/cap_rss.sh"));
    assert!(exact.contains("200G"));
    assert!(exact.contains(
        "--decision research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md"
    ));
    assert!(!exact.contains("tools/cap.sh --timeout"));
    assert_eq!(
        j_str(&p, &["private_p384_witness", "run_order"]),
        "witness first, pinned answer second, sequential, no other heavy process"
    );
    assert!(!j_bool(&p, &["private_p384_witness", "witness_run_now"]));
    assert_eq!(
        j_i64(&p, &["proof_exposure_precondition", "exposure_log_lines"]),
        0
    );
    assert!(!j_bool(
        &p,
        &["proof_exposure_precondition", "content_read"]
    ));

    let ident = j_path(&p, &["frozen_inputs", "historical_identity"]);
    for key in [
        "capture_driver",
        "adjudicator",
        "frozen_json",
        "freeze_attestation",
        "guard_manifest",
        "harness_manifest_jail",
        "image_allowlist",
        "image_manifest",
        "image_meta",
    ] {
        let node = j_path(ident, &[key]);
        let path = node
            .get("resolved_path")
            .and_then(J::as_str)
            .or_else(|| node.get("path").and_then(J::as_str))
            .unwrap_or_else(|| panic!("missing path for historical_identity.{key}"));
        assert!(
            repo_root().join(path).is_file(),
            "missing frozen_inputs.historical_identity.{key}: {path}"
        );
    }

    // All tool pins must exist or be recorded as retired in the deletion
    // ledger, and every live non-drifted pin must match its hash. Three
    // historical pins changed after this OTS-anchored preregistration
    // (cap.sh and cap_rss.sh in T11.131.8a; rss_sampler.py in T11.124.2-3), and
    // the Python prototypes retired in T11.131.8 are recorded in
    // research/rust-port-deletions.json; the prereg itself is anchored and
    // unchanged, so the drift/retirement is recorded honestly rather than
    // hidden or asserted as current parity.
    let known_drifted: BTreeSet<&str> =
        ["tools/cap.sh", "tools/cap_rss.sh", "tools/rss_sampler.py"]
            .into_iter()
            .collect();
    let ledger = parse_j_file(&repo_root().join("research/rust-port-deletions.json"));
    let retired_paths: BTreeSet<String> = ledger
        .get("deletions")
        .and_then(J::as_arr)
        .into_iter()
        .flat_map(|rows| rows.iter())
        .filter(|row| row.get("status").and_then(J::as_str) == Some("retired"))
        .filter_map(|row| row.get("path").and_then(J::as_str))
        .map(|path| path.to_string())
        .collect();
    let tool_pins = j_path(&p, &["tool_pins"])
        .as_obj()
        .expect("tool_pins object");
    for (rel, pin) in tool_pins {
        let recorded = pin
            .get("sha256")
            .and_then(J::as_str)
            .unwrap_or_else(|| panic!("tool pin {rel} missing sha256"));
        assert!(
            recorded.len() == 64 && recorded.bytes().all(|b| b.is_ascii_hexdigit()),
            "tool pin {rel} malformed sha256"
        );
        let path = repo_root().join(rel);
        if !path.is_file() {
            assert!(
                retired_paths.contains(rel.as_str()),
                "missing tool pin {rel}"
            );
            continue;
        }
        let actual = sha256_file(&path);
        if recorded != actual {
            assert!(
                known_drifted.contains(rel.as_str()),
                "unexpected tool pin drift for {rel}: recorded={recorded} actual={actual}"
            );
        }
    }
}

#[test]
fn test_t111121_continuation_preregistration_ots_anchor() {
    let prereg_path = continuation_dir().join("preregistration.json");
    let ots_path = continuation_dir().join("preregistration.json.ots");
    assert_eq!(sha256_file(&prereg_path), CONT_PREREG_SHA256);
    assert_eq!(sha256_file(&ots_path), CONT_PREREG_OTS_SHA256);
    let parsed = ots_status::parse_ots(&fs::read(&ots_path).unwrap()).unwrap();
    assert_eq!(parsed.get_str("file_hash_algorithm"), Some("sha256"));
    assert_eq!(
        parsed.get_str("anchored_file_digest"),
        Some(CONT_PREREG_SHA256)
    );
}

#[test]
fn test_t111121_receipt_exists() {
    let receipt =
        repo_root().join("research/receipts/xcii775-resource-corrected-continuation-prereg.md");
    assert!(receipt.is_file(), "XCII.775 receipt missing");
    assert!(receipt.metadata().unwrap().len() < 8 * 1024 * 1024);
}
