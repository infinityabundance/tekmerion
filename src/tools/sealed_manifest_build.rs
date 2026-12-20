//! Native port of `tools/make_sealed_manifest.py` (T11.131.6b).
//! **Not on the verdict path.**

use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;

pub const PROTOCOL: &str = "tekmerion-sealed";
pub const VERSION: i64 = 1;
pub const EXPECTED_STATUS: &str = "extracted";
pub const MANIFEST_STATUS: &str = "valid";
pub const QUERY_SOURCE_PROBLEMS: &str = "problems.json#query";

fn refuse(message: &str) -> i32 {
    eprintln!("make_sealed_manifest: REFUSE: {message}");
    2
}

fn relative_to_manifest(path: &Path, base: &Path) -> String {
    crate::tools::gov_util::relpath(
        &crate::tools::gov_util::realpath_py(path),
        &crate::tools::gov_util::realpath_py(base),
    )
    .to_string_lossy()
    .replace('\\', "/")
}

fn load_json_or_refuse(path: &Path, label: &str) -> Result<PValue, i32> {
    if !path.is_file() {
        return Err(refuse(&format!(
            "{label} file not found: {}",
            path.display()
        )));
    }
    let bytes = match read_bytes(path) {
        Ok(bytes) => bytes,
        Err(error) => return Err(refuse(&format!("{label} file not found: {error}"))),
    };
    match crate::tools::json::parse_exact(&bytes) {
        Ok(doc) => Ok(PValue::from_json(&doc)),
        Err(error) => Err(refuse(&format!("{label} file is not valid JSON: {error}"))),
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: make_sealed_manifest [-h]");
                return 0;
            }
            other => {
                eprintln!("make_sealed_manifest: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = root_abs();
    run(&root)
}

fn run(root: &Path) -> i32 {
    let targets_path = root.join("research/sealed/targets.json");
    let queries_path = root.join("research/sealed/queries.json");
    let out = root.join("research/sealed/harness-manifest.json");
    let targets_doc = match load_json_or_refuse(&targets_path, "targets") {
        Ok(doc) => doc,
        Err(code) => return code,
    };
    let queries_doc = match load_json_or_refuse(&queries_path, "queries") {
        Ok(doc) => doc,
        Err(code) => return code,
    };
    let targets = match targets_doc.get("targets").and_then(PValue::as_arr) {
        Some(items) if !items.is_empty() => items.to_vec(),
        _ => return refuse("targets.json has no non-empty 'targets' list"),
    };
    let queries = match queries_doc.get("targets").and_then(PValue::as_arr) {
        Some(items) if !items.is_empty() => items.to_vec(),
        _ => return refuse("queries.json has no non-empty 'targets' list"),
    };
    if targets.len() != queries.len() {
        return refuse(&format!(
            "target/query count disagrees: targets={} queries={}",
            targets.len(),
            queries.len()
        ));
    }
    let counts = match queries_doc.get("counts") {
        Some(value) if matches!(value, PValue::Obj(_)) => value,
        _ => return refuse("queries.json has no 'counts' object"),
    };
    let counts_targets = counts.get("targets");
    let counts_targets_eq = counts_targets
        .and_then(PValue::as_i64)
        .map(|n| n == targets.len() as i64)
        .unwrap_or(false);
    if !counts_targets_eq {
        return refuse(&format!(
            "queries.json counts.targets={} disagrees with target count {}",
            counts_targets
                .map(python_repr_pv)
                .unwrap_or_else(|| "None".into()),
            targets.len()
        ));
    }
    let counts_extracted = counts.get("extracted");
    let counts_extracted_eq = counts_extracted
        .and_then(PValue::as_i64)
        .map(|n| n == targets.len() as i64)
        .unwrap_or(false);
    if !counts_extracted_eq {
        return refuse(&format!(
            "queries.json counts.extracted={} disagrees with target count {}",
            counts_extracted
                .map(python_repr_pv)
                .unwrap_or_else(|| "None".into()),
            targets.len()
        ));
    }
    let mut by_task: std::collections::BTreeMap<String, PValue> = std::collections::BTreeMap::new();
    for query in &queries {
        let task = match query.get("task").and_then(PValue::as_str) {
            Some(task) if !task.is_empty() => task.to_string(),
            _ => {
                return refuse(&format!(
                    "query entry without a task id: {}",
                    python_repr_pv(query)
                ))
            }
        };
        if by_task.contains_key(&task) {
            return refuse(&format!(
                "duplicate query for task {}",
                crate::tools::gov_util::py_repr(&task)
            ));
        }
        by_task.insert(task, query.clone());
    }
    let base = out.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
    let mut tasks_out: Vec<PValue> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (index, target) in targets.iter().enumerate() {
        let task = match target.get("task").and_then(PValue::as_str) {
            Some(task) if !task.is_empty() => task.to_string(),
            _ => return refuse(&format!("targets[{index}] has no task id")),
        };
        let arch = target.get("arch").and_then(PValue::as_str).unwrap_or("");
        if task_seen(&seen, &task) {
            return refuse(&format!(
                "duplicate target task {}",
                crate::tools::gov_util::py_repr(&task)
            ));
        }
        seen.insert(task.clone());
        if arch != "arm" && arch != "x86" {
            let arch_repr = target
                .get("arch")
                .map(python_repr_pv)
                .unwrap_or_else(|| "None".into());
            return refuse(&format!(
                "target {} has unsupported arch {arch_repr}",
                crate::tools::gov_util::py_repr(&task)
            ));
        }
        let query = match by_task.get(&task) {
            Some(q) => q,
            None => {
                return refuse(&format!(
                    "no extracted query for target {}",
                    crate::tools::gov_util::py_repr(&task)
                ))
            }
        };
        if query.get("arch").and_then(PValue::as_str) != Some(arch) {
            let qarch = query
                .get("arch")
                .map(python_repr_pv)
                .unwrap_or_else(|| "None".into());
            return refuse(&format!(
                "target {} arch {} disagrees with query arch {qarch}",
                crate::tools::gov_util::py_repr(&task),
                crate::tools::gov_util::py_repr(arch)
            ));
        }
        if query.get("status").and_then(PValue::as_str) != Some(EXPECTED_STATUS) {
            let status = query
                .get("status")
                .map(python_repr_pv)
                .unwrap_or_else(|| "None".into());
            return refuse(&format!(
                "target {} query status is {status}, expected {}",
                crate::tools::gov_util::py_repr(&task),
                crate::tools::gov_util::py_repr(EXPECTED_STATUS)
            ));
        }
        let source = match query.get("source").and_then(PValue::as_str) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => {
                return refuse(&format!(
                    "target {} query has no recorded source",
                    crate::tools::gov_util::py_repr(&task)
                ))
            }
        };
        if source.to_lowercase().ends_with(".ml") {
            return refuse(&format!(
                "target {} query source points at a .ml proof: {}",
                crate::tools::gov_util::py_repr(&task),
                crate::tools::gov_util::py_repr(&source)
            ));
        }
        if source != QUERY_SOURCE_PROBLEMS && !source.contains("query.txt") {
            return refuse(&format!(
                "target {} query source {} is neither a retrieved query.txt nor {}",
                crate::tools::gov_util::py_repr(&task),
                crate::tools::gov_util::py_repr(&source),
                crate::tools::gov_util::py_repr(QUERY_SOURCE_PROBLEMS)
            ));
        }
        let object_value = match target.get("object").and_then(PValue::as_str) {
            Some(s) => s,
            None => {
                return refuse(&format!(
                    "target {} has no object path",
                    crate::tools::gov_util::py_repr(&task)
                ))
            }
        };
        let spec_value = match target.get("spec").and_then(PValue::as_str) {
            Some(s) => s,
            None => {
                return refuse(&format!(
                    "target {} has no spec path",
                    crate::tools::gov_util::py_repr(&task)
                ))
            }
        };
        let query_value = match query.get("query").and_then(PValue::as_str) {
            Some(s) => s,
            None => {
                return refuse(&format!(
                    "target {} query has no query path",
                    crate::tools::gov_util::py_repr(&task)
                ))
            }
        };
        let object_path = root.join(object_value);
        let spec_path = root.join(spec_value);
        let query_path = root.join(query_value);
        let checks = [
            ("object", &object_path, target.get("object_sha256")),
            ("spec", &spec_path, target.get("spec_sha256")),
            ("query", &query_path, query.get("sha256")),
        ];
        for (label, path, expected) in checks {
            let expected_str = match expected.and_then(PValue::as_str) {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => {
                    return refuse(&format!(
                        "target {} has no declared {label} digest",
                        crate::tools::gov_util::py_repr(&task)
                    ))
                }
            };
            if !path.is_file() {
                return refuse(&format!(
                    "target {} {label} is not a file: {}",
                    crate::tools::gov_util::py_repr(&task),
                    path.display()
                ));
            }
            let actual = match sha256_file(path) {
                Ok(a) => a,
                Err(error) => return refuse(&format!("target sha256 error: {error}")),
            };
            if actual != expected_str.to_lowercase() {
                return refuse(&format!(
                    "target {} {label} digest mismatch: declared={} actual={actual}",
                    crate::tools::gov_util::py_repr(&task),
                    expected_str.to_lowercase()
                ));
            }
        }
        tasks_out.push(PValue::obj(vec![
            ("task", PValue::str(task)),
            ("arch", PValue::str(arch)),
            (
                "object_path",
                PValue::str(relative_to_manifest(&object_path, &base)),
            ),
            (
                "object_sha256",
                target.get("object_sha256").cloned().unwrap_or(PValue::Null),
            ),
            (
                "statement_path",
                PValue::str(relative_to_manifest(&query_path, &base)),
            ),
            (
                "statement_sha256",
                query.get("sha256").cloned().unwrap_or(PValue::Null),
            ),
            ("status", PValue::str(MANIFEST_STATUS)),
            (
                "validation_proof_path",
                PValue::str(relative_to_manifest(&spec_path, &base)),
            ),
            (
                "validation_proof_sha256",
                target.get("spec_sha256").cloned().unwrap_or(PValue::Null),
            ),
        ]));
    }
    if tasks_out.len() != targets.len() {
        return refuse(&format!(
            "emitted task count {} != target count {}",
            tasks_out.len(),
            targets.len()
        ));
    }
    let manifest = PValue::obj(vec![
        ("protocol", PValue::str(PROTOCOL)),
        ("version", PValue::int(VERSION)),
        ("synthetic", PValue::Bool(false)),
        ("generated_by", PValue::str("tools/make_sealed_manifest.py")),
        (
            "source_targets",
            PValue::str("research/sealed/targets.json"),
        ),
        (
            "source_queries",
            PValue::str("research/sealed/queries.json"),
        ),
        ("tasks", PValue::Arr(tasks_out)),
    ]);
    if let Err(error) = write_text(&out, &json_indent2_ordered(&manifest)) {
        return refuse(&error);
    }
    let digest = match sha256_file(&out) {
        Ok(d) => d,
        Err(error) => return refuse(&error),
    };
    println!(
        "wrote research/sealed/harness-manifest.json ({} tasks)",
        targets.len()
    );
    println!("manifest_sha256 {digest}");
    0
}

fn task_seen(set: &std::collections::BTreeSet<String>, task: &str) -> bool {
    set.contains(task)
}

fn python_repr_pv(value: &PValue) -> String {
    match value {
        PValue::Null => "None".into(),
        PValue::Bool(true) => "True".into(),
        PValue::Bool(false) => "False".into(),
        PValue::Int(n) => n.to_string(),
        PValue::UInt(n) => n.to_string(),
        PValue::Float(n) => crate::tools::measurement_util::py_float_repr(*n),
        PValue::Str(s) => crate::tools::gov_util::py_repr(s),
        PValue::Arr(items) => format!(
            "[{}]",
            items
                .iter()
                .map(python_repr_pv)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        PValue::Obj(members) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!(
                    "{}: {}",
                    crate::tools::gov_util::py_repr(k),
                    python_repr_pv(v)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
