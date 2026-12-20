//! Native port of `tools/reserve_v4_metadata.py` (T11.131.6c).
//!
//! Deterministic v4 target-contract and witness-metadata derivation over
//! public query strings and committed public modulus definitions. **Not on the
//! verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::bigint_util::BigNat;
use crate::tools::gov_util;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::reserve_scope;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const RESERVE_REL: &str = "research/axis-a/sealed-reserve.json";
pub const CLASSIFICATION_REL: &str = "research/experiments/xcii678/reserve-classification.json";
pub const WITNESSES_REL: &str = "research/axis-a/reserve-shape-witnesses.json";
pub const PROBLEMS_REL: &str = ".bench/problems.json";
pub const CONTRACTS_REL: &str = "research/axis-a/reserve-target-contracts-v4.json";
pub const DEV_CORPORA: [&str; 4] = ["tomont", "cmul", "tomont-real", "cmul-real"];

fn is_forbidden_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    normalized.contains("/proofs/")
        || normalized.ends_with(".ml")
        || normalized.contains("/.bench/s2n-bignum")
}

/// Native equivalent of the Python audit hook: refuse proof-path reads.
fn guarded_read(path: &Path) -> Result<Vec<u8>, String> {
    let text = path.to_string_lossy();
    if is_forbidden_path(&text) {
        return Err(format!("forbidden path open: {text}"));
    }
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn pv_repr_value(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Str(s)) => gov_util::py_repr(s),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| pv_repr_value(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), pv_repr_value(Some(v))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn pv_str_or_none(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Str(s)) => s.clone(),
        other => pv_repr_value(other),
    }
}

fn canonical_text(document: &PValue) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

fn load_json(path: &Path) -> Result<(PValue, Vec<u8>), String> {
    if !path.is_file() {
        return Err(format!("input missing: {}", path.display()));
    }
    let raw = guarded_read(path)?;
    let text = std::str::from_utf8(&raw)
        .map_err(|e| format!("unreadable JSON: {}: {e}", path.display()))?;
    let doc = crate::tools::measurement_util::read_json_str_py_loose(text)
        .map_err(|e| format!("unreadable JSON: {}: {e}", path.display()))?;
    Ok((doc, raw))
}

fn load_json_ordered(path: &Path) -> Result<(PValue, Vec<u8>), String> {
    if !path.is_file() {
        return Err(format!("input missing: {}", path.display()));
    }
    let raw = guarded_read(path)?;
    let doc = crate::tools::sealed_common::read_json_pv_ordered(path)
        .map_err(|e| format!("unreadable JSON: {}: {e}", path.display()))?;
    Ok((doc, raw))
}

fn full_path(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

pub fn build_contracts_document(root: &Path) -> Result<PValue, String> {
    let reserve_path = full_path(root, RESERVE_REL);
    let (mut reserve_doc, mut reserve_raw) = load_json(&reserve_path)?;
    let contracts_path = full_path(root, CONTRACTS_REL);
    if contracts_path.is_file() {
        let current = fs::read_to_string(&contracts_path)
            .ok()
            .and_then(|text| crate::tools::measurement_util::read_json_str_py_loose(&text).ok())
            .unwrap_or(PValue::Null);
        let recorded = current
            .get("sources")
            .and_then(|v| v.get("reserve"))
            .and_then(|v| v.get("file_sha256"))
            .and_then(PValue::as_str)
            .map(|s| s.to_string());
        if let Some(recorded) = recorded {
            if sha256::hex(&reserve_raw) != recorded {
                let axis_dir = full_path(root, "research/axis-a");
                let mut candidates: Vec<PathBuf> = fs::read_dir(&axis_dir)
                    .map(|read| {
                        read.flatten()
                            .map(|e| e.path())
                            .filter(|p| {
                                p.file_name()
                                    .and_then(|n| n.to_str())
                                    .map(|n| {
                                        n.starts_with("sealed-reserve-v") && n.ends_with(".json")
                                    })
                                    .unwrap_or(false)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                candidates.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
                for candidate in candidates {
                    let Ok(raw) = guarded_read(&candidate) else {
                        continue;
                    };
                    if sha256::hex(&raw) == recorded {
                        if let Ok(doc) = std::str::from_utf8(&raw)
                            .map_err(|e| e.to_string())
                            .and_then(|text| {
                                crate::tools::measurement_util::read_json_str_py_loose(text)
                            })
                        {
                            reserve_doc = doc;
                            reserve_raw = raw;
                            break;
                        }
                    }
                }
            }
        }
    }
    let (classification_doc, classification_raw) = load_json(&full_path(root, CLASSIFICATION_REL))?;
    let modulus_path = full_path(root, reserve_scope::PUBLIC_MODULUS_REL);
    let (_modulus_doc, modulus_raw) = load_json(&modulus_path)?;
    let (problems_doc, problems_raw) = load_json(&full_path(root, PROBLEMS_REL))?;
    let modulus_definitions = reserve_scope::load_public_modulus_definitions(root, None)?;
    let empty_rows: Vec<PValue> = Vec::new();
    let classification_rows = classification_doc
        .get("rows")
        .and_then(PValue::as_arr)
        .unwrap_or(&empty_rows);
    let mut rows_by_task: BTreeMap<String, &PValue> = BTreeMap::new();
    for row in classification_rows {
        if let Some(task) = row.get("task").and_then(PValue::as_str) {
            rows_by_task.insert(task.to_string(), row);
        }
    }
    let tasks_slice = reserve_doc
        .get("tasks")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "active reserve task list is empty or unsorted".to_string())?;
    if tasks_slice.is_empty() {
        return Err("active reserve task list is empty or unsorted".to_string());
    }
    let mut task_names: Vec<String> = Vec::new();
    for task in tasks_slice {
        let Some(name) = task.as_str() else {
            return Err("active reserve task list is empty or unsorted".to_string());
        };
        task_names.push(name.to_string());
    }
    let mut sorted_tasks = task_names.clone();
    sorted_tasks.sort();
    if task_names != sorted_tasks {
        return Err("active reserve task list is empty or unsorted".to_string());
    }

    let mut contract_rows: Vec<PValue> = Vec::new();
    for task in &task_names {
        let Some(class_row) = rows_by_task.get(task) else {
            return Err(format!("classification missing reserve task: {task}"));
        };
        let shape_class = class_row.get("query_shape_class");
        let query_entry = problems_doc.get(task);
        let query = query_entry
            .and_then(|entry| {
                if entry.as_obj().is_some() {
                    entry.get("query").and_then(PValue::as_str)
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("public query missing for reserve task: {task}"))?;
        let query_sha = sha256::hex(query.as_bytes());
        if class_row.get("query_sha256").and_then(PValue::as_str) != Some(query_sha.as_str()) {
            return Err(format!(
                "public query sha256 disagrees with classification: {task}"
            ));
        }
        let shape_str = shape_class.and_then(PValue::as_str).unwrap_or("");
        let mut members: Vec<(String, PValue)> = vec![
            ("task".to_string(), PValue::str(task)),
            (
                "arch".to_string(),
                class_row.get("arch").cloned().unwrap_or(PValue::Null),
            ),
            (
                "op".to_string(),
                class_row.get("op").cloned().unwrap_or(PValue::Null),
            ),
            (
                "family".to_string(),
                class_row.get("family").cloned().unwrap_or(PValue::Null),
            ),
            (
                "query_shape_class".to_string(),
                shape_class.cloned().unwrap_or(PValue::Null),
            ),
            ("query_sha256".to_string(), PValue::str(query_sha)),
        ];
        if reserve_scope::V4_SUPPORTED_CLASSES.contains(&shape_str) {
            let derived = reserve_scope::derive_target_contract_from_query(
                shape_str,
                query,
                Some(&modulus_definitions),
                None,
            )
            .map_err(|e| format!("v4 derivation failed for {task}: {e}"))?;
            members.push(("v4_supported".to_string(), PValue::Bool(true)));
            members.push((
                "operation_class".to_string(),
                derived
                    .get("operation_class")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ));
            members.push((
                "preconditions".to_string(),
                derived
                    .get("preconditions")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ));
            members.push((
                "modulus_class".to_string(),
                derived
                    .get("modulus_class")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ));
            members.push((
                "derivation_reason".to_string(),
                PValue::str(
                    "derived from the public query text and the committed public modulus definitions; no proof file read",
                ),
            ));
        } else {
            members.push(("v4_supported".to_string(), PValue::Bool(false)));
            members.push(("operation_class".to_string(), PValue::Null));
            members.push(("preconditions".to_string(), PValue::Null));
            members.push(("modulus_class".to_string(), PValue::Null));
            members.push((
                "derivation_reason".to_string(),
                PValue::str(format!(
                    "v4 rule not defined for query shape class {}; fail closed",
                    pv_repr_value(shape_class)
                )),
            ));
        }
        contract_rows.push(PValue::Obj(members));
    }
    contract_rows.sort_by(|a, b| pv_str_or_none(a.get("task")).cmp(&pv_str_or_none(b.get("task"))));
    let supported = contract_rows
        .iter()
        .filter(|row| row.get("v4_supported").and_then(PValue::as_bool) == Some(true))
        .count();
    let total = contract_rows.len();
    Ok(PValue::obj(vec![
        (
            "schema",
            PValue::str(reserve_scope::TARGET_CONTRACTS_SCHEMA_V4),
        ),
        (
            "rule_version",
            PValue::str(reserve_scope::WITNESS_RULE_VERSION_V4),
        ),
        (
            "generated_for",
            PValue::str(
                "T11.115.1 v4 target public-query preconditions and modulus-class contracts",
            ),
        ),
        ("generated_by", PValue::str("tools/reserve_v4_metadata.py")),
        ("public_query_only", PValue::Bool(true)),
        (
            "sources",
            PValue::obj(vec![
                (
                    "reserve",
                    PValue::obj(vec![
                        ("path", PValue::str(RESERVE_REL)),
                        ("file_sha256", PValue::str(sha256::hex(&reserve_raw))),
                    ]),
                ),
                (
                    "classification",
                    PValue::obj(vec![
                        ("path", PValue::str(CLASSIFICATION_REL)),
                        ("file_sha256", PValue::str(sha256::hex(&classification_raw))),
                    ]),
                ),
                (
                    "public_modulus_definitions",
                    PValue::obj(vec![
                        ("path", PValue::str(reserve_scope::PUBLIC_MODULUS_REL)),
                        ("file_sha256", PValue::str(sha256::hex(&modulus_raw))),
                    ]),
                ),
                (
                    "problems_query_field_only",
                    PValue::obj(vec![
                        ("path", PValue::str(PROBLEMS_REL)),
                        ("file_sha256", PValue::str(sha256::hex(&problems_raw))),
                        (
                            "note",
                            PValue::str("read only the public query field; no proof path opened"),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("total", PValue::int(total as i64)),
                ("v4_supported", PValue::int(supported as i64)),
                ("v4_unsupported", PValue::int((total - supported) as i64)),
            ]),
        ),
        ("rows", PValue::arr(contract_rows)),
    ]))
}

struct DevManifestIndex {
    by_object: BTreeMap<String, (String, PValue, String)>,
    manifests: Vec<(String, PValue)>,
}

fn dev_manifest_index(root: &Path) -> Result<DevManifestIndex, String> {
    let mut by_object: BTreeMap<String, (String, PValue, String)> = BTreeMap::new();
    let mut manifests: Vec<(String, PValue)> = Vec::new();
    for corpus in DEV_CORPORA {
        let manifest_rel = format!("research/dev-corpus/{corpus}/manifest.json");
        let (manifest_doc, manifest_raw) = load_json(&full_path(root, &manifest_rel))?;
        manifests.push((
            manifest_rel.clone(),
            PValue::obj(vec![
                ("path", PValue::str(manifest_rel.clone())),
                ("file_sha256", PValue::str(sha256::hex(&manifest_raw))),
            ]),
        ));
        let widths = manifest_doc
            .get("widths")
            .and_then(PValue::as_arr)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        for width in widths {
            if width.as_obj().is_none() {
                continue;
            }
            let Some(obj_sha) = width.get("object_sha256").and_then(PValue::as_str) else {
                continue;
            };
            if by_object.contains_key(obj_sha) {
                return Err(format!("duplicate dev-corpus object digest: {obj_sha}"));
            }
            by_object.insert(
                obj_sha.to_string(),
                (corpus.to_string(), width.clone(), manifest_rel.clone()),
            );
        }
    }
    Ok(DevManifestIndex {
        by_object,
        manifests,
    })
}

pub fn annotate_witnesses_document(root: &Path) -> Result<(PValue, PValue), String> {
    let witness_path = full_path(root, WITNESSES_REL);
    let (witness_doc, _witness_raw) = load_json_ordered(&witness_path)?;
    let modulus_definitions = reserve_scope::load_public_modulus_definitions(root, None)?;
    let (problems_doc, problems_raw) = load_json(&full_path(root, PROBLEMS_REL))?;
    let index = dev_manifest_index(root)?;
    let problems_sha = sha256::hex(&problems_raw);
    let object_sha_re = Regex::new(r"\bobject_sha256=([0-9a-f]{64})\b")?;

    let mut new_classes: Vec<(String, PValue)> = Vec::new();
    let classes = witness_doc
        .get("classes")
        .and_then(PValue::as_obj)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    for (shape_class, entry) in classes {
        if entry.as_obj().is_none() {
            new_classes.push((shape_class, entry));
            continue;
        }
        let mut new_entry = entry.clone();
        if let Some(witnesses) = entry.get("witnesses").and_then(PValue::as_arr) {
            let mut new_witnesses = Vec::new();
            for witness in witnesses {
                if witness.as_obj().is_none() {
                    return Err(format!("non-object witness in class {shape_class}"));
                }
                let source_class = witness.get("source_class").and_then(PValue::as_str);
                let task_value = witness.get("task");
                let task_disp = pv_str_or_none(task_value);
                let mut new_witness = witness.clone();
                let metadata = match source_class {
                    Some("exposed") => {
                        let query = task_value
                            .and_then(PValue::as_str)
                            .and_then(|task| problems_doc.get(task))
                            .and_then(|entry| {
                                if entry.as_obj().is_some() {
                                    entry.get("query").and_then(PValue::as_str)
                                } else {
                                    None
                                }
                            })
                            .ok_or_else(|| {
                                format!("public query missing for exposed witness: {task_disp}")
                            })?;
                        let query_sha = sha256::hex(query.as_bytes());
                        let source = PValue::obj(vec![
                            (
                                "query_path",
                                PValue::str(format!("{PROBLEMS_REL}#{task_disp}.query")),
                            ),
                            ("query_sha256", PValue::str(query_sha)),
                            (
                                "modulus_source",
                                PValue::str(reserve_scope::PUBLIC_MODULUS_REL),
                            ),
                            ("problems_file_sha256", PValue::str(problems_sha.clone())),
                            ("kind", PValue::str("public query field only")),
                        ]);
                        reserve_scope::build_v4_witness_metadata(
                            &shape_class,
                            query,
                            Some(&modulus_definitions),
                            None,
                            Some(&source),
                        )?
                    }
                    Some("private_dev_corpus") => {
                        let line = pv_str_or_none(witness.get("verdict_line"));
                        let matched = object_sha_re
                            .find(&line)
                            .and_then(|m| m.group(&line, 1))
                            .map(|s| s.to_string())
                            .ok_or_else(|| {
                                format!(
                                    "private witness lacks object_sha256 in verdict_line: {task_disp}"
                                )
                            })?;
                        let (corpus, width, manifest_rel) = index
                            .by_object
                            .get(&matched)
                            .cloned()
                            .ok_or_else(|| {
                                format!(
                                    "private witness object digest not found in dev manifests: {task_disp}"
                                )
                            })?;
                        let query_name = pv_str_or_none(width.get("query"));
                        let query_rel = format!("research/dev-corpus/{corpus}/{query_name}");
                        let query_path = root.join(&query_rel);
                        if !query_path.is_file() {
                            return Err(format!("private query missing: {query_rel}"));
                        }
                        let query_raw = guarded_read(&query_path)?;
                        let query = std::str::from_utf8(&query_raw)
                            .map_err(|e| format!("unreadable private query: {e}"))?
                            .to_string();
                        if width.get("query_sha256").and_then(PValue::as_str)
                            != Some(sha256::hex(&query_raw).as_str())
                        {
                            return Err(format!(
                                "private query digest mismatch with manifest: {query_rel}"
                            ));
                        }
                        let modulus_name = width
                            .get("modulus_name")
                            .and_then(PValue::as_str)
                            .ok_or_else(|| {
                                format!("private manifest modulus missing: {query_rel}")
                            })?;
                        let modulus_decimal = width
                            .get("modulus_decimal")
                            .and_then(PValue::as_str)
                            .ok_or_else(|| {
                                format!("private manifest modulus missing: {query_rel}")
                            })?;
                        let modulus_value = BigNat::from_decimal(modulus_decimal)
                            .map_err(|e| format!("invalid modulus decimal: {e}"))?;
                        let mut override_map = BTreeMap::new();
                        override_map.insert(modulus_name.to_string(), modulus_value);
                        let manifest_sha = index
                            .manifests
                            .iter()
                            .find(|(rel, _)| rel == &manifest_rel)
                            .and_then(|(_, info)| info.get("file_sha256"))
                            .and_then(PValue::as_str)
                            .unwrap_or("")
                            .to_string();
                        let source = PValue::obj(vec![
                            ("query_path", PValue::str(query_rel)),
                            ("query_sha256", PValue::str(sha256::hex(&query_raw))),
                            ("modulus_symbol", PValue::str(modulus_name)),
                            ("modulus_decimal", PValue::str(modulus_decimal)),
                            ("modulus_source", PValue::str(manifest_rel)),
                            ("manifest_sha256", PValue::str(manifest_sha)),
                            (
                                "kind",
                                PValue::str("private dev-corpus query and manifest modulus"),
                            ),
                        ]);
                        reserve_scope::build_v4_witness_metadata(
                            &shape_class,
                            &query,
                            Some(&modulus_definitions),
                            Some(&override_map),
                            Some(&source),
                        )?
                    }
                    other => {
                        return Err(format!(
                            "unrecognised witness source_class {} for {task_disp}",
                            match other {
                                Some(s) => gov_util::py_repr(s),
                                None => "None".to_string(),
                            }
                        ));
                    }
                };
                new_witness.set("v4_metadata", metadata);
                new_witnesses.push(new_witness);
            }
            new_entry.set("witnesses", PValue::arr(new_witnesses));
        }
        new_classes.push((shape_class, new_entry));
    }
    let mut doc = witness_doc;
    if doc.get("classes").is_some() {
        doc.set("classes", PValue::Obj(new_classes));
    }
    let mut manifests_map: Vec<(String, PValue)> = Vec::new();
    for (rel, info) in index.manifests {
        manifests_map.push((rel, info));
    }
    let info = PValue::obj(vec![
        ("manifests", PValue::Obj(manifests_map)),
        ("problems_sha256", PValue::str(problems_sha)),
    ]);
    Ok((doc, info))
}

pub fn write_contracts(root: &Path) -> Result<PathBuf, String> {
    let path = root.join(CONTRACTS_REL);
    let document = build_contracts_document(root)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, canonical_text(&document).as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn write_witnesses(root: &Path) -> Result<PathBuf, String> {
    let path = root.join(WITNESSES_REL);
    let (document, _info) = annotate_witnesses_document(root)?;
    let text = format!("{}\n", document.dumps_pretty(2, false, false));
    fs::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn check_outputs(root: &Path) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    let contracts_path = root.join(CONTRACTS_REL);
    let expected_contracts = canonical_text(&build_contracts_document(root)?);
    let actual_contracts = fs::read_to_string(&contracts_path).unwrap_or_default();
    if !contracts_path.is_file() || actual_contracts != expected_contracts {
        problems.push(format!("contracts drift: {CONTRACTS_REL}"));
    }
    let witness_path = root.join(WITNESSES_REL);
    let (expected_witnesses, _info) = annotate_witnesses_document(root)?;
    let expected_text = format!("{}\n", expected_witnesses.dumps_pretty(2, false, false));
    let actual_witnesses = fs::read_to_string(&witness_path).unwrap_or_default();
    if !witness_path.is_file() || actual_witnesses != expected_text {
        problems.push(format!("witness v4 metadata drift: {WITNESSES_REL}"));
    }
    Ok(problems)
}

fn rel_to_root(root: &Path, path: &Path) -> String {
    let root_real = gov_util::realpath_py(root);
    let path_real = gov_util::realpath_py(path);
    path_real
        .strip_prefix(&root_real)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = repo_root();
    let mut write_contracts_flag = false;
    let mut write_witnesses_flag = false;
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let token = &argv[i];
        if token == "--root" {
            i += 1;
            let Some(value) = argv.get(i) else {
                eprintln!("reserve_v4_metadata: error: --root needs a value");
                return 2;
            };
            root = PathBuf::from(value);
        } else if let Some(value) = token.strip_prefix("--root=") {
            root = PathBuf::from(value);
        } else if token == "--write-contracts" {
            write_contracts_flag = true;
        } else if token == "--write-witnesses" {
            write_witnesses_flag = true;
        } else if token == "--check" {
            check = true;
        } else if token == "-h" || token == "--help" {
            println!(
                "usage: reserve_v4_metadata [--root ROOT] [--write-contracts] [--write-witnesses] [--check]"
            );
            return 0;
        } else {
            eprintln!("reserve_v4_metadata: error: unrecognized arguments: {token}");
            return 2;
        }
        i += 1;
    }
    let root = gov_util::realpath_py(&root);
    let result = (|| -> Result<i32, String> {
        if write_contracts_flag {
            let path = write_contracts(&root)?;
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let doc = crate::tools::measurement_util::read_json_str_py_loose(&text)?;
            let counts = doc.get("counts");
            println!("wrote {}", rel_to_root(&root, &path));
            println!(
                "contracts total={} v4_supported={} v4_unsupported={} sha256={}",
                pv_str_or_none(counts.and_then(|c| c.get("total"))),
                pv_str_or_none(counts.and_then(|c| c.get("v4_supported"))),
                pv_str_or_none(counts.and_then(|c| c.get("v4_unsupported"))),
                sha256::hex_file(&path)?,
            );
        }
        if write_witnesses_flag {
            let path = write_witnesses(&root)?;
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let doc = crate::tools::measurement_util::read_json_str_py_loose(&text)?;
            let mut annotated = 0i64;
            if let Some(classes) = doc.get("classes").and_then(PValue::as_obj) {
                for (_, entry) in classes {
                    if let Some(witnesses) = entry.get("witnesses").and_then(PValue::as_arr) {
                        for witness in witnesses {
                            if witness.as_obj().is_some()
                                && matches!(witness.get("v4_metadata"), Some(PValue::Obj(_)))
                            {
                                annotated += 1;
                            }
                        }
                    }
                }
            }
            println!("wrote {}", rel_to_root(&root, &path));
            println!(
                "witnesses annotated={annotated} sha256={}",
                sha256::hex_file(&path)?
            );
        }
        if check {
            let issues = check_outputs(&root)?;
            if !issues.is_empty() {
                for issue in &issues {
                    eprintln!("{issue}");
                }
                return Ok(1);
            }
            println!("check: OK contracts and witness v4 metadata match deterministic derivation");
            return Ok(0);
        }
        if !(write_contracts_flag || write_witnesses_flag || check) {
            println!(
                "usage: reserve_v4_metadata [--root ROOT] [--write-contracts] [--write-witnesses] [--check]"
            );
        }
        Ok(0)
    })();
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("reserve_v4_metadata: {error}");
            1
        }
    }
}
