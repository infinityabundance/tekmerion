//! Native port of `research/experiments/xcii684/recheck_reserve_scope.py`
//! (T11.131.7g). Read-only over public inputs; never opens a proof path.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::classify_reserve;
use crate::tools::measurement_util::{read_json_str_py_loose, PValue};
use crate::tools::reserve_scope;
use crate::tools::sealed_common::json_indent2_sorted;
use crate::tools::sha256;

pub const RESERVE_REL: &str = "research/axis-a/sealed-reserve.json";
pub const CLASSIFY_SCRIPT_REL: &str = "research/experiments/xcii678/classify_reserve.py";
pub const WITNESSES_REL: &str = "research/axis-a/reserve-shape-witnesses.json";
pub const OUT_REL: &str = "research/experiments/xcii684/reserve-scope-recheck.json";
pub const MAX_TARGETS: usize = 4;

fn reserve_path_label(root: &Path) -> String {
    let resolved = crate::tools::gov_util::realpath_py(&root.join(RESERVE_REL));
    let root_real = crate::tools::gov_util::realpath_py(root);
    match resolved.strip_prefix(&root_real) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => root.join(RESERVE_REL).to_string_lossy().into_owned(),
    }
}

pub fn build_recheck(root: &Path) -> Result<PValue, String> {
    let reserve_path = root.join(RESERVE_REL);
    let reserve_raw = fs::read(&reserve_path)
        .map_err(|error| format!("cannot read {}: {error}", reserve_path.display()))?;
    let reserve_text = String::from_utf8_lossy(&reserve_raw).into_owned();
    let reserve = read_json_str_py_loose(&reserve_text)?;
    let witness_path = root.join(WITNESSES_REL);
    let witness_raw = fs::read(&witness_path)
        .map_err(|error| format!("cannot read {}: {error}", witness_path.display()))?;
    let witness_doc = reserve_scope::load_witnesses(root, Some(&witness_path))?;
    let classify_path = root.join(CLASSIFY_SCRIPT_REL);
    let classification = classify_reserve::build_classification(
        root,
        &reserve_path,
        Some(&reserve_path_label(root)),
    )?;

    let classification_rows = classification
        .get("rows")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "classification rows missing".to_string())?
        .to_vec();
    let mut rows_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for row in &classification_rows {
        if let Some(task) = row.get_str("task") {
            rows_by_task.insert(task.to_string(), row.clone());
        }
    }
    let (in_scope_ids, evaluated) =
        reserve_scope::filter_in_scope(&classification_rows, &witness_doc, root);
    let selected_ids =
        reserve_scope::select_reserve(&classification_rows, &witness_doc, MAX_TARGETS, root)?;
    if !selected_ids.is_empty() {
        reserve_scope::require_witnesses(&selected_ids, &rows_by_task, &witness_doc, root)?;
    }
    let _ = in_scope_ids;
    let mut evaluated_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for row in &evaluated {
        if let Some(task) = row.get_str("task") {
            evaluated_by_task.insert(task.to_string(), row.clone());
        }
    }

    let tasks: Vec<String> = reserve
        .get("tasks")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "reserve tasks missing".to_string())?
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();
    let mut sorted_tasks = tasks.clone();
    sorted_tasks.sort();
    let mut rows: Vec<PValue> = Vec::new();
    let mut counts_by_class: BTreeMap<String, i64> = BTreeMap::new();
    let mut witness_present_count = 0i64;
    let mut witness_absent_count = 0i64;
    for task in &sorted_tasks {
        let row = rows_by_task
            .get(task)
            .ok_or_else(|| format!("missing classification row for {task}"))?;
        let evaluation = evaluated_by_task
            .get(task)
            .ok_or_else(|| format!("missing evaluation row for {task}"))?;
        let shape_class = row.get_str("query_shape_class").unwrap_or("").to_string();
        let witness_present = evaluation.get_bool("witness_present") == Some(true);
        let in_scope = evaluation.get_bool("in_scope") == Some(true);
        *counts_by_class.entry(shape_class.clone()).or_insert(0) += 1;
        if witness_present {
            witness_present_count += 1;
        } else {
            witness_absent_count += 1;
        }
        rows.push(PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str(row.get_str("arch").unwrap_or(""))),
            ("op", PValue::str(row.get_str("op").unwrap_or(""))),
            ("family", PValue::str(row.get_str("family").unwrap_or(""))),
            ("shape_class", PValue::str(shape_class)),
            ("witness_present", PValue::Bool(witness_present)),
            ("in_scope", PValue::Bool(in_scope)),
            (
                "reason",
                PValue::str(evaluation.get_str("reason").unwrap_or("")),
            ),
        ]));
    }

    let mut classes: Vec<String> = rows
        .iter()
        .filter_map(|row| row.get_str("shape_class").map(|s| s.to_string()))
        .collect();
    classes.sort();
    classes.dedup();
    let mut class_summary_members: Vec<(String, PValue)> = Vec::new();
    for name in &classes {
        let info = reserve_scope::evaluate_class(name, &witness_doc, root);
        class_summary_members.push((
            name.clone(),
            PValue::obj(vec![
                (
                    "witness_present",
                    PValue::Bool(info.get_bool("witness_present") == Some(true)),
                ),
                (
                    "valid_witness_count",
                    PValue::int(info.get_i64("valid_witness_count").unwrap_or(0)),
                ),
                (
                    "arches",
                    info.get("arches")
                        .cloned()
                        .unwrap_or(PValue::Arr(Vec::new())),
                ),
                ("reason", PValue::str(info.get_str("reason").unwrap_or(""))),
            ]),
        ));
    }

    let mut in_scope_actual: Vec<String> = rows
        .iter()
        .filter(|row| row.get_bool("in_scope") == Some(true))
        .filter_map(|row| row.get_str("task").map(|s| s.to_string()))
        .collect();
    in_scope_actual.sort();
    let spend_statement = if in_scope_actual.is_empty() {
        "no reserve spend is permitted until a frozen constructor has a kernel-checked witness for a remaining typed query shape; no spend is made".to_string()
    } else {
        format!(
            "{} in-scope reserve id(s) may be selected by research/sealed/reserve3/select_reserve3.py up to cap 4",
            in_scope_actual.len()
        )
    };
    let by_class = PValue::Obj(
        counts_by_class
            .iter()
            .map(|(k, v)| (k.clone(), PValue::int(*v)))
            .collect(),
    );
    let witness_schema = witness_doc.get("schema").cloned().unwrap_or(PValue::Null);
    let reserve_size = reserve.get("size").cloned().unwrap_or(PValue::Null);
    let reserve_task_sha = reserve.get("sha256").cloned().unwrap_or(PValue::Null);
    let classify_raw = fs::read(&classify_path)
        .map_err(|error| format!("cannot read {}: {error}", classify_path.display()))?;
    Ok(PValue::obj(vec![
        (
            "schema",
            PValue::str("tekmerion.xcii684.reserve-scope-recheck/v1"),
        ),
        (
            "generated_for",
            PValue::str("T11.110.1 (XCII.684) mechanical shape-tested reserve rule"),
        ),
        (
            "generated_by",
            PValue::str("research/experiments/xcii684/recheck_reserve_scope.py"),
        ),
        (
            "method",
            PValue::str("Re-run the XCII.678 public-query-shape classifier on the current active reserve (research/axis-a/sealed-reserve.json) with the proof-open audit guard installed, then apply tools/reserve_scope.py against research/axis-a/reserve-shape-witnesses.json. A row is in scope only if its typed query shape has a valid kernel-checked witness in the canonical witness document; no human proof was opened or read."),
        ),
        (
            "rule",
            PValue::str("A reserve id is in scope only if the frozen constructor has a kernel-checked success on at least one exposed target or private/dev-corpus routine of the same typed query shape, verified fail-closed against the cited verdict receipt."),
        ),
        (
            "inputs",
            PValue::obj(vec![
                (
                    "reserve",
                    PValue::obj(vec![
                        ("path", PValue::str(RESERVE_REL)),
                        ("file_sha256", PValue::str(sha256::hex(&reserve_raw))),
                        ("size", reserve_size),
                        ("task_list_sha256", reserve_task_sha),
                    ]),
                ),
                (
                    "witnesses",
                    PValue::obj(vec![
                        ("path", PValue::str(WITNESSES_REL)),
                        ("file_sha256", PValue::str(sha256::hex(&witness_raw))),
                        ("schema", witness_schema),
                    ]),
                ),
                (
                    "classifier",
                    PValue::obj(vec![
                        ("path", PValue::str(CLASSIFY_SCRIPT_REL)),
                        (
                            "file_sha256",
                            PValue::str(sha256::hex(&classify_raw)),
                        ),
                    ]),
                ),
            ]),
        ),
        ("scope_classes", PValue::Obj(class_summary_members)),
        (
            "counts",
            PValue::obj(vec![
                ("total", PValue::int(rows.len() as i64)),
                ("witness_present", PValue::int(witness_present_count)),
                ("witness_absent", PValue::int(witness_absent_count)),
                ("in_scope", PValue::int(in_scope_actual.len() as i64)),
                (
                    "out_of_scope",
                    PValue::int((rows.len() - in_scope_actual.len()) as i64),
                ),
                ("by_class", by_class),
            ]),
        ),
        (
            "in_scope_ids_sorted",
            PValue::Arr(
                in_scope_actual
                    .iter()
                    .map(|s| PValue::str(s.clone()))
                    .collect(),
            ),
        ),
        (
            "selected_ids",
            PValue::Arr(selected_ids.iter().map(|s| PValue::str(s.clone())).collect()),
        ),
        ("spend_permitted", PValue::Bool(!in_scope_actual.is_empty())),
        ("spend_statement", PValue::str(spend_statement)),
        ("rows", PValue::Arr(rows)),
    ]))
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    let mut write = false;
    let mut out: PathBuf = root.join(OUT_REL);
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        match flag {
            "--write" => write = true,
            "--out" => {
                let value = if let Some(v) = inline {
                    v
                } else {
                    i += 1;
                    match argv.get(i) {
                        Some(v) => v.clone(),
                        None => {
                            eprintln!("recheck_reserve_scope.py: error: argument --out: expected one argument");
                            return 2;
                        }
                    }
                };
                out = PathBuf::from(value);
            }
            "-h" | "--help" => {
                println!("usage: recheck_reserve_scope.py [-h] [--write] [--out OUT]");
                return 0;
            }
            other => {
                eprintln!("recheck_reserve_scope.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let document = match build_recheck(root) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&document);
    if write {
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(error) = fs::write(&out, text.as_bytes()) {
            eprintln!("{error}");
            return 1;
        }
        let resolved = crate::tools::gov_util::realpath_py(&out);
        let root_real = crate::tools::gov_util::realpath_py(root);
        match resolved.strip_prefix(&root_real) {
            Ok(rest) => println!("wrote {}", rest.to_string_lossy().replace('\\', "/")),
            Err(_) => {
                eprintln!(
                    "recheck_reserve_scope.py: output outside repository: {}",
                    out.display()
                );
                return 1;
            }
        }
    }
    let counts = document.get("counts").cloned().unwrap_or(PValue::Null);
    println!(
        "counts total={} witness_present={} witness_absent={} in_scope={} out_of_scope={}",
        counts.get_i64("total").unwrap_or(0),
        counts.get_i64("witness_present").unwrap_or(0),
        counts.get_i64("witness_absent").unwrap_or(0),
        counts.get_i64("in_scope").unwrap_or(0),
        counts.get_i64("out_of_scope").unwrap_or(0)
    );
    if let Some(by_class) = counts.get("by_class").and_then(PValue::as_obj) {
        let mut items: Vec<(&String, &PValue)> = by_class.iter().map(|(k, v)| (k, v)).collect();
        items.sort_by(|a, b| a.0.cmp(b.0));
        for (name, value) in items {
            println!("class {name} count={}", value.as_i64().unwrap_or(0));
        }
    }
    let join_ids = |key: &str| -> String {
        document
            .get(key)
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default()
    };
    println!("in_scope_ids_sorted {}", join_ids("in_scope_ids_sorted"));
    println!("selected_ids {}", join_ids("selected_ids"));
    println!(
        "spend_permitted {}",
        if document.get_bool("spend_permitted") == Some(true) {
            "true"
        } else {
            "false"
        }
    );
    println!(
        "spend_statement {}",
        document.get_str("spend_statement").unwrap_or("")
    );
    println!("recheck_sha256 {}", sha256::hex(text.as_bytes()));
    0
}
