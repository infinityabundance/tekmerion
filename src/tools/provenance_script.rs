//! Native helpers replacing the inline Python in
//! `tools/provenance_figures.sh` and `tools/provenance_profiles.sh`
//! (T11.131.8). **Not on the verdict path.**
//!
//! * `provenance-figures` prints the per-task provenance prose figures.
//! * `provenance-profiles` generates/checks the `inference_profiles` block of
//!   `research/receipts/xcii22-provenance-audit.json`.
//!
//! Output formatting, JSON serialisation and failure messages match the
//! previous inline helpers.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::gov_util;
use crate::tools::measurement_util::{py_float_repr, py_round, read_json_py, PValue};
use crate::tools::sha256;

fn option(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == key)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn py_str_value(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Int(value)) => value.to_string(),
        Some(PValue::UInt(value)) => value.to_string(),
        Some(PValue::Float(value)) => py_float_repr(*value),
        Some(PValue::Str(text)) => text.clone(),
        Some(other) => other.dumps_compact(false, true),
    }
}

fn required<'a>(value: &'a PValue, key: &str, context: &str) -> Result<&'a PValue, (i32, String)> {
    value
        .get(key)
        .ok_or_else(|| (1, format!("{context}: missing key {key:?}")))
}

fn required_str(value: &PValue, key: &str, context: &str) -> Result<String, (i32, String)> {
    required(value, key, context)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| (1, format!("{context}: key {key:?} is not a string")))
}

fn required_num(value: &PValue, key: &str, context: &str) -> Result<f64, (i32, String)> {
    required(value, key, context)?
        .as_f64()
        .ok_or_else(|| (1, format!("{context}: key {key:?} is not a number")))
}

fn required_int(value: &PValue, key: &str, context: &str) -> Result<i64, (i32, String)> {
    required(value, key, context)?
        .as_i64()
        .ok_or_else(|| (1, format!("{context}: key {key:?} is not an integer")))
}

fn array_items<'a>(value: &'a PValue, context: &str) -> Result<&'a [PValue], (i32, String)> {
    value
        .as_arr()
        .ok_or_else(|| (1, format!("{context}: expected a JSON array")))
}

// ---------------------------------------------------------------------------
// provenance_figures
// ---------------------------------------------------------------------------

pub fn figures(args: &[String]) -> i32 {
    let Some(json_path) = option(args, "--json") else {
        eprintln!("script_support: provenance-figures needs --json");
        return 2;
    };
    let want = option(args, "--task").unwrap_or_default();
    let audit = match read_json_py(Path::new(&json_path)) {
        Ok(audit) => audit,
        Err(error) => {
            eprintln!("provenance-figures: {error}");
            return 1;
        }
    };

    let mut profiles: BTreeMap<String, &PValue> = BTreeMap::new();
    if let Some(profile_block) = audit.get("inference_profiles") {
        if let Some(items) = profile_block.get("tasks").and_then(PValue::as_arr) {
            for profile in items {
                if let Some(task) = profile.get("task").and_then(PValue::as_str) {
                    profiles.insert(task.to_string(), profile);
                }
            }
        }
    }

    let all_tasks: &[PValue] = audit.get("tasks").and_then(PValue::as_arr).unwrap_or(&[]);
    let selected: Vec<&PValue> = if want.is_empty() {
        all_tasks.iter().collect()
    } else {
        let filtered: Vec<&PValue> = all_tasks
            .iter()
            .filter(|task| task.get("task").and_then(PValue::as_str) == Some(want.as_str()))
            .collect();
        if filtered.is_empty() {
            eprintln!(
                "no such task {} (audit has {} tasks)",
                gov_util::py_repr(&want),
                all_tasks.len()
            );
            return 1;
        }
        filtered
    };

    for task_entry in selected {
        let task = task_entry.get("task").and_then(PValue::as_str);
        println!("{}", py_str_value(task_entry.get("task")));
        for (label, key) in [
            ("  provenance:       ", "provenance"),
            ("  own_upstream:     ", "own_upstream"),
            ("  own_run:          ", "own_run"),
            ("  other_file:       ", "other_file"),
            ("  other_run:        ", "other_run"),
            ("  nontrivial_lines: ", "nontrivial_lines"),
            ("  answer_sha256:    ", "answer_sha256"),
        ] {
            println!("{label}{}", py_str_value(task_entry.get(key)));
        }
        if let Some(task) = task {
            if let Some(profile) = profiles.get(task) {
                let h = profile
                    .get("human_body")
                    .and_then(PValue::as_i64)
                    .unwrap_or(0);
                let g = profile
                    .get("generated_body")
                    .and_then(PValue::as_i64)
                    .unwrap_or(0);
                println!("  human_body:       {h}");
                println!("  generated_body:   {g}");
                println!("  abs_diff:         {:+}", g - h);
                let ratio = if h == 0 {
                    f64::INFINITY
                } else {
                    g as f64 / h as f64
                };
                println!("  ratio:            {:.6}", ratio);
                println!(
                    "  classification:   {}",
                    py_str_value(profile.get("classification"))
                );
                println!(
                    "  solver:           {}",
                    py_str_value(profile.get("solver"))
                );
            }
        }
        println!();
    }
    0
}

// ---------------------------------------------------------------------------
// provenance_profiles
// ---------------------------------------------------------------------------

const PRIM: [&str; 10] = [
    "REFL",
    "TRANS",
    "MK_COMB",
    "ABS",
    "BETA",
    "ASSUME",
    "EQ_MP",
    "DEDUCT_ANTISYM_RULE",
    "INST_TYPE",
    "INST",
];
const ALL_RULES: [&str; 13] = [
    "REFL",
    "TRANS",
    "MK_COMB",
    "ABS",
    "BETA",
    "ASSUME",
    "EQ_MP",
    "DEDUCT_ANTISYM_RULE",
    "INST_TYPE",
    "INST",
    "NEW_AXIOM",
    "NEW_BASIC_DEFINITION",
    "NEW_BASIC_TYPE_DEFINITION",
];
const TOL: f64 = 0.05;
const SOLVER_NONE: [&str; 2] = [
    "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT",
    "arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT",
];

type PResult<T> = Result<T, (i32, String)>;

fn fail(msg: impl Into<String>) -> (i32, String) {
    (2, msg.into())
}

fn index_unique(items: &[PValue], source: &str) -> PResult<Vec<(String, PValue)>> {
    let mut out: Vec<(String, PValue)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for item in items {
        let tid = item.get("task").and_then(PValue::as_str).unwrap_or("");
        if tid.is_empty() {
            return Err(fail(format!("{source}: entry without a task id")));
        }
        if !seen.insert(tid.to_string()) {
            return Err(fail(format!(
                "{source}: duplicate task id {}",
                gov_util::py_repr(tid)
            )));
        }
        out.push((tid.to_string(), item.clone()));
    }
    Ok(out)
}

fn sort_pairs(mut items: Vec<(f64, String)>) -> Vec<(f64, String)> {
    items.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });
    items
}

fn pair_entry(pairs: &[(f64, String)]) -> (f64, String) {
    pairs.first().cloned().unwrap_or((f64::NAN, String::new()))
}

fn pair_last(pairs: &[(f64, String)]) -> (f64, String) {
    pairs.last().cloned().unwrap_or((f64::NAN, String::new()))
}

fn opt_pair_pair(pairs: &[(f64, String)], first: bool) -> (PValue, PValue) {
    if pairs.is_empty() {
        (PValue::Null, PValue::Null)
    } else if first {
        let (value, task) = pair_entry(pairs);
        (PValue::Float(value), PValue::Str(task))
    } else {
        let (value, task) = pair_last(pairs);
        (PValue::Float(value), PValue::Str(task))
    }
}

fn profiles_main(args: &[String]) -> PResult<i32> {
    let audit_path = option(args, "--audit").ok_or_else(|| fail("missing --audit"))?;
    let meas_path = option(args, "--measurements").ok_or_else(|| fail("missing --measurements"))?;
    let mode = option(args, "--mode").unwrap_or_else(|| "--check".to_string());

    if !Path::new(&meas_path).exists() {
        return Err(fail(format!(
            "measurement file not found: {meas_path}\n  \
             The profile block needs a real kernel run; refusing to invent one.\n  \
             Set TEKMERION_PROFILE_MEASUREMENTS or run the XCII.27 measurement."
        )));
    }
    let meas_bytes =
        fs::read(&meas_path).map_err(|error| (1, format!("cannot read {meas_path}: {error}")))?;
    let meas_text = String::from_utf8(meas_bytes.clone())
        .map_err(|error| (1, format!("measurement file is not UTF-8: {error}")))?;
    let measurements = read_json_py(Path::new(&meas_path))
        .map_err(|error| (1, format!("cannot parse measurement file: {error}")))?;
    let _ = meas_text;
    let mut audit = read_json_py(Path::new(&audit_path))
        .map_err(|error| (1, format!("cannot parse audit {audit_path}: {error}")))?;

    let events_path = Path::new(&audit_path)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("supersession-events.json");
    let mut event_tasks: BTreeSet<String> = BTreeSet::new();
    if events_path.exists() {
        let events = read_json_py(&events_path).map_err(|error| {
            (
                1,
                format!("cannot parse {}: {error}", events_path.display()),
            )
        })?;
        if let Some(list) = events.get("events").and_then(PValue::as_arr) {
            for event in list {
                let task = event
                    .get("task")
                    .and_then(PValue::as_str)
                    .ok_or_else(|| (1, "event entry without task".to_string()))?;
                event_tasks.insert(task.to_string());
            }
        }
    }

    let measurement_items = array_items(&measurements, "measurement file")?;
    let by_task_vec = index_unique(measurement_items, "measurement file")?;
    let by_task: BTreeMap<&str, &PValue> = by_task_vec
        .iter()
        .map(|(tid, value)| (tid.as_str(), value))
        .collect();
    let audit_tasks = audit
        .get("tasks")
        .ok_or_else(|| (1, "provenance audit: missing tasks".to_string()))?;
    let audit_task_items = array_items(audit_tasks, "provenance audit")?;
    let audit_task_vec = index_unique(audit_task_items, "provenance audit")?;
    let audit_task_set: BTreeSet<&str> =
        audit_task_vec.iter().map(|(tid, _)| tid.as_str()).collect();
    let accepted = audit_task_vec.len()
        - event_tasks
            .iter()
            .filter(|task| audit_task_set.contains(task.as_str()))
            .count();

    let mut tasks: Vec<PValue> = Vec::new();
    let mut unmeasured: Vec<PValue> = Vec::new();
    for (tid, t) in &audit_task_vec {
        if event_tasks.contains(tid) {
            continue;
        }
        let provenance = required_str(t, "provenance", tid)?;
        let Some(m) = by_task.get(tid.as_str()) else {
            unmeasured.push(PValue::obj(vec![
                ("task", PValue::Str(tid.clone())),
                ("provenance", PValue::Str(provenance.clone())),
                ("classification", PValue::Str(provenance)),
                (
                    "classification_source",
                    PValue::Str("token-level-detector".to_string()),
                ),
                ("measured", PValue::Bool(false)),
                (
                    "note",
                    PValue::Str(
                        "not measured; no kernel profile is claimed for this task".to_string(),
                    ),
                ),
            ]));
            continue;
        };
        let m_answer = m.get("answer_sha256");
        let t_answer = t.get("answer_sha256");
        if m_answer != t_answer {
            return Err(fail(format!(
                "{tid}: measurement answer_sha256 {} != provenance record {}",
                py_str_value(m_answer),
                py_str_value(t_answer)
            )));
        }
        let hb_value = required(m, "human_body", tid)?.clone();
        let gb_value = required(m, "generated_body", tid)?.clone();
        let hb = hb_value
            .as_i64()
            .ok_or_else(|| (1, format!("{tid}: human_body is not an integer")))?;
        let gb = gb_value
            .as_i64()
            .ok_or_else(|| (1, format!("{tid}: generated_body is not an integer")))?;
        let human_rules = required(m, "human_rules", tid)?;
        let generated_rules = required(m, "generated_rules", tid)?;
        let human_primitive_total = required_int(m, "human_primitive_total", tid)?;
        let generated_primitive_total = required_int(m, "generated_primitive_total", tid)?;
        if human_primitive_total == 0 || generated_primitive_total == 0 {
            return Err((1, format!("{tid}: primitive total is zero")));
        }
        let mut hp_values: Vec<f64> = Vec::new();
        let mut gp_values: Vec<f64> = Vec::new();
        for rule in PRIM {
            let hnum = required_num(human_rules, rule, tid)?;
            let gnum = required_num(generated_rules, rule, tid)?;
            hp_values.push(py_round(hnum / human_primitive_total as f64, 9));
            gp_values.push(py_round(gnum / generated_primitive_total as f64, 9));
        }
        let mut tv = 0.0_f64;
        for index in 0..PRIM.len() {
            tv += (hp_values[index] - gp_values[index]).abs();
        }
        tv *= 0.5;
        let stored_distance = required_num(m, "histogram_distance", tid)?;
        if (tv - stored_distance).abs() > 1e-6 {
            return Err(fail(format!(
                "{tid}: stored histogram_distance disagrees with the rule counts"
            )));
        }
        let new_basic = required_int(human_rules, "NEW_BASIC_DEFINITION", tid)?;
        if human_primitive_total + new_basic != hb {
            return Err(fail(format!(
                "{tid}: human rule counts do not sum to the stamped body total"
            )));
        }
        let gen_basic = required_int(generated_rules, "NEW_BASIC_DEFINITION", tid)?;
        if generated_primitive_total + gen_basic != gb {
            return Err(fail(format!(
                "{tid}: generated rule counts do not sum to the stamped body total"
            )));
        }

        let mut human_rules_out: Vec<(String, PValue)> = Vec::new();
        let mut generated_rules_out: Vec<(String, PValue)> = Vec::new();
        for rule in ALL_RULES {
            human_rules_out.push((rule.to_string(), required(human_rules, rule, tid)?.clone()));
            generated_rules_out.push((
                rule.to_string(),
                required(generated_rules, rule, tid)?.clone(),
            ));
        }
        let mut human_props_out: Vec<(String, PValue)> = Vec::new();
        let mut generated_props_out: Vec<(String, PValue)> = Vec::new();
        for (index, rule) in PRIM.iter().enumerate() {
            human_props_out.push(((*rule).to_string(), PValue::Float(hp_values[index])));
            generated_props_out.push(((*rule).to_string(), PValue::Float(gp_values[index])));
        }
        let human_whole = required_num(m, "human_whole", tid)?;
        let generated_whole = required_num(m, "generated_whole", tid)?;
        if human_whole == 0.0 {
            return Err((1, format!("{tid}: human_whole is zero")));
        }
        let mut entry = PValue::obj(vec![
            ("task", PValue::Str(tid.clone())),
            ("provenance", PValue::Str(provenance.clone())),
            ("classification", PValue::Str(provenance)),
            (
                "classification_source",
                PValue::Str("token-level-detector".to_string()),
            ),
            ("measured", PValue::Bool(true)),
            ("arch", required(m, "arch", tid)?.clone()),
            ("answer_sha256", m_answer.cloned().unwrap_or(PValue::Null)),
            ("human_body", hb_value),
            ("generated_body", gb_value),
            (
                "human_whole",
                m.get("human_whole").cloned().unwrap_or(PValue::Null),
            ),
            (
                "generated_whole",
                m.get("generated_whole").cloned().unwrap_or(PValue::Null),
            ),
            (
                "total_ratio",
                PValue::Float(py_round(gb as f64 / hb as f64, 9)),
            ),
            (
                "whole_ratio",
                PValue::Float(py_round(generated_whole / human_whole, 9)),
            ),
            ("histogram_distance", PValue::Float(py_round(tv, 9))),
            ("near_identical_tolerance", PValue::Float(TOL)),
            ("shape_near_identical", PValue::Bool(tv <= TOL)),
            ("human_primitive_total", PValue::Int(human_primitive_total)),
            (
                "generated_primitive_total",
                PValue::Int(generated_primitive_total),
            ),
            ("human_rules", PValue::Obj(human_rules_out)),
            ("generated_rules", PValue::Obj(generated_rules_out)),
            ("human_proportions", PValue::Obj(human_props_out)),
            ("generated_proportions", PValue::Obj(generated_props_out)),
        ]);
        if SOLVER_NONE.contains(&tid.as_str()) {
            if let PValue::Obj(members) = &mut entry {
                members.push(("solver".to_string(), PValue::Str("none".to_string())));
                members.push((
                    "solver_source".to_string(),
                    PValue::Str("research/receipts/xcii26-inference-profile.md".to_string()),
                ));
            }
        }
        tasks.push(entry);
    }

    let measured_count = tasks.len();
    let tasks_ref: Vec<&PValue> = tasks.iter().collect();
    let by_provenance = |class: &str| -> Vec<&PValue> {
        tasks_ref
            .iter()
            .copied()
            .filter(|t| t.get("provenance").and_then(PValue::as_str) == Some(class))
            .collect()
    };
    let ported = by_provenance("ported");
    let structural = by_provenance("structural");
    let mixed = by_provenance("mixed");

    let tv_of = |items: &[&PValue]| -> Vec<(f64, String)> {
        sort_pairs(
            items
                .iter()
                .map(|t| {
                    (
                        t.get("histogram_distance")
                            .and_then(PValue::as_f64)
                            .unwrap_or(f64::NAN),
                        t.get("task")
                            .and_then(PValue::as_str)
                            .unwrap_or("")
                            .to_string(),
                    )
                })
                .collect(),
        )
    };
    let ratio_of = |items: &[&PValue]| -> Vec<(f64, String)> {
        sort_pairs(
            items
                .iter()
                .map(|t| {
                    (
                        t.get("total_ratio")
                            .and_then(PValue::as_f64)
                            .unwrap_or(f64::NAN),
                        t.get("task")
                            .and_then(PValue::as_str)
                            .unwrap_or("")
                            .to_string(),
                    )
                })
                .collect(),
        )
    };
    let tv_ported = tv_of(&ported);
    let tv_struct = tv_of(&structural);
    let tv_mixed = tv_of(&mixed);
    let r_ported = ratio_of(&ported);
    let r_struct = ratio_of(&structural);
    let r_mixed = ratio_of(&mixed);
    if tv_ported.is_empty() || tv_struct.is_empty() || r_ported.is_empty() || r_struct.is_empty() {
        return Err((1, "empty provenance comparison set".to_string()));
    }
    let tv_separates = pair_last(&tv_ported).0 < pair_entry(&tv_struct).0;
    let ratio_separates = pair_last(&r_ported).0 < pair_entry(&r_struct).0;

    let xs: Vec<f64> = ported
        .iter()
        .map(|t| {
            t.get("total_ratio")
                .and_then(PValue::as_f64)
                .unwrap_or(f64::NAN)
                - 1.0
        })
        .collect();
    let ys: Vec<f64> = ported
        .iter()
        .map(|t| {
            t.get("histogram_distance")
                .and_then(PValue::as_f64)
                .unwrap_or(f64::NAN)
        })
        .collect();
    if xs.is_empty() {
        return Err((1, "no ported tasks".to_string()));
    }
    let mx = xs.iter().sum::<f64>() / xs.len() as f64;
    let my = ys.iter().sum::<f64>() / ys.len() as f64;
    let mut numerator = 0.0_f64;
    for (x, y) in xs.iter().zip(ys.iter()) {
        numerator += (x - mx) * (y - my);
    }
    let mut denominator = 0.0_f64;
    for x in &xs {
        denominator += (x - mx) * (x - mx);
    }
    let slope = numerator / denominator;
    let intercept = my - slope * mx;
    let residual = |t: &PValue| -> f64 {
        let hd = t
            .get("histogram_distance")
            .and_then(PValue::as_f64)
            .unwrap_or(f64::NAN);
        let tr = t
            .get("total_ratio")
            .and_then(PValue::as_f64)
            .unwrap_or(f64::NAN);
        hd - (slope * (tr - 1.0) + intercept)
    };
    let port_res = ported
        .iter()
        .map(|t| residual(t).abs())
        .fold(f64::NEG_INFINITY, f64::max);
    let struct_res = structural
        .iter()
        .map(|t| residual(t).abs())
        .fold(f64::INFINITY, f64::min);
    let res_separates = port_res < struct_res;
    let near_ported = ported
        .iter()
        .filter(|t| t.get("shape_near_identical").and_then(PValue::as_bool) == Some(true))
        .count();
    let near_struct: Vec<String> = structural
        .iter()
        .filter(|t| t.get("shape_near_identical").and_then(PValue::as_bool) == Some(true))
        .map(|t| {
            t.get("task")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string()
        })
        .collect();
    let far_struct: Vec<String> = structural
        .iter()
        .filter(|t| t.get("shape_near_identical").and_then(PValue::as_bool) != Some(true))
        .map(|t| {
            t.get("task")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string()
        })
        .collect();

    let base = Path::new(&audit_path)
        .parent()
        .and_then(Path::parent)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let measurement_file = if meas_path.starts_with(&format!("{base}/")) {
        gov_util::relpath(Path::new(&meas_path), Path::new(&base))
            .to_string_lossy()
            .into_owned()
    } else {
        meas_path.clone()
    };
    let measurement_sha = sha256::hex(&meas_bytes);

    let tv_ported_min = pair_entry(&tv_ported);
    let tv_ported_max = pair_last(&tv_ported);
    let tv_struct_min = pair_entry(&tv_struct);
    let tv_struct_max = pair_last(&tv_struct);
    let r_ported_min = pair_entry(&r_ported);
    let r_ported_max = pair_last(&r_ported);
    let r_struct_min = pair_entry(&r_struct);
    let r_struct_max = pair_last(&r_struct);
    let tv_ported_max_task = tv_ported_max.1.clone();
    let tv_struct_min_task = tv_struct_min.1.clone();
    let unmeasured_count = unmeasured.len();
    let (tv_mixed_min, tv_mixed_min_task) = opt_pair_pair(&tv_mixed, true);
    let (tv_mixed_max, tv_mixed_max_task) = opt_pair_pair(&tv_mixed, false);
    let (r_mixed_min, r_mixed_min_task) = opt_pair_pair(&r_mixed, true);
    let (r_mixed_max, r_mixed_max_task) = opt_pair_pair(&r_mixed, false);

    let block = PValue::obj(vec![
        ("schema", PValue::Str("xcii28-main-tactic/v1".to_string())),
        (
            "receipt",
            PValue::Str("research/receipts/xcii28-main-tactic-count.md".to_string()),
        ),
        (
            "generated_by",
            PValue::Str("tools/provenance_profiles.sh".to_string()),
        ),
        ("kernel", PValue::Str(".bench/hol-light-hist".to_string())),
        (
            "instrument",
            PValue::Str(
                "fusion.ml instrumented with one counter per primitive rule \
                 (REFL, TRANS, MK_COMB, ABS, BETA, ASSUME, EQ_MP, DEDUCT_ANTISYM_RULE, \
                 INST_TYPE, INST) plus the three definitional extensions; total \
                 inference_count semantics are unchanged (XCII.27 validated the \
                 counters against the XCII.26 totals)"
                    .to_string(),
            ),
        ),
        (
            "scope",
            PValue::Str(
                "STAMP_INF_BODY: primitive inferences of the measured theorem alone. \
                 The body-start stamp is immediately before `let <theorem> =`; the \
                 body-end stamp is immediately after it, before the trailing \
                 _SUBROUTINE_CORRECT block. The generated answer is bound by a \
                 top-level `let <task>_emitted_tactic = ( <answer> );;` before the \
                 body start, so its eager helper proofs run before the stamp."
                    .to_string(),
            ),
        ),
        (
            "human_source",
            PValue::Str("the upstream s2n-bignum proof file, unchanged".to_string()),
        ),
        (
            "generated_source",
            PValue::Str(
                "emit/emit_x86 --mode answer inserted into the defining upstream file".to_string(),
            ),
        ),
        (
            "classification_source",
            PValue::Str(
                "token-level detector (src/tools/provenance.rs; ported_min_lcs_coverage=0.99, structural_max_lcs_coverage=0.88)"
                    .to_string(),
            ),
        ),
        (
            "profile_role",
            PValue::Str(
                "corroborating evidence recorded per task; this block does not assign \
                 provenance and does not convert the total ratio into an \
                 autonomous-synthesis verdict"
                    .to_string(),
            ),
        ),
        ("near_identical_tolerance", PValue::Float(TOL)),
        (
            "metrics",
            PValue::obj(vec![
                (
                    "total_ratio",
                    PValue::Str("generated_body / human_body; a padded copy inflates it".to_string()),
                ),
                (
                    "histogram_distance",
                    PValue::Str(
                        "total variation (0.5 * L1) between the normalised histograms of \
                         the ten primitive rules; insensitive to a global scale, not to \
                         additive padding"
                            .to_string(),
                    ),
                ),
                (
                    "shape_near_identical",
                    PValue::Str(
                        "histogram_distance <= near_identical_tolerance (evidence, not a verdict)"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        ("measurement_file", PValue::Str(measurement_file)),
        ("measurement_sha256", PValue::Str(measurement_sha)),
        (
            "measurement_scope_note",
            PValue::Str(
                "The measurement file is git-ignored (.bench/). This block is its \
                 committed image; --check fails if the image no longer matches a fresh \
                 generation from the current measurement file."
                    .to_string(),
            ),
        ),
        (
            "coverage",
            PValue::obj(vec![
                ("accepted", PValue::Int(accepted as i64)),
                ("measured", PValue::Int(measured_count as i64)),
                ("ported_measured", PValue::Int(ported.len() as i64)),
                (
                    "structural_measured",
                    PValue::Int(structural.len() as i64),
                ),
                ("mixed_measured", PValue::Int(mixed.len() as i64)),
                ("not_measured", PValue::Int(unmeasured.len() as i64)),
                (
                    "note",
                    PValue::Str(format!(
                        "{} tasks were measured at XCII.28 (ported {}, structural {}, \
                         mixed {}); {} accepted tasks were not measured. This block is \
                         corroborating evidence and does not assign provenance; XCII.37 \
                         classifies from the token-level measurement.",
                        measured_count,
                        ported.len(),
                        structural.len(),
                        mixed.len(),
                        unmeasured.len()
                    )),
                ),
            ]),
        ),
        (
            "separation",
            PValue::obj(vec![
                (
                    "histogram_distance",
                    PValue::obj(vec![
                        (
                            "metric",
                            PValue::Str(
                                "total variation over the ten primitive-rule proportions"
                                    .to_string(),
                            ),
                        ),
                        ("ported_min", PValue::Float(tv_ported_min.0)),
                        ("ported_min_task", PValue::Str(tv_ported_min.1)),
                        ("ported_max", PValue::Float(tv_ported_max.0)),
                        ("ported_max_task", PValue::Str(tv_ported_max.1.clone())),
                        ("structural_min", PValue::Float(tv_struct_min.0)),
                        ("structural_min_task", PValue::Str(tv_struct_min.1)),
                        ("structural_max", PValue::Float(tv_struct_max.0)),
                        ("structural_max_task", PValue::Str(tv_struct_max.1)),
                        ("mixed_min", tv_mixed_min),
                        ("mixed_min_task", tv_mixed_min_task),
                        ("mixed_max", tv_mixed_max),
                        ("mixed_max_task", tv_mixed_max_task),
                        ("separates", PValue::Bool(tv_separates)),
                        (
                            "near_identical_ported",
                            PValue::Int(near_ported as i64),
                        ),
                        (
                            "near_identical_structural",
                            PValue::Arr(
                                near_struct
                                    .into_iter()
                                    .map(PValue::Str)
                                    .collect::<Vec<_>>(),
                            ),
                        ),
                        (
                            "outside_tolerance_structural",
                            PValue::Arr(
                                far_struct
                                    .into_iter()
                                    .map(PValue::Str)
                                    .collect::<Vec<_>>(),
                            ),
                        ),
                        (
                            "witness",
                            PValue::obj(vec![
                                ("ported_task", PValue::Str(tv_ported_max_task.clone())),
                                ("structural_task", PValue::Str(tv_struct_min_task.clone())),
                                (
                                    "why",
                                    PValue::Str(
                                        "the smallest structural distance (`arm.bignum_mul_4_8`) \
                                         is above the largest ported distance on this sample"
                                            .to_string(),
                                    ),
                                ),
                            ]),
                        ),
                    ]),
                ),
                (
                    "total_ratio",
                    PValue::obj(vec![
                        ("ported_min", PValue::Float(r_ported_min.0)),
                        ("ported_min_task", PValue::Str(r_ported_min.1)),
                        ("ported_max", PValue::Float(r_ported_max.0)),
                        ("ported_max_task", PValue::Str(r_ported_max.1)),
                        ("structural_min", PValue::Float(r_struct_min.0)),
                        ("structural_min_task", PValue::Str(r_struct_min.1)),
                        ("structural_max", PValue::Float(r_struct_max.0)),
                        ("structural_max_task", PValue::Str(r_struct_max.1)),
                        ("mixed_min", r_mixed_min),
                        ("mixed_min_task", r_mixed_min_task),
                        ("mixed_max", r_mixed_max),
                        ("mixed_max_task", r_mixed_max_task),
                        ("separates", PValue::Bool(ratio_separates)),
                        (
                            "why",
                            PValue::Str(
                                "the two de-ported closes straddle the ported ratio range \
                                 (`arm.bignum_mul_4_8` at 0.946 below it, \
                                 `arm.bignum_sqr_4_8` at 2.497 above it), so the ratio alone \
                                 does not separate the classes"
                                    .to_string(),
                            ),
                        ),
                    ]),
                ),
                (
                    "exploratory_padding_residual",
                    PValue::obj(vec![
                        (
                            "fit",
                            PValue::Str(
                                "histogram_distance = a * (total_ratio - 1) + b, least squares on the 27 ported"
                                    .to_string(),
                            ),
                        ),
                        ("a", PValue::Float(py_round(slope, 9))),
                        ("b", PValue::Float(py_round(intercept, 9))),
                        (
                            "ported_abs_residual_max",
                            PValue::Float(py_round(port_res, 9)),
                        ),
                        (
                            "structural_abs_residual_min",
                            PValue::Float(py_round(struct_res, 9)),
                        ),
                        ("separates", PValue::Bool(res_separates)),
                        ("shipped", PValue::Bool(false)),
                        (
                            "why_not_shipped",
                            PValue::Str(
                                "post-hoc fit on the same 27 ported tasks with two de-ported \
                                 structural points; it is reported as an observation, not a guard"
                                    .to_string(),
                            ),
                        ),
                    ]),
                ),
                ("shipped_discriminator", PValue::Bool(false)),
                (
                    "conclusion",
                    PValue::Str(
                        "The kernel profile is recorded as corroboration. Under the \
                         main-tactic-only scope the 27 ported closes are tightly clustered \
                         (histogram distance <= 0.003), while the two de-ported closes \
                         `arm.bignum_mul_4_8` and `arm.bignum_sqr_4_8` sit outside that range. \
                         A guard is still not shipped: the token-level detector remains the \
                         classifier and the de-ported sample is small."
                            .to_string(),
                    ),
                ),
            ]),
        ),
        ("tasks", PValue::Arr(tasks)),
        ("unmeasured", PValue::Arr(unmeasured)),
    ]);

    match mode.as_str() {
        "--print" => {
            println!("{}", block.dumps_pretty(2, true, true));
            Ok(0)
        }
        "--write" => {
            if let PValue::Obj(members) = &mut audit {
                if let Some((_, existing)) = members
                    .iter_mut()
                    .find(|(key, _)| key == "inference_profiles")
                {
                    *existing = block;
                } else {
                    members.push(("inference_profiles".to_string(), block));
                }
            } else {
                return Err((1, "audit is not a JSON object".to_string()));
            }
            let text = format!("{}\n", audit.dumps_canonical(true));
            fs::write(&audit_path, text)
                .map_err(|error| (1, format!("cannot write {audit_path}: {error}")))?;
            println!(
                "wrote {audit_path}: {} measured, {} unmeasured, {} accepted",
                measured_count, unmeasured_count, accepted
            );
            Ok(0)
        }
        "--check" => {
            let current = match audit.get("inference_profiles") {
                None | Some(PValue::Null) => return Err(fail(
                    "inference_profiles block is missing; run the XCII.27 measurement and --write",
                )),
                Some(value) => value,
            };
            let block_sha = block
                .get("measurement_sha256")
                .and_then(PValue::as_str)
                .unwrap_or("");
            if current.get("measurement_sha256").and_then(PValue::as_str) != Some(block_sha) {
                return Err(fail(
                    "inference_profiles measurement_sha256 is stale: the committed \
                     block was not generated from this measurement file",
                ));
            }
            if current != &block {
                let mut keys: BTreeSet<String> = BTreeSet::new();
                if let PValue::Obj(members) = current {
                    for (key, _) in members {
                        keys.insert(key.clone());
                    }
                }
                if let PValue::Obj(members) = &block {
                    for (key, _) in members {
                        keys.insert(key.clone());
                    }
                }
                for key in keys {
                    if current.get(&key) != block.get(&key) {
                        return Err(fail(format!(
                            "inference_profiles block is stale at key {}; rerun --write",
                            gov_util::py_repr(&key)
                        )));
                    }
                }
                return Err(fail("inference_profiles block is stale; rerun --write"));
            }
            println!(
                "OK: inference_profiles is fresh ({} measured, {} unmeasured, {} accepted)",
                measured_count, unmeasured_count, accepted
            );
            Ok(0)
        }
        other => Err(fail(format!(
            "unknown mode {}; use --write, --check or --print",
            gov_util::py_repr(other)
        ))),
    }
}

pub fn profiles(args: &[String]) -> i32 {
    match profiles_main(args) {
        Ok(code) => code,
        Err((2, message)) => {
            eprintln!("provenance_profiles: {message}");
            2
        }
        Err((code, message)) => {
            eprintln!("{message}");
            code
        }
    }
}
