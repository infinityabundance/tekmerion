//! Native port of `tools/sealed_preflight.py` (T11.131.6g).
//!
//! Blocking preflight gate for a sealed population run. **Not on the verdict
//! path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::gov_util;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const PROTOCOL: &str = "tekmerion-sealed-preflight";
pub const VERSION: i64 = 1;
pub const TASK: &str = "T11.99.1";
pub const BRANCH_NAMES: [&str; 3] = ["staging", "main", "master"];
pub const RESERVE_PATH: &str = "research/axis-a/sealed-reserve.json";
pub const RESERVE_SCHEMA: &str = "tekmerion.sealed-reserve.v1";
pub const DISCLOSED_ALLOWLIST_PATH: &str = "research/axis-a/disclosed-development-allowlist.json";

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub ok: bool,
    pub detail: J,
    pub summary: String,
}

fn is_hex40(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn load_json(path: &Path) -> Result<J, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!("sealed_preflight: not found: {}", path.display()));
        }
        Err(error) => {
            return Err(format!(
                "sealed_preflight: not JSON: {}: {error}",
                path.display()
            ));
        }
    };
    let value = py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("sealed_preflight: not JSON: {}: {error:?}", path.display()))?;
    if value.as_obj().is_none() {
        return Err(format!(
            "sealed_preflight: expected a JSON object: {}",
            path.display()
        ));
    }
    Ok(value)
}

fn git(repo: &Path, args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new("git");
    cmd.arg("--no-optional-locks").arg("-C").arg(repo);
    for arg in args {
        cmd.arg(arg);
    }
    cmd.output().unwrap_or_else(|error| {
        // Match subprocess's failure shape as closely as possible.
        let _ = error;
        std::process::Output {
            status: std::process::ExitStatus::default(),
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    })
}

fn git_ok(repo: &Path, args: &[&str]) -> bool {
    git(repo, args).status.success()
}

pub fn selected_task_ids(manifest: &J) -> Vec<String> {
    let Some(tasks) = manifest.get("tasks").and_then(J::as_arr) else {
        return Vec::new();
    };
    tasks
        .iter()
        .filter_map(|entry| entry.get("task").and_then(J::as_str).map(|s| s.to_string()))
        .collect()
}

pub fn selected_ops(prereg: &J, prereg_path: &Path) -> (Vec<String>, String) {
    let mut candidates: Vec<String> = Vec::new();
    let mut source = "none".to_string();

    if let Some(targets) = prereg.get("targets").and_then(J::as_arr) {
        if !targets.is_empty() {
            let vals: Vec<String> = targets
                .iter()
                .filter_map(|t| {
                    if t.as_obj().is_some() {
                        t.get("op").and_then(J::as_str).map(|s| s.to_string())
                    } else {
                        None
                    }
                })
                .collect();
            if !vals.is_empty() {
                candidates = vals;
                source = "preregistration.targets".to_string();
            }
        }
    }
    if candidates.is_empty() {
        let sibling = prereg_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("targets.json");
        if sibling.is_file() {
            if let Ok(text) = fs::read_to_string(&sibling) {
                if let Ok(data) = py_json::parse(&text, ParseOptions::relaxed()) {
                    if let Some(targets) = data.get("targets").and_then(J::as_arr) {
                        let vals: Vec<String> = targets
                            .iter()
                            .filter_map(|t| {
                                if t.as_obj().is_some() {
                                    t.get("op").and_then(J::as_str).map(|s| s.to_string())
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if !vals.is_empty() {
                            candidates = vals;
                            source = sibling.to_string_lossy().to_string();
                        }
                    }
                }
            }
        }
    }
    if candidates.is_empty() {
        if let Some(recorded) = prereg
            .get("blindness_check")
            .and_then(|b| b.get("selected_ops_named"))
            .and_then(J::as_arr)
        {
            if !recorded.is_empty() {
                candidates = recorded.iter().map(J::py_str).collect();
                source = "blindness_check".to_string();
            }
        }
    }
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::new();
    for op in candidates {
        if seen.insert(op.clone()) {
            ordered.push(op);
        }
    }
    (ordered, source)
}

pub fn relaxation_ops(prereg: &J, prereg_path: &Path) -> BTreeSet<String> {
    let mut relaxed = BTreeSet::new();
    if let Some(relaxations) = prereg.get("relaxations").and_then(J::as_arr) {
        for entry in relaxations {
            if entry.as_obj().is_some() {
                if let Some(ops) = entry.get("ops").and_then(J::as_arr) {
                    for op in ops {
                        relaxed.insert(op.py_str());
                    }
                }
            }
        }
    }
    let sibling = prereg_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("targets.json");
    if sibling.is_file() {
        if let Ok(text) = fs::read_to_string(&sibling) {
            if let Ok(data) = py_json::parse(&text, ParseOptions::relaxed()) {
                if let Some(ops) = data.get("relaxed_ops").and_then(J::as_arr) {
                    for op in ops {
                        relaxed.insert(op.py_str());
                    }
                }
                if let Some(relaxation) = data.get("relaxation") {
                    if relaxation.as_obj().is_some() {
                        if let Some(ops) = relaxation.get("ops").and_then(J::as_arr) {
                            for op in ops {
                                relaxed.insert(op.py_str());
                            }
                        }
                    }
                }
            }
        }
    }
    relaxed
}

pub fn relaxation_recorded(prereg: &J) -> bool {
    let Some(relaxations) = prereg.get("relaxations").and_then(J::as_arr) else {
        return false;
    };
    relaxations.iter().any(|entry| {
        entry.as_obj().is_some()
            && entry
                .get("ops")
                .map(|v| match v {
                    J::Arr(items) => !items.is_empty(),
                    J::Null => false,
                    _ => true,
                })
                .unwrap_or(false)
    })
}

pub fn task_relaxation_entries(prereg: &J) -> Vec<(String, Vec<String>)> {
    let mut entries = Vec::new();
    let Some(relaxations) = prereg.get("relaxations").and_then(J::as_arr) else {
        return entries;
    };
    for entry in relaxations {
        if entry.as_obj().is_none() {
            continue;
        }
        let kind = match entry.get("kind").and_then(J::as_str) {
            Some(kind) if !kind.trim().is_empty() => kind.to_string(),
            _ => continue,
        };
        let raw = entry.get("tasks").or_else(|| entry.get("task_ids"));
        let Some(items) = raw.and_then(J::as_arr) else {
            continue;
        };
        if items.is_empty() {
            continue;
        }
        let mut tasks: Vec<String> = Vec::new();
        let mut all_ok = true;
        for item in items {
            match item.as_str() {
                Some(text) if !text.trim().is_empty() => tasks.push(text.to_string()),
                _ => {
                    all_ok = false;
                    break;
                }
            }
        }
        if !all_ok {
            continue;
        }
        tasks.sort();
        tasks.dedup();
        entries.push((kind, tasks));
    }
    entries
}

pub fn relaxation_tasks(prereg: &J) -> BTreeSet<String> {
    let mut relaxed = BTreeSet::new();
    for (_, tasks) in task_relaxation_entries(prereg) {
        relaxed.extend(tasks);
    }
    relaxed
}

fn named_in_working_tree(receipts: &Path) -> Vec<String> {
    let files = crate::tools::sealed_common::walk_files_sorted(receipts);
    let mut parts = Vec::new();
    for path in files {
        if let Ok(text) = fs::read(&path) {
            parts.push(String::from_utf8_lossy(&text).into_owned());
        }
    }
    vec![parts.join("\n")]
}

fn named_at_git_ref(repo: &Path, ref_name: &str) {
    let _ = ref_name;
    let _ = repo;
}

fn git_grep_named(repo: &Path, ref_name: &str, needle: &str) -> Result<bool, String> {
    let output = git(
        repo,
        &[
            "grep",
            "-q",
            "-F",
            "-e",
            needle,
            ref_name,
            "--",
            "research/receipts",
        ],
    );
    let code = output.status.code().unwrap_or(1);
    if code == 2 {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if message.is_empty() {
            "git grep failed".to_string()
        } else {
            message
        });
    }
    Ok(code == 0)
}

pub fn reserve_digest(tasks: &[String]) -> String {
    let mut sorted = tasks.to_vec();
    sorted.sort();
    let material: String = sorted.iter().map(|t| format!("{t}\n")).collect();
    sha256::hex(material.as_bytes())
}

fn py_repr_j(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(J::Bool(true)) => "True".to_string(),
        Some(J::Bool(false)) => "False".to_string(),
        Some(J::Str(text)) => gov_util::py_repr(text),
        Some(J::Int(n)) => n.to_string(),
        Some(J::UInt(n)) => n.to_string(),
        Some(J::BigInt(text)) => text.clone(),
        Some(J::Float(v)) => crate::tools::measurement_util::py_float_repr(*v),
        Some(J::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr_j(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(J::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr_j(Some(v))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(J::IntKeyObj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{k}: {}", py_repr_j(Some(v))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn load_reserve(repo: &Path) -> (J, Vec<String>) {
    let path = repo.join(RESERVE_PATH);
    if !path.is_file() {
        return (
            J::obj(Vec::<(String, J)>::new()),
            vec![format!("reserve manifest missing: {}", path.display())],
        );
    }
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            return (
                J::obj(Vec::<(String, J)>::new()),
                vec![format!("reserve manifest unreadable: {error}")],
            )
        }
    };
    let data = match py_json::parse(&text, ParseOptions::relaxed()) {
        Ok(value) => value,
        Err(error) => {
            return (
                J::obj(Vec::<(String, J)>::new()),
                vec![format!("reserve manifest unreadable: {error:?}")],
            )
        }
    };
    if data.as_obj().is_none() {
        return (
            J::obj(Vec::<(String, J)>::new()),
            vec!["reserve manifest must be a JSON object".to_string()],
        );
    }
    let mut failures = Vec::new();
    if data.get("schema").and_then(J::as_str) != Some(RESERVE_SCHEMA) {
        failures.push(format!(
            "reserve schema is {}, expected {}",
            py_repr_j(data.get("schema")),
            gov_util::py_repr(RESERVE_SCHEMA)
        ));
    }
    let tasks = match data.get("tasks").and_then(J::as_arr) {
        Some(items)
            if !items.is_empty()
                && items
                    .iter()
                    .all(|t| matches!(t.as_str(), Some(s) if !s.is_empty())) =>
        {
            items
                .iter()
                .map(|t| t.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        }
        _ => {
            failures
                .push("reserve tasks must be a non-empty list of non-empty strings".to_string());
            Vec::new()
        }
    };
    let unique: BTreeSet<String> = tasks.iter().cloned().collect();
    if unique.len() != tasks.len() {
        failures.push("reserve tasks contains duplicate ids".to_string());
    }
    let size = data.get("size");
    let size_int = size
        .filter(|v| matches!(v, J::Int(_) | J::UInt(_)))
        .and_then(J::as_i64);
    let size_bool = matches!(size, Some(J::Bool(_)));
    if size_bool || size_int != Some(tasks.len() as i64) {
        failures.push(format!(
            "reserve size {} does not match {} task ids",
            py_repr_j(size),
            tasks.len()
        ));
    }
    let recorded = data.get("sha256");
    let computed = if tasks.is_empty() {
        String::new()
    } else {
        reserve_digest(&tasks)
    };
    if recorded.and_then(J::as_str) != Some(computed.as_str()) {
        failures.push(format!(
            "reserve sha256 {} does not match the task list {}",
            py_repr_j(recorded),
            gov_util::py_repr(&computed)
        ));
    }
    (data, failures)
}

pub fn check_reserve(repo: &Path, manifest: &J, extra_spent: &[String]) -> CheckResult {
    let (data, mut failures) = load_reserve(repo);
    let reserve_set: BTreeSet<String> = data
        .get("tasks")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|t| t.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let mut spent_sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let disclosed = repo.join(DISCLOSED_ALLOWLIST_PATH);
    if !disclosed.is_file() {
        failures.push(format!(
            "disclosed allow-list missing: {}",
            disclosed.display()
        ));
    } else {
        match fs::read_to_string(&disclosed)
            .map_err(|e| format!("{e}"))
            .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).map_err(|e| format!("{e:?}")))
        {
            Ok(document) => {
                if document.as_obj().is_some() {
                    if let Some(spent) = document.get("spent") {
                        if let Some(members) = spent.as_obj() {
                            spent_sources.insert(
                                disclosed.to_string_lossy().to_string(),
                                members.iter().map(|(k, _)| k.clone()).collect(),
                            );
                        } else if let Some(members) = spent.as_int_key_obj() {
                            spent_sources.insert(
                                disclosed.to_string_lossy().to_string(),
                                members.iter().map(|(k, _)| k.to_string()).collect(),
                            );
                        } else {
                            failures.push("disclosed allow-list has no spent object".to_string());
                        }
                    } else {
                        failures.push("disclosed allow-list has no spent object".to_string());
                    }
                } else {
                    failures.push("disclosed allow-list has no spent object".to_string());
                }
            }
            Err(error) => {
                failures.push(format!("disclosed allow-list unreadable: {error}"));
            }
        }
    }

    for raw in extra_spent {
        let path = PathBuf::from(raw);
        let path = if path.is_absolute() {
            path
        } else {
            repo.join(path)
        };
        if !path.is_file() {
            failures.push(format!("spent manifest missing: {}", path.display()));
            continue;
        }
        match fs::read_to_string(&path)
            .map_err(|e| format!("{e}"))
            .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).map_err(|e| format!("{e:?}")))
        {
            Ok(document) => {
                let spent = document.get("spent");
                if let Some(members) = spent.and_then(J::as_obj) {
                    spent_sources.insert(
                        path.to_string_lossy().to_string(),
                        members.iter().map(|(k, _)| k.clone()).collect(),
                    );
                } else if let Some(members) = spent.and_then(J::as_int_key_obj) {
                    spent_sources.insert(
                        path.to_string_lossy().to_string(),
                        members.iter().map(|(k, _)| k.to_string()).collect(),
                    );
                } else {
                    failures.push(format!(
                        "spent manifest has no spent object: {}",
                        path.display()
                    ));
                }
            }
            Err(error) => {
                failures.push(format!(
                    "spent manifest unreadable: {}: {error}",
                    path.display()
                ));
            }
        }
    }

    let selected: BTreeSet<String> = selected_task_ids(manifest).into_iter().collect();
    let mut leaks: Vec<(String, Vec<String>)> = Vec::new();
    for (source, ids) in &spent_sources {
        let hit: Vec<String> = reserve_set.intersection(ids).cloned().collect();
        if !hit.is_empty() {
            leaks.push((source.clone(), hit));
        }
    }
    let selected_hits: Vec<String> = reserve_set.intersection(&selected).cloned().collect();
    if !selected_hits.is_empty() {
        leaks.push(("selected_population".to_string(), selected_hits));
    }
    for (source, hits) in &leaks {
        failures.push(format!("reserve id in {source}: {}", hits.join(",")));
    }
    let detail = J::obj([
        ("ok", J::Bool(failures.is_empty())),
        (
            "reserve_path",
            J::str(repo.join(RESERVE_PATH).to_string_lossy().to_string()),
        ),
        ("reserve_size", J::int(reserve_set.len() as i64)),
        ("selected_count", J::int(selected.len() as i64)),
        (
            "spent_sources",
            J::obj(
                spent_sources
                    .iter()
                    .map(|(k, v)| (k.clone(), J::int(v.len() as i64)))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "leaks",
            J::obj(
                leaks
                    .iter()
                    .map(|(k, v)| (k.clone(), J::Arr(v.iter().cloned().map(J::str).collect())))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "failures",
            J::Arr(failures.iter().cloned().map(J::str).collect()),
        ),
    ]);
    let summary = format!(
        "reserve={} selected={} spent_sources={} leaks={}",
        reserve_set.len(),
        selected.len(),
        spent_sources.len(),
        leaks.iter().map(|(_, hits)| hits.len()).sum::<usize>()
    );
    CheckResult {
        ok: failures.is_empty(),
        detail,
        summary,
    }
}

pub fn check_blindness(
    prereg: &J,
    prereg_path: &Path,
    manifest: &J,
    receipts: &Path,
    receipts_at: Option<&str>,
    repo: &Path,
) -> CheckResult {
    let tasks = selected_task_ids(manifest);
    let (ops, ops_source) = selected_ops(prereg, prereg_path);
    let named: Box<dyn Fn(&str) -> Result<bool, String>> = if let Some(ref_name) = receipts_at {
        let repo = repo.to_path_buf();
        let ref_owned = ref_name.to_string();
        Box::new(move |needle: &str| git_grep_named(&repo, &ref_owned, needle))
    } else if !receipts.is_dir() {
        let corpus = receipts.to_string_lossy().to_string();
        let detail = J::obj([
            ("corpus", J::str(receipts.to_string_lossy().to_string())),
            (
                "failures",
                J::Arr(vec![J::str(format!(
                    "receipts directory missing: {corpus}"
                ))]),
            ),
        ]);
        return CheckResult {
            ok: false,
            detail,
            summary: format!("receipts directory missing: {}", receipts.display()),
        };
    } else {
        let corpus = named_in_working_tree(receipts)
            .into_iter()
            .next()
            .unwrap_or_default();
        Box::new(move |needle: &str| Ok(corpus.contains(needle)))
    };
    let corpus_label = if let Some(ref_name) = receipts_at {
        format!("git:{ref_name}")
    } else {
        receipts.to_string_lossy().to_string()
    };
    let mut named_tasks: Vec<String> = Vec::new();
    for task in &tasks {
        match named(task) {
            Ok(true) => named_tasks.push(task.clone()),
            Ok(false) => {}
            Err(message) => {
                let detail = J::obj([
                    ("ok", J::Bool(false)),
                    (
                        "failures",
                        J::Arr(vec![J::str(format!("git grep failed: {message}"))]),
                    ),
                ]);
                return CheckResult {
                    ok: false,
                    detail,
                    summary: "git grep failed".to_string(),
                };
            }
        }
    }
    named_tasks.sort();
    let mut named_ops: Vec<String> = Vec::new();
    for op in &ops {
        match named(op) {
            Ok(true) => named_ops.push(op.clone()),
            Ok(false) => {}
            Err(message) => {
                let detail = J::obj([
                    ("ok", J::Bool(false)),
                    (
                        "failures",
                        J::Arr(vec![J::str(format!("git grep failed: {message}"))]),
                    ),
                ]);
                return CheckResult {
                    ok: false,
                    detail,
                    summary: "git grep failed".to_string(),
                };
            }
        }
    }
    named_ops.sort();
    let relaxed = relaxation_recorded(prereg);
    let mut relaxed_set: Vec<String> = relaxation_ops(prereg, prereg_path).into_iter().collect();
    relaxed_set.sort();
    let task_entries = task_relaxation_entries(prereg);
    let relaxed_tasks_set = relaxation_tasks(prereg);
    let mut relaxed_task_ids: Vec<String> = relaxed_tasks_set.iter().cloned().collect();
    relaxed_task_ids.sort();
    let mut relaxed_named_tasks: Vec<String> = named_tasks
        .iter()
        .filter(|t| relaxed_tasks_set.contains(*t))
        .cloned()
        .collect();
    relaxed_named_tasks.sort();
    let mut unrelaxed_named_tasks: Vec<String> = named_tasks
        .iter()
        .filter(|t| !relaxed_tasks_set.contains(*t))
        .cloned()
        .collect();
    unrelaxed_named_tasks.sort();

    let mut failures: Vec<String> = Vec::new();
    if !unrelaxed_named_tasks.is_empty() {
        failures.push(format!(
            "selected task id(s) named: {}",
            unrelaxed_named_tasks.join(",")
        ));
    }
    if !relaxed && !named_ops.is_empty() {
        failures.push(format!(
            "selected op token(s) named without a recorded relaxation: {}",
            named_ops.join(",")
        ));
    }
    let detail = J::obj([
        ("ok", J::Bool(failures.is_empty())),
        ("corpus", J::str(corpus_label.clone())),
        ("ops_source", J::str(ops_source)),
        (
            "selected_task_ids_named",
            J::Arr(named_tasks.iter().cloned().map(J::str).collect()),
        ),
        (
            "selected_task_ids_relaxed",
            J::Arr(relaxed_named_tasks.iter().cloned().map(J::str).collect()),
        ),
        (
            "selected_task_ids_unrelaxed",
            J::Arr(unrelaxed_named_tasks.iter().cloned().map(J::str).collect()),
        ),
        (
            "selected_ops_named",
            J::Arr(named_ops.iter().cloned().map(J::str).collect()),
        ),
        ("relaxation_recorded", J::Bool(relaxed)),
        (
            "relaxed_ops",
            J::Arr(relaxed_set.iter().cloned().map(J::str).collect()),
        ),
        (
            "relaxed_task_ids",
            J::Arr(relaxed_task_ids.iter().cloned().map(J::str).collect()),
        ),
        (
            "task_relaxation_entries",
            J::Arr(
                task_entries
                    .iter()
                    .map(|(kind, tasks)| {
                        J::obj([
                            ("kind", J::str(kind.clone())),
                            ("tasks", J::Arr(tasks.iter().cloned().map(J::str).collect())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "failures",
            J::Arr(failures.iter().cloned().map(J::str).collect()),
        ),
    ]);
    let summary = format!(
        "selected_tasks_named=[{}] op_tokens_named=[{}] unrelaxed_tasks_named=[{}] relaxation_recorded={} relaxed_task_ids=[{}] relaxed_ops=[{}] relaxation_kinds=[{}] corpus={}",
        named_tasks.join(","),
        named_ops.join(","),
        unrelaxed_named_tasks.join(","),
        if relaxed { "true" } else { "false" },
        relaxed_task_ids.join(","),
        relaxed_set.join(","),
        task_entries.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>().join(","),
        corpus_label
    );
    let _ = named_at_git_ref;
    CheckResult {
        ok: failures.is_empty(),
        detail,
        summary,
    }
}

pub fn check_freeze_identity(
    guard: &J,
    manifest: &J,
    manifest_path: &Path,
    repo: &Path,
) -> CheckResult {
    let mut failures: Vec<String> = Vec::new();
    let freeze_commit_raw = guard.get("freeze_commit");
    let freeze_commit = freeze_commit_raw.and_then(J::as_str).unwrap_or("");
    if !is_hex40(freeze_commit) {
        failures.push(format!(
            "guard freeze_commit is not a 40-hex sha1: {}",
            py_repr_j(freeze_commit_raw)
        ));
    }
    let mut refs: Vec<(String, String)> = Vec::new();
    if let Some(tag) = guard.get("freeze_tag").and_then(J::as_str) {
        if !tag.is_empty() {
            refs.push(("guard_manifest.freeze_tag".to_string(), tag.to_string()));
        }
    }
    let sealed_guard = manifest.get("sealed_guard");
    if let Some(tag) = sealed_guard
        .and_then(|g| g.get("freeze_tag"))
        .and_then(J::as_str)
    {
        if !tag.is_empty() {
            refs.push((
                "manifest.sealed_guard.freeze_tag".to_string(),
                tag.to_string(),
            ));
        }
    }
    if refs.is_empty() {
        failures
            .push("no freeze_tag recorded in the guard manifest or sealed_guard block".to_string());
    }
    let distinct: BTreeSet<String> = refs.iter().map(|(_, v)| v.clone()).collect();
    if distinct.len() > 1 {
        failures.push(format!(
            "freeze_tag values disagree: {}",
            distinct.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let mut resolved: Option<String> = None;
    for (where_, ref_value) in &refs {
        if BRANCH_NAMES.contains(&ref_value.as_str()) {
            failures.push(format!(
                "{where_}={} is a branch name",
                gov_util::py_repr(ref_value)
            ));
            continue;
        }
        if git_ok(
            repo,
            &[
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/{ref_value}"),
            ],
        ) {
            failures.push(format!(
                "{where_}={} exists under refs/heads/ (a branch, not immutable)",
                gov_util::py_repr(ref_value)
            ));
            continue;
        }
        let got = if is_hex40(ref_value) {
            let check = git(
                repo,
                &["cat-file", "-e", &format!("{ref_value}^{{commit}}")],
            );
            if !check.status.success() {
                failures.push(format!(
                    "{where_}={} is not a commit in this repository",
                    gov_util::py_repr(ref_value)
                ));
                continue;
            }
            ref_value.to_lowercase()
        } else {
            if !git_ok(
                repo,
                &[
                    "show-ref",
                    "--verify",
                    "--quiet",
                    &format!("refs/tags/{ref_value}"),
                ],
            ) {
                failures.push(format!(
                    "{where_}={} is neither a commit SHA nor a tag",
                    gov_util::py_repr(ref_value)
                ));
                continue;
            }
            let result = git(
                repo,
                &["rev-parse", "--verify", &format!("{ref_value}^{{commit}}")],
            );
            if !result.status.success() {
                failures.push(format!(
                    "{where_}={} does not resolve to a commit",
                    gov_util::py_repr(ref_value)
                ));
                continue;
            }
            String::from_utf8_lossy(&result.stdout)
                .trim()
                .to_lowercase()
        };
        if !freeze_commit.is_empty() && got != freeze_commit {
            failures.push(format!(
                "{where_}={} resolves to {got}, not freeze_commit {freeze_commit}",
                gov_util::py_repr(ref_value)
            ));
            continue;
        }
        resolved = Some(got);
    }

    let mut attestation_path: Option<PathBuf> = None;
    if let Some(rel) = sealed_guard
        .and_then(|g| g.get("freeze_attestation"))
        .and_then(J::as_str)
    {
        attestation_path = Some(
            manifest_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(rel),
        );
    }
    let mut source_commit: Option<String> = None;
    if let Some(path) = &attestation_path {
        if path.is_file() {
            match load_json(path) {
                Ok(att) => {
                    let source = att.get("source_commit");
                    source_commit = source.map(J::py_str);
                    let source_str = source.and_then(J::as_str).unwrap_or("");
                    if !is_hex40(source_str) {
                        failures.push(format!(
                            "attestation source_commit is not a 40-hex sha1: {}",
                            py_repr_j(source)
                        ));
                    } else if !freeze_commit.is_empty() && source_str != freeze_commit {
                        failures.push(format!(
                            "attestation source_commit {source_str} is not freeze_commit {freeze_commit}"
                        ));
                    }
                    let att_tag = att.get("freeze_tag");
                    let guard_tag = guard.get("freeze_tag");
                    if !j_eq(att_tag, guard_tag) {
                        failures.push(format!(
                            "attestation freeze_tag {} disagrees with guard freeze_tag {}",
                            py_repr_j(att_tag),
                            py_repr_j(guard_tag)
                        ));
                    }
                }
                Err(message) => failures.push(message),
            }
        } else {
            failures.push(format!("freeze attestation not found: {}", path.display()));
        }
    } else {
        failures.push("manifest has no sealed_guard.freeze_attestation to check".to_string());
    }

    let detail = J::obj([
        ("ok", J::Bool(failures.is_empty())),
        (
            "freeze_commit",
            freeze_commit_raw.cloned().unwrap_or(J::Null),
        ),
        (
            "refs",
            J::Arr(
                refs.iter()
                    .map(|(where_, value)| {
                        J::obj([
                            ("where", J::str(where_.clone())),
                            ("value", J::str(value.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "resolved_commit",
            resolved.clone().map(J::str).unwrap_or(J::Null),
        ),
        (
            "source_commit",
            source_commit.clone().map(J::str).unwrap_or(J::Null),
        ),
        (
            "attestation",
            attestation_path
                .as_ref()
                .map(|p| J::str(p.to_string_lossy().to_string()))
                .unwrap_or(J::Null),
        ),
        (
            "failures",
            J::Arr(failures.iter().cloned().map(J::str).collect()),
        ),
    ]);
    let py_value = |v: Option<&J>| match v {
        None | Some(J::Null) => "None".to_string(),
        Some(J::Str(text)) => text.clone(),
        Some(other) => other.py_str(),
    };
    let summary = format!(
        "freeze_tag={} resolved={} source_commit={}",
        py_value(guard.get("freeze_tag")),
        py_value(resolved.as_ref().map(|s| J::Str(s.clone())).as_ref()),
        py_value(source_commit.as_ref().map(|s| J::Str(s.clone())).as_ref())
    );
    CheckResult {
        ok: failures.is_empty(),
        detail,
        summary,
    }
}

fn j_eq(a: Option<&J>, b: Option<&J>) -> bool {
    match (a, b) {
        (None, None) => true,
        (None, Some(J::Null)) | (Some(J::Null), None) => true,
        (Some(x), Some(y)) => x.dumps_canonical(true) == y.dumps_canonical(true),
        _ => false,
    }
}

pub fn check_jail_selftest(
    repo: &Path,
    selftest: &Path,
    cap_sh: &Path,
    cap: &str,
    timeout: i64,
    no_cap: bool,
) -> CheckResult {
    if !selftest.is_file() {
        let failure = format!("selftest not found: {}", selftest.display());
        return CheckResult {
            ok: false,
            detail: J::obj([
                ("ok", J::Bool(false)),
                ("failures", J::Arr(vec![J::str(failure.clone())])),
            ]),
            summary: failure,
        };
    }
    let command: Vec<String> = if !no_cap && cap_sh.is_file() {
        vec![
            cap_sh.to_string_lossy().to_string(),
            "--timeout".to_string(),
            timeout.to_string(),
            cap.to_string(),
            "--".to_string(),
            selftest.to_string_lossy().to_string(),
        ]
    } else {
        vec![selftest.to_string_lossy().to_string()]
    };
    let mut cmd = Command::new(&command[0]);
    cmd.args(&command[1..]).current_dir(repo);
    let output = match cmd.output() {
        Ok(output) => output,
        Err(error) => {
            let failure = format!("jail selftest error: {error}");
            return CheckResult {
                ok: false,
                detail: J::obj([
                    ("ok", J::Bool(false)),
                    ("failures", J::Arr(vec![J::str(failure.clone())])),
                ]),
                summary: failure,
            };
        }
    };
    let rc = output.status.code().unwrap_or(-1) as i64;
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let lines: Vec<String> = combined
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.to_string())
        .collect();
    let tail: Vec<J> = lines
        .iter()
        .rev()
        .take(5)
        .rev()
        .cloned()
        .map(J::str)
        .collect();
    let mut detail = J::obj([
        ("ok", J::Bool(rc == 0)),
        ("rc", J::int(rc)),
        (
            "command",
            J::Arr(command.iter().cloned().map(J::str).collect()),
        ),
        ("tail", J::Arr(tail)),
    ]);
    if rc != 0 {
        detail.insert(
            "failures",
            J::Arr(vec![J::str(format!("jail selftest rc={rc}"))]),
        );
    }
    let summary = format!("rc={} command={}", rc, command.join(" "));
    CheckResult {
        ok: rc == 0,
        detail,
        summary,
    }
}

pub fn check_digest_pins(
    prereg: &J,
    manifest_path: &Path,
    guard_path: &Path,
    freeze_path: &Path,
) -> CheckResult {
    let recorded = prereg.get("digests");
    let recorded_obj = recorded.and_then(J::as_obj);
    if recorded_obj.map(|o| o.is_empty()).unwrap_or(true) {
        return CheckResult {
            ok: false,
            detail: J::obj([
                ("ok", J::Bool(false)),
                (
                    "failures",
                    J::Arr(vec![J::str("no digests recorded in the preregistration")]),
                ),
            ]),
            summary: "recorded=no".to_string(),
        };
    }
    let recorded = recorded.unwrap();
    let mut failures: Vec<String> = Vec::new();
    let mut computed: BTreeMap<String, String> = BTreeMap::new();
    for (label, path) in [
        ("manifest", manifest_path),
        ("guard", guard_path),
        ("freeze", freeze_path),
    ] {
        if !path.is_file() {
            failures.push(format!("{label} not found: {}", path.display()));
            continue;
        }
        computed.insert(label.to_string(), sha256_file(path).unwrap_or_default());
    }
    let manifest_name = manifest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let manifest_key = if manifest_name.contains("jail") {
        "harness_manifest_jail_sha256"
    } else {
        "harness_manifest_sha256"
    };
    let pins = [
        ("manifest", manifest_key, format!("digests.{manifest_key}")),
        (
            "guard",
            "guard_manifest_sha256",
            "digests.guard_manifest_sha256".to_string(),
        ),
        (
            "freeze",
            "frozen_json_sha256",
            "digests.frozen_json_sha256".to_string(),
        ),
    ];
    for (label, key, where_) in pins {
        let Some(actual) = computed.get(label) else {
            continue;
        };
        let expected = recorded.get(key);
        let Some(expected_str) = expected.and_then(J::as_str) else {
            failures.push(format!("{where_} is not recorded"));
            continue;
        };
        if actual != &expected_str.to_lowercase() {
            failures.push(format!(
                "{label} digest {actual} != {where_} {}",
                expected_str.to_lowercase()
            ));
        }
    }

    let mut attestation_path = manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("freeze-attestation.json");
    let manifest_data = match load_json(manifest_path) {
        Ok(value) => value,
        Err(message) => {
            failures.push(message);
            J::obj(Vec::<(String, J)>::new())
        }
    };
    if let Some(rel) = manifest_data
        .get("sealed_guard")
        .and_then(|g| g.get("freeze_attestation"))
        .and_then(J::as_str)
    {
        attestation_path = manifest_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(rel);
    }
    if attestation_path.is_file() {
        let digest = sha256_file(&attestation_path).unwrap_or_default();
        computed.insert("attestation".to_string(), digest.clone());
        let expected = recorded.get("freeze_attestation_sha256");
        match expected.and_then(J::as_str) {
            None => failures.push("digests.freeze_attestation_sha256 is not recorded".to_string()),
            Some(expected) => {
                let lower = expected.to_lowercase();
                if digest != lower {
                    failures.push(format!(
                        "attestation digest {digest} != digests.freeze_attestation_sha256 {lower}"
                    ));
                }
            }
        }
    } else {
        failures.push(format!(
            "freeze attestation not found: {}",
            attestation_path.display()
        ));
    }
    let detail = J::obj([
        ("ok", J::Bool(failures.is_empty())),
        (
            "computed",
            J::obj(
                computed
                    .iter()
                    .map(|(k, v)| (k.clone(), J::str(v.clone())))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("manifest_key", J::str(manifest_key)),
        (
            "failures",
            J::Arr(failures.iter().cloned().map(J::str).collect()),
        ),
    ]);
    let summary = format!(
        "manifest={} guard={} freeze={} attestation={}",
        computed
            .get("manifest")
            .map(|s| s.as_str())
            .unwrap_or("None"),
        computed.get("guard").map(|s| s.as_str()).unwrap_or("None"),
        computed.get("freeze").map(|s| s.as_str()).unwrap_or("None"),
        computed
            .get("attestation")
            .map(|s| s.as_str())
            .unwrap_or("None")
    );
    CheckResult {
        ok: failures.is_empty(),
        detail,
        summary,
    }
}

pub struct Options {
    pub preregistration: String,
    pub manifest: String,
    pub guards: String,
    pub freeze: String,
    pub stamp: Option<String>,
    pub repo_root: String,
    pub receipts: Option<String>,
    pub receipts_at: Option<String>,
    pub jail_selftest: Option<String>,
    pub cap_sh: Option<String>,
    pub cap: String,
    pub selftest_timeout: i64,
    pub no_cap_selftest: bool,
    pub spent_manifest: Vec<String>,
}

fn parse_args(argv: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        preregistration: String::new(),
        manifest: String::new(),
        guards: String::new(),
        freeze: String::new(),
        stamp: None,
        repo_root: ".".to_string(),
        receipts: None,
        receipts_at: None,
        jail_selftest: None,
        cap_sh: None,
        cap: "8G".to_string(),
        selftest_timeout: 300,
        no_cap_selftest: false,
        spent_manifest: Vec::new(),
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        let mut take = || -> Result<String, String> {
            if i + 1 >= argv.len() {
                return Err(format!("argument {arg}: expected one argument"));
            }
            let value = argv[i + 1].clone();
            i += 2;
            Ok(value)
        };
        match arg {
            "--preregistration" => opts.preregistration = take()?,
            "--manifest" => opts.manifest = take()?,
            "--guards" => opts.guards = take()?,
            "--freeze" => opts.freeze = take()?,
            "--stamp" => opts.stamp = Some(take()?),
            "--repo-root" => opts.repo_root = take()?,
            "--receipts" => opts.receipts = Some(take()?),
            "--receipts-at" => opts.receipts_at = Some(take()?),
            "--jail-selftest" => opts.jail_selftest = Some(take()?),
            "--cap-sh" => opts.cap_sh = Some(take()?),
            "--cap" => opts.cap = take()?,
            "--selftest-timeout" => {
                let value = take()?;
                opts.selftest_timeout = value.parse().map_err(|_| {
                    format!("argument --selftest-timeout: invalid int value: '{value}'")
                })?;
            }
            "--no-cap-selftest" => {
                opts.no_cap_selftest = true;
                i += 1;
            }
            "--spent-manifest" => opts.spent_manifest.push(take()?),
            "-h" | "--help" => {
                println!("usage: sealed_preflight --preregistration FILE --manifest FILE --guards FILE --freeze FILE [options]");
                std::process::exit(0);
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
    }
    if opts.preregistration.is_empty() {
        return Err("the following arguments are required: --preregistration".to_string());
    }
    if opts.manifest.is_empty() {
        return Err("the following arguments are required: --manifest".to_string());
    }
    if opts.guards.is_empty() {
        return Err("the following arguments are required: --guards".to_string());
    }
    if opts.freeze.is_empty() {
        return Err("the following arguments are required: --freeze".to_string());
    }
    Ok(opts)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let opts = match parse_args(argv) {
        Ok(opts) => opts,
        Err(message) => {
            eprintln!("sealed_preflight: error: {message}");
            return 2;
        }
    };
    let repo = crate::tools::gov_util::realpath_py(Path::new(&opts.repo_root));
    let prereg_path = PathBuf::from(&opts.preregistration);
    let manifest_path = PathBuf::from(&opts.manifest);
    let guard_path = PathBuf::from(&opts.guards);
    let freeze_path = PathBuf::from(&opts.freeze);

    let prereg = match load_json(&prereg_path) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 2;
        }
    };
    let manifest = match load_json(&manifest_path) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 2;
        }
    };
    let guard = match load_json(&guard_path) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 2;
        }
    };
    let receipts = opts
        .receipts
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| repo.join("research/receipts"));
    let selftest = opts
        .jail_selftest
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| repo.join("tools/sealed_jail_selftest.sh"));
    let cap_sh = opts
        .cap_sh
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| repo.join("tools/cap.sh"));

    let mut checks: Vec<(String, CheckResult)> = Vec::new();
    let mut failures: Vec<String> = Vec::new();

    let blindness = check_blindness(
        &prereg,
        &prereg_path,
        &manifest,
        &receipts,
        opts.receipts_at.as_deref(),
        &repo,
    );
    if !blindness.ok {
        failures.push(format!(
            "blindness: {}",
            detail_failures(&blindness.detail).join("; ")
        ));
    }
    checks.push(("blindness".to_string(), blindness));

    let freeze_identity = check_freeze_identity(&guard, &manifest, &manifest_path, &repo);
    if !freeze_identity.ok {
        failures.push(format!(
            "freeze_identity: {}",
            detail_failures(&freeze_identity.detail).join("; ")
        ));
    }
    checks.push(("freeze_identity".to_string(), freeze_identity));

    let jail = check_jail_selftest(
        &repo,
        &selftest,
        &cap_sh,
        &opts.cap,
        opts.selftest_timeout,
        opts.no_cap_selftest,
    );
    if !jail.ok {
        let detail_failures_list = detail_failures(&jail.detail);
        let list = if detail_failures_list.is_empty() {
            vec!["failed".to_string()]
        } else {
            detail_failures_list
        };
        failures.push(format!("jail_selftest: {}", list.join("; ")));
    }
    checks.push(("jail_selftest".to_string(), jail));

    let digest_pins = check_digest_pins(&prereg, &manifest_path, &guard_path, &freeze_path);
    if !digest_pins.ok {
        failures.push(format!(
            "digest_pins: {}",
            detail_failures(&digest_pins.detail).join("; ")
        ));
    }
    checks.push(("digest_pins".to_string(), digest_pins));

    let reserve = check_reserve(&repo, &manifest, &opts.spent_manifest);
    if !reserve.ok {
        failures.push(format!(
            "reserve: {}",
            detail_failures(&reserve.detail).join("; ")
        ));
    }
    checks.push(("reserve".to_string(), reserve));

    for name in [
        "blindness",
        "freeze_identity",
        "jail_selftest",
        "digest_pins",
        "reserve",
    ] {
        let result = checks.iter().find(|(n, _)| n == name).unwrap();
        println!(
            "PREFLIGHT CHECK {name} {} {}",
            if result.1.ok { "OK" } else { "FAIL" },
            result.1.summary
        );
    }

    let computed_digests = checks
        .iter()
        .find(|(n, _)| n == "digest_pins")
        .and_then(|c| c.1.detail.get("computed").cloned())
        .unwrap_or(J::Null);
    let manifest_key = checks
        .iter()
        .find(|(n, _)| n == "digest_pins")
        .and_then(|c| c.1.detail.get("manifest_key").cloned())
        .unwrap_or(J::Null);
    let get_computed = |key: &str| -> J { computed_digests.get(key).cloned().unwrap_or(J::Null) };
    let stamp = J::obj([
        ("protocol", J::str(PROTOCOL)),
        ("version", J::int(VERSION)),
        ("task", J::str(TASK)),
        ("ok", J::Bool(failures.is_empty())),
        ("preregistration", J::str(opts.preregistration.clone())),
        ("manifest", J::str(opts.manifest.clone())),
        ("guards", J::str(opts.guards.clone())),
        ("freeze", J::str(opts.freeze.clone())),
        (
            "receipts_at",
            opts.receipts_at.clone().map(J::str).unwrap_or(J::Null),
        ),
        (
            "digests",
            J::obj([
                ("manifest", get_computed("manifest")),
                ("guard_manifest", get_computed("guard")),
                ("frozen_json", get_computed("freeze")),
                ("freeze_attestation", get_computed("attestation")),
                ("manifest_key", manifest_key),
            ]),
        ),
        (
            "checks",
            J::obj(
                checks
                    .iter()
                    .map(|(k, v)| (k.clone(), v.detail.clone()))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "failures",
            J::Arr(failures.iter().cloned().map(J::str).collect()),
        ),
    ]);
    if let Some(stamp_path) = &opts.stamp {
        let path = PathBuf::from(stamp_path);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let text = format!("{}\n", stamp.dumps_pretty(2, true, true));
        if let Err(error) = fs::write(&path, text) {
            eprintln!(
                "sealed_preflight: cannot write stamp {}: {error}",
                path.display()
            );
            return 2;
        }
    }
    if !failures.is_empty() {
        println!("PREFLIGHT FAIL reason={}", failures.join(" | "));
        return 2;
    }
    println!("PREFLIGHT OK");
    0
}

fn detail_failures(detail: &J) -> Vec<String> {
    detail
        .get("failures")
        .and_then(J::as_arr)
        .map(|items| items.iter().map(J::py_str).collect())
        .unwrap_or_default()
}
