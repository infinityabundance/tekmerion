//! Machine-readable evidence supersession (T11.131.2a port of
//! `tools/supersession.py`). **Not on the verdict path.**
//!
//! Reads `research/axis-a/supersessions.json`, recomputes every recorded digest
//! from the working tree, refuses missing/mismatched digests, duplicate edges
//! and cycles, and reports the current and superseded records for a task. The
//! registry is a status record, not a proof, certificate or admission; it never
//! edits an evidence byte.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA_REGISTRY: &str = "tekmerion.supersessions/1";
pub const SCHEMA_STATUS: &str = "tekmerion.supersession-status/1";
pub const REGISTRY_RELATIVE: &str = "research/axis-a/supersessions.json";

pub const ENTRY_FIELDS: &[&str] = &[
    "id",
    "task",
    "superseded",
    "superseding",
    "reason",
    "claim",
    "recorded_at",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError(pub String);

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RegistryError {}

fn py_repr(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn registry_path(repo_root: &Path, registry: Option<&str>) -> PathBuf {
    match registry {
        Some(value) => PathBuf::from(value),
        None => repo_root.join(REGISTRY_RELATIVE),
    }
}

#[derive(Debug, Clone)]
pub struct Registry {
    pub path: String,
    pub schema: Json,
    pub entries: Vec<Json>,
    /// The original document (used by status output where `supersessions`
    /// carries the entries verbatim).
    pub document: Json,
}

pub fn load_registry(repo_root: &Path, registry: Option<&str>) -> Result<Registry, RegistryError> {
    let path = registry_path(repo_root, registry);
    if !path.is_file() {
        return Err(RegistryError(format!(
            "registry not found: {}",
            path.display()
        )));
    }
    let bytes = std::fs::read(&path).map_err(|error| {
        RegistryError(format!(
            "registry is not readable JSON: {}: {error}",
            path.display()
        ))
    })?;
    let body = json::parse_exact(&bytes).map_err(|error| {
        RegistryError(format!(
            "registry is not readable JSON: {}: {error}",
            path.display()
        ))
    })?;
    let (schema, entries) = match &body {
        Json::Arr(items) => (Json::Null, items.clone()),
        Json::Obj(map) => {
            let schema = map.get("schema").cloned().unwrap_or(Json::Null);
            let entries = map
                .get("supersessions")
                .or_else(|| map.get("entries"))
                .cloned();
            let Some(entries) = entries else {
                return Err(RegistryError(
                    "registry must carry a 'supersessions' array".to_string(),
                ));
            };
            match entries {
                Json::Arr(items) => (schema, items),
                _ => {
                    return Err(RegistryError(
                        "registry must carry a 'supersessions' array".to_string(),
                    ))
                }
            }
        }
        _ => {
            return Err(RegistryError(
                "registry must be a JSON object or array".to_string(),
            ))
        }
    };
    Ok(Registry {
        path: path.to_string_lossy().into_owned(),
        schema,
        entries,
        document: body,
    })
}

fn record_problem(
    record: Option<&Json>,
    side: &str,
    where_: &str,
    repo_root: &Path,
    problems: &mut Vec<String>,
) -> (Option<String>, Option<String>, Option<String>) {
    let Some(Json::Obj(map)) = record else {
        problems.push(format!("{where_}.{side}: must be an object"));
        return (None, None, None);
    };
    let raw_path = map.get("path").and_then(Json::as_str);
    let raw_digest = map.get("sha256").and_then(Json::as_str);
    let raw_kind = map.get("kind").and_then(Json::as_str);
    let mut path = raw_path.map(str::to_string);
    let mut digest = raw_digest.map(str::to_string);
    let mut kind = raw_kind.map(str::to_string);
    if path.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true) {
        problems.push(format!("{where_}.{side}.path: must be a non-empty string"));
        path = None;
    }
    if kind.as_deref().map(|s| s.trim().is_empty()).unwrap_or(true) {
        problems.push(format!("{where_}.{side}.kind: must be a non-empty string"));
        kind = None;
    }
    if digest.as_deref().map(is_hex64) != Some(true) {
        problems.push(format!(
            "{where_}.{side}.sha256: missing or not a 64-hex digest"
        ));
        digest = None;
    }
    if let Some(value) = &path {
        if value.starts_with('/') {
            problems.push(format!(
                "{where_}.{side}.path: must be repository-relative, got {}",
                py_repr(value)
            ));
            path = None;
        }
    }
    if let (Some(value), Some(expected)) = (&path, &digest) {
        let full = repo_root.join(value);
        if !full.is_file() {
            problems.push(format!("{where_}.{side}: missing record {value}"));
        } else {
            match sha256::hex_file(&full) {
                Ok(actual) if &actual != expected => problems.push(format!(
                    "{where_}.{side}: digest mismatch for {value}: recorded {expected}, actual {actual}"
                )),
                Ok(_) => {}
                Err(error) => problems.push(format!(
                    "{where_}.{side}: digest mismatch for {value}: {error}"
                )),
            }
        }
    }
    (path, digest, kind)
}

fn cycles(edges: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    const WHITE: u8 = 0;
    const GRAY: u8 = 1;
    const BLACK: u8 = 2;
    let mut colour: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();
    let mut found: Vec<Vec<String>> = Vec::new();

    fn visit(
        node: &str,
        edges: &BTreeMap<String, BTreeSet<String>>,
        colour: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
        found: &mut Vec<Vec<String>>,
    ) {
        colour.insert(node.to_string(), GRAY);
        stack.push(node.to_string());
        if let Some(neighbours) = edges.get(node) {
            for neighbour in neighbours {
                let state = *colour.get(neighbour).unwrap_or(&WHITE);
                if state == GRAY {
                    if let Some(start) = stack.iter().position(|item| item == neighbour) {
                        let mut cycle = stack[start..].to_vec();
                        cycle.push(neighbour.clone());
                        found.push(cycle);
                    }
                } else if state == WHITE {
                    visit(neighbour, edges, colour, stack, found);
                }
            }
        }
        stack.pop();
        colour.insert(node.to_string(), BLACK);
    }

    for node in edges.keys() {
        if *colour.get(node).unwrap_or(&WHITE) == WHITE {
            visit(node, edges, &mut colour, &mut stack, &mut found);
        }
    }
    found
}

pub fn validate_registry(registry: &Registry, repo_root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let entries = match &registry.document {
        Json::Obj(map) => map.get("supersessions").or_else(|| map.get("entries")),
        Json::Arr(_) => Some(&registry.document),
        _ => None,
    };
    let entries = match entries {
        Some(Json::Arr(items)) => items.clone(),
        _ => return vec!["registry has no supersessions array".to_string()],
    };
    let mut ids: BTreeSet<String> = BTreeSet::new();
    let mut pairs: BTreeSet<(String, String, String, String)> = BTreeSet::new();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        let where_ = format!("entry[{index}]");
        let Json::Obj(map) = entry else {
            problems.push(format!("{where_}: must be an object"));
            continue;
        };
        for field in ENTRY_FIELDS {
            if !map.contains_key(*field) {
                problems.push(format!("{where_}: missing field {}", py_repr(field)));
            }
        }
        let entry_id = map.get("id").and_then(Json::as_str);
        match entry_id {
            Some(value) if !value.trim().is_empty() => {
                if !ids.insert(value.to_string()) {
                    problems.push(format!(
                        "{where_}.id: duplicate supersession id {}",
                        py_repr(value)
                    ));
                }
            }
            _ => problems.push(format!("{where_}.id: must be a non-empty string")),
        }
        let task_ok = map
            .get("task")
            .and_then(Json::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !task_ok {
            problems.push(format!("{where_}.task: must be a non-empty string"));
        }
        for field in ["reason", "claim", "recorded_at"] {
            let ok = map
                .get(field)
                .and_then(Json::as_str)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if !ok {
                problems.push(format!("{where_}.{field}: must be a non-empty string"));
            }
        }
        let (src_path, src_sha, _src_kind) = record_problem(
            map.get("superseded"),
            "superseded",
            &where_,
            repo_root,
            &mut problems,
        );
        let (dst_path, dst_sha, _dst_kind) = record_problem(
            map.get("superseding"),
            "superseding",
            &where_,
            repo_root,
            &mut problems,
        );
        if let (Some(src), Some(dst)) = (src_path, dst_path) {
            if src == dst {
                problems.push(format!(
                    "{where_}: an entry cannot supersede itself ({src})"
                ));
            }
            edges.entry(src.clone()).or_default().insert(dst.clone());
            let pair = (
                src.clone(),
                src_sha.unwrap_or_default(),
                dst.clone(),
                dst_sha.unwrap_or_default(),
            );
            if !pairs.insert(pair) {
                problems.push(format!(
                    "{where_}: duplicate supersession edge {src} -> {dst}"
                ));
            }
        }
    }
    for cycle in cycles(&edges) {
        problems.push(format!("cyclic supersession: {}", cycle.join(" -> ")));
    }
    problems
}

fn string_list_sorted(values: BTreeSet<String>) -> Json {
    Json::Arr(values.into_iter().map(Json::Str).collect())
}

pub fn status_for_task(registry: &Registry, task: &str) -> Json {
    let entries: Vec<Json> = registry
        .entries
        .iter()
        .filter(|entry| matches!(entry, Json::Obj(_)) && entry.get_str("task") == Some(task))
        .cloned()
        .collect();
    let mut superseded_index: BTreeMap<String, Json> = BTreeMap::new();
    let mut current_index: BTreeMap<String, Json> = BTreeMap::new();
    let mut superseded_items: BTreeMap<String, Vec<Json>> = BTreeMap::new();
    let mut current_ids: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for entry in &entries {
        let source = entry.get("superseded").cloned().unwrap_or(Json::Null);
        let target = entry.get("superseding").cloned().unwrap_or(Json::Null);
        let src_path = source.get_str("path").unwrap_or("").to_string();
        let dst_path = target.get_str("path").unwrap_or("").to_string();
        superseded_index.entry(src_path.clone()).or_insert_with(|| {
            Json::object([
                ("path", Json::Str(src_path.clone())),
                (
                    "sha256",
                    source.get("sha256").cloned().unwrap_or(Json::Null),
                ),
                ("kind", source.get("kind").cloned().unwrap_or(Json::Null)),
                ("supersessions", Json::array([])),
            ])
        });
        superseded_items
            .entry(src_path.clone())
            .or_default()
            .push(Json::object([
                ("id", entry.get("id").cloned().unwrap_or(Json::Null)),
                ("reason", entry.get("reason").cloned().unwrap_or(Json::Null)),
                ("claim", entry.get("claim").cloned().unwrap_or(Json::Null)),
                (
                    "recorded_at",
                    entry.get("recorded_at").cloned().unwrap_or(Json::Null),
                ),
                (
                    "superseding",
                    Json::object([
                        ("path", target.get("path").cloned().unwrap_or(Json::Null)),
                        (
                            "sha256",
                            target.get("sha256").cloned().unwrap_or(Json::Null),
                        ),
                        ("kind", target.get("kind").cloned().unwrap_or(Json::Null)),
                    ]),
                ),
            ]));
        current_index.entry(dst_path.clone()).or_insert_with(|| {
            Json::object([
                ("path", Json::Str(dst_path.clone())),
                (
                    "sha256",
                    target.get("sha256").cloned().unwrap_or(Json::Null),
                ),
                ("kind", target.get("kind").cloned().unwrap_or(Json::Null)),
                ("supersession_ids", Json::array([])),
            ])
        });
        let id_value = entry.get("id").cloned().unwrap_or(Json::Null);
        let ids = current_ids.entry(dst_path.clone()).or_default();
        let already = ids
            .iter()
            .any(|existing| existing == id_value.as_str().unwrap_or("") && !id_value.is_null())
            || (id_value.is_null() && false);
        if !already {
            ids.push(id_value.as_str().unwrap_or("").to_string());
        }
    }

    let mut superseded = Vec::new();
    for path in superseded_index.keys() {
        let mut record = superseded_index[path].clone();
        let items = superseded_items.get(path).cloned().unwrap_or_default();
        let mut id_set = BTreeSet::new();
        let mut reason_set = BTreeSet::new();
        let mut superseded_by = Vec::new();
        for item in &items {
            if let Some(id) = item.get_str("id") {
                id_set.insert(id.to_string());
            }
            if let Some(reason) = item.get_str("reason") {
                reason_set.insert(reason.to_string());
            }
            if let Some(target) = item.get("superseding") {
                superseded_by.push(target.clone());
            }
        }
        if let Some(map) = record.as_obj_mut() {
            map.insert("supersessions".to_string(), Json::Arr(items));
            map.insert("supersession_ids".to_string(), string_list_sorted(id_set));
            map.insert("reasons".to_string(), string_list_sorted(reason_set));
            map.insert("superseded_by".to_string(), Json::Arr(superseded_by));
        }
        superseded.push(record);
    }

    let mut current_effective = Vec::new();
    for path in current_index.keys() {
        if superseded_index.contains_key(path) {
            continue;
        }
        let mut record = current_index[path].clone();
        let mut ids: Vec<String> = current_ids.get(path).cloned().unwrap_or_default();
        ids.sort();
        ids.dedup();
        if let Some(map) = record.as_obj_mut() {
            map.insert(
                "supersession_ids".to_string(),
                Json::Arr(ids.into_iter().map(Json::Str).collect()),
            );
        }
        current_effective.push(record);
    }

    Json::object([
        ("schema", Json::Str(SCHEMA_STATUS.into())),
        ("task", Json::Str(task.to_string())),
        ("current_effective", Json::Arr(current_effective)),
        ("superseded", Json::Arr(superseded)),
        ("supersessions", Json::Arr(entries)),
    ])
}

pub fn render_status(status: &Json) -> String {
    let mut lines = vec![format!("task: {}", status.get_str("task").unwrap_or(""))];
    let current = status
        .get("current_effective")
        .and_then(Json::as_array)
        .unwrap_or(&[]);
    let superseded = status
        .get("superseded")
        .and_then(Json::as_array)
        .unwrap_or(&[]);
    if current.is_empty() && superseded.is_empty() {
        lines.push("no supersessions recorded for this task".to_string());
        return lines.join("\n");
    }
    lines.push("current effective record(s):".to_string());
    if current.is_empty() {
        lines.push("  (none)".to_string());
    }
    for record in current {
        let ids: Vec<&str> = record
            .get("supersession_ids")
            .and_then(Json::as_array)
            .map(|items| items.iter().filter_map(Json::as_str).collect())
            .unwrap_or_default();
        lines.push(format!(
            "  {} ({}) sha256={} supersession_ids={}",
            record.get_str("path").unwrap_or(""),
            record.get("kind").and_then(Json::as_str).unwrap_or("None"),
            record.get_str("sha256").unwrap_or(""),
            ids.join(",")
        ));
    }
    lines.push("superseded record(s):".to_string());
    if superseded.is_empty() {
        lines.push("  (none)".to_string());
    }
    for record in superseded {
        lines.push(format!(
            "  {} ({}) sha256={}",
            record.get_str("path").unwrap_or(""),
            record.get("kind").and_then(Json::as_str).unwrap_or("None"),
            record.get_str("sha256").unwrap_or("")
        ));
        if let Some(items) = record.get("supersessions").and_then(Json::as_array) {
            for item in items {
                let target = item.get("superseding").cloned().unwrap_or(Json::Null);
                lines.push(format!("    id: {}", item.get_str("id").unwrap_or("")));
                lines.push(format!(
                    "      reason: {}",
                    item.get_str("reason").unwrap_or("")
                ));
                lines.push(format!(
                    "      claim: {}",
                    item.get_str("claim").unwrap_or("")
                ));
                lines.push(format!(
                    "      superseded_by: {} ({})",
                    target.get_str("path").unwrap_or(""),
                    target.get("kind").and_then(Json::as_str).unwrap_or("None")
                ));
            }
        }
    }
    lines.join("\n")
}

fn parse_repo(raw: Option<&str>) -> PathBuf {
    match raw {
        Some(value) => {
            let path = PathBuf::from(value);
            std::fs::canonicalize(&path).unwrap_or(path)
        }
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut validate = false;
    let mut status: Option<String> = None;
    let mut as_json = false;
    let mut registry: Option<String> = None;
    let mut repo: Option<String> = None;
    let mut index = 0;
    while index < argv.len() {
        let token = &argv[index];
        match token.as_str() {
            "--validate" => validate = true,
            "--json" => as_json = true,
            "--status" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("supersession: --status requires a value");
                    return 2;
                }
                status = Some(argv[index].clone());
            }
            "--registry" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("supersession: --registry requires a value");
                    return 2;
                }
                registry = Some(argv[index].clone());
            }
            "--repo" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("supersession: --repo requires a value");
                    return 2;
                }
                repo = Some(argv[index].clone());
            }
            other => {
                eprintln!("supersession: unrecognized argument {other}");
                return 2;
            }
        }
        index += 1;
    }
    if !validate && status.is_none() {
        eprintln!("supersession: one of --validate or --status TASK is required");
        return 2;
    }
    let repo_root = parse_repo(repo.as_deref());
    let loaded = match load_registry(&repo_root, registry.as_deref()) {
        Ok(value) => value,
        Err(error) => {
            if as_json {
                let body = Json::object([("ok", Json::Bool(false)), ("error", Json::Str(error.0))]);
                println!("{}", json::encode(&body));
            } else {
                eprintln!("supersession: {}", error.0);
            }
            return 2;
        }
    };
    let problems = validate_registry(&loaded, &repo_root);
    if !problems.is_empty() {
        if as_json {
            let body = Json::object([
                ("ok", Json::Bool(false)),
                ("problems", Json::array(problems.into_iter().map(Json::Str))),
            ]);
            println!("{}", json::encode_pretty(&body, 2));
        } else {
            for problem in &problems {
                eprintln!("PROBLEM {problem}");
            }
            eprintln!("refused: {} registry problem(s)", problems.len());
        }
        return 1;
    }
    if validate {
        if as_json {
            let body = Json::object([
                ("ok", Json::Bool(true)),
                ("registry", Json::Str(loaded.path.clone())),
                ("entry_count", Json::Int(loaded.entries.len() as i64)),
                ("digests_recomputed", Json::Bool(true)),
            ]);
            println!("{}", json::encode_pretty(&body, 2));
        } else {
            println!(
                "ok: {} supersession(s) valid; digests recomputed",
                loaded.entries.len()
            );
        }
        return 0;
    }
    let task = status.unwrap_or_default();
    let result = status_for_task(&loaded, &task);
    if as_json {
        println!("{}", json::encode_pretty(&result, 2));
    } else {
        println!("{}", render_status(&result));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-supersession-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn validates_and_reports_cycles_and_digest_mismatches() {
        let repo = fixture("basic");
        std::fs::write(repo.join("a.txt"), b"a").unwrap();
        std::fs::write(repo.join("b.txt"), b"b").unwrap();
        let a = sha256::hex(b"a");
        let b = sha256::hex(b"b");
        let entry = |id: &str, src: &str, ssha: &str, dst: &str, dsha: &str| {
            Json::object([
                ("id", Json::Str(id.into())),
                ("task", Json::Str("x.t".into())),
                (
                    "superseded",
                    Json::object([
                        ("path", Json::Str(src.into())),
                        ("sha256", Json::Str(ssha.into())),
                        ("kind", Json::Str("refusal".into())),
                    ]),
                ),
                (
                    "superseding",
                    Json::object([
                        ("path", Json::Str(dst.into())),
                        ("sha256", Json::Str(dsha.into())),
                        ("kind", Json::Str("observation".into())),
                    ]),
                ),
                ("reason", Json::Str("r".into())),
                ("claim", Json::Str("c".into())),
                ("recorded_at", Json::Str("2026-12-11".into())),
            ])
        };
        let doc = Json::object([
            ("schema", Json::Str(SCHEMA_REGISTRY.into())),
            (
                "supersessions",
                Json::array([entry("one", "a.txt", &a, "b.txt", &b)]),
            ),
        ]);
        let path = repo.join("registry.json");
        std::fs::write(&path, json::encode_pretty(&doc, 2)).unwrap();
        let registry = load_registry(&repo, Some(path.to_str().unwrap())).unwrap();
        assert_eq!(validate_registry(&registry, &repo), Vec::<String>::new());
        let status = status_for_task(&registry, "x.t");
        assert_eq!(status.get_array("current_effective").unwrap().len(), 1);
        assert_eq!(status.get_array("superseded").unwrap().len(), 1);

        let bad = Json::object([
            ("schema", Json::Str(SCHEMA_REGISTRY.into())),
            (
                "supersessions",
                Json::array([
                    entry("one", "a.txt", &"0".repeat(64), "b.txt", &b),
                    entry("two", "b.txt", &b, "a.txt", &a),
                ]),
            ),
        ]);
        let path = repo.join("bad.json");
        std::fs::write(&path, json::encode_pretty(&bad, 2)).unwrap();
        let registry = load_registry(&repo, Some(path.to_str().unwrap())).unwrap();
        let problems = validate_registry(&registry, &repo);
        assert!(problems.iter().any(|p| p.contains("digest mismatch")));
        assert!(problems
            .iter()
            .any(|p| p.starts_with("cyclic supersession:")));
        let _ = std::fs::remove_dir_all(&repo);
    }
}
