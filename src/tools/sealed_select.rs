//! Native ports of the deterministic sealed reserve selectors (T11.131.6):
//! * `research/sealed/reserve1/select_reserve1.py`
//! * `research/sealed/reserve2/select_reserve2.py`
//! **Not on the verdict path.**
//!
//! `research/sealed/population3/select_population3.py` and
//! `research/sealed/reserve3/select_reserve3.py` remain pending because they
//! depend on the unported `tools/select_sealed_targets.py` and
//! `tools/reserve_scope.py` / `research/experiments/xcii678/classify_reserve.py`
//! respectively.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

// ---------------------------------------------------------------------------
// reserve1/select_reserve1.py
// ---------------------------------------------------------------------------

pub const RESERVE1_FREEZE_COMMIT: &str = "90a6d8699e6bcc6bb3b997ad7eb8f9961cd0ea82";
pub const RESERVE1_SELECTION_RULE: &str = "Read the sorted task list of research/axis-a/sealed-reserve.json (the original 40-task protected, development-excluded evaluation reserve, v1). Take the first two ids prefixed 'arm.' and the first two ids prefixed 'x86.' (4 targets, 2 per architecture). Sort the four by task id.";

fn sort_paths_py(paths: &mut Vec<PathBuf>, base: &Path) {
    paths.sort_by(|a, b| {
        let pa: Vec<String> = rel_to(base, a)
            .unwrap_or_else(|_| a.to_string_lossy().into_owned())
            .split('/')
            .map(|s| s.to_string())
            .collect();
        let pb: Vec<String> = rel_to(base, b)
            .unwrap_or_else(|_| b.to_string_lossy().into_owned())
            .split('/')
            .map(|s| s.to_string())
            .collect();
        pa.cmp(&pb)
    });
}

pub fn select_reserve1_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut dry_run = false;
    let mut write_prereg = false;
    for arg in argv {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--write-preregistration" => write_prereg = true,
            "-h" | "--help" => {
                println!("usage: select_reserve1 [--dry-run] [--write-preregistration]");
                return 0;
            }
            other => {
                eprintln!("select_reserve1: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let result: Result<(), String> = (|| {
        let reserve_path = root.join("research/axis-a/sealed-reserve.json");
        let raw = fs::read(&reserve_path)
            .map_err(|error| format!("cannot read {}: {error}", reserve_path.display()))?;
        let reserve = read_json_pv(&reserve_path)?;
        let tasks: Vec<String> = reserve
            .get("tasks")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let mut sorted_tasks = tasks.clone();
        sorted_tasks.sort();
        if tasks != sorted_tasks {
            return Err("reserve task list is not sorted".to_string());
        }
        let arm: Vec<String> = tasks
            .iter()
            .filter(|t| t.starts_with("arm."))
            .cloned()
            .collect();
        let x86: Vec<String> = tasks
            .iter()
            .filter(|t| t.starts_with("x86."))
            .cloned()
            .collect();
        let mut selected: Vec<String> = Vec::new();
        selected.extend(arm.iter().take(2).cloned());
        selected.extend(x86.iter().take(2).cloned());
        selected.sort();
        let coverage_path = root.join("research/axis-a/coverage.csv");
        let coverage_text = read_text(&coverage_path)?;
        let rows = csv::parse_dicts(&coverage_text)?;
        let rows: BTreeMap<String, BTreeMap<String, String>> = rows
            .into_iter()
            .filter_map(|row| row.get("task").cloned().map(|t| (t, row)))
            .collect();
        let mut targets: Vec<PValue> = Vec::new();
        for task in &selected {
            let row = rows
                .get(task)
                .ok_or_else(|| format!("selected task missing from coverage: {task}"))?;
            targets.push(PValue::obj(vec![
                ("task", PValue::str(task.clone())),
                (
                    "arch",
                    PValue::str(row.get("arch").cloned().unwrap_or_default()),
                ),
                (
                    "op",
                    PValue::str(row.get("op").cloned().unwrap_or_default()),
                ),
                (
                    "family",
                    PValue::str(row.get("family").cloned().unwrap_or_default()),
                ),
            ]));
        }
        let receipts_path = root.join("research/receipts");
        let mut files = walk_files_sorted(&receipts_path);
        sort_paths_py(&mut files, &root);
        let mut chunks: Vec<String> = Vec::new();
        for file in &files {
            if let Ok(bytes) = fs::read(file) {
                chunks.push(String::from_utf8_lossy(&bytes).into_owned());
            }
        }
        let text = chunks.join("\n");
        let op_of_target = |target: &PValue| -> String {
            let task = target.get_str("task").unwrap_or("");
            rows.get(task)
                .and_then(|row| row.get("op").cloned())
                .unwrap_or_default()
        };
        let mut named_tasks: Vec<String> = targets
            .iter()
            .filter_map(|t| t.get_str("task").map(|s| s.to_string()))
            .filter(|task| text.contains(task))
            .collect();
        named_tasks.sort();
        let mut ops_set: BTreeSet<String> = BTreeSet::new();
        for target in &targets {
            let op = op_of_target(target);
            if text.contains(&op) {
                ops_set.insert(op);
            }
        }
        let named_ops: Vec<String> = ops_set.into_iter().collect();
        let mut needles: Vec<String> = targets
            .iter()
            .filter_map(|t| t.get_str("task").map(|s| s.to_string()))
            .collect();
        let mut op_needles: Vec<String> = targets
            .iter()
            .map(op_of_target)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        op_needles.sort();
        needles.extend(op_needles);
        let mut hits: Vec<String> = needles
            .iter()
            .filter(|n| text.contains(n.as_str()))
            .cloned()
            .collect();
        hits.sort();
        let result_line = format!("RECEIPT_NAMES_SELECTED {}", py_list_repr(&hits));
        let check_text = format!(
            "{result_line}\nselected_task_ids_named {}\nselected_ops_named {}\n",
            py_list_repr(&named_tasks),
            py_list_repr(&named_ops)
        );
        let reserve_sha = sha256::hex(&raw);
        println!("reserve_sha256 {reserve_sha}");
        println!("selected {}", py_list_repr(&selected));
        print!("{check_text}");
        if dry_run {
            return Ok(());
        }
        let out_dir = root.join("research/sealed/reserve1");
        fs::create_dir_all(&out_dir)
            .map_err(|error| format!("cannot create {}: {error}", out_dir.display()))?;
        let check_path = out_dir.join("blindness-check-prefreeze.txt");
        write_text(&check_path, &check_text)?;
        if !write_prereg {
            return Ok(());
        }
        let document = PValue::Obj(vec![
            (
                "schema".into(),
                PValue::str("tekmerion-sealed-reserve1-preregistration/v1"),
            ),
            (
                "generated_for".into(),
                PValue::str("xcii639 / T11.105.12"),
            ),
            (
                "status".into(),
                PValue::str("preregistered-before-emission"),
            ),
            (
                "reserve".into(),
                PValue::obj(vec![
                    (
                        "source",
                        PValue::str("research/axis-a/sealed-reserve.json"),
                    ),
                    ("source_sha256", PValue::str(reserve_sha)),
                    (
                        "schema",
                        reserve.get("schema").cloned().unwrap_or(PValue::Null),
                    ),
                    ("seed", reserve.get("seed").cloned().unwrap_or(PValue::Null)),
                    (
                        "seed_sha256",
                        reserve.get("seed_sha256").cloned().unwrap_or(PValue::Null),
                    ),
                    ("size", reserve.get("size").cloned().unwrap_or(PValue::Null)),
                    (
                        "task_list_sha256",
                        reserve.get("sha256").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "note",
                        PValue::str(
                            "At selection time this was the original 40-task protected, development-excluded evaluation reserve (v1). The 4 selected ids are recorded as spent in research/axis-a/sealed-reserve-spent.json and removed from the active 36-task list after archiving v1 byte-identically as research/axis-a/sealed-reserve-v1.json with its .ots alongside.",
                        ),
                    ),
                ]),
            ),
            (
                "selection_rule".into(),
                PValue::obj(vec![
                    ("rule", PValue::str(RESERVE1_SELECTION_RULE)),
                    (
                        "per_arch",
                        PValue::obj(vec![
                            ("arm", PValue::int(2)),
                            ("x86", PValue::int(2)),
                        ]),
                    ),
                    (
                        "ordering",
                        PValue::str(
                            "original reserve task list is sorted; first 2 arm.* and first 2 x86.*; manifest sorted by task id",
                        ),
                    ),
                    ("written_before_any_engine_run", PValue::Bool(true)),
                    (
                        "selector",
                        PValue::str("research/sealed/reserve1/select_reserve1.py"),
                    ),
                ]),
            ),
            ("targets".into(), PValue::Arr(targets)),
            (
                "selected_task_ids".into(),
                PValue::Arr(selected.iter().map(|s| PValue::str(s)).collect()),
            ),
            (
                "blindness_check".into(),
                PValue::obj(vec![
                    (
                        "script",
                        PValue::str("research/sealed/reserve1/select_reserve1.py"),
                    ),
                    ("corpus", PValue::str("research/receipts/**")),
                    (
                        "needles",
                        PValue::str("the 4 selected task ids and the 4 selected op tokens"),
                    ),
                    (
                        "exit_code",
                        PValue::int(if hits.is_empty() { 0 } else { 1 }),
                    ),
                    ("result_line", PValue::str(result_line)),
                    (
                        "selected_task_ids_named",
                        PValue::Arr(named_tasks.iter().map(|s| PValue::str(s)).collect()),
                    ),
                    (
                        "selected_ops_named",
                        PValue::Arr(named_ops.iter().map(|s| PValue::str(s)).collect()),
                    ),
                    (
                        "finding",
                        PValue::str(
                            "Not blind. The reserve is publicly enumerated in research/axis-a/sealed-reserve.json and research/axis-a/sealed-reserve.md, and research/receipts/xcii599-reserve.md lists all 40 reserved ids, so all 4 selected task ids and all 4 selected op tokens are named under research/receipts/**. This is a protected, development-excluded evaluation reserve run, not a blind/independent-synthesis claim.",
                        ),
                    ),
                    (
                        "saved_output",
                        PValue::str("research/sealed/reserve1/blindness-check-prefreeze.txt"),
                    ),
                ]),
            ),
            (
                "relaxations".into(),
                PValue::Arr(vec![PValue::obj(vec![
                    (
                        "kind",
                        PValue::str("public-reserve-enumeration-op-relaxation"),
                    ),
                    (
                        "ops",
                        PValue::Arr(named_ops.iter().map(|s| PValue::str(s)).collect()),
                    ),
                    (
                        "reason",
                        PValue::str(
                            "The selected op tokens are already named in research/receipts/** because the reserve is publicly enumerated by design (xcii599-reserve.md). The selected task ids are likewise named there; no claim of blindness is made.",
                        ),
                    ),
                ])]),
            ),
            (
                "record_rule".into(),
                PValue::obj(vec![
                    (
                        "preregistration_selection_written_before_any_engine_run",
                        PValue::Bool(true),
                    ),
                    ("receipt_written_after_run", PValue::Bool(true)),
                ]),
            ),
            (
                "freeze_identity".into(),
                PValue::obj(vec![
                    ("kind", PValue::str("commit-sha")),
                    ("commit", PValue::str(RESERVE1_FREEZE_COMMIT)),
                    ("freeze_tag", PValue::str(RESERVE1_FREEZE_COMMIT)),
                    (
                        "note",
                        PValue::str(
                            "immutable commit SHA at dispatch (branch staging, no tag created)",
                        ),
                    ),
                ]),
            ),
            (
                "reserve_spend".into(),
                PValue::obj(vec![
                    (
                        "planned_spent_ids",
                        PValue::Arr(selected.iter().map(|s| PValue::str(s)).collect()),
                    ),
                    (
                        "planned_active_size",
                        PValue::int(tasks.len() as i64 - selected.len() as i64),
                    ),
                    (
                        "archive",
                        PValue::str("research/axis-a/sealed-reserve-v1.json"),
                    ),
                    (
                        "archive_ots",
                        PValue::str("research/axis-a/sealed-reserve-v1.json.ots"),
                    ),
                    (
                        "spent_record",
                        PValue::str("research/axis-a/sealed-reserve-spent.json"),
                    ),
                ]),
            ),
            (
                "harness_repo_root".into(),
                PValue::str(root.to_string_lossy()),
            ),
        ]);
        let prereg = out_dir.join("preregistration.json");
        write_text(&prereg, &json_indent2_sorted(&document))?;
        println!("wrote {}", prereg.display());
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("{message}");
            1
        }
    }
}

// ---------------------------------------------------------------------------
// reserve2/select_reserve2.py
// ---------------------------------------------------------------------------

pub const RESERVE2_MAX_TARGETS: usize = 4;

fn find_objects(root: &Path, arch: &str, base: &str) -> Vec<PathBuf> {
    let base_dir = root.join(".bench/s2n-bignum").join(arch);
    let mut out = Vec::new();
    fn go(dir: &Path, base: &str, out: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                go(&path, base, out);
            } else if kind.is_file() {
                if path
                    .file_name()
                    .map(|n| n.to_string_lossy() == format!("{base}.o"))
                    .unwrap_or(false)
                {
                    let has_proofs = path
                        .components()
                        .any(|c| c.as_os_str().to_string_lossy() == "proofs");
                    if !has_proofs {
                        out.push(path);
                    }
                }
            }
        }
    }
    go(&base_dir, base, &mut out);
    out.sort_by(|a, b| {
        a.to_string_lossy()
            .replace('\\', "/")
            .cmp(&b.to_string_lossy().replace('\\', "/"))
    });
    out
}

pub fn reserve2_select_doc(root: &Path) -> Result<PValue, String> {
    let here = root.join("research/sealed/reserve2");
    let classification_path = root.join("research/experiments/xcii678/reserve-classification.json");
    let reserve_path = root.join("research/axis-a/sealed-reserve.json");
    let classification_raw = fs::read(&classification_path)
        .map_err(|error| format!("cannot read {}: {error}", classification_path.display()))?;
    let classification = read_json_pv(&classification_path)?;
    let reserve_raw = fs::read(&reserve_path)
        .map_err(|error| format!("cannot read {}: {error}", reserve_path.display()))?;
    let reserve = read_json_pv(&reserve_path)?;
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
    let rows = classification
        .get("rows")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "classification has no rows".to_string())?;
    let mut in_scope: Vec<String> = rows
        .iter()
        .filter(|row| row.get_bool("in_scope") == Some(true))
        .filter_map(|row| row.get_str("task").map(|s| s.to_string()))
        .collect();
    in_scope.sort();
    let selected: Vec<String> = in_scope
        .iter()
        .take(RESERVE2_MAX_TARGETS)
        .cloned()
        .collect();
    for task in &selected {
        if !active.contains(task) {
            return Err(format!("selected task not in active reserve: {task}"));
        }
    }
    let rows_by_task: BTreeMap<String, &PValue> = rows
        .iter()
        .filter_map(|row| row.get_str("task").map(|t| (t.to_string(), row)))
        .collect();
    let mut targets: Vec<PValue> = Vec::new();
    for task in &selected {
        let row = rows_by_task
            .get(task)
            .ok_or_else(|| format!("classification row missing for {task}"))?;
        let parts: Vec<&str> = task.split('.').collect();
        if parts.len() != 3 {
            return Err(format!("malformed task id: {task}"));
        }
        let arch = parts[0];
        let base = parts[1];
        if arch != "arm" && arch != "x86" {
            return Err(format!("unsupported arch in task id: {task}"));
        }
        let objects = find_objects(root, arch, base);
        if objects.len() != 1 {
            let shown: Vec<String> = objects
                .iter()
                .map(|p| format!("PosixPath('{}')", p.display()))
                .collect();
            return Err(format!(
                "expected exactly one object for {task}, found {}: [{}]",
                objects.len(),
                shown.join(", ")
            ));
        }
        let object_path = &objects[0];
        let spec_path = root
            .join(".bench/s2n-bignum")
            .join(arch)
            .join("proofs")
            .join(format!("{base}.ml"));
        if !spec_path.is_file() {
            return Err(format!(
                "proof path not found for {task}: {}",
                spec_path.display()
            ));
        }
        targets.push(PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str(arch)),
            ("op", PValue::str(row.get_str("op").unwrap_or(""))),
            ("family", PValue::str(row.get_str("family").unwrap_or(""))),
            (
                "query_shape_class",
                PValue::str(row.get_str("query_shape_class").unwrap_or("")),
            ),
            ("object", PValue::str(rel_to(root, object_path)?)),
            ("object_sha256", PValue::str(sha256_file(object_path)?)),
            ("spec", PValue::str(rel_to(root, &spec_path)?)),
            ("spec_sha256", PValue::str(sha256_file(&spec_path)?)),
            ("excluded_reason", PValue::Null),
        ]));
    }
    targets.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    Ok(PValue::Obj(vec![
        (
            "schema".into(),
            PValue::str("tekmerion.xcii679.reserve2-targets/v1"),
        ),
        (
            "generated_by".into(),
            PValue::str("research/sealed/reserve2/select_reserve2.py"),
        ),
        ("population".into(), PValue::str("reserve2")),
        (
            "classification_path".into(),
            PValue::str("research/experiments/xcii678/reserve-classification.json"),
        ),
        (
            "classification_sha256".into(),
            PValue::str(sha256::hex(&classification_raw)),
        ),
        (
            "reserve_path".into(),
            PValue::str("research/axis-a/sealed-reserve.json"),
        ),
        (
            "reserve_file_sha256".into(),
            PValue::str(sha256::hex(&reserve_raw)),
        ),
        (
            "reserve_task_list_sha256".into(),
            reserve.get("sha256").cloned().unwrap_or(PValue::Null),
        ),
        (
            "reserve_size".into(),
            reserve.get("size").cloned().unwrap_or(PValue::Null),
        ),
        (
            "selection_rule".into(),
            PValue::obj(vec![
                (
                    "rule",
                    PValue::str(
                        "Among active reserve ids classified in-scope for a frozen constructor by public query shape alone, take all sorted by task id, up to 4 targets; if none, do not spend.",
                    ),
                ),
                ("max_targets", PValue::int(4)),
                ("ordering", PValue::str("selected ids sorted by task id")),
                ("written_before_any_engine_run", PValue::Bool(true)),
                (
                    "selector",
                    PValue::str("research/sealed/reserve2/select_reserve2.py"),
                ),
            ]),
        ),
        (
            "in_scope_ids_sorted".into(),
            PValue::Arr(in_scope.into_iter().map(PValue::str).collect()),
        ),
        (
            "selected_task_ids".into(),
            PValue::Arr(selected.iter().map(|s| PValue::str(s)).collect()),
        ),
        ("targets".into(), PValue::Arr(targets)),
        (
            "spec_hashing_note".into(),
            PValue::str(
                "spec_sha256 is computed by hash-only streaming of the upstream .ml path for manifest identity; proof content is never opened for text, parsed, or copied.",
            ),
        ),
    ]))
}

pub fn select_reserve2_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write_targets = false;
    let mut out = root.join("research/sealed/reserve2/targets.json");
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--write-targets" {
            write_targets = true;
            i += 1;
        } else if arg == "--out" {
            if i + 1 >= argv.len() {
                eprintln!("select_reserve2: error: argument --out: expected one argument");
                return 2;
            }
            out = PathBuf::from(&argv[i + 1]);
            i += 2;
        } else if let Some(value) = arg.strip_prefix("--out=") {
            out = PathBuf::from(value);
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("usage: select_reserve2 [--write-targets] [--out PATH]");
            return 0;
        } else {
            eprintln!("select_reserve2: error: unrecognized arguments: {arg}");
            return 2;
        }
    }
    let document = match reserve2_select_doc(&root) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&document);
    if write_targets {
        if let Err(error) = write_text(&out, &text) {
            eprintln!("select_reserve2: {error}");
            return 1;
        }
        println!(
            "wrote {}",
            rel_to(&root, &out).unwrap_or_else(|_| out.display().to_string())
        );
    }
    let selected: Vec<String> = document
        .get("selected_task_ids")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let targets_len = document
        .get("targets")
        .and_then(PValue::as_arr)
        .map(|items| items.len())
        .unwrap_or(0);
    println!("selected_task_ids {}", selected.join(","));
    println!("targets_count {targets_len}");
    println!("targets_sha256 {}", sha256::hex(text.as_bytes()));
    0
}
