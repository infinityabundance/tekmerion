//! Native port of `tools/emission_census.py` (T11.131.6).
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::evidence_metrics;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::reuse_guard;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const OUT_XIICI349: &str = ".bench/xcii349";
pub const COLUMNS: [&str; 10] = [
    "task",
    "emission_path",
    "emitted_sha256",
    "audit_sha256",
    "matches",
    "command",
    "compiler_revision",
    "emitter_sha256",
    "emitter_bytes_sha256",
    "emitter_source_sha256",
];

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn py_str_json(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_string(),
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Bool(true)) => "True".to_string(),
        Some(Json::Bool(false)) => "False".to_string(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::UInt(n)) => n.to_string(),
        Some(Json::Num(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(other) => json::encode(other),
    }
}

fn py_or_empty(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => String::new(),
        Some(Json::Bool(false)) => String::new(),
        Some(Json::Int(0)) | Some(Json::UInt(0)) => String::new(),
        Some(Json::Num(n)) if *n == 0.0 => String::new(),
        Some(Json::Str(text)) => text.clone(),
        Some(other) => py_str_json(Some(other)),
    }
}

fn git_head(root: &Path) -> Result<String, String> {
    let argv = vec![
        "git".to_string(),
        "rev-parse".to_string(),
        "HEAD".to_string(),
    ];
    let options = SubprocessOptions {
        cwd: Some(root.to_path_buf()),
        ..SubprocessOptions::default()
    };
    let output = subprocess::run(&argv, &options).map_err(|e| e.to_string())?;
    if !output.success {
        return Err(format!(
            "git rev-parse HEAD failed: {}",
            output.stderr_lossy().trim()
        ));
    }
    Ok(output.stdout_lossy().trim().to_string())
}

pub fn load_audit_answers(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let doc = json::parse_exact(&bytes)?;
    reuse_guard::refuse_json(&format!("emission_census audit {}", path.display()), &doc)?;
    let tasks = doc
        .get("tasks")
        .and_then(Json::as_array)
        .ok_or_else(|| format!("audit {} has no tasks list", path.display()))?;
    let mut out = BTreeMap::new();
    for entry in tasks {
        let task = entry
            .get_str("task")
            .ok_or_else(|| "audit entry without task".to_string())?
            .to_string();
        let answer = entry
            .get("answer_sha256")
            .map(|v| py_or_empty(Some(v)))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        out.insert(task, answer);
    }
    Ok(out)
}

pub fn load_existing(path: &Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    reuse_guard::refuse_text(&format!("emission_census {}", path.display()), &text)?;
    let rows = csv::parse(&text)?;
    let Some((header, body)) = rows.split_first() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for row in body {
        let mut map = BTreeMap::new();
        for (index, name) in header.iter().enumerate() {
            map.insert(name.clone(), row.get(index).cloned().unwrap_or_default());
        }
        out.push(map);
    }
    Ok(out)
}

pub fn write_atomic(path: &Path, rows: &[BTreeMap<String, String>]) -> Result<(), String> {
    let temporary = format!("{}.tmp", path.display());
    let mut text = String::new();
    let mut emit_row = |fields: &[String]| {
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                text.push(',');
            }
            text.push_str(&csv::escape_field(field));
        }
        text.push_str("\r\n");
    };
    emit_row(&COLUMNS.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    for row in rows {
        let fields: Vec<String> = COLUMNS
            .iter()
            .map(|column| row.get(*column).cloned().unwrap_or_default())
            .collect();
        emit_row(&fields);
    }
    fs::write(&temporary, text).map_err(|e| format!("cannot write {temporary}: {e}"))?;
    fs::rename(&temporary, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

pub fn load_observation_hints(
    directory: &Path,
) -> Result<BTreeMap<String, (String, String)>, String> {
    let mut hints = BTreeMap::new();
    let Ok(read) = fs::read_dir(directory) else {
        return Ok(hints);
    };
    let mut names: Vec<String> = read
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        let path = directory.join(&name).join("observation.json");
        if !path.is_file() {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(record) = json::parse_exact(&bytes) else {
            continue;
        };
        reuse_guard::refuse_json(
            &format!("emission_census observation {}", path.display()),
            &record,
        )?;
        if !matches!(record, Json::Obj(_)) {
            continue;
        }
        let task = py_or_empty(record.get("task")).trim().to_string();
        if task.is_empty() {
            continue;
        }
        let answer = record
            .get("observation")
            .and_then(|obs| {
                if matches!(obs, Json::Obj(_)) {
                    Some(obs)
                } else {
                    None
                }
            })
            .map(|obs| py_or_empty(obs.get("answer_sha256")))
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let exposure = py_or_empty(record.get("exposure")).trim().to_string();
        hints.insert(task, (answer, exposure));
    }
    Ok(hints)
}

pub fn load_object_paths(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    if !path.is_file() {
        return Ok(found);
    }
    let text =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    reuse_guard::refuse_text(&format!("emission_census {}", path.display()), &text)?;
    let rows = csv::parse_dicts(&text)?;
    for row in rows {
        let task = row.get("task").map(|s| s.trim()).unwrap_or("");
        let object_path = row.get("object_path").map(|s| s.trim()).unwrap_or("");
        if !task.is_empty() && !object_path.is_empty() {
            found.insert(task.to_string(), object_path.to_string());
        }
    }
    Ok(found)
}

pub fn load_spent_manifests(paths: &[PathBuf]) -> BTreeMap<String, String> {
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for path in paths {
        if !path.is_file() {
            continue;
        }
        let Ok(bytes) = fs::read(path) else { continue };
        let Ok(doc) = json::parse_exact(&bytes) else {
            continue;
        };
        let spent = match doc.get("spent") {
            Some(Json::Obj(map)) if !map.is_empty() => map.keys().cloned().collect::<Vec<_>>(),
            Some(Json::Arr(items)) if !items.is_empty() => items
                .iter()
                .map(|item| py_str_json(Some(item)))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        if spent.is_empty() {
            // Python `spent = json.load(...).get("spent") or {}` then dict/list
            // branch; an empty dict/list contributes no ids.
            continue;
        }
        for task in spent {
            found
                .entry(task)
                .or_insert_with(|| path.to_string_lossy().replace('\\', "/"));
        }
    }
    found
}

pub fn resolve_query(
    root: &Path,
    task: &str,
    problems_cache: &mut Option<Json>,
    sealed_queries: &Path,
    problems_path: &Path,
    query_cache: &Path,
) -> Result<Option<String>, String> {
    let sealed = sealed_queries.join(format!("{task}.txt"));
    if sealed.is_file() {
        return Ok(Some(
            gov_util::relpath(&sealed, root)
                .to_string_lossy()
                .replace('\\', "/"),
        ));
    }
    if problems_cache.is_none() {
        let bytes = fs::read(problems_path)
            .map_err(|e| format!("cannot read {}: {e}", problems_path.display()))?;
        let doc = json::parse_exact(&bytes)?;
        reuse_guard::refuse_json(
            &format!("emission_census {}", problems_path.display()),
            &doc,
        )?;
        *problems_cache = Some(doc);
    }
    let document = problems_cache.as_ref().unwrap();
    let text = document
        .get(task)
        .and_then(|entry| entry.get("query"))
        .and_then(Json::as_str);
    let Some(text) = text else {
        return Ok(None);
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    fs::create_dir_all(query_cache)
        .map_err(|e| format!("cannot create {}: {e}", query_cache.display()))?;
    let path = query_cache.join(format!("{task}.txt"));
    fs::write(&path, text.as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(Some(
        gov_util::relpath(&path, root)
            .to_string_lossy()
            .replace('\\', "/"),
    ))
}

fn emitter_for(root: &Path, arch: &str) -> Option<PathBuf> {
    match arch {
        "arm" => Some(root.join("target/debug/emit")),
        "x86" => Some(root.join("target/debug/emit_x86")),
        _ => None,
    }
}

pub fn emit_one(
    root: &Path,
    task: &str,
    audit_answer: &str,
    revision: &str,
    spent_manifests: &BTreeMap<String, String>,
    source_identity: &str,
    hint: Option<&(String, String)>,
    object_path: Option<&str>,
    query_path: Option<&str>,
) -> Result<BTreeMap<String, String>, String> {
    let arch = task.split('.').next().unwrap_or("");
    let emitter_path = emitter_for(root, arch).ok_or_else(|| {
        format!(
            "no emitter for arch {} (task {task})",
            gov_util::py_repr(arch)
        )
    })?;
    let emitter_rel = gov_util::relpath(&emitter_path, root)
        .to_string_lossy()
        .replace('\\', "/");
    let emitter_abs = root.join(&emitter_rel);
    if !emitter_abs.is_file() {
        return Err(format!("emitter binary missing: {emitter_rel}"));
    }
    let out_rel = format!("{OUT_XIICI349}/{task}.answer.txt");
    let out_abs = root.join(&out_rel);
    if let Some(parent) = out_abs.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let wanted = hint.map(|(answer, _)| answer.clone()).unwrap_or_default();
    let develop = hint.map(|(_, exposure)| exposure.as_str()) == Some("development-exposed");
    let mut modes = vec!["answer"];
    if !wanted.is_empty() {
        modes.push("partial");
    }
    let mut chosen: Option<(Vec<String>, String)> = None;
    for mode in modes {
        if out_abs.exists() {
            let _ = fs::remove_file(&out_abs);
        }
        let mut argv: Vec<String> = vec![
            emitter_rel.clone(),
            "--task".into(),
            task.to_string(),
            "--mode".into(),
            mode.to_string(),
            "--out".into(),
            out_rel.clone(),
        ];
        if let Some(object) = object_path {
            if !object.is_empty() {
                argv.push("--object".into());
                argv.push(object.to_string());
            }
        }
        if let Some(query) = query_path {
            if !query.is_empty() {
                argv.push("--query".into());
                argv.push(query.to_string());
            }
        }
        if let Some(manifest_path) = spent_manifests.get(task) {
            let manifest = gov_util::relpath(Path::new(manifest_path), root)
                .to_string_lossy()
                .replace('\\', "/");
            argv.push("--spent".into());
            argv.push("--spent-manifest".into());
            argv.push(manifest);
        } else if develop {
            argv.push("--develop".into());
        }
        let options = SubprocessOptions {
            cwd: Some(root.to_path_buf()),
            ..SubprocessOptions::default()
        };
        let completed = subprocess::run(&argv, &options).map_err(|e| e.to_string())?;
        let rc = completed.exit_code.unwrap_or(-1);
        if rc != 0 || !out_abs.is_file() {
            let stderr = completed.stderr_lossy();
            let stdout = completed.stdout_lossy();
            let source = if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            };
            let lines: Vec<&str> = source.lines().collect();
            let tail = lines.last().copied().unwrap_or("(no output)");
            return Err(format!("emitter refused {task}: rc={rc} {tail}"));
        }
        let emitted = sha256_file(&out_abs)?;
        if chosen.is_none() {
            chosen = Some((argv.clone(), emitted.clone()));
        }
        if !wanted.is_empty() && emitted == wanted {
            chosen = Some((argv, emitted));
            break;
        }
    }
    let (argv, emitted) = chosen.ok_or_else(|| format!("emitter produced no answer for {task}"))?;
    if !eu::is_hex64(Some(audit_answer)) {
        return Err(format!("audit answer for {task} is not a 64-hex digest"));
    }
    let emitter = sha256_file(&emitter_abs)?;
    let mut row = BTreeMap::new();
    row.insert("task".into(), task.to_string());
    row.insert("emission_path".into(), "standard".into());
    row.insert("emitted_sha256".into(), emitted.clone());
    row.insert("audit_sha256".into(), audit_answer.to_string());
    row.insert(
        "matches".into(),
        if emitted == audit_answer { "yes" } else { "no" }.into(),
    );
    row.insert("command".into(), argv.join(" "));
    row.insert("compiler_revision".into(), revision.to_string());
    row.insert("emitter_sha256".into(), emitter.clone());
    row.insert("emitter_bytes_sha256".into(), emitter);
    row.insert("emitter_source_sha256".into(), source_identity.to_string());
    Ok(row)
}

struct Args {
    tasks: Vec<String>,
    tasks_file: Option<PathBuf>,
    audit: PathBuf,
    out: PathBuf,
    compiler_revision: Option<String>,
    spent_manifests: Vec<PathBuf>,
    observations: PathBuf,
    artifact_bindings: PathBuf,
    problems: PathBuf,
    sealed_queries: PathBuf,
}

fn parse_args(argv: &[String], root: &Path) -> Result<Args, i32> {
    let mut args = Args {
        tasks: Vec::new(),
        tasks_file: None,
        audit: root.join("research/receipts/xcii329-accepted-identity-audit.json"),
        out: root.join("research/axis-a/current-emission.csv"),
        compiler_revision: None,
        spent_manifests: vec![root.join(".bench/xcii39/spent-union.json")],
        observations: root.join("research/axis-a/observations"),
        artifact_bindings: root.join("research/axis-a/artifact-bindings.csv"),
        problems: root.join(".bench/problems.json"),
        sealed_queries: root.join("research/sealed/population2/queries"),
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if let Some(value) = arg.strip_prefix("--task=") {
            args.tasks.push(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--tasks-file=") {
            args.tasks_file = Some(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--audit=") {
            args.audit = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--out=") {
            args.out = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--compiler-revision=") {
            args.compiler_revision = Some(value.to_string());
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--spent-manifest=") {
            args.spent_manifests.push(PathBuf::from(value));
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--observations=") {
            args.observations = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--artifact-bindings=") {
            args.artifact_bindings = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--problems=") {
            args.problems = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--sealed-queries=") {
            args.sealed_queries = PathBuf::from(value);
            i += 1;
        } else {
            let known = matches!(
                arg,
                "--task"
                    | "--tasks-file"
                    | "--audit"
                    | "--out"
                    | "--compiler-revision"
                    | "--spent-manifest"
                    | "--observations"
                    | "--artifact-bindings"
                    | "--problems"
                    | "--sealed-queries"
            );
            if !known {
                eprintln!("emission_census: error: unrecognized arguments: {arg}");
                return Err(2);
            }
            if i + 1 >= argv.len() {
                eprintln!("emission_census: error: argument {arg}: expected one argument");
                return Err(2);
            }
            let value = argv[i + 1].clone();
            i += 2;
            match arg {
                "--task" => args.tasks.push(value),
                "--tasks-file" => args.tasks_file = Some(PathBuf::from(value)),
                "--audit" => args.audit = PathBuf::from(value),
                "--out" => args.out = PathBuf::from(value),
                "--compiler-revision" => args.compiler_revision = Some(value),
                "--spent-manifest" => args.spent_manifests.push(PathBuf::from(value)),
                "--observations" => args.observations = PathBuf::from(value),
                "--artifact-bindings" => args.artifact_bindings = PathBuf::from(value),
                "--problems" => args.problems = PathBuf::from(value),
                "--sealed-queries" => args.sealed_queries = PathBuf::from(value),
                _ => unreachable!(),
            }
        }
    }
    Ok(args)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = gov_util::realpath_py(&root_dir());
    let args = match parse_args(argv, &root) {
        Ok(args) => args,
        Err(code) => return code,
    };
    let mut tasks = args.tasks.clone();
    if let Some(path) = &args.tasks_file {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("emission_census: cannot read {}: {error}", path.display());
                return 1;
            }
        };
        for line in text.lines() {
            let stripped = line.trim();
            if !stripped.is_empty() && !line.trim_start().starts_with('#') {
                tasks.push(stripped.to_string());
            }
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    tasks.retain(|task| seen.insert(task.clone()));
    if tasks.is_empty() {
        eprintln!("emission_census: error: give at least one --task or a --tasks-file");
        return 2;
    }
    let audit_answers = match load_audit_answers(&args.audit) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("emission_census: {error}");
            return 1;
        }
    };
    for path in &args.spent_manifests {
        if let Ok(text) = fs::read_to_string(path) {
            if let Err(error) = reuse_guard::refuse_text(
                &format!("emission_census spent manifest {}", path.display()),
                &text,
            ) {
                eprintln!("emission_census: {error}");
                return 1;
            }
        }
    }
    let spent_manifests = load_spent_manifests(&args.spent_manifests);
    let revision = match &args.compiler_revision {
        Some(value) => value.clone(),
        None => match git_head(&root) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("emission_census: {error}");
                return 1;
            }
        },
    };
    let ctx = eu::EvidenceContext::new(root.clone());
    let source_identity = evidence_metrics::emitter_source_identity(&ctx);
    let hints = match load_observation_hints(&args.observations) {
        Ok(hints) => hints,
        Err(error) => {
            eprintln!("emission_census: {error}");
            return 1;
        }
    };
    let objects = match load_object_paths(&args.artifact_bindings) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("emission_census: {error}");
            return 1;
        }
    };
    let query_cache = root.join(".bench/xcii349/queries");
    let mut problems_cache: Option<Json> = None;
    let mut replaced: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for task in &tasks {
        let Some(audit_answer) = audit_answers.get(task) else {
            eprintln!("audit has no row for {task}");
            return 1;
        };
        let query_path = match resolve_query(
            &root,
            task,
            &mut problems_cache,
            &args.sealed_queries,
            &args.problems,
            &query_cache,
        ) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("emission_census: {error}");
                return 1;
            }
        };
        let row = match emit_one(
            &root,
            task,
            audit_answer,
            &revision,
            &spent_manifests,
            &source_identity,
            hints.get(task),
            objects.get(task).map(String::as_str),
            query_path.as_deref(),
        ) {
            Ok(row) => row,
            Err(error) => {
                eprintln!("{error}");
                return 1;
            }
        };
        replaced.insert(task.clone(), row);
    }
    let existing = match load_existing(&args.out) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("emission_census: {error}");
            return 1;
        }
    };
    let mut merged: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in existing {
        let task = row.get("task").cloned().unwrap_or_default();
        let mut normalized = BTreeMap::new();
        for column in COLUMNS {
            normalized.insert(
                column.to_string(),
                row.get(column).cloned().unwrap_or_default(),
            );
        }
        merged.insert(task, normalized);
    }
    merged.extend(replaced.clone());
    let rows: Vec<BTreeMap<String, String>> = merged.into_values().collect();
    if let Err(error) = write_atomic(&args.out, &rows) {
        eprintln!("emission_census: {error}");
        return 1;
    }
    println!("wrote {} rows={}", args.out.display(), rows.len());
    println!("compiler_revision {revision}");
    println!("emitter_source_sha256 {source_identity}");
    for task in &tasks {
        let row = &replaced[task];
        println!(
            "  {task} emitted={} audit={} matches={} emitter={}",
            row.get("emitted_sha256").cloned().unwrap_or_default(),
            row.get("audit_sha256").cloned().unwrap_or_default(),
            row.get("matches").cloned().unwrap_or_default(),
            row.get("emitter_sha256").cloned().unwrap_or_default()
        );
    }
    0
}
