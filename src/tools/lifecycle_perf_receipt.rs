//! `lifecycle_perf_receipt` — full lifecycle instrumentation and receipts.
//!
//! Native Rust port of `tools/lifecycle_perf_receipt.py`. **Not on the verdict
//! path.**

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::{
    abs_norm, default_root, py_format_g, py_round, read_json_str_py, read_text, sha256_bytes,
    sha256_file, write_text_atomic, PValue,
};

pub const SCHEMA: &str = "tekmerion.lifecycle-perf-receipt/v1";
pub const CAPTURE_SCHEMA: &str = "tekmerion.lifecycle-perf-capture/v1";
pub const PROBE_SCHEMA: &str = "tekmerion.lifecycle-perf-probe/v1";
pub const TASK: &str = "T11.116.15";
pub const RECEIPT: &str = "XCII.739";
pub const DEFAULT_JSON_REL: &str = "research/axis-a/lifecycle-perf-receipt.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/lifecycle-perf-receipt.md";
pub const DEFAULT_CAPTURE_REL: &str = "research/receipts/xcii739-lifecycle-perf-capture.json";
pub const PROFILE_JSON_REL: &str = "research/receipts/xcii721-sealed-check-profile.json";
pub const PROFILE_MD_REL: &str = "research/receipts/xcii721-sealed-check-profiling.md";
pub const MARGINAL_COST_REL: &str = "research/axis-a/marginal-cost.json";
pub const EXPOSURE_LOG_REL: &str = "research/axis-a/proof-consultations.jsonl";
pub const SCHEMA_REL: &str = "research/axis-a/lifecycle-perf-receipt.schema.json";
pub const TODO_REL: &str = "TODO.md";
pub const TODO_ARCHIVE_REL: &str = "research/todo-archive/T11.116.md";
pub const PROBE_SOURCE_REL: &str = "tools/lifecycle_perf_probe.rs";
pub const INCLUDED_SOURCES: &[&str] = &[
    "tools/sparse_linear_cert.rs",
    "tools/incremental_dsfb.rs",
    "tools/native_arith_check.rs",
    "src/tools/arith_derive/exact_int.rs",
    "src/tools/arith_derive/linear_certificate.rs",
];
pub const FIXTURE_SPARSE: &str = "research/fixtures/sparse-linear/fold4.system";
pub const FIXTURE_INC_SYSTEM: &str =
    "research/fixtures/incremental-dsfb/fold4_missing_terminal.system";
pub const FIXTURE_INC_CANDIDATES: &str =
    "research/fixtures/incremental-dsfb/fold4_missing_terminal.candidates";
pub const EXPECTED_CAPTURE_RUNS: &[&str] = &[
    "fold4_sparse_linear_cert",
    "fold4_missing_terminal_incremental_dsfb",
];
pub const STAGES: &[&str] = &[
    "environment_init",
    "input_validation",
    "decode",
    "semantics_normalise",
    "relationships_construct_canonicalise",
    "certificate_eliminate_reconstruct",
    "obstruction_discovery_search",
    "proof_emit",
    "kernel_init_adjudicate",
    "evidence_serialise_replay",
];
pub const STAGE_DEFINITIONS: &[(&str, &str)] = &[
    ("environment_init", "Process/tool environment start, argument and measurement setup, helper/runtime initialization before input work."),
    ("input_validation", "Raw input loading and canonical framing/schema checks before decoding forms."),
    ("decode", "Canonical input grammar decode into forms/matrix/system structures."),
    ("semantics_normalise", "Canonical semantic rebuild/normalisation (matrix construction, atom universe and columns)."),
    ("relationships_construct_canonicalise", "Relationship graph/block/candidate-row construction and canonical ordering."),
    ("certificate_eliminate_reconstruct", "Exact elimination / certificate vector extraction and scaling."),
    ("obstruction_discovery_search", "Obstruction-directed candidate search / relationship discovery."),
    ("proof_emit", "Canonical certificate/proof artefact emission and digest."),
    ("kernel_init_adjudicate", "Adjudication/independent exact verification of the emitted artefact (not a HOL kernel claim)."),
    ("evidence_serialise_replay", "Evidence/certificate serialisation, write/read replay and digest checks."),
];
pub const REQUIRED_TOOLS: &[&str] = &[
    "perf",
    "flamegraph",
    "dhat",
    "heaptrack",
    "valgrind_cachegrind",
    "criterion",
    "tracing",
];
pub const STAGE_NUMERIC_FLOATS: &[&str] = &["wall_s", "cpu_user_s", "cpu_sys_s"];
pub const STAGE_NUMERIC_INTS: &[&str] = &[
    "peak_rss_kb",
    "rss_kb",
    "allocations",
    "alloc_bytes",
    "deallocations",
];

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}

fn val<'a>(value: &'a PValue, key: &str) -> &'a PValue {
    static NULL: PValue = PValue::Null;
    value.get(key).unwrap_or(&NULL)
}

fn truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

fn is_number(value: &PValue) -> bool {
    match value {
        PValue::Int(_) | PValue::UInt(_) => true,
        PValue::Float(f) => f.is_finite(),
        _ => false,
    }
}

fn is_int(value: &PValue) -> bool {
    matches!(value, PValue::Int(_) | PValue::UInt(_))
}

fn number_f64(value: &PValue) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

fn require(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn read_text_checked(root: &Path, rel: &str) -> Result<String, String> {
    let path = root.join(rel);
    if !path.is_file() {
        return Err(format!("missing required input: {rel}"));
    }
    read_text(&path)
}

fn read_json_checked(root: &Path, rel: &str) -> Result<PValue, String> {
    let text = read_text_checked(root, rel)?;
    let value =
        read_json_str_py(&text).map_err(|error| format!("invalid JSON in {rel}: {error}"))?;
    if value.as_obj().is_none() {
        return Err(format!("{rel}: expected a JSON object"));
    }
    Ok(value)
}

pub fn parse_cap_summaries(stderr: &str) -> Vec<PValue> {
    let re = Regex::new(
        r"cap\.sh: group=(\d+) rc=(-?\d+) sampled_group_peak_rss_kb=(\d+) max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)",
    )
    .unwrap();
    let mut out = Vec::new();
    for found in re.find_iter(stderr) {
        let get_int = |idx: usize| -> i64 {
            found
                .group(stderr, idx)
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0)
        };
        let elapsed = found
            .group(stderr, 5)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);
        out.push(obj(vec![
            ("group", PValue::Int(get_int(1))),
            ("rc", PValue::Int(get_int(2))),
            ("sampled_group_peak_rss_kb", PValue::Int(get_int(3))),
            ("max_process_vmhwm_kb", PValue::Int(get_int(4))),
            ("elapsed_s", PValue::Float(elapsed)),
        ]));
    }
    out
}

fn unmeasured_fields_for_stage(stage: &PValue) -> Vec<PValue> {
    let reasons = |field: &str| -> &'static str {
        match field {
            "cpu_user_s" | "cpu_sys_s" | "peak_rss_kb" | "rss_kb" => {
                "not recorded per stage by the reused XCII.721 profile"
            }
            "allocations" | "alloc_bytes" | "deallocations" => {
                "not counted per stage by the reused XCII.721 profile"
            }
            _ => "not measured for this stage; no value is guessed",
        }
    };
    let mut fields = Vec::new();
    for field in STAGE_NUMERIC_FLOATS.iter().chain(STAGE_NUMERIC_INTS.iter()) {
        if val(stage, field).is_null() {
            fields.push(obj(vec![
                ("field", PValue::str(*field)),
                ("reason", PValue::str(reasons(field))),
            ]));
        }
    }
    fields
}

fn xcii721_stage(
    stage: &str,
    components: &[&str],
    buckets: &PValue,
    method: &str,
    profile_rel: &str,
) -> Result<PValue, String> {
    let missing: Vec<&str> = components
        .iter()
        .copied()
        .filter(|name| buckets.get(name).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "XCII.721 bucket(s) missing for {stage}: {:?}",
            missing
        ));
    }
    let mut sum = 0.0f64;
    for name in components {
        let value = val(buckets, name);
        if !is_number(value) || number_f64(value) < 0.0 {
            return Err(format!(
                "XCII.721 bucket value not a non-negative number for {stage}"
            ));
        }
        sum += number_f64(value);
    }
    let wall = py_round(sum, 9);
    let mut entry = obj(vec![
        ("stage", PValue::str(stage)),
        ("status", PValue::str("partial")),
        ("wall_s", PValue::Float(wall)),
        ("cpu_user_s", PValue::Null),
        ("cpu_sys_s", PValue::Null),
        ("peak_rss_kb", PValue::Null),
        ("rss_kb", PValue::Null),
        ("allocations", PValue::Null),
        ("alloc_bytes", PValue::Null),
        ("deallocations", PValue::Null),
        ("method", PValue::str(method)),
        (
            "sources",
            PValue::Arr(
                components
                    .iter()
                    .map(|name| PValue::Str(format!("{profile_rel}#buckets.{name}")))
                    .collect(),
            ),
        ),
        ("unmeasured", PValue::Arr(Vec::new())),
        ("reason", PValue::Null),
    ]);
    entry.set(
        "unmeasured",
        PValue::Arr(unmeasured_fields_for_stage(&entry)),
    );
    Ok(entry)
}

fn not_applicable_stage(stage: &str, reason: &str) -> PValue {
    obj(vec![
        ("stage", PValue::str(stage)),
        ("status", PValue::str("not_applicable")),
        ("wall_s", PValue::Null),
        ("cpu_user_s", PValue::Null),
        ("cpu_sys_s", PValue::Null),
        ("peak_rss_kb", PValue::Null),
        ("rss_kb", PValue::Null),
        ("allocations", PValue::Null),
        ("alloc_bytes", PValue::Null),
        ("deallocations", PValue::Null),
        ("method", PValue::str("not applicable")),
        ("sources", PValue::Arr(Vec::new())),
        ("unmeasured", PValue::Arr(Vec::new())),
        ("reason", PValue::str(reason)),
    ])
}

fn make_metric(
    metric: &str,
    value: PValue,
    unit: &str,
    status: &str,
    source: &str,
    method: &str,
    reason: Option<&str>,
) -> PValue {
    obj(vec![
        ("metric", PValue::str(metric)),
        ("value", value),
        ("unit", PValue::str(unit)),
        ("status", PValue::str(status)),
        ("source", PValue::str(source)),
        ("method", PValue::str(method)),
        (
            "reason",
            match reason {
                Some(text) => PValue::str(text),
                None => PValue::Null,
            },
        ),
    ])
}

fn numeric_sub(a: &PValue, b: &PValue) -> PValue {
    match (a.as_i64(), b.as_i64()) {
        (Some(x), Some(y)) => PValue::Int(x - y),
        _ => PValue::Float(number_f64(a) - number_f64(b)),
    }
}

fn file_entry(root: &Path, rel: &str) -> Result<PValue, String> {
    let path = root.join(rel);
    let meta = fs::metadata(&path).map_err(|error| format!("cannot stat {rel}: {error}"))?;
    Ok(obj(vec![
        ("path", PValue::str(rel)),
        ("sha256", PValue::Str(sha256_file(&path)?)),
        ("bytes", PValue::Int(meta.len() as i64)),
    ]))
}

fn build_xcii721_run(root: &Path, profile: &PValue, profile_md: &str) -> Result<PValue, String> {
    let buckets = val(profile, "buckets");
    if buckets.as_obj().map(|b| b.is_empty()).unwrap_or(true) {
        return Err("XCII.721 profile missing buckets".to_string());
    }
    let required_buckets = [
        "environment_startup_and_helper_loading",
        "shell_validation_before_build",
        "guard_invocation",
        "manifest_pre_kernel",
        "hol_define_from_elf",
        "hol_arm_mk_exec_rule_instruction_decode",
        "hol_validation_goal_setup_total",
        "hol_goal_intro_digitize",
        "compile_sealed_mli",
        "compile_sealed_ml",
        "link_sealed_exe",
        "hol_tactic_total",
        "kernel_final_residual_verdict_serialization",
        "evidence_transcript_echo_cat",
        "post_kernel_evidence_manifest_binding",
        "post_kernel_shell_before_adjudicator",
        "adjudicator_replay",
    ];
    let missing: Vec<&str> = required_buckets
        .iter()
        .copied()
        .filter(|name| buckets.get(name).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(format!("XCII.721 profile missing bucket(s): {:?}", missing));
    }
    let stages = vec![
        xcii721_stage(
            "environment_init",
            &["environment_startup_and_helper_loading"],
            buckets,
            "reused XCII.721 timed bucket environment_startup_and_helper_loading (environment/helper loading before proof work); sum of one measured bucket",
            PROFILE_JSON_REL,
        )?,
        xcii721_stage(
            "input_validation",
            &["shell_validation_before_build", "guard_invocation", "manifest_pre_kernel"],
            buckets,
            "reused XCII.721 shells validation/guard/manifest pre-kernel bucket sum (derived from measured buckets, rounded 9 decimals)",
            PROFILE_JSON_REL,
        )?,
        xcii721_stage(
            "decode",
            &["hol_define_from_elf", "hol_arm_mk_exec_rule_instruction_decode"],
            buckets,
            "reused XCII.721 ELF define + ARM instruction decode buckets (derived sum)",
            PROFILE_JSON_REL,
        )?,
        xcii721_stage(
            "semantics_normalise",
            &["hol_validation_goal_setup_total", "hol_goal_intro_digitize"],
            buckets,
            "reused XCII.721 HOL validation goal setup + digitize buckets (derived sum)",
            PROFILE_JSON_REL,
        )?,
        not_applicable_stage(
            "relationships_construct_canonicalise",
            "reused XCII.721 sealed-check proof profile does not construct/canonicalise a relationship system",
        ),
        not_applicable_stage(
            "certificate_eliminate_reconstruct",
            "reused XCII.721 sealed-check proof profile is not a sparse linear certificate solve; no certificate elimination/reconstruction stage is present",
        ),
        not_applicable_stage(
            "obstruction_discovery_search",
            "reused XCII.721 sealed-check proof profile performs no obstruction/candidate discovery search",
        ),
        xcii721_stage(
            "proof_emit",
            &["compile_sealed_mli", "compile_sealed_ml", "link_sealed_exe", "hol_tactic_total"],
            buckets,
            "reused XCII.721 sealed helper compile/link + timed tactic proof construction buckets (derived sum, rounded 9 decimals; hol_tactic_total includes its sub-buckets and this stage is not summed with them elsewhere)",
            PROFILE_JSON_REL,
        )?,
        xcii721_stage(
            "kernel_init_adjudicate",
            &["kernel_final_residual_verdict_serialization"],
            buckets,
            "reused XCII.721 kernel final residual verdict serialization bucket; full kernel proof checking is inside hol_tactic_total/environment spans; external adjudicator replay is counted under evidence_serialise_replay",
            PROFILE_JSON_REL,
        )?,
        xcii721_stage(
            "evidence_serialise_replay",
            &[
                "evidence_transcript_echo_cat",
                "post_kernel_evidence_manifest_binding",
                "post_kernel_shell_before_adjudicator",
                "adjudicator_replay",
            ],
            buckets,
            "reused XCII.721 transcript echo, post-kernel manifest binding, post-kernel shell and adjudicator replay buckets (derived sum)",
            PROFILE_JSON_REL,
        )?,
    ];
    let gc = val(profile, "gc_stats");
    let cpu = val(profile, "cpu_time_lines");
    let caps = val(profile, "cap_summaries");
    if gc.as_obj().is_none() || cpu.as_obj().is_none() || caps.as_obj().is_none() {
        return Err("XCII.721 profile missing gc_stats/cpu_time_lines/cap_summaries".to_string());
    }
    let kernel_cap = val(caps, "kernel");
    let compile_cap = val(caps, "compile_ml");
    if kernel_cap.as_obj().is_none() || compile_cap.as_obj().is_none() {
        return Err("XCII.721 profile missing kernel/compile cap summaries".to_string());
    }
    for key in ["max_process_vmhwm_kb", "elapsed_s"] {
        if !is_number(val(kernel_cap, key)) || !is_number(val(compile_cap, key)) {
            return Err(format!("XCII.721 cap summary missing numeric {key}"));
        }
    }
    for key in [
        "first_minor_words",
        "last_minor_words",
        "first_major_words",
        "last_major_words",
        "probes",
        "peak_heap_words",
        "peak_top_heap_words",
    ] {
        if !is_int(val(gc, key)) {
            return Err(format!("XCII.721 gc_stats missing integer {key}"));
        }
    }
    for key in [
        "sum_user_s",
        "max_user_s",
        "simulation_sum_user_s",
        "simulation_max_user_s",
        "count",
        "simulation_count",
    ] {
        if !is_number(val(cpu, key)) {
            return Err(format!("XCII.721 cpu_time_lines missing numeric {key}"));
        }
    }
    let re = Regex::new(
        r"cap\.sh: group=(\d+) rc=(-?\d+) sampled_group_peak_rss_kb=(\d+) max_process_vmhwm_kb=(\d+) elapsed_s=([0-9.]+)",
    )
    .map_err(|e| e.to_string())?;
    let outer = re
        .find(profile_md)
        .ok_or_else(|| "XCII.721 receipt missing outer cap.sh summary line".to_string())?;
    let outer_rc: i64 = outer
        .group(profile_md, 2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if outer_rc != 0 {
        return Err(format!(
            "XCII.721 outer cap summary rc={outer_rc}, expected 0"
        ));
    }
    let outer_sampled: i64 = outer
        .group(profile_md, 3)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let outer_max: i64 = outer
        .group(profile_md, 4)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let outer_elapsed: f64 = outer
        .group(profile_md, 5)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0.0);
    let metrics = vec![
        make_metric("kernel_peak_rss_kb", val(kernel_cap, "max_process_vmhwm_kb").clone(), "KiB", "measured", &format!("{PROFILE_JSON_REL}#cap_summaries.kernel.max_process_vmhwm_kb"), "XCII.721 capped kernel process VmHWM", None),
        make_metric("kernel_cap_elapsed_s", val(kernel_cap, "elapsed_s").clone(), "seconds", "measured", &format!("{PROFILE_JSON_REL}#cap_summaries.kernel.elapsed_s"), "XCII.721 capped kernel process elapsed wall", None),
        make_metric("compile_peak_rss_kb", val(compile_cap, "max_process_vmhwm_kb").clone(), "KiB", "measured", &format!("{PROFILE_JSON_REL}#cap_summaries.compile_ml.max_process_vmhwm_kb"), "XCII.721 capped compile process VmHWM", None),
        make_metric("outer_cap_elapsed_s", PValue::Float(outer_elapsed), "seconds", "measured", &format!("{PROFILE_MD_REL}#outer-cap-summary"), "XCII.721 outer capped wrapper elapsed wall from receipt verbatim", None),
        make_metric("outer_peak_rss_kb_max_process_vmhwm", PValue::Int(outer_max), "KiB", "measured", &format!("{PROFILE_MD_REL}#outer-cap-summary"), "XCII.721 outer capped wrapper max_process_vmhwm_kb from receipt verbatim", None),
        make_metric("outer_peak_rss_kb_sampled_group", PValue::Int(outer_sampled), "KiB", "measured", &format!("{PROFILE_MD_REL}#outer-cap-summary"), "XCII.721 outer capped wrapper sampled_group_peak_rss_kb from receipt verbatim", None),
        make_metric("hol_gc_minor_words_delta", numeric_sub(val(gc, "last_minor_words"), val(gc, "first_minor_words")), "words", "measured", &format!("{PROFILE_JSON_REL}#gc_stats"), "XCII.721 last_minor_words - first_minor_words", None),
        make_metric("hol_gc_major_words_delta", numeric_sub(val(gc, "last_major_words"), val(gc, "first_major_words")), "words", "measured", &format!("{PROFILE_JSON_REL}#gc_stats"), "XCII.721 last_major_words - first_major_words", None),
        make_metric("hol_gc_probe_count", val(gc, "probes").clone(), "probes", "measured", &format!("{PROFILE_JSON_REL}#gc_stats.probes"), "XCII.721 GC probe samples", None),
        make_metric("hol_peak_heap_words", val(gc, "peak_heap_words").clone(), "words", "measured", &format!("{PROFILE_JSON_REL}#gc_stats.peak_heap_words"), "XCII.721 peak heap words", None),
        make_metric("hol_peak_top_heap_words", val(gc, "peak_top_heap_words").clone(), "words", "measured", &format!("{PROFILE_JSON_REL}#gc_stats.peak_top_heap_words"), "XCII.721 peak top heap words", None),
        make_metric("cpu_time_sum_user_s", val(cpu, "sum_user_s").clone(), "seconds", "measured", &format!("{PROFILE_JSON_REL}#cpu_time_lines.sum_user_s"), "XCII.721 sum of timed tactic line user CPU", None),
        make_metric("cpu_time_max_user_s", val(cpu, "max_user_s").clone(), "seconds", "measured", &format!("{PROFILE_JSON_REL}#cpu_time_lines.max_user_s"), "XCII.721 max timed tactic line user CPU", None),
        make_metric("cpu_time_simulation_sum_user_s", val(cpu, "simulation_sum_user_s").clone(), "seconds", "measured", &format!("{PROFILE_JSON_REL}#cpu_time_lines.simulation_sum_user_s"), "XCII.721 sum of simulation line user CPU", None),
        make_metric("cpu_time_line_count", val(cpu, "count").clone(), "lines", "measured", &format!("{PROFILE_JSON_REL}#cpu_time_lines.count"), "XCII.721 timed tactic CPU line count", None),
        make_metric("cache_misses", PValue::Null, "events", "unmeasured", &format!("{PROFILE_JSON_REL}#not-instrumented"), "XCII.721 profile has no cache-miss counter", Some("no cache-miss instrumentation in XCII.721; perf/cachegrind unavailable or failed on capture host")),
    ];
    let profile_json_path = root.join(PROFILE_JSON_REL);
    let profile_md_path = root.join(PROFILE_MD_REL);
    Ok(obj(vec![
        ("id", PValue::str("xcii721_sealed_check_profile_reuse")),
        ("kind", PValue::str("reused_committed_profile")),
        ("description", PValue::str("Reused committed XCII.721 sealed-check profile buckets and cap summaries; no new HOL/kernel run was executed for this receipt.")),
        ("tool", PValue::str("tools/profile_sealed_check.py (XCII.721 committed profile reused read-only)")),
        ("inputs", PValue::Arr(vec![
            obj(vec![("path", PValue::str(PROFILE_JSON_REL)), ("sha256", PValue::Str(sha256_file(&profile_json_path)?)), ("bytes", PValue::Int(fs::metadata(&profile_json_path).map(|m| m.len() as i64).unwrap_or(0)))]),
            obj(vec![("path", PValue::str(PROFILE_MD_REL)), ("sha256", PValue::Str(sha256_file(&profile_md_path)?)), ("bytes", PValue::Int(fs::metadata(&profile_md_path).map(|m| m.len() as i64).unwrap_or(0)))]),
        ])),
        ("stages", PValue::Arr(stages)),
        ("metrics", PValue::Arr(metrics)),
        ("resource", obj(vec![
            ("status", PValue::str("measured")),
            ("source", PValue::Str(format!("{PROFILE_MD_REL}#outer-cap-summary; {PROFILE_JSON_REL}#cap_summaries"))),
            ("outer_cap_elapsed_s", PValue::Float(outer_elapsed)),
            ("outer_peak_rss_kb_max_process_vmhwm", PValue::Int(outer_max)),
            ("kernel_peak_rss_kb", val(kernel_cap, "max_process_vmhwm_kb").clone()),
            ("compile_peak_rss_kb", val(compile_cap, "max_process_vmhwm_kb").clone()),
        ])),
        ("notes", PValue::Arr(vec![
            PValue::str("Stage wall components are non-additive spans across process boundaries; no total-speedup or budget claim is derived."),
            PValue::str("Per-stage CPU/RSS/allocation fields are explicitly unmeasured for this reused profile; only wall bucket sums are derived."),
            PValue::str("hol_gc_* word counts are an allocation proxy recorded by the XCII.721 GC probes, not per-stage allocator counts."),
        ])),
    ]))
}

fn convert_probe_stage(
    stage: &PValue,
    source_prefix: &str,
    index: usize,
) -> Result<PValue, String> {
    if stage.as_obj().is_none() {
        return Err(format!("probe stage {index} is not an object"));
    }
    let name = val(stage, "stage").as_str().unwrap_or("");
    if !STAGES.contains(&name) {
        return Err(format!("probe stage {index} unknown stage '{name}'"));
    }
    let status = val(stage, "status").as_str().unwrap_or("");
    if !matches!(
        status,
        "measured" | "partial" | "not_applicable" | "unmeasured"
    ) {
        return Err(format!("probe stage {name}: invalid status '{status}'"));
    }
    let mut result = obj(vec![
        ("stage", PValue::str(name)),
        ("status", PValue::str(status)),
        ("wall_s", val(stage, "wall_s").clone()),
        ("cpu_user_s", val(stage, "cpu_user_s").clone()),
        ("cpu_sys_s", val(stage, "cpu_sys_s").clone()),
        ("peak_rss_kb", val(stage, "peak_rss_kb").clone()),
        ("rss_kb", val(stage, "rss_kb").clone()),
        ("allocations", val(stage, "allocations").clone()),
        ("alloc_bytes", val(stage, "alloc_bytes").clone()),
        ("deallocations", val(stage, "deallocations").clone()),
        ("method", val(stage, "method").clone()),
        (
            "sources",
            PValue::Arr(vec![PValue::Str(format!(
                "{source_prefix}.stages[{index}]"
            ))]),
        ),
        ("unmeasured", PValue::Arr(Vec::new())),
        ("reason", val(stage, "reason").clone()),
    ]);
    if status == "partial" || status == "unmeasured" {
        let reason_fallback = match val(stage, "reason").as_str() {
            Some(text) if !text.is_empty() => text.to_string(),
            _ => "not measured by probe".to_string(),
        };
        let mut unmeasured = Vec::new();
        for field in STAGE_NUMERIC_FLOATS.iter().chain(STAGE_NUMERIC_INTS.iter()) {
            if val(&result, field).is_null() {
                unmeasured.push(obj(vec![
                    ("field", PValue::str(*field)),
                    ("reason", PValue::Str(reason_fallback.clone())),
                ]));
            }
        }
        result.set("unmeasured", PValue::Arr(unmeasured));
    }
    Ok(result)
}

fn convert_probe_metric(
    metric: &PValue,
    source_prefix: &str,
    index: usize,
) -> Result<PValue, String> {
    if metric.as_obj().is_none() {
        return Err(format!("probe metric {index} is not an object"));
    }
    let status = val(metric, "status").as_str().unwrap_or("");
    if !matches!(status, "measured" | "unmeasured" | "not_applicable") {
        return Err(format!(
            "probe metric '{}': invalid status '{status}'",
            val(metric, "metric").as_str().unwrap_or("")
        ));
    }
    Ok(obj(vec![
        ("metric", val(metric, "metric").clone()),
        ("value", val(metric, "value").clone()),
        ("unit", val(metric, "unit").clone()),
        ("status", PValue::str(status)),
        (
            "source",
            PValue::Str(format!("{source_prefix}.metrics[{index}]")),
        ),
        ("method", val(metric, "method").clone()),
        ("reason", val(metric, "reason").clone()),
    ]))
}

pub fn build_probe_run(
    root: &Path,
    capture_rel: &str,
    run_index: usize,
    run: &PValue,
) -> Result<PValue, String> {
    if run.as_obj().is_none() {
        return Err(format!("capture run {run_index} is not an object"));
    }
    let run_id = val(run, "id").as_str().unwrap_or("");
    if run_id.is_empty() {
        return Err(format!("capture run {run_index} missing id"));
    }
    if val(run, "rc").as_i64() != Some(0) {
        return Err(format!(
            "capture run {run_id} has non-zero rc {}",
            val(run, "rc").dumps_compact(false, true)
        ));
    }
    let cap_summary = val(run, "cap_summary");
    if let Some(PValue::Obj(_)) = run.get("cap_summary") {
        if let Some(rc) = cap_summary.get("rc") {
            if !rc.is_null() && rc.as_i64() != Some(0) {
                return Err(format!(
                    "capture run {run_id} cap child rc={}",
                    rc.dumps_compact(false, true)
                ));
            }
        }
    }
    let probe = val(run, "probe");
    if probe.as_obj().is_none() {
        return Err(format!("capture run {run_id} missing probe object"));
    }
    if probe.get_str("schema") != Some(PROBE_SCHEMA) {
        return Err(format!("capture run {run_id} probe schema mismatch"));
    }
    let probe_stages = val(probe, "stages")
        .as_arr()
        .ok_or_else(|| format!("capture run {run_id} missing probe stages list"))?;
    let names: Vec<&str> = probe_stages
        .iter()
        .map(|item| item.get_str("stage").unwrap_or(""))
        .collect();
    if names != STAGES {
        return Err(format!(
            "capture run {run_id} stages do not match canonical lifecycle order"
        ));
    }
    let source_prefix = format!("{capture_rel}#runs[{run_index}].probe");
    let stages: Vec<PValue> = probe_stages
        .iter()
        .enumerate()
        .map(|(i, item)| convert_probe_stage(item, &source_prefix, i))
        .collect::<Result<_, _>>()?;
    let probe_metrics = val(probe, "metrics")
        .as_arr()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| format!("capture run {run_id} missing probe metrics"))?;
    let metrics: Vec<PValue> = probe_metrics
        .iter()
        .enumerate()
        .map(|(i, item)| convert_probe_metric(item, &source_prefix, i))
        .collect::<Result<_, _>>()?;
    let inputs = val(run, "inputs")
        .as_arr()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| format!("capture run {run_id} missing inputs"))?;
    let mut verified_inputs = Vec::new();
    for item in inputs {
        let path_str = item
            .get_str("path")
            .ok_or_else(|| format!("capture run {run_id} has malformed input record"))?;
        let path = root.join(path_str);
        if !path.is_file() {
            return Err(format!("capture run {run_id} input missing: {path_str}"));
        }
        let digest = sha256_file(&path)?;
        if item.get_str("sha256") != Some(digest.as_str()) {
            return Err(format!(
                "capture run {run_id} input {path_str} sha256 mismatch: capture={} current={digest}",
                item.get_str("sha256").unwrap_or("None")
            ));
        }
        let size = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0);
        if item.get_i64("bytes") != Some(size) {
            return Err(format!(
                "capture run {run_id} input {path_str} byte size mismatch"
            ));
        }
        verified_inputs.push(obj(vec![
            ("path", PValue::str(path_str)),
            ("sha256", PValue::Str(digest)),
            ("bytes", PValue::Int(size)),
        ]));
    }
    let outputs_value = match run.get("outputs") {
        None => PValue::Arr(Vec::new()),
        Some(PValue::Arr(items)) => {
            if items.is_empty() {
                PValue::Arr(Vec::new())
            } else {
                PValue::Arr(items.clone())
            }
        }
        Some(PValue::Null) => PValue::Arr(Vec::new()),
        Some(_) => return Err(format!("capture run {run_id} outputs is not a list")),
    };
    let resource = val(probe, "resource");
    if resource.as_obj().is_none() {
        return Err(format!("capture run {run_id} probe missing resource"));
    }
    for key in ["wall_s", "cpu_user_s", "cpu_sys_s"] {
        let value = val(resource, key);
        if !is_number(value) || number_f64(value) < 0.0 {
            return Err(format!(
                "capture run {run_id} probe resource missing/non-numeric {key}"
            ));
        }
    }
    {
        let peak = val(resource, "peak_rss_kb");
        if !is_int(peak) || peak.as_i64().unwrap_or(-1) < 0 {
            return Err(format!(
                "capture run {run_id} probe resource missing integer peak_rss_kb"
            ));
        }
    }
    let description = run
        .get_str("description")
        .map(str::to_string)
        .unwrap_or_else(|| "measured standalone lifecycle probe run".to_string());
    let tool = match run.get_str("tool_under_test") {
        Some(value) => format!("{PROBE_SOURCE_REL} + {value}"),
        None => PROBE_SOURCE_REL.to_string(),
    };
    let command = run
        .get_str("command")
        .map(PValue::str)
        .unwrap_or(PValue::Null);
    let result = obj(vec![
        ("id", PValue::str(run_id)),
        ("kind", PValue::str("measured_probe_run")),
        ("description", PValue::Str(description)),
        ("tool", PValue::Str(tool)),
        ("command", command),
        ("returncode", val(run, "rc").clone()),
        ("inputs", PValue::Arr(verified_inputs)),
        ("outputs", outputs_value),
        ("stages", PValue::Arr(stages)),
        ("metrics", PValue::Arr(metrics)),
        (
            "resource",
            obj(vec![
                ("status", PValue::str("measured")),
                (
                    "source",
                    PValue::Str(format!("{capture_rel}#runs[{run_index}].probe.resource")),
                ),
                ("wall_s", val(resource, "wall_s").clone()),
                ("cpu_user_s", val(resource, "cpu_user_s").clone()),
                ("cpu_sys_s", val(resource, "cpu_sys_s").clone()),
                ("peak_rss_kb", val(resource, "peak_rss_kb").clone()),
                ("allocations", val(resource, "allocations").clone()),
                ("alloc_bytes", val(resource, "alloc_bytes").clone()),
                ("reallocations", val(resource, "reallocations").clone()),
                (
                    "cap_summary",
                    run.get("cap_summary").cloned().unwrap_or(PValue::Null),
                ),
            ]),
        ),
        (
            "notes",
            PValue::Arr(vec![
                PValue::str("Stage wall time from Instant; CPU split from getrusage(RUSAGE_SELF); peak_rss_kb is process VmHWM at stage end (monotonic), rss_kb is current VmRSS."),
                PValue::str("Allocation counts/bytes are counting-global-allocator deltas for the probe process including included tool modules."),
                PValue::str("Cache misses are explicitly unmeasured; perf/cachegrind unavailable or failed on capture host."),
                PValue::str("Isolated standalone-tool run on a committed logical fixture; not HOL Light/kernel timing and not a coverage/reserve/soundness claim."),
            ]),
        ),
    ]);
    if result.get("command").map(PValue::is_null).unwrap_or(true) {
        return Err(format!("capture run {run_id} missing command string"));
    }
    Ok(result)
}

fn validate_tool_availability(entries: &PValue) -> Result<(), String> {
    let items = entries
        .as_arr()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "tool_availability must be a non-empty list".to_string())?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for entry in items {
        if entry.as_obj().is_none() {
            return Err("tool_availability entry must be an object".to_string());
        }
        for key in ["tool", "available", "probe", "detail"] {
            if entry.get(key).is_none() {
                return Err(format!("tool_availability entry missing {key}"));
            }
        }
        let tool = entry.get_str("tool").unwrap_or("");
        if tool.is_empty() {
            return Err("tool_availability tool must be non-empty string".to_string());
        }
        if seen.contains(tool) {
            return Err(format!("duplicate tool_availability entry {tool}"));
        }
        seen.insert(tool.to_string());
        if !matches!(entry.get("available"), Some(PValue::Bool(_))) {
            return Err(format!("tool {tool}: available must be bool"));
        }
        if entry.get_str("probe").map(|s| s.is_empty()).unwrap_or(true) {
            return Err(format!("tool {tool}: empty probe"));
        }
        if entry
            .get_str("detail")
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return Err(format!("tool {tool}: empty detail"));
        }
    }
    for required in REQUIRED_TOOLS {
        if !seen.contains(*required) {
            return Err(format!(
                "tool_availability missing required tool {required}"
            ));
        }
    }
    Ok(())
}

pub fn validate_capture(root: &Path, capture: &PValue, _capture_rel: &str) -> Result<(), String> {
    if capture.get_str("schema") != Some(CAPTURE_SCHEMA) {
        return Err(format!(
            "capture schema mismatch: {} (expected {CAPTURE_SCHEMA})",
            val(capture, "schema").dumps_compact(false, true)
        ));
    }
    let tool = val(capture, "tool");
    if tool.as_obj().is_none() {
        return Err("capture missing tool metadata".to_string());
    }
    if tool.get_str("probe_source") != Some(PROBE_SOURCE_REL) {
        return Err(format!(
            "capture probe_source mismatch: {}",
            val(tool, "probe_source").dumps_compact(false, true)
        ));
    }
    let probe_path = root.join(PROBE_SOURCE_REL);
    if !probe_path.is_file() {
        return Err(format!("missing probe source {PROBE_SOURCE_REL}"));
    }
    if sha256_file(&probe_path)? != tool.get_str("probe_source_sha256").unwrap_or("") {
        return Err("capture probe_source_sha256 does not match current tools/lifecycle_perf_probe.rs; recapture required".to_string());
    }
    let included = tool
        .get("included_sources")
        .and_then(PValue::as_arr)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "capture missing included_sources".to_string())?;
    let mut included_paths: BTreeSet<String> = BTreeSet::new();
    for item in included {
        let path_str = item
            .get_str("path")
            .ok_or_else(|| "capture included_sources entry malformed".to_string())?;
        let path = root.join(path_str);
        if !path.is_file() {
            return Err(format!("capture included source missing: {path_str}"));
        }
        if sha256_file(&path)? != item.get_str("sha256").unwrap_or("") {
            return Err(format!(
                "capture included source {path_str} sha256 mismatch; recapture required"
            ));
        }
        included_paths.insert(path_str.to_string());
    }
    let missing_sources: Vec<&str> = INCLUDED_SOURCES
        .iter()
        .copied()
        .filter(|rel| !included_paths.contains(*rel))
        .collect();
    if !missing_sources.is_empty() {
        return Err(format!(
            "capture included_sources missing: {:?}",
            missing_sources
        ));
    }
    let build = val(capture, "build");
    if build.as_obj().is_none() || build.get_i64("rc") != Some(0) {
        return Err("capture build metadata missing or non-zero rc".to_string());
    }
    if let Some(PValue::Obj(_)) = build.get("cap_summary") {
        let rc = val(build, "cap_summary").get("rc");
        if let Some(rc) = rc {
            if !rc.is_null() && rc.as_i64() != Some(0) {
                return Err("capture build cap child rc is non-zero".to_string());
            }
        }
    }
    let runs = capture
        .get("runs")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "capture missing runs list".to_string())?;
    let ids: Vec<&str> = runs
        .iter()
        .map(|run| run.get_str("id").unwrap_or(""))
        .collect();
    if ids != EXPECTED_CAPTURE_RUNS {
        return Err(format!(
            "capture runs {:?} do not match expected {:?}",
            ids, EXPECTED_CAPTURE_RUNS
        ));
    }
    for (run_index, run) in runs.iter().enumerate() {
        if run.as_obj().is_none() {
            return Err(format!("capture run {run_index} is not an object"));
        }
        let run_id = run.get_str("id").unwrap_or("");
        if run.get_i64("rc") != Some(0) {
            return Err(format!(
                "capture run '{run_id}' has non-zero rc {}",
                val(run, "rc").dumps_compact(false, true)
            ));
        }
        if let Some(PValue::Obj(_)) = run.get("cap_summary") {
            let rc = val(run, "cap_summary").get("rc");
            if let Some(rc) = rc {
                if !rc.is_null() && rc.as_i64() != Some(0) {
                    return Err(format!(
                        "capture run '{run_id}' cap child rc={}",
                        rc.dumps_compact(false, true)
                    ));
                }
            }
        }
        let probe = val(run, "probe");
        if probe.as_obj().is_none() || probe.get_str("schema") != Some(PROBE_SCHEMA) {
            return Err(format!(
                "capture run '{run_id}' missing/mismatched probe schema"
            ));
        }
        let stages = probe.get("stages").and_then(PValue::as_arr);
        let names: Option<Vec<&str>> = stages.map(|s| {
            s.iter()
                .map(|item| item.get_str("stage").unwrap_or(""))
                .collect()
        });
        if names.as_deref() != Some(STAGES) {
            return Err(format!(
                "capture run '{run_id}' probe stages do not match canonical order"
            ));
        }
        let metrics = probe.get("metrics").and_then(PValue::as_arr);
        if metrics.map(|m| m.is_empty()).unwrap_or(true) {
            return Err(format!(
                "capture run '{run_id}' probe metrics missing/empty"
            ));
        }
    }
    validate_tool_availability(val(capture, "tool_availability"))?;
    if capture
        .get("resource_preflight")
        .map(|v| v.as_obj().is_some())
        .unwrap_or(false)
    {
        Ok(())
    } else {
        Err("capture missing resource_preflight".to_string())
    }
}

fn validate_stage(stage: &PValue, where_: &str) -> Result<(), String> {
    if stage.as_obj().is_none() {
        return Err(format!("{where_}: stage must be an object"));
    }
    let required_keys = [
        "stage",
        "status",
        "wall_s",
        "cpu_user_s",
        "cpu_sys_s",
        "peak_rss_kb",
        "rss_kb",
        "allocations",
        "alloc_bytes",
        "deallocations",
        "method",
        "sources",
        "unmeasured",
        "reason",
    ];
    for key in required_keys {
        if stage.get(key).is_none() {
            return Err(format!("{where_}: missing stage field {key}"));
        }
    }
    let name = val(stage, "stage").as_str().unwrap_or("");
    if !STAGES.contains(&name) {
        return Err(format!("{where_}: unknown stage '{name}'"));
    }
    let status = val(stage, "status").as_str().unwrap_or("");
    if !matches!(
        status,
        "measured" | "partial" | "not_applicable" | "unmeasured"
    ) {
        return Err(format!("{where_}: invalid stage status '{status}'"));
    }
    if val(stage, "method")
        .as_str()
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        return Err(format!("{where_}: empty method"));
    }
    let sources = val(stage, "sources");
    let sources_arr = sources
        .as_arr()
        .ok_or_else(|| format!("{where_}: sources must be a list"))?;
    for source in sources_arr {
        if source.as_str().map(|s| s.is_empty()).unwrap_or(true) {
            return Err(format!("{where_}: source must be non-empty string"));
        }
    }
    let unmeasured = val(stage, "unmeasured")
        .as_arr()
        .ok_or_else(|| format!("{where_}: unmeasured must be a list"))?;
    for entry in unmeasured {
        if entry.as_obj().is_none() {
            return Err(format!("{where_}: unmeasured entry must be object"));
        }
        if entry
            .get("field")
            .and_then(PValue::as_str)
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return Err(format!("{where_}: unmeasured entry missing field"));
        }
        if entry
            .get("reason")
            .and_then(PValue::as_str)
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return Err(format!("{where_}: unmeasured entry missing reason"));
        }
    }
    let reason = val(stage, "reason");
    if !reason.is_null() && !(reason.as_str().map(|s| !s.is_empty()).unwrap_or(false)) {
        return Err(format!("{where_}: invalid reason"));
    }
    for field in STAGE_NUMERIC_FLOATS {
        let value = val(stage, field);
        if !value.is_null() && !(is_number(value) && number_f64(value) >= 0.0) {
            return Err(format!(
                "{where_}: {field} must be non-negative number or null"
            ));
        }
    }
    for field in STAGE_NUMERIC_INTS {
        let value = val(stage, field);
        if !value.is_null() && !(is_int(value) && value.as_i64().unwrap_or(-1) >= 0) {
            return Err(format!(
                "{where_}: {field} must be non-negative integer or null"
            ));
        }
    }
    let null_fields: Vec<&str> = STAGE_NUMERIC_FLOATS
        .iter()
        .chain(STAGE_NUMERIC_INTS.iter())
        .copied()
        .filter(|field| val(stage, field).is_null())
        .collect();
    let all_numeric = STAGE_NUMERIC_FLOATS.len() + STAGE_NUMERIC_INTS.len();
    if status == "not_applicable" || status == "unmeasured" {
        if null_fields.len() != all_numeric {
            return Err(format!(
                "{where_}: {status} stage must have all numeric fields null"
            ));
        }
        if reason.as_str().map(|s| s.is_empty()).unwrap_or(true) {
            return Err(format!(
                "{where_}: {status} stage requires a non-empty reason"
            ));
        }
    } else if status == "measured" {
        if !null_fields.is_empty() {
            return Err(format!(
                "{where_}: measured stage has null fields {:?}",
                null_fields
            ));
        }
        if !unmeasured.is_empty() {
            return Err(format!(
                "{where_}: measured stage must not carry unmeasured entries"
            ));
        }
        if !reason.is_null() {
            return Err(format!("{where_}: measured stage reason must be null"));
        }
        if sources_arr.is_empty() {
            return Err(format!("{where_}: measured stage requires a source"));
        }
    } else {
        if val(stage, "wall_s").is_null() {
            return Err(format!("{where_}: partial stage requires measured wall_s"));
        }
        if null_fields.is_empty() {
            return Err(format!(
                "{where_}: partial stage must have at least one null numeric field"
            ));
        }
        if unmeasured.is_empty() {
            return Err(format!(
                "{where_}: partial stage requires unmeasured entries"
            ));
        }
        let listed: BTreeSet<&str> = unmeasured
            .iter()
            .filter_map(|entry| entry.get_str("field"))
            .collect();
        for field in &null_fields {
            if !listed.contains(*field) {
                return Err(format!(
                    "{where_}: partial stage null field {field} is not listed in unmeasured"
                ));
            }
        }
        if sources_arr.is_empty() {
            return Err(format!("{where_}: partial stage requires a source"));
        }
    }
    Ok(())
}

fn validate_metric(metric: &PValue, where_: &str) -> Result<(), String> {
    if metric.as_obj().is_none() {
        return Err(format!("{where_}: metric must be an object"));
    }
    for key in [
        "metric", "value", "unit", "status", "source", "method", "reason",
    ] {
        if metric.get(key).is_none() {
            return Err(format!("{where_}: missing metric field {key}"));
        }
    }
    if metric
        .get_str("metric")
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        return Err(format!("{where_}: metric name must be non-empty string"));
    }
    if metric.get_str("unit").map(|s| s.is_empty()).unwrap_or(true) {
        return Err(format!("{where_}: empty unit"));
    }
    let status = metric.get_str("status").unwrap_or("");
    if !matches!(status, "measured" | "unmeasured" | "not_applicable") {
        return Err(format!("{where_}: invalid metric status '{status}'"));
    }
    if metric
        .get_str("source")
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        return Err(format!("{where_}: empty source"));
    }
    if metric
        .get_str("method")
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        return Err(format!("{where_}: empty method"));
    }
    let reason = val(metric, "reason");
    if !reason.is_null() && !reason.as_str().map(|s| !s.is_empty()).unwrap_or(false) {
        return Err(format!("{where_}: invalid reason"));
    }
    let value = val(metric, "value");
    if status == "measured" {
        if value.is_null() {
            return Err(format!("{where_}: measured metric has null value"));
        }
        if let PValue::Float(f) = value {
            if !f.is_finite() {
                return Err(format!("{where_}: measured float is not finite"));
            }
        }
        if !matches!(
            value,
            PValue::Int(_) | PValue::UInt(_) | PValue::Float(_) | PValue::Bool(_) | PValue::Str(_)
        ) {
            return Err(format!(
                "{where_}: measured metric value has unsupported type"
            ));
        }
        if !reason.is_null() {
            return Err(format!("{where_}: measured metric must have null reason"));
        }
    } else {
        if !value.is_null() {
            return Err(format!("{where_}: {status} metric must have null value"));
        }
        if reason.as_str().map(|s| s.is_empty()).unwrap_or(true) {
            return Err(format!(
                "{where_}: {status} metric requires non-empty reason"
            ));
        }
    }
    Ok(())
}

fn hex64(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|ch| matches!(ch, '0'..='9' | 'a'..='f'))
}

pub fn validate_document(document: &PValue) -> Result<(), String> {
    if document.as_obj().is_none() {
        return Err("receipt document must be an object".to_string());
    }
    let required_top = [
        "schema",
        "task",
        "receipt",
        "generated_by",
        "lifecycle_stages",
        "stage_definitions",
        "tool_availability",
        "provenance",
        "runs",
        "required_metric_coverage",
        "integration",
        "limits",
        "honest_nulls",
    ];
    for key in required_top {
        if document.get(key).is_none() {
            return Err(format!("missing top-level field {key}"));
        }
    }
    if document.get_str("schema") != Some(SCHEMA) {
        return Err(format!("schema must be {SCHEMA}"));
    }
    if document.get_str("task") != Some(TASK) {
        return Err(format!("task must be {TASK}"));
    }
    if document
        .get_str("receipt")
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        return Err("receipt must be non-empty".to_string());
    }
    if document.get_str("generated_by") != Some("tools/lifecycle_perf_receipt.py") {
        return Err("wrong generated_by".to_string());
    }
    let stages_value = document.get("lifecycle_stages").unwrap();
    let stages_list: Vec<&str> = stages_value
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(|item| item.as_str().unwrap_or(""))
        .collect();
    if stages_list != STAGES {
        return Err("lifecycle_stages must equal canonical stage list".to_string());
    }
    let definitions = val(document, "stage_definitions");
    if definitions.as_obj().is_none() {
        return Err("stage_definitions must be object".to_string());
    }
    let def_keys: BTreeSet<&str> = definitions
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    let expected_defs: BTreeSet<&str> = STAGES.iter().copied().collect();
    if def_keys != expected_defs {
        return Err("stage_definitions keys must equal lifecycle stages".to_string());
    }
    for stage in STAGES {
        if definitions
            .get_str(stage)
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return Err(format!("stage definition empty for {stage}"));
        }
    }
    validate_tool_availability(val(document, "tool_availability"))?;
    let provenance = val(document, "provenance")
        .as_arr()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "provenance must be non-empty list".to_string())?;
    let mut seen_prov: BTreeSet<String> = BTreeSet::new();
    for item in provenance {
        if item.as_obj().is_none() {
            return Err("provenance entry must be object".to_string());
        }
        for key in ["path", "role", "sha256", "bytes"] {
            if item.get(key).is_none() {
                return Err(format!("provenance entry missing {key}"));
            }
        }
        let path = item.get_str("path").unwrap_or("");
        if path.is_empty() {
            return Err("provenance path empty".to_string());
        }
        if seen_prov.contains(path) {
            return Err(format!("duplicate provenance path {path}"));
        }
        seen_prov.insert(path.to_string());
        if item.get_str("role").map(|s| s.is_empty()).unwrap_or(true) {
            return Err("provenance role empty".to_string());
        }
        if !hex64(item.get_str("sha256").unwrap_or("")) {
            return Err(format!("provenance {path} sha256 invalid"));
        }
        if !is_int(val(item, "bytes")) || item.get_i64("bytes").unwrap_or(-1) < 0 {
            return Err(format!("provenance {path} bytes invalid"));
        }
    }
    let runs = val(document, "runs")
        .as_arr()
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "runs must be non-empty list".to_string())?;
    let mut seen_runs: BTreeSet<String> = BTreeSet::new();
    for (run_index, run) in runs.iter().enumerate() {
        let where_ = format!("runs[{run_index}]");
        if run.as_obj().is_none() {
            return Err(format!("{where_}: run must be object"));
        }
        for key in [
            "id",
            "kind",
            "description",
            "tool",
            "stages",
            "metrics",
            "resource",
            "notes",
        ] {
            if run.get(key).is_none() {
                return Err(format!("{where_}: missing run field {key}"));
            }
        }
        let run_id = run.get_str("id").unwrap_or("");
        if run_id.is_empty() {
            return Err(format!("{where_}: id empty"));
        }
        if seen_runs.contains(run_id) {
            return Err(format!("duplicate run id {run_id}"));
        }
        seen_runs.insert(run_id.to_string());
        let kind = run.get_str("kind").unwrap_or("");
        if !matches!(kind, "reused_committed_profile" | "measured_probe_run") {
            return Err(format!("{where_}: invalid run kind '{kind}'"));
        }
        if run
            .get_str("description")
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return Err(format!("{where_}: empty description"));
        }
        if run.get_str("tool").map(|s| s.is_empty()).unwrap_or(true) {
            return Err(format!("{where_}: empty tool"));
        }
        let notes = run
            .get("notes")
            .and_then(PValue::as_arr)
            .ok_or_else(|| format!("{where_}: notes must be list of non-empty strings"))?;
        if !notes
            .iter()
            .all(|n| n.as_str().map(|s| !s.is_empty()).unwrap_or(false))
        {
            return Err(format!("{where_}: notes must be list of non-empty strings"));
        }
        let stages = run
            .get("stages")
            .and_then(PValue::as_arr)
            .ok_or_else(|| format!("{where_}: stages must be list"))?;
        if stages.len() != STAGES.len() {
            return Err(format!(
                "{where_}: stages must contain {} entries",
                STAGES.len()
            ));
        }
        let names: Vec<&str> = stages
            .iter()
            .map(|item| item.get_str("stage").unwrap_or(""))
            .collect();
        if names != STAGES {
            return Err(format!(
                "{where_}: stages must be canonical lifecycle order"
            ));
        }
        for (stage_index, stage) in stages.iter().enumerate() {
            validate_stage(stage, &format!("{where_}.stages[{stage_index}]"))?;
        }
        let metrics = run
            .get("metrics")
            .and_then(PValue::as_arr)
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("{where_}: metrics must be non-empty list"))?;
        let mut seen_metrics: BTreeSet<String> = BTreeSet::new();
        for (metric_index, metric) in metrics.iter().enumerate() {
            validate_metric(metric, &format!("{where_}.metrics[{metric_index}]"))?;
            let metric_name = metric.get_str("metric").unwrap_or("").to_string();
            if seen_metrics.contains(&metric_name) {
                return Err(format!("{where_}: duplicate metric {metric_name}"));
            }
            seen_metrics.insert(metric_name);
        }
        let resource = val(run, "resource");
        if resource.as_obj().is_none() {
            return Err(format!("{where_}: resource must be object"));
        }
        if !matches!(
            resource.get_str("status"),
            Some("measured" | "partial" | "unmeasured")
        ) {
            return Err(format!("{where_}: invalid resource status"));
        }
        if resource
            .get_str("source")
            .map(|s| s.is_empty())
            .unwrap_or(true)
        {
            return Err(format!("{where_}: resource source missing"));
        }
        if let Some(inputs) = run.get("inputs") {
            let items = inputs
                .as_arr()
                .ok_or_else(|| format!("{where_}: inputs must be list"))?;
            for inp in items {
                if inp.as_obj().is_none() {
                    return Err(format!("{where_}: input entry must be object"));
                }
                if inp.get_str("path").map(|s| s.is_empty()).unwrap_or(true) {
                    return Err(format!("{where_}: input path missing"));
                }
                if !hex64(inp.get_str("sha256").unwrap_or("")) {
                    return Err(format!("{where_}: input sha256 invalid"));
                }
                if !is_int(val(inp, "bytes")) || inp.get_i64("bytes").unwrap_or(-1) < 0 {
                    return Err(format!("{where_}: input bytes invalid"));
                }
            }
        }
    }
    let coverage = val(document, "required_metric_coverage")
        .as_arr()
        .filter(|a| a.len() >= 6)
        .ok_or_else(|| "metric coverage needs >= 6 entries".to_string())?;
    let mut coverage_names: BTreeSet<String> = BTreeSet::new();
    for entry in coverage {
        if entry.as_obj().is_none() {
            return Err("coverage entry must be object".to_string());
        }
        for key in ["metric", "status", "where", "note"] {
            if entry.get(key).is_none() {
                return Err(format!("coverage entry missing {key}"));
            }
        }
        if !matches!(
            entry.get_str("status"),
            Some("measured" | "unmeasured" | "not_applicable")
        ) {
            return Err("bad coverage status".to_string());
        }
        let metric = entry.get_str("metric").unwrap_or("");
        if metric.is_empty() {
            return Err("coverage metric empty".to_string());
        }
        if coverage_names.contains(metric) {
            return Err(format!("duplicate coverage metric {metric}"));
        }
        coverage_names.insert(metric.to_string());
        if entry.get("where").and_then(PValue::as_arr).is_none() {
            return Err("coverage where must be list".to_string());
        }
        if entry.get_str("note").map(|s| s.is_empty()).unwrap_or(true) {
            return Err("coverage note empty".to_string());
        }
    }
    for required_metric in [
        "allocation_counts",
        "cache_misses",
        "coefficient_bit_lengths",
        "matrix_density",
        "elimination_fill_in",
        "certificate_sizes",
    ] {
        if !coverage_names.contains(required_metric) {
            return Err(format!("coverage missing {required_metric}"));
        }
    }
    let integration = val(document, "integration");
    if integration.as_obj().is_none() {
        return Err("integration must be object".to_string());
    }
    let mc = val(integration, "marginal_cost");
    if mc.as_obj().is_none() {
        return Err("integration.marginal_cost must be object".to_string());
    }
    if mc.get_str("path").map(|s| s.is_empty()).unwrap_or(true) {
        return Err("integration marginal_cost path missing".to_string());
    }
    if mc.get_str("schema").map(|s| s.is_empty()).unwrap_or(true) {
        return Err("integration marginal_cost schema missing".to_string());
    }
    if !hex64(mc.get_str("sha256").unwrap_or("")) {
        return Err("integration marginal_cost sha256 invalid".to_string());
    }
    let exposure = val(integration, "proof_exposure_log");
    if exposure.as_obj().is_none() {
        return Err("integration.proof_exposure_log must be object".to_string());
    }
    if exposure
        .get_str("path")
        .map(|s| s.is_empty())
        .unwrap_or(true)
    {
        return Err("integration proof exposure path missing".to_string());
    }
    if !is_int(val(exposure, "lines")) || exposure.get_i64("lines").unwrap_or(-1) < 0 {
        return Err("integration proof exposure lines invalid".to_string());
    }
    let sealed = val(integration, "sealed_mode");
    if sealed.as_obj().is_none() {
        return Err("integration.sealed_mode must be object".to_string());
    }
    if !matches!(sealed.get("standalone_tools_only"), Some(PValue::Bool(_))) {
        return Err("sealed_mode standalone_tools_only must be bool".to_string());
    }
    if sealed.get_str("note").map(|s| s.is_empty()).unwrap_or(true) {
        return Err("sealed_mode note missing".to_string());
    }
    for key in ["limits", "honest_nulls"] {
        let items = val(document, key)
            .as_arr()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("{key} must be a non-empty list of non-empty strings"))?;
        if !items
            .iter()
            .all(|x| x.as_str().map(|s| !s.is_empty()).unwrap_or(false))
        {
            return Err(format!(
                "{key} must be a non-empty list of non-empty strings"
            ));
        }
    }
    Ok(())
}

fn fmt_stage_value(value: &PValue, status: &str) -> String {
    if value.is_null() {
        return if status == "not_applicable" {
            "N/A".to_string()
        } else {
            "unmeasured".to_string()
        };
    }
    match value {
        PValue::Float(f) => py_format_g(*f, 9),
        PValue::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}

fn fmt_metric_value(metric: &PValue) -> String {
    let value = val(metric, "value");
    if value.is_null() {
        return if metric.get_str("status") == Some("not_applicable") {
            "N/A".to_string()
        } else {
            "unmeasured".to_string()
        };
    }
    match value {
        PValue::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        PValue::Float(f) => py_format_g(*f, 9),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}

pub fn render_markdown(document: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Lifecycle performance receipt".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Task `{}` / receipt `{}`. Generated deterministically by `{}` from committed repository files only; no timestamps and no hand-entered measurement values.",
        val(document, "task").as_str().unwrap_or(""),
        val(document, "receipt").as_str().unwrap_or(""),
        val(document, "generated_by").as_str().unwrap_or("")
    ));
    lines.push(String::new());
    lines.push("Combines the reusable XCII.721 sealed-check profile with two measured standalone-tool lifecycle probe runs on committed fixtures. All ten lifecycle stages are emitted per run with explicit `measured`, `partial`, `not_applicable` or `unmeasured` status; missing values are `N/A` (not applicable) or `unmeasured`, never guessed. No HOL/kernel, coverage, reserve or soundness claim is made.".to_string());
    lines.push(String::new());
    lines.push("## Lifecycle stages".to_string());
    lines.push(String::new());
    for stage in val(document, "lifecycle_stages").as_arr().unwrap_or(&[]) {
        let name = stage.as_str().unwrap_or("");
        lines.push(format!(
            "- `{name}` — {}",
            val(document, "stage_definitions")
                .get_str(name)
                .unwrap_or("")
        ));
    }
    lines.push(String::new());
    lines.push("## Tool availability (honestly probed at capture time)".to_string());
    lines.push(String::new());
    lines.push("| tool | available | probe | detail |".to_string());
    lines.push("|---|---|---|---|".to_string());
    for entry in val(document, "tool_availability").as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| `{}` | {} | {} | {} |",
            entry.get_str("tool").unwrap_or(""),
            if truthy(val(entry, "available")) {
                "yes"
            } else {
                "no"
            },
            entry.get_str("probe").unwrap_or("").replace('|', "/"),
            entry.get_str("detail").unwrap_or("").replace('|', "/")
        ));
    }
    lines.push(String::new());
    lines.push("## Provenance".to_string());
    lines.push(String::new());
    lines.push("| path | role | bytes | sha256 |".to_string());
    lines.push("|---|---|---:|---|".to_string());
    for item in val(document, "provenance").as_arr().unwrap_or(&[]) {
        lines.push(format!(
            "| `{}` | {} | {} | `{}` |",
            item.get_str("path").unwrap_or(""),
            item.get_str("role").unwrap_or(""),
            val(item, "bytes").as_i64().unwrap_or(0),
            item.get_str("sha256").unwrap_or("")
        ));
    }
    lines.push(String::new());
    for run in val(document, "runs").as_arr().unwrap_or(&[]) {
        lines.push(format!("## Run `{}`", run.get_str("id").unwrap_or("")));
        lines.push(String::new());
        lines.push(format!("- kind: `{}`", run.get_str("kind").unwrap_or("")));
        lines.push(format!("- tool: {}", run.get_str("tool").unwrap_or("")));
        lines.push(format!(
            "- description: {}",
            run.get_str("description").unwrap_or("")
        ));
        if truthy(val(run, "command")) {
            if let Some(command) = run.get_str("command") {
                if !command.is_empty() {
                    lines.push(format!("- command: `{command}`"));
                }
            }
        }
        if let Some(returncode) = run.get("returncode") {
            lines.push(format!(
                "- returncode: `{}`",
                returncode.dumps_compact(false, true).trim_matches('"')
            ));
        }
        let inputs = run.get("inputs").and_then(PValue::as_arr).unwrap_or(&[]);
        if !inputs.is_empty() {
            lines.push(String::new());
            lines.push("| input | bytes | sha256 |".to_string());
            lines.push("|---|---:|---|".to_string());
            for inp in inputs {
                lines.push(format!(
                    "| `{}` | {} | `{}` |",
                    inp.get_str("path").unwrap_or(""),
                    val(inp, "bytes").as_i64().unwrap_or(0),
                    inp.get_str("sha256").unwrap_or("")
                ));
            }
        }
        let resource = val(run, "resource");
        lines.push(String::new());
        let resource_suffix = if resource.get("wall_s").is_some() {
            format!(
                "; wall_s={}, cpu_user_s={}, cpu_sys_s={}, peak_rss_kb={}",
                resource
                    .get("wall_s")
                    .map(|v| v.dumps_compact(false, true))
                    .unwrap_or_else(|| "None".to_string()),
                resource
                    .get("cpu_user_s")
                    .map(|v| v.dumps_compact(false, true))
                    .unwrap_or_else(|| "None".to_string()),
                resource
                    .get("cpu_sys_s")
                    .map(|v| v.dumps_compact(false, true))
                    .unwrap_or_else(|| "None".to_string()),
                resource
                    .get("peak_rss_kb")
                    .map(|v| v.dumps_compact(false, true))
                    .unwrap_or_else(|| "None".to_string())
            )
        } else {
            String::new()
        };
        lines.push(format!(
            "Resource (`{}`): source `{}`{resource_suffix}",
            resource.get_str("status").unwrap_or(""),
            resource.get_str("source").unwrap_or("")
        ));
        lines.push(String::new());
        lines.push("| stage | status | wall_s | cpu_user_s | cpu_sys_s | peak_rss_kb | rss_kb | allocations | alloc_bytes | method / reason |".to_string());
        lines.push("|---|---|---:|---:|---:|---:|---:|---:|---:|---|".to_string());
        for stage in val(run, "stages").as_arr().unwrap_or(&[]) {
            let status = stage.get_str("status").unwrap_or("");
            let mut method_or_reason = stage.get_str("method").unwrap_or("").to_string();
            if truthy(val(stage, "reason")) {
                method_or_reason = format!(
                    "{method_or_reason}; reason: {}",
                    stage.get_str("reason").unwrap_or("")
                );
            }
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                stage.get_str("stage").unwrap_or(""),
                status,
                fmt_stage_value(val(stage, "wall_s"), status),
                fmt_stage_value(val(stage, "cpu_user_s"), status),
                fmt_stage_value(val(stage, "cpu_sys_s"), status),
                fmt_stage_value(val(stage, "peak_rss_kb"), status),
                fmt_stage_value(val(stage, "rss_kb"), status),
                fmt_stage_value(val(stage, "allocations"), status),
                fmt_stage_value(val(stage, "alloc_bytes"), status),
                method_or_reason.replace('|', "/")
            ));
        }
        lines.push(String::new());
        lines.push("| metric | value | unit | status | method / reason |".to_string());
        lines.push("|---|---:|---|---|---|".to_string());
        for metric in val(run, "metrics").as_arr().unwrap_or(&[]) {
            let mut detail = metric.get_str("method").unwrap_or("").to_string();
            if truthy(val(metric, "reason")) {
                detail = format!(
                    "{detail}; reason: {}",
                    metric.get_str("reason").unwrap_or("")
                );
            }
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} |",
                metric.get_str("metric").unwrap_or(""),
                fmt_metric_value(metric),
                metric.get_str("unit").unwrap_or(""),
                metric.get_str("status").unwrap_or(""),
                detail.replace('|', "/")
            ));
        }
        lines.push(String::new());
        for note in val(run, "notes").as_arr().unwrap_or(&[]) {
            lines.push(format!("- note: {}", note.as_str().unwrap_or("")));
        }
        lines.push(String::new());
    }
    lines.push("## Required metric coverage".to_string());
    lines.push(String::new());
    lines.push("| requested metric | status | where | note |".to_string());
    lines.push("|---|---|---|---|".to_string());
    for entry in val(document, "required_metric_coverage")
        .as_arr()
        .unwrap_or(&[])
    {
        let where_items = val(entry, "where").as_arr().unwrap_or(&[]);
        let where_text = if where_items.is_empty() {
            "—".to_string()
        } else {
            where_items
                .iter()
                .map(|item| format!("`{}`", item.as_str().unwrap_or("")))
                .collect::<Vec<_>>()
                .join("<br>")
        };
        lines.push(format!(
            "| `{}` | {} | {} | {} |",
            entry.get_str("metric").unwrap_or(""),
            entry.get_str("status").unwrap_or(""),
            where_text,
            entry.get_str("note").unwrap_or("").replace('|', "/")
        ));
    }
    lines.push(String::new());
    lines.push("## Integration".to_string());
    lines.push(String::new());
    let integration = val(document, "integration");
    let mc = val(integration, "marginal_cost");
    lines.push(format!(
        "- marginal-cost report: `{}` (schema `{}`, sha256 `{}`); this receipt carries a parseable session footer for `tools/marginal_cost.py` and is refreshed alongside it.",
        mc.get_str("path").unwrap_or(""),
        mc.get_str("schema").unwrap_or(""),
        mc.get_str("sha256").unwrap_or("")
    ));
    let exposure = val(integration, "proof_exposure_log");
    lines.push(format!(
        "- proof exposure log: `{}` ({} lines); no human proof access.",
        exposure.get_str("path").unwrap_or(""),
        val(exposure, "lines").as_i64().unwrap_or(0)
    ));
    let sealed = val(integration, "sealed_mode");
    lines.push(format!(
        "- sealed mode: standalone_tools_only={}; {}",
        if truthy(val(sealed, "standalone_tools_only")) {
            "true"
        } else {
            "false"
        },
        sealed.get_str("note").unwrap_or("")
    ));
    lines.push(String::new());
    lines.push("## Limits and honest nulls".to_string());
    lines.push(String::new());
    for limit in val(document, "limits").as_arr().unwrap_or(&[]) {
        lines.push(format!("- {}", limit.as_str().unwrap_or("")));
    }
    for null in val(document, "honest_nulls").as_arr().unwrap_or(&[]) {
        lines.push(format!("- null: {}", null.as_str().unwrap_or("")));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn canonical_json(document: &PValue) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

pub fn build_document(root: &Path) -> Result<(PValue, String), String> {
    let input_roles = [
        (TODO_REL, "task-queue"),
        (TODO_ARCHIVE_REL, "task-queue-archive"),
        (PROFILE_JSON_REL, "reused-profile-json"),
        (PROFILE_MD_REL, "reused-profile-receipt"),
        (MARGINAL_COST_REL, "marginal-cost-report"),
        (EXPOSURE_LOG_REL, "proof-exposure-log"),
        (SCHEMA_REL, "receipt-schema"),
    ];
    let mut texts: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut provenance_by_path: Vec<(String, PValue)> = Vec::new();
    let mut add_provenance = |rel: &str, role: &str| -> Result<(), String> {
        if provenance_by_path.iter().any(|(p, _)| p == rel) {
            return Ok(());
        }
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("missing provenance input: {rel}"));
        }
        let meta = fs::metadata(&path).map_err(|error| error.to_string())?;
        provenance_by_path.push((
            rel.to_string(),
            obj(vec![
                ("path", PValue::str(rel)),
                ("role", PValue::str(role)),
                ("sha256", PValue::Str(sha256_file(&path)?)),
                ("bytes", PValue::Int(meta.len() as i64)),
            ]),
        ));
        Ok(())
    };
    for (rel, role) in input_roles {
        texts.insert(rel.to_string(), read_text_checked(root, rel)?);
        add_provenance(rel, role)?;
    }
    let get_text = |rel: &str| -> String { texts.get(rel).cloned().unwrap_or_default() };
    let todo_text = format!("{}\n{}", get_text(TODO_REL), get_text(TODO_ARCHIVE_REL));
    if !todo_text.contains(TASK) {
        return Err(format!("{TASK} not found in TODO.md or archive"));
    }
    if !todo_text.contains("initial/stretch") {
        return Err("TODO.md/archive performance ambitions targets not found".to_string());
    }
    let schema_doc = read_json_str_py(&get_text(SCHEMA_REL))?;
    let prefix_items = schema_doc
        .get("properties")
        .and_then(|p| p.get("lifecycle_stages"))
        .and_then(|s| s.get("prefixItems"))
        .and_then(PValue::as_arr)
        .ok_or_else(|| "receipt schema missing lifecycle_stages prefixItems".to_string())?;
    let schema_stages: Vec<&str> = prefix_items
        .iter()
        .map(|item| item.get_str("const").unwrap_or(""))
        .collect();
    if schema_stages != STAGES {
        return Err(
            "receipt schema lifecycle_stages do not match tool STAGES constants".to_string(),
        );
    }
    let capture_rel = DEFAULT_CAPTURE_REL;
    let capture = read_json_checked(root, capture_rel)?;
    add_provenance(capture_rel, "probe-capture")?;
    validate_capture(root, &capture, capture_rel)?;
    let profile = read_json_str_py(&get_text(PROFILE_JSON_REL))?;
    let profile_md = get_text(PROFILE_MD_REL);
    let marginal_cost = read_json_str_py(&get_text(MARGINAL_COST_REL))?;
    if marginal_cost.get_str("schema") != Some("tekmerion.marginal-cost/1") {
        return Err(format!(
            "marginal-cost schema mismatch: {}",
            val(&marginal_cost, "schema").dumps_compact(false, true)
        ));
    }
    let exposure_text = get_text(EXPOSURE_LOG_REL);
    let exposure_lines = crate::tools::gov_util::splitlines_py(&exposure_text)
        .iter()
        .filter(|line| !line.trim().is_empty())
        .count() as i64;
    if exposure_lines != 0 {
        return Err(format!(
            "proof exposure log must remain 0 lines, found {exposure_lines}"
        ));
    }
    let run_xcii721 = build_xcii721_run(root, &profile, &profile_md)?;
    let capture_runs = capture
        .get("runs")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "capture missing runs list".to_string())?
        .to_vec();
    for run in &capture_runs {
        for inp in run.get("inputs").and_then(PValue::as_arr).unwrap_or(&[]) {
            if let Some(path) = inp.get_str("path") {
                add_provenance(path, "probe-input-fixture")?;
            }
        }
    }
    let included = capture
        .get("tool")
        .and_then(|t| t.get("included_sources"))
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    for included in included {
        if let Some(path) = included.get_str("path") {
            add_provenance(path, "instrumentation-source")?;
        }
    }
    add_provenance(PROBE_SOURCE_REL, "instrumentation-source")?;
    let runs = vec![
        run_xcii721,
        build_probe_run(root, capture_rel, 0, discover_run(&capture_runs, 0)?)?,
        build_probe_run(root, capture_rel, 1, discover_run(&capture_runs, 1)?)?,
    ];
    let coverage = vec![
        obj(vec![
            ("metric", PValue::str("allocation_counts")),
            ("status", PValue::str("measured")),
            ("where", PValue::Arr(vec![
                PValue::str("fold4_sparse_linear_cert stages[].allocations/alloc_bytes/deallocations"),
                PValue::str("fold4_missing_terminal_incremental_dsfb stages[].allocations/alloc_bytes/deallocations"),
                PValue::str("xcii721_sealed_check_profile_reuse metrics hol_gc_minor_words_delta/hol_gc_major_words_delta"),
            ])),
            ("note", PValue::str("counting-global-allocator deltas for the probe process in both measured runs; XCII.721 GC word deltas are a committed allocation proxy, not per-stage allocator counts")),
        ]),
        obj(vec![
            ("metric", PValue::str("cache_misses")),
            ("status", PValue::str("unmeasured")),
            ("where", PValue::Arr(vec![])),
            ("note", PValue::str("perf/heaptrack/DHAT/flamegraph absent on the capture host and valgrind Cachegrind fails on the host loader; the per-run cache_misses metric is explicitly unmeasured and no cache-miss value is claimed")),
        ]),
        obj(vec![
            ("metric", PValue::str("coefficient_bit_lengths")),
            ("status", PValue::str("measured")),
            ("where", PValue::Arr(vec![
                PValue::str("fold4_sparse_linear_cert metrics input_coefficient_bit_length_max, certificate_coefficient_bit_length_max/min, certificate_scale_bit_length"),
                PValue::str("fold4_missing_terminal_incremental_dsfb metrics input_coefficient_bit_length_max, certificate_coefficient_bit_length_max/min, certificate_scale_bit_length"),
            ])),
            ("note", PValue::str("exact bit lengths computed from canonical decimal ExactInt strings (no logarithm approximation)")),
        ]),
        obj(vec![
            ("metric", PValue::str("matrix_density")),
            ("status", PValue::str("measured")),
            ("where", PValue::Arr(vec![PValue::str("fold4_sparse_linear_cert metrics matrix_rows, matrix_cols, matrix_nnz, matrix_density")])),
            ("note", PValue::str("exact integer matrix_nnz / (matrix_rows * matrix_cols) from canonical MatrixSystem")),
        ]),
        obj(vec![
            ("metric", PValue::str("elimination_fill_in")),
            ("status", PValue::str("measured")),
            ("where", PValue::Arr(vec![PValue::str("fold4_sparse_linear_cert metrics solver, eliminations, fill_ins, fill_in_per_initial_nnz, pivots, primes_used, reconstruction_attempts")])),
            ("note", PValue::str("SolveStats from sparse_linear_cert solve_system(Algorithm::Auto); zero fill-in on the committed fold4 fixture is the actual measured value")),
        ]),
        obj(vec![
            ("metric", PValue::str("certificate_sizes")),
            ("status", PValue::str("measured")),
            ("where", PValue::Arr(vec![
                PValue::str("fold4_sparse_linear_cert metrics certificate_bytes, certificate_payload_bytes, certificate_digest, certificate_sha256"),
                PValue::str("fold4_missing_terminal_incremental_dsfb metrics certificate_bytes, certificate_payload_bytes, certificate_digest, certificate_sha256, evidence_json_bytes, evidence_json_sha256"),
            ])),
            ("note", PValue::str("emitted canonical certificate/evidence byte lengths and SHA-256 digests, with independent verifier replay")),
        ]),
    ];
    let integration = obj(vec![
        (
            "marginal_cost",
            obj(vec![
                ("path", PValue::str(MARGINAL_COST_REL)),
                ("schema", val(&marginal_cost, "schema").clone()),
                (
                    "sha256",
                    PValue::Str(sha256_bytes(get_text(MARGINAL_COST_REL).as_bytes())),
                ),
            ]),
        ),
        (
            "proof_exposure_log",
            obj(vec![
                ("path", PValue::str(EXPOSURE_LOG_REL)),
                ("lines", PValue::Int(exposure_lines)),
            ]),
        ),
        (
            "sealed_mode",
            obj(vec![
                ("standalone_tools_only", PValue::Bool(true)),
                ("note", PValue::str("Instrumentation lives under tools/ and research/; it does not load sealed images, read human proof files, weaken sealed mode, or modify src/** or frozen artifacts.")),
            ]),
        ),
    ]);
    let stage_defs = STAGE_DEFINITIONS
        .iter()
        .map(|(key, value)| (key.to_string(), PValue::str(*value)))
        .collect();
    let mut provenance: Vec<(String, PValue)> = provenance_by_path;
    provenance.sort_by(|a, b| a.0.cmp(&b.0));
    let document = obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        ("receipt", PValue::str(RECEIPT)),
        ("generated_by", PValue::str("tools/lifecycle_perf_receipt.py")),
        (
            "lifecycle_stages",
            PValue::Arr(STAGES.iter().map(|s| PValue::str(*s)).collect()),
        ),
        ("stage_definitions", PValue::Obj(stage_defs)),
        (
            "tool_availability",
            capture.get("tool_availability").cloned().unwrap_or(PValue::Arr(vec![])),
        ),
        (
            "provenance",
            PValue::Arr(provenance.into_iter().map(|(_, v)| v).collect()),
        ),
        ("runs", PValue::Arr(runs)),
        ("required_metric_coverage", PValue::Arr(coverage)),
        ("integration", integration),
        (
            "limits",
            PValue::Arr(vec![
                PValue::str("The XCII.721 run reuses committed measurements only; no new HOL Light/kernel run was executed for this receipt and no HOL/kernel speedup is claimed."),
                PValue::str("The two probe runs are isolated standalone-tool runs on committed logical fixtures (sub-millisecond to millisecond); they are not kernel, coverage, reserve or end-to-end performance claims."),
                PValue::str("Stage wall times use Instant from probe main entry; CPU user/sys come from getrusage(RUSAGE_SELF) (process CPU from exec, which can include loader work before the first marker and may quantize to zero on sub-tick stages). Wall values are not summed into a cross-stage total or speedup claim."),
                PValue::str("Peak RSS is per-process VmHWM at stage end (monotonic within the probe process); cap.sh group sampling can report 0 for sub-500ms processes, so probe VmHWM is used for measured-run peak RSS."),
                PValue::str("Allocation counts/bytes are process-local counting-global-allocator deltas including included tool modules, not OS page-fault counts or allocator-internal metadata."),
                PValue::str("Cache-miss counters are unmeasured: perf/flamegraph/DHAT/heaptrack are absent and valgrind Cachegrind fails on the host loader (SIGILL); no cache-miss value is claimed."),
                PValue::str("XCII.721 stage wall components are non-additive spans across process boundaries; component provenance is recorded per stage and no additive total is asserted."),
                PValue::str("No file under src/** was modified by the instrumentation; the probe reads committed exact_int.rs/linear_certificate.rs via #[path] only. No human proof file was read; proof exposure log remains 0 lines."),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::str("cache_misses: null with status=unmeasured for both probe runs and the reused XCII.721 profile (tools absent or failing on the capture host)."),
                PValue::str("XCII.721 per-stage cpu_user_s, cpu_sys_s, peak_rss_kb, rss_kb, allocations, alloc_bytes and deallocations are null with explicit unmeasured entries; only wall bucket sums are derived."),
                PValue::str("probe run process cap.sh sampled_group_peak_rss_kb/max_process_vmhwm_kb may be 0 for sub-500ms runs (observed 0 in the committed capture); the probe's own VmHWM is recorded instead and the cap summary is retained verbatim."),
                PValue::str("No external code or profiler was imported; no flamegraph/DHAT/heaptrack/Criterion/tracing artefact is claimed."),
            ]),
        ),
    ]);
    validate_document(&document)?;
    let markdown = render_markdown(&document);
    Ok((document, markdown))
}

fn discover_run<'a>(runs: &'a [PValue], index: usize) -> Result<&'a PValue, String> {
    runs.get(index)
        .ok_or_else(|| format!("missing capture run {index}"))
}

// ---------------------------------------------------------------------------
// Capture mode (native; invokes only configured tools/shell wrappers)
// ---------------------------------------------------------------------------

fn which(binary: &str) -> Option<String> {
    if binary.contains('/') {
        return if Path::new(binary).is_file() {
            Some(binary.to_string())
        } else {
            None
        };
    }
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = Path::new(dir).join(binary);
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

fn run_command(
    command: &[String],
    cwd: &Path,
    timeout: u64,
) -> Result<(i32, String, String), String> {
    let output = crate::tools::subprocess::run(
        command,
        &crate::tools::subprocess::SubprocessOptions {
            cwd: Some(cwd.to_path_buf()),
            timeout_ms: Some(timeout * 1000),
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())?;
    if output.timed_out {
        return Err(format!("command timed out after {timeout}s"));
    }
    Ok((
        output.exit_code.unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn shell_quote(part: &str) -> String {
    if !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c))
    {
        part.to_string()
    } else {
        format!("'{}'", part.replace('\'', "'\"'\"'"))
    }
}

fn probe_tool_availability(root: &Path, _workdir: &Path) -> Result<Vec<PValue>, String> {
    let cargo_toml = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let mut entries: Vec<PValue> = Vec::new();
    fn which_entry(entries: &mut Vec<PValue>, tool: &str, binary: &str, absent_detail: &str) {
        let found = which(binary);
        entries.push(obj(vec![
            ("tool", PValue::str(tool)),
            ("available", PValue::Bool(found.is_some())),
            ("probe", PValue::Str(format!("shutil.which({binary:?})"))),
            (
                "detail",
                match found {
                    Some(path) => PValue::Str(path),
                    None => PValue::str(absent_detail),
                },
            ),
        ]));
    }
    which_entry(
        &mut entries,
        "perf",
        "perf",
        "absent: perf binary not found on PATH; no hardware/PMU cache-miss counters available",
    );
    let mut flamegraph = which("flamegraph.pl");
    if flamegraph.is_none() {
        for candidate in [
            "/usr/local/bin/flamegraph.pl",
            "/usr/bin/flamegraph.pl",
            "/opt/flamegraph/flamegraph.pl",
        ] {
            if Path::new(candidate).is_file() {
                flamegraph = Some(candidate.to_string());
                break;
            }
        }
    }
    entries.push(obj(vec![
        ("tool", PValue::str("flamegraph")),
        ("available", PValue::Bool(flamegraph.is_some())),
        (
            "probe",
            PValue::str("shutil.which('flamegraph.pl') + common install paths"),
        ),
        (
            "detail",
            match flamegraph {
                Some(path) => PValue::Str(path),
                None => {
                    PValue::str("absent: flamegraph.pl not found; no flamegraph artefact produced")
                }
            },
        ),
    ]));
    let dhat_bin = which("dhat");
    entries.push(obj(vec![
        ("tool", PValue::str("dhat")),
        (
            "available",
            PValue::Bool(dhat_bin.is_some() || cargo_toml.contains("dhat")),
        ),
        (
            "probe",
            PValue::str("shutil.which('dhat') + Cargo.toml dependency scan"),
        ),
        (
            "detail",
            match dhat_bin {
                Some(path) => PValue::Str(path),
                None => PValue::str(if !cargo_toml.contains("dhat") {
                    "absent: no dhat binary on PATH and no dhat dependency in Cargo.toml"
                } else {
                    "dhat referenced in Cargo.toml"
                }),
            },
        ),
    ]));
    which_entry(
        &mut entries,
        "heaptrack",
        "heaptrack",
        "absent: heaptrack binary not found on PATH; no heaptrack allocation profile available",
    );
    let valgrind_bin = which("valgrind");
    let mut cachegrind_entry = obj(vec![
        ("tool", PValue::str("valgrind_cachegrind")),
        ("available", PValue::Bool(false)),
        ("probe", PValue::str("valgrind --tool=cachegrind --cachegrind-out-file=/dev/null /bin/true (under tools/cap.sh)")),
        ("detail", PValue::str("absent: valgrind binary not found on PATH")),
    ]);
    if let Some(valgrind) = valgrind_bin {
        let version_text = run_command(&[valgrind.clone(), "--version".to_string()], root, 30)
            .map(|(_, out, err)| {
                let combined = if !out.is_empty() { out } else { err };
                combined
            })
            .unwrap_or_default();
        let version_line = crate::tools::gov_util::splitlines_py(&version_text)
            .first()
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "valgrind".to_string());
        let cap = root.join("tools/cap.sh");
        let command: Vec<String> = if cap.is_file() {
            vec![
                cap.to_string_lossy().into_owned(),
                "--timeout".to_string(),
                "60".to_string(),
                "1G".to_string(),
                "--".to_string(),
                valgrind.clone(),
                "--tool=cachegrind".to_string(),
                "--cachegrind-out-file=/dev/null".to_string(),
                "/bin/true".to_string(),
            ]
        } else {
            vec![
                valgrind.clone(),
                "--tool=cachegrind".to_string(),
                "--cachegrind-out-file=/dev/null".to_string(),
                "/bin/true".to_string(),
            ]
        };
        match run_command(&command, root, 90) {
            Ok((returncode, _stdout, stderr)) => {
                let summaries = parse_cap_summaries(&stderr);
                let effective_rc = summaries
                    .last()
                    .and_then(|s| s.get_i64("rc"))
                    .unwrap_or(returncode as i64);
                let stderr_lines: Vec<String> = crate::tools::gov_util::splitlines_py(&stderr)
                    .iter()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty() && !line.starts_with("cap.sh:"))
                    .collect();
                let preferred = stderr_lines
                    .iter()
                    .find(|line| {
                        [
                            "Unrecognised instruction",
                            "Illegal instruction",
                            "SIGILL",
                            "failed",
                            "error",
                        ]
                        .iter()
                        .any(|token| line.contains(token))
                    })
                    .cloned();
                let chosen = preferred
                    .or_else(|| stderr_lines.last().cloned())
                    .unwrap_or_default();
                let excerpt: String = chosen.chars().take(200).collect();
                let ok = effective_rc == 0 && returncode == 0;
                cachegrind_entry.set("available", PValue::Bool(ok));
                cachegrind_entry.set(
                    "detail",
                    PValue::Str(if ok {
                        format!("{version_line}: cachegrind probe succeeded")
                    } else {
                        format!(
                            "{version_line}: probe failed rc={effective_rc} ({}); no cache-miss metric claimed",
                            if excerpt.is_empty() { "no stderr" } else { excerpt.as_str() }
                        )
                    }),
                );
            }
            Err(error) => {
                cachegrind_entry.set(
                    "detail",
                    PValue::Str(format!(
                        "{version_line}: probe error {error}; no cache-miss metric claimed"
                    )),
                );
            }
        }
    }
    entries.push(cachegrind_entry);
    let criterion_bin = which("criterion");
    entries.push(obj(vec![
        ("tool", PValue::str("criterion")),
        (
            "available",
            PValue::Bool(criterion_bin.is_some() || cargo_toml.contains("criterion")),
        ),
        (
            "probe",
            PValue::str("shutil.which('criterion') + Cargo.toml dependency scan"),
        ),
        (
            "detail",
            match criterion_bin {
                Some(path) => PValue::Str(path),
                None => PValue::str(if !cargo_toml.contains("criterion") {
                    "absent: no criterion binary on PATH and no criterion dependency in Cargo.toml"
                } else {
                    "criterion referenced in Cargo.toml"
                }),
            },
        ),
    ]));
    let tracing_bin = which("tracing");
    entries.push(obj(vec![
        ("tool", PValue::str("tracing")),
        (
            "available",
            PValue::Bool(tracing_bin.is_some() || cargo_toml.contains("tracing")),
        ),
        (
            "probe",
            PValue::str("shutil.which('tracing') + Cargo.toml dependency scan"),
        ),
        (
            "detail",
            match tracing_bin {
                Some(path) => PValue::Str(path),
                None => PValue::str(if !cargo_toml.contains("tracing") {
                    "absent: no tracing binary on PATH and no tracing dependency in Cargo.toml; probe uses std::time/Instant and /proc measurement"
                } else {
                    "tracing referenced in Cargo.toml"
                }),
            },
        ),
    ]));
    let rustc_bin = which("rustc");
    let rustc_detail = if let Some(rustc) = &rustc_bin {
        match run_command(&[rustc.clone(), "--version".to_string()], root, 30) {
            Ok((_, out, err)) => {
                let combined = if !out.is_empty() { out } else { err };
                let trimmed = combined.trim().to_string();
                if trimmed.is_empty() {
                    rustc.clone()
                } else {
                    trimmed
                }
            }
            Err(_) => rustc.clone(),
        }
    } else {
        "absent: rustc not found on PATH".to_string()
    };
    entries.push(obj(vec![
        ("tool", PValue::str("rustc")),
        ("available", PValue::Bool(rustc_bin.is_some())),
        ("probe", PValue::str("rustc --version")),
        ("detail", PValue::Str(rustc_detail)),
    ]));
    let cap_path = root.join("tools/cap.sh");
    entries.push(obj(vec![
        ("tool", PValue::str("cap_sh")),
        ("available", PValue::Bool(cap_path.is_file())),
        ("probe", PValue::str("filesystem check tools/cap.sh")),
        (
            "detail",
            PValue::str(if cap_path.is_file() {
                "tools/cap.sh present"
            } else {
                "absent: tools/cap.sh missing"
            }),
        ),
    ]));
    Ok(entries)
}

fn relpath_or_str(path: &Path, root: &Path) -> String {
    let resolved_path = abs_norm(path);
    let resolved_root = abs_norm(root);
    match resolved_path.strip_prefix(&resolved_root) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn capture_run(
    root: &Path,
    workdir: &Path,
    _probe_rel: &str,
    run_id: &str,
    mode: &str,
    positional: &[&str],
    outputs: &[(&str, &str, &str)],
    inputs: &[&str],
    description: &str,
    tool_under_test: &str,
) -> Result<PValue, String> {
    let cap = root.join("tools/cap.sh");
    let probe_path = relpath_or_str(&workdir.join("lifecycle_perf_probe"), root);
    let mut command: Vec<String> = vec![
        if cap.is_file() {
            relpath_or_str(&cap, root)
        } else {
            "cap.sh".to_string()
        },
        "--timeout".to_string(),
        "120".to_string(),
        "2G".to_string(),
        "--".to_string(),
        probe_path,
        mode.to_string(),
    ];
    for item in positional {
        command.push((*item).to_string());
    }
    for (_name, flag, out_rel) in outputs {
        command.push((*flag).to_string());
        command.push((*out_rel).to_string());
    }
    let (returncode, stdout, stderr) = run_command(&command, root, 180)?;
    let summaries = parse_cap_summaries(&stderr);
    let cap_summary = summaries.last().cloned().unwrap_or(PValue::Null);
    if returncode != 0 {
        let tail: String = stderr
            .chars()
            .rev()
            .take(500)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!("probe run {run_id} failed rc={returncode}: {tail}"));
    }
    if !cap_summary.is_null() && cap_summary.get_i64("rc") != Some(0) {
        let tail: String = stderr
            .chars()
            .rev()
            .take(500)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!(
            "probe run {run_id} cap child rc={}: {tail}",
            cap_summary.get_i64("rc").unwrap_or(-1)
        ));
    }
    let probe_doc = read_json_str_py(&stdout)
        .map_err(|error| format!("probe run {run_id} produced invalid JSON: {error}"))?;
    if probe_doc.get_str("schema") != Some(PROBE_SCHEMA) {
        return Err(format!(
            "probe run {run_id} schema mismatch: {}",
            val(&probe_doc, "schema").dumps_compact(false, true)
        ));
    }
    if probe_doc.get_str("mode") != Some(mode) {
        return Err(format!(
            "probe run {run_id} mode mismatch: {}",
            val(&probe_doc, "mode").dumps_compact(false, true)
        ));
    }
    let mut output_records = Vec::new();
    for (name, _flag, out_rel) in outputs {
        let out_path = if Path::new(out_rel).is_absolute() {
            PathBuf::from(out_rel)
        } else {
            root.join(out_rel)
        };
        if !out_path.is_file() {
            return Err(format!("probe run {run_id} missing output {out_rel}"));
        }
        let meta = fs::metadata(&out_path).map_err(|error| error.to_string())?;
        output_records.push(obj(vec![
            ("name", PValue::str(*name)),
            ("sha256", PValue::Str(sha256_file(&out_path)?)),
            ("bytes", PValue::Int(meta.len() as i64)),
        ]));
    }
    let mut input_records = Vec::new();
    for rel in inputs {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("missing fixture input {rel}"));
        }
        let meta = fs::metadata(&path).map_err(|error| error.to_string())?;
        input_records.push(obj(vec![
            ("path", PValue::str(*rel)),
            ("sha256", PValue::Str(sha256_file(&path)?)),
            ("bytes", PValue::Int(meta.len() as i64)),
        ]));
    }
    let command_text = command
        .iter()
        .map(|part| shell_quote(part))
        .collect::<Vec<_>>()
        .join(" ");
    Ok(obj(vec![
        ("id", PValue::str(run_id)),
        ("description", PValue::str(description)),
        ("tool_under_test", PValue::str(tool_under_test)),
        ("inputs", PValue::Arr(input_records)),
        (
            "argv",
            PValue::Arr(command.iter().map(|s| PValue::Str(s.clone())).collect()),
        ),
        ("command", PValue::Str(command_text)),
        ("rc", PValue::Int(returncode as i64)),
        ("cap_summary", cap_summary),
        ("probe", probe_doc),
        ("outputs", PValue::Arr(output_records)),
        ("stderr", PValue::Str(stderr)),
    ]))
}

fn capture_main(root: &Path, workdir: &Path, out_capture: Option<&Path>) -> Result<i32, String> {
    fs::create_dir_all(workdir).map_err(|error| error.to_string())?;
    let rel_workdir = relpath_or_str(workdir, root);
    let (_, free_out, _) = run_command(&["free".to_string(), "-g".to_string()], root, 30)?;
    let (_, df_out, _) = run_command(
        &[
            "df".to_string(),
            "-h".to_string(),
            root.to_string_lossy().into_owned(),
        ],
        root,
        30,
    )?;
    let resource_preflight = obj(vec![
        ("free_g", PValue::Str(free_out.trim().to_string())),
        ("df_h", PValue::Str(df_out.trim().to_string())),
    ]);
    let tool_availability = probe_tool_availability(root, workdir)?;
    let cap = root.join("tools/cap.sh");
    if !cap.is_file() {
        return Err("tools/cap.sh is required for capped capture".to_string());
    }
    let probe_output = format!("{rel_workdir}/lifecycle_perf_probe");
    let build_command: Vec<String> = vec![
        relpath_or_str(&cap, root),
        "--timeout".to_string(),
        "300".to_string(),
        "4G".to_string(),
        "--".to_string(),
        "rustc".to_string(),
        "--edition".to_string(),
        "2021".to_string(),
        "-O".to_string(),
        PROBE_SOURCE_REL.to_string(),
        "-o".to_string(),
        probe_output.clone(),
    ];
    let (build_rc, _build_out, build_err) = run_command(&build_command, root, 360)?;
    let build_summaries = parse_cap_summaries(&build_err);
    let build_summary = build_summaries.last().cloned().unwrap_or(PValue::Null);
    if build_rc != 0 {
        let tail: String = build_err
            .chars()
            .rev()
            .take(1000)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        return Err(format!("probe compile failed rc={build_rc}: {tail}"));
    }
    if !build_summary.is_null() && build_summary.get_i64("rc") != Some(0) {
        return Err(format!(
            "probe compile cap child rc={}",
            build_summary.get_i64("rc").unwrap_or(-1)
        ));
    }
    let sparse_cert = format!("{rel_workdir}/fold4.cert");
    let sparse_run = capture_run(
        root,
        workdir,
        &probe_output,
        "fold4_sparse_linear_cert",
        "sparse",
        &[FIXTURE_SPARSE],
        &[("certificate", "--cert-out", &sparse_cert)],
        &[FIXTURE_SPARSE],
        "sparse_linear_cert adaptive exact solve on committed fold4.system",
        "tools/sparse_linear_cert.rs",
    )?;
    let inc_cert = format!("{rel_workdir}/fold4_missing_terminal.cert");
    let inc_evidence = format!("{rel_workdir}/fold4_missing_terminal.evidence.json");
    let incremental_run = capture_run(
        root,
        workdir,
        &probe_output,
        "fold4_missing_terminal_incremental_dsfb",
        "incremental",
        &[FIXTURE_INC_SYSTEM, FIXTURE_INC_CANDIDATES],
        &[
            ("certificate", "--cert-out", &inc_cert),
            ("evidence", "--evidence-out", &inc_evidence),
        ],
        &[FIXTURE_INC_SYSTEM, FIXTURE_INC_CANDIDATES],
        "incremental_dsfb obstruction-directed search and certificate extraction on committed fold4_missing_terminal fixture",
        "tools/incremental_dsfb.rs",
    )?;
    let mut included_hashes = Vec::new();
    for rel in INCLUDED_SOURCES {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("missing included source {rel}"));
        }
        let meta = fs::metadata(&path).map_err(|error| error.to_string())?;
        included_hashes.push(obj(vec![
            ("path", PValue::str(*rel)),
            ("sha256", PValue::Str(sha256_file(&path)?)),
            ("bytes", PValue::Int(meta.len() as i64)),
        ]));
    }
    let mut rustc_version = "unknown".to_string();
    for entry in &tool_availability {
        if entry.get_str("tool") == Some("rustc") {
            rustc_version = entry.get_str("detail").unwrap_or("unknown").to_string();
        }
    }
    let probe_path = root.join(PROBE_SOURCE_REL);
    let probe_meta = fs::metadata(&probe_path).map_err(|error| error.to_string())?;
    let document = obj(vec![
        ("schema", PValue::str(CAPTURE_SCHEMA)),
        ("task", PValue::str(TASK)),
        ("receipt", PValue::str(RECEIPT)),
        (
            "tool",
            obj(vec![
                ("probe_source", PValue::str(PROBE_SOURCE_REL)),
                (
                    "probe_source_sha256",
                    PValue::Str(sha256_file(&probe_path)?),
                ),
                ("probe_source_bytes", PValue::Int(probe_meta.len() as i64)),
                ("included_sources", PValue::Arr(included_hashes)),
                ("rustc_version", PValue::Str(rustc_version)),
            ]),
        ),
        ("tool_availability", PValue::Arr(tool_availability.clone())),
        ("resource_preflight", resource_preflight),
        (
            "build",
            obj(vec![
                (
                    "command",
                    PValue::Str(
                        build_command
                            .iter()
                            .map(|part| shell_quote(part))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                ),
                (
                    "argv",
                    PValue::Arr(
                        build_command
                            .iter()
                            .map(|s| PValue::Str(s.clone()))
                            .collect(),
                    ),
                ),
                ("rc", PValue::Int(build_rc as i64)),
                ("cap_summary", build_summary),
                ("stderr", PValue::Str(build_err)),
            ]),
        ),
        ("runs", PValue::Arr(vec![sparse_run, incremental_run])),
    ]);
    let capture_path = match out_capture {
        Some(path) => path.to_path_buf(),
        None => root.join(DEFAULT_CAPTURE_REL),
    };
    write_text_atomic(&capture_path, &canonical_json(&document))?;
    let absent = tool_availability
        .iter()
        .filter(|entry| {
            REQUIRED_TOOLS.contains(&entry.get_str("tool").unwrap_or(""))
                && !truthy(val(entry, "available"))
        })
        .count();
    let runs_len = document
        .get("runs")
        .and_then(PValue::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    println!(
        "lifecycle_perf_receipt: capture=ok path={} runs={runs_len} tools_absent={absent}",
        relpath_or_str(&capture_path, root)
    );
    Ok(0)
}

fn arg_error(message: &str) -> i32 {
    eprintln!("lifecycle_perf_receipt: error: {message}");
    2
}

pub fn run(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut out_json: Option<PathBuf> = None;
    let mut out_md: Option<PathBuf> = None;
    let mut capture = false;
    let mut workdir: Option<PathBuf> = None;
    let mut out_capture: Option<PathBuf> = None;
    let mut check = false;
    let mut validate: Option<String> = None;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if matches!(
            arg,
            "--root" | "--out-json" | "--out-md" | "--workdir" | "--out-capture"
        ) {
            if i + 1 >= argv.len() {
                return arg_error(&format!("argument {arg}: expected one argument"));
            }
            let value = PathBuf::from(&argv[i + 1]);
            match arg {
                "--root" => root = value,
                "--out-json" => out_json = Some(value),
                "--out-md" => out_md = Some(value),
                "--workdir" => workdir = Some(value),
                _ => out_capture = Some(value),
            }
            i += 2;
        } else if arg == "--validate" {
            if i + 1 >= argv.len() {
                return arg_error("argument --validate: expected one argument");
            }
            validate = Some(argv[i + 1].clone());
            i += 2;
        } else if arg == "--capture" {
            capture = true;
            i += 1;
        } else if arg == "--check" {
            check = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("usage: lifecycle_perf_receipt [--root DIR] [--out-json PATH] [--out-md PATH] [--capture] [--workdir DIR] [--out-capture PATH] [--check] [--validate PATH]");
            return 0;
        } else if let Some(value) = arg.strip_prefix("--root=") {
            root = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--validate=") {
            validate = Some(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out-json=") {
            out_json = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out-md=") {
            out_md = Some(PathBuf::from(value));
            i += 1;
        } else {
            return arg_error(&format!("unrecognized arguments: {arg}"));
        }
    }
    let root = abs_norm(&root);
    if let Some(validate_path) = validate {
        let path = if Path::new(&validate_path).is_absolute() {
            PathBuf::from(&validate_path)
        } else {
            root.join(&validate_path)
        };
        let result = parse_and_validate(&path);
        match result {
            Ok(document) => {
                let runs = document
                    .get("runs")
                    .and_then(PValue::as_arr)
                    .map(|a| a.len())
                    .unwrap_or(0);
                let stages = document
                    .get("lifecycle_stages")
                    .and_then(PValue::as_arr)
                    .map(|a| a.len())
                    .unwrap_or(0);
                println!(
                    "lifecycle_perf_receipt: validate=ok path={} runs={runs} stages={stages}",
                    relpath_or_str(&path, &root)
                );
                return 0;
            }
            Err(error) => {
                eprintln!("lifecycle_perf_receipt: REFUSED {error}");
                return 1;
            }
        }
    }
    if capture {
        let workdir = match workdir {
            Some(path) => {
                if path.is_absolute() {
                    path
                } else {
                    root.join(path)
                }
            }
            None => root.join(".bench/t11111615/capture"),
        };
        let out_capture = out_capture.map(|path| {
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        });
        return match capture_main(&root, &workdir, out_capture.as_deref()) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("lifecycle_perf_receipt: REFUSED {error}");
                1
            }
        };
    }
    let out_json = match out_json {
        Some(path) => {
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        }
        None => root.join(DEFAULT_JSON_REL),
    };
    let out_md = match out_md {
        Some(path) => {
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        }
        None => root.join(DEFAULT_MD_REL),
    };
    let (document, markdown) = match build_document(&root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("lifecycle_perf_receipt: REFUSED {error}");
            return 1;
        }
    };
    let json_text = canonical_json(&document);
    if check {
        let mut drift: Vec<String> = Vec::new();
        if !out_json.is_file() {
            drift.push(format!("missing json output: {}", out_json.display()));
        } else if fs::read_to_string(&out_json).unwrap_or_default() != json_text {
            drift.push(format!("drift in json output: {}", out_json.display()));
        }
        if !out_md.is_file() {
            drift.push(format!("missing md output: {}", out_md.display()));
        } else if fs::read_to_string(&out_md).unwrap_or_default() != markdown {
            drift.push(format!("drift in md output: {}", out_md.display()));
        }
        if !drift.is_empty() {
            for item in drift {
                eprintln!("lifecycle_perf_receipt: {item}");
            }
            return 1;
        }
        let runs = document
            .get("runs")
            .and_then(PValue::as_arr)
            .map(|a| a.len())
            .unwrap_or(0);
        let stages = document
            .get("lifecycle_stages")
            .and_then(PValue::as_arr)
            .map(|a| a.len())
            .unwrap_or(0);
        println!(
            "lifecycle_perf_receipt: check=ok runs={runs} stages={stages} json={} md={}",
            relpath_or_str(&out_json, &root),
            relpath_or_str(&out_md, &root)
        );
        return 0;
    }
    if let Err(error) = write_text_atomic(&out_json, &json_text) {
        eprintln!("lifecycle_perf_receipt: REFUSED {error}");
        return 1;
    }
    if let Err(error) = write_text_atomic(&out_md, &markdown) {
        eprintln!("lifecycle_perf_receipt: REFUSED {error}");
        return 1;
    }
    let runs = document
        .get("runs")
        .and_then(PValue::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    let stages = document
        .get("lifecycle_stages")
        .and_then(PValue::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    println!(
        "lifecycle_perf_receipt: wrote json={} md={} runs={runs} stages={stages}",
        relpath_or_str(&out_json, &root),
        relpath_or_str(&out_md, &root)
    );
    0
}

fn parse_and_validate(path: &Path) -> Result<PValue, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let document = read_json_str_py(&text)?;
    validate_document(&document)?;
    Ok(document)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_summary_regex_matches_multiple() {
        let text = "cap.sh: group=1 rc=0 sampled_group_peak_rss_kb=10 max_process_vmhwm_kb=20 elapsed_s=1.5\nnoise\ncap.sh: group=2 rc=3 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.25\n";
        let summaries = parse_cap_summaries(text);
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].get_i64("group"), Some(1));
        assert_eq!(summaries[1].get_i64("rc"), Some(3));
        assert_eq!(summaries[1].get_f64("elapsed_s"), Some(0.25));
    }
}
