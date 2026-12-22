//! Native port of `research/sealed/reserve3/select_reserve3.py`
//! (T11.131.6b). **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::classify_reserve;
use crate::tools::measurement_util::PValue;
use crate::tools::reserve_scope;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const MAX_TARGETS: usize = 4;
pub const SELECTION_RULE: &str = "Take sorted active reserve ids whose typed query shape has a valid kernel-checked witness (exposed target or private/dev-corpus routine of the same typed query shape), up to 4 targets; if none, do not spend.";

pub fn build_selection(root: &Path) -> Result<PValue, String> {
    let reserve_path = root.join("research/axis-a/sealed-reserve.json");
    let reserve_raw = read_bytes(&reserve_path)?;
    let reserve: PValue = crate::tools::json::parse_exact(&reserve_raw)
        .map(|doc| PValue::from_json(&doc))
        .map_err(|e| format!("reserve JSON error: {e}"))?;
    let witness_path = root.join("research/axis-a/reserve-shape-witnesses.json");
    let witness_raw = read_bytes(&witness_path)?;
    let witness_doc = reserve_scope::load_witnesses(root, Some(&witness_path))?;
    let classification = classify_reserve::build_classification(
        root,
        &reserve_path,
        Some("research/axis-a/sealed-reserve.json"),
    )?;
    let rows = match classification.get("rows").and_then(PValue::as_arr) {
        Some(items) => items.to_vec(),
        None => return Err("classification rows missing".to_string()),
    };
    let mut rows_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for row in &rows {
        if let Some(task) = row.get_str("task") {
            rows_by_task.insert(task.to_string(), row.clone());
        }
    }
    let active: BTreeSet<String> = reserve
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let row_tasks: BTreeSet<String> = rows_by_task.keys().cloned().collect();
    if row_tasks != active {
        return Err("classification rows do not match active reserve ids".to_string());
    }
    let (in_scope_ids, _evaluated) = reserve_scope::filter_in_scope(&rows, &witness_doc, root);
    let selected = reserve_scope::select_reserve(&rows, &witness_doc, MAX_TARGETS, root)?;
    if !selected.is_empty() {
        reserve_scope::require_witnesses(&selected, &rows_by_task, &witness_doc, root)?;
    }
    for task in &selected {
        if !active.contains(task) {
            return Err(format!("selected task not in active reserve: {task}"));
        }
    }
    for task in &selected {
        let row = rows_by_task
            .get(task)
            .ok_or_else(|| format!("missing row for {task}"))?;
        let evaluation = reserve_scope::evaluate_candidate(row, &witness_doc, root);
        if evaluation.get_bool("in_scope") != Some(true) {
            return Err(format!(
                "refusing to select {task} without a valid kernel-checked witness: {}",
                evaluation.get_str("reason").unwrap_or("")
            ));
        }
    }
    let scope_path = root.join("tools/reserve_scope.py");
    let scope_sha =
        sha256_file(&scope_path).map_err(|e| format!("tools/reserve_scope.py unreadable: {e}"))?;
    let reserve_sha = reserve.get("sha256").cloned().unwrap_or(PValue::Null);
    let reserve_size = reserve.get("size").cloned().unwrap_or(PValue::Null);
    let spend_permitted = !selected.is_empty();
    let spend_statement = if !spend_permitted {
        "no reserve spend is permitted until a frozen constructor has a kernel-checked witness for a remaining typed query shape; no spend is made".to_string()
    } else {
        format!("{} witness-backed reserve id(s) selected", selected.len())
    };
    Ok(PValue::obj(vec![
        (
            "schema",
            PValue::str("tekmerion.xcii684.reserve3-selection/v1"),
        ),
        (
            "generated_by",
            PValue::str("research/sealed/reserve3/select_reserve3.py"),
        ),
        ("population", PValue::str("reserve3")),
        ("scope_module", PValue::str("tools/reserve_scope.py")),
        ("scope_module_sha256", PValue::str(scope_sha)),
        (
            "witness_path",
            PValue::str("research/axis-a/reserve-shape-witnesses.json"),
        ),
        ("witness_sha256", PValue::str(sha256::hex(&witness_raw))),
        (
            "reserve_path",
            PValue::str("research/axis-a/sealed-reserve.json"),
        ),
        (
            "reserve_file_sha256",
            PValue::str(sha256::hex(&reserve_raw)),
        ),
        ("reserve_task_list_sha256", reserve_sha),
        ("reserve_size", reserve_size),
        (
            "selection_rule",
            PValue::obj(vec![
                ("rule", PValue::str(SELECTION_RULE)),
                ("max_targets", PValue::int(MAX_TARGETS as i64)),
                ("ordering", PValue::str("selected ids sorted by task id")),
                ("requires_kernel_checked_witness", PValue::Bool(true)),
                (
                    "selector",
                    PValue::str("research/sealed/reserve3/select_reserve3.py"),
                ),
            ]),
        ),
        (
            "in_scope_ids_sorted",
            PValue::Arr(
                in_scope_ids
                    .iter()
                    .map(|s| PValue::str(s.clone()))
                    .collect(),
            ),
        ),
        (
            "selected_task_ids",
            PValue::Arr(selected.iter().map(|s| PValue::str(s.clone())).collect()),
        ),
        ("spend_permitted", PValue::Bool(spend_permitted)),
        ("spend_statement", PValue::str(spend_statement)),
    ]))
}

fn collect_objects(dir: &Path, name: &str, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if path.file_name().map(|n| n == "proofs").unwrap_or(false) {
                continue;
            }
            collect_objects(&path, name, out);
        } else if kind.is_file() && path.file_name().map(|n| n == name).unwrap_or(false) {
            out.push(path);
        }
    }
}

fn derive_paths(
    root: &Path,
    task: &str,
    hash_spec: bool,
) -> Result<(String, PathBuf, PathBuf, Option<String>), String> {
    let parts: Vec<&str> = task.split('.').collect();
    if parts.len() != 3 {
        return Err(format!("malformed task id: {task}"));
    }
    let arch = parts[0];
    let base = parts[1];
    if arch != "arm" && arch != "x86" {
        return Err(format!("unsupported arch in task id: {task}"));
    }
    let s2n = root.join(".bench/s2n-bignum");
    let mut objects: Vec<PathBuf> = Vec::new();
    collect_objects(&s2n.join(arch), &format!("{base}.o"), &mut objects);
    objects.sort_by(|a, b| {
        a.to_string_lossy()
            .replace('\\', "/")
            .cmp(&b.to_string_lossy().replace('\\', "/"))
    });
    if objects.len() != 1 {
        let list = objects
            .iter()
            .map(|p| format!("PosixPath('{}')", p.to_string_lossy()))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "expected exactly one object for {task}, found {}: [{list}]",
            objects.len()
        ));
    }
    let object_path = objects.remove(0);
    let spec_path = s2n.join(arch).join("proofs").join(format!("{base}.ml"));
    if !spec_path.is_file() {
        return Err(format!(
            "proof path not found for {task}: {}",
            spec_path.display()
        ));
    }
    let spec_sha = if hash_spec {
        Some(sha256_file(&spec_path)?)
    } else {
        None
    };
    Ok((arch.to_string(), object_path, spec_path, spec_sha))
}

fn rel_resolved(root: &Path, path: &Path) -> Result<String, String> {
    let resolved = crate::tools::gov_util::realpath_py(path);
    let root_real = crate::tools::gov_util::realpath_py(root);
    resolved
        .strip_prefix(&root_real)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .map_err(|_| format!("path outside repository: {}", path.display()))
}

fn build_targets(root: &Path, selection: &PValue, hash_spec: bool) -> Result<PValue, String> {
    let selected: Vec<String> = selection
        .get("selected_task_ids")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    if selected.is_empty() {
        let statement = selection
            .get_str("spend_statement")
            .unwrap_or("no witness-backed reserve id selected");
        return Err(format!(
            "reserve3 selector: refusing to build spend targets: {statement}"
        ));
    }
    let mut targets: Vec<PValue> = Vec::new();
    for task in &selected {
        let (arch, object_path, spec_path, spec_sha) = derive_paths(root, task, hash_spec)?;
        targets.push(PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str(arch)),
            ("object", PValue::str(rel_resolved(root, &object_path)?)),
            ("object_sha256", PValue::str(sha256_file(&object_path)?)),
            ("spec", PValue::str(rel_resolved(root, &spec_path)?)),
            (
                "spec_sha256",
                spec_sha
                    .clone()
                    .map(PValue::str)
                    .unwrap_or(PValue::Null),
            ),
            (
                "spec_hash_note",
                PValue::str(if spec_sha.is_some() {
                    "spec_sha256 computed by hash-only streaming"
                } else {
                    "not hashed (proof access is locked; run under tools/proof_access.py unlock-run with a logged record if required)"
                }),
            ),
        ]));
    }
    let mut document = selection.clone();
    document.set("targets", PValue::Arr(targets));
    Ok(document)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write_targets = false;
    let mut out = root.join("research/sealed/reserve3/targets.json");
    let mut hash_specs = false;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--write-targets" => write_targets = true,
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("select_reserve3: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "--hash-specs" => hash_specs = true,
            "-h" | "--help" => {
                println!(
                    "usage: select_reserve3 [-h] [--write-targets] [--out OUT] [--hash-specs]"
                );
                return 0;
            }
            other => {
                eprintln!("select_reserve3: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let selection = match build_selection(&root) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let ids = |key: &str| -> String {
        selection
            .get(key)
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default()
    };
    println!("selected_task_ids {}", ids("selected_task_ids"));
    println!("in_scope_ids_sorted {}", ids("in_scope_ids_sorted"));
    println!(
        "spend_permitted {}",
        if selection.get_bool("spend_permitted") == Some(true) {
            "true"
        } else {
            "false"
        }
    );
    println!(
        "spend_statement {}",
        selection.get_str("spend_statement").unwrap_or("")
    );
    if write_targets {
        if ids("selected_task_ids").is_empty() {
            println!("refusing to write targets.json: no witness-backed reserve id");
            return 3;
        }
        let document = match build_targets(&root, &selection, hash_specs) {
            Ok(doc) => doc,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        let text = json_indent2_sorted(&document);
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(error) = fs::write(&out, text.as_bytes()) {
            eprintln!("select_reserve3: {error}");
            return 1;
        }
        match rel_resolved(&root, &out) {
            Ok(rel) => println!("wrote {rel}"),
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        }
        println!("targets_sha256 {}", sha256::hex(text.as_bytes()));
    }
    0
}
