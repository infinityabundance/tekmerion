//! Native Rust port of `tools/failed_construction_benchmark.py` (T11.131.4).
//!
//! Parses the FCB/TEK_MEM protocol emitted by the OCaml driver, performs the
//! scaling regressions, abandoned-vs-legitimate analysis and fail-closed gate,
//! assembles the HOL Light script (invoking existing OCaml driver/probe/shim
//! files read-only) and launches the pinned kernel through `tools/cap.sh`.
//! **Not on the verdict path; no Python runtime dependency.**

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::tools::gov_util;
use crate::tools::measurement_util::{self, py_float_repr, py_round, PValue};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.failed-construction-benchmark/v1";
pub const DEFAULT_NS: &[i64] = &[1, 10, 100, 1000, 10000];
pub const DEFAULT_MIXED_NS: &[i64] = &[10, 100, 1000, 10000];
pub const DEFAULT_RESTORE_ITERATIONS: i64 = 100;
pub const EXPECTED_FAIL_PREFIX: &str = "FWD_CERT_NOMATCH";

pub const TOLERANCE_KEYS: &[&str] = &[
    "max_live_bytes_per_failure",
    "max_total_live_bytes",
    "max_fail_message_bytes",
    "max_restore_slope_bytes_per_cycle",
    "max_restore_abs_delta_bytes",
    "max_legit_bytes_per_retained_theorem",
];

pub fn tolerance_i64(key: &str) -> i64 {
    match key {
        "max_live_bytes_per_failure" => 512,
        "max_total_live_bytes" => 2 * 1024 * 1024,
        "max_fail_message_bytes" => 1024,
        "max_restore_slope_bytes_per_cycle" => 512,
        "max_restore_abs_delta_bytes" => 2 * 1024 * 1024,
        "max_legit_bytes_per_retained_theorem" => 4 * 1024 * 1024,
        _ => 0,
    }
}

pub fn tolerances_value() -> PValue {
    PValue::obj(
        TOLERANCE_KEYS
            .iter()
            .map(|key| (*key, PValue::Int(tolerance_i64(key))))
            .collect(),
    )
}

pub const ALLOWED_FAIL_PREFIXES: &[&str] = &[
    "FWD_CERT_NOMATCH",
    "FWD_ARITH_GUARD",
    "FWD_UNCERTIFIABLE_ATOM",
    "FWD_WORD_OP_REFUSED",
    "FWD_SPLIT_LIMIT",
    "FWD_CERT",
    "FWD_REAL",
    "BRIDGE_FWD_MONT_REF_TAC",
];

pub fn allowed_fail_prefix(prefix: &str) -> bool {
    ALLOWED_FAIL_PREFIXES.iter().any(|p| *p == prefix)
}

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn hol_dir() -> PathBuf {
    repo_root().join(".bench").join("hol-light-stamp3")
}
pub fn cap_path() -> PathBuf {
    repo_root().join("tools").join("cap.sh")
}
pub fn probe_path() -> PathBuf {
    repo_root().join("tools").join("tomont_memory_probe.ml")
}
pub fn bridge_fwd_path() -> PathBuf {
    repo_root().join("tools").join("bridge_fwd_mont.ml")
}
pub fn shim_path() -> PathBuf {
    repo_root().join("tests").join("bridge_fwd_cert_shim.ml")
}

pub fn actual_driver_path() -> PathBuf {
    repo_root()
        .join("tests")
        .join("failed_construction_benchmark_driver.ml")
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn py_bool_str(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn pvalue_get<'a>(rec: &'a PValue, key: &str) -> Option<&'a PValue> {
    match rec {
        PValue::Obj(_) => rec.get(key),
        _ => None,
    }
}

fn pvalue_int(value: &PValue) -> Option<i64> {
    match value {
        PValue::Int(v) => Some(*v),
        PValue::UInt(v) => i64::try_from(*v).ok(),
        _ => None,
    }
}

fn pvalue_float(value: &PValue) -> Option<f64> {
    value.as_f64().filter(|v| v.is_finite())
}

fn py_str_value(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        PValue::Int(v) => v.to_string(),
        PValue::UInt(v) => v.to_string(),
        PValue::Float(v) => py_float_repr(*v),
        PValue::Str(s) => s.clone(),
        PValue::Arr(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|item| match item {
                    PValue::Str(s) => gov_util::py_repr(s),
                    other => py_str_value(other),
                })
                .collect();
            format!("[{}]", parts.join(", "))
        }
        PValue::Obj(members) => {
            let parts: Vec<String> = members
                .iter()
                .map(|(k, v)| {
                    let vs = match v {
                        PValue::Str(s) => gov_util::py_repr(s),
                        other => py_str_value(other),
                    };
                    format!("{}: {}", gov_util::py_repr(k), vs)
                })
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn case_key(rec: &PValue) -> String {
    match pvalue_get(rec, "case") {
        Some(value) => py_str_value(value),
        None => "None".to_string(),
    }
}

pub fn extract_named_block(text: &str, name: &str) -> Result<String, String> {
    let begin = format!("(* BEGIN {name} *)");
    let end = format!("(* END {name} *)");
    let begin_count = text.matches(&begin).count();
    let end_count = text.matches(&end).count();
    if begin_count != 1 || end_count != 1 {
        return Err(format!("block markers not unique: {name}"));
    }
    let a = text.find(&begin).unwrap() + begin.len();
    let b = text.find(&end).unwrap();
    if b <= a {
        return Err(format!("block markers out of order: {name}"));
    }
    Ok(text[a..b].to_string())
}

fn parse_py_float(text: &str) -> Option<f64> {
    let lowered = text.to_ascii_lowercase();
    match lowered.as_str() {
        "nan" | "+nan" | "-nan" => Some(f64::NAN),
        "inf" | "+inf" | "infinity" | "+infinity" => Some(f64::INFINITY),
        "-inf" | "-infinity" => Some(f64::NEG_INFINITY),
        _ => text.parse::<f64>().ok(),
    }
}

pub fn parse_kv_line(line: &str, prefix: &str) -> PValue {
    let body = if !prefix.is_empty() && line.starts_with(prefix) {
        &line[prefix.len()..]
    } else {
        line
    };
    let mut members: Vec<(String, PValue)> = Vec::new();
    for token in body.split_whitespace() {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        let parsed = if is_py_int_token(value) {
            match value.parse::<i64>() {
                Ok(v) => PValue::Int(v),
                Err(_) => PValue::Float(value.parse::<f64>().unwrap_or(0.0)),
            }
        } else if let Some(v) = parse_py_float(value) {
            PValue::Float(v)
        } else {
            PValue::Str(value.to_string())
        };
        if let Some(existing) = members.iter_mut().find(|(k, _)| k == key) {
            existing.1 = parsed;
        } else {
            members.push((key.to_string(), parsed));
        }
    }
    PValue::Obj(members)
}

fn is_py_int_token(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let bytes = value.as_bytes();
    let start = if bytes[0] == b'-' { 1 } else { 0 };
    start < bytes.len() && bytes[start..].iter().all(|b| b.is_ascii_digit())
}

pub const MARKERS: &[&str] = &[
    "TEK_MEM ",
    "FCB_BEGIN ",
    "FCB_CASE_BEGIN ",
    "FCB_STEP ",
    "FCB_CASE_END ",
    "FCB_RESTORE_VERIFIED ",
    "FCB_DONE ",
    "FCB_ERROR ",
    "cap.sh: preflight ",
    "cap.sh: group=",
];

pub fn marker_tail<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let idx = line.find(marker)?;
    let prefix = &line[..idx];
    let stripped = measurement_util::py_strip(prefix);
    if stripped != "" && stripped != "#" && !gov_util::rstrip_py(prefix).ends_with('#') {
        return None;
    }
    Some(&line[idx..])
}

pub fn parse_log_text(text: &str) -> PValue {
    let mut begin: Option<PValue> = None;
    let mut done: Option<PValue> = None;
    let mut errors: Vec<PValue> = Vec::new();
    let mut case_begins: Vec<(String, PValue)> = Vec::new();
    let mut case_ends: Vec<(String, PValue)> = Vec::new();
    let mut steps: Vec<PValue> = Vec::new();
    let mut probe: Vec<(String, PValue)> = Vec::new();
    let mut restore_verified: Vec<(String, PValue)> = Vec::new();
    let mut cap_preflight = PValue::obj(vec![]);
    let mut cap_summary: Option<PValue> = None;
    for line in gov_util::splitlines_py(text) {
        for marker in MARKERS {
            let Some(tail) = marker_tail(line, marker) else {
                continue;
            };
            match *marker {
                "TEK_MEM " => {
                    let rec = parse_kv_line(tail, marker);
                    if let Some(PValue::Str(label)) = pvalue_get(&rec, "label") {
                        let label = label.clone();
                        if let Some(existing) = probe.iter_mut().find(|(k, _)| *k == label) {
                            existing.1 = rec;
                        } else {
                            probe.push((label, rec));
                        }
                    }
                }
                "FCB_BEGIN " => begin = Some(parse_kv_line(tail, marker)),
                "FCB_CASE_BEGIN " => {
                    let rec = parse_kv_line(tail, marker);
                    let key = case_key(&rec);
                    if let Some(existing) = case_begins.iter_mut().find(|(k, _)| *k == key) {
                        existing.1 = rec;
                    } else {
                        case_begins.push((key, rec));
                    }
                }
                "FCB_STEP " => steps.push(parse_kv_line(tail, marker)),
                "FCB_CASE_END " => {
                    let rec = parse_kv_line(tail, marker);
                    let key = case_key(&rec);
                    if let Some(existing) = case_ends.iter_mut().find(|(k, _)| *k == key) {
                        existing.1 = rec;
                    } else {
                        case_ends.push((key, rec));
                    }
                }
                "FCB_RESTORE_VERIFIED " => {
                    let rec = parse_kv_line(tail, marker);
                    let key = case_key(&rec);
                    if let Some(existing) = restore_verified.iter_mut().find(|(k, _)| *k == key) {
                        existing.1 = rec;
                    } else {
                        restore_verified.push((key, rec));
                    }
                }
                "FCB_DONE " => done = Some(parse_kv_line(tail, marker)),
                "FCB_ERROR " => {
                    let rest = tail[marker.len()..].trim().to_string();
                    errors.push(PValue::Str(rest));
                }
                "cap.sh: preflight " => cap_preflight = parse_kv_line(tail, marker),
                "cap.sh: group=" => {
                    cap_summary = Some(parse_kv_line(&tail[7..], ""));
                }
                _ => {}
            }
            break;
        }
    }
    let opt = |o: Option<PValue>| o.unwrap_or(PValue::Null);
    PValue::obj(vec![
        ("begin", opt(begin)),
        ("done", opt(done)),
        ("errors", PValue::Arr(errors)),
        ("case_begins", PValue::Obj(case_begins)),
        ("case_ends", PValue::Obj(case_ends)),
        ("steps", PValue::Arr(steps)),
        ("probe", PValue::Obj(probe)),
        ("restore_verified", PValue::Obj(restore_verified)),
        ("cap_preflight", cap_preflight),
        ("cap_summary", opt(cap_summary)),
    ])
}

pub fn linear_regression(xs: &[f64], ys: &[f64]) -> Result<PValue, String> {
    if xs.len() != ys.len() {
        return Err("regression length mismatch".to_string());
    }
    let n = xs.len();
    if n == 0 {
        return Ok(PValue::obj(vec![
            ("n", PValue::Int(0)),
            ("slope", PValue::Float(0.0)),
            ("intercept", PValue::Float(0.0)),
            ("r2", PValue::Float(0.0)),
        ]));
    }
    if n == 1 {
        return Ok(PValue::obj(vec![
            ("n", PValue::Int(1)),
            ("slope", PValue::Float(0.0)),
            ("intercept", PValue::Float(ys[0])),
            ("r2", PValue::Float(0.0)),
        ]));
    }
    let mut sum_x = 0.0;
    for x in xs {
        sum_x += *x;
    }
    let mut sum_y = 0.0;
    for y in ys {
        sum_y += *y;
    }
    let mx = sum_x / n as f64;
    let my = sum_y / n as f64;
    let mut sxx = 0.0;
    for x in xs {
        let d = x - mx;
        sxx += d * d;
    }
    let mut sxy = 0.0;
    for (x, y) in xs.iter().zip(ys.iter()) {
        sxy += (x - mx) * (y - my);
    }
    let mut syy = 0.0;
    for y in ys {
        let d = y - my;
        syy += d * d;
    }
    let (slope, intercept, r2) = if sxx == 0.0 {
        (0.0, my, if syy == 0.0 { 1.0 } else { 0.0 })
    } else {
        let slope = sxy / sxx;
        let intercept = my - slope * mx;
        let r2 = if syy > 0.0 {
            sxy * sxy / (sxx * syy)
        } else {
            1.0
        };
        (slope, intercept, r2)
    };
    Ok(PValue::obj(vec![
        ("n", PValue::Int(n as i64)),
        ("slope", PValue::Float(slope)),
        ("intercept", PValue::Float(intercept)),
        ("r2", PValue::Float(r2)),
    ]))
}

fn reg_value(xs: &[f64], ys: &[f64]) -> PValue {
    match linear_regression(xs, ys) {
        Ok(v) => v,
        Err(_) => PValue::obj(vec![
            ("n", PValue::Int(0)),
            ("slope", PValue::Float(0.0)),
            ("intercept", PValue::Float(0.0)),
            ("r2", PValue::Float(0.0)),
        ]),
    }
}

fn rec_int(rec: &PValue, key: &str, default: i64) -> i64 {
    match pvalue_get(rec, key) {
        Some(value) => pvalue_int(value).unwrap_or(default),
        None => default,
    }
}

fn rec_float(rec: &PValue, key: &str, default: f64) -> f64 {
    match pvalue_get(rec, key) {
        Some(value) => pvalue_float(value).unwrap_or(default),
        None => default,
    }
}

fn reg_slope(reg: &PValue) -> f64 {
    reg.get_f64("slope")
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

fn reg_r2(reg: &PValue) -> f64 {
    reg.get_f64("r2").filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn probe_subset(rec: Option<&PValue>) -> PValue {
    let Some(rec) = rec else {
        return PValue::Null;
    };
    let empty = match rec {
        PValue::Obj(members) => members.is_empty(),
        _ => true,
    };
    if empty {
        return PValue::Null;
    }
    const KEYS: &[&str] = &[
        "label",
        "seq",
        "wall_s",
        "gc_live_bytes",
        "gc_full_live_bytes",
        "gc_heap_words",
        "gc_top_heap_words",
        "gc_alloc_bytes",
        "gc_major_collections",
        "rss_kb",
        "vmhwm_kb",
        "roots",
        "unique_nodes",
        "total_nodes",
        "unique_node_bytes",
        "tree_node_bytes",
        "sharing_ratio",
        "max_term_depth",
        "truncated",
    ];
    let mut members: Vec<(String, PValue)> = Vec::new();
    for key in KEYS {
        if let Some(value) = pvalue_get(rec, key) {
            members.push(((*key).to_string(), value.clone()));
        }
    }
    if members.is_empty() {
        PValue::Null
    } else {
        PValue::Obj(members)
    }
}

fn map_get<'a>(value: Option<&'a PValue>, key: &str) -> Option<&'a PValue> {
    match value {
        Some(PValue::Obj(members)) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

fn map_values(value: Option<&PValue>) -> Vec<(String, PValue)> {
    match value {
        Some(PValue::Obj(members)) => members.clone(),
        _ => Vec::new(),
    }
}

fn json_obj_value(v: &PValue) -> PValue {
    v.clone()
}

pub fn analyze_log(parsed: &PValue) -> PValue {
    let begin = pvalue_get(parsed, "begin").cloned().unwrap_or(PValue::Null);
    let done = pvalue_get(parsed, "done").cloned().unwrap_or(PValue::Null);
    let begin_v = if matches!(begin, PValue::Null) {
        PValue::obj(vec![])
    } else {
        begin.clone()
    };
    let done_v = if matches!(done, PValue::Null) {
        PValue::obj(vec![])
    } else {
        done.clone()
    };
    let steps = pvalue_get(parsed, "steps")
        .and_then(PValue::as_arr)
        .map(|s| s.to_vec())
        .unwrap_or_default();
    let case_begins = pvalue_get(parsed, "case_begins");
    let case_ends = pvalue_get(parsed, "case_ends");
    let probe = pvalue_get(parsed, "probe");

    let mut by_case: Vec<(String, Vec<PValue>)> = Vec::new();
    for step in &steps {
        let case = step.get("case").map(py_str_value).unwrap_or_default();
        if let Some(entry) = by_case.iter_mut().find(|(k, _)| *k == case) {
            entry.1.push(step.clone());
        } else {
            by_case.push((case, vec![step.clone()]));
        }
    }

    let mut cases_members: Vec<(String, PValue)> = Vec::new();
    for (case, end) in map_values(case_ends) {
        let csteps: Vec<PValue> = by_case
            .iter()
            .find(|(k, _)| *k == case)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        let cb = map_get(case_begins, &case)
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let kind = match pvalue_get(&end, "kind") {
            Some(v) => py_str_value(v),
            None => match pvalue_get(&cb, "kind") {
                Some(v) => py_str_value(v),
                None => String::new(),
            },
        };
        let begin_live = rec_int(&cb, "baseline_live_bytes", 0);
        let end_live = rec_int(&end, "end_live_bytes", 0);
        let mut fail_prefix_counts: Vec<(String, PValue)> = Vec::new();
        let mut max_fail_len = 0i64;
        let mut success_checked = 0i64;
        let mut success_total = 0i64;
        let mut restore_steps: Vec<PValue> = Vec::new();
        let mut failure_steps_ok = true;
        for step in &csteps {
            let feature = step.get("feature").map(py_str_value).unwrap_or_default();
            let prefix = step
                .get("fail_prefix")
                .map(py_str_value)
                .unwrap_or_default();
            if feature == "failed_construction" {
                if let Some((_, count)) = fail_prefix_counts.iter_mut().find(|(k, _)| *k == prefix)
                {
                    if let PValue::Int(n) = count {
                        *n += 1;
                    }
                } else {
                    fail_prefix_counts.push((prefix.clone(), PValue::Int(1)));
                }
                let msg_len = rec_int(step, "fail_msg_len", 0);
                max_fail_len = max_fail_len.max(msg_len);
                if !allowed_fail_prefix(&prefix)
                    || msg_len > tolerance_i64("max_fail_message_bytes")
                {
                    failure_steps_ok = false;
                }
            } else if feature == "success" {
                success_total += 1;
                success_checked += rec_int(step, "success_checked", 0);
            } else if feature == "snapshot_restore" {
                restore_steps.push(step.clone());
            }
        }
        let probe_begin_key = format!("fcb:{case}:begin");
        let probe_end_key = format!("fcb:{case}:end");
        let probe_begin = probe_subset(map_get(probe, &probe_begin_key));
        let probe_end = probe_subset(map_get(probe, &probe_end_key));

        let max_of = |key: &str, default: i64| -> i64 {
            if csteps.is_empty() {
                return default;
            }
            let mut m: Option<i64> = None;
            for s in &csteps {
                let v = rec_int(s, key, 0);
                m = Some(match m {
                    Some(cur) => cur.max(v),
                    None => v,
                });
            }
            m.unwrap_or(default)
        };
        let max_post_full = {
            let vals: Vec<i64> = csteps
                .iter()
                .map(|s| rec_int(s, "post_full_live_bytes", 0))
                .filter(|v| *v >= 0)
                .collect();
            if vals.is_empty() {
                begin_live
            } else {
                vals.into_iter().max().unwrap()
            }
        };
        let peak_live = max_of("peak_live_bytes", begin_live);
        let max_post_live = max_of("post_live_bytes", begin_live);
        let max_rss = max_of("post_rss_kb", rec_int(&cb, "baseline_rss_kb", 0));
        let max_hwm = max_of("post_hwm_kb", rec_int(&cb, "baseline_hwm_kb", 0));
        let max_heap = max_of("heap_bytes", rec_int(&cb, "baseline_heap_bytes", 0));
        let max_top_heap = max_of("top_heap_bytes", rec_int(&cb, "baseline_top_heap_bytes", 0));
        let probe_begin_roots = match &probe_begin {
            PValue::Obj(_) => probe_begin.get("roots").cloned().unwrap_or(PValue::Null),
            _ => PValue::Null,
        };
        let probe_end_roots = match &probe_end {
            PValue::Obj(_) => probe_end.get("roots").cloned().unwrap_or(PValue::Null),
            _ => PValue::Null,
        };
        let mut summary_members = vec![
            ("case", PValue::Str(case.clone())),
            ("kind", PValue::Str(kind.clone())),
            ("n", PValue::Int(rec_int(&end, "n", 0))),
            ("steps", PValue::Int(rec_int(&end, "steps", 0))),
            ("fail_count", PValue::Int(rec_int(&end, "fail_count", 0))),
            (
                "success_count",
                PValue::Int(rec_int(&end, "success_count", 0)),
            ),
            (
                "restore_count",
                PValue::Int(rec_int(&end, "restore_count", 0)),
            ),
            (
                "fail_prefix_counts",
                PValue::Obj(fail_prefix_counts.clone()),
            ),
            ("max_fail_msg_len", PValue::Int(max_fail_len)),
            ("failure_steps_classified", PValue::Bool(failure_steps_ok)),
            ("success_checked", PValue::Int(success_checked)),
            ("success_total", PValue::Int(success_total)),
            (
                "fail_class_bad",
                PValue::Int(rec_int(&end, "fail_class_bad", 0)),
            ),
            ("success_bad", PValue::Int(rec_int(&end, "success_bad", 0))),
            ("begin_live_bytes", PValue::Int(begin_live)),
            ("end_live_bytes", PValue::Int(end_live)),
            ("live_delta_bytes", PValue::Int(end_live - begin_live)),
            (
                "begin_heap_bytes",
                PValue::Int(rec_int(&cb, "baseline_heap_bytes", 0)),
            ),
            (
                "end_heap_bytes",
                PValue::Int(rec_int(&end, "end_heap_bytes", 0)),
            ),
            (
                "begin_top_heap_bytes",
                PValue::Int(rec_int(&cb, "baseline_top_heap_bytes", 0)),
            ),
            (
                "end_top_heap_bytes",
                PValue::Int(rec_int(&end, "end_top_heap_bytes", 0)),
            ),
            (
                "begin_rss_kb",
                PValue::Int(rec_int(&cb, "baseline_rss_kb", 0)),
            ),
            ("end_rss_kb", PValue::Int(rec_int(&end, "end_rss_kb", 0))),
            ("end_hwm_kb", PValue::Int(rec_int(&end, "end_hwm_kb", 0))),
            ("peak_live_bytes", PValue::Int(peak_live)),
            ("max_post_live_bytes", PValue::Int(max_post_live)),
            ("max_post_full_live_bytes", PValue::Int(max_post_full)),
            ("max_rss_kb", PValue::Int(max_rss)),
            ("max_hwm_kb", PValue::Int(max_hwm)),
            ("max_heap_bytes", PValue::Int(max_heap)),
            ("max_top_heap_bytes", PValue::Int(max_top_heap)),
            (
                "end_alloc_bytes",
                PValue::Int(rec_int(&end, "end_alloc_bytes", 0)),
            ),
            (
                "case_alloc_bytes",
                PValue::Int(rec_int(&end, "case_alloc_bytes", 0)),
            ),
            (
                "elapsed_s",
                PValue::Float(rec_float(&end, "elapsed_s", 0.0)),
            ),
            (
                "reclaim_count",
                PValue::Int(rec_int(&end, "reclaim_count", 0)),
            ),
            (
                "retained_thms",
                PValue::Int(rec_int(&end, "retained_thms", 0)),
            ),
            (
                "retained_tree_nodes",
                PValue::Int(rec_int(&end, "retained_tree_nodes", 0)),
            ),
            (
                "snapshot_verified",
                PValue::Int(rec_int(&end, "snapshot_verified", 0)),
            ),
            ("probe_begin", probe_begin.clone()),
            ("probe_end", probe_end.clone()),
            ("probe_begin_roots", probe_begin_roots),
            ("probe_end_roots", probe_end_roots),
        ];
        if kind == "restore" {
            let restores = restore_steps;
            let post_live: Vec<i64> = restores
                .iter()
                .map(|s| {
                    let full = rec_int(s, "post_full_live_bytes", 0);
                    if full >= 0 {
                        full
                    } else {
                        rec_int(s, "post_live_bytes", 0)
                    }
                })
                .collect();
            let deltas: Vec<i64> = post_live.iter().map(|v| *v - begin_live).collect();
            let restore_cycles: Vec<f64> = restores
                .iter()
                .map(|s| rec_int(s, "step", 0) as f64)
                .collect();
            let post_live_f: Vec<f64> = post_live.iter().map(|v| *v as f64).collect();
            let reg = reg_value(&restore_cycles, &post_live_f);
            let verified_count: i64 = restores.iter().map(|s| rec_int(s, "verified", 0)).sum();
            let mean_restore_elapsed = if restores.is_empty() {
                0.0
            } else {
                let mut sum = 0.0;
                for s in &restores {
                    sum += rec_float(s, "elapsed_s", 0.0);
                }
                sum / restores.len() as f64
            };
            let max_restore_elapsed = {
                let vals: Vec<f64> = restores
                    .iter()
                    .map(|s| rec_float(s, "elapsed_s", 0.0))
                    .collect();
                vals.into_iter()
                    .fold(0.0f64, |a, b| if b > a { b } else { a })
            };
            let series: Vec<PValue> = restores
                .iter()
                .map(|s| {
                    PValue::obj(vec![
                        ("cycle", PValue::Int(rec_int(s, "step", 0))),
                        (
                            "post_live_bytes",
                            PValue::Int(rec_int(s, "post_live_bytes", 0)),
                        ),
                        (
                            "delta_bytes",
                            PValue::Int(rec_int(s, "post_live_bytes", 0) - begin_live),
                        ),
                        ("rss_kb", PValue::Int(rec_int(s, "post_rss_kb", 0))),
                        ("elapsed_s", PValue::Float(rec_float(s, "elapsed_s", 0.0))),
                        ("verified", PValue::Int(rec_int(s, "verified", 0))),
                    ])
                })
                .collect();
            let restoration = PValue::obj(vec![
                ("restore_count", PValue::Int(restores.len() as i64)),
                ("verified_count", PValue::Int(verified_count)),
                (
                    "post_restore_live_bytes_min",
                    PValue::Int(post_live.iter().copied().min().unwrap_or(begin_live)),
                ),
                (
                    "post_restore_live_bytes_max",
                    PValue::Int(post_live.iter().copied().max().unwrap_or(begin_live)),
                ),
                (
                    "max_abs_delta_bytes",
                    PValue::Int(deltas.iter().map(|d| d.abs()).max().unwrap_or(0)),
                ),
                (
                    "max_delta_bytes",
                    PValue::Int(deltas.iter().copied().max().unwrap_or(0)),
                ),
                (
                    "min_delta_bytes",
                    PValue::Int(deltas.iter().copied().min().unwrap_or(0)),
                ),
                (
                    "slope_bytes_per_cycle",
                    reg.get("slope").cloned().unwrap_or(PValue::Float(0.0)),
                ),
                ("r2", reg.get("r2").cloned().unwrap_or(PValue::Float(0.0))),
                (
                    "mean_restore_elapsed_s",
                    PValue::Float(mean_restore_elapsed),
                ),
                ("max_restore_elapsed_s", PValue::Float(max_restore_elapsed)),
                (
                    "final_delta_bytes",
                    PValue::Int(deltas.last().copied().unwrap_or(0)),
                ),
                ("post_restore_series", PValue::Arr(series)),
            ]);
            summary_members.push(("restoration", restoration));
        }
        cases_members.push((
            case,
            PValue::Obj(
                summary_members
                    .into_iter()
                    .map(|(k, v)| (k.to_string(), v))
                    .collect(),
            ),
        ));
    }
    // Preserve insertion order of cases for deterministic iteration.
    let cases_obj = PValue::Obj(cases_members.clone());

    // Scaling for failed-only cases.
    let mut fail_points: Vec<(i64, PValue)> = Vec::new();
    for (case, summary) in &cases_members {
        let kind = summary.get_str("kind").unwrap_or("");
        if kind == "fail" {
            let n = rec_int(summary, "n", 0);
            let point = PValue::obj(vec![
                ("case", PValue::Str(case.clone())),
                ("n", PValue::Int(n)),
                (
                    "live_delta_bytes",
                    PValue::Int(rec_int(summary, "live_delta_bytes", 0)),
                ),
                (
                    "peak_live_bytes",
                    PValue::Int(rec_int(summary, "peak_live_bytes", 0)),
                ),
                ("max_rss_kb", PValue::Int(rec_int(summary, "max_rss_kb", 0))),
                (
                    "max_top_heap_bytes",
                    PValue::Int(rec_int(summary, "max_top_heap_bytes", 0)),
                ),
                (
                    "case_alloc_bytes",
                    PValue::Int(rec_int(summary, "case_alloc_bytes", 0)),
                ),
                (
                    "elapsed_s",
                    PValue::Float(rec_float(summary, "elapsed_s", 0.0)),
                ),
            ]);
            fail_points.push((n, point));
        }
    }
    fail_points.sort_by_key(|(n, _)| *n);
    let fail_points: Vec<PValue> = fail_points.into_iter().map(|(_, p)| p).collect();
    let fail_ns: Vec<f64> = fail_points.iter().map(|p| rec_float(p, "n", 0.0)).collect();
    let fail_delta: Vec<f64> = fail_points
        .iter()
        .map(|p| rec_float(p, "live_delta_bytes", 0.0))
        .collect();
    let fail_peak: Vec<f64> = fail_points
        .iter()
        .map(|p| rec_float(p, "peak_live_bytes", 0.0))
        .collect();
    let fail_elapsed: Vec<f64> = fail_points
        .iter()
        .map(|p| rec_float(p, "elapsed_s", 0.0))
        .collect();
    let fail_rss: Vec<f64> = fail_points
        .iter()
        .map(|p| rec_float(p, "max_rss_kb", 0.0))
        .collect();
    let fail_slope = reg_value(&fail_ns, &fail_delta);
    let fail_peak_slope = reg_value(&fail_ns, &fail_peak);
    let fail_elapsed_slope = reg_value(&fail_ns, &fail_elapsed);
    let fail_rss_slope = reg_value(&fail_ns, &fail_rss);

    let mut mixed_ns: Vec<i64> = cases_members
        .iter()
        .filter_map(|(_, s)| {
            let kind = s.get_str("kind").unwrap_or("");
            if kind == "mixed_retain" || kind == "mixed_drop" {
                Some(rec_int(s, "n", 0))
            } else {
                None
            }
        })
        .collect();
    mixed_ns.sort();
    mixed_ns.dedup();

    let mut mixed_pairs: Vec<PValue> = Vec::new();
    for n in mixed_ns {
        let retain = cases_members.iter().find(|(_, s)| {
            s.get_str("kind").unwrap_or("") == "mixed_retain" && rec_int(s, "n", 0) == n
        });
        let drop = cases_members.iter().find(|(_, s)| {
            s.get_str("kind").unwrap_or("") == "mixed_drop" && rec_int(s, "n", 0) == n
        });
        let Some((_, retain)) = retain else { continue };
        let mut entry = vec![
            ("n", PValue::Int(n)),
            (
                "retained_thms",
                PValue::Int(rec_int(retain, "retained_thms", 0)),
            ),
            (
                "retained_tree_nodes",
                PValue::Int(rec_int(retain, "retained_tree_nodes", 0)),
            ),
            (
                "retain_live_delta_bytes",
                PValue::Int(rec_int(retain, "live_delta_bytes", 0)),
            ),
            (
                "retain_peak_live_bytes",
                PValue::Int(rec_int(retain, "peak_live_bytes", 0)),
            ),
            (
                "retain_elapsed_s",
                PValue::Float(rec_float(retain, "elapsed_s", 0.0)),
            ),
            (
                "retain_probe_end",
                retain.get("probe_end").cloned().unwrap_or(PValue::Null),
            ),
            (
                "retain_probe_begin",
                retain.get("probe_begin").cloned().unwrap_or(PValue::Null),
            ),
            (
                "retain_probe_end_roots",
                retain
                    .get("probe_end_roots")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "retain_probe_begin_roots",
                retain
                    .get("probe_begin_roots")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
        ];
        let pe = retain.get("probe_end");
        let pb = retain.get("probe_begin");
        if let (Some(pe), Some(pb)) = (pe, pb) {
            if !matches!(pe, PValue::Null) && !matches!(pb, PValue::Null) {
                entry.push((
                    "probe_unique_nodes_delta",
                    PValue::Int(rec_int(pe, "unique_nodes", 0) - rec_int(pb, "unique_nodes", 0)),
                ));
                entry.push((
                    "probe_unique_node_bytes_delta",
                    PValue::Int(
                        rec_int(pe, "unique_node_bytes", 0) - rec_int(pb, "unique_node_bytes", 0),
                    ),
                ));
            }
        }
        if let Some((_, drop)) = drop {
            let retain_delta = rec_int(retain, "live_delta_bytes", 0);
            let drop_delta = rec_int(drop, "live_delta_bytes", 0);
            let delta = retain_delta - drop_delta;
            let retained = rec_int(retain, "retained_thms", 0);
            entry.push(("drop_live_delta_bytes", PValue::Int(drop_delta)));
            entry.push(("legit_growth_bytes", PValue::Int(delta)));
            entry.push(("abandoned_delta_bytes", PValue::Int(drop_delta)));
            entry.push((
                "legit_bytes_per_retained_theorem",
                if retained > 0 {
                    PValue::Float(delta as f64 / retained as f64)
                } else {
                    PValue::Null
                },
            ));
            entry.push((
                "abandoned_bytes_per_step",
                if n > 0 {
                    PValue::Float(drop_delta as f64 / n as f64)
                } else {
                    PValue::Null
                },
            ));
        }
        mixed_pairs.push(PValue::Obj(
            entry.into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        ));
    }

    let mut mixed_drop_points: Vec<(i64, PValue)> = Vec::new();
    for (case, summary) in &cases_members {
        if summary.get_str("kind").unwrap_or("") == "mixed_drop" {
            let n = rec_int(summary, "n", 0);
            mixed_drop_points.push((
                n,
                PValue::obj(vec![
                    ("case", PValue::Str(case.clone())),
                    ("n", PValue::Int(n)),
                    ("steps", PValue::Int(rec_int(summary, "steps", 0))),
                    (
                        "live_delta_bytes",
                        PValue::Int(rec_int(summary, "live_delta_bytes", 0)),
                    ),
                    (
                        "peak_live_bytes",
                        PValue::Int(rec_int(summary, "peak_live_bytes", 0)),
                    ),
                    ("max_rss_kb", PValue::Int(rec_int(summary, "max_rss_kb", 0))),
                    (
                        "elapsed_s",
                        PValue::Float(rec_float(summary, "elapsed_s", 0.0)),
                    ),
                ]),
            ));
        }
    }
    mixed_drop_points.sort_by_key(|(n, _)| *n);
    let mixed_drop_points: Vec<PValue> = mixed_drop_points.into_iter().map(|(_, p)| p).collect();
    let drop_ns: Vec<f64> = mixed_drop_points
        .iter()
        .map(|p| rec_float(p, "n", 0.0))
        .collect();
    let drop_delta: Vec<f64> = mixed_drop_points
        .iter()
        .map(|p| rec_float(p, "live_delta_bytes", 0.0))
        .collect();
    let mixed_drop_slope = reg_value(&drop_ns, &drop_delta);

    let mut mixed_retain_points: Vec<(i64, PValue)> = Vec::new();
    for (case, summary) in &cases_members {
        if summary.get_str("kind").unwrap_or("") == "mixed_retain" {
            let n = rec_int(summary, "n", 0);
            let retained = rec_int(summary, "retained_thms", 0);
            let live_delta = rec_int(summary, "live_delta_bytes", 0);
            mixed_retain_points.push((
                n,
                PValue::obj(vec![
                    ("case", PValue::Str(case.clone())),
                    ("n", PValue::Int(n)),
                    ("retained_thms", PValue::Int(retained)),
                    (
                        "retained_tree_nodes",
                        PValue::Int(rec_int(summary, "retained_tree_nodes", 0)),
                    ),
                    ("live_delta_bytes", PValue::Int(live_delta)),
                    (
                        "probe_end_roots",
                        summary
                            .get("probe_end_roots")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "legit_bytes_per_retained_theorem",
                        if retained > 0 {
                            PValue::Float(live_delta as f64 / retained as f64)
                        } else {
                            PValue::Null
                        },
                    ),
                ]),
            ));
        }
    }
    mixed_retain_points.sort_by_key(|(n, _)| *n);
    let mixed_retain_points: Vec<PValue> =
        mixed_retain_points.into_iter().map(|(_, p)| p).collect();

    let max_delta_fail = fail_points
        .iter()
        .map(|p| rec_int(p, "live_delta_bytes", 0))
        .max()
        .unwrap_or(0);
    let min_delta_fail = fail_points
        .iter()
        .map(|p| rec_int(p, "live_delta_bytes", 0))
        .min()
        .unwrap_or(0);
    let max_delta_drop = mixed_drop_points
        .iter()
        .map(|p| rec_int(p, "live_delta_bytes", 0))
        .max()
        .unwrap_or(0);

    let scaling = PValue::obj(vec![
        (
            "failed_construction",
            PValue::obj(vec![
                ("points", PValue::Arr(fail_points)),
                ("slope_bytes_per_failure", fail_slope),
                ("peak_live_slope", fail_peak_slope),
                ("max_rss_kb_slope", fail_rss_slope),
                ("elapsed_slope", fail_elapsed_slope),
                ("max_delta_bytes", PValue::Int(max_delta_fail)),
                ("min_delta_bytes", PValue::Int(min_delta_fail)),
            ]),
        ),
        (
            "mixed_drop_control",
            PValue::obj(vec![
                ("points", PValue::Arr(mixed_drop_points)),
                ("slope_bytes_per_step", mixed_drop_slope),
                ("max_delta_bytes", PValue::Int(max_delta_drop)),
            ]),
        ),
        (
            "mixed_retain",
            PValue::obj(vec![("points", PValue::Arr(mixed_retain_points))]),
        ),
        ("abandoned_vs_legitimate", PValue::Arr(mixed_pairs)),
    ]);

    let errors = pvalue_get(parsed, "errors")
        .cloned()
        .unwrap_or_else(|| PValue::Arr(vec![]));
    let cap_preflight = pvalue_get(parsed, "cap_preflight")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let cap_summary = pvalue_get(parsed, "cap_summary")
        .cloned()
        .unwrap_or(PValue::Null);
    let restore_verified = pvalue_get(parsed, "restore_verified")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));

    let mut report_members = vec![
        ("schema", PValue::Str(SCHEMA.to_string())),
        ("begin", begin_v),
        ("done", done_v),
        ("errors", errors),
        ("cap_preflight", cap_preflight),
        ("cap_summary", cap_summary),
        ("restore_verified", restore_verified),
        ("cases", cases_obj),
        ("scaling", scaling),
        ("tolerances", tolerances_value()),
        (
            "expected_fail_prefix",
            PValue::Str(EXPECTED_FAIL_PREFIX.to_string()),
        ),
    ];

    let report = PValue::Obj(
        report_members
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    );
    let gate = evaluate_gate(&report, &tolerances_value());
    report_members.push(("gate", gate));
    PValue::Obj(
        report_members
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}


pub fn evaluate_gate(report: &PValue, tolerances: &PValue) -> PValue {
    let mut failures: Vec<String> = Vec::new();
    let cfg = report
        .get("begin")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let cfg = if matches!(cfg, PValue::Null) {
        PValue::obj(vec![])
    } else {
        cfg
    };
    let done = report
        .get("done")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let done = if matches!(done, PValue::Null) {
        PValue::obj(vec![])
    } else {
        done
    };
    if matches!(cfg, PValue::Obj(ref m) if m.is_empty()) {
        failures.push("missing FCB_BEGIN (runner did not start)".to_string());
    }
    if matches!(done, PValue::Obj(ref m) if m.is_empty()) {
        failures.push("missing FCB_DONE (runner did not complete)".to_string());
    }
    if !matches!(done, PValue::Obj(ref m) if m.is_empty()) {
        if rec_int(&done, "errors", 0) != 0 {
            let raw = pvalue_get(&done, "errors")
                .map(py_str_value)
                .unwrap_or_else(|| "0".to_string());
            failures.push(format!("runner reported errors={raw}"));
        }
        if rec_int(&done, "kernel_fp_unchanged", 0) != 1 {
            failures.push("kernel fingerprint changed during benchmark".to_string());
        }
    }
    let errors_len = report
        .get("errors")
        .and_then(PValue::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    if errors_len > 0 {
        failures.push(format!("FCB_ERROR lines present ({errors_len})"));
    }

    let cases_empty = report
        .get("cases")
        .and_then(PValue::as_obj)
        .map(|o| o.is_empty())
        .unwrap_or(true);
    let cases_members: Vec<(String, PValue)> = report
        .get("cases")
        .and_then(PValue::as_obj)
        .map(|o| o.to_vec())
        .unwrap_or_default();
    let mut expected_ns: Vec<i64> = Vec::new();
    if let Some(PValue::Str(n_list)) = pvalue_get(&cfg, "n_list") {
        expected_ns = n_list
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .filter_map(|s| s.trim().parse::<i64>().ok())
            .collect();
    }
    let mut expected_mixed: Vec<i64> = Vec::new();
    if let Some(PValue::Str(mixed)) = pvalue_get(&cfg, "mixed_n_list") {
        expected_mixed = mixed
            .split(',')
            .filter(|s| !s.trim().is_empty())
            .filter_map(|s| s.trim().parse::<i64>().ok())
            .collect();
    }
    let _ = cases_empty;
    for n in &expected_ns {
        let case = format!("fail_{n}");
        if !cases_members.iter().any(|(k, _)| *k == case) {
            failures.push(format!("missing case {case}"));
        }
    }
    for n in &expected_mixed {
        for kind in ["mixed_retain", "mixed_drop"] {
            let found = cases_members
                .iter()
                .any(|(_, s)| s.get_str("kind").unwrap_or("") == kind && rec_int(s, "n", 0) == *n);
            if !found {
                failures.push(format!("missing {kind} case n={n}"));
            }
        }
    }

    let tol_get = |key: &str, default: f64| -> f64 {
        pvalue_get(tolerances, key)
            .and_then(PValue::as_f64)
            .unwrap_or(default)
    };
    let tol_per = tol_get(
        "max_live_bytes_per_failure",
        tolerance_i64("max_live_bytes_per_failure") as f64,
    );
    let tol_total = tol_get(
        "max_total_live_bytes",
        tolerance_i64("max_total_live_bytes") as f64,
    );
    let max_msg = tol_get(
        "max_fail_message_bytes",
        tolerance_i64("max_fail_message_bytes") as f64,
    ) as i64;
    let max_legit_per = tol_get(
        "max_legit_bytes_per_retained_theorem",
        tolerance_i64("max_legit_bytes_per_retained_theorem") as f64,
    );

    for (name, summary) in &cases_members {
        let kind = summary.get_str("kind").unwrap_or("");
        if kind == "fail" {
            let n = rec_int(summary, "n", 0).max(1);
            let allowed_delta = tol_total + tol_per * n as f64;
            let delta = rec_int(summary, "live_delta_bytes", 0);
            if delta as f64 > allowed_delta {
                failures.push(format!(
                    "{name}: retained live delta {delta} B > {:.0} B",
                    allowed_delta
                ));
            }
            if rec_int(summary, "fail_class_bad", 0) != 0
                || !summary
                    .get_bool("failure_steps_classified")
                    .unwrap_or(false)
            {
                failures.push(format!("{name}: failure classification/bound failed"));
            }
            let expected_count = summary
                .get("fail_prefix_counts")
                .and_then(|v| match v {
                    PValue::Obj(_) => v.get_i64(EXPECTED_FAIL_PREFIX),
                    _ => None,
                })
                .unwrap_or(0);
            if expected_count != rec_int(summary, "fail_count", 0) {
                let pcs = summary
                    .get("fail_prefix_counts")
                    .map(py_str_value)
                    .unwrap_or_else(|| "None".to_string());
                failures.push(format!(
                    "{name}: not all failures used {EXPECTED_FAIL_PREFIX}: {pcs}"
                ));
            }
            let max_len = rec_int(summary, "max_fail_msg_len", 0);
            if max_len > max_msg {
                failures.push(format!(
                    "{name}: failure message length {max_len} > {max_msg}"
                ));
            }
            let success_bad = rec_int(summary, "success_bad", 0);
            if success_bad != 0 {
                failures.push(format!("{name}: unexpected success_bad={success_bad}"));
            }
        } else if kind == "mixed_drop" {
            let n = rec_int(summary, "steps", 0).max(1);
            let allowed_delta = tol_total + tol_per * n as f64;
            let delta = rec_int(summary, "live_delta_bytes", 0);
            if delta as f64 > allowed_delta {
                failures.push(format!(
                    "{name}: abandoned mixed-drop delta {delta} B > {:.0} B",
                    allowed_delta
                ));
            }
            if rec_int(summary, "fail_class_bad", 0) != 0
                || !summary
                    .get_bool("failure_steps_classified")
                    .unwrap_or(false)
            {
                failures.push(format!("{name}: failure classification/bound failed"));
            }
            if rec_int(summary, "success_bad", 0) != 0 {
                failures.push(format!("{name}: success verification failed"));
            }
            if rec_int(summary, "success_checked", 0) != rec_int(summary, "success_total", 0) {
                failures.push(format!(
                    "{name}: checked {}/{} successes",
                    rec_int(summary, "success_checked", 0),
                    rec_int(summary, "success_total", 0)
                ));
            }
        } else if kind == "mixed_retain" {
            if rec_int(summary, "fail_class_bad", 0) != 0
                || !summary
                    .get_bool("failure_steps_classified")
                    .unwrap_or(false)
            {
                failures.push(format!("{name}: failure classification/bound failed"));
            }
            if rec_int(summary, "success_bad", 0) != 0 {
                failures.push(format!("{name}: success verification failed"));
            }
            let checked = rec_int(summary, "success_checked", 0);
            let total = rec_int(summary, "success_total", 0);
            if checked != total {
                failures.push(format!("{name}: checked {checked}/{total} successes"));
            }
            let retained = rec_int(summary, "retained_thms", 0);
            if retained != total {
                failures.push(format!(
                    "{name}: retained {retained} != verified successes {total}"
                ));
            }
            if retained > 0 {
                let delta = rec_int(summary, "live_delta_bytes", 0);
                let per = delta as f64 / retained as f64;
                if per > max_legit_per {
                    failures.push(format!(
                        "{name}: legitimate growth {:.0} B/theorem > {:.0} B/theorem",
                        per, max_legit_per
                    ));
                }
            }
        } else if kind == "restore" {
            if rec_int(summary, "fail_class_bad", 0) != 0
                || !summary
                    .get_bool("failure_steps_classified")
                    .unwrap_or(false)
            {
                failures.push(format!("{name}: failure classification/bound failed"));
            }
            if rec_int(summary, "success_bad", 0) != 0 {
                failures.push(format!("{name}: success verification failed"));
            }
            let checked = rec_int(summary, "success_checked", 0);
            let total = rec_int(summary, "success_total", 0);
            if checked != total {
                failures.push(format!("{name}: checked {checked}/{total} successes"));
            }
            let rest = summary
                .get("restoration")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![]));
            if rec_int(summary, "snapshot_verified", 0) != 1 {
                failures.push(format!("{name}: final snapshot verification failed"));
            }
            let verified_count = rec_int(&rest, "verified_count", 0);
            let restore_count = rec_int(&rest, "restore_count", 0);
            if verified_count != restore_count {
                failures.push(format!(
                    "{name}: verified {verified_count}/{restore_count} restores"
                ));
            }
            let max_abs_delta = rec_int(&rest, "max_abs_delta_bytes", 0);
            let max_abs_tol = tol_get(
                "max_restore_abs_delta_bytes",
                tolerance_i64("max_restore_abs_delta_bytes") as f64,
            );
            if max_abs_delta as f64 > max_abs_tol {
                failures.push(format!(
                    "{name}: post-restore |delta| {max_abs_delta} B > {:.0} B",
                    max_abs_tol
                ));
            }
            let slope = rec_float(&rest, "slope_bytes_per_cycle", 0.0);
            let slope_tol = tol_get(
                "max_restore_slope_bytes_per_cycle",
                tolerance_i64("max_restore_slope_bytes_per_cycle") as f64,
            );
            if slope.abs() > slope_tol {
                failures.push(format!(
                    "{name}: post-restore slope {:.2} B/cycle exceeds tolerance",
                    slope
                ));
            }
        }
    }

    let scaling = report
        .get("scaling")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let fail_s = scaling
        .get("failed_construction")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let slope_reg = fail_s
        .get("slope_bytes_per_failure")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let slope = if matches!(slope_reg, PValue::Obj(_)) {
        rec_float(&slope_reg, "slope", 0.0)
    } else {
        0.0
    };
    if slope > tol_per {
        failures.push(format!(
            "failed-construction live slope {:.2} B/failure > {:.0} B/failure",
            slope, tol_per
        ));
    }
    let drop_s = scaling
        .get("mixed_drop_control")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let drop_reg = drop_s
        .get("slope_bytes_per_step")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let drop_slope = if matches!(drop_reg, PValue::Obj(_)) {
        rec_float(&drop_reg, "slope", 0.0)
    } else {
        0.0
    };
    if drop_slope > tol_per {
        failures.push(format!(
            "mixed-drop abandoned slope {:.2} B/step > {:.0} B/step",
            drop_slope, tol_per
        ));
    }
    let pairs = scaling
        .get("abandoned_vs_legitimate")
        .and_then(PValue::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    for pair in pairs {
        if let Some(v) = pair.get("legit_bytes_per_retained_theorem") {
            if !matches!(v, PValue::Null) {
                if let Some(per) = v.as_f64() {
                    if per > max_legit_per {
                        failures.push(format!(
                            "mixed n={}: legitimate bytes/theorem {:.0} > {:.0}",
                            rec_int(&pair, "n", 0),
                            per,
                            max_legit_per
                        ));
                    }
                }
            }
        }
        let pe = pair.get("retain_probe_end");
        let pb = pair.get("retain_probe_begin");
        if pe.map(|v| matches!(v, PValue::Null)).unwrap_or(true)
            || pb.map(|v| matches!(v, PValue::Null)).unwrap_or(true)
        {
            failures.push(format!(
                "mixed n={}: missing probe checkpoint rows",
                rec_int(&pair, "n", 0)
            ));
        }
    }
    PValue::obj(vec![
        ("passed", PValue::Bool(failures.is_empty())),
        (
            "failures",
            PValue::Arr(failures.into_iter().map(PValue::Str).collect()),
        ),
        ("tolerances", json_obj_value(tolerances)),
    ])
}

pub fn build_script(
    n_list: &[i64],
    mixed_n_list: &[i64],
    mixed_include_drop: bool,
    restore_iterations: i64,
    restore_seed_successes: i64,
    restore_fail_per_cycle: i64,
    restore_success_per_cycle: i64,
    restore_full_gc: bool,
    fail_hyps: i64,
    success_hyps: i64,
    vars_: i64,
) -> Result<String, String> {
    let ocaml_list = |xs: &[i64]| -> String {
        let parts: Vec<String> = xs.iter().map(|x| x.to_string()).collect();
        format!("[{}]", parts.join("; "))
    };
    let config = [
        "let fcb_schema = 1;;".to_string(),
        format!("let fcb_n_list = {};;", ocaml_list(n_list)),
        format!("let fcb_mixed_n_list = {};;", ocaml_list(mixed_n_list)),
        format!(
            "let fcb_mixed_include_drop = {};;",
            if mixed_include_drop { "true" } else { "false" }
        ),
        format!("let fcb_restore_iterations = {restore_iterations};;"),
        format!("let fcb_restore_seed_successes = {restore_seed_successes};;"),
        format!("let fcb_restore_fail_per_cycle = {restore_fail_per_cycle};;"),
        format!("let fcb_restore_success_per_cycle = {restore_success_per_cycle};;"),
        format!(
            "let fcb_restore_full_gc = {};;",
            if restore_full_gc { "true" } else { "false" }
        ),
        format!("let fcb_fail_hyps = {fail_hyps};;"),
        format!("let fcb_success_hyps = {success_hyps};;"),
        format!("let fcb_vars = {vars_};;"),
        String::new(),
    ]
    .join("\n");
    let bridge_text =
        fs::read_to_string(bridge_fwd_path()).map_err(|e| format!("FileNotFoundError: {e}"))?;
    let block = extract_named_block(&bridge_text, "FWD_CERT_STANDALONE")
        .map_err(|e| format!("ValueError: {e}"))?;
    let probe_text =
        fs::read_to_string(probe_path()).map_err(|e| format!("FileNotFoundError: {e}"))?;
    let shim_text =
        fs::read_to_string(shim_path()).map_err(|e| format!("FileNotFoundError: {e}"))?;
    let driver_text =
        fs::read_to_string(actual_driver_path()).map_err(|e| format!("FileNotFoundError: {e}"))?;
    for token in [
        "fwd_prove_imps",
        "fwd_reclaim_after_failure",
        "fwd_truncate_failure_message",
        "fwd_reclaim_count",
    ] {
        if !block.contains(token) {
            return Err(format!(
                "ValueError: FWD_CERT_STANDALONE missing required token {token}"
            ));
        }
    }
    for token in [
        "FCB_STEP",
        "FCB_CASE_BEGIN",
        "FCB_CASE_END",
        "FCB_DONE",
        "fwd_prove_imps",
        "fcb_restore_snapshot",
        "Tek_mem_probe.stage_terms",
    ] {
        if !driver_text.contains(token) {
            return Err(format!(
                "ValueError: benchmark driver missing required token {token}"
            ));
        }
    }
    Ok([
        "#load \"unix.cma\";;".to_string(),
        "module Tek_mem_probe = struct".to_string(),
        "open Hol_lib".to_string(),
        probe_text,
        "end;;".to_string(),
        config,
        shim_text,
        block,
        driver_text,
    ]
    .join("\n"))
}

pub struct RunRecord {
    pub command: Vec<String>,
    pub cap: String,
    pub timeout: i64,
    pub rc: i64,
    pub wall_s: f64,
    pub script_path: PathBuf,
    pub script_sha256: String,
    pub log_path: PathBuf,
    pub log_sha256: String,
    pub log_bytes: i64,
}

impl RunRecord {
    pub fn to_value(&self) -> PValue {
        PValue::obj(vec![
            (
                "command",
                PValue::Arr(
                    self.command
                        .iter()
                        .map(|s| PValue::Str(s.clone()))
                        .collect(),
                ),
            ),
            ("cap", PValue::Str(self.cap.clone())),
            ("timeout", PValue::Int(self.timeout)),
            ("rc", PValue::Int(self.rc)),
            ("wall_s", PValue::Float(self.wall_s)),
            (
                "script_path",
                PValue::Str(py_path_string(&self.script_path)),
            ),
            ("script_sha256", PValue::Str(self.script_sha256.clone())),
            ("log_path", PValue::Str(py_path_string(&self.log_path))),
            ("log_sha256", PValue::Str(self.log_sha256.clone())),
            ("log_bytes", PValue::Int(self.log_bytes)),
        ])
    }
}

pub fn run_hol_benchmark(
    script: &str,
    workdir: &Path,
    cap: &str,
    timeout: i64,
) -> Result<RunRecord, String> {
    let hol = hol_dir();
    if !hol.join("hol.sh").is_file() {
        return Err(format!(
            "RuntimeError: HOL Light kernel missing: {}",
            hol.join("hol.sh").display()
        ));
    }
    fs::create_dir_all(workdir).map_err(|e| format!("OSError: {e}"))?;
    let script_path = workdir.join("failed_construction_benchmark.ml");
    let log_path = workdir.join("failed_construction_benchmark.log");
    fs::write(&script_path, script).map_err(|e| format!("OSError: {e}"))?;
    let command = vec![
        py_path_string(&cap_path()),
        "--timeout".to_string(),
        timeout.to_string(),
        cap.to_string(),
        "--".to_string(),
        py_path_string(&hol.join("hol.sh")),
    ];
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let stdin_file = fs::File::open(&script_path).map_err(|e| format!("OSError: {e}"))?;
    let stdout_file = fs::File::create(&log_path).map_err(|e| format!("OSError: {e}"))?;
    let status = Command::new(&command[0])
        .args(&command[1..])
        .current_dir(repo_root())
        .env("LINE_EDITOR", "env")
        .env("TEK_MEM_PROBE_FULL_GC", "all")
        .env("TEK_MEM_PROBE_MAX_NODES", "2000000")
        .env("TEK_MEM_PROBE_TOP_RELATIONS", "1")
        .env("TEK_MEM_PROBE_OBJECTS", "0")
        .env("TEK_MEM_PROBE_SKIP_DECODED", "1")
        .env("TEK_MEM_PROBE_STEP_STRIDE", "1")
        .stdin(Stdio::from(stdin_file))
        .stdout(Stdio::from(stdout_file))
        .stderr(Stdio::piped())
        .status()
        .map_err(|e| format!("RuntimeError: {e}"))?;
    let finished = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let log_bytes = fs::metadata(&log_path).map(|m| m.len() as i64).unwrap_or(0);
    Ok(RunRecord {
        command,
        cap: cap.to_string(),
        timeout,
        rc: status.code().unwrap_or(-1) as i64,
        wall_s: finished - started,
        script_sha256: sha256_file(&script_path)?,
        script_path: script_path.clone(),
        log_sha256: sha256_file(&log_path)?,
        log_path: log_path.clone(),
        log_bytes,
    })
}

pub fn py_path_string(path: &Path) -> String {
    // Python str(Path(...)) strips trailing separators and "." components.
    let mut parts: Vec<String> = Vec::new();
    let mut absolute = false;
    for component in path.components() {
        match component {
            std::path::Component::RootDir => absolute = true,
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => parts.push("..".to_string()),
            std::path::Component::Normal(p) => parts.push(p.to_string_lossy().into_owned()),
            std::path::Component::Prefix(p) => {
                parts.push(p.as_os_str().to_string_lossy().into_owned())
            }
        }
    }
    if absolute {
        format!("/{}", parts.join("/"))
    } else if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn format_float(value: f64, decimals: usize) -> String {
    format!("{:.*}", decimals, value)
}

fn pvalue_display(value: Option<&PValue>) -> String {
    match value {
        Some(v) => py_str_value(v),
        None => "-".to_string(),
    }
}

pub fn summarize_report(report: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(
        "case                       n      fail/succ  retained  base_MB  end_MB  delta_KB  peak_MB  rss_MB  top_MB  alloc_MB  sec     probe_nodes"
            .to_string(),
    );
    let mut cases: Vec<(String, PValue)> = report
        .get("cases")
        .and_then(PValue::as_obj)
        .map(|o| o.to_vec())
        .unwrap_or_default();
    cases.sort_by(|(ak, av), (bk, bv)| {
        let a_kind = av.get_str("kind").unwrap_or("");
        let b_kind = bv.get_str("kind").unwrap_or("");
        let a_n = rec_int(av, "n", 0);
        let b_n = rec_int(bv, "n", 0);
        a_kind.cmp(b_kind).then(a_n.cmp(&b_n)).then(ak.cmp(bk))
    });
    for (case, s) in &cases {
        let end_probe = s.get("probe_end").cloned().unwrap_or(PValue::Null);
        let unique = match &end_probe {
            PValue::Obj(_) => end_probe
                .get("unique_nodes")
                .map(py_str_value)
                .unwrap_or_else(|| "-".to_string()),
            _ => "-".to_string(),
        };
        let total = match &end_probe {
            PValue::Obj(_) => end_probe
                .get("total_nodes")
                .map(py_str_value)
                .unwrap_or_else(|| "-".to_string()),
            _ => "-".to_string(),
        };
        let nodes = format!("{unique}/{total}");
        let fail_drop = format!(
            "{}/{}",
            rec_int(s, "fail_count", 0),
            rec_int(s, "success_count", 0)
        );
        let n = rec_int(s, "n", 0);
        let retained = rec_int(s, "retained_thms", 0);
        let begin_live = rec_int(s, "begin_live_bytes", 0) as f64;
        let end_live = rec_int(s, "end_live_bytes", 0) as f64;
        let delta = rec_int(s, "live_delta_bytes", 0) as f64;
        let peak = rec_int(s, "peak_live_bytes", 0) as f64;
        let rss = rec_int(s, "max_rss_kb", 0) as f64;
        let top = rec_int(s, "max_top_heap_bytes", 0) as f64;
        let alloc = rec_int(s, "case_alloc_bytes", 0) as f64;
        let elapsed = rec_float(s, "elapsed_s", 0.0);
        lines.push(format!(
            "{:<26} {:>5}  {:<9}  {:>8}  {:>7}  {:>6}  {:>8}  {:>7}  {:>6}  {:>6}  {:>8}  {:>6}  {}",
            case,
            n,
            fail_drop,
            retained,
            format_float(begin_live / 1048576.0, 2),
            format_float(end_live / 1048576.0, 2),
            format_float(delta / 1024.0, 1),
            format_float(peak / 1048576.0, 2),
            format_float(rss / 1024.0, 1),
            format_float(top / 1048576.0, 2),
            format_float(alloc / 1048576.0, 1),
            format_float(elapsed, 2),
            nodes
        ));
    }
    lines.push(String::new());
    let scaling = report
        .get("scaling")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let fs = scaling
        .get("failed_construction")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let slope = fs
        .get("slope_bytes_per_failure")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let peak_slope = fs
        .get("peak_live_slope")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let el_slope = fs
        .get("elapsed_slope")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "scaling failed construction: live_slope={} B/failure (r2={}), peak_slope={} B/failure, elapsed_slope={} s/failure, max_delta={} B",
        format_float(reg_slope(&slope), 2),
        format_float(reg_r2(&slope), 4),
        format_float(reg_slope(&peak_slope), 2),
        format_float(reg_slope(&el_slope), 6),
        rec_int(&fs, "max_delta_bytes", 0)
    ));
    let dsc = scaling
        .get("mixed_drop_control")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let dr = dsc
        .get("slope_bytes_per_step")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "scaling mixed-drop control: slope={} B/step (r2={}), max_delta={} B",
        format_float(reg_slope(&dr), 2),
        format_float(reg_r2(&dr), 4),
        rec_int(&dsc, "max_delta_bytes", 0)
    ));
    let pairs = scaling
        .get("abandoned_vs_legitimate")
        .and_then(PValue::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    for pair in pairs {
        lines.push(format!(
            "mixed n={}: retained_thms={} retained_tree_nodes={} probe_sample_roots={} legit_growth={} B ({} B/theorem), abandoned_delta={} B",
            rec_int(&pair, "n", 0),
            rec_int(&pair, "retained_thms", 0),
            pvalue_display(pair.get("retained_tree_nodes")),
            pvalue_display(pair.get("retain_probe_end_roots")),
            pvalue_display(pair.get("legit_growth_bytes")),
            pvalue_display(pair.get("legit_bytes_per_retained_theorem")),
            pvalue_display(pair.get("abandoned_delta_bytes"))
        ));
    }
    let mut cases_sorted = report
        .get("cases")
        .and_then(PValue::as_obj)
        .map(|o| o.to_vec())
        .unwrap_or_default();
    cases_sorted.sort_by(|(ak, _), (bk, _)| ak.cmp(bk));
    for (case, s) in cases_sorted {
        if s.get_str("kind").unwrap_or("") == "restore" {
            let r = s
                .get("restoration")
                .cloned()
                .unwrap_or_else(|| PValue::obj(vec![]));
            lines.push(format!(
                "restoration {case}: cycles={} verified={} max_abs_delta={} B slope={} B/cycle mean_restore={} ms final_delta={} B",
                rec_int(&r, "restore_count", 0),
                rec_int(&r, "verified_count", 0),
                rec_int(&r, "max_abs_delta_bytes", 0),
                format_float(rec_float(&r, "slope_bytes_per_cycle", 0.0), 2),
                format_float(rec_float(&r, "mean_restore_elapsed_s", 0.0) * 1000.0, 3),
                rec_int(&r, "final_delta_bytes", 0)
            ));
        }
    }
    let gate = report
        .get("gate")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let passed = gate.get_bool("passed").unwrap_or(false);
    let tol = gate
        .get("tolerances")
        .map(|v| v.dumps_compact(true, true))
        .unwrap_or_else(|| "{}".to_string());
    lines.push(format!(
        "gate: {} (tolerances: {})",
        if passed { "PASS" } else { "FAIL" },
        tol
    ));
    if let Some(arr) = gate.get("failures").and_then(PValue::as_arr) {
        for failure in arr {
            lines.push(format!("  GATE FAIL: {}", py_str_value(failure)));
        }
    }
    lines.join("\n")
}

fn parse_int_list(value: &str) -> Result<Vec<i64>, String> {
    let mut out = Vec::new();
    for part in value.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed = trimmed
            .parse::<i64>()
            .map_err(|_| "invalid literal for int()".to_string())?;
        if parsed <= 0 {
            return Err("N values must be positive".to_string());
        }
        out.push(parsed);
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct CliArgs {
    pub n_list: String,
    pub mixed_n_list: String,
    pub restore_iterations: i64,
    pub restore_seed: i64,
    pub restore_fail_per_cycle: i64,
    pub restore_success_per_cycle: i64,
    pub restore_no_full_gc: bool,
    pub no_mixed_drop: bool,
    pub fail_hyps: i64,
    pub success_hyps: i64,
    pub vars: i64,
    pub cap: String,
    pub timeout: i64,
    pub workdir: String,
    pub out: String,
    pub parse_only: Option<String>,
    pub no_gate: bool,
}

impl Default for CliArgs {
    fn default() -> Self {
        CliArgs {
            n_list: DEFAULT_NS
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(","),
            mixed_n_list: DEFAULT_MIXED_NS
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(","),
            restore_iterations: DEFAULT_RESTORE_ITERATIONS,
            restore_seed: 1,
            restore_fail_per_cycle: 1,
            restore_success_per_cycle: 1,
            restore_no_full_gc: false,
            no_mixed_drop: false,
            fail_hyps: 9,
            success_hyps: 9,
            vars: 1,
            cap: "4G".to_string(),
            timeout: 900,
            workdir: ".bench/t11_126_6/run".to_string(),
            out: ".bench/t11_126_6/failed_construction_benchmark.json".to_string(),
            parse_only: None,
            no_gate: false,
        }
    }
}

pub fn parse_args(argv: &[String]) -> Result<CliArgs, String> {
    let mut args = CliArgs::default();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let mut take_value = |i: &mut usize| -> Result<String, String> {
            if let Some(v) = inline.clone() {
                Ok(v)
            } else {
                *i += 1;
                if *i >= argv.len() {
                    return Err(format!("argument {name}: expected one argument"));
                }
                Ok(argv[*i].clone())
            }
        };
        let parse_i = |s: String| -> Result<i64, String> {
            s.trim()
                .parse::<i64>()
                .map_err(|_| format!("invalid int value: {s}"))
        };
        match name.as_str() {
            "--n-list" => args.n_list = take_value(&mut i)?,
            "--mixed-n-list" => args.mixed_n_list = take_value(&mut i)?,
            "--restore-iterations" => args.restore_iterations = parse_i(take_value(&mut i)?)?,
            "--restore-seed" => args.restore_seed = parse_i(take_value(&mut i)?)?,
            "--restore-fail-per-cycle" => {
                args.restore_fail_per_cycle = parse_i(take_value(&mut i)?)?
            }
            "--restore-success-per-cycle" => {
                args.restore_success_per_cycle = parse_i(take_value(&mut i)?)?
            }
            "--restore-no-full-gc" => args.restore_no_full_gc = true,
            "--no-mixed-drop" => args.no_mixed_drop = true,
            "--fail-hyps" => args.fail_hyps = parse_i(take_value(&mut i)?)?,
            "--success-hyps" => args.success_hyps = parse_i(take_value(&mut i)?)?,
            "--vars" => args.vars = parse_i(take_value(&mut i)?)?,
            "--cap" => args.cap = take_value(&mut i)?,
            "--timeout" => args.timeout = parse_i(take_value(&mut i)?)?,
            "--workdir" => args.workdir = take_value(&mut i)?,
            "--out" => args.out = take_value(&mut i)?,
            "--parse-only" => args.parse_only = Some(take_value(&mut i)?),
            "--no-gate" => args.no_gate = true,
            "-h" | "--help" => return Err("help".to_string()),
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(args)
}

pub fn run(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(a) => a,
        Err(err) => {
            if err == "help" {
                println!("usage: failed_construction_benchmark [options]");
                return 0;
            }
            eprintln!("failed_construction_benchmark: error: SystemExit: {err}");
            return 2;
        }
    };
    let result = std::panic::catch_unwind(|| run_inner(&args));
    match result {
        Ok(Ok(report)) => {
            let out_path = PathBuf::from(&args.out);
            if let Some(parent) = out_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            let json_text = report.dumps_pretty(2, true, true) + "\n";
            if let Err(e) = fs::write(&out_path, json_text) {
                eprintln!("failed_construction_benchmark: error: OSError: {e}");
                return 2;
            }
            println!("{}", summarize_report(&report));
            if args.no_gate {
                return 0;
            }
            let passed = report
                .get("gate")
                .and_then(|g| g.get_bool("passed"))
                .unwrap_or(false);
            if passed {
                0
            } else {
                3
            }
        }
        Ok(Err(err)) => {
            eprintln!("failed_construction_benchmark: error: {err}");
            2
        }
        Err(_) => {
            eprintln!("failed_construction_benchmark: error: RuntimeError: panic");
            2
        }
    }
}

fn run_inner(args: &CliArgs) -> Result<PValue, String> {
    if let Some(parse_path) = &args.parse_only {
        let log_path = PathBuf::from(parse_path);
        let raw = fs::read(&log_path).map_err(|e| format!("FileNotFoundError: {e}"))?;
        let text = String::from_utf8_lossy(&raw).into_owned();
        let parsed = parse_log_text(&text);
        let mut report = analyze_log(&parsed);
        let sha = sha256_file(&log_path)?;
        let bytes = fs::metadata(&log_path).map(|m| m.len() as i64).unwrap_or(0);
        report.set(
            "parse_only",
            PValue::obj(vec![
                ("path", PValue::Str(parse_path.clone())),
                ("sha256", PValue::Str(sha)),
                ("bytes", PValue::Int(bytes)),
            ]),
        );
        return Ok(report);
    }
    let n_list = parse_int_list(&args.n_list).map_err(|e| format!("ValueError: {e}"))?;
    let mixed_n_list = if args.mixed_n_list.trim().is_empty() {
        Vec::new()
    } else {
        parse_int_list(&args.mixed_n_list).map_err(|e| format!("ValueError: {e}"))?
    };
    let script = build_script(
        &n_list,
        &mixed_n_list,
        !args.no_mixed_drop,
        args.restore_iterations,
        args.restore_seed,
        args.restore_fail_per_cycle,
        args.restore_success_per_cycle,
        !args.restore_no_full_gc,
        args.fail_hyps,
        args.success_hyps,
        args.vars,
    )?;
    let run_record = run_hol_benchmark(&script, Path::new(&args.workdir), &args.cap, args.timeout)?;
    let log_raw = fs::read(&run_record.log_path).map_err(|e| format!("OSError: {e}"))?;
    let log_text = String::from_utf8_lossy(&log_raw).into_owned();
    let parsed = parse_log_text(&log_text);
    let mut report = analyze_log(&parsed);
    report.set("run", run_record.to_value());
    report.set(
        "input_config",
        PValue::obj(vec![
            (
                "n_list",
                PValue::Arr(n_list.iter().map(|n| PValue::Int(*n)).collect()),
            ),
            (
                "mixed_n_list",
                PValue::Arr(mixed_n_list.iter().map(|n| PValue::Int(*n)).collect()),
            ),
            ("mixed_include_drop", PValue::Bool(!args.no_mixed_drop)),
            ("restore_iterations", PValue::Int(args.restore_iterations)),
            ("restore_seed_successes", PValue::Int(args.restore_seed)),
            (
                "restore_fail_per_cycle",
                PValue::Int(args.restore_fail_per_cycle),
            ),
            (
                "restore_success_per_cycle",
                PValue::Int(args.restore_success_per_cycle),
            ),
            ("restore_full_gc", PValue::Bool(!args.restore_no_full_gc)),
            ("fail_hyps", PValue::Int(args.fail_hyps)),
            ("success_hyps", PValue::Int(args.success_hyps)),
            ("vars", PValue::Int(args.vars)),
            ("cap", PValue::Str(args.cap.clone())),
            ("timeout", PValue::Int(args.timeout)),
        ]),
    );
    let source_hashes = PValue::obj(vec![
        (
            "bridge_fwd_mont.ml",
            PValue::Str(sha256_file(&bridge_fwd_path())?),
        ),
        (
            "tomont_memory_probe.ml",
            PValue::Str(sha256_file(&probe_path())?),
        ),
        (
            "bridge_fwd_cert_shim.ml",
            PValue::Str(sha256_file(&shim_path())?),
        ),
        (
            "failed_construction_benchmark_driver.ml",
            PValue::Str(sha256_file(&actual_driver_path())?),
        ),
        (
            "failed_construction_benchmark.rs",
            PValue::Str(
                sha256_file(
                    Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("src/tools/failed_construction_benchmark.rs")
                        .as_path(),
                )
                .unwrap_or_default(),
            ),
        ),
    ]);
    report.set("source_hashes", source_hashes);
    if run_record.rc != 0 {
        if let Some(gate) = report.get_mut("gate") {
            gate.set("passed", PValue::Bool(false));
            if let Some(failures) = gate.get_mut("failures") {
                if let PValue::Arr(items) = failures {
                    items.push(PValue::Str(format!("HOL/cap process rc={}", run_record.rc)));
                }
            }
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv_parser_and_regression() {
        let rec = parse_kv_line(
            "FCB_STEP case=fail_10 kind=fail n=10 step=1 feature=failed_construction post_live_bytes=52725464 elapsed_s=0.002858 fail_prefix=FWD_CERT_NOMATCH",
            "FCB_STEP ",
        );
        assert_eq!(rec.get_str("case"), Some("fail_10"));
        assert_eq!(rec.get_i64("n"), Some(10));
        assert_eq!(rec.get_i64("post_live_bytes"), Some(52725464));
        assert!((rec.get_f64("elapsed_s").unwrap() - 0.002858).abs() < 1e-9);
        let reg = linear_regression(&[0.0, 1.0, 2.0], &[1.0, 3.0, 5.0]).unwrap();
        assert_eq!(reg.get_f64("slope"), Some(2.0));
        assert_eq!(reg.get_f64("intercept"), Some(1.0));
        assert_eq!(reg.get_f64("r2"), Some(1.0));
    }

    #[test]
    fn named_block_refusals() {
        assert!(extract_named_block("(* BEGIN X *)a(* END Y *)", "X").is_err());
        assert!(
            extract_named_block("(* BEGIN X *)(* END X *)(* BEGIN X *)(* END X *)", "X").is_err()
        );
    }
}
