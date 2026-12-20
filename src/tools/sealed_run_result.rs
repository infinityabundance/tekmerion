//! Native port of `research/sealed/reserve3/attempt2/build_run_result.py`
//! (T11.131.6). **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const RUN_RESULT_TASK: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";

#[derive(Debug, Clone)]
struct Cap {
    group: i64,
    rc: i64,
    sampled_group_peak_rss_kb: i64,
    max_process_vmhwm_kb: i64,
    elapsed_s: f64,
}

fn cap_to_pv(cap: &Cap) -> PValue {
    PValue::obj(vec![
        ("group", PValue::int(cap.group)),
        ("rc", PValue::int(cap.rc)),
        (
            "sampled_group_peak_rss_kb",
            PValue::int(cap.sampled_group_peak_rss_kb),
        ),
        (
            "max_process_vmhwm_kb",
            PValue::int(cap.max_process_vmhwm_kb),
        ),
        ("elapsed_s", PValue::float(cap.elapsed_s)),
    ])
}

fn cap_repr_list(caps: &[Cap]) -> String {
    let parts: Vec<String> = caps
        .iter()
        .map(|cap| {
            format!(
                "{{'group': {}, 'rc': {}, 'sampled_group_peak_rss_kb': {}, 'max_process_vmhwm_kb': {}, 'elapsed_s': {}}}",
                cap.group,
                cap.rc,
                cap.sampled_group_peak_rss_kb,
                cap.max_process_vmhwm_kb,
                crate::tools::measurement_util::py_float_repr(cap.elapsed_s)
            )
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

fn parse_caps(text: &str) -> Vec<Cap> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let mut search = 0usize;
        while let Some(relative) = line[search..].find("cap.sh: group=") {
            let start = search + relative;
            let mut rest = &line[start + "cap.sh: group=".len()..];
            let take = |rest: &mut &str| -> Option<String> {
                let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
                let value = rest[..end].to_string();
                if end < rest.len() {
                    *rest = &rest[end + 1..];
                } else {
                    *rest = "";
                }
                Some(value)
            };
            let group = take(&mut rest).and_then(|v| v.parse::<i64>().ok());
            let rc = if rest.starts_with("rc=") {
                rest = &rest[3..];
                take(&mut rest).and_then(|v| v.parse::<i64>().ok())
            } else {
                None
            };
            let sampled = if rest.starts_with("sampled_group_peak_rss_kb=") {
                rest = &rest["sampled_group_peak_rss_kb=".len()..];
                take(&mut rest).and_then(|v| v.parse::<i64>().ok())
            } else {
                None
            };
            let max = if rest.starts_with("max_process_vmhwm_kb=") {
                rest = &rest["max_process_vmhwm_kb=".len()..];
                take(&mut rest).and_then(|v| v.parse::<i64>().ok())
            } else {
                None
            };
            let elapsed = if rest.starts_with("elapsed_s=") {
                rest = &rest["elapsed_s=".len()..];
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                rest[..end].parse::<f64>().ok()
            } else {
                None
            };
            if let (Some(group), Some(rc), Some(sampled), Some(max), Some(elapsed)) =
                (group, rc, sampled, max, elapsed)
            {
                rows.push(Cap {
                    group,
                    rc,
                    sampled_group_peak_rss_kb: sampled,
                    max_process_vmhwm_kb: max,
                    elapsed_s: elapsed,
                });
            }
            search = start + "cap.sh: group=".len();
        }
    }
    rows
}

fn parse_manifest_text(text: &str) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    for line in text.lines() {
        if line.contains('=') && !line.starts_with("===") {
            if let Some((key, value)) = line.split_once('=') {
                fields
                    .entry(key.to_string())
                    .or_insert_with(|| value.to_string());
            }
        }
    }
    fields
}

fn parse_manifest(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = read_text(path)?;
    Ok(parse_manifest_text(&text))
}

fn get_str_pv(value: &PValue) -> Option<&str> {
    value.as_str()
}

pub fn build_run_result_doc(root: &Path) -> Result<PValue, String> {
    let here = root.join("research/sealed/reserve3/attempt2");
    let reserve3 = root.join("research/sealed/reserve3");
    let task = RUN_RESULT_TASK;
    let void_path = reserve3.join("void-attempt1.json");
    let void_ots = reserve3.join("void-attempt1.json.ots");
    let prereg_path = here.join("preregistration.json");
    let prereg_ots = here.join("preregistration.json.ots");
    let preflight_stamp = here.join("preflight-stamp.json");
    let emission_log_path = root.join(".bench/t1111185/emission.log");
    let emission_answer = root.join(".bench/t1111185/emission/answer.txt");
    let cold_log_path = root.join(".bench/t1111185/cold_capture.log");
    let cold_dir = root.join(".bench/t1111185/cold");
    let cold_transcript = cold_dir.join("run/verdict.transcript");
    let cold_isolation = cold_dir.join("run/isolation.txt");
    let cold_manifest = cold_dir.join("manifest.txt");
    let cold_plugin = cold_dir.join("plugin_build/sealed_plugin.cmxs");
    let cold_bin = cold_dir.join("cold_build/sealed_clean_cold.exe");
    let active_path = root.join("research/axis-a/sealed-reserve.json");
    let spent_path = root.join("research/axis-a/sealed-reserve-spent.json");
    let proof_log = root.join("research/axis-a/proof-consultations.jsonl");

    let prereg = read_json_pv(&prereg_path)?;
    let emission_log = read_text(&emission_log_path)?;
    let cold_log = read_text(&cold_log_path)?;
    let transcript = read_text(&cold_transcript)?;
    let manifest = parse_manifest(&cold_manifest)?;
    let isolation = parse_manifest(&cold_isolation)?;
    let emission_caps = parse_caps(&emission_log);
    let cold_caps = parse_caps(&cold_log);
    if emission_caps.len() != 1 {
        return Err(format!(
            "build_run_result: expected 1 emission cap line, got {}",
            emission_caps.len()
        ));
    }
    let inner = cold_caps.iter().find(|cap| cap.rc == 134);
    let outer = cold_caps.iter().find(|cap| cap.rc == 5);
    let (Some(inner), Some(outer)) = (inner, outer) else {
        return Err(format!(
            "build_run_result: cold cap lines unexpected: {}",
            cap_repr_list(&cold_caps)
        ));
    };
    if !transcript.contains("Fatal error: allocation failure during minor GC") {
        return Err("build_run_result: expected cap allocation failure in transcript".to_string());
    }
    let route = emission_log
        .lines()
        .find(|line| line.starts_with("ROUTE_SELECTION"))
        .map(|s| PValue::str(s))
        .unwrap_or(PValue::Null);
    let wrote = emission_log
        .lines()
        .find(|line| line.starts_with("wrote "))
        .map(|s| PValue::str(s))
        .unwrap_or(PValue::Null);
    let active = read_json_pv(&active_path)?;
    let spent = read_json_pv(&spent_path)?;
    let fingerprints_prereg = prereg
        .get("digests")
        .ok_or_else(|| "preregistration has no digests".to_string())?;
    let frozen_sha = fingerprints_prereg
        .get("frozen_json_sha256")
        .cloned()
        .unwrap_or(PValue::Null);
    let answer_sha = sha256_str(&emission_answer)?;
    let answer_bytes = fs::metadata(&emission_answer)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    let exec_mode_cap = prereg
        .get("execution_mode")
        .and_then(|m| m.get("memory_cap"))
        .cloned()
        .unwrap_or(PValue::Null);
    let exact_emission = prereg
        .get("exact_commands")
        .and_then(|c| c.get("emission"))
        .cloned()
        .unwrap_or(PValue::Null);
    let exact_cold = prereg
        .get("exact_commands")
        .and_then(|c| c.get("cold_capture"))
        .cloned()
        .unwrap_or(PValue::Null);
    let adj_sha = prereg
        .get("frozen_engine")
        .and_then(|f| f.get("adjudicator_binary"))
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let target0 = prereg
        .get("targets")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.first())
        .ok_or_else(|| "preregistration has no targets".to_string())?;
    let object_sha = target0
        .get("object_sha256")
        .cloned()
        .unwrap_or(PValue::Null);
    let query_sha = target0.get("query_sha256").cloned().unwrap_or(PValue::Null);
    let emit_sha = prereg
        .get("frozen_engine")
        .and_then(|f| f.get("engine_binaries"))
        .and_then(|e| e.get("emit"))
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let emit_x86_sha = prereg
        .get("frozen_engine")
        .and_then(|f| f.get("engine_binaries"))
        .and_then(|e| e.get("emit_x86"))
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let guard_sha = prereg
        .get("frozen_engine")
        .and_then(|f| f.get("guard_binary"))
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let freeze_commit = prereg
        .get("freeze_identity")
        .and_then(|f| f.get("commit"))
        .cloned()
        .unwrap_or(PValue::Null);
    let sealed_image = prereg.get("sealed_clean_image");
    let image_manifest_sha = sealed_image
        .and_then(|i| i.get("manifest_sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let image_freeze = sealed_image
        .and_then(|i| i.get("freeze_digest"))
        .cloned()
        .unwrap_or(PValue::Null);
    let image_meta_sha = sealed_image
        .and_then(|i| i.get("meta_sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let allowlist_sha = sealed_image
        .and_then(|i| i.get("allowlist_sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let isolation_subset = PValue::Obj(
        isolation
            .iter()
            .filter(|(key, _)| {
                key.starts_with("isolation_kernel_state_")
                    || matches!(
                        key.as_str(),
                        "isolation_mode"
                            | "isolation_manifest_sha256"
                            | "isolation_freeze_digest"
                            | "isolation_plugin_sha256"
                    )
            })
            .map(|(k, v)| (k.clone(), PValue::str(v.clone())))
            .collect(),
    );
    let manifest_val = |key: &str| -> PValue {
        manifest
            .get(key)
            .map(|s| PValue::str(s.clone()))
            .unwrap_or(PValue::Null)
    };
    let isolation_val = |key: &str| -> PValue {
        isolation
            .get(key)
            .map(|s| PValue::str(s.clone()))
            .unwrap_or(PValue::Null)
    };
    let kernel_rc = manifest
        .get("cold_exit_code")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(134);
    let spent_map = spent.get("spent").and_then(PValue::as_obj);
    let spent_count = spent_map.map(|m| m.len() as i64).unwrap_or(0);
    let target_spent = spent_map
        .map(|m| m.iter().any(|(k, _)| k == task))
        .unwrap_or(false);
    let attempts_list = spent
        .get("attempts")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let attempt1_void_retained = attempts_list.iter().any(|entry| {
        entry.get_i64("attempt") == Some(1) && entry.get_str("status") == Some("voided")
    });
    let attempt2_recorded = attempts_list.iter().any(|entry| {
        entry.get_i64("attempt") == Some(2) && entry.get_str("status") == Some("spent")
    });
    let proof_lines = if proof_log.is_file() {
        read_text(&proof_log)?.lines().count() as i64
    } else {
        0
    };
    let attempt1_prereg_sha = fingerprints_prereg
        .get("attempt1_preregistration_sha256")
        .cloned()
        .unwrap_or(PValue::Null);
    let attempt1_result_sha = fingerprints_prereg
        .get("attempt1_run_result_sha256")
        .cloned()
        .unwrap_or(PValue::Null);
    let void_reason = "attempt 1 was refused before the kernel at op_of/CLI routing; only the object SHA-256 was computed; the object was not decoded, disassembled or copied; no answer and no kernel state were produced";
    let residual = "cold kernel process aborted under the preregistered 2G cap: Fatal error: allocation failure during minor GC; adjudicator rejected ProcessFailed { code: Some(134) }; no kernel verdict or residual term";
    let document = PValue::Obj(vec![
        ("schema".into(), PValue::str("tekmerion.reserve3-attempt2-run-result/v1")),
        ("task".into(), PValue::str(task)),
        ("generated_by".into(), PValue::str("research/sealed/reserve3/attempt2/build_run_result.py")),
        ("generated_for".into(), PValue::str("T11.118.5 (XCII.750) attempt 2 actual outcome")),
        ("statement".into(), PValue::str("second attempt; first refused at routing before the kernel")),
        ("attempt_number".into(), PValue::int(2)),
        ("claim_class".into(), prereg.get("claim_class").cloned().unwrap_or(PValue::Null)),
        ("coverage_claim".into(), PValue::Bool(false)),
        ("admission".into(), PValue::str("not-admitted")),
        ("attempt1_void".into(), PValue::obj(vec![
            ("status", PValue::str("voided")),
            ("preregistration", PValue::str("research/sealed/reserve3/preregistration.json")),
            ("preregistration_sha256", attempt1_prereg_sha),
            ("run_result", PValue::str("research/sealed/reserve3/run-result.json")),
            ("run_result_sha256", attempt1_result_sha),
            ("void_record", PValue::str("research/sealed/reserve3/void-attempt1.json")),
            ("void_record_sha256", PValue::str(sha256_str(&void_path)?)),
            ("void_record_ots", PValue::str("research/sealed/reserve3/void-attempt1.json.ots")),
            ("void_record_ots_sha256", PValue::str(sha256_str(&void_ots)?)),
            ("reason", PValue::str(void_reason)),
            ("returned_to_active_reserve", PValue::Bool(true)),
        ])),
        ("attempts".into(), PValue::obj(vec![
            ("attempt_number", PValue::int(2)),
            ("budget", PValue::int(1)),
            ("emission_attempts", PValue::int(1)),
            ("kernel_replays_started", PValue::int(1)),
            ("used", PValue::int(1)),
            ("cap_fired", PValue::Bool(true)),
            ("cap_limit", exec_mode_cap.clone()),
            ("stopping_rule_observed", PValue::str("attempt budget exhausted: one emission attempt succeeded; the one permitted cold kernel replay was started and the preregistered 2G cap fired (allocation failure during minor GC, kernel rc=134). Recorded as capped; no retry, no second target, no constructor/routing change after the result. Second attempt; the first was refused at routing before the kernel.")),
        ])),
        ("emission".into(), PValue::obj(vec![
            ("rc", PValue::int(emission_caps[0].rc)),
            ("command", exact_emission),
            ("route_selection", route),
            ("plan_route_class", PValue::str("forward-mont")),
            ("wrote_line", wrote),
            ("answer_emitted", PValue::Bool(true)),
            ("answer_path", PValue::str(".bench/t1111185/emission/answer.txt")),
            ("answer_sha256", PValue::str(answer_sha.clone())),
            ("answer_bytes", PValue::int(answer_bytes)),
            ("refusal_line", PValue::Null),
            ("cap", cap_to_pv(&emission_caps[0])),
        ])),
        ("cold_capture".into(), PValue::obj(vec![
            ("rc", PValue::int(outer.rc)),
            ("command", exact_cold),
            ("mode", PValue::str("cold")),
            ("fork_server_used", PValue::Bool(false)),
            ("preloaded_mont_help", PValue::Bool(false)),
            ("extra_modules", PValue::Arr(Vec::new())),
            ("adjudicator", PValue::obj(vec![
                ("path", PValue::str("target/release/adjudicate")),
                ("sha256", adj_sha.clone()),
            ])),
            ("cold_bin_sha256", PValue::str(sha256_str(&cold_bin)?)),
            ("plugin_sha256", PValue::str(sha256_str(&cold_plugin)?)),
            ("expected_statement_source", manifest_val("expected_statement_source")),
            ("expected_statement_sha256", manifest_val("expected_statement_sha256")),
            ("expected_object_sha256", manifest_val("expected_object_sha256")),
            ("cold_wall_s", manifest_val("cold_wall_s")),
            ("kernel_rc", PValue::int(kernel_rc)),
            ("kernel_verdict", PValue::str("capped")),
            ("outcome_class", PValue::str("capped")),
            ("residual", PValue::str(residual)),
            ("cap", PValue::obj(vec![
                ("limit", exec_mode_cap),
                ("fired", PValue::Bool(true)),
                ("failure", PValue::str("Fatal error: allocation failure during minor GC")),
                ("inner_group", PValue::int(inner.group)),
                ("inner_rc", PValue::int(inner.rc)),
                ("inner_sampled_group_peak_rss_kb", PValue::int(inner.sampled_group_peak_rss_kb)),
                ("inner_max_process_vmhwm_kb", PValue::int(inner.max_process_vmhwm_kb)),
                ("inner_elapsed_s", PValue::float(inner.elapsed_s)),
                ("outer_group", PValue::int(outer.group)),
                ("outer_rc", PValue::int(outer.rc)),
                ("outer_sampled_group_peak_rss_kb", PValue::int(outer.sampled_group_peak_rss_kb)),
                ("outer_max_process_vmhwm_kb", PValue::int(outer.max_process_vmhwm_kb)),
                ("outer_elapsed_s", PValue::float(outer.elapsed_s)),
            ])),
            ("isolation", isolation_subset),
            ("transcript_path", PValue::str(".bench/t1111185/cold/run/verdict.transcript")),
            ("transcript_sha256", PValue::str(sha256_str(&cold_transcript)?)),
            ("isolation_path", PValue::str(".bench/t1111185/cold/run/isolation.txt")),
            ("isolation_sha256", PValue::str(sha256_str(&cold_isolation)?)),
            ("manifest_path", PValue::str(".bench/t1111185/cold/manifest.txt")),
            ("manifest_sha256", PValue::str(sha256_str(&cold_manifest)?)),
        ])),
        ("outcome_class".into(), PValue::str("capped")),
        ("kernel_verdict".into(), PValue::str("capped")),
        ("residual".into(), PValue::str(residual)),
        ("fingerprints".into(), PValue::obj(vec![
            ("object_sha256", object_sha),
            ("query_sha256", query_sha.clone()),
            ("statement_sha256", query_sha),
            ("frozen_json_sha256", frozen_sha),
            ("engine_emit_sha256", emit_sha),
            ("engine_emit_x86_sha256", emit_x86_sha),
            ("guard_binary_sha256", guard_sha),
            ("adjudicator_sha256", adj_sha.clone()),
            ("freeze_commit", freeze_commit),
            ("freeze_attestation_sha256", fingerprints_prereg.get("freeze_attestation_sha256").cloned().unwrap_or(PValue::Null)),
            ("guard_manifest_sha256", fingerprints_prereg.get("guard_manifest_sha256").cloned().unwrap_or(PValue::Null)),
            ("harness_manifest_jail_sha256", fingerprints_prereg.get("harness_manifest_jail_sha256").cloned().unwrap_or(PValue::Null)),
            ("preregistration_sha256", PValue::str(sha256_str(&prereg_path)?)),
            ("preregistration_ots_sha256", PValue::str(sha256_str(&prereg_ots)?)),
            ("preflight_stamp_sha256", PValue::str(sha256_str(&preflight_stamp)?)),
            ("void_record_sha256", PValue::str(sha256_str(&void_path)?)),
            ("void_record_ots_sha256", PValue::str(sha256_str(&void_ots)?)),
            ("image_manifest_sha256", image_manifest_sha),
            ("image_freeze_digest", image_freeze),
            ("image_meta_sha256", image_meta_sha),
            ("allowlist_sha256", allowlist_sha),
            ("answer_sha256", PValue::str(answer_sha)),
            ("plugin_sha256", PValue::str(sha256_str(&cold_plugin)?)),
            ("cold_bin_sha256", PValue::str(sha256_str(&cold_bin)?)),
            ("kernel_state_constants_sha256", isolation_val("isolation_kernel_state_constants_sha256")),
            ("kernel_state_axioms_sha256", isolation_val("isolation_kernel_state_axioms_sha256")),
            ("kernel_state_definitions_sha256", isolation_val("isolation_kernel_state_definitions_sha256")),
            ("conclusion_sha256", PValue::Null),
        ])),
        ("spent_ledger_effect".into(), PValue::obj(vec![
            ("active_file_sha256", PValue::str(sha256_str(&active_path)?)),
            ("active_size", active.get("size").cloned().unwrap_or(PValue::Null)),
            ("active_task_list_sha256", active.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("spent_record_sha256", PValue::str(sha256_str(&spent_path)?)),
            ("spent_count", PValue::int(spent_count)),
            ("target_recorded_spent", PValue::Bool(target_spent)),
            ("attempt1_void_retained", PValue::Bool(attempt1_void_retained)),
            ("attempt2_recorded", PValue::Bool(attempt2_recorded)),
            ("archived_v5_sha256", spent.get("archived_v5_sha256").cloned().unwrap_or(PValue::Null)),
            ("pre_reserve3_attempt2_spent_snapshot_sha256", spent.get("pre_reserve3_attempt2_spent_snapshot_sha256").cloned().unwrap_or(PValue::Null)),
        ])),
        ("proof_exposure_log_lines".into(), PValue::int(proof_lines)),
        ("coverage_admission".into(), PValue::str("No coverage or admission claim: the cold replay was capped before any kernel verdict; no evaluator was run and no coverage/ledger cell was changed.")),
    ]);
    let _ = get_str_pv;
    Ok(document)
}

pub fn attempt2_build_run_result_run_cli(argv: &[String]) -> i32 {
    for arg in argv {
        if arg == "-h" || arg == "--help" {
            println!("usage: build_run_result");
            return 0;
        }
    }
    let root = root_abs();
    let doc = match build_run_result_doc(&root) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&doc);
    let destination = root.join("research/sealed/reserve3/attempt2/run-result.json");
    if let Err(error) = write_text(&destination, &text) {
        eprintln!("{error}");
        return 1;
    }
    println!(
        "wrote {}",
        rel_to(&root, &destination).unwrap_or_else(|_| destination.display().to_string())
    );
    println!("run_result_sha256 {}", sha256::hex(text.as_bytes()));
    0
}

fn sha256_str(path: &Path) -> Result<String, String> {
    sha256_file(path)
}
