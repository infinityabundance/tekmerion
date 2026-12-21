//! Shared native sweep helpers and the XCII.655/664/666 sequential sealed-kernel
//! sweep ports (T11.131.7g).
//!
//! The kernel invocation command is preserved exactly and is always wrapped in
//! `tools/cap.sh`; tests never run a real kernel sweep.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::tools::experiment_identity::resolve_path;
use crate::tools::measurement_util::{py_float_repr, py_round};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii6_generator::{self as gen, FreezeRecord, GeneratorConfig, Paths};

pub const CMADD_OPERATORS: [&str; 3] = [
    "register_permutation",
    "schedule_reordering",
    "instruction_substitution",
];

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn rel(repo: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root = resolve_path(repo);
    match resolved.strip_prefix(&root) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn join_root(root: &Path, value: &str) -> PathBuf {
    let given = Path::new(value);
    if given.is_absolute() {
        given.to_path_buf()
    } else {
        root.join(given)
    }
}

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn ledger_path(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        resolve_path(path)
    } else {
        resolve_path(&root.join(value))
    }
}

pub fn count_ledger_lines(path: &Path) -> i64 {
    if !path.is_file() {
        return 0;
    }
    match fs::read_to_string(path) {
        Ok(text) => text.lines().filter(|line| !line.trim().is_empty()).count() as i64,
        Err(_) => 0,
    }
}

pub fn get_or_null(obj: &J, key: &str) -> J {
    obj.get(key).cloned().unwrap_or(J::Null)
}

pub fn get_truthy(obj: &J, key: &str) -> bool {
    match obj.get(key) {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Int(i)) => *i != 0,
        Some(J::UInt(u)) => *u != 0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        Some(_) => false,
    }
}

pub fn get_str<'a>(obj: &'a J, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(J::as_str)
}

pub fn get_i64(obj: &J, key: &str) -> Option<i64> {
    obj.get(key).and_then(J::as_i64)
}

pub fn get_bool(obj: &J, key: &str) -> Option<bool> {
    obj.get(key).and_then(J::as_bool)
}

pub fn type_truthy(value: &J) -> bool {
    match value {
        J::Null => false,
        J::Bool(b) => *b,
        J::Int(i) => *i != 0,
        J::UInt(u) => *u != 0,
        J::BigInt(t) => t != "0",
        J::Float(f) => *f != 0.0,
        J::Str(s) => !s.is_empty(),
        J::Arr(a) => !a.is_empty(),
        J::Obj(o) => !o.is_empty(),
        J::IntKeyObj(o) => !o.is_empty(),
    }
}

// ---------------------------------------------------------------------------
// parse_output (cmadd 655/664/666)
// ---------------------------------------------------------------------------

fn split_exec_ctor(text: &str) -> (&str, &str) {
    match text.split_once("===EXEC CTOR===") {
        Some((kernel, adj)) => (kernel, adj),
        None => (text, ""),
    }
}

fn verdict_line_and_fields(kernel_part: &str) -> (Option<String>, Vec<(String, String)>) {
    let mut verdict_line = None;
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in kernel_part.lines() {
        if let Some(rest) = line.strip_prefix("===VERDICT===") {
            if rest.starts_with(|c: char| c.is_whitespace()) {
                let trimmed = rest.trim_start();
                verdict_line = Some(line.trim().to_string());
                let mut i = 0usize;
                let bytes = trimmed.as_bytes();
                while i < bytes.len() {
                    if !(bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                        i += 1;
                        continue;
                    }
                    let key_start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                    {
                        i += 1;
                    }
                    let key = &trimmed[key_start..i];
                    if i < bytes.len() && bytes[i] == b'=' {
                        i += 1;
                        let value_start = i;
                        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                            i += 1;
                        }
                        let value = &trimmed[value_start..i];
                        if let Some((_, existing)) = fields.iter_mut().find(|(k, _)| k == key) {
                            *existing = value.to_string();
                        } else {
                            fields.push((key.to_string(), value.to_string()));
                        }
                    }
                }
                break;
            }
        }
    }
    (verdict_line, fields)
}

fn cap_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("cap.sh:"))
        .map(|line| line.to_string())
        .collect()
}

fn rejection_line_and_class(text: &str) -> (Option<String>, Option<String>) {
    let mut line_out = None;
    let mut class_out = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Rejection:") {
            line_out = Some(line.to_string());
            let rest = rest.trim_start();
            let word: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !word.is_empty() {
                class_out = Some(word);
            }
            break;
        }
    }
    (line_out, class_out)
}

fn kernel_rc_from_cap(line: &Option<String>) -> Option<i64> {
    let line = line.as_ref()?;
    let pos = line.find("rc=")?;
    let rest = &line[pos + 3..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<i64>().ok()
    }
}

fn field_value(fields: &[(String, String)], key: &str) -> String {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

pub fn parse_output_madd(text: &str) -> J {
    let (kernel_part, adjudication_part) = split_exec_ctor(text);
    let (verdict_line, fields) = verdict_line_and_fields(kernel_part);
    let kernel_caps = cap_lines(kernel_part);
    let outer_caps = cap_lines(adjudication_part);
    let kernel_cap = kernel_caps.last().cloned();
    let outer_cap = outer_caps.last().cloned();
    let kernel_rc = kernel_rc_from_cap(&kernel_cap);
    let reject_source = if adjudication_part.is_empty() {
        text
    } else {
        adjudication_part
    };
    let (rejection_line, rejection_class) = rejection_line_and_class(reject_source);
    let admission = if let Some(class) = rejection_class {
        class
    } else if text.contains("sealed: CHECKED") || text.contains("sealed: ADMITTED") {
        "Admitted".to_string()
    } else if text.contains("sealed: REFUSED") {
        "refused-other".to_string()
    } else {
        "not-adjudicated".to_string()
    };
    let tactic_exception_text =
        if let Some((_, after)) = kernel_part.split_once("===TACTIC EXCEPTION===") {
            let mut after = after;
            for marker in ["===RESIDUAL===", "===END==="] {
                if let Some(pos) = after.find(marker) {
                    after = &after[..pos];
                }
            }
            Some(after.trim().to_string())
        } else {
            None
        };
    let residual_text =
        if kernel_part.contains("===RESIDUAL===") && kernel_part.contains("===END===") {
            kernel_part
                .split_once("===RESIDUAL===")
                .and_then(|(_, after)| after.split_once("===END==="))
                .map(|(mid, _)| mid.trim().to_string())
        } else {
            None
        };
    let field_opt = |key: &str| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| J::str(v))
            .unwrap_or(J::Null)
    };
    let axiom_mask = field_value(&fields, "axiom_mask");
    J::obj(vec![
        ("verdict_line", verdict_line.map(J::str).unwrap_or(J::Null)),
        ("status", field_opt("status")),
        ("theorem", field_opt("theorem")),
        ("hyp", field_opt("hyp")),
        ("frees", field_opt("frees")),
        ("axiom_mask", field_opt("axiom_mask")),
        ("conclusion_sha256", field_opt("conclusion_sha256")),
        ("verdict_object_sha256", field_opt("object_sha256")),
        ("axiom_mask_ok", J::bool(axiom_mask == "1,2,3")),
        ("closed", J::bool(kernel_part.contains("===CLOSED==="))),
        (
            "residual_marker",
            J::bool(kernel_part.contains("===RESIDUAL===")),
        ),
        (
            "tactic_exception",
            J::bool(kernel_part.contains("===TACTIC EXCEPTION===")),
        ),
        (
            "residual_text",
            residual_text.map(J::str).unwrap_or(J::Null),
        ),
        (
            "tactic_exception_text",
            tactic_exception_text.map(J::str).unwrap_or(J::Null),
        ),
        ("kernel_cap_line", kernel_cap.map(J::str).unwrap_or(J::Null)),
        ("outer_cap_line", outer_cap.map(J::str).unwrap_or(J::Null)),
        ("kernel_rc", kernel_rc.map(J::int).unwrap_or(J::Null)),
        ("admission_class", J::str(admission)),
        (
            "rejection_line",
            rejection_line.map(J::str).unwrap_or(J::Null),
        ),
        (
            "cap_lines",
            J::arr(cap_lines(text).into_iter().map(J::str).collect()),
        ),
    ])
}

pub fn classify_count_madd(entry: &J, counts: &mut Counts) {
    counts.total += 1;
    let status = get_str(entry, "kernel_status").unwrap_or("");
    if status == "not-emitted" {
        counts.not_emitted += 1;
        return;
    }
    if status == "not-run" {
        counts.not_run += 1;
        return;
    }
    if get_truthy(entry, "emitted") {
        counts.emitted += 1;
    }
    if get_bool(entry, "checked").unwrap_or(false) {
        counts.kernel_checked += 1;
        return;
    }
    counts.kernel_not_checked += 1;
    if status == "tactic-failed" {
        counts.tactic_failed += 1;
    } else if status == "residual-goals" {
        counts.residual_goals += 1;
    } else if status == "capped" {
        counts.capped += 1;
    } else if status == "compile-failed" || status == "link-failed" {
        counts.compile_or_link_failed += 1;
    } else {
        counts.no_verdict += 1;
    }
}

pub fn parse_output_cmadd(text: &str) -> J {
    let (kernel_part, adjudication_part) = split_exec_ctor(text);
    let (verdict_line, fields) = verdict_line_and_fields(kernel_part);
    let kernel_caps = cap_lines(kernel_part);
    let outer_caps = cap_lines(adjudication_part);
    let kernel_cap = kernel_caps.last().cloned();
    let outer_cap = outer_caps.last().cloned();
    let kernel_rc = kernel_rc_from_cap(&kernel_cap);
    let reject_source = if adjudication_part.is_empty() {
        text
    } else {
        adjudication_part
    };
    let (rejection_line, rejection_class) = rejection_line_and_class(reject_source);
    let admission = if text.contains("sealed: ADMITTED") {
        "Admitted".to_string()
    } else if let Some(class) = rejection_class {
        class
    } else if text.contains("sealed: REFUSED") {
        "refused-other".to_string()
    } else {
        "not-adjudicated".to_string()
    };
    let axiom_mask = field_value(&fields, "axiom_mask");
    J::obj(vec![
        ("verdict_line", verdict_line.map(J::str).unwrap_or(J::Null)),
        (
            "status",
            fields
                .iter()
                .find(|(k, _)| k == "status")
                .map(|(_, v)| J::str(v))
                .unwrap_or(J::Null),
        ),
        (
            "hyp",
            fields
                .iter()
                .find(|(k, _)| k == "hyp")
                .map(|(_, v)| J::str(v))
                .unwrap_or(J::Null),
        ),
        (
            "frees",
            fields
                .iter()
                .find(|(k, _)| k == "frees")
                .map(|(_, v)| J::str(v))
                .unwrap_or(J::Null),
        ),
        (
            "axiom_mask",
            fields
                .iter()
                .find(|(k, _)| k == "axiom_mask")
                .map(|(_, v)| J::str(v))
                .unwrap_or(J::Null),
        ),
        (
            "conclusion_sha256",
            fields
                .iter()
                .find(|(k, _)| k == "conclusion_sha256")
                .map(|(_, v)| J::str(v))
                .unwrap_or(J::Null),
        ),
        (
            "verdict_object_sha256",
            fields
                .iter()
                .find(|(k, _)| k == "object_sha256")
                .map(|(_, v)| J::str(v))
                .unwrap_or(J::Null),
        ),
        ("axiom_mask_ok", J::bool(axiom_mask == "1,2,3")),
        ("closed", J::bool(kernel_part.contains("===CLOSED==="))),
        (
            "residual_marker",
            J::bool(kernel_part.contains("===RESIDUAL===")),
        ),
        (
            "tactic_exception",
            J::bool(kernel_part.contains("===TACTIC EXCEPTION===")),
        ),
        ("kernel_cap_line", kernel_cap.map(J::str).unwrap_or(J::Null)),
        ("outer_cap_line", outer_cap.map(J::str).unwrap_or(J::Null)),
        ("kernel_rc", kernel_rc.map(J::int).unwrap_or(J::Null)),
        ("admission_class", J::str(admission)),
        (
            "rejection_line",
            rejection_line.map(J::str).unwrap_or(J::Null),
        ),
        (
            "cap_lines",
            J::arr(cap_lines(text).into_iter().map(J::str).collect()),
        ),
    ])
}

// ---------------------------------------------------------------------------
// cmadd sweep config and implementation
// ---------------------------------------------------------------------------

pub struct CmaddSweepConfig {
    pub bench_rel: &'static str,
    pub log_dir_rel: &'static str,
    pub default_generator_manifest: &'static str,
    pub default_results: &'static str,
    pub default_variant_manifest: &'static str,
    pub default_ledger: &'static str,
    pub task: &'static str,
    pub cap: &'static str,
    pub timeout: &'static str,
    pub abs_paths: bool,
}

fn abbrev(op: &str) -> &'static str {
    match op {
        "register_permutation" => "reg",
        "schedule_reordering" => "sched",
        "instruction_substitution" => "subst",
        _ => "",
    }
}

pub fn load_plan_cmadd(path: &Path) -> Result<(J, Vec<J>), String> {
    let data = read_json(path)?;
    let mut plan = Vec::new();
    for op in CMADD_OPERATORS {
        let block = data
            .get("operators")
            .and_then(|ops| ops.get(op))
            .ok_or_else(|| format!("generator manifest missing operator {op}"))?;
        let variants = block
            .get("variants")
            .and_then(J::as_arr)
            .ok_or_else(|| format!("operator {op} missing variants"))?;
        for variant in variants {
            let emitter_rc = variant
                .get("emitter_rc")
                .and_then(J::as_i64)
                .ok_or_else(|| "variant missing emitter_rc".to_string())?;
            let emitted = emitter_rc == 0;
            let seed = data
                .get("seeds")
                .and_then(|s| s.get(op))
                .cloned()
                .unwrap_or(J::Null);
            let row = J::obj(vec![
                ("operator", J::str(op)),
                ("index", get_or_null(variant, "index")),
                ("candidate_index", get_or_null(variant, "candidate_index")),
                ("seed", seed),
                ("object", get_or_null(variant, "object")),
                ("object_sha256", get_or_null(variant, "object_sha256")),
                ("object_bytes", get_or_null(variant, "object_bytes")),
                ("query", get_or_null(variant, "generated_query")),
                (
                    "query_sha256",
                    get_or_null(variant, "generated_query_sha256"),
                ),
                (
                    "query_equals_frozen",
                    get_or_null(variant, "generated_query_equals_frozen"),
                ),
                (
                    "derived_code_span",
                    get_or_null(variant, "derived_code_span"),
                ),
                (
                    "derived_exit_label",
                    get_or_null(variant, "derived_exit_label"),
                ),
                ("ret_full_offset", get_or_null(variant, "ret_full_offset")),
                (
                    "ret_stripped_offset",
                    get_or_null(variant, "ret_stripped_offset"),
                ),
                ("emitter_rc", J::int(emitter_rc)),
                ("emitted", J::bool(emitted)),
                (
                    "emitter_refusal_class",
                    get_or_null(variant, "refusal_class"),
                ),
                ("emitter_refusal_text", get_or_null(variant, "refusal_text")),
                ("answer", get_or_null(variant, "answer")),
                ("answer_sha256", get_or_null(variant, "answer_sha256")),
                ("answer_bytes", get_or_null(variant, "answer_bytes")),
                ("metadata", get_or_null(variant, "metadata")),
            ]);
            plan.push(row);
        }
    }
    Ok((data, plan))
}

pub fn operator_prefix(plan: &[J]) -> Vec<J> {
    let mut ordered: Vec<J> = plan.to_vec();
    ordered.sort_by_key(|row| {
        let op = row.get("operator").and_then(J::as_str).unwrap_or("");
        let op_index = CMADD_OPERATORS
            .iter()
            .position(|x| *x == op)
            .unwrap_or(usize::MAX);
        let index = row.get("index").and_then(J::as_i64).unwrap_or(0);
        (op_index, index)
    });
    ordered
}

fn ledger_path_from_env(root: &Path, config: &CmaddSweepConfig) -> PathBuf {
    let raw = std::env::var("TEKMERION_CAP_LEDGER")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| config.default_ledger.to_string());
    ledger_path(root, &raw)
}

fn finalize_parsed_cmadd(
    parsed: J,
    rc: i32,
    combined: &str,
    object_sha: &str,
    elapsed: f64,
    log_rel: String,
    workdir_rel: String,
    command: &[String],
) -> J {
    let verdict_line = get_or_null(&parsed, "verdict_line");
    let status = get_or_null(&parsed, "status");
    let hyp = get_or_null(&parsed, "hyp");
    let frees = get_or_null(&parsed, "frees");
    let axiom_mask = get_or_null(&parsed, "axiom_mask");
    let verdict_obj = get_or_null(&parsed, "verdict_object_sha256");
    let object_bound = verdict_obj.as_str() == Some(object_sha);
    let tactic = get_truthy(&parsed, "tactic_exception");
    let residual = get_truthy(&parsed, "residual_marker");
    let closed = get_truthy(&parsed, "closed");
    let kernel_status = if !verdict_line.is_null() {
        match status.as_str() {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => "verdict-no-status".to_string(),
        }
    } else if combined.contains("cap.sh: TIMEOUT") || rc == 124 {
        "capped".to_string()
    } else if tactic {
        "tactic-failed".to_string()
    } else if combined.contains("COMPILE FAILED") {
        "compile-failed".to_string()
    } else if combined.contains("LINK FAILED") {
        "link-failed".to_string()
    } else if residual && !closed {
        "residual-goals".to_string()
    } else {
        "no-verdict".to_string()
    };
    let checked = kernel_status == "checked"
        && hyp.as_str() == Some("0")
        && frees.as_str() == Some("0")
        && axiom_mask.as_str() == Some("1,2,3")
        && object_bound;
    let mut members: Vec<(String, J)> = match parsed {
        J::Obj(members) => members,
        _ => Vec::new(),
    };
    members.push(("sealed_rc".into(), J::int(rc as i64)));
    members.push(("elapsed_s".into(), J::Float(py_round(elapsed, 3))));
    members.push(("log".into(), J::str(log_rel)));
    members.push(("workdir".into(), J::str(workdir_rel)));
    members.push((
        "command".into(),
        J::arr(command.iter().map(|c| J::str(c.clone())).collect()),
    ));
    members.push(("object_bound".into(), J::bool(object_bound)));
    members.push(("kernel_status".into(), J::str(kernel_status)));
    members.push(("checked".into(), J::bool(checked)));
    J::obj(members)
}

fn run_one_cmadd(
    config: &CmaddSweepConfig,
    root: &Path,
    item: &J,
    log_dir: &Path,
    workdir: &Path,
    env: &[(String, String)],
) -> (J, f64) {
    let op = get_str(item, "operator").unwrap_or("");
    let idx = get_i64(item, "index").unwrap_or(0);
    let short = abbrev(op);
    let log_path = log_dir.join(format!("kernel_{short}_{idx:03}.log"));
    if !get_bool(item, "emitted").unwrap_or(false) {
        return (
            J::obj(vec![
                ("kernel_status", J::str("not-emitted")),
                (
                    "note",
                    J::str("generator refused the generated-query emission; no answer to check"),
                ),
                ("checked", J::bool(false)),
                ("object_bound", J::bool(false)),
                ("sealed_rc", J::Null),
                ("elapsed_s", J::Float(0.0)),
                ("log", J::Null),
                ("workdir", J::Null),
            ]),
            0.0,
        );
    }
    let _ = fs::create_dir_all(workdir);
    let item_query = get_str(item, "query").unwrap_or("");
    let item_object = get_str(item, "object").unwrap_or("");
    let item_answer = get_str(item, "answer").unwrap_or("");
    let workdir_arg = if config.abs_paths {
        resolve_path(workdir).to_string_lossy().into_owned()
    } else {
        workdir.to_string_lossy().into_owned()
    };
    let statement = if config.abs_paths {
        resolve_path(&root.join(item_query))
            .to_string_lossy()
            .into_owned()
    } else {
        item_query.to_string()
    };
    let object = if config.abs_paths {
        resolve_path(&root.join(item_object))
            .to_string_lossy()
            .into_owned()
    } else {
        item_object.to_string()
    };
    let answer = if config.abs_paths {
        resolve_path(&root.join(item_answer))
            .to_string_lossy()
            .into_owned()
    } else {
        item_answer.to_string()
    };
    let command: Vec<String> = vec![
        "tools/cap.sh".into(),
        "--timeout".into(),
        config.timeout.into(),
        config.cap.into(),
        "--".into(),
        "tools/sealed_capture.sh".into(),
        "--task".into(),
        config.task.into(),
        "--arch".into(),
        "x86".into(),
        "--statement".into(),
        statement,
        "--library-dir".into(),
        ".bench/xcii34/gen".into(),
        "--object".into(),
        object,
        "--answer".into(),
        answer,
        "--exec-ctor".into(),
        "X86_MK_CORE_EXEC_RULE".into(),
        "--cap".into(),
        config.cap.into(),
        "--timeout".into(),
        config.timeout.into(),
        "--workdir".into(),
        workdir_arg,
    ];
    let started = Instant::now();
    let mut cmd = Command::new(&command[0]);
    cmd.args(&command[1..]).current_dir(root);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let output = cmd.output();
    let elapsed = started.elapsed().as_secs_f64();
    let (rc, combined) = match output {
        Ok(out) => {
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            (out.status.code().unwrap_or(-1), combined)
        }
        Err(error) => (-1, format!("{error}")),
    };
    let _ = fs::write(&log_path, &combined);
    let parsed = parse_output_cmadd(&combined);
    let object_sha = get_str(item, "object_sha256").unwrap_or("");
    let parsed = finalize_parsed_cmadd(
        parsed,
        rc,
        &combined,
        object_sha,
        elapsed,
        rel(root, &log_path),
        rel(root, workdir),
        &command,
    );
    (parsed, elapsed)
}

#[derive(Clone, Default)]
pub struct Counts {
    pub total: i64,
    pub emitted: i64,
    pub not_emitted: i64,
    pub kernel_checked: i64,
    pub kernel_not_checked: i64,
    pub tactic_failed: i64,
    pub residual_goals: i64,
    pub capped: i64,
    pub no_verdict: i64,
    pub compile_or_link_failed: i64,
    pub not_run: i64,
}

impl Counts {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("total", J::int(self.total)),
            ("emitted", J::int(self.emitted)),
            ("not_emitted", J::int(self.not_emitted)),
            ("kernel_checked", J::int(self.kernel_checked)),
            ("kernel_not_checked", J::int(self.kernel_not_checked)),
            ("tactic_failed", J::int(self.tactic_failed)),
            ("residual_goals", J::int(self.residual_goals)),
            ("capped", J::int(self.capped)),
            ("no_verdict", J::int(self.no_verdict)),
            (
                "compile_or_link_failed",
                J::int(self.compile_or_link_failed),
            ),
            ("not_run", J::int(self.not_run)),
        ])
    }
}

pub fn classify_count_cmadd(entry: &J, counts: &mut Counts) {
    counts.total += 1;
    let status = get_str(entry, "kernel_status").unwrap_or("");
    if status == "not-emitted" {
        counts.not_emitted += 1;
        return;
    }
    if status == "not-run" {
        counts.not_run += 1;
        return;
    }
    if get_bool(entry, "checked").unwrap_or(false) {
        counts.kernel_checked += 1;
        return;
    }
    counts.kernel_not_checked += 1;
    if status == "tactic-failed" {
        counts.tactic_failed += 1;
    } else if status == "residual-goals" {
        counts.residual_goals += 1;
    } else if status == "capped" {
        counts.capped += 1;
    } else if status == "compile-failed" || status == "link-failed" {
        counts.compile_or_link_failed += 1;
    } else {
        counts.no_verdict += 1;
    }
}

pub fn rate_table(c: &Counts) -> J {
    let total = c.total;
    let emitted = c.emitted;
    let checked = c.kernel_checked;
    J::obj(vec![
        ("emitted_over_total", J::str(format!("{emitted}/{total}"))),
        (
            "emitted_percent",
            J::Float(if total > 0 {
                py_round(100.0 * emitted as f64 / total as f64, 2)
            } else {
                0.0
            }),
        ),
        (
            "kernel_checked_over_total",
            J::str(format!("{checked}/{total}")),
        ),
        (
            "kernel_checked_over_total_percent",
            J::Float(if total > 0 {
                py_round(100.0 * checked as f64 / total as f64, 2)
            } else {
                0.0
            }),
        ),
        (
            "kernel_checked_over_emitted",
            J::str(if emitted > 0 {
                format!("{checked}/{emitted}")
            } else {
                "0/0".to_string()
            }),
        ),
        (
            "kernel_checked_over_emitted_percent",
            J::Float(if emitted > 0 {
                py_round(100.0 * checked as f64 / emitted as f64, 2)
            } else {
                0.0
            }),
        ),
    ])
}

pub fn write_manifest_cmadd(
    path: &Path,
    root: &Path,
    generator_manifest: &Path,
    generator_data: &J,
    plan: &[J],
    rows: &[J],
    stop: &str,
    freeze_before: &FreezeRecord,
    freeze_after: &FreezeRecord,
    freeze_unchanged: bool,
    ledger_info: J,
) -> Result<J, String> {
    let mut entries: Vec<J> = Vec::new();
    let mut counts: Vec<(String, Counts)> = CMADD_OPERATORS
        .iter()
        .map(|op| ((*op).to_string(), Counts::default()))
        .collect();
    let mut overall = Counts::default();
    let mut admission_counts: Vec<(String, i64)> = Vec::new();
    for item in plan {
        let op = get_str(item, "operator").unwrap_or("");
        let idx = get_i64(item, "index").unwrap_or(0);
        let row = rows
            .iter()
            .find(|r| get_str(r, "operator") == Some(op) && get_i64(r, "index") == Some(idx))
            .cloned()
            .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
        let status = get_str(&row, "kernel_status")
            .unwrap_or("not-run")
            .to_string();
        let log_value = get_or_null(&row, "log");
        let transcript_sha = if type_truthy(&log_value) {
            let log_rel = log_value.as_str().unwrap_or("");
            J::str(sha256_file(&root.join(log_rel))?)
        } else {
            J::Null
        };
        let mut note_value = get_or_null(&row, "note");
        if status == "not-run" {
            note_value = J::str(stop);
        }
        let entry = J::obj(vec![
            ("operator", J::str(op)),
            ("index", J::int(idx)),
            ("candidate_index", get_or_null(item, "candidate_index")),
            ("seed", get_or_null(item, "seed")),
            ("object", get_or_null(item, "object")),
            ("object_sha256", get_or_null(item, "object_sha256")),
            ("object_bytes", get_or_null(item, "object_bytes")),
            ("query", get_or_null(item, "query")),
            ("query_sha256", get_or_null(item, "query_sha256")),
            (
                "query_equals_frozen",
                get_or_null(item, "query_equals_frozen"),
            ),
            ("ret_full_offset", get_or_null(item, "ret_full_offset")),
            (
                "ret_stripped_offset",
                get_or_null(item, "ret_stripped_offset"),
            ),
            ("derived_code_span", get_or_null(item, "derived_code_span")),
            (
                "derived_exit_label",
                get_or_null(item, "derived_exit_label"),
            ),
            ("emitter_rc", get_or_null(item, "emitter_rc")),
            ("emitted", get_or_null(item, "emitted")),
            (
                "emitter_refusal_class",
                get_or_null(item, "emitter_refusal_class"),
            ),
            (
                "emitter_refusal_text",
                get_or_null(item, "emitter_refusal_text"),
            ),
            ("answer", get_or_null(item, "answer")),
            ("answer_sha256", get_or_null(item, "answer_sha256")),
            ("answer_bytes", get_or_null(item, "answer_bytes")),
            ("kernel_status", J::str(status.clone())),
            ("verdict_line", get_or_null(&row, "verdict_line")),
            ("status", get_or_null(&row, "status")),
            ("hyp", get_or_null(&row, "hyp")),
            ("frees", get_or_null(&row, "frees")),
            ("axiom_mask", get_or_null(&row, "axiom_mask")),
            ("axiom_mask_ok", get_or_null(&row, "axiom_mask_ok")),
            ("conclusion_sha256", get_or_null(&row, "conclusion_sha256")),
            (
                "verdict_object_sha256",
                get_or_null(&row, "verdict_object_sha256"),
            ),
            (
                "object_bound",
                row.get("object_bound").cloned().unwrap_or(J::bool(false)),
            ),
            (
                "checked",
                row.get("checked").cloned().unwrap_or(J::bool(false)),
            ),
            ("admission_class", get_or_null(&row, "admission_class")),
            ("rejection_line", get_or_null(&row, "rejection_line")),
            ("closed", get_or_null(&row, "closed")),
            ("residual_marker", get_or_null(&row, "residual_marker")),
            ("tactic_exception", get_or_null(&row, "tactic_exception")),
            ("sealed_rc", get_or_null(&row, "sealed_rc")),
            ("kernel_rc", get_or_null(&row, "kernel_rc")),
            ("kernel_cap_line", get_or_null(&row, "kernel_cap_line")),
            ("outer_cap_line", get_or_null(&row, "outer_cap_line")),
            ("cap_lines", get_or_null(&row, "cap_lines")),
            ("elapsed_s", get_or_null(&row, "elapsed_s")),
            ("log", log_value),
            ("transcript_sha256", transcript_sha),
            ("workdir", get_or_null(&row, "workdir")),
            ("note", note_value),
        ]);
        if let Some((_, counter)) = counts.iter_mut().find(|(name, _)| name == op) {
            classify_count_cmadd(&entry, counter);
            if get_truthy(&entry, "emitted") {
                counter.emitted += 1;
            }
        }
        classify_count_cmadd(&entry, &mut overall);
        if get_truthy(&entry, "emitted") {
            overall.emitted += 1;
        }
        if let Some(adm) = get_str(&entry, "admission_class").filter(|s| !s.is_empty()) {
            if let Some((_, count)) = admission_counts.iter_mut().find(|(k, _)| k == adm) {
                *count += 1;
            } else {
                admission_counts.push((adm.to_string(), 1));
            }
        }
        entries.push(entry);
    }

    let mut pass_rates: Vec<(String, J)> = counts
        .iter()
        .map(|(op, c)| (op.clone(), rate_table(c)))
        .collect();
    pass_rates.push(("overall".to_string(), rate_table(&overall)));
    let manifest = J::obj(vec![
        ("manifest", J::str(rel(root, path))),
        (
            "experiment",
            generator_data.get("experiment").cloned().unwrap_or(J::Null),
        ),
        (
            "source_generator_manifest",
            J::str(rel(root, generator_manifest)),
        ),
        (
            "source_generator_manifest_sha256",
            J::str(sha256_file(generator_manifest).map_err(|e| e)?),
        ),
        (
            "seeds",
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        (
            "operators_order",
            J::arr(CMADD_OPERATORS.iter().map(|op| J::str(*op)).collect()),
        ),
        ("freeze_before", freeze_before.to_json()),
        ("freeze_after", freeze_after.to_json()),
        ("freeze_unchanged", J::bool(freeze_unchanged)),
        ("ledger", ledger_info),
        ("stop", J::str(stop)),
        (
            "counts",
            J::obj(
                counts
                    .iter()
                    .map(|(op, c)| (op.clone(), c.to_json()))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("overall_counts", overall.to_json()),
        ("pass_rates", J::obj(pass_rates)),
        (
            "admission_class_counts",
            J::obj(
                admission_counts
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        ("variants", J::arr(entries)),
    ]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(manifest)
}

pub struct SweepArgs {
    pub generator_manifest: String,
    pub results: String,
    pub write_manifest: String,
    pub max: i64,
    pub help: bool,
}

pub fn parse_sweep_args(config: &CmaddSweepConfig, argv: &[String]) -> Result<SweepArgs, String> {
    let mut args = SweepArgs {
        generator_manifest: config.default_generator_manifest.to_string(),
        results: config.default_results.to_string(),
        write_manifest: config.default_variant_manifest.to_string(),
        max: 0,
        help: false,
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let mut take = |i: &mut usize| -> Result<String, String> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| format!("argument {flag}: expected one argument"))
        };
        match flag {
            "-h" | "--help" => args.help = true,
            "--generator-manifest" => args.generator_manifest = take(&mut i)?,
            "--results" => args.results = take(&mut i)?,
            "--write-manifest" => args.write_manifest = take(&mut i)?,
            "--max" => {
                let value = take(&mut i)?;
                args.max = value
                    .parse::<i64>()
                    .map_err(|_| format!("argument --max: invalid int value: '{value}'"))?;
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(args)
}

pub fn run_cmadd_sweep(
    config: &CmaddSweepConfig,
    generator: &GeneratorConfig,
    argv: &[String],
    root: &Path,
) -> i32 {
    match run_cmadd_sweep_inner(config, generator, argv, root) {
        Ok(code) => code,
        Err(gen::GenError::Die(message)) => {
            eprintln!(
                "{}: {message} (refusing; nothing is fetched)",
                generator.tool_name
            );
            2
        }
        Err(gen::GenError::Runtime(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

fn run_cmadd_sweep_inner(
    config: &CmaddSweepConfig,
    generator: &GeneratorConfig,
    argv: &[String],
    root: &Path,
) -> gen::GResult<i32> {
    let args = parse_sweep_args(config, argv).map_err(gen::GenError::Runtime)?;
    if args.help {
        println!("usage: run_sweep.py [-h] [--generator-manifest GENERATOR_MANIFEST] [--results RESULTS] [--write-manifest WRITE_MANIFEST] [--max MAX]");
        return Ok(0);
    }
    let generator_manifest_path = join_root(root, &args.generator_manifest);
    let (generator_data, plan) =
        load_plan_cmadd(&generator_manifest_path).map_err(gen::GenError::Runtime)?;
    let ordered = operator_prefix(&plan);
    let ledger = ledger_path_from_env(root, config);
    let ledger_before = count_ledger_lines(&ledger);
    let mut env = std::env::vars().collect::<Vec<(String, String)>>();
    env.retain(|(k, _)| k != "TEKMERION_CAP_LEDGER");
    env.push((
        "TEKMERION_CAP_LEDGER".to_string(),
        ledger.to_string_lossy().into_owned(),
    ));
    println!(
        "sweep: ledger={} records_before={ledger_before}",
        rel(root, &ledger)
    );

    let paths = Paths::new(generator, root);
    let freeze_before = gen::verify_frozen(generator, &paths)?;
    println!(
        "sweep: freeze ok emit_x86={} Cargo.lock={} rev={}",
        freeze_before
            .checks
            .get(0)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .checks
            .get(2)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .git_revision
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(12)
            .collect::<String>()
    );

    let results_path = join_root(root, &args.results);
    if let Some(parent) = results_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut rows: Vec<J> = Vec::new();
    let mut done: BTreeSet<(String, i64)> = BTreeSet::new();
    if results_path.is_file() {
        let text = fs::read_to_string(&results_path)?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let mut row = py_json::parse(line, ParseOptions::relaxed())
                .map_err(|e| gen::GenError::Runtime(format!("{e:?}")))?;
            let status = get_str(&row, "kernel_status").unwrap_or("");
            if (status == "no-verdict" || status == "residual-goals")
                && get_truthy(&row, "residual_marker")
                && !get_truthy(&row, "closed")
                && !get_truthy(&row, "tactic_exception")
                && !type_truthy(&get_or_null(&row, "verdict_line"))
            {
                row.insert("kernel_status", J::str("residual-goals"));
            }
            let op = get_str(&row, "operator").unwrap_or("").to_string();
            let idx = get_i64(&row, "index").unwrap_or(0);
            rows.push(row);
            done.insert((op, idx));
        }
        let mut content = String::new();
        for row in &rows {
            content.push_str(&row.dumps_default(false));
            content.push('\n');
        }
        fs::write(&results_path, content)?;
    }
    let log_dir = root.join(config.log_dir_rel);
    fs::create_dir_all(&log_dir)?;
    let manifest_path = join_root(root, &args.write_manifest);
    let mut new_runs = 0i64;

    for item in &ordered {
        let op = get_str(item, "operator").unwrap_or("").to_string();
        let idx = get_i64(item, "index").unwrap_or(0);
        let key = (op.clone(), idx);
        if done.contains(&key) {
            continue;
        }
        if args.max != 0 && new_runs >= args.max {
            break;
        }
        let short = abbrev(&op);
        let workdir = resolve_path(
            &root
                .join(config.bench_rel)
                .join(format!("sealed_{short}_{idx:03}")),
        );
        let (row, elapsed) = run_one_cmadd(config, root, item, &log_dir, &workdir, &env);
        let seed = get_or_null(item, "seed");
        let mut full_members: Vec<(String, J)> = vec![
            ("operator".to_string(), J::str(&op)),
            ("index".to_string(), J::int(idx)),
            ("seed".to_string(), seed),
        ];
        if let J::Obj(members) = &row {
            for (k, v) in members {
                if !full_members.iter().any(|(existing, _)| existing == k) {
                    full_members.push((k.clone(), v.clone()));
                } else if let Some((_, existing)) = full_members.iter_mut().find(|(e, _)| e == k) {
                    *existing = v.clone();
                }
            }
        }
        let full = J::obj(full_members);
        {
            use std::io::Write;
            let mut handle = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&results_path)?;
            writeln!(handle, "{}", full.dumps_default(false))?;
        }
        rows.push(full.clone());
        done.insert(key);
        new_runs += 1;
        let status = get_str(&full, "kernel_status").unwrap_or("");
        println!(
            "[{:3}/{}] {:<24} {:03} {:<12} hyp={} frees={} mask={} bound={} adm={} {:.1}s",
            rows.len(),
            ordered.len(),
            op,
            idx,
            status,
            py_repr_opt(&get_or_null(&full, "hyp")),
            py_repr_opt(&get_or_null(&full, "frees")),
            py_repr_opt(&get_or_null(&full, "axiom_mask")),
            py_repr_bool(&get_or_null(&full, "object_bound")),
            py_repr_opt(&get_or_null(&full, "admission_class")),
            elapsed
        );
        let ledger_info = J::obj(vec![
            ("path", J::str(rel(root, &ledger))),
            ("records_before", J::int(ledger_before)),
            ("records_after", J::int(count_ledger_lines(&ledger))),
        ]);
        write_manifest_cmadd(
            &manifest_path,
            root,
            &generator_manifest_path,
            &generator_data,
            &plan,
            &rows,
            "in progress",
            &freeze_before,
            &freeze_before,
            true,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
    }

    let freeze_after = gen::verify_frozen(generator, &paths)?;
    let freeze_unchanged = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_unchanged {
        eprintln!("sweep: FREEZE CHANGED DURING RUN");
        let ledger_info = J::obj(vec![
            ("path", J::str(rel(root, &ledger))),
            ("records_before", J::int(ledger_before)),
            ("records_after", J::int(count_ledger_lines(&ledger))),
        ]);
        write_manifest_cmadd(
            &manifest_path,
            root,
            &generator_manifest_path,
            &generator_data,
            &plan,
            &rows,
            "freeze changed during run",
            &freeze_before,
            &freeze_after,
            false,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
        return Ok(3);
    }
    println!("sweep: freeze unchanged after run");

    let attempted: BTreeSet<(String, i64)> = rows
        .iter()
        .map(|r| {
            (
                get_str(r, "operator").unwrap_or("").to_string(),
                get_i64(r, "index").unwrap_or(0),
            )
        })
        .collect();
    let all_done = plan.iter().all(|item| {
        attempted.contains(&(
            get_str(item, "operator").unwrap_or("").to_string(),
            get_i64(item, "index").unwrap_or(0),
        ))
    });
    let stop = if all_done {
        format!("completed all {} variants", plan.len())
    } else {
        format!("stopped after {}/{} variants", attempted.len(), plan.len())
    };
    let ledger_after = count_ledger_lines(&ledger);
    let ledger_info = J::obj(vec![
        ("path", J::str(rel(root, &ledger))),
        ("records_before", J::int(ledger_before)),
        ("records_after", J::int(ledger_after)),
        (
            "records_added_by_sweep_and_generation",
            J::int(ledger_after - ledger_before),
        ),
    ]);
    let manifest = write_manifest_cmadd(
        &manifest_path,
        root,
        &generator_manifest_path,
        &generator_data,
        &plan,
        &rows,
        &stop,
        &freeze_before,
        &freeze_after,
        freeze_unchanged,
        ledger_info,
    )
    .map_err(gen::GenError::Runtime)?;
    let sorted_counts =
        |v: Option<&J>| -> String { v.cloned().unwrap_or(J::Null).dumps_default(true) };
    println!("counts: {}", sorted_counts(manifest.get("counts")));
    println!("overall: {}", sorted_counts(manifest.get("overall_counts")));
    println!("pass_rates: {}", sorted_counts(manifest.get("pass_rates")));
    println!(
        "admission_class_counts: {}",
        sorted_counts(manifest.get("admission_class_counts"))
    );
    println!("stop: {stop}");
    println!("manifest: {}", args.write_manifest);
    Ok(0)
}

pub fn py_repr_opt(value: &J) -> String {
    match value {
        J::Null => "None".to_string(),
        J::Str(s) => s.clone(),
        J::Bool(b) => {
            if *b {
                "True".into()
            } else {
                "False".into()
            }
        }
        other => other.dumps_default(false),
    }
}

pub fn py_repr_bool(value: &J) -> String {
    match value {
        J::Bool(true) => "True".into(),
        J::Bool(false) => "False".into(),
        J::Null => "None".into(),
        _ => py_repr_opt(value),
    }
}

pub fn py_float(value: f64) -> String {
    py_float_repr(value)
}
