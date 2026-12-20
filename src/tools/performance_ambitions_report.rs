//! `performance_ambitions_report` — reproducible performance-ambitions report.
//!
//! Native Rust port of `tools/performance_ambitions_report.py`. **Not on the
//! verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::{
    abs_norm, default_root, py_float_repr, py_round, read_text, sha256_bytes, write_text_atomic,
    PValue,
};

pub const DEFAULT_JSON_REL: &str = "research/axis-a/performance-ambitions.json";
pub const DEFAULT_MD_REL: &str = "research/axis-a/performance-ambitions.md";
pub const SCHEMA: &str = "tekmerion.performance-ambitions/1";

pub const INPUT_PATHS: &[(&str, &str)] = &[
    ("TODO.md", "targets-and-task-definition"),
    (
        "research/todo-archive/T11.116.md",
        "targets-and-task-definition-archive",
    ),
    (
        "research/receipts/xcii721-sealed-check-profile.json",
        "profile-json",
    ),
    (
        "research/receipts/xcii721-sealed-check-profiling.md",
        "profile-receipt",
    ),
    (
        "research/receipts/xcii722-sealed-clean-image-fork-server.md",
        "sealed-clean-fork-receipt",
    ),
    (
        "research/receipts/xcii723-bounded-parallel-sealed-batch.md",
        "bounded-parallel-batch-receipt",
    ),
    (
        "research/receipts/xcii724-instruction-sim-cache-report.json",
        "instruction-cache-report",
    ),
    (
        "research/receipts/xcii725-lemma-cache-demo-report.json",
        "lemma-cache-demo-report",
    ),
    (
        "research/receipts/xcii727-sealed-clean-tomont-reclose.md",
        "sealed-clean-cold-receipt",
    ),
    (
        "research/receipts/xcii729-width-generic-instantiation.json",
        "width-generic-report",
    ),
    (
        "research/receipts/xcii729-width-generic-instantiation.md",
        "width-generic-receipt",
    ),
    (
        "research/receipts/xcii730-native-arith-certificate-check.md",
        "native-arith-receipt",
    ),
    (
        "research/receipts/xcii731-concrete-counterexample-failure-memory.md",
        "counterexample-receipt",
    ),
    (
        "research/receipts/xcii732-sealed-safe-acceleration-firing-control.json",
        "firing-control-report",
    ),
    (
        "research/receipts/xcii733-sparse-linear-benchmark.json",
        "sparse-linear-benchmark",
    ),
    (
        "research/receipts/xcii734-incremental-dsfb-benchmark.json",
        "incremental-dsfb-benchmark",
    ),
    (
        "research/receipts/xcii735-sealed-performance-gate-report.json",
        "sealed-performance-gate-report",
    ),
    (
        "research/axis-a/lifecycle-perf-receipt.json",
        "lifecycle-perf-receipt",
    ),
    (
        "research/axis-a/proof-consultations.jsonl",
        "proof-exposure-log",
    ),
];

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}

fn get<'a>(value: &'a PValue, key: &str) -> Result<&'a PValue, String> {
    value.get(key).ok_or_else(|| format!("missing key {key}"))
}

fn get_path(value: &PValue, keys: &[&str], label: &str) -> Result<PValue, String> {
    let mut current = value;
    for key in keys {
        current = current
            .get(key)
            .ok_or_else(|| format!("missing path {:?} for {label}", keys))?;
    }
    Ok(current.clone())
}

fn require(
    pattern: &str,
    text: &str,
    label: &str,
    group: usize,
    kind: &str,
) -> Result<PValue, String> {
    let re = Regex::new(pattern).map_err(|error| format!("regex error for {label}: {error}"))?;
    let found = re
        .find(text)
        .ok_or_else(|| format!("pattern not found for {label}: {pattern}"))?;
    let raw = found
        .group(text, group)
        .ok_or_else(|| format!("pattern group {group} missing for {label}"))?;
    match kind {
        "int" => raw
            .replace(',', "")
            .parse::<i64>()
            .map(PValue::Int)
            .map_err(|_| format!("bad int for {label}: {raw}")),
        "float" => raw
            .replace(',', "")
            .parse::<f64>()
            .map(PValue::Float)
            .map_err(|_| format!("bad float for {label}: {raw}")),
        _ => Ok(PValue::str(raw)),
    }
}

fn req_float(pattern: &str, text: &str, label: &str) -> Result<f64, String> {
    Ok(require(pattern, text, label, 1, "float")?
        .as_f64()
        .unwrap_or(0.0))
}

fn req_int(pattern: &str, text: &str, label: &str) -> Result<i64, String> {
    Ok(require(pattern, text, label, 1, "int")?
        .as_i64()
        .unwrap_or(0))
}

fn as_f64(v: &PValue) -> f64 {
    match v {
        PValue::Str(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        other => other.as_f64().unwrap_or(0.0),
    }
}

fn truthy(v: &PValue) -> bool {
    match v {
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

fn parse_targets(todo_text: &str) -> Result<PValue, String> {
    let re = Regex::new(r"initial/stretch targets\s*\(([^)]+)\)").map_err(|e| e.to_string())?;
    let found = re
        .find(todo_text)
        .ok_or_else(|| "TODO.md T11.116.17 targets line not found".to_string())?;
    let body = found.group(todo_text, 1).unwrap_or("").to_string();
    let patterns: Vec<(&str, &str, &str)> = vec![
        (
            "kernel_startup",
            r"kernel\s+startup\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        (
            "exact_certificate",
            r"exact\s+certificate\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        (
            "relationship_discovery",
            r"discovery\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        (
            "peak_memory",
            r"peak\s+memory\s+-(\d+(?:\.\d+)?)%/-(\d+(?:\.\d+)?)%",
            "memory_reduction",
        ),
        (
            "end_to_end_sealed",
            r"end-to-end\s+sealed\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
        (
            "multi_task_throughput",
            r"multi-task\s+throughput\s+(\d+(?:\.\d+)?)x/(\d+(?:\.\d+)?)x",
            "speedup",
        ),
    ];
    let mut targets: Vec<(String, PValue)> = Vec::new();
    for (key, pattern, kind) in patterns {
        let re = Regex::new(pattern).map_err(|e| e.to_string())?;
        let found = re
            .find(&body)
            .ok_or_else(|| format!("target {key} not found in TODO.md targets line: {body}"))?;
        let initial: f64 = found.group(&body, 1).unwrap_or("0").parse().unwrap_or(0.0);
        let stretch: f64 = found.group(&body, 2).unwrap_or("0").parse().unwrap_or(0.0);
        if kind == "memory_reduction" {
            targets.push((
                key.to_string(),
                obj(vec![
                    ("kind", PValue::str(kind)),
                    ("initial_percent", PValue::Float(initial)),
                    ("stretch_percent", PValue::Float(stretch)),
                    ("initial_fraction", PValue::Float(initial / 100.0)),
                    ("stretch_fraction", PValue::Float(stretch / 100.0)),
                ]),
            ));
        } else {
            targets.push((
                key.to_string(),
                obj(vec![
                    ("kind", PValue::str(kind)),
                    ("initial", PValue::Float(initial)),
                    ("stretch", PValue::Float(stretch)),
                ]),
            ));
        }
    }
    Ok(PValue::Obj(targets))
}

fn classify_speedup(ratio: Option<f64>, targets: &PValue) -> String {
    let Some(ratio) = ratio else {
        return "unmeasured".to_string();
    };
    if ratio >= as_f64(targets.get("stretch").unwrap_or(&PValue::Null)) {
        "achieved_stretch".to_string()
    } else if ratio >= as_f64(targets.get("initial").unwrap_or(&PValue::Null)) {
        "achieved_initial".to_string()
    } else {
        "gap".to_string()
    }
}

fn classify_reduction(fraction: Option<f64>, targets: &PValue) -> String {
    let Some(fraction) = fraction else {
        return "unmeasured".to_string();
    };
    if fraction >= as_f64(targets.get("stretch_fraction").unwrap_or(&PValue::Null)) {
        "achieved_stretch".to_string()
    } else if fraction >= as_f64(targets.get("initial_fraction").unwrap_or(&PValue::Null)) {
        "achieved_initial".to_string()
    } else {
        "gap".to_string()
    }
}

fn status_rank(status: &str) -> i64 {
    match status {
        "achieved_stretch" => 5,
        "achieved_initial" => 4,
        "gap" => 3,
        "null" => 2,
        "unmeasured" => 1,
        "blocked" => 1,
        _ => 0,
    }
}

fn best_status(observations: &[PValue]) -> String {
    if observations.is_empty() {
        return "unmeasured".to_string();
    }
    let mut best = observations[0]
        .get_str("status")
        .unwrap_or("unmeasured")
        .to_string();
    let mut best_rank = status_rank(&best);
    for obs in &observations[1..] {
        let status = obs.get_str("status").unwrap_or("unmeasured").to_string();
        let rank = status_rank(&status);
        if rank > best_rank {
            best_rank = rank;
            best = status;
        }
    }
    best
}

fn point(value: PValue, unit: &str, samples: PValue, source: &str, label: Option<&str>) -> PValue {
    let mut entries: Vec<(String, PValue)> = vec![
        ("value".to_string(), value),
        ("unit".to_string(), PValue::str(unit)),
        ("samples".to_string(), samples),
        ("source".to_string(), PValue::str(source)),
    ];
    if let Some(label) = label {
        if !label.is_empty() {
            entries.push(("label".to_string(), PValue::str(label)));
        }
    }
    PValue::Obj(entries)
}

struct ObsArgs<'a> {
    id: &'a str,
    description: String,
    workload_class: &'a str,
    scope: &'a str,
    qualifier: String,
    like_for_like: bool,
    baseline: Option<PValue>,
    current: Option<PValue>,
    notes: Vec<String>,
    status_override: Option<&'a str>,
    derived_ratio: Option<f64>,
    derived_reduction: Option<f64>,
    extra: Option<PValue>,
}

fn make_observation(args: ObsArgs, targets: &PValue) -> PValue {
    let mut observation = obj(vec![
        ("id", PValue::str(args.id)),
        ("description", PValue::Str(args.description)),
        ("workload_class", PValue::str(args.workload_class)),
        (
            "scope",
            obj(vec![
                ("kind", PValue::str(args.scope)),
                ("like_for_like", PValue::Bool(args.like_for_like)),
                ("qualifier", PValue::Str(args.qualifier)),
            ]),
        ),
        ("baseline", args.baseline.unwrap_or(PValue::Null)),
        ("current", args.current.unwrap_or(PValue::Null)),
        (
            "notes",
            PValue::Arr(args.notes.into_iter().map(PValue::Str).collect()),
        ),
    ]);
    if let Some(extra) = args.extra {
        observation.set("extra", extra);
    }
    if let Some(ratio) = args.derived_ratio {
        observation.set("speedup_ratio", PValue::Float(py_round(ratio, 6)));
    }
    if let Some(reduction) = args.derived_reduction {
        observation.set("reduction_fraction", PValue::Float(py_round(reduction, 6)));
        observation.set(
            "reduction_percent",
            PValue::Float(py_round(reduction * 100.0, 6)),
        );
    }
    if let Some(status) = args.status_override {
        observation.set("status", PValue::str(status));
    } else if targets.get_str("kind") == Some("speedup") {
        let mut ratio = args.derived_ratio;
        if ratio.is_none() {
            if let (Some(b), Some(c)) = (
                &observation.get("baseline").cloned(),
                &observation.get("current").cloned(),
            ) {
                if !b.is_null() && !c.is_null() {
                    let bv = as_f64(b.get("value").unwrap_or(&PValue::Null));
                    let cv = as_f64(c.get("value").unwrap_or(&PValue::Null));
                    let value = bv / cv;
                    ratio = Some(value);
                    observation.set("speedup_ratio", PValue::Float(py_round(value, 6)));
                }
            }
        }
        observation.set("status", PValue::Str(classify_speedup(ratio, targets)));
    } else {
        let mut fraction = args.derived_reduction;
        if fraction.is_none() {
            if let (Some(b), Some(c)) = (
                &observation.get("baseline").cloned(),
                &observation.get("current").cloned(),
            ) {
                if !b.is_null() && !c.is_null() {
                    let bv = as_f64(b.get("value").unwrap_or(&PValue::Null));
                    let cv = as_f64(c.get("value").unwrap_or(&PValue::Null));
                    if bv != 0.0 {
                        let value = (bv - cv) / bv;
                        fraction = Some(value);
                        observation.set("reduction_fraction", PValue::Float(py_round(value, 6)));
                        observation.set(
                            "reduction_percent",
                            PValue::Float(py_round(value * 100.0, 6)),
                        );
                    }
                }
            }
        }
        observation.set("status", PValue::Str(classify_reduction(fraction, targets)));
    }
    observation
}

fn fmt_num_g(value: &PValue) -> String {
    let number = value.as_f64().unwrap_or(0.0);
    if number == 0.0 {
        return "0".to_string();
    }
    let abs = number.abs();
    let exponent = abs.log10().floor() as i32;
    if (-4..6).contains(&exponent) {
        let decimals = (6 - 1 - exponent).max(0) as usize;
        let mut text = format!("{:.*}", decimals, number);
        if text.contains('.') {
            while text.ends_with('0') {
                text.pop();
            }
            if text.ends_with('.') {
                text.pop();
            }
        }
        text
    } else {
        let mantissa = number / 10f64.powi(exponent);
        let mut text = format!("{:.5}", mantissa);
        while text.contains('.') && text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
        format!("{text}e{:+03}", exponent)
    }
}

fn bool_lower(value: &PValue) -> String {
    if truthy(value) {
        "true".to_string()
    } else {
        "false".to_string()
    }
}

fn py_repr_value(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => format!("'{s}'"),
        other => other.dumps_compact(false, true),
    }
}

fn disp_value(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => py_float_repr(*f),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}

struct DocData {
    document: PValue,
}

pub fn build_document(root: &Path) -> Result<(PValue, String), String> {
    let mut texts: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut provenance: Vec<PValue> = Vec::new();
    for (rel, role) in INPUT_PATHS {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("missing required input: {rel}"));
        }
        let text = read_text(&path)?;
        let bytes = text.len() as i64;
        let digest = sha256_bytes(text.as_bytes());
        provenance.push(obj(vec![
            ("path", PValue::str(*rel)),
            ("role", PValue::str(*role)),
            ("sha256", PValue::Str(digest)),
            ("bytes", PValue::Int(bytes)),
        ]));
        texts.insert(rel.to_string(), text);
    }
    let get_text = |rel: &str| -> String { texts.get(rel).cloned().unwrap_or_default() };
    let get_json = |rel: &str| -> Result<PValue, String> {
        let text = get_text(rel);
        crate::tools::measurement_util::read_json_str_py(&text)
            .map_err(|error| format!("invalid JSON in {rel}: {error}"))
    };
    let todo_text = format!(
        "{}\n{}",
        get_text("TODO.md"),
        get_text("research/todo-archive/T11.116.md")
    );
    if !todo_text.contains("T11.116.17") {
        return Err("T11.116.17 not found in TODO.md or archive".to_string());
    }
    let targets = parse_targets(&todo_text)?;

    // --- XCII.721 ---
    let p721 = get_json("research/receipts/xcii721-sealed-check-profile.json")?;
    let m721 = get_text("research/receipts/xcii721-sealed-check-profiling.md");
    let x721_env = get_path(
        &p721,
        &["buckets", "environment_startup_and_helper_loading"],
        "xcii721 env startup",
    )?;
    let x721_kernel_wall = get_path(
        &p721,
        &["buckets", "kernel_xtrace_wall"],
        "xcii721 kernel wall",
    )?;
    let x721_kernel_cap = get_path(
        &p721,
        &["cap_summaries", "kernel", "elapsed_s"],
        "xcii721 kernel cap",
    )?;
    let x721_kernel_rss = get_path(
        &p721,
        &["cap_summaries", "kernel", "max_process_vmhwm_kb"],
        "xcii721 kernel rss",
    )?;
    let x721_compile_rss = get_path(
        &p721,
        &["cap_summaries", "compile_ml", "max_process_vmhwm_kb"],
        "xcii721 compile rss",
    )?;
    let x721_tactic_total = get_path(
        &p721,
        &["buckets", "hol_tactic_total"],
        "xcii721 tactic total",
    )?;
    let x721_symbolic = get_path(
        &p721,
        &["buckets", "hol_symbolic_simulation_instruction_effects"],
        "xcii721 sim",
    )?;
    let x721_final_just = get_path(
        &p721,
        &["buckets", "hol_final_kernel_justification_reconstruction"],
        "xcii721 final just",
    )?;
    let x721_outer_elapsed = req_float(
        r"cap\.sh: group=\d+ rc=0 sampled_group_peak_rss_kb=\d+ max_process_vmhwm_kb=\d+ elapsed_s=([0-9.]+)",
        &m721,
        "xcii721 outer cap elapsed",
    )?;
    let x721_gc_probes = get_path(&p721, &["gc_stats", "probes"], "xcii721 gc probes")?;
    let numeric_sub = |a: PValue, b: PValue| -> PValue {
        match (a.as_i64(), b.as_i64()) {
            (Some(x), Some(y)) => PValue::Int(x - y),
            _ => PValue::Float(as_f64(&a) - as_f64(&b)),
        }
    };
    let x721_minor_delta = numeric_sub(
        get_path(
            &p721,
            &["gc_stats", "last_minor_words"],
            "xcii721 minor words",
        )?,
        get_path(
            &p721,
            &["gc_stats", "first_minor_words"],
            "xcii721 minor words first",
        )?,
    );
    let x721_major_delta = numeric_sub(
        get_path(
            &p721,
            &["gc_stats", "last_major_words"],
            "xcii721 major words",
        )?,
        get_path(
            &p721,
            &["gc_stats", "first_major_words"],
            "xcii721 major words first",
        )?,
    );
    let _ = (
        &x721_kernel_wall,
        &x721_kernel_cap,
        &x721_compile_rss,
        &x721_tactic_total,
        &x721_symbolic,
        &x721_final_just,
    );

    // --- XCII.722 ---
    let m722 = get_text("research/receipts/xcii722-sealed-clean-image-fork-server.md");
    let x722_arm_parent_selftest = req_float(
        r"parent init ([0-9.]+) s on arm",
        &m722,
        "xcii722 arm parent init",
    )?;
    let x722_arm_ready = req_float(
        r"sealed-clean arm parent init \(cold once\) \| [0-9.]+ s \(selftest\) / ([0-9.]+) s ready wall",
        &m722,
        "xcii722 arm ready wall",
    )?;
    let x722_x86_ready = req_float(
        r"sealed-clean x86 parent init \(cold once\) \| ([0-9.]+) s ready wall",
        &m722,
        "xcii722 x86 ready wall",
    )?;
    let x722_warm_trivial = req_float(
        r"warm trivial child \(arm\) \| ([0-9.]+) s / [0-9.]+ s",
        &m722,
        "xcii722 warm trivial child",
    )?;
    let x722_warm_decode = req_float(
        r"warm decode child \(arm\) \| ([0-9.]+) s / [0-9.]+ s",
        &m722,
        "xcii722 warm decode child",
    )?;
    let x722_warm_real = req_float(
        r"warm real obligation child \(arm\.bignum_add\) \| ([0-9.]+) s",
        &m722,
        "xcii722 warm real obligation child",
    )?;
    let x722_single_warm = req_float(
        r"single-obligation real capture, warm vs cold \| ([0-9.]+) s vs [0-9.]+ s",
        &m722,
        "xcii722 warm single capture",
    )?;
    let x722_single_cold = req_float(
        r"single-obligation real capture, warm vs cold \| [0-9.]+ s vs ([0-9.]+) s",
        &m722,
        "xcii722 cold single capture",
    )?;
    let x722_x86_warm = req_float(
        r"x86 warm \(outer cap ([0-9.]+) s",
        &m722,
        "xcii722 x86 warm capture",
    )?;
    let x722_selftest = req_int(
        r"sealed_clean_fork_selftest: checks=(\d+) failures=0",
        &m722,
        "xcii722 selftest checks",
    )?;
    let x722_arm_ready_p = x722_arm_ready;
    let _ = (x722_arm_ready_p, x722_selftest);

    // --- XCII.723 ---
    let m723 = get_text("research/receipts/xcii723-bounded-parallel-sealed-batch.md");
    let x723_parent_init = req_float(r"parent init ([0-9.]+) s", &m723, "xcii723 parent init")?;
    let x723_serial_wall = req_float(
        r#""serial_wall_s": ([0-9.]+)"#,
        &m723,
        "xcii723 serial wall",
    )?;
    let x723_parallel_wall = req_float(
        r#""parallel_wall_s": ([0-9.]+)"#,
        &m723,
        "xcii723 parallel wall",
    )?;
    let x723_speedup = req_float(
        r#""speedup_serial_over_parallel": ([0-9.]+)"#,
        &m723,
        "xcii723 speedup",
    )?;
    let x723_parallel2_wall = req_float(
        r#""parallel2_wall_s": ([0-9.]+)"#,
        &m723,
        "xcii723 parallel2 wall",
    )?;
    let x723_job_count = req_int(
        r#"parallel_results_parent_unchanged_and_scratch_purged[^\n]*"job_count": (\d+)"#,
        &m723,
        "xcii723 job count",
    )?;
    let x723_max_workers = req_int(
        r#"parallel_batch_was_actually_concurrent_and_bounded[^\n]*"max_workers": (\d+)"#,
        &m723,
        "xcii723 max workers",
    )?;
    let x723_max_active = req_int(
        r#"parallel_batch_was_actually_concurrent_and_bounded[^\n]*"max_active": (\d+)"#,
        &m723,
        "xcii723 max active",
    )?;
    let x723_interval_overlap = req_int(
        r#"parallel_batch_was_actually_concurrent_and_bounded[^\n]*"interval_overlap": (\d+)"#,
        &m723,
        "xcii723 interval overlap",
    )?;
    let x723_real_batch_wall = req_float(
        r"SEALED_CLEAN_BATCH_RESULT[^\n]*batch_wall_s=([0-9.]+)",
        &m723,
        "xcii723 batch wall",
    )?;
    let child_walls_re =
        Regex::new(r"SEALED_CLEAN_BATCH_PROGRESS phase=result[^\n]*child_wall_s=([0-9.]+)")
            .map_err(|e| e.to_string())?;
    let mut x723_child_walls: Vec<PValue> = Vec::new();
    for found in child_walls_re.find_iter(&m723) {
        let value: f64 = found.group(&m723, 1).unwrap_or("0").parse().unwrap_or(0.0);
        x723_child_walls.push(PValue::Float(value));
    }
    if x723_child_walls.len() != 2 {
        return Err("expected two real-batch child wall times in XCII.723 template".to_string());
    }
    let x723_real_batch_max_workers = req_int(
        r"SEALED_CLEAN_BATCH_PROGRESS phase=submit[^\n]*max_workers=(\d+)",
        &m723,
        "xcii723 real batch max workers",
    )?;
    let x723_hard_max_workers = req_int(
        r"max_workers_hard_limit=(\d+)",
        &m723,
        "xcii723 hard max workers",
    )?;
    let x723_memory_budget_gb = req_int(
        r#""memory_budget_mb": "(\d+)""#,
        &m723,
        "xcii723 memory budget",
    )? as f64
        / 1024.0;
    let x723_per_worker_gb = req_int(
        r#""per_worker_memory_mb": "(\d+)""#,
        &m723,
        "xcii723 per worker memory",
    )? as f64
        / 1024.0;
    let x723_parallel_selftest = req_int(
        r"sealed_clean_parallel_selftest: checks=(\d+) failures=0",
        &m723,
        "xcii723 parallel selftest checks",
    )?;
    let _ = (
        x723_parallel_selftest,
        x723_memory_budget_gb,
        x723_per_worker_gb,
    );

    // --- XCII.724 / 725 ---
    let x724 = get_json("research/receipts/xcii724-instruction-sim-cache-report.json")?;
    let x724_passes = get(&x724, "passes")?
        .as_arr()
        .ok_or_else(|| "passes not list".to_string())?;
    let x724_pass2 = x724_passes
        .get(1)
        .ok_or_else(|| "passes[1] missing".to_string())?;
    let x725 = get_json("research/receipts/xcii725-lemma-cache-demo-report.json")?;

    // --- XCII.727 ---
    let m727 = get_text("research/receipts/xcii727-sealed-clean-tomont-reclose.md");
    let split_re = Regex::new(r"\n### ").map_err(|e| e.to_string())?;
    let mut x727_points: Vec<PValue> = Vec::new();
    let wall_re = Regex::new(r"cold_wall_s=([0-9.]+)").map_err(|e| e.to_string())?;
    let theorem_re = Regex::new(r"theorem=([A-Z0-9_]+)_CORRECT").map_err(|e| e.to_string())?;
    for block in split_re.split(&m727) {
        let (Some(wall), Some(theorem)) = (wall_re.find(&block), theorem_re.find(&block)) else {
            continue;
        };
        let wall_value: f64 = wall.group(&block, 1).unwrap_or("0").parse().unwrap_or(0.0);
        let thm = theorem.group(&block, 1).unwrap_or("");
        x727_points.push(obj(vec![
            ("theorem", PValue::Str(format!("{thm}_CORRECT"))),
            ("cold_wall_s", PValue::Float(wall_value)),
        ]));
    }
    if x727_points.len() != 3 {
        return Err(format!(
            "expected 3 XCII.727 cold points, found {}",
            x727_points.len()
        ));
    }

    // --- XCII.729 ---
    let x729 = get_json("research/receipts/xcii729-width-generic-instantiation.json")?;
    let m729 = get_text("research/receipts/xcii729-width-generic-instantiation.md");
    let x729_dev_capture_peak_rss_kb = req_int(
        r"peak RSS of the dev-corpus capture was ([0-9,]+) kB",
        &m729,
        "xcii729 dev-corpus peak RSS",
    )?;

    // --- XCII.730 ---
    let m730 = get_text("research/receipts/xcii730-native-arith-certificate-check.md");
    let md_table_row = |label: &str| -> Result<PValue, String> {
        for line in crate::tools::gov_util::splitlines_py(&m730) {
            if line.contains(label) && line.trim().starts_with('|') {
                let stripped = line.trim().trim_matches('|');
                let cells: Vec<&str> = stripped.split('|').map(|cell| cell.trim()).collect();
                if cells.len() != 7 {
                    return Err(format!("unexpected XCII.730 table row for {label}: {line}"));
                }
                let parse = |s: &str| s.replace(',', "").parse::<f64>().unwrap_or(0.0);
                return Ok(obj(vec![
                    ("label", PValue::str(cells[0])),
                    (
                        "n",
                        PValue::Int(cells[1].replace(',', "").parse::<i64>().unwrap_or(0)),
                    ),
                    ("min_ms", PValue::Float(parse(cells[2]))),
                    ("median_ms", PValue::Float(parse(cells[3]))),
                    ("mean_ms", PValue::Float(parse(cells[4]))),
                    ("p95_ms", PValue::Float(parse(cells[5]))),
                    ("max_ms", PValue::Float(parse(cells[6]))),
                ]));
            }
        }
        Err(format!("XCII.730 table row not found: {label}"))
    };
    let x730_native_verify = md_table_row("native checker CLI `verify` subprocess")?;
    let x730_existing_find = md_table_row("existing `find_certificate` in process")?;
    let x730_existing_reconstruction =
        md_table_row("existing exact reconstruction check in process")?;
    let x730_canonical_bytes = req_int(
        r"canonical certificate \(([0-9,]+) B; payload ([0-9,]+) B\)",
        &m730,
        "xcii730 canonical cert bytes",
    )?;
    let x730_payload_bytes = req_int(
        r"canonical certificate \([0-9,]+ B; payload ([0-9,]+) B\)",
        &m730,
        "xcii730 payload bytes",
    )?;
    let x730_ring_term_bytes = req_int(
        r"rendered ring term \(([0-9,]+) B\)",
        &m730,
        "xcii730 rendered term bytes",
    )?;

    // --- XCII.731 ---
    let m731 = get_text("research/receipts/xcii731-concrete-counterexample-failure-memory.md");
    let x731_det_min = req_float(
        r"in \*\*([0-9.]+)–[0-9.]+ ms median\*\*",
        &m731,
        "xcii731 detection min",
    )?;
    let x731_det_max = req_float(
        r"in \*\*[0-9.]+–([0-9.]+) ms median\*\*",
        &m731,
        "xcii731 detection max",
    )?;
    let x731_total_min = req_float(
        r"minimisation raises total to ([0-9.]+)–[0-9.]+ ms median",
        &m731,
        "xcii731 total min",
    )?;
    let x731_total_max = req_float(
        r"minimisation raises total to [0-9.]+–([0-9.]+) ms median",
        &m731,
        "xcii731 total max",
    )?;
    let x731_repeats = req_int(r"\((\d+) in-process", &m731, "xcii731 repeats")?;
    let x731_correct_cases = req_int(r"routine \((\d+) cases,", &m731, "xcii731 cases")?;
    let x731_correct_median = req_float(
        r"routine \(\d+ cases, ([0-9.]+) ms median\)",
        &m731,
        "xcii731 correct median",
    )?;
    let x731 = obj(vec![
        (
            "reject_detection_median_ms_min",
            PValue::Float(x731_det_min),
        ),
        (
            "reject_detection_median_ms_max",
            PValue::Float(x731_det_max),
        ),
        ("reject_total_median_ms_min", PValue::Float(x731_total_min)),
        ("reject_total_median_ms_max", PValue::Float(x731_total_max)),
        ("repeat_runs", PValue::Int(x731_repeats)),
        ("correct_cases", PValue::Int(x731_correct_cases)),
        ("correct_median_ms", PValue::Float(x731_correct_median)),
    ]);

    // --- XCII.732 ---
    let x732 = get_json("research/receipts/xcii732-sealed-safe-acceleration-firing-control.json")?;

    // --- XCII.733 ---
    let x733 = get_json("research/receipts/xcii733-sparse-linear-benchmark.json")?;
    let mut x733_systems: Vec<(String, PValue)> = Vec::new();
    for system in get(&x733, "systems")?
        .as_arr()
        .ok_or_else(|| "systems not list".to_string())?
    {
        let system_path = system.get_str("system").unwrap_or("");
        let name = Path::new(system_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let mut results: Vec<(String, PValue)> = Vec::new();
        for row in get_path(system, &["in_process_bench", "results"], "xcii733 results")?
            .as_arr()
            .unwrap_or(&[])
        {
            if let Some(algorithm) = row.get_str("algorithm") {
                if !results.iter().any(|(n, _)| n == algorithm) {
                    results.push((algorithm.to_string(), row.clone()));
                }
            }
        }
        x733_systems.push((
            name,
            obj(vec![
                ("rows", get(system, "rows")?.clone()),
                ("cols", get(system, "cols")?.clone()),
                ("nnz", get(system, "nnz")?.clone()),
                ("results", PValue::Obj(results)),
                ("isolated", get(system, "isolated_cli_solve")?.clone()),
                (
                    "honest_nulls",
                    system
                        .get("honest_nulls")
                        .cloned()
                        .unwrap_or(PValue::Arr(vec![])),
                ),
            ]),
        ));
    }

    // --- XCII.734 ---
    let x734 = get_json("research/receipts/xcii734-incremental-dsfb-benchmark.json")?;
    let mut x734_systems: Vec<(String, PValue)> = Vec::new();
    for system in get(&x734, "systems")?
        .as_arr()
        .ok_or_else(|| "systems not list".to_string())?
    {
        let system_path = system.get_str("system").unwrap_or("");
        let name = Path::new(system_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let bench = get(system, "in_process_bench")?;
        let accepted_len = system
            .get("accepted")
            .and_then(PValue::as_arr)
            .map(|a| a.len() as i64)
            .unwrap_or(0);
        x734_systems.push((
            name,
            obj(vec![
                ("rows", get(system, "base_rows")?.clone()),
                ("accepted_count", PValue::Int(accepted_len)),
                (
                    "rejected_irrelevant",
                    get(system, "rejected_irrelevant")?.clone(),
                ),
                ("cols", get(system, "cols")?.clone()),
                ("steps", get(system, "steps")?.clone()),
                (
                    "incremental_ms",
                    get_path(bench, &["incremental", "ms", "median"], "x734 incremental")?,
                ),
                (
                    "full_ms",
                    get_path(bench, &["full_recompute", "ms", "median"], "x734 full")?,
                ),
                ("speedup_median", get(bench, "speedup_median")?.clone()),
                (
                    "ops_reduction_factor",
                    get(bench, "ops_reduction_factor")?.clone(),
                ),
                ("iterations", get(bench, "iterations")?.clone()),
                ("warmup", get(bench, "warmup")?.clone()),
                (
                    "isolated_rss_kb",
                    get(system, "isolated_cli_peak_rss_kb")?.clone(),
                ),
                (
                    "certificate_digests_equal",
                    get(bench, "certificate_digests_equal")?.clone(),
                ),
            ]),
        ));
    }

    // --- XCII.735 ---
    let p735 = get_json("research/receipts/xcii735-sealed-performance-gate-report.json")?;
    let f735 = get(&p735, "fields")?;
    let cold735 = get_path(
        f735,
        &["cold_and_warm_benchmarks_reported", "evidence", "cold"],
        "x735 cold",
    )?;
    let warm735 = get_path(
        f735,
        &["cold_and_warm_benchmarks_reported", "evidence", "warm"],
        "x735 warm",
    )?;
    let peak735 = get_path(f735, &["peak_memory_measured", "evidence"], "x735 peak")?;
    let stat735 = get_path(
        f735,
        &["improvement_statistically_supported", "evidence"],
        "x735 stat",
    )?;
    let x735_cold_optimized_s = get_path(&cold735, &["optimized", "elapsed_s"], "x735 cold opt s")?;
    let x735_cold_baseline_s = get_path(&cold735, &["baseline", "elapsed_s"], "x735 cold base s")?;
    let x735_cold_optimized_rss =
        get_path(&cold735, &["optimized", "peak_rss_kb"], "x735 cold opt rss")?;
    let x735_cold_baseline_rss =
        get_path(&cold735, &["baseline", "peak_rss_kb"], "x735 cold base rss")?;
    let x735_warm_optimized_ms =
        get_path(&warm735, &["incremental", "ms", "median"], "x735 warm opt")?;
    let x735_warm_baseline_ms = get_path(
        &warm735,
        &["full_recompute", "ms", "median"],
        "x735 warm base",
    )?;
    let x735_warm_speedup = get(&warm735, "speedup_median")?.clone();
    let x735_warm_ops_reduction = get(&warm735, "ops_reduction_factor")?.clone();
    let x735_warm_warmup = get(&warm735, "warmup")?.clone();
    let x735_warm_iterations = get(&warm735, "iterations")?.clone();
    let x735_warm_process_rss = get(&warm735, "process_peak_rss_kb")?.clone();
    let x735_max_peak_rss = get(&peak735, "max_kb")?.clone();
    let x735_paired_samples = get(&stat735, "samples")?.clone();
    let x735_paired_median_speedup = get(&stat735, "median_speedup")?.clone();
    let x735_paired_median_optimized = get(&stat735, "median_optimized_ms")?.clone();
    let x735_paired_median_baseline = get(&stat735, "median_baseline_ms")?.clone();
    let x735_paired_min_speedup = get(&stat735, "min_speedup")?.clone();
    let x735_paired_max_speedup = get(&stat735, "max_speedup")?.clone();
    let x735_sign_test_p = get(&stat735, "sign_test_two_sided_p")?.clone();
    let x735_positive_pairs = get(&stat735, "positive_pairs")?.clone();
    let x735_negative_pairs = get(&stat735, "negative_pairs")?.clone();
    let x735_ties = get(&stat735, "ties")?.clone();
    let x735_ops_opt = get(&stat735, "ops_total_terms_optimized")?.clone();
    let x735_ops_base = get(&stat735, "ops_total_terms_baseline")?.clone();
    let x735_ops_reduction = get(&stat735, "ops_reduction_factor")?.clone();
    let x735_samples_opt = get_path(
        &p735,
        &["benchmarks", "samples", "optimized"],
        "x735 samples opt",
    )?
    .as_arr()
    .map(|a| a.len() as i64)
    .unwrap_or(0);
    let x735_samples_base = get_path(
        &p735,
        &["benchmarks", "samples", "baseline"],
        "x735 samples base",
    )?
    .as_arr()
    .map(|a| a.len() as i64)
    .unwrap_or(0);
    let x735_gate_ok = get(&p735, "ok")?.clone();
    let x735_gate_passed = get_path(&p735, &["decision", "passed"], "x735 passed")?
        .as_arr()
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let x735_gate_no_claim = get_path(&p735, &["decision", "no_claim"], "x735 no_claim")?
        .as_arr()
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let x735_gate_failed = get_path(&p735, &["decision", "failed"], "x735 failed")?
        .as_arr()
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let exposure_log_lines = crate::tools::gov_util::splitlines_py(&get_text(
        "research/axis-a/proof-consultations.jsonl",
    ))
    .len() as i64;

    let mut metrics: Vec<PValue> = Vec::new();

    // ===== 1. Kernel startup =====
    let t = get(&targets, "kernel_startup")?.clone();
    let obs_startup = vec![
        make_observation(
            ObsArgs {
                id: "xcii721_dev_vs_xcii722_sealed_clean_arm_parent_init",
                description: "Development width-4 environment startup vs sealed-clean ARM parent init".to_string(),
                workload_class: "different_workload_component",
                scope: "cold",
                qualifier: "XCII.721 dev-corpus width-4 ARM capture includes the development target-family Mont_help helper replay; sealed-clean parent init is allowlisted foundational kernel+prelude initialization only; component-wise, not like-for-like".to_string(),
                like_for_like: false,
                baseline: Some(point(x721_env.clone(), "s", PValue::Int(1), "research/receipts/xcii721-sealed-check-profile.json#buckets.environment_startup_and_helper_loading", Some("dev-corpus environment startup/helper loading"))),
                current: Some(point(PValue::Float(x722_arm_parent_selftest), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#parent init on arm", Some("sealed-clean ARM parent init (selftest)"))),
                notes: vec!["Receipt XCII.722 explicitly says this comparison is component-wise, not like-for-like, and that the development Mont_help helper replay is excluded by sealed policy.".to_string()],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: None,
            },
            &t,
        ),
        make_observation(
            ObsArgs {
                id: "xcii721_dev_vs_xcii722_sealed_clean_x86_parent_init",
                description: "Development width-4 environment startup vs sealed-clean x86 parent init".to_string(),
                workload_class: "different_workload_component",
                scope: "cold",
                qualifier: "Component-wise non-like-for-like comparison; x86 parent init from XCII.722 ready wall".to_string(),
                like_for_like: false,
                baseline: Some(point(x721_env.clone(), "s", PValue::Int(1), "research/receipts/xcii721-sealed-check-profile.json#buckets.environment_startup_and_helper_loading", None)),
                current: Some(point(PValue::Float(x722_x86_ready), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#sealed-clean x86 parent init", None)),
                notes: vec!["Cross-architecture and cross-workload component comparison; not a matched same-task speedup.".to_string()],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: None,
            },
            &t,
        ),
        make_observation(
            ObsArgs {
                id: "xcii722_single_cold_vs_warm_capture_arm",
                description: "Single arm.bignum_add sealed-clean capture: cold vs warm server (single obligation)".to_string(),
                workload_class: "single_obligation_capture",
                scope: "cold_vs_warm_total",
                qualifier: "Same task/answer/object; one cold capture vs one warm server capture; parent init is still paid once for a single obligation".to_string(),
                like_for_like: true,
                baseline: Some(point(PValue::Float(x722_single_cold), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold", Some("cold single-obligation outer cap"))),
                current: Some(point(PValue::Float(x722_single_warm), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold", Some("warm single-obligation outer cap"))),
                notes: vec![format!("Receipt XCII.722 calls this an honest null for a single obligation: warm is {} s slower; parent init is paid once.", py_float_repr(py_round(x722_single_warm - x722_single_cold, 6)))],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: Some(obj(vec![("honest_null_single_obligation", PValue::Bool(true))])),
            },
            &t,
        ),
        make_observation(
            ObsArgs {
                id: "xcii722_warm_additional_obligation_child_vs_cold_capture",
                description: "Warm second-or-later obligation child wall vs cold single-obligation capture".to_string(),
                workload_class: "amortized_additional_obligation",
                scope: "warm_child",
                qualifier: "Warm child wall excludes the once-per-session parent init; compared to a cold single-obligation capture that includes init. Amortized additional-obligation view, not a single-obligation total.".to_string(),
                like_for_like: false,
                baseline: Some(point(PValue::Float(x722_single_cold), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold", Some("cold arm.bignum_add capture"))),
                current: Some(point(PValue::Float(x722_warm_real), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#warm real obligation child", Some("warm arm.bignum_add child (no parent init)"))),
                notes: vec!["Realized only when one warm parent serves multiple obligations; a single obligation shows the honest null above.".to_string()],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: None,
            },
            &t,
        ),
        make_observation(
            ObsArgs {
                id: "xcii729_timed_library_load_before_after",
                description: "Instrumented native library/proof load before vs after width-generic instantiation".to_string(),
                workload_class: "library_proof_load",
                scope: "cold_load",
                qualifier: "Same scratch instrumentation and committed sources before/after; measures proof-library load, not full process/sealed capture startup".to_string(),
                like_for_like: false,
                baseline: Some(point(get_path(&x729, &["baseline", "timed_load_cap_elapsed_s"], "x729 baseline load")?, "s", PValue::Int(1), "research/receipts/xcii729-width-generic-instantiation.json#baseline.timed_load_cap_elapsed_s", None)),
                current: Some(point(get_path(&x729, &["after", "timed_load_cap_elapsed_s"], "x729 after load")?, "s", PValue::Int(1), "research/receipts/xcii729-width-generic-instantiation.json#after.timed_load_cap_elapsed_s", None)),
                notes: vec!["Supporting proof-library-load measurement; the report counts it as non-like-for-like for kernel startup. Receipt XCII.729 also records total proof time and family proof time speedups in related_measurements.".to_string()],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: Some(obj(vec![("reported_speedup", get_path(&x729, &["speedups", "timed_load_x"], "x729 timed_load_x")?)])),
            },
            &t,
        ),
    ];
    let x722_close = py_float_repr(py_round(x722_single_warm - x722_single_cold, 6));
    let x721_env3 = py_float_repr(py_round(as_f64(&x721_env), 3));
    let x729_family_baseline =
        get_path(&x729, &["baseline", "family_sum_s"], "x729 family baseline")?;
    let x729_family_current = get_path(
        &x729,
        &["after", "generic_family_sum_s"],
        "x729 family current",
    )?;
    let x729_family_speedup = get_path(
        &x729,
        &["speedups", "family_proof_x"],
        "x729 family speedup",
    )?;
    metrics.push(obj(vec![
        ("metric", PValue::str("kernel_startup")),
        ("label", PValue::str("Kernel startup")),
        ("targets", t.clone()),
        ("observations", PValue::Arr(obs_startup)),
        (
            "additional_measurements",
            PValue::Arr(vec![
                obj(vec![
                    ("id", PValue::str("xcii722_warm_trivial_child")),
                    ("description", PValue::str("ARM warm trivial child (fork + FD close + chdir + Dynlink load + exit)")),
                    ("value", PValue::Float(x722_warm_trivial)),
                    ("unit", PValue::str("s")),
                    ("samples", PValue::Int(1)),
                    ("scope", PValue::str("warm_child")),
                    ("source", PValue::str("research/receipts/xcii722-sealed-clean-image-fork-server.md#warm trivial child")),
                    ("status", PValue::str("informational")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii722_warm_decode_child")),
                    ("description", PValue::str("ARM warm decode child (includes define_from_elf + ARM_MK_EXEC_RULE)")),
                    ("value", PValue::Float(x722_warm_decode)),
                    ("unit", PValue::str("s")),
                    ("samples", PValue::Int(1)),
                    ("scope", PValue::str("warm_child")),
                    ("source", PValue::str("research/receipts/xcii722-sealed-clean-image-fork-server.md#warm decode child")),
                    ("status", PValue::str("informational")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii723_parent_init_arm")),
                    ("description", PValue::str("ARM warm server parent init in XCII.723 bounded-batch run")),
                    ("value", PValue::Float(x723_parent_init)),
                    ("unit", PValue::str("s")),
                    ("samples", PValue::Int(1)),
                    ("scope", PValue::str("cold_parent_init")),
                    ("source", PValue::str("research/receipts/xcii723-bounded-parallel-sealed-batch.md#parent init")),
                    ("status", PValue::str("informational")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii729_family_proof")),
                    ("description", PValue::str("MONT_SELECT_MOD/MONT_CORRECTION family proof time before vs after generic instantiation")),
                    ("baseline_s", x729_family_baseline),
                    ("current_s", x729_family_current),
                    ("reported_speedup", x729_family_speedup),
                    ("unit", PValue::str("s")),
                    ("scope", PValue::str("cold_before_after")),
                    ("source", PValue::str("research/receipts/xcii729-width-generic-instantiation.json#baseline/after/speedups")),
                    ("status", PValue::str("informational")),
                ]),
            ]),
        ),
        (
            "blockers",
            PValue::Arr(vec![
                PValue::str(format!("The XCII.721 {x721_env3} s development startup includes development target-family Mont_help/Dev_moduli helper replay that sealed-clean mode refuses by policy; it is not a like-for-like sealed baseline.")),
                PValue::str(format!("Single-obligation warm capture pays parent initialization once and is {x722_close} s slower than cold (honest null for a single obligation); no stretch-target measurement exists.")),
            ]),
        ),
        (
            "unmeasured",
            PValue::Arr(vec![
                PValue::str("No per-module split of sealed-clean parent initialization."),
                PValue::str("No x86 real-obligation warm child measurement equivalent to ARM arm.bignum_add child."),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::str("XCII.722: single-obligation warm vs cold is a null for a single obligation (parent init paid once)."),
                PValue::str("No like-for-like same-task kernel-startup speedup reaches the initial or stretch target; only non-like-for-like component/proof-load/amortized comparisons reach the initial target (see observation rows)."),
            ]),
        ),
    ]));

    // ===== 2. Exact certificate =====
    let t = get(&targets, "exact_certificate")?.clone();
    let mut obs_cert: Vec<PValue> = Vec::new();
    for (system_name, system) in &x733_systems {
        let results = get(system, "results")?;
        let legacy = get(results, "legacy")?;
        for algo in ["auto", "markowitz", "bareiss", "modular", "dense"] {
            let row = get(results, algo)?;
            let legacy_iter = get(legacy, "iterations")?.clone();
            let row_iter = get(row, "iterations")?.clone();
            let is_auto = algo == "auto";
            let description = format!(
                "{system_name} ({}x{}, nnz {}): {algo} vs committed legacy finder",
                disp_value(get(system, "rows")?),
                disp_value(get(system, "cols")?),
                disp_value(get(system, "nnz")?),
            );
            let _ = (legacy_iter, row_iter);
            let mut obs = make_observation(
                ObsArgs {
                    id: &format!("xcii733_{system_name}_{algo}_vs_legacy"),
                    description,
                    workload_class: if matches!(system_name.as_str(), "montmul_n4" | "fold4") { "committed_fixture" } else { "synthetic_stress" },
                    scope: "in_process_median",
                    qualifier: format!("In-process median of {} iteration(s); isolated Rust tool, not HOL/kernel", disp_value(get(row, "iterations")?)),
                    like_for_like: true,
                    baseline: Some(point(
                        get(legacy, "median_ms")?.clone(),
                        "ms",
                        get(legacy, "iterations")?.clone(),
                        "research/receipts/xcii733-sparse-linear-benchmark.json#systems[].in_process_bench.results[legacy].median_ms",
                        Some("legacy_current_path committed finder"),
                    )),
                    current: Some(point(
                        get(row, "median_ms")?.clone(),
                        "ms",
                        get(row, "iterations")?.clone(),
                        &format!("research/receipts/xcii733-sparse-linear-benchmark.json#systems[{system_name}].results[{algo}].median_ms"),
                        Some(&format!("{algo} ({})", disp_value(get(row, "solver")?))),
                    )),
                    notes: vec!["Same committed fixture and in-process harness; legacy isolated RSS is explicitly null.".to_string()],
                    status_override: None,
                    derived_ratio: None,
                    derived_reduction: None,
                    extra: None,
                },
                &t,
            );
            obs.set(
                "extra",
                obj(vec![
                    ("solver", get(row, "solver")?.clone()),
                    ("eliminations", get(row, "eliminations")?.clone()),
                    ("fill_ins", get(row, "fill_ins")?.clone()),
                    ("primes", get(row, "primes")?.clone()),
                    (
                        "markowitz_estimate",
                        get(row, "markowitz_estimate")?.clone(),
                    ),
                    ("verified", get(row, "verified")?.clone()),
                    ("is_primary_auto", PValue::Bool(is_auto)),
                ]),
            );
            obs_cert.push(obs);
        }
    }
    obs_cert.push(make_observation(
        ObsArgs {
            id: "xcii730_native_verify_vs_existing_find",
            description: "Native certificate checker CLI verify vs existing find_certificate search (same committed fixture)".to_string(),
            workload_class: "checker_vs_search",
            scope: "mixed_in_process_and_subprocess",
            qualifier: "Native verify is a CLI subprocess that skips search; existing find_certificate performs the search in process. Not like-for-like.".to_string(),
            like_for_like: false,
            baseline: Some(point(
                get(&x730_existing_find, "median_ms")?.clone(),
                "ms",
                get(&x730_existing_find, "n")?.clone(),
                "research/receipts/xcii730-native-arith-certificate-check.md#existing find_certificate in process median",
                Some("existing find_certificate in process"),
            )),
            current: Some(point(
                get(&x730_native_verify, "median_ms")?.clone(),
                "ms",
                get(&x730_native_verify, "n")?.clone(),
                "research/receipts/xcii730-native-arith-certificate-check.md#native checker CLI verify median",
                Some("native checker CLI verify subprocess"),
            )),
            notes: vec![
                "Compared operation differs: verify checks a supplied certificate; find_certificate searches for one.".to_string(),
                format!("Certificate size cost: canonical {} B (payload {} B) vs rendered ring term {} B.", x730_canonical_bytes, x730_payload_bytes, x730_ring_term_bytes),
            ],
            status_override: None,
            derived_ratio: None,
            derived_reduction: None,
            extra: Some(obj(vec![
                ("existing_find_p95_ms", get(&x730_existing_find, "p95_ms")?.clone()),
                ("native_verify_p95_ms", get(&x730_native_verify, "p95_ms")?.clone()),
            ])),
        },
        &t,
    ));
    obs_cert.push(make_observation(
        ObsArgs {
            id: "xcii730_native_verify_vs_existing_reconstruction_check",
            description: "Native checker CLI verify vs existing exact reconstruction check (same committed fixture)".to_string(),
            workload_class: "checker_vs_checker",
            scope: "mixed_in_process_and_subprocess",
            qualifier: "Native verify includes CLI process launch; existing reconstruction check is in process. Different process scope, so not like-for-like.".to_string(),
            like_for_like: false,
            baseline: Some(point(
                get(&x730_existing_reconstruction, "median_ms")?.clone(),
                "ms",
                get(&x730_existing_reconstruction, "n")?.clone(),
                "research/receipts/xcii730-native-arith-certificate-check.md#existing exact reconstruction check in process median",
                Some("existing exact reconstruction check in process"),
            )),
            current: Some(point(
                get(&x730_native_verify, "median_ms")?.clone(),
                "ms",
                get(&x730_native_verify, "n")?.clone(),
                "research/receipts/xcii730-native-arith-certificate-check.md#native checker CLI verify median",
                Some("native checker CLI verify subprocess"),
            )),
            notes: vec!["No like-for-like process-matched checker speedup is measured; the CLI verify is slower than the in-process reconstruction check at this scope.".to_string()],
            status_override: None,
            derived_ratio: None,
            derived_reduction: None,
            extra: None,
        },
        &t,
    ));
    let mut isolated_values: Vec<(String, PValue)> = Vec::new();
    for (system_name, system) in &x733_systems {
        let isolated = get(system, "isolated")?;
        let mut algos: Vec<(String, PValue)> = Vec::new();
        for algo in ["auto", "markowitz", "bareiss", "modular", "dense", "legacy"] {
            let value = isolated
                .get(algo)
                .and_then(|v| v.get("peak_rss_kb"))
                .cloned()
                .unwrap_or(PValue::Null);
            algos.push((algo.to_string(), value));
        }
        isolated_values.push((system_name.clone(), PValue::Obj(algos)));
    }
    metrics.push(obj(vec![
        ("metric", PValue::str("exact_certificate")),
        ("label", PValue::str("Exact certificate")),
        ("targets", t.clone()),
        ("observations", PValue::Arr(obs_cert)),
        (
            "additional_measurements",
            PValue::Arr(vec![
                obj(vec![
                    ("id", PValue::str("xcii733_isolated_rss_by_solver")),
                    ("description", PValue::str("Isolated CLI peak RSS per solver and fixture (VmHWM, includes process start/parsing)")),
                    ("unit", PValue::str("KiB")),
                    ("values", PValue::Obj(isolated_values)),
                    ("source", PValue::str("research/receipts/xcii733-sparse-linear-benchmark.json#systems[].isolated_cli_solve")),
                    ("status", PValue::str("informational")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii730_certificate_size")),
                    ("description", PValue::str("Canonical certificate size vs rendered ring term")),
                    ("canonical_certificate_bytes", PValue::Int(x730_canonical_bytes)),
                    ("payload_bytes", PValue::Int(x730_payload_bytes)),
                    ("rendered_ring_term_bytes", PValue::Int(x730_ring_term_bytes)),
                    ("source", PValue::str("research/receipts/xcii730-native-arith-certificate-check.md#certificate size")),
                    ("status", PValue::str("informational")),
                ]),
            ]),
        ),
        (
            "blockers",
            PValue::Arr(vec![
                PValue::str("Stretch target is not reached on the committed fixtures for the adaptive auto path or for Markowitz (see observation rows): both remain at `achieved_initial`."),
                PValue::str("No like-for-like native checker vs in-process reconstruction speedup is shown at mixed scope (see observation row)."),
                PValue::str("All XCII.730/733 timings are isolated Rust tool measurements, not HOL/kernel proof time."),
            ]),
        ),
        (
            "unmeasured",
            PValue::Arr(vec![
                PValue::str("Legacy finder isolated peak RSS is explicitly null (in-process only)."),
                PValue::str("Dixon p-adic, Wiedemann/block Wiedemann, LinBox/FLINT/GMP/M4RI are not implemented/benchmarked here."),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::str("Legacy isolated RSS is null in XCII.733; no memory comparison against legacy is claimed."),
                PValue::str("Synthetic stress systems use fewer iterations than the committed fixtures (see sample column); their speedups are scoped accordingly."),
            ]),
        ),
    ]));

    // ===== 3. Relationship discovery =====
    let t = get(&targets, "relationship_discovery")?.clone();
    let mut obs_disc: Vec<PValue> = Vec::new();
    for (system_name, system) in &x734_systems {
        let description = format!(
            "{system_name} ({}x{}, {} step(s)): incremental DSFB vs prototype full_recompute baseline",
            disp_value(get(system, "rows")?),
            disp_value(get(system, "cols")?),
            disp_value(get(system, "steps")?),
        );
        let mut notes = vec![format!(
            "Operation-count reduction factor {}x; certificate digests equal = {}.",
            disp_value(get(system, "ops_reduction_factor")?),
            if truthy(get(system, "certificate_digests_equal")?) {
                "true"
            } else {
                "false"
            }
        )];
        let _ = &mut notes;
        obs_disc.push(make_observation(
            ObsArgs {
                id: &format!("xcii734_{system_name}_incremental_vs_full_recompute"),
                description,
                workload_class: "committed_logical_fixture",
                scope: "in_process_median",
                qualifier: format!(
                    "In-process median of {} iteration(s), warmup {}; baseline is the prototype's own full_recompute mode, not a historical solver",
                    disp_value(get(system, "iterations")?),
                    disp_value(get(system, "warmup")?),
                ),
                like_for_like: true,
                baseline: Some(point(
                    get(system, "full_ms")?.clone(),
                    "ms",
                    get(system, "iterations")?.clone(),
                    "research/receipts/xcii734-incremental-dsfb-benchmark.json#systems[].in_process_bench.full_recompute.ms.median",
                    Some("full_recompute median"),
                )),
                current: Some(point(
                    get(system, "incremental_ms")?.clone(),
                    "ms",
                    get(system, "iterations")?.clone(),
                    "research/receipts/xcii734-incremental-dsfb-benchmark.json#systems[].in_process_bench.incremental.ms.median",
                    Some("incremental median"),
                )),
                notes,
                status_override: None,
                derived_ratio: Some(as_f64(get(system, "speedup_median")?)),
                derived_reduction: None,
                extra: Some(obj(vec![
                    ("accepted_count", get(system, "accepted_count")?.clone()),
                    ("rejected_irrelevant", get(system, "rejected_irrelevant")?.clone()),
                    ("ops_reduction_factor", get(system, "ops_reduction_factor")?.clone()),
                    ("isolated_cli_peak_rss_kb", get(system, "isolated_rss_kb")?.clone()),
                    ("certificate_digests_equal", get(system, "certificate_digests_equal")?.clone()),
                ])),
            },
            &t,
        ));
    }
    obs_disc.push(make_observation(
        ObsArgs {
            id: "xcii735_warm_median_incremental_vs_full_recompute",
            description: "montmul_n4_missing_net_top12: warm bench incremental vs full_recompute (gate report)".to_string(),
            workload_class: "committed_logical_fixture",
            scope: "warm_in_process",
            qualifier: format!(
                "In-process tool bench with warmup {} and {} iterations; baseline is prototype full_recompute mode",
                disp_value(&x735_warm_warmup),
                disp_value(&x735_warm_iterations),
            ),
            like_for_like: true,
            baseline: Some(point(x735_warm_baseline_ms.clone(), "ms", x735_warm_iterations.clone(), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.warm.full_recompute.ms.median", Some("full_recompute warm median"))),
            current: Some(point(x735_warm_optimized_ms.clone(), "ms", x735_warm_iterations.clone(), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.warm.incremental.ms.median", Some("incremental warm median"))),
            notes: vec![format!("Gate reports operation-count reduction {}x and certificate digests equal.", disp_value(&x735_warm_ops_reduction))],
            status_override: None,
            derived_ratio: Some(as_f64(&x735_warm_speedup)),
            derived_reduction: None,
            extra: None,
        },
        &t,
    ));
    obs_disc.push(make_observation(
        ObsArgs {
            id: "xcii735_cold_fresh_process_incremental_vs_full_recompute",
            description: "montmul_n4_missing_net_top12: cold first fresh process per mode".to_string(),
            workload_class: "committed_logical_fixture",
            scope: "cold",
            qualifier: "Cold first fresh process invocation per mode; single cold run per mode in gate evidence".to_string(),
            like_for_like: true,
            baseline: Some(point(x735_cold_baseline_s.clone(), "s", PValue::Int(1), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.cold.baseline.elapsed_s", Some("full_recompute cold"))),
            current: Some(point(x735_cold_optimized_s.clone(), "s", PValue::Int(1), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.cold_and_warm_benchmarks_reported.evidence.cold.optimized.elapsed_s", Some("incremental cold"))),
            notes: vec![format!("Cold single fresh-process measurement; see the {}-pair paired fresh-process statistic below.", disp_value(&x735_paired_samples))],
            status_override: None,
            derived_ratio: None,
            derived_reduction: None,
            extra: None,
        },
        &t,
    ));
    obs_disc.push(make_observation(
        ObsArgs {
            id: "xcii735_paired_fresh_process_median_speedup",
            description: format!("montmul_n4_missing_net_top12: paired fresh-process speedup ({} pairs, exact sign test)", disp_value(&x735_paired_samples)),
            workload_class: "committed_logical_fixture",
            scope: "cold_paired",
            qualifier: format!("{} paired fresh-process runs with deterministic alternating order; median paired speedup with exact two-sided sign test", disp_value(&x735_paired_samples)),
            like_for_like: true,
            baseline: Some(point(x735_paired_median_baseline.clone(), "ms", x735_paired_samples.clone(), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.improvement_statistically_supported.evidence.median_baseline_ms", Some("paired baseline median"))),
            current: Some(point(x735_paired_median_optimized.clone(), "ms", x735_paired_samples.clone(), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.improvement_statistically_supported.evidence.median_optimized_ms", Some("paired optimized median"))),
            notes: vec![format!(
                "Paired median speedup {}x (ratio of paired medians is not necessarily the reported paired statistic); min {}x, max {}x; positive {}, negative {}, ties {}; sign-test p={}; ops reduction {}x.",
                disp_value(&x735_paired_median_speedup), disp_value(&x735_paired_min_speedup), disp_value(&x735_paired_max_speedup),
                disp_value(&x735_positive_pairs), disp_value(&x735_negative_pairs), disp_value(&x735_ties),
                disp_value(&x735_sign_test_p), disp_value(&x735_ops_reduction)
            )],
            status_override: None,
            derived_ratio: Some(as_f64(&x735_paired_median_speedup)),
            derived_reduction: None,
            extra: Some(obj(vec![("sign_test_two_sided_p", x735_sign_test_p.clone())])),
        },
        &t,
    ));
    let objects_len = get(&x724, "objects")?
        .as_arr()
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let cached_obligations = get_path(
        &x725,
        &["graph", "cached_obligations_and_lemmas"],
        "x725 cached",
    )?;
    metrics.push(obj(vec![
        ("metric", PValue::str("relationship_discovery")),
        ("label", PValue::str("Relationship discovery")),
        ("targets", t.clone()),
        ("observations", PValue::Arr(obs_disc)),
        (
            "additional_measurements",
            PValue::Arr(vec![
                obj(vec![
                    ("id", PValue::str("xcii724_instruction_sim_cache")),
                    ("description", PValue::Str(format!("Instruction-effect and unchanged-prefix simulation cache hit/reuse rates (isolated decoder/effect model, {objects_len} real committed objects)"))),
                    ("effect_hit_rate_total", get_path(&x724, &["totals", "rates", "effect_hit_rate"], "x724 effect hit")?),
                    ("prefix_step_reuse_rate_pass2", get_path(x724_pass2, &["rates", "prefix_step_reuse_rate"], "x724 pass2 reuse")?),
                    ("prefix_routine_hit_rate_total", get_path(&x724, &["totals", "rates", "prefix_routine_hit_rate"], "x724 prefix hit")?),
                    ("equivalence_ok", get(&x724, "equivalence_ok")?.clone()),
                    ("effect_lookups", get_path(&x724, &["totals", "stats", "effect_lookups"], "x724 lookups")?),
                    ("effect_hits", get_path(&x724, &["totals", "stats", "effect_hits"], "x724 hits")?),
                    ("effect_decoder_calls", get_path(&x724, &["totals", "stats", "effect_decoder_calls"], "x724 decoder calls")?),
                    ("source", PValue::str("research/receipts/xcii724-instruction-sim-cache-report.json#totals/passes/equivalence_ok")),
                    ("status", PValue::str("informational_not_wired_to_kernel")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii725_lemma_cache_reuse")),
                    ("description", PValue::Str(format!("Lemma/obligation incremental re-check reuse counts (isolated demo, {} cached obligations+lemmas)", disp_value(&cached_obligations)))),
                    ("reuse_savings", get(&x725, "reuse_savings")?.clone()),
                    ("source", PValue::str("research/receipts/xcii725-lemma-cache-demo-report.json#reuse_savings")),
                    ("status", PValue::str("informational_not_relationship_discovery")),
                ]),
            ]),
        ),
        (
            "blockers",
            PValue::Arr(vec![
                PValue::str("Stretch target is not reached on any measured fixture (see observation rows)."),
                PValue::str("fold4_missing_terminal is below the initial target (see observation row)."),
                PValue::str("Baseline is the prototype's own full_recompute mode, not a historical committed solver; no HOL/kernel discovery timing is measured."),
            ]),
        ),
        (
            "unmeasured",
            PValue::Arr(vec![
                PValue::str("No relationship-discovery measurement on real kernel captures or wider/real systems beyond the three committed logical fixtures."),
                PValue::str("No parallel or cross-task relationship transfer measurement."),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::str("Zero-addition base fixtures are not speed-benchmarked; full_recompute is an internal prototype baseline."),
                PValue::str("XCII.725 lemma-cache reuse is re-checking reuse, not relationship discovery, and is reported separately."),
            ]),
        ),
    ]));

    // ===== 4. Peak memory =====
    let t = get(&targets, "peak_memory")?.clone();
    let mut obs_mem: Vec<PValue> = vec![make_observation(
        ObsArgs {
            id: "xcii735_cold_incremental_vs_full_recompute_rss",
            description: "montmul_n4_missing_net_top12 cold fresh-process peak RSS (VmHWM)".to_string(),
            workload_class: "isolated_tool_cold",
            scope: "cold",
            qualifier: "Per-process VmHWM from fresh cold process per mode; not aggregate tree accounting".to_string(),
            like_for_like: true,
            baseline: Some(point(x735_cold_baseline_rss.clone(), "KiB", PValue::Int(1), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.values.cold_baseline_kb", Some("full_recompute cold peak RSS"))),
            current: Some(point(x735_cold_optimized_rss.clone(), "KiB", PValue::Int(1), "research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.values.cold_optimized_kb", Some("incremental cold peak RSS"))),
            notes: vec![format!("Matched same-fixture cold pair; only reduction found in the measured set, below the initial -{}% target.", fmt_num_g(get(&t, "initial_percent")?))],
            status_override: None,
            derived_ratio: None,
            derived_reduction: None,
            extra: None,
        },
        &t,
    )];
    for (system_name, system) in &x733_systems {
        let isolated = get(system, "isolated")?;
        let dense = get_path(isolated, &["dense", "peak_rss_kb"], "x733 dense rss")?;
        let auto = get_path(isolated, &["auto", "peak_rss_kb"], "x733 auto rss")?;
        let legacy = isolated
            .get("legacy")
            .and_then(|v| v.get("peak_rss_kb"))
            .cloned()
            .unwrap_or(PValue::Null);
        if truthy(&dense) && truthy(&auto) {
            obs_mem.push(make_observation(
                ObsArgs {
                    id: &format!("xcii733_{system_name}_auto_vs_dense_isolated_rss"),
                    description: format!("{system_name}: adaptive auto isolated CLI peak RSS vs internal dense rational baseline"),
                    workload_class: "isolated_tool_solver_variant",
                    scope: "isolated_cli",
                    qualifier: "One isolated solve subprocess per solver (VmHWM includes process start/parsing); baseline is the tool's own dense variant, not legacy".to_string(),
                    like_for_like: true,
                    baseline: Some(point(dense, "KiB", PValue::Int(1), "research/receipts/xcii733-sparse-linear-benchmark.json#systems[].isolated_cli_solve.dense.peak_rss_kb", Some("dense isolated RSS"))),
                    current: Some(point(auto, "KiB", PValue::Int(1), "research/receipts/xcii733-sparse-linear-benchmark.json#systems[].isolated_cli_solve.auto.peak_rss_kb", Some("auto isolated RSS"))),
                    notes: vec![format!("Legacy isolated RSS for this fixture is {} (explicit null in XCII.733).", py_repr_value(&legacy))],
                    status_override: None,
                    derived_ratio: None,
                    derived_reduction: None,
                    extra: None,
                },
                &t,
            ));
        }
    }
    obs_mem.push(make_observation(
        ObsArgs {
            id: "xcii721_dev_profile_vs_xcii729_dev_capture_peak_rss",
            description: "Dev width-4 capture peak process RSS: XCII.721 profiling answer vs XCII.729 real capture".to_string(),
            workload_class: "cross_receipt_dev_capture",
            scope: "cold",
            qualifier: "Different receipt runs/answers/instrumentation; both dev width-4 captures but not a controlled matched pair".to_string(),
            like_for_like: false,
            baseline: Some(point(x721_kernel_rss.clone(), "KiB", PValue::Int(1), "research/receipts/xcii721-sealed-check-profile.json#cap_summaries.kernel.max_process_vmhwm_kb", Some("XCII.721 profiling capture peak RSS"))),
            current: Some(point(PValue::Int(x729_dev_capture_peak_rss_kb), "KiB", PValue::Int(1), "research/receipts/xcii729-width-generic-instantiation.md#peak RSS of the dev-corpus capture", Some("XCII.729 real capture peak RSS"))),
            notes: vec!["Non-like-for-like cross-receipt observation; shown for completeness, not counted as a matched gain.".to_string()],
            status_override: None,
            derived_ratio: None,
            derived_reduction: None,
            extra: None,
        },
        &t,
    ));
    let image_before_value = get_path(
        &x729,
        &["identity", "image_bytes_before"],
        "x729 image before",
    )?;
    let image_before = as_f64(&image_before_value);
    let image_after_value = get_path(
        &x729,
        &["identity", "image_bytes_after"],
        "x729 image after",
    )?;
    let image_after = as_f64(&image_after_value);
    metrics.push(obj(vec![
        ("metric", PValue::str("peak_memory")),
        ("label", PValue::str("Peak memory")),
        ("targets", t.clone()),
        ("observations", PValue::Arr(obs_mem)),
        (
            "additional_measurements",
            PValue::Arr(vec![
                obj(vec![
                    ("id", PValue::str("xcii735_warm_process_peak_rss")),
                    ("description", PValue::str("Warm bench process peak RSS in XCII.735 gate")),
                    ("value", x735_warm_process_rss.clone()),
                    ("unit", PValue::str("KiB")),
                    ("source", PValue::str("research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.values.warm_bench_process_kb")),
                    ("status", PValue::str("informational")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii735_max_peak_rss")),
                    ("description", PValue::str("Maximum peak RSS across XCII.735 gate values")),
                    ("value", x735_max_peak_rss.clone()),
                    ("unit", PValue::str("KiB")),
                    ("source", PValue::str("research/receipts/xcii735-sealed-performance-gate-report.json#fields.peak_memory_measured.evidence.max_kb")),
                    ("status", PValue::str("informational")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii729_image_size_reduction")),
                    ("description", PValue::str("Committed Mont_help image bytes before vs after generic instantiation (artifact size, not peak RSS)")),
                    ("baseline_bytes", get_path(&x729, &["identity", "image_bytes_before"], "x729 image before")?),
                    ("current_bytes", get_path(&x729, &["identity", "image_bytes_after"], "x729 image after")?),
                    ("reduction_percent", PValue::Float(py_round((image_before - image_after) / image_before * 100.0, 6))),
                    ("source", PValue::str("research/receipts/xcii729-width-generic-instantiation.json#identity.image_bytes_before/after")),
                    ("status", PValue::str("informational_artifact_size_not_peak_memory")),
                ]),
            ]),
        ),
        (
            "blockers",
            PValue::Arr(vec![
                PValue::str("No matched measured pair reaches the initial or stretch reduction target (see observation rows for the measured gaps)."),
                PValue::str("Legacy finder isolated RSS is explicitly null in XCII.733; no matched legacy memory reduction is measured."),
                PValue::str("Cross-scope dev/sealed-clean process peaks include different workloads/helper scopes and are not matched reductions."),
            ]),
        ),
        (
            "unmeasured",
            PValue::Arr(vec![
                PValue::str("No aggregate process-tree memory measurement (VmHWM is per process; cap.sh caps one process)."),
                PValue::str("No matched sealed-clean same-task cold/warm peak-memory pair."),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::str("XCII.733 legacy isolated peak RSS is null; nothing is imputed."),
                PValue::str("XCII.729 image byte reduction is artifact size (see additional measurement), not runtime peak memory."),
            ]),
        ),
    ]));

    // ===== 5. End-to-end sealed =====
    let t = get(&targets, "end_to_end_sealed")?.clone();
    let obs_e2e = vec![
        make_observation(
            ObsArgs {
                id: "xcii721_dev_outer_capture_vs_xcii722_sealed_clean_cold_capture",
                description: "XCII.721 dev width-4 outer capture wall vs XCII.722 sealed-clean cold arm.bignum_add capture".to_string(),
                workload_class: "different_workload_component",
                scope: "cold_outer",
                qualifier: "Different task (dev width-4 montmul with Mont_help vs sealed-clean arm.bignum_add), different helper/image scope; component-level cross-scope comparison, not like-for-like".to_string(),
                like_for_like: false,
                baseline: Some(point(PValue::Float(x721_outer_elapsed), "s", PValue::Int(1), "research/receipts/xcii721-sealed-check-profiling.md#outer cap.sh elapsed_s", Some("dev width-4 outer capture"))),
                current: Some(point(PValue::Float(x722_single_cold), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold", Some("sealed-clean cold arm.bignum_add capture"))),
                notes: vec!["Receipt XCII.722 explicitly forbids loading the dev Mont_help helper in sealed-clean mode; the two endpoints are not the same workload.".to_string()],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: None,
            },
            &t,
        ),
        make_observation(
            ObsArgs {
                id: "xcii722_single_obligation_warm_vs_cold_total",
                description: "arm.bignum_add sealed-clean end-to-end capture: warm server vs cold (single obligation)".to_string(),
                workload_class: "single_obligation_capture",
                scope: "cold_vs_warm_total",
                qualifier: "Same task/answer/object; parent init paid once; single obligation".to_string(),
                like_for_like: true,
                baseline: Some(point(PValue::Float(x722_single_cold), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold", Some("cold end-to-end outer cap"))),
                current: Some(point(PValue::Float(x722_single_warm), "s", PValue::Int(1), "research/receipts/xcii722-sealed-clean-image-fork-server.md#single-obligation real capture warm vs cold", Some("warm end-to-end outer cap"))),
                notes: vec![format!("Honest null for a single obligation; warm is {} s slower.", x722_close)],
                status_override: None,
                derived_ratio: None,
                derived_reduction: None,
                extra: Some(obj(vec![("honest_null_single_obligation", PValue::Bool(true))])),
            },
            &t,
        ),
    ];
    let child_walls_sum: f64 = x723_child_walls
        .iter()
        .map(|v| v.as_f64().unwrap_or(0.0))
        .sum();
    metrics.push(obj(vec![
        ("metric", PValue::str("end_to_end_sealed")),
        ("label", PValue::str("End-to-end sealed")),
        ("targets", t.clone()),
        ("observations", PValue::Arr(obs_e2e)),
        (
            "additional_measurements",
            PValue::Arr(vec![
                obj(vec![
                    ("id", PValue::str("xcii722_x86_warm_capture")),
                    ("description", PValue::str("x86 sealed-clean warm capture outer cap (no x86 cold capture in receipt)")),
                    ("value", PValue::Float(x722_x86_warm)),
                    ("unit", PValue::str("s")),
                    ("samples", PValue::Int(1)),
                    ("scope", PValue::str("warm")),
                    ("source", PValue::str("research/receipts/xcii722-sealed-clean-image-fork-server.md#x86 warm outer cap")),
                    ("status", PValue::str("informational_no_baseline")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii727_cold_real_obligations")),
                    ("description", PValue::str("Sealed-clean cold real-obligation captures (single run each, no development baseline in receipt)")),
                    ("points", PValue::Arr(x727_points.clone())),
                    ("unit", PValue::str("s")),
                    ("scope", PValue::str("cold")),
                    ("source", PValue::str("research/receipts/xcii727-sealed-clean-tomont-reclose.md#cold_wall_s")),
                    ("status", PValue::str("informational_no_baseline")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii723_real_two_obligation_batch")),
                    ("description", PValue::Str(format!("Real {}-obligation arm.bignum_add batch: parent init, batch wall and child walls", x723_child_walls.len()))),
                    ("parent_init_s", PValue::Float(x723_parent_init)),
                    ("batch_wall_s", PValue::Float(x723_real_batch_wall)),
                    ("child_walls_s", PValue::Arr(x723_child_walls.clone())),
                    ("sum_child_walls_s", PValue::Float(py_round(child_walls_sum, 6))),
                    ("derived_concurrency_ratio", PValue::Float(py_round(child_walls_sum / x723_real_batch_wall, 6))),
                    ("source", PValue::str("research/receipts/xcii723-bounded-parallel-sealed-batch.md#SEALED_CLEAN_BATCH_RESULT")),
                    ("status", PValue::str("informational_derived_child_overlap")),
                ]),
                obj(vec![
                    ("id", PValue::str("xcii721_dev_capture_stage_breakdown")),
                    ("description", PValue::str("XCII.721 dev capture stages: total tactic, symbolic simulation, final justification, kernel peak RSS")),
                    ("hol_tactic_total_s", get_path(&p721, &["buckets", "hol_tactic_total"], "x721 tactic")?),
                    ("hol_symbolic_simulation_s", get_path(&p721, &["buckets", "hol_symbolic_simulation_instruction_effects"], "x721 sim")?),
                    ("hol_final_justification_s", get_path(&p721, &["buckets", "hol_final_kernel_justification_reconstruction"], "x721 final")?),
                    ("kernel_peak_rss_kb", x721_kernel_rss.clone()),
                    ("tactic_gc_probes", x721_gc_probes.clone()),
                    ("minor_words_delta", x721_minor_delta.clone()),
                    ("major_words_delta", x721_major_delta.clone()),
                    ("source", PValue::str("research/receipts/xcii721-sealed-check-profile.json#buckets/gc_stats")),
                    ("status", PValue::str("informational")),
                ]),
            ]),
        ),
        (
            "blockers",
            PValue::Arr(vec![
                PValue::str("No same-workload like-for-like end-to-end sealed acceleration reaches the initial or stretch target; only the cross-scope component comparison reaches the initial target and it is below stretch (see observation rows)."),
                PValue::str("Matched single-obligation warm vs cold is slower (honest null for a single obligation)."),
                PValue::str("No large-scale sealed end-to-end benchmark exists."),
            ]),
        ),
        (
            "unmeasured",
            PValue::Arr(vec![
                PValue::str("No x86 cold baseline paired with x86 warm capture."),
                PValue::str("No development baseline paired with XCII.727 private tomont cold captures."),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::str("XCII.722 single-obligation warm vs cold is a null for a single obligation."),
                PValue::Str(format!("XCII.723 real {}-obligation batch has no measured serial batch baseline; only child overlap is reported.", x723_child_walls.len())),
            ]),
        ),
    ]));

    // ===== 6. Multi-task throughput =====
    let t = get(&targets, "multi_task_throughput")?.clone();
    let initial_g = fmt_num_g(get(&t, "initial")?);
    let stretch_g = fmt_num_g(get(&t, "stretch")?);
    let serial_wall_py = py_float_repr(x723_serial_wall);
    let parallel_wall_py = py_float_repr(x723_parallel_wall);
    let speedup_py = py_float_repr(x723_speedup);
    let parallel2_py = py_float_repr(x723_parallel2_wall);
    let x723_speedup_head = py_float_repr(x723_speedup);
    let obs_multi = vec![make_observation(
        ObsArgs {
            id: "xcii723_decode_batch_serial_vs_parallel",
            description: format!("{}-job sealed-clean decode/warm-child demo: serial vs bounded parallel batch", x723_job_count),
            workload_class: "decode_warm_child_demo",
            scope: "warm_child_batch",
            qualifier: format!("{} worker budget, max_active {}, {}-job deterministic decode/warm/mutate/scratch/alloc suite; repeated parallel digest identical", x723_max_workers, x723_max_active, x723_job_count),
            like_for_like: true,
            baseline: Some(point(PValue::Float(x723_serial_wall), "s", PValue::Int(1), "research/receipts/xcii723-bounded-parallel-sealed-batch.md#serial_wall_s", Some(&format!("serial {}-job batch", x723_job_count)))),
            current: Some(point(PValue::Float(x723_parallel_wall), "s", PValue::Int(1), "research/receipts/xcii723-bounded-parallel-sealed-batch.md#parallel_wall_s", Some(&format!("parallel {}-job batch", x723_job_count)))),
            notes: vec![
                format!("Reported speedup_serial_over_parallel={speedup_py}x; second parallel repeat wall {parallel2_py} s; max_active={}, interval_overlap={}.", x723_max_active, x723_interval_overlap),
                "Demo children are decode/warm-child jobs, not full kernel obligations.".to_string(),
            ],
            status_override: None,
            derived_ratio: Some(x723_speedup),
            derived_reduction: None,
            extra: Some(obj(vec![
                ("job_count", PValue::Int(x723_job_count)),
                ("max_workers", PValue::Int(x723_max_workers)),
                ("max_active", PValue::Int(x723_max_active)),
                ("interval_overlap", PValue::Int(x723_interval_overlap)),
                ("parallel2_wall_s", PValue::Float(x723_parallel2_wall)),
            ])),
        },
        &t,
    )];
    let _ = (&serial_wall_py, &parallel_wall_py, &x723_speedup_head);
    let gap = py_float_repr(py_round(as_f64(get(&t, "initial")?) - x723_speedup, 6));
    let budget_g = fmt_num_g(&PValue::Float(x723_memory_budget_gb));
    let per_worker_g = fmt_num_g(&PValue::Float(x723_per_worker_gb));
    metrics.push(obj(vec![
        ("metric", PValue::str("multi_task_throughput")),
        ("label", PValue::str("Multi-task throughput")),
        ("targets", t.clone()),
        ("observations", PValue::Arr(obs_multi)),
        (
            "additional_measurements",
            PValue::Arr(vec![obj(vec![
                ("id", PValue::str("xcii723_real_two_obligation_batch_overlap")),
                ("description", PValue::Str(format!("Real {}-obligation arm.bignum_add batch: sum(child walls)/batch wall derived overlap", x723_child_walls.len()))),
                ("child_walls_s", PValue::Arr(x723_child_walls.clone())),
                ("sum_child_walls_s", PValue::Float(py_round(child_walls_sum, 6))),
                ("batch_wall_s", PValue::Float(x723_real_batch_wall)),
                ("derived_overlap_ratio", PValue::Float(py_round(child_walls_sum / x723_real_batch_wall, 6))),
                ("max_workers", PValue::Int(x723_real_batch_max_workers)),
                ("source", PValue::str("research/receipts/xcii723-bounded-parallel-sealed-batch.md#real two-obligation batch demo")),
                ("status", PValue::str("informational_no_serial_batch_baseline")),
            ])]),
        ),
        (
            "blockers",
            PValue::Arr(vec![
                PValue::Str(format!("Initial {initial_g}x target is not reached by the measured {}-job decode demo: {speedup_py}x (gap {gap}x).", x723_job_count)),
                PValue::Str(format!("Stretch {stretch_g}x is not attempted; worker pool is bounded to {} on this host by the stated {budget_g} GiB budget and {per_worker_g} GiB per-worker limit, with hard max {}.", x723_max_workers, x723_hard_max_workers)),
                PValue::Str(format!("No x86 batch throughput timing is measured; real {}-obligation batch has no serial batch baseline.", x723_child_walls.len())),
            ]),
        ),
        (
            "unmeasured",
            PValue::Arr(vec![
                PValue::Str(format!("No full-kernel-obligation parallel throughput benchmark (the {}-job serial/parallel demo uses decode/warm children).", x723_job_count)),
                PValue::Str(format!("No measurement above {} workers or at the {stretch_g}x target scale.", x723_max_workers)),
            ]),
        ),
        (
            "honest_nulls",
            PValue::Arr(vec![
                PValue::Str(format!("Real {}-obligation batch concurrency is only derived from child walls vs batch wall, not a measured serial-vs-parallel ratio.", x723_child_walls.len())),
                PValue::Str(format!("No claim is made that {} workers is a hardware limit; it is the configured memory-budget limit on this host.", x723_max_workers)),
            ]),
        ),
    ]));

    // Summaries.
    for metric in &mut metrics {
        let observations = get(metric, "observations")?
            .as_arr()
            .unwrap_or(&[])
            .to_vec();
        let like: Vec<PValue> = observations
            .iter()
            .filter(|obs| {
                obs.get("scope")
                    .and_then(|s| s.get_bool("like_for_like"))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        let mut class_names: Vec<String> = Vec::new();
        let mut by_class: Vec<(String, Vec<PValue>)> = Vec::new();
        for obs in &observations {
            let class = obs.get_str("workload_class").unwrap_or("").to_string();
            if let Some((_, items)) = by_class.iter_mut().find(|(name, _)| *name == class) {
                items.push(obs.clone());
            } else {
                class_names.push(class.clone());
                by_class.push((class, vec![obs.clone()]));
            }
        }
        let mut status_counts: Vec<(String, PValue)> = Vec::new();
        let mut sorted_ranks: Vec<String> = vec![
            "achieved_initial".to_string(),
            "achieved_stretch".to_string(),
            "blocked".to_string(),
            "gap".to_string(),
            "null".to_string(),
            "unmeasured".to_string(),
        ];
        sorted_ranks.sort();
        for status in sorted_ranks {
            let count = observations
                .iter()
                .filter(|obs| obs.get_str("status") == Some(status.as_str()))
                .count() as i64;
            status_counts.push((status, PValue::Int(count)));
        }
        let mut status_by_class: Vec<(String, PValue)> = by_class
            .iter()
            .map(|(name, items)| (name.clone(), PValue::Str(best_status(items))))
            .collect();
        status_by_class.sort_by(|a, b| a.0.cmp(&b.0));
        let _ = class_names;
        let initial_met_like = like.iter().any(|obs| {
            matches!(
                obs.get_str("status"),
                Some("achieved_initial" | "achieved_stretch")
            )
        });
        let stretch_met_like = like
            .iter()
            .any(|obs| obs.get_str("status") == Some("achieved_stretch"));
        let initial_met_any = observations.iter().any(|obs| {
            matches!(
                obs.get_str("status"),
                Some("achieved_initial" | "achieved_stretch")
            )
        });
        let stretch_met_any = observations
            .iter()
            .any(|obs| obs.get_str("status") == Some("achieved_stretch"));
        let summary = obj(vec![
            ("status_best_like_for_like", PValue::Str(best_status(&like))),
            (
                "status_best_any_scope",
                PValue::Str(best_status(&observations)),
            ),
            ("initial_met_like_for_like", PValue::Bool(initial_met_like)),
            ("stretch_met_like_for_like", PValue::Bool(stretch_met_like)),
            ("initial_met_any_scope", PValue::Bool(initial_met_any)),
            ("stretch_met_any_scope", PValue::Bool(stretch_met_any)),
            ("status_counts", PValue::Obj(status_counts)),
            ("status_by_workload_class", PValue::Obj(status_by_class)),
        ]);
        metric.set("summary", summary);
    }

    // ===== Algorithm / literature baselines =====
    let algorithm_baselines = PValue::Arr(vec![
        obj(vec![
            ("family", PValue::str("Markowitz sparse rational elimination")),
            ("implementation_status", PValue::str("implemented_in_repo_and_measured")),
            ("implementation", PValue::str("tools/sparse_linear_cert.rs")),
            ("measured_evidence", PValue::Arr(vec![
                PValue::str("research/receipts/xcii733-sparse-linear-benchmark.json"),
                PValue::str("research/receipts/xcii733-adaptive-sparse-linear-certificate.md"),
            ])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("Measured against committed legacy finder and internal variants in XCII.733; isolated tool medians, no HOL/kernel claim.")),
        ]),
        obj(vec![
            ("family", PValue::str("Bareiss fraction-free elimination")),
            ("implementation_status", PValue::str("implemented_in_repo_and_measured")),
            ("implementation", PValue::str("tools/sparse_linear_cert.rs")),
            ("measured_evidence", PValue::Arr(vec![
                PValue::str("research/receipts/xcii733-sparse-linear-benchmark.json"),
                PValue::str("research/receipts/xcii733-adaptive-sparse-linear-certificate.md"),
            ])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("Measured in XCII.733; slower than legacy on the committed montmul_n4 fixture and faster than legacy on the synthetic stress fixtures. No external Bareiss library used.")),
        ]),
        obj(vec![
            ("family", PValue::str("Dense exact rational Gaussian elimination (internal naive baseline)")),
            ("implementation_status", PValue::str("implemented_in_repo_and_measured_internal_baseline")),
            ("implementation", PValue::str("tools/sparse_linear_cert.rs")),
            ("measured_evidence", PValue::Arr(vec![PValue::str("research/receipts/xcii733-sparse-linear-benchmark.json")])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("Internal naive baseline, not a historical committed dense implementation (stated in XCII.733).")),
        ]),
        obj(vec![
            ("family", PValue::str("Modular elimination + CRT/rational reconstruction")),
            ("implementation_status", PValue::str("implemented_in_repo_and_measured")),
            ("implementation", PValue::str("tools/sparse_linear_cert.rs")),
            ("measured_evidence", PValue::Arr(vec![
                PValue::str("research/receipts/xcii733-sparse-linear-benchmark.json"),
                PValue::str("research/receipts/xcii733-adaptive-sparse-linear-certificate.md"),
            ])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("Speculative modular path is always checked by exact rational residual verification. Distinct from Dixon p-adic lifting; no p-adic lifting is implemented or benchmarked.")),
        ]),
        obj(vec![
            ("family", PValue::str("Dixon p-adic lifting")),
            ("implementation_status", PValue::str("reference_only_not_implemented_or_measured")),
            ("implementation", PValue::Null),
            ("measured_evidence", PValue::Arr(vec![])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("No implementation, imported code, or measured comparison in this repository; listed only as a literature/algorithm reference.")),
        ]),
        obj(vec![
            ("family", PValue::str("Wiedemann / block Wiedemann black-box linear algebra")),
            ("implementation_status", PValue::str("reference_only_not_implemented_or_measured")),
            ("implementation", PValue::Null),
            ("measured_evidence", PValue::Arr(vec![])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("No implementation, imported code, or measured comparison; listed only as a literature/algorithm reference.")),
        ]),
        obj(vec![
            ("family", PValue::str("LinBox / FLINT / GMP / M4RI")),
            ("implementation_status", PValue::str("reference_only_not_imported_or_benchmarked")),
            ("implementation", PValue::Null),
            ("measured_evidence", PValue::Arr(vec![])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("Not imported, not inspected, and not benchmarked here; no external performance is claimed.")),
        ]),
        obj(vec![
            ("family", PValue::str("Equality saturation / egg")),
            ("implementation_status", PValue::str("reference_only_not_benchmarked_in_this_report")),
            ("implementation", PValue::Null),
            ("measured_evidence", PValue::Arr(vec![])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::str("No e-graph/equality-saturation performance benchmark is included; listed only as a literature reference without external performance claims.")),
        ]),
        obj(vec![
            ("family", PValue::str("Verified computation (exact native/certificate checking)")),
            ("implementation_status", PValue::str("implemented_in_repo_and_measured_internal")),
            ("implementation", PValue::str("tools/native_arith_check.rs; tools/sparse_linear_cert.rs exact residual verifier")),
            ("measured_evidence", PValue::Arr(vec![
                PValue::str("research/receipts/xcii730-native-arith-certificate-check.md"),
                PValue::str("research/receipts/xcii733-sparse-linear-benchmark.json"),
                PValue::str("research/receipts/xcii735-sealed-performance-gate-report.json"),
            ])),
            ("external_code_imported", PValue::Bool(false)),
            ("external_performance_claimed", PValue::Bool(false)),
            ("notes", PValue::Str(format!("Internal exact verification measured (XCII.730 median {} ms per CLI verify; XCII.733 exact replay; XCII.735 independent gate verification). No external verified-computation system imported or benchmarked.", disp_value(get(&x730_native_verify, "median_ms")?)))),
        ]),
    ]);

    // --- XCII.739 lifecycle receipt ---
    let p739 = get_json("research/axis-a/lifecycle-perf-receipt.json")?;
    let mut runs739: Vec<(String, PValue)> = Vec::new();
    for run in get(&p739, "runs")?
        .as_arr()
        .ok_or_else(|| "runs not list".to_string())?
    {
        if let Some(id) = run.get_str("id") {
            runs739.push((id.to_string(), run.clone()));
        }
    }
    let get_run = |id: &str| -> Result<PValue, String> {
        runs739
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, run)| run.clone())
            .ok_or_else(|| format!("missing run {id}"))
    };
    let get_metric_map = |run: &PValue| -> Result<Vec<(String, PValue)>, String> {
        let mut out: Vec<(String, PValue)> = Vec::new();
        for metric in get(run, "metrics")?.as_arr().unwrap_or(&[]) {
            if let Some(name) = metric.get_str("metric") {
                if !out.iter().any(|(n, _)| n == name) {
                    out.push((name.to_string(), metric.clone()));
                }
            }
        }
        Ok(out)
    };
    let run_sparse = get_run("fold4_sparse_linear_cert")?;
    let run_inc = get_run("fold4_missing_terminal_incremental_dsfb")?;
    let run_x721_reuse = get_run("xcii721_sealed_check_profile_reuse")?;
    let sparse739 = get_metric_map(&run_sparse)?;
    let incremental739 = get_metric_map(&run_inc)?;
    let find_metric = |map: &[(String, PValue)], key: &str| -> Result<PValue, String> {
        map.iter()
            .find(|(name, _)| name == key)
            .map(|(_, v)| v.clone())
            .ok_or_else(|| format!("missing metric {key}"))
    };
    let count_stage_status = |run: &PValue, status: &str| -> Result<i64, String> {
        Ok(get(run, "stages")?
            .as_arr()
            .unwrap_or(&[])
            .iter()
            .filter(|stage| stage.get_str("status") == Some(status))
            .count() as i64)
    };
    let x739 = obj(vec![
        (
            "sparse_measured_stages",
            PValue::Int(count_stage_status(&run_sparse, "measured")?),
        ),
        (
            "incremental_measured_stages",
            PValue::Int(count_stage_status(&run_inc, "measured")?),
        ),
        (
            "xcii721_partial_stages",
            PValue::Int(count_stage_status(&run_x721_reuse, "partial")?),
        ),
        (
            "matrix_density_fold4",
            get(&find_metric(&sparse739, "matrix_density")?, "value")?.clone(),
        ),
        (
            "fill_ins_fold4",
            get(&find_metric(&sparse739, "fill_ins")?, "value")?.clone(),
        ),
        (
            "certificate_coefficient_bit_length_max",
            get(
                &find_metric(&sparse739, "certificate_coefficient_bit_length_max")?,
                "value",
            )?
            .clone(),
        ),
        (
            "certificate_bytes",
            get(&find_metric(&sparse739, "certificate_bytes")?, "value")?.clone(),
        ),
        (
            "incremental_ops_total_terms",
            get(&find_metric(&incremental739, "ops_total_terms")?, "value")?.clone(),
        ),
        (
            "cache_misses_status",
            get(&find_metric(&sparse739, "cache_misses")?, "status")?.clone(),
        ),
        (
            "tool_availability_recorded",
            PValue::Int(
                get(&p739, "tool_availability")?
                    .as_arr()
                    .map(|a| a.len() as i64)
                    .unwrap_or(0),
            ),
        ),
    ]);

    let related_measurements = PValue::Arr(vec![
        obj(vec![
            ("id", PValue::str("xcii724_instruction_effect_cache")),
            ("receipt", PValue::str("XCII.724")),
            ("summary", PValue::Str(format!("instruction-effect hit rate and unchanged-prefix reuse on {objects_len} real committed objects"))),
            ("values", obj(vec![
                ("effect_hit_rate_total", get_path(&x724, &["totals", "rates", "effect_hit_rate"], "x724 effect hit")?),
                ("prefix_routine_hit_rate_total", get_path(&x724, &["totals", "rates", "prefix_routine_hit_rate"], "x724 prefix hit")?),
                ("prefix_step_reuse_rate_total", get_path(&x724, &["totals", "rates", "prefix_step_reuse_rate"], "x724 prefix step")?),
                ("pass2_prefix_step_reuse_rate", get_path(x724_pass2, &["rates", "prefix_step_reuse_rate"], "x724 pass2")?),
                ("effect_lookups", get_path(&x724, &["totals", "stats", "effect_lookups"], "x724 lookups")?),
                ("effect_hits", get_path(&x724, &["totals", "stats", "effect_hits"], "x724 hits")?),
                ("effect_decoder_calls", get_path(&x724, &["totals", "stats", "effect_decoder_calls"], "x724 decoder")?),
                ("equivalence_ok", get(&x724, "equivalence_ok")?.clone()),
            ])),
            ("source", PValue::str("research/receipts/xcii724-instruction-sim-cache-report.json")),
            ("scope", PValue::str("isolated cache layer; not wired into kernel replay")),
        ]),
        obj(vec![
            ("id", PValue::str("xcii725_lemma_cache")),
            ("receipt", PValue::str("XCII.725")),
            ("summary", PValue::str("isolated lemma/obligation re-check reuse and incremental affected counts")),
            ("values", get(&x725, "reuse_savings")?.clone()),
            ("source", PValue::str("research/receipts/xcii725-lemma-cache-demo-report.json")),
            ("scope", PValue::str("isolated deterministic local re-checker; not relationship discovery or kernel proof")),
        ]),
        obj(vec![
            ("id", PValue::str("xcii729_width_generic")),
            ("receipt", PValue::str("XCII.729")),
            ("summary", PValue::str("width-generic instantiation proof-cost and timed-load speedups")),
            ("values", obj(vec![
                ("family_proof_x", get_path(&x729, &["speedups", "family_proof_x"], "x729 family proof_x")?),
                ("total_proof_x", get_path(&x729, &["speedups", "total_proof_x"], "x729 total proof_x")?),
                ("timed_load_x", get_path(&x729, &["speedups", "timed_load_x"], "x729 timed load_x")?),
                ("family_before_s", get_path(&x729, &["baseline", "family_sum_s"], "x729 family before")?),
                ("family_after_s", get_path(&x729, &["after", "generic_family_sum_s"], "x729 family after")?),
                ("total_before_s", get_path(&x729, &["baseline", "proof_time_sum_s"], "x729 total before")?),
                ("total_after_s", get_path(&x729, &["after", "proof_time_sum_s"], "x729 total after")?),
                ("load_before_s", get_path(&x729, &["baseline", "timed_load_cap_elapsed_s"], "x729 load before")?),
                ("load_after_s", get_path(&x729, &["after", "timed_load_cap_elapsed_s"], "x729 load after")?),
            ])),
            ("source", PValue::str("research/receipts/xcii729-width-generic-instantiation.json")),
            ("scope", PValue::str("before/after proof-library instrumentation, not full sealed capture startup")),
        ]),
        obj(vec![
            ("id", PValue::str("xcii731_counterexample_search")),
            ("receipt", PValue::str("XCII.731")),
            ("summary", PValue::str("pre-kernel concrete counterexample detection/search timing")),
            ("values", x731.clone()),
            ("source", PValue::str("research/receipts/xcii731-concrete-counterexample-failure-memory.md")),
            ("scope", PValue::str("ARM64 subset concrete model, bounded search; not a kernel speedup claim")),
        ]),
        obj(vec![
            ("id", PValue::str("xcii732_firing_control")),
            ("receipt", PValue::str("XCII.732")),
            ("summary", PValue::str("cached vs uncached firing control identical verdict rows")),
            ("values", get(&x732, "summary")?.clone()),
            ("source", PValue::str("research/receipts/xcii732-sealed-safe-acceleration-firing-control.json")),
            ("scope", PValue::str("equivalence control, not performance speedup")),
        ]),
        obj(vec![
            ("id", PValue::str("xcii739_lifecycle_instrumentation")),
            ("receipt", PValue::str("XCII.739")),
            ("summary", PValue::str("stage-level lifecycle performance receipt: XCII.721 profile reuse plus two measured standalone-tool probe runs with allocation counts, matrix density, elimination fill-in, exact coefficient bit lengths, certificate sizes and honest tool-availability/cache-miss unmeasured labels")),
            ("values", x739),
            ("source", PValue::str("research/axis-a/lifecycle-perf-receipt.json")),
            ("scope", PValue::str("isolated standalone-tool instrumentation (sparse_linear_cert + incremental_dsfb on committed fixtures) and reused XCII.721 profile; not HOL/kernel timing")),
        ]),
        obj(vec![
            ("id", PValue::str("xcii735_gate_statistics")),
            ("receipt", PValue::str("XCII.735")),
            ("summary", PValue::Str(format!("gate {}-field result and paired improvement statistics", get(&p735, "fields")?.as_obj().map(|o| o.len()).unwrap_or(0)))),
            ("values", obj(vec![
                ("gate_ok", x735_gate_ok.clone()),
                ("gate_passed", PValue::Int(x735_gate_passed)),
                ("gate_no_claim", PValue::Int(x735_gate_no_claim)),
                ("gate_failed", PValue::Int(x735_gate_failed)),
                ("paired_samples", x735_paired_samples.clone()),
                ("paired_median_speedup", x735_paired_median_speedup.clone()),
                ("paired_min_speedup", x735_paired_min_speedup.clone()),
                ("paired_max_speedup", x735_paired_max_speedup.clone()),
                ("sign_test_p", x735_sign_test_p.clone()),
                ("ops_terms_optimized", x735_ops_opt.clone()),
                ("ops_terms_baseline", x735_ops_base.clone()),
                ("ops_reduction_factor", x735_ops_reduction.clone()),
            ])),
            ("source", PValue::str("research/receipts/xcii735-sealed-performance-gate-report.json")),
            ("scope", PValue::str("isolated incremental-DSFB tool on committed logical fixture")),
        ]),
    ]);

    let document = obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str("T11.116.17")),
        ("receipt", PValue::str("XCII.736")),
        ("generated_by", PValue::str("tools/performance_ambitions_report.py")),
        (
            "definitions",
            obj(vec![
                ("speedup", PValue::str("baseline_measurement / current_measurement (higher is better)")),
                ("memory_reduction_fraction", PValue::str("(baseline - current) / baseline (higher is better)")),
                ("like_for_like", PValue::str("same workload, same measurement scope and same component; non-like-for-like comparisons are reported with explicit scope qualifiers and do not establish a matched target")),
                (
                    "status",
                    PValue::Arr(vec![
                        PValue::str("achieved_stretch"),
                        PValue::str("achieved_initial"),
                        PValue::str("gap"),
                        PValue::str("null"),
                        PValue::str("unmeasured"),
                        PValue::str("blocked"),
                    ]),
                ),
            ]),
        ),
        (
            "targets_source",
            obj(vec![
                ("path", PValue::str("TODO.md")),
                ("task", PValue::str("T11.116.17")),
                ("sha256", PValue::Str(sha256_bytes(todo_text.as_bytes()))),
                ("targets", targets.clone()),
            ]),
        ),
        ("provenance", PValue::Arr(provenance)),
        ("metrics", PValue::Arr(metrics)),
        ("algorithm_and_literature_baselines", algorithm_baselines),
        ("related_measurements", related_measurements),
        (
            "limits",
            PValue::Arr(vec![
                PValue::str("Aggregates existing committed measurements only; no new performance run was executed and no unmeasured number is imputed."),
                PValue::str("Isolated Rust/Python/tool timings are not HOL Light or kernel timings; no HOL/kernel speedup is claimed."),
                PValue::str("Non-like-for-like cross-scope comparisons (different task, helper set, process scope or receipt run) are labelled and do not establish matched targets."),
                PValue::str("Internal prototype baselines (full_recompute, dense rational, own fixed vectors) are not historical committed solvers or external libraries."),
                PValue::str("No external code (LinBox/FLINT/GMP/M4RI/egg, Wiedemann, Dixon p-adic, etc.) was imported, inspected or benchmarked; no external performance is claimed."),
                PValue::str("Peak memory values are per-process VmHWM where stated, not aggregate tree memory; cap.sh remains the process-tree safety control."),
                PValue::Str(format!("No coverage, reserve, admission, soundness, trusted-base or G3-closure claim is made; proof exposure log remains {exposure_log_lines} lines.")),
                PValue::str("Bibliographic literature names are references only; no network lookup was performed and no external citation verification is claimed here."),
            ]),
        ),
    ]);
    let markdown = render_markdown(&document);
    let _ = (&t, &targets);
    let _ = (
        &p721,
        &x721_env,
        &x721_kernel_rss,
        &x721_outer_elapsed,
        &x721_gc_probes,
        &x721_minor_delta,
        &x721_major_delta,
    );
    let _ = (x722_arm_ready_p, x722_arm_selftest_placeholder());
    let _ = (
        x724_pass2,
        &x730_native_verify,
        &x730_existing_find,
        &x730_existing_reconstruction,
    );
    let _ = (&x733_systems, &x734_systems);
    Ok((document, markdown))
}

fn x722_arm_selftest_placeholder() {}

fn val<'a>(value: &'a PValue, key: &str) -> &'a PValue {
    static NULL: PValue = PValue::Null;
    value.get(key).unwrap_or(&NULL)
}

fn lower_bool(value: &PValue) -> String {
    if truthy(value) {
        "true".to_string()
    } else {
        "false".to_string()
    }
}

fn point_text(point: &PValue) -> String {
    if point.is_null() {
        "—".to_string()
    } else {
        format!(
            "{} {}",
            disp_value(val(point, "value")),
            disp_value(val(point, "unit"))
        )
    }
}

pub fn render_markdown(document: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    let add = |lines: &mut Vec<String>, text: String| lines.push(text);
    add(
        &mut lines,
        "# Performance ambitions against measured baselines".to_string(),
    );
    add(&mut lines, String::new());
    add(
        &mut lines,
        format!(
            "Task `{}` / receipt `{}`. Generated by `{}` from committed repository files only; no timestamps, no hand-entered values, no network, no new benchmark run.",
            disp_value(val(document, "task")),
            disp_value(val(document, "receipt")),
            disp_value(val(document, "generated_by"))
        ),
    );
    add(&mut lines, String::new());
    add(&mut lines, "Maps existing actual measurements (XCII.721 profiling, XCII.722-735 receipts/tools and committed benchmarks) to the six initial/stretch targets stated in `TODO.md` T11.116.17. No coverage, reserve, admission, soundness, trusted-base, HOL/kernel-speedup or external-code performance claim is made.".to_string());
    add(&mut lines, String::new());
    add(&mut lines, "## Targets and provenance".to_string());
    add(&mut lines, String::new());
    let targets_source = val(document, "targets_source");
    add(
        &mut lines,
        format!(
            "Targets parsed from `{}` (sha256 `{}`).",
            disp_value(val(targets_source, "path")),
            disp_value(val(targets_source, "sha256"))
        ),
    );
    add(&mut lines, String::new());
    add(&mut lines, "| metric | initial | stretch |".to_string());
    add(&mut lines, "|---|---:|---:|".to_string());
    let targets = val(targets_source, "targets");
    for key in [
        "kernel_startup",
        "exact_certificate",
        "relationship_discovery",
        "peak_memory",
        "end_to_end_sealed",
        "multi_task_throughput",
    ] {
        let t = val(targets, key);
        let (init, stretch) = if t.get_str("kind") == Some("memory_reduction") {
            (
                format!("-{}%", fmt_num_g(val(t, "initial_percent"))),
                format!("-{}%", fmt_num_g(val(t, "stretch_percent"))),
            )
        } else {
            (
                format!("{}x", fmt_num_g(val(t, "initial"))),
                format!("{}x", fmt_num_g(val(t, "stretch"))),
            )
        };
        add(&mut lines, format!("| `{key}` | {init} | {stretch} |"));
    }
    add(&mut lines, String::new());
    add(&mut lines, "## Metric summary".to_string());
    add(&mut lines, String::new());
    add(&mut lines, "Status is computed from the measured observations; `like-for-like` means same workload, scope and component. `best like-for-like` and `best any scope` are the highest status among the respective observation sets.".to_string());
    add(&mut lines, String::new());
    add(&mut lines, "| metric | initial/stretch | best like-for-like | best any scope | initial met (like/any) | stretch met (like/any) | status by workload class |".to_string());
    add(&mut lines, "|---|---|---|---|---|---|---|".to_string());
    let metrics = val(document, "metrics");
    for metric in metrics.as_arr().unwrap_or(&[]) {
        let t = val(metric, "targets");
        let target_text = if t.get_str("kind") == Some("memory_reduction") {
            format!(
                "-{}%/-{}%",
                fmt_num_g(val(t, "initial_percent")),
                fmt_num_g(val(t, "stretch_percent"))
            )
        } else {
            format!(
                "{}x/{}x",
                fmt_num_g(val(t, "initial")),
                fmt_num_g(val(t, "stretch"))
            )
        };
        let s = val(metric, "summary");
        let classes = val(s, "status_by_workload_class")
            .as_obj()
            .unwrap_or(&[])
            .iter()
            .map(|(key, value)| format!("{key}={}", disp_value(value)))
            .collect::<Vec<_>>()
            .join("; ");
        add(
            &mut lines,
            format!(
                "| `{}` | {} | {} | {} | {}/{} | {}/{} | {} |",
                disp_value(val(metric, "metric")),
                target_text,
                disp_value(val(s, "status_best_like_for_like")),
                disp_value(val(s, "status_best_any_scope")),
                lower_bool(val(s, "initial_met_like_for_like")),
                lower_bool(val(s, "initial_met_any_scope")),
                lower_bool(val(s, "stretch_met_like_for_like")),
                lower_bool(val(s, "stretch_met_any_scope")),
                classes
            ),
        );
    }
    add(&mut lines, String::new());
    add(&mut lines, "## Per-metric measurements".to_string());
    add(&mut lines, String::new());
    for metric in metrics.as_arr().unwrap_or(&[]) {
        add(
            &mut lines,
            format!(
                "### `{}` — {}",
                disp_value(val(metric, "metric")),
                disp_value(val(metric, "label"))
            ),
        );
        add(&mut lines, String::new());
        let t = val(metric, "targets");
        if t.get_str("kind") == Some("memory_reduction") {
            add(
                &mut lines,
                format!(
                    "Target: initial `-{}%`, stretch `-{}%` reduction in peak memory.",
                    fmt_num_g(val(t, "initial_percent")),
                    fmt_num_g(val(t, "stretch_percent"))
                ),
            );
        } else {
            add(
                &mut lines,
                format!(
                    "Target: initial `{}x`, stretch `{}x` speedup.",
                    fmt_num_g(val(t, "initial")),
                    fmt_num_g(val(t, "stretch"))
                ),
            );
        }
        add(&mut lines, String::new());
        add(&mut lines, "| id | workload class | scope | like-for-like | baseline | current | measured ratio / reduction | samples | status | source |".to_string());
        add(
            &mut lines,
            "|---|---|---|---|---:|---:|---:|---:|---|---|".to_string(),
        );
        for obs in val(metric, "observations").as_arr().unwrap_or(&[]) {
            let b = val(obs, "baseline");
            let c = val(obs, "current");
            let b_text = point_text(b);
            let c_text = point_text(c);
            let ratio_text = if obs.get("speedup_ratio").is_some() {
                format!("{}x", disp_value(val(obs, "speedup_ratio")))
            } else if obs.get("reduction_percent").is_some() {
                format!(
                    "-{}% ({})",
                    disp_value(val(obs, "reduction_percent")),
                    disp_value(val(obs, "reduction_fraction"))
                )
            } else {
                "—".to_string()
            };
            let mut sample_bits: Vec<String> = Vec::new();
            if !b.is_null() && !val(b, "samples").is_null() {
                sample_bits.push(format!("base {}", disp_value(val(b, "samples"))));
            }
            if !c.is_null() && !val(c, "samples").is_null() {
                sample_bits.push(format!("curr {}", disp_value(val(c, "samples"))));
            }
            let samples_text = if sample_bits.is_empty() {
                "—".to_string()
            } else {
                sample_bits.join(", ")
            };
            let mut source_paths: std::collections::BTreeSet<String> =
                std::collections::BTreeSet::new();
            for point in [b, c] {
                if !point.is_null() {
                    if let Some(source) = point.get_str("source") {
                        let base = source.split_once('#').map(|(a, _)| a).unwrap_or(source);
                        source_paths.insert(base.to_string());
                    }
                }
            }
            let sources_text = source_paths
                .into_iter()
                .map(|path| format!("`{path}`"))
                .collect::<Vec<_>>()
                .join(", ");
            add(
                &mut lines,
                format!(
                    "| `{}` | {} | {} | {} | {} | {} | {} | {} | `{}` | {} |",
                    disp_value(val(obs, "id")),
                    disp_value(val(obs, "workload_class")),
                    disp_value(val(val(obs, "scope"), "kind")),
                    lower_bool(val(val(obs, "scope"), "like_for_like")),
                    b_text,
                    c_text,
                    ratio_text,
                    samples_text,
                    disp_value(val(obs, "status")),
                    sources_text
                ),
            );
        }
        add(&mut lines, String::new());
        add(&mut lines, "Scope notes:".to_string());
        add(&mut lines, String::new());
        for obs in val(metric, "observations").as_arr().unwrap_or(&[]) {
            add(
                &mut lines,
                format!(
                    "- `{}`: {}",
                    disp_value(val(obs, "id")),
                    disp_value(val(val(obs, "scope"), "qualifier"))
                ),
            );
            for note in val(obs, "notes").as_arr().unwrap_or(&[]) {
                add(&mut lines, format!("  - {}", disp_value(note)));
            }
        }
        add(&mut lines, String::new());
        let additional = metric
            .get("additional_measurements")
            .and_then(PValue::as_arr)
            .unwrap_or(&[]);
        if !additional.is_empty() {
            add(
                &mut lines,
                "Additional measured/informational items:".to_string(),
            );
            add(&mut lines, String::new());
            for item in additional {
                let description = item.get_str("description").unwrap_or("");
                let status = item.get_str("status").unwrap_or("informational");
                let source = item.get_str("source").unwrap_or("");
                add(
                    &mut lines,
                    format!(
                        "- `{}`: {} — `{}` (source `{}`)",
                        disp_value(val(item, "id")),
                        description,
                        status,
                        source
                    ),
                );
            }
            add(&mut lines, String::new());
        }
        for (key, header) in [
            ("blockers", "Gaps/blockers:"),
            ("unmeasured", "Unmeasured:"),
            ("honest_nulls", "Honest nulls:"),
        ] {
            let items = metric.get(key).and_then(PValue::as_arr).unwrap_or(&[]);
            if !items.is_empty() {
                add(&mut lines, header.to_string());
                add(&mut lines, String::new());
                for item in items {
                    add(&mut lines, format!("- {}", disp_value(item)));
                }
                add(&mut lines, String::new());
            }
        }
    }
    add(
        &mut lines,
        "## Algorithm and literature baselines".to_string(),
    );
    add(&mut lines, String::new());
    add(&mut lines, "Comparative references only: no external code is imported, inspected or benchmarked, and no external performance is claimed. Internal implementations are measured only where cited.".to_string());
    add(&mut lines, String::new());
    add(&mut lines, "| family | implementation | measured evidence | external code imported | external performance claimed | notes |".to_string());
    add(&mut lines, "|---|---|---|---|---|---|".to_string());
    for row in val(document, "algorithm_and_literature_baselines")
        .as_arr()
        .unwrap_or(&[])
    {
        let evidence_items = val(row, "measured_evidence").as_arr().unwrap_or(&[]);
        let evidence = if evidence_items.is_empty() {
            "—".to_string()
        } else {
            evidence_items
                .iter()
                .map(|path| format!("`{}`", disp_value(path)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let implementation = val(row, "implementation");
        let impl_text = if truthy(implementation) {
            format!("`{}`", disp_value(implementation))
        } else {
            "reference only".to_string()
        };
        add(
            &mut lines,
            format!(
                "| {} | {} | {} | {} | {} | {} |",
                disp_value(val(row, "family")),
                impl_text,
                evidence,
                lower_bool(val(row, "external_code_imported")),
                lower_bool(val(row, "external_performance_claimed")),
                disp_value(val(row, "notes"))
            ),
        );
    }
    add(&mut lines, String::new());
    add(
        &mut lines,
        "## Related measurements (not target metrics)".to_string(),
    );
    add(&mut lines, String::new());
    add(
        &mut lines,
        "| id | receipt | summary | values | source | scope |".to_string(),
    );
    add(&mut lines, "|---|---|---|---|---|---|".to_string());
    for item in val(document, "related_measurements")
        .as_arr()
        .unwrap_or(&[])
    {
        let values = val(item, "values").dumps_compact(true, true);
        add(
            &mut lines,
            format!(
                "| `{}` | {} | {} | `{}` | `{}` | {} |",
                disp_value(val(item, "id")),
                disp_value(val(item, "receipt")),
                disp_value(val(item, "summary")),
                values,
                disp_value(val(item, "source")),
                disp_value(val(item, "scope"))
            ),
        );
    }
    add(&mut lines, String::new());
    add(&mut lines, "## Provenance".to_string());
    add(&mut lines, String::new());
    add(&mut lines, "| path | role | bytes | sha256 |".to_string());
    add(&mut lines, "|---|---|---:|---|".to_string());
    for item in val(document, "provenance").as_arr().unwrap_or(&[]) {
        add(
            &mut lines,
            format!(
                "| `{}` | {} | {} | `{}` |",
                disp_value(val(item, "path")),
                disp_value(val(item, "role")),
                disp_value(val(item, "bytes")),
                disp_value(val(item, "sha256"))
            ),
        );
    }
    add(&mut lines, String::new());
    add(&mut lines, "## Limits".to_string());
    add(&mut lines, String::new());
    for item in val(document, "limits").as_arr().unwrap_or(&[]) {
        add(&mut lines, format!("- {}", disp_value(item)));
    }
    add(&mut lines, String::new());
    add(&mut lines, "## Reproduce".to_string());
    add(&mut lines, String::new());
    add(&mut lines, "```text".to_string());
    add(
        &mut lines,
        "$ python3 tools/performance_ambitions_report.py --check".to_string(),
    );
    add(
        &mut lines,
        "$ python3 -m unittest tests.test_performance_ambitions_report -v".to_string(),
    );
    add(&mut lines, "```".to_string());
    add(&mut lines, String::new());
    lines.join("\n")
}

pub fn run(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut out_json: Option<PathBuf> = None;
    let mut out_md: Option<PathBuf> = None;
    let mut check = false;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "--root" | "--out-json" | "--out-md" => {
                if i + 1 >= argv.len() {
                    eprintln!("performance_ambitions_report: error: argument {arg}: expected one argument");
                    return 2;
                }
                let value = PathBuf::from(&argv[i + 1]);
                match arg {
                    "--root" => root = value,
                    "--out-json" => out_json = Some(value),
                    _ => out_md = Some(value),
                }
                i += 2;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: performance_ambitions_report [--root DIR] [--out-json PATH] [--out-md PATH] [--check]");
                return 0;
            }
            other => {
                if let Some(value) = other.strip_prefix("--root=") {
                    root = PathBuf::from(value);
                } else if let Some(value) = other.strip_prefix("--out-json=") {
                    out_json = Some(PathBuf::from(value));
                } else if let Some(value) = other.strip_prefix("--out-md=") {
                    out_md = Some(PathBuf::from(value));
                } else {
                    eprintln!(
                        "performance_ambitions_report: error: unrecognized arguments: {other}"
                    );
                    return 2;
                }
                i += 1;
            }
        }
    }
    let root = abs_norm(&root);
    let out_json = out_json
        .map(|p| abs_norm(&p))
        .unwrap_or_else(|| root.join(DEFAULT_JSON_REL));
    let out_md = out_md
        .map(|p| abs_norm(&p))
        .unwrap_or_else(|| root.join(DEFAULT_MD_REL));
    let (document, markdown) = match build_document(&root) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("performance_ambitions_report: {error}");
            return 2;
        }
    };
    let json_text = format!("{}\n", json_text_encoding(&document));
    if check {
        let mut problems: Vec<String> = Vec::new();
        for (path, expected, kind) in [(&out_json, &json_text, "json"), (&out_md, &markdown, "md")]
        {
            if !path.is_file() {
                problems.push(format!("missing {kind} output: {}", path.display()));
                continue;
            }
            let text = fs::read_to_string(path).unwrap_or_default();
            if &text != expected {
                problems.push(format!("drift in {kind} output: {}", path.display()));
            }
        }
        if !problems.is_empty() {
            for problem in problems {
                eprintln!("performance_ambitions_report: {problem}");
            }
            return 1;
        }
        let metrics = document.get_arr("metrics").unwrap_or(&[]);
        let statuses: Vec<String> = metrics
            .iter()
            .map(|metric| {
                format!(
                    "{}={}",
                    metric.get_str("metric").unwrap_or(""),
                    metric
                        .get("summary")
                        .and_then(|s| s.get_str("status_best_like_for_like"))
                        .unwrap_or("unmeasured")
                )
            })
            .collect();
        println!(
            "performance_ambitions_report: check=ok metrics={} {}",
            metrics.len(),
            statuses.join(", ")
        );
        return 0;
    }
    if let Err(error) = write_text_atomic(&out_json, &json_text) {
        eprintln!("performance_ambitions_report: {error}");
        return 1;
    }
    if let Err(error) = write_text_atomic(&out_md, &markdown) {
        eprintln!("performance_ambitions_report: {error}");
        return 1;
    }
    let rel_json = out_json.strip_prefix(&root).unwrap_or(&out_json);
    let rel_md = out_md.strip_prefix(&root).unwrap_or(&out_md);
    println!(
        "performance_ambitions_report: wrote {} ({} bytes)",
        rel_json.display(),
        json_text.len()
    );
    println!(
        "performance_ambitions_report: wrote {} ({} bytes)",
        rel_md.display(),
        markdown.len()
    );
    0
}

fn json_text_encoding(document: &PValue) -> String {
    // json.dumps(document, indent=2, sort_keys=True) (ensure_ascii default True)
    document.dumps_pretty(2, true, true)
}

fn _unused(_: &DocData) {}
