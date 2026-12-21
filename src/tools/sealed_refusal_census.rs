//! Native port of `tools/sealed_refusal_census.py` (T11.131.6b).
//! Diagnostic refusal census over the frozen dispatcher; no proof claim.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::reuse_guard;
use crate::tools::sealed_common::*;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const PROTOCOL: &str = "tekmerion-sealed";
pub const CENSUS_PROTOCOL: &str = "tekmerion-sealed-refusal-census";
pub const CENSUS_VERSION: i64 = 1;
pub const STAGE_ORDER: [&str; 6] = ["emit", "close", "structure", "parse", "registry", "unknown"];
pub const CAP_PREFIX: &str = "cap.sh:";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_action(stage: &str) -> &'static str {
    match stage {
        "registry" => "Capability gap: the operation is not in the emitter's registry/route table. Add the routine's operation family (or record it out of scope); the object and query are not the blocker. Diagnostics only.",
        "close" => "The statement parsed and the loop decoded, but no structural close is registered. Implement the close named in the reason's `needs ...` clause. Diagnostics only.",
        "structure" => "Decoding/lifting refused before the close. Reconcile the named structural mismatch (offset / idiom / phase / operand) against the object. Diagnostics only.",
        "parse" => "The statement/form did not parse. Re-extract the query and check the statement syntax. Diagnostics only.",
        "emit" => "A candidate was written (exit 0). Adjudicate it separately; the census makes no kernel claim.",
        _ => "No typed rule matched. Retain the raw last emitter stderr line; add a classifier rule only after inspecting it.",
    }
}

fn resolve_path(base: &Path, value: &str) -> PathBuf {
    let p = Path::new(value);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base.join(p)
    }
}

fn load_manifest(path: &Path) -> Result<PValue, String> {
    if !path.is_file() {
        return Err(format!("manifest not found: {}", path.display()));
    }
    let doc = read_json_pv(path).map_err(|e| {
        if e.contains("invalid") || e.contains("expected") || e.contains("JSON") {
            format!("manifest is not valid JSON: {e}")
        } else {
            format!("manifest is not valid JSON: {e}")
        }
    })?;
    reuse_guard::refuse_pvalue("sealed_refusal_census manifest", &doc)?;
    if doc.get_str("protocol") != Some(PROTOCOL) {
        return Err(format!(
            "manifest protocol is {} , expected {}",
            py_repr_value(doc.get("protocol")),
            crate::tools::gov_util::py_repr(PROTOCOL)
        )
        .replace(" ,", ","));
    }
    let tasks = match doc.get("tasks").and_then(PValue::as_arr) {
        Some(items) if !items.is_empty() => items,
        _ => return Err("manifest must contain a non-empty 'tasks' list".to_string()),
    };
    let mut seen = std::collections::BTreeSet::new();
    for (index, task) in tasks.iter().enumerate() {
        let where_ = format!("tasks[{index}]");
        if !matches!(task, PValue::Obj(_)) {
            return Err(format!("{where_} is not an object"));
        }
        for field in [
            "task",
            "arch",
            "object_path",
            "object_sha256",
            "statement_path",
            "statement_sha256",
        ] {
            let ok = task
                .get(field)
                .and_then(PValue::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            if !ok {
                return Err(format!(
                    "{where_} is missing string field {}",
                    crate::tools::gov_util::py_repr(field)
                ));
            }
        }
        let arch = task.get_str("arch").unwrap_or("");
        if arch != "arm" && arch != "x86" {
            return Err(format!(
                "{where_} unsupported arch {}",
                py_repr_value(task.get("arch"))
            ));
        }
        let task_id = task.get_str("task").unwrap_or("");
        if !seen.insert(task_id.to_string()) {
            return Err(format!(
                "duplicate task id {}",
                crate::tools::gov_util::py_repr(task_id)
            ));
        }
    }
    Ok(doc)
}

fn py_repr_value(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Str(s)) => crate::tools::gov_util::py_repr(s),
        Some(other) => format!("{other:?}"),
    }
}

fn verify_inputs(tasks: &[PValue], base_dir: &Path) -> Result<Vec<PValue>, String> {
    let mut verified: Vec<PValue> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for task in tasks {
        let task_id = task.get_str("task").unwrap_or("").to_string();
        let mut fields: Vec<(String, PValue)> =
            vec![("task".to_string(), PValue::str(task_id.clone()))];
        for (field, digest_field) in [
            ("object_path", "object_sha256"),
            ("statement_path", "statement_sha256"),
        ] {
            let value = task.get_str(field).unwrap_or("");
            let path = resolve_path(base_dir, value);
            if path.is_file() {
                if let Ok(text) = fs::read_to_string(&path) {
                    reuse_guard::refuse_text(
                        &format!("sealed_refusal_census {field} {task_id}"),
                        &text,
                    )
                    .map_err(|error| {
                        errors.push(error);
                        String::new()
                    })
                    .ok();
                }
            }
            if !path.is_file() {
                errors.push(format!(
                    "missing {field} task={task_id} path={}",
                    path.display()
                ));
                continue;
            }
            let actual = match sha256::hex_file(&path) {
                Ok(v) => v,
                Err(error) => {
                    errors.push(format!(
                        "missing {field} task={task_id} path={}: {error}",
                        path.display()
                    ));
                    continue;
                }
            };
            let expected = task.get_str(digest_field).unwrap_or("").to_lowercase();
            if actual != expected {
                errors.push(format!(
                    "digest-mismatch task={task_id} {field} expected={expected} actual={actual}"
                ));
                continue;
            }
            fields.push((
                field.to_string(),
                PValue::str(path.to_string_lossy().into_owned()),
            ));
            fields.push((digest_field.to_string(), PValue::str(actual)));
        }
        verified.push(PValue::Obj(fields));
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(verified)
}

fn diagnostic_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in crate::tools::gov_util::splitlines_py(text) {
        let line = raw.trim();
        if !line.is_empty() && !line.starts_with(CAP_PREFIX) {
            lines.push(line.to_string());
        }
    }
    lines
}

fn classify(
    exit_code: i32,
    answer: &Path,
    stdout_text: &str,
    stderr_text: &str,
) -> (String, String, String) {
    let out_lines = diagnostic_lines(stdout_text);
    let err_lines = diagnostic_lines(stderr_text);
    let mut items: Vec<(String, &'static str)> = out_lines
        .iter()
        .map(|line| (line.clone(), "stdout"))
        .collect();
    items.extend(err_lines.iter().map(|line| (line.clone(), "stderr")));
    if exit_code == 0 && answer.is_file() && fs::metadata(answer).map(|m| m.len()).unwrap_or(0) > 0
    {
        let wrote = out_lines
            .iter()
            .find(|line| line.starts_with("wrote "))
            .cloned()
            .unwrap_or_default();
        let source = if !wrote.is_empty() {
            "stdout"
        } else {
            "stderr"
        };
        return ("emit".to_string(), wrote, source.to_string());
    }
    let close_re = Regex::new(r"^REFUSED at close\b").unwrap();
    let structure_re =
        Regex::new(r"^REFUSED by (?:structure|representation|branch selection)\b").unwrap();
    let placeholder_re = Regex::new(r"^REFUSED:").unwrap();
    let parse_re =
        Regex::new(r"(?i)(?:did not parse|cannot parse|parse error|unparseable|unparsable)")
            .unwrap();
    let registry_re = Regex::new(
        r"(?i)(not a bignum .* task:|has no registered route|no registered route|not in the registry|unsupported arch)",
    )
    .unwrap();
    let rules: [(&str, Box<dyn Fn(&str) -> bool>); 7] = [
        ("close", Box::new(|line| close_re.is_match(line))),
        ("structure", Box::new(|line| structure_re.is_match(line))),
        ("structure", Box::new(|line| placeholder_re.is_match(line))),
        (
            "structure",
            Box::new(|line| line.starts_with("cannot derive") && line.contains("family")),
        ),
        (
            "parse",
            Box::new(|line| line.contains("whole-body-dialect-malformed")),
        ),
        ("parse", Box::new(|line| parse_re.is_match(line))),
        ("registry", Box::new(|line| registry_re.is_match(line))),
    ];
    for (stage, predicate) in &rules {
        for (line, source) in &items {
            if predicate(line) {
                return (stage.to_string(), line.clone(), source.to_string());
            }
        }
    }
    let reason = err_lines.last().cloned().unwrap_or_default();
    ("unknown".to_string(), reason, "stderr".to_string())
}

fn route_reasons(stdout_text: &str, stderr_text: &str) -> Vec<String> {
    let mut lines = diagnostic_lines(stdout_text);
    lines.extend(diagnostic_lines(stderr_text));
    lines
        .into_iter()
        .filter(|line| line.starts_with("ROUTE_REASON"))
        .collect()
}

fn run_task(
    task: &PValue,
    record: &PValue,
    repo: &Path,
    compiler: &Path,
    cap_sh: &Path,
    cap: &str,
    work_root: &Path,
) -> PValue {
    let task_id = task.get_str("task").unwrap_or("").to_string();
    let arch = task.get_str("arch").unwrap_or("").to_string();
    let slug = task_id.replace('/', "_").replace(' ', "_");
    let run_dir = work_root.join(&slug);
    let _ = fs::create_dir_all(&run_dir);
    let answer = run_dir.join("answer.txt");
    if answer.exists() {
        let _ = fs::remove_file(&answer);
    }
    let argv: Vec<String> = vec![
        cap_sh.to_string_lossy().into_owned(),
        cap.to_string(),
        "--".to_string(),
        compiler.to_string_lossy().into_owned(),
        task_id.clone(),
        arch.clone(),
        record.get_str("object_path").unwrap_or("").to_string(),
        record.get_str("statement_path").unwrap_or("").to_string(),
        answer.to_string_lossy().into_owned(),
        run_dir.to_string_lossy().into_owned(),
    ];
    let options = SubprocessOptions {
        cwd: Some(repo.to_path_buf()),
        ..SubprocessOptions::default()
    };
    let (exit_code, stdout_text, stderr_text) = match subprocess::run(&argv, &options) {
        Ok(output) => (
            output.exit_code.unwrap_or(-1),
            output.stdout_lossy(),
            output.stderr_lossy(),
        ),
        Err(error) => (
            -1,
            String::new(),
            format!("census: cannot run compiler: {error}"),
        ),
    };
    let (stage, reason, source) = classify(exit_code, &answer, &stdout_text, &stderr_text);
    let answer_bytes = if answer.is_file() {
        fs::metadata(&answer).map(|m| m.len() as i64).unwrap_or(0)
    } else {
        0
    };
    let answer_sha256 = if answer.is_file() {
        sha256::hex_file(&answer).unwrap_or_default()
    } else {
        String::new()
    };
    PValue::obj(vec![
        ("task", PValue::str(task_id)),
        ("arch", PValue::str(arch)),
        ("exit_code", PValue::int(exit_code as i64)),
        ("stage", PValue::str(stage)),
        ("reason", PValue::str(reason)),
        (
            "route_reasons",
            PValue::Arr(
                route_reasons(&stdout_text, &stderr_text)
                    .into_iter()
                    .map(PValue::str)
                    .collect(),
            ),
        ),
        ("answer_bytes", PValue::int(answer_bytes)),
        ("answer_sha256", PValue::str(answer_sha256)),
        ("diagnostic_source", PValue::str(source)),
    ])
}

fn normalize_reason(reason: &str, task: &str) -> String {
    if reason.is_empty() {
        return "(no typed reason)".to_string();
    }
    reason.replace(task, "<task>")
}

fn md_cell(text: &str) -> String {
    text.replace('|', "\\|")
        .replace('\n', " ")
        .trim()
        .to_string()
}

fn stage_counts(results: &[PValue]) -> BTreeMap<String, i64> {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for stage in STAGE_ORDER {
        counts.insert(stage.to_string(), 0);
    }
    for row in results {
        let stage = row.get_str("stage").unwrap_or("");
        *counts.entry(stage.to_string()).or_insert(0) += 1;
    }
    counts
}

fn ranked_groups(results: &[PValue]) -> Vec<(String, String, Vec<String>)> {
    let mut groups: Vec<(String, String, Vec<String>)> = Vec::new();
    for row in results {
        let stage = row.get_str("stage").unwrap_or("").to_string();
        let reason = normalize_reason(
            row.get_str("reason").unwrap_or(""),
            row.get_str("task").unwrap_or(""),
        );
        if let Some(existing) = groups
            .iter_mut()
            .find(|(s, r, _)| s == &stage && r == &reason)
        {
            existing
                .2
                .push(row.get_str("task").unwrap_or("").to_string());
        } else {
            groups.push((
                stage,
                reason,
                vec![row.get_str("task").unwrap_or("").to_string()],
            ));
        }
    }
    groups.sort_by(|a, b| {
        let idx = |stage: &str| STAGE_ORDER.iter().position(|s| *s == stage).unwrap_or(0);
        (std::cmp::Reverse(a.2.len()), idx(&a.0), a.1.clone()).cmp(&(
            std::cmp::Reverse(b.2.len()),
            idx(&b.0),
            b.1.clone(),
        ))
    });
    groups
}

fn render_markdown(results: &[PValue], manifest_label: &str) -> String {
    let counts = stage_counts(results);
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Sealed pilot refusal census (T11.89.9)".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Generated by `tools/sealed_refusal_census.py` from `{manifest_label}`. This is a **diagnostic** census: it claims no proof and asserts no kernel verdict, and the pilot's 0/12 outcome is unchanged."
    ));
    lines.push(String::new());
    lines.push("## Stage counts".to_string());
    lines.push(String::new());
    lines.push("| Stage | Tasks |".to_string());
    lines.push("| --- | ---: |".to_string());
    for stage in STAGE_ORDER {
        lines.push(format!("| {stage} | {} |", counts[stage]));
    }
    lines.push(format!("| **total** | **{}** |", results.len()));
    lines.push(String::new());
    lines.push("## Ranked groups (by tasks affected)".to_string());
    lines.push(String::new());
    lines.push("| Rank | Stage | Tasks | Reason (task-normalised) | Next action |".to_string());
    lines.push("| ---: | --- | ---: | --- | --- |".to_string());
    for (rank, (stage, reason, tasks)) in ranked_groups(results).iter().enumerate() {
        lines.push(format!(
            "| {} | {} | {} | {} | {} |",
            rank + 1,
            stage,
            tasks.len(),
            md_cell(reason),
            md_cell(next_action(stage))
        ));
    }
    lines.push(String::new());
    lines.push("## Per-task records".to_string());
    lines.push(String::new());
    lines.push("| Task | Arch | Exit | Stage | Source | Answer bytes | Answer sha256 | Reason (verbatim) |".to_string());
    lines.push("| --- | --- | ---: | --- | --- | ---: | --- | --- |".to_string());
    for row in results {
        let answer_sha = row.get_str("answer_sha256").unwrap_or("");
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            row.get_str("task").unwrap_or(""),
            row.get_str("arch").unwrap_or(""),
            row.get_i64("exit_code").unwrap_or(0),
            row.get_str("stage").unwrap_or(""),
            row.get_str("diagnostic_source").unwrap_or(""),
            row.get_i64("answer_bytes").unwrap_or(0),
            if answer_sha.is_empty() {
                "-"
            } else {
                answer_sha
            },
            md_cell(row.get_str("reason").unwrap_or(""))
        ));
    }
    lines.push(String::new());
    lines.push("## Classification rule".to_string());
    lines.push(String::new());
    lines.push(
        "The stage is the first matching rule in this fixed order: `emit` (exit 0 + non-empty answer), `close` (`REFUSED at close`), `structure` (`REFUSED by structure|representation|branch selection`, `REFUSED:` placeholder, or an object-family derivation refusal), `parse` (statement/form/dialect parse refusal), `registry` (`not a bignum ... task`, or an operation/route not registered), `unknown` (none of the above; the raw last stderr line is retained). `cap.sh` summary lines are excluded. The stage is decided from the emitted text, never from the task name."
            .to_string(),
    );
    lines.push(String::new());
    lines.join("\n")
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut manifest_arg: Option<String> = None;
    let mut out_json = "research/axis-a/sealed-refusals.json".to_string();
    let mut out_md = "research/axis-a/sealed-refusals.md".to_string();
    let mut cap = "8G".to_string();
    let mut compiler_arg = "tools/sealed_compiler.sh".to_string();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--manifest" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("sealed_refusal_census: error: --manifest requires a value");
                    return 2;
                }
                manifest_arg = Some(argv[i].clone());
            }
            "--out-json" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                out_json = argv[i].clone();
            }
            "--out-md" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                out_md = argv[i].clone();
            }
            "--cap" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                cap = argv[i].clone();
            }
            "--compiler" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                compiler_arg = argv[i].clone();
            }
            "-h" | "--help" => {
                println!("usage: sealed_refusal_census [-h] --manifest MANIFEST [--out-json PATH] [--out-md PATH] [--cap CAP] [--compiler PATH]");
                return 0;
            }
            other => {
                eprintln!("sealed_refusal_census: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(manifest_arg) = manifest_arg else {
        eprintln!("sealed_refusal_census: error: the following arguments are required: --manifest");
        return 2;
    };
    let manifest_path = {
        let p = PathBuf::from(&manifest_arg);
        if p.is_absolute() {
            crate::tools::gov_util::realpath_py(&p)
        } else {
            crate::tools::gov_util::realpath_py(
                &std::env::current_dir().unwrap_or_default().join(p),
            )
        }
    };
    let manifest = match load_manifest(&manifest_path) {
        Ok(m) => m,
        Err(error) => {
            eprintln!("census: {error}");
            return 2;
        }
    };
    let base_dir = manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let mut tasks: Vec<PValue> = manifest
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    tasks.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let cap_sh = root.join("tools/cap.sh");
    let compiler = {
        let p = PathBuf::from(&compiler_arg);
        if p.is_absolute() {
            p
        } else {
            root.join(p)
        }
    };
    if !cap_sh.is_file() {
        eprintln!("census: cap wrapper not found: {}", cap_sh.display());
        return 2;
    }
    if !compiler.is_file() {
        eprintln!(
            "census: compiler dispatcher not found: {}",
            compiler.display()
        );
        return 2;
    }
    let verified = match verify_inputs(&tasks, &base_dir) {
        Ok(v) => v,
        Err(error) => {
            eprintln!("census: {error}");
            return 2;
        }
    };
    let work_root = std::env::temp_dir().join(format!(
        "refusal-census-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::create_dir_all(&work_root);
    let mut results: Vec<PValue> = Vec::new();
    for (task, record) in tasks.iter().zip(verified.iter()) {
        let row = run_task(task, record, &root, &compiler, &cap_sh, &cap, &work_root);
        println!(
            "CENSUS task={} arch={} exit={} stage={} source={}",
            row.get_str("task").unwrap_or(""),
            row.get_str("arch").unwrap_or(""),
            row.get_i64("exit_code").unwrap_or(0),
            row.get_str("stage").unwrap_or(""),
            row.get_str("diagnostic_source").unwrap_or("")
        );
        results.push(row);
    }
    let _ = fs::remove_dir_all(&work_root);
    results.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let present: std::collections::BTreeSet<String> = results
        .iter()
        .filter_map(|r| r.get_str("task").map(|s| s.to_string()))
        .collect();
    let missing: Vec<String> = tasks
        .iter()
        .filter_map(|t| t.get_str("task"))
        .filter(|t| !present.contains(*t))
        .map(|s| s.to_string())
        .collect();
    if !missing.is_empty() {
        eprintln!(
            "census: refusing to write: manifest tasks have no record: {}",
            missing.join(", ")
        );
        return 2;
    }
    let counts = stage_counts(&results);
    for stage in STAGE_ORDER {
        println!(
            "CENSUS_STAGE stage={stage} count={}",
            counts.get(stage).copied().unwrap_or(0)
        );
    }
    let document = PValue::obj(vec![
        ("protocol", PValue::str(CENSUS_PROTOCOL)),
        ("version", PValue::int(CENSUS_VERSION)),
        (
            "generated_by",
            PValue::str("tools/sealed_refusal_census.py"),
        ),
        ("manifest", PValue::str(manifest_arg.clone())),
        ("cap", PValue::str(cap)),
        ("compiler", PValue::str(compiler_arg)),
        (
            "stage_order",
            PValue::Arr(STAGE_ORDER.iter().map(|s| PValue::str(*s)).collect()),
        ),
        ("tasks", PValue::Arr(results.clone())),
    ]);
    let json_path = PathBuf::from(&out_json);
    let md_path = PathBuf::from(&out_md);
    if let Some(parent) = json_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Some(parent) = md_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut json_text = json_indent2_ordered(&document);
    // json.dump(..., indent=2, sort_keys=False) + "\n" has no trailing spaces;
    // PValue's serializer produces the same layout without a final newline.
    if !json_text.ends_with('\n') {
        json_text.push('\n');
    }
    if let Err(error) = fs::write(&json_path, json_text.as_bytes()) {
        eprintln!("census: {error}");
        return 2;
    }
    let md_text = render_markdown(&results, &manifest_arg);
    if let Err(error) = fs::write(&md_path, md_text.as_bytes()) {
        eprintln!("census: {error}");
        return 2;
    }
    println!(
        "CENSUS_WROTE json={} md={} tasks={}",
        out_json,
        out_md,
        results.len()
    );
    0
}
