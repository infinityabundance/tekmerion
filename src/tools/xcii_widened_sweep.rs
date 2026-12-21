//! Native ports of the XCII.691 / XCII.692 / XCII.704 sequential sealed-kernel
//! sweeps (T11.131.7h). The kernel invocation command is preserved exactly
//! and is always wrapped in `tools/cap.sh`; tests never run a real kernel
//! sweep.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::tools::experiment_identity::resolve_path;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii6_generator::FreezeRecord;
use crate::tools::xcii6_sweep::{
    count_ledger_lines, get_i64, get_or_null, get_str, get_truthy, parse_output_cmadd, rel,
    type_truthy,
};
use crate::tools::xcii_widened_generator::{self as gen, verify_frozen, WError, WidenedConfig};

pub const TASK: &str = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT";
pub const ARCH: &str = "x86";
pub const LIBRARY: &str = ".bench/xcii34/gen";
pub const CAP: &str = "8G";
pub const TIMEOUT: &str = "900";

pub struct WidenedSweepConfig {
    pub experiment: &'static str,
    pub tag: &'static str,
    pub operators: &'static [&'static str],
    pub adaptation_fields: bool,
    pub generator: &'static WidenedConfig,
    pub default_generator_manifest: &'static str,
    pub default_results: &'static str,
    pub default_variant_manifest: &'static str,
    pub default_ledger: &'static str,
    pub bench_rel: &'static str,
    pub log_dir_rel: &'static str,
    pub new_style: bool,
}

pub fn abbrev(op: &str) -> &'static str {
    match op {
        "register_permutation" => "reg",
        "schedule_reordering" => "sched",
        "instruction_substitution" => "subst",
        _ => "",
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn join_root(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        resolve_path(path)
    } else {
        resolve_path(&root.join(value))
    }
}

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

fn ledger_path_from_env(root: &Path, default_ledger: &str) -> PathBuf {
    let raw = std::env::var("TEKMERION_CAP_LEDGER")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default_ledger.to_string());
    let path = Path::new(&raw);
    if path.is_absolute() {
        resolve_path(path)
    } else {
        resolve_path(&root.join(path))
    }
}

// ---------------------------------------------------------------------------
// Plan loading
// ---------------------------------------------------------------------------

pub fn load_plan_old(path: &Path, operators: &[&str]) -> Result<(J, Vec<J>), String> {
    let data = read_json(path)?;
    let mut plan = Vec::new();
    for op in operators {
        let block = data
            .get("operators")
            .and_then(|ops| ops.get(op))
            .ok_or_else(|| format!("generator manifest missing operator {op}"))?;
        let variants = block
            .get("variants")
            .and_then(J::as_arr)
            .ok_or_else(|| format!("operator {op} missing variants"))?;
        for variant in variants {
            let emitter_rc = get_i64(variant, "emitter_rc").unwrap_or(1);
            let emitted = emitter_rc == 0;
            let seed = data
                .get("seeds")
                .and_then(|s| s.get(op))
                .cloned()
                .unwrap_or(J::Null);
            plan.push(J::obj(vec![
                ("operator".to_string(), J::str(*op)),
                ("index".to_string(), get_or_null(variant, "index")),
                ("candidate_index".to_string(), get_or_null(variant, "candidate_index")),
                ("seed".to_string(), seed),
                ("object".to_string(), get_or_null(variant, "object")),
                ("object_sha256".to_string(), get_or_null(variant, "object_sha256")),
                ("object_bytes".to_string(), get_or_null(variant, "object_bytes")),
                ("query".to_string(), get_or_null(variant, "generated_query")),
                (
                    "query_sha256".to_string(),
                    get_or_null(variant, "generated_query_sha256"),
                ),
                (
                    "query_equals_frozen".to_string(),
                    get_or_null(variant, "generated_query_equals_frozen"),
                ),
                (
                    "derived_code_span".to_string(),
                    get_or_null(variant, "derived_code_span"),
                ),
                (
                    "derived_exit_label".to_string(),
                    get_or_null(variant, "derived_exit_label"),
                ),
                ("ret_full_offset".to_string(), get_or_null(variant, "ret_full_offset")),
                (
                    "ret_stripped_offset".to_string(),
                    get_or_null(variant, "ret_stripped_offset"),
                ),
                ("emitter_rc".to_string(), J::int(emitter_rc)),
                ("emitted".to_string(), J::bool(emitted)),
                (
                    "emitter_refusal_class".to_string(),
                    get_or_null(variant, "refusal_class"),
                ),
                ("emitter_refusal_text".to_string(), get_or_null(variant, "refusal_text")),
                ("answer".to_string(), get_or_null(variant, "answer")),
                ("answer_sha256".to_string(), get_or_null(variant, "answer_sha256")),
                ("answer_bytes".to_string(), get_or_null(variant, "answer_bytes")),
                ("metadata".to_string(), get_or_null(variant, "metadata")),
            ]));
        }
    }
    Ok((data, plan))
}

pub fn load_plan_old_adapted(path: &Path, operators: &[&str]) -> Result<(J, Vec<J>), String> {
    let data = read_json(path)?;
    let mut plan = Vec::new();
    for op in operators {
        let block = data
            .get("operators")
            .and_then(|ops| ops.get(op))
            .ok_or_else(|| format!("generator manifest missing operator {op}"))?;
        let variants = block
            .get("variants")
            .and_then(J::as_arr)
            .ok_or_else(|| format!("operator {op} missing variants"))?;
        for variant in variants {
            let emitter_rc = get_i64(variant, "emitter_rc").unwrap_or(1);
            let emitted = emitter_rc == 0;
            let seed = data
                .get("seeds")
                .and_then(|s| s.get(op))
                .cloned()
                .unwrap_or(J::Null);
            plan.push(J::obj(vec![
                ("operator".to_string(), J::str(*op)),
                ("index".to_string(), get_or_null(variant, "index")),
                ("candidate_index".to_string(), get_or_null(variant, "candidate_index")),
                ("seed".to_string(), seed),
                ("object".to_string(), get_or_null(variant, "object")),
                ("object_sha256".to_string(), get_or_null(variant, "object_sha256")),
                ("object_bytes".to_string(), get_or_null(variant, "object_bytes")),
                ("query".to_string(), get_or_null(variant, "generated_query")),
                (
                    "query_sha256".to_string(),
                    get_or_null(variant, "generated_query_sha256"),
                ),
                (
                    "query_equals_frozen".to_string(),
                    get_or_null(variant, "generated_query_equals_frozen"),
                ),
                (
                    "derived_code_span".to_string(),
                    get_or_null(variant, "derived_code_span"),
                ),
                (
                    "derived_entry_label".to_string(),
                    variant
                        .get("derived_entry_label")
                        .cloned()
                        .unwrap_or_else(|| J::str("0x1")),
                ),
                (
                    "derived_exit_label".to_string(),
                    get_or_null(variant, "derived_exit_label"),
                ),
                (
                    "maychange_added_regs".to_string(),
                    variant
                        .get("maychange_added_regs")
                        .cloned()
                        .unwrap_or_else(|| J::arr(Vec::new())),
                ),
                (
                    "statement_adaptation".to_string(),
                    get_or_null(variant, "statement_adaptation"),
                ),
                ("ret_full_offset".to_string(), get_or_null(variant, "ret_full_offset")),
                (
                    "ret_stripped_offset".to_string(),
                    get_or_null(variant, "ret_stripped_offset"),
                ),
                ("emitter_rc".to_string(), J::int(emitter_rc)),
                ("emitted".to_string(), J::bool(emitted)),
                (
                    "emitter_refusal_class".to_string(),
                    get_or_null(variant, "refusal_class"),
                ),
                ("emitter_refusal_text".to_string(), get_or_null(variant, "refusal_text")),
                ("answer".to_string(), get_or_null(variant, "answer")),
                ("answer_sha256".to_string(), get_or_null(variant, "answer_sha256")),
                ("answer_bytes".to_string(), get_or_null(variant, "answer_bytes")),
                ("metadata".to_string(), get_or_null(variant, "metadata")),
            ]));
        }
    }
    Ok((data, plan))
}

pub fn load_plan_adapted(path: &Path, operators: &[&str]) -> Result<(J, Vec<J>), String> {
    let data = read_json(path)?;
    let mut plan = Vec::new();
    for op in operators {
        let block = data
            .get("operators")
            .and_then(|ops| ops.get(op))
            .ok_or_else(|| format!("generator manifest missing operator {op}"))?;
        let variants = block
            .get("variants")
            .and_then(J::as_arr)
            .ok_or_else(|| format!("operator {op} missing variants"))?;
        for variant in variants {
            let emitter_rc = get_i64(variant, "emitter_rc").unwrap_or(1);
            let emitted = emitter_rc == 0;
            let meta = variant.get("metadata").cloned().unwrap_or(J::Null);
            let meta_obj = if matches!(meta, J::Obj(_)) {
                meta.clone()
            } else {
                J::obj(Vec::<(String, J)>::new())
            };
            let seed = data
                .get("seeds")
                .and_then(|s| s.get(op))
                .cloned()
                .unwrap_or(J::Null);
            let entry_label = variant
                .get("derived_entry_label")
                .cloned()
                .unwrap_or_else(|| J::str("0x1"));
            plan.push(J::obj(vec![
                ("operator".to_string(), J::str(*op)),
                ("index".to_string(), get_or_null(variant, "index")),
                ("candidate_index".to_string(), get_or_null(variant, "candidate_index")),
                ("seed".to_string(), seed),
                ("role_map".to_string(), get_or_null(&meta_obj, "role_map")),
                ("save_slot".to_string(), get_or_null(&meta_obj, "save_slot")),
                ("object".to_string(), get_or_null(variant, "object")),
                ("object_sha256".to_string(), get_or_null(variant, "object_sha256")),
                ("object_bytes".to_string(), get_or_null(variant, "object_bytes")),
                ("query".to_string(), get_or_null(variant, "generated_query")),
                (
                    "query_sha256".to_string(),
                    get_or_null(variant, "generated_query_sha256"),
                ),
                (
                    "query_equals_frozen".to_string(),
                    get_or_null(variant, "generated_query_equals_frozen"),
                ),
                (
                    "derived_code_span".to_string(),
                    get_or_null(variant, "derived_code_span"),
                ),
                ("derived_entry_label".to_string(), entry_label),
                (
                    "derived_exit_label".to_string(),
                    get_or_null(variant, "derived_exit_label"),
                ),
                (
                    "maychange_added_regs".to_string(),
                    variant
                        .get("maychange_added_regs")
                        .cloned()
                        .unwrap_or_else(|| J::arr(Vec::new())),
                ),
                (
                    "statement_adaptation".to_string(),
                    get_or_null(variant, "statement_adaptation"),
                ),
                ("ret_full_offset".to_string(), get_or_null(variant, "ret_full_offset")),
                (
                    "ret_stripped_offset".to_string(),
                    get_or_null(variant, "ret_stripped_offset"),
                ),
                ("emitter_rc".to_string(), J::int(emitter_rc)),
                ("emitted".to_string(), J::bool(emitted)),
                (
                    "emitter_refusal_class".to_string(),
                    get_or_null(variant, "refusal_class"),
                ),
                ("emitter_refusal_text".to_string(), get_or_null(variant, "refusal_text")),
                ("answer".to_string(), get_or_null(variant, "answer")),
                ("answer_sha256".to_string(), get_or_null(variant, "answer_sha256")),
                ("answer_bytes".to_string(), get_or_null(variant, "answer_bytes")),
                ("metadata".to_string(), meta),
            ]));
        }
    }
    Ok((data, plan))
}

pub fn operator_prefix(plan: &[J], operators: &[&str]) -> Vec<J> {
    let mut ordered: Vec<J> = plan.to_vec();
    ordered.sort_by_key(|row| {
        let op = get_str(row, "operator").unwrap_or("");
        let op_index = operators
            .iter()
            .position(|o| *o == op)
            .unwrap_or(usize::MAX);
        (op_index, get_i64(row, "index").unwrap_or(0))
    });
    ordered
}

// ---------------------------------------------------------------------------
// Row parsing and counts
// ---------------------------------------------------------------------------

fn elapsed_round(elapsed: f64) -> f64 {
    py_round(elapsed, 3)
}

fn row_object_bound(parsed: &J, item: &J) -> bool {
    parsed.get("verdict_object_sha256").and_then(J::as_str) == get_str(item, "object_sha256")
        && get_str(item, "object_sha256").is_some()
}

#[allow(clippy::too_many_arguments)]
fn run_one_old(
    repo: &Path,
    item: &J,
    log_dir: &Path,
    workdir: &Path,
    ledger: &Path,
    envs: &[(String, String)],
) -> (J, f64) {
    let op = get_str(item, "operator").unwrap_or("").to_string();
    let idx = get_i64(item, "index").unwrap_or(0);
    let short = abbrev(&op);
    let log_path = log_dir.join(format!("kernel_{short}_{idx:03}.log"));
    if !get_truthy(item, "emitted") {
        let row = J::obj(vec![
            ("kernel_status".to_string(), J::str("not-emitted")),
            (
                "note".to_string(),
                J::str("generator refused the generated-query emission; no answer to check"),
            ),
            ("checked".to_string(), J::bool(false)),
            ("object_bound".to_string(), J::bool(false)),
            ("sealed_rc".to_string(), J::Null),
            ("elapsed_s".to_string(), J::Float(0.0)),
            ("log".to_string(), J::Null),
            ("workdir".to_string(), J::Null),
        ]);
        return (row, 0.0);
    }
    let _ = fs::create_dir_all(workdir);
    let statement = resolve_path(&join_root(repo, get_str(item, "query").unwrap_or("")))
        .to_string_lossy()
        .into_owned();
    let obj = resolve_path(&join_root(repo, get_str(item, "object").unwrap_or("")))
        .to_string_lossy()
        .into_owned();
    let answer = resolve_path(&join_root(repo, get_str(item, "answer").unwrap_or("")))
        .to_string_lossy()
        .into_owned();
    let command = vec![
        "tools/cap.sh".to_string(),
        "--timeout".to_string(),
        TIMEOUT.to_string(),
        CAP.to_string(),
        "--".to_string(),
        "tools/sealed_capture.sh".to_string(),
        "--task".to_string(),
        TASK.to_string(),
        "--arch".to_string(),
        ARCH.to_string(),
        "--statement".to_string(),
        statement,
        "--library-dir".to_string(),
        LIBRARY.to_string(),
        "--object".to_string(),
        obj,
        "--answer".to_string(),
        answer,
        "--exec-ctor".to_string(),
        "X86_MK_CORE_EXEC_RULE".to_string(),
        "--cap".to_string(),
        CAP.to_string(),
        "--timeout".to_string(),
        TIMEOUT.to_string(),
        "--workdir".to_string(),
        resolve_path(workdir).to_string_lossy().into_owned(),
    ];
    let started = Instant::now();
    let mut cmd = Command::new(&command[0]);
    cmd.args(&command[1..]).current_dir(repo);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let output = match cmd.output() {
        Ok(o) => o,
        Err(error) => {
            let row = J::obj(vec![
                ("kernel_status".to_string(), J::str("no-verdict")),
                ("note".to_string(), J::str(format!("{error}"))),
                ("checked".to_string(), J::bool(false)),
                ("object_bound".to_string(), J::bool(false)),
                ("sealed_rc".to_string(), J::Null),
                ("elapsed_s".to_string(), J::Float(0.0)),
                ("log".to_string(), J::Null),
                ("workdir".to_string(), J::Null),
            ]);
            return (row, 0.0);
        }
    };
    let elapsed = started.elapsed().as_secs_f64();
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::write(&log_path, combined.as_bytes());
    let mut parsed_members = match parse_output_cmadd(&combined) {
        J::Obj(m) => m,
        _ => Vec::new(),
    };
    let rc = output.status.code().unwrap_or(-1);
    parsed_members.push(("sealed_rc".into(), J::int(rc as i64)));
    parsed_members.push(("elapsed_s".into(), J::Float(elapsed_round(elapsed))));
    parsed_members.push(("log".into(), J::str(rel(repo, &log_path))));
    parsed_members.push(("workdir".into(), J::str(rel(repo, workdir))));
    parsed_members.push((
        "command".into(),
        J::Arr(command.iter().map(|s| J::str(s.clone())).collect()),
    ));
    let parsed = J::Obj(parsed_members);
    let object_bound = row_object_bound(&parsed, item);
    let verdict_line_present = !matches!(parsed.get("verdict_line"), None | Some(J::Null));
    let status_value = match parsed.get("status") {
        Some(J::Str(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    let tactic_exception = get_truthy(&parsed, "tactic_exception");
    let residual_marker = get_truthy(&parsed, "residual_marker");
    let closed = get_truthy(&parsed, "closed");
    let kernel_status = if verdict_line_present {
        status_value.unwrap_or_else(|| "verdict-no-status".to_string())
    } else if combined.contains("cap.sh: TIMEOUT") || rc == 124 {
        "capped".to_string()
    } else if tactic_exception {
        "tactic-failed".to_string()
    } else if combined.contains("COMPILE FAILED") {
        "compile-failed".to_string()
    } else if combined.contains("LINK FAILED") {
        "link-failed".to_string()
    } else if residual_marker && !closed {
        "residual-goals".to_string()
    } else {
        "no-verdict".to_string()
    };
    let hyp_ok = get_str(&parsed, "hyp") == Some("0");
    let frees_ok = get_str(&parsed, "frees") == Some("0");
    let mask_ok = get_str(&parsed, "axiom_mask") == Some("1,2,3");
    let checked = kernel_status == "checked" && hyp_ok && frees_ok && mask_ok && object_bound;
    let mut members = match parsed {
        J::Obj(m) => m,
        _ => Vec::new(),
    };
    members.push(("object_bound".into(), J::bool(object_bound)));
    members.push(("kernel_status".into(), J::str(kernel_status)));
    members.push(("checked".into(), J::bool(checked)));
    let _ = ledger;
    (J::obj(members), elapsed)
}

fn run_one_new(
    repo: &Path,
    item: &J,
    log_dir: &Path,
    out_root: &Path,
    ledger: &Path,
    memory: &J,
) -> (J, f64) {
    let op = get_str(item, "operator").unwrap_or("").to_string();
    let idx = get_i64(item, "index").unwrap_or(0);
    let short = abbrev(&op);
    let log_path = log_dir.join(format!("kernel_{short}_{idx:03}.log"));
    let workdir = out_root.join(format!("sealed_{short}_{idx:03}"));
    let mut base_members: Vec<(String, J)> = vec![
        ("operator".to_string(), J::str(&op)),
        ("index".to_string(), J::int(idx)),
        ("candidate_index".to_string(), get_or_null(item, "candidate_index")),
        ("seed".to_string(), get_or_null(item, "seed")),
        ("role_map".to_string(), get_or_null(item, "role_map")),
        ("save_slot".to_string(), get_or_null(item, "save_slot")),
        ("object".to_string(), get_or_null(item, "object")),
        ("object_sha256".to_string(), get_or_null(item, "object_sha256")),
        ("object_bytes".to_string(), get_or_null(item, "object_bytes")),
        ("query".to_string(), get_or_null(item, "query")),
        ("query_sha256".to_string(), get_or_null(item, "query_sha256")),
        ("answer".to_string(), get_or_null(item, "answer")),
        ("answer_sha256".to_string(), get_or_null(item, "answer_sha256")),
        ("answer_bytes".to_string(), get_or_null(item, "answer_bytes")),
        ("emitted".to_string(), J::bool(get_truthy(item, "emitted"))),
        (
            "statement_adaptation".to_string(),
            get_or_null(item, "statement_adaptation"),
        ),
        ("memory_before".to_string(), memory.clone()),
    ];
    if !get_truthy(item, "emitted") {
        base_members.extend(vec![
            ("kernel_status".to_string(), J::str("not-emitted")),
            (
                "note".to_string(),
                J::str("generator refused the generated-query emission; no answer to check"),
            ),
            ("checked".to_string(), J::bool(false)),
            ("object_bound".to_string(), J::bool(false)),
            ("sealed_rc".to_string(), J::Null),
            ("elapsed_s".to_string(), J::Float(0.0)),
            ("log".to_string(), J::Null),
            ("workdir".to_string(), J::Null),
        ]);
        return (J::obj(base_members), 0.0);
    }
    let _ = fs::create_dir_all(&workdir);
    let statement = resolve_path(&join_root(repo, get_str(item, "query").unwrap_or("")))
        .to_string_lossy()
        .into_owned();
    let obj = resolve_path(&join_root(repo, get_str(item, "object").unwrap_or("")))
        .to_string_lossy()
        .into_owned();
    let answer = resolve_path(&join_root(repo, get_str(item, "answer").unwrap_or("")))
        .to_string_lossy()
        .into_owned();
    let command = vec![
        "tools/cap.sh".to_string(),
        "--timeout".to_string(),
        TIMEOUT.to_string(),
        CAP.to_string(),
        "--".to_string(),
        "tools/sealed_capture.sh".to_string(),
        "--task".to_string(),
        TASK.to_string(),
        "--arch".to_string(),
        ARCH.to_string(),
        "--statement".to_string(),
        statement,
        "--library-dir".to_string(),
        LIBRARY.to_string(),
        "--object".to_string(),
        obj,
        "--answer".to_string(),
        answer,
        "--exec-ctor".to_string(),
        "X86_MK_CORE_EXEC_RULE".to_string(),
        "--cap".to_string(),
        CAP.to_string(),
        "--timeout".to_string(),
        TIMEOUT.to_string(),
        "--workdir".to_string(),
        resolve_path(&workdir).to_string_lossy().into_owned(),
    ];
    let started = Instant::now();
    let output = Command::new(&command[0])
        .args(&command[1..])
        .current_dir(repo)
        .env("TEKMERION_CAP_LEDGER".to_string(), resolve_path(ledger))
        .output();
    let elapsed = started.elapsed().as_secs_f64();
    let output = match output {
        Ok(o) => o,
        Err(error) => {
            base_members.extend(vec![
                ("kernel_status".to_string(), J::str("no-verdict")),
                ("note".to_string(), J::str(format!("{error}"))),
                ("checked".to_string(), J::bool(false)),
                ("object_bound".to_string(), J::bool(false)),
                ("sealed_rc".to_string(), J::Null),
                ("elapsed_s".to_string(), J::Float(0.0)),
                ("log".to_string(), J::Null),
                ("workdir".to_string(), J::Null),
            ]);
            return (J::obj(base_members), 0.0);
        }
    };
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::create_dir_all(log_dir);
    let _ = fs::write(&log_path, combined.as_bytes());
    let mut parsed = parse_output_cmadd(&combined);
    let rc = output.status.code().unwrap_or(-1);
    parsed.insert("sealed_rc", J::int(rc as i64));
    parsed.insert("elapsed_s", J::Float(elapsed_round(elapsed)));
    parsed.insert("log", J::str(rel(repo, &log_path)));
    parsed.insert("workdir", J::str(rel(repo, &workdir)));
    parsed.insert(
        "command",
        J::Arr(command.iter().map(|s| J::str(s.clone())).collect()),
    );
    let object_bound = row_object_bound(&parsed, item);
    parsed.insert("object_bound", J::bool(object_bound));
    let verdict_line_present = !matches!(parsed.get("verdict_line"), None | Some(J::Null));
    let status_value = match parsed.get("status") {
        Some(J::Str(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    let tactic_exception = get_truthy(&parsed, "tactic_exception");
    let residual_marker = get_truthy(&parsed, "residual_marker");
    let closed = get_truthy(&parsed, "closed");
    let kernel_status = if verdict_line_present {
        status_value.unwrap_or_else(|| "verdict-no-status".to_string())
    } else if combined.contains("cap.sh: TIMEOUT") || rc == 124 {
        "capped".to_string()
    } else if tactic_exception {
        "tactic-failed".to_string()
    } else if combined.contains("COMPILE FAILED") {
        "compile-failed".to_string()
    } else if combined.contains("LINK FAILED") {
        "link-failed".to_string()
    } else if residual_marker && !closed {
        "residual-goals".to_string()
    } else {
        "no-verdict".to_string()
    };
    let hyp_ok = get_str(&parsed, "hyp") == Some("0");
    let frees_ok = get_str(&parsed, "frees") == Some("0");
    let mask_ok = get_str(&parsed, "axiom_mask") == Some("1,2,3");
    let checked = kernel_status == "checked" && hyp_ok && frees_ok && mask_ok && object_bound;
    parsed.insert("kernel_status", J::str(kernel_status));
    parsed.insert("checked", J::bool(checked));
    if let J::Obj(mut parsed_members) = parsed {
        // Python base.update(parsed) preserves base insertion order for existing
        // keys and appends new parsed keys.
        for (k, v) in parsed_members.drain(..) {
            if let Some((_, existing)) = base_members.iter_mut().find(|(ek, _)| *ek == k) {
                *existing = v;
            } else {
                base_members.push((k, v));
            }
        }
    }
    (J::obj(base_members), elapsed)
}

fn empty_counts() -> Vec<(String, i64)> {
    [
        "total",
        "emitted",
        "not_emitted",
        "kernel_checked",
        "kernel_not_checked",
        "tactic_failed",
        "residual_goals",
        "capped",
        "no_verdict",
        "compile_or_link_failed",
        "not_run",
    ]
    .iter()
    .map(|k| ((*k).to_string(), 0i64))
    .collect()
}

fn count_get(counts: &[(String, i64)], key: &str) -> i64 {
    counts
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| *v)
        .unwrap_or(0)
}

fn count_set(counts: &mut Vec<(String, i64)>, key: &str, value: i64) {
    if let Some((_, v)) = counts.iter_mut().find(|(k, _)| k == key) {
        *v = value;
    }
}

fn count_inc(counts: &mut Vec<(String, i64)>, key: &str) {
    if let Some((_, v)) = counts.iter_mut().find(|(k, _)| k == key) {
        *v += 1;
    }
}

fn classify_count(entry: &J, counts: &mut Vec<(String, i64)>) {
    count_inc(counts, "total");
    let status = get_str(entry, "kernel_status").unwrap_or("");
    if status == "not-emitted" {
        count_inc(counts, "not_emitted");
        return;
    }
    if status == "not-run" {
        count_inc(counts, "not_run");
        return;
    }
    if get_truthy(entry, "checked") {
        count_inc(counts, "kernel_checked");
        return;
    }
    count_inc(counts, "kernel_not_checked");
    match status {
        "tactic-failed" => count_inc(counts, "tactic_failed"),
        "residual-goals" => count_inc(counts, "residual_goals"),
        "capped" => count_inc(counts, "capped"),
        "compile-failed" | "link-failed" => count_inc(counts, "compile_or_link_failed"),
        _ => count_inc(counts, "no_verdict"),
    }
}

fn counts_json(counts: &[(String, i64)]) -> J {
    J::obj(
        counts
            .iter()
            .map(|(k, v)| (k.clone(), J::int(*v)))
            .collect::<Vec<_>>(),
    )
}

fn rate_table(counts: &[(String, i64)]) -> J {
    let total = count_get(counts, "total");
    let emitted = count_get(counts, "emitted");
    let checked = count_get(counts, "kernel_checked");
    let pct = |value: f64, denom: i64| -> f64 {
        if denom != 0 {
            py_round(100.0 * value / denom as f64, 2)
        } else {
            0.0
        }
    };
    J::obj(vec![
        ("emitted_over_total".to_string(), J::str(format!("{emitted}/{total}"))),
        ("emitted_percent".to_string(), J::Float(pct(emitted as f64, total))),
        (
            "kernel_checked_over_total".to_string(),
            J::str(format!("{checked}/{total}")),
        ),
        (
            "kernel_checked_over_total_percent".to_string(),
            J::Float(pct(checked as f64, total)),
        ),
        (
            "kernel_checked_over_emitted".to_string(),
            J::str(if emitted != 0 {
                format!("{checked}/{emitted}")
            } else {
                "0/0".to_string()
            }),
        ),
        (
            "kernel_checked_over_emitted_percent".to_string(),
            J::Float(pct(checked as f64, emitted)),
        ),
    ])
}

fn normalisation_groups_json(
    operators: &[&str],
    answer_groups: &[(String, Vec<(String, Vec<i64>)>)],
) -> J {
    J::obj(
        operators
            .iter()
            .map(|op| {
                let groups = answer_groups
                    .iter()
                    .find(|(name, _)| name == op)
                    .map(|(_, groups)| groups.clone())
                    .unwrap_or_default();
                let mut sorted = groups.clone();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                let mut group_members: Vec<(String, J)> = Vec::new();
                for (sha, indices) in &sorted {
                    group_members.push((
                        sha.clone(),
                        J::obj(vec![
                            (
                                "indices".to_string(),
                                J::Arr(indices.iter().map(|i| J::int(*i)).collect()),
                            ),
                            ("size".to_string(), J::int(indices.len() as i64)),
                        ]),
                    ));
                }
                (
                    (*op).to_string(),
                    J::obj(vec![
                        ("distinct_answer_hashes".to_string(), J::int(groups.len() as i64)),
                        ("groups".to_string(), J::obj(group_members)),
                    ]),
                )
            })
            .collect::<Vec<_>>(),
    )
}

pub fn freeze_variants(ordered: &[J]) -> J {
    let keys = [
        "operator",
        "index",
        "candidate_index",
        "seed",
        "role_map",
        "save_slot",
        "object",
        "object_sha256",
        "object_bytes",
        "query",
        "query_sha256",
        "answer",
        "answer_sha256",
        "answer_bytes",
        "emitted",
        "statement_adaptation",
    ];
    J::Arr(
        ordered
            .iter()
            .map(|item| {
                J::obj(
                    keys.iter()
                        .map(|key| ((*key).to_string(), get_or_null(item, key)))
                        .collect::<Vec<_>>(),
                )
            })
            .collect(),
    )
}

pub fn verify_baseline_704(root: &Path, data: &J) -> Result<J, String> {
    verify_baseline(root, data)
}

fn verify_baseline(root: &Path, data: &J) -> Result<J, String> {
    let baseline = data.get("baseline_original").cloned().unwrap_or(J::Null);
    let answer_rel = get_str(&baseline, "answer").unwrap_or("");
    let answer = if answer_rel.is_empty() {
        root.to_path_buf()
    } else {
        join_root(root, answer_rel)
    };
    let exists = answer.is_file();
    let live_sha = if exists {
        Some(sha256_file(&answer)?)
    } else {
        None
    };
    let live_bytes = if exists {
        Some(fs::metadata(&answer).map(|m| m.len() as i64).unwrap_or(0))
    } else {
        None
    };
    let ok = live_sha.as_deref() == Some(gen::EXPECTED_BASELINE_ANSWER_SHA256)
        && live_bytes == Some(gen::EXPECTED_BASELINE_ANSWER_BYTES as i64)
        && get_str(&baseline, "answer_sha256") == Some(gen::EXPECTED_BASELINE_ANSWER_SHA256)
        && get_i64(&baseline, "answer_bytes") == Some(gen::EXPECTED_BASELINE_ANSWER_BYTES as i64);
    Ok(J::obj(vec![
        ("path".to_string(), J::str(answer_rel)),
        ("sha256".to_string(), live_sha.map(J::str).unwrap_or(J::Null)),
        ("bytes".to_string(), live_bytes.map(J::int).unwrap_or(J::Null)),
        (
            "expected_sha256".to_string(),
            J::str(gen::EXPECTED_BASELINE_ANSWER_SHA256),
        ),
        (
            "expected_bytes".to_string(),
            J::int(gen::EXPECTED_BASELINE_ANSWER_BYTES as i64),
        ),
        ("match".to_string(), J::bool(ok)),
    ]))
}

fn memory_check(root: &Path, mem_guard_path: &Path) -> J {
    let guard = Command::new(mem_guard_path)
        .arg("--cap")
        .arg(CAP)
        .current_dir(root)
        .output();
    let free = Command::new("free").arg("-g").current_dir(root).output();
    let (rc, guard_text) = match guard {
        Ok(o) => (
            o.status.code().unwrap_or(-1) as i64,
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
            .trim()
            .to_string(),
        ),
        Err(error) => (-1, format!("{error}")),
    };
    let free_text = match free {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    };
    let allow = rc == 0 && guard_text.contains("verdict=allow");
    J::obj(vec![
        ("mem_guard_rc".to_string(), J::int(rc)),
        ("mem_guard".to_string(), J::str(guard_text)),
        ("free_g".to_string(), J::str(free_text)),
        ("allow".to_string(), J::bool(allow)),
    ])
}

fn py_opt_j(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(v) => v.py_str(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn write_manifest_old(
    config: &WidenedSweepConfig,
    root: &Path,
    path: &Path,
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
    let mut by_key: BTreeMap<(String, i64), J> = BTreeMap::new();
    for row in rows {
        by_key.insert(
            (
                get_str(row, "operator").unwrap_or("").to_string(),
                get_i64(row, "index").unwrap_or(0),
            ),
            row.clone(),
        );
    }
    let mut entries = Vec::new();
    let mut counts: Vec<(String, Vec<(String, i64)>)> = config
        .operators
        .iter()
        .map(|op| ((*op).to_string(), empty_counts()))
        .collect();
    let mut overall = empty_counts();
    let mut admission_counts: Vec<(String, i64)> = Vec::new();
    let mut answer_groups: Vec<(String, Vec<(String, Vec<i64>)>)> = config
        .operators
        .iter()
        .map(|op| ((*op).to_string(), Vec::new()))
        .collect();
    for item in plan {
        let op = get_str(item, "operator").unwrap_or("").to_string();
        let idx = get_i64(item, "index").unwrap_or(0);
        let row = by_key
            .get(&(op.clone(), idx))
            .cloned()
            .unwrap_or(J::obj(Vec::<(String, J)>::new()));
        let status = get_str(&row, "kernel_status")
            .unwrap_or("not-run")
            .to_string();
        let mut members: Vec<(String, J)> = vec![
            ("operator".to_string(), J::str(&op)),
            ("index".to_string(), J::int(idx)),
            ("candidate_index".to_string(), get_or_null(item, "candidate_index")),
            ("seed".to_string(), get_or_null(item, "seed")),
            ("object".to_string(), get_or_null(item, "object")),
            ("object_sha256".to_string(), get_or_null(item, "object_sha256")),
            ("object_bytes".to_string(), get_or_null(item, "object_bytes")),
            ("query".to_string(), get_or_null(item, "query")),
            ("query_sha256".to_string(), get_or_null(item, "query_sha256")),
            (
                "query_equals_frozen".to_string(),
                get_or_null(item, "query_equals_frozen"),
            ),
            ("ret_full_offset".to_string(), get_or_null(item, "ret_full_offset")),
            (
                "ret_stripped_offset".to_string(),
                get_or_null(item, "ret_stripped_offset"),
            ),
            ("derived_code_span".to_string(), get_or_null(item, "derived_code_span")),
        ];
        if config.adaptation_fields {
            members.push((
                "derived_entry_label".to_string(),
                item.get("derived_entry_label")
                    .cloned()
                    .unwrap_or_else(|| J::str("0x1")),
            ));
        }
        members.push((
            "derived_exit_label".to_string(),
            get_or_null(item, "derived_exit_label"),
        ));
        if config.adaptation_fields {
            members.push((
                "maychange_added_regs".to_string(),
                item.get("maychange_added_regs")
                    .cloned()
                    .unwrap_or_else(|| J::arr(Vec::new())),
            ));
            members.push((
                "statement_adaptation".to_string(),
                get_or_null(item, "statement_adaptation"),
            ));
        }
        members.extend(vec![
            ("emitter_rc".to_string(), get_or_null(item, "emitter_rc")),
            ("emitted".to_string(), get_or_null(item, "emitted")),
            (
                "emitter_refusal_class".to_string(),
                get_or_null(item, "emitter_refusal_class"),
            ),
            (
                "emitter_refusal_text".to_string(),
                get_or_null(item, "emitter_refusal_text"),
            ),
            ("answer".to_string(), get_or_null(item, "answer")),
            ("answer_sha256".to_string(), get_or_null(item, "answer_sha256")),
            ("answer_bytes".to_string(), get_or_null(item, "answer_bytes")),
            ("kernel_status".to_string(), J::str(&status)),
            ("verdict_line".to_string(), get_or_null(&row, "verdict_line")),
            ("status".to_string(), get_or_null(&row, "status")),
            ("hyp".to_string(), get_or_null(&row, "hyp")),
            ("frees".to_string(), get_or_null(&row, "frees")),
            ("axiom_mask".to_string(), get_or_null(&row, "axiom_mask")),
            ("axiom_mask_ok".to_string(), get_or_null(&row, "axiom_mask_ok")),
            ("conclusion_sha256".to_string(), get_or_null(&row, "conclusion_sha256")),
            (
                "verdict_object_sha256".to_string(),
                get_or_null(&row, "verdict_object_sha256"),
            ),
            (
                "object_bound".to_string(),
                row.get("object_bound").cloned().unwrap_or(J::bool(false)),
            ),
            (
                "checked".to_string(),
                row.get("checked").cloned().unwrap_or(J::bool(false)),
            ),
            ("admission_class".to_string(), get_or_null(&row, "admission_class")),
            ("rejection_line".to_string(), get_or_null(&row, "rejection_line")),
            ("closed".to_string(), get_or_null(&row, "closed")),
            ("residual_marker".to_string(), get_or_null(&row, "residual_marker")),
            ("tactic_exception".to_string(), get_or_null(&row, "tactic_exception")),
            ("sealed_rc".to_string(), get_or_null(&row, "sealed_rc")),
            ("kernel_rc".to_string(), get_or_null(&row, "kernel_rc")),
            ("kernel_cap_line".to_string(), get_or_null(&row, "kernel_cap_line")),
            ("outer_cap_line".to_string(), get_or_null(&row, "outer_cap_line")),
            ("cap_lines".to_string(), get_or_null(&row, "cap_lines")),
            ("elapsed_s".to_string(), get_or_null(&row, "elapsed_s")),
            ("log".to_string(), get_or_null(&row, "log")),
            (
                "transcript_sha256".to_string(),
                match get_str(&row, "log") {
                    Some(log_rel) if !log_rel.is_empty() => {
                        J::str(sha256_file(&join_root(root, log_rel))?)
                    }
                    _ => J::Null,
                },
            ),
            ("workdir".to_string(), get_or_null(&row, "workdir")),
            ("note".to_string(), get_or_null(&row, "note")),
        ]);
        if status == "not-run" {
            if let Some((_, v)) = members.iter_mut().find(|(k, _)| k == "note") {
                *v = J::str(stop);
            }
        }
        let mut entry = J::obj(members);
        let op_idx = counts.iter().position(|(name, _)| *name == op).unwrap_or(0);
        classify_count(&entry, &mut counts[op_idx].1);
        classify_count(&entry, &mut overall);
        if get_truthy(&entry, "emitted") {
            count_inc(&mut counts[op_idx].1, "emitted");
            count_inc(&mut overall, "emitted");
            if let Some(sha) = get_str(&entry, "answer_sha256") {
                if !sha.is_empty() {
                    let groups = &mut answer_groups
                        .iter_mut()
                        .find(|(name, _)| *name == op)
                        .unwrap()
                        .1;
                    if let Some((_, indices)) = groups.iter_mut().find(|(k, _)| k == sha) {
                        indices.push(idx);
                    } else {
                        groups.push((sha.to_string(), vec![idx]));
                    }
                }
            }
        }
        if let Some(cls) = get_str(&entry, "admission_class") {
            if !cls.is_empty() {
                if let Some((_, count)) = admission_counts.iter_mut().find(|(k, _)| k == cls) {
                    *count += 1;
                } else {
                    admission_counts.push((cls.to_string(), 1));
                }
            }
        }
        let _ = &mut entry;
        entries.push(entry);
    }
    let mut pass_rates: Vec<(String, J)> = Vec::new();
    for (op, counts_op) in &counts {
        pass_rates.push((op.clone(), rate_table(counts_op)));
    }
    pass_rates.push(("overall".to_string(), rate_table(&overall)));
    let counts_obj = J::obj(
        counts
            .iter()
            .map(|(op, c)| (op.clone(), counts_json(c)))
            .collect::<Vec<_>>(),
    );
    let mut manifest_members: Vec<(String, J)> = vec![
        ("manifest".to_string(), J::str(rel(root, path))),
        (
            "experiment".to_string(),
            generator_data.get("experiment").cloned().unwrap_or(J::Null),
        ),
        (
            "source_generator_manifest".to_string(),
            J::str(rel(root, generator_manifest)),
        ),
        (
            "source_generator_manifest_sha256".to_string(),
            J::str(sha256_file(generator_manifest)?),
        ),
        (
            "seeds".to_string(),
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        (
            "operators_order".to_string(),
            J::Arr(config.operators.iter().map(|s| J::str(*s)).collect()),
        ),
        ("freeze_before".to_string(), freeze_before.to_json()),
        ("freeze_after".to_string(), freeze_after.to_json()),
        ("freeze_unchanged".to_string(), J::bool(freeze_unchanged)),
        ("ledger".to_string(), ledger_info),
        ("stop".to_string(), J::str(stop)),
        ("counts".to_string(), counts_obj),
        ("overall_counts".to_string(), counts_json(&overall)),
        ("pass_rates".to_string(), J::obj(pass_rates)),
        (
            "admission_class_counts".to_string(),
            J::obj(
                admission_counts
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "normalisation_groups".to_string(),
            normalisation_groups_json(config.operators, &answer_groups),
        ),
        ("variants".to_string(), J::Arr(entries)),
    ];
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let manifest = J::obj(std::mem::take(&mut manifest_members));
    fs::write(
        path,
        format!("{}\n", manifest.dumps_pretty(2, false, true)).as_bytes(),
    )
    .map_err(|e| format!("{e}"))?;
    Ok(manifest)
}

#[allow(clippy::too_many_arguments)]
pub fn write_manifest_new(
    config: &WidenedSweepConfig,
    root: &Path,
    path: &Path,
    generator_manifest: &Path,
    generator_data: &J,
    plan: &[J],
    rows: &[J],
    stop: &str,
    freeze_before: &FreezeRecord,
    freeze_after: &FreezeRecord,
    freeze_unchanged: bool,
    ledger_info: J,
    sweep_freeze_path: &Path,
) -> Result<J, String> {
    let mut by_key: BTreeMap<(String, i64), J> = BTreeMap::new();
    for row in rows {
        by_key.insert(
            (
                get_str(row, "operator").unwrap_or("").to_string(),
                get_i64(row, "index").unwrap_or(0),
            ),
            row.clone(),
        );
    }
    let mut entries = Vec::new();
    let mut counts: Vec<(String, Vec<(String, i64)>)> = config
        .operators
        .iter()
        .map(|op| ((*op).to_string(), empty_counts()))
        .collect();
    let mut overall = empty_counts();
    let mut admission_counts: Vec<(String, i64)> = Vec::new();
    let mut answer_groups: Vec<(String, Vec<(String, Vec<i64>)>)> = config
        .operators
        .iter()
        .map(|op| ((*op).to_string(), Vec::new()))
        .collect();
    for item in plan {
        let op = get_str(item, "operator").unwrap_or("").to_string();
        let idx = get_i64(item, "index").unwrap_or(0);
        let row = by_key
            .get(&(op.clone(), idx))
            .cloned()
            .unwrap_or(J::obj(Vec::<(String, J)>::new()));
        let status = get_str(&row, "kernel_status")
            .unwrap_or("not-run")
            .to_string();
        let mut members: Vec<(String, J)> = vec![
            ("operator".to_string(), J::str(&op)),
            ("index".to_string(), J::int(idx)),
            ("candidate_index".to_string(), get_or_null(item, "candidate_index")),
            ("seed".to_string(), get_or_null(item, "seed")),
            ("role_map".to_string(), get_or_null(item, "role_map")),
            ("save_slot".to_string(), get_or_null(item, "save_slot")),
            ("object".to_string(), get_or_null(item, "object")),
            ("object_sha256".to_string(), get_or_null(item, "object_sha256")),
            ("object_bytes".to_string(), get_or_null(item, "object_bytes")),
            ("query".to_string(), get_or_null(item, "query")),
            ("query_sha256".to_string(), get_or_null(item, "query_sha256")),
            (
                "query_equals_frozen".to_string(),
                get_or_null(item, "query_equals_frozen"),
            ),
            ("ret_full_offset".to_string(), get_or_null(item, "ret_full_offset")),
            (
                "ret_stripped_offset".to_string(),
                get_or_null(item, "ret_stripped_offset"),
            ),
            ("derived_code_span".to_string(), get_or_null(item, "derived_code_span")),
            (
                "derived_entry_label".to_string(),
                item.get("derived_entry_label")
                    .cloned()
                    .unwrap_or_else(|| J::str("0x1")),
            ),
            (
                "derived_exit_label".to_string(),
                get_or_null(item, "derived_exit_label"),
            ),
            (
                "maychange_added_regs".to_string(),
                item.get("maychange_added_regs")
                    .cloned()
                    .unwrap_or_else(|| J::arr(Vec::new())),
            ),
            (
                "statement_adaptation".to_string(),
                get_or_null(item, "statement_adaptation"),
            ),
            ("emitter_rc".to_string(), get_or_null(item, "emitter_rc")),
            ("emitted".to_string(), get_or_null(item, "emitted")),
            (
                "emitter_refusal_class".to_string(),
                get_or_null(item, "emitter_refusal_class"),
            ),
            (
                "emitter_refusal_text".to_string(),
                get_or_null(item, "emitter_refusal_text"),
            ),
            ("answer".to_string(), get_or_null(item, "answer")),
            ("answer_sha256".to_string(), get_or_null(item, "answer_sha256")),
            ("answer_bytes".to_string(), get_or_null(item, "answer_bytes")),
            ("kernel_status".to_string(), J::str(&status)),
            ("verdict_line".to_string(), get_or_null(&row, "verdict_line")),
            ("status".to_string(), get_or_null(&row, "status")),
            ("hyp".to_string(), get_or_null(&row, "hyp")),
            ("frees".to_string(), get_or_null(&row, "frees")),
            ("axiom_mask".to_string(), get_or_null(&row, "axiom_mask")),
            ("axiom_mask_ok".to_string(), get_or_null(&row, "axiom_mask_ok")),
            ("conclusion_sha256".to_string(), get_or_null(&row, "conclusion_sha256")),
            (
                "verdict_object_sha256".to_string(),
                get_or_null(&row, "verdict_object_sha256"),
            ),
            (
                "object_bound".to_string(),
                row.get("object_bound").cloned().unwrap_or(J::bool(false)),
            ),
            (
                "checked".to_string(),
                row.get("checked").cloned().unwrap_or(J::bool(false)),
            ),
            ("admission_class".to_string(), get_or_null(&row, "admission_class")),
            ("rejection_line".to_string(), get_or_null(&row, "rejection_line")),
            ("closed".to_string(), get_or_null(&row, "closed")),
            ("residual_marker".to_string(), get_or_null(&row, "residual_marker")),
            ("tactic_exception".to_string(), get_or_null(&row, "tactic_exception")),
            ("sealed_rc".to_string(), get_or_null(&row, "sealed_rc")),
            ("kernel_rc".to_string(), get_or_null(&row, "kernel_rc")),
            ("kernel_cap_line".to_string(), get_or_null(&row, "kernel_cap_line")),
            ("outer_cap_line".to_string(), get_or_null(&row, "outer_cap_line")),
            ("cap_lines".to_string(), get_or_null(&row, "cap_lines")),
            ("elapsed_s".to_string(), get_or_null(&row, "elapsed_s")),
            ("log".to_string(), get_or_null(&row, "log")),
            (
                "transcript_sha256".to_string(),
                match get_str(&row, "log") {
                    Some(log_rel) if !log_rel.is_empty() => {
                        J::str(sha256_file(&join_root(root, log_rel))?)
                    }
                    _ => J::Null,
                },
            ),
            ("workdir".to_string(), get_or_null(&row, "workdir")),
            ("memory_before".to_string(), get_or_null(&row, "memory_before")),
            ("note".to_string(), get_or_null(&row, "note")),
        ];
        if status == "not-run" {
            if let Some((_, v)) = members.iter_mut().find(|(k, _)| k == "note") {
                *v = J::str(stop);
            }
        }
        let entry = J::obj(members);
        let op_idx = counts.iter().position(|(name, _)| *name == op).unwrap_or(0);
        classify_count(&entry, &mut counts[op_idx].1);
        classify_count(&entry, &mut overall);
        if get_truthy(&entry, "emitted") {
            count_inc(&mut counts[op_idx].1, "emitted");
            count_inc(&mut overall, "emitted");
            if let Some(sha) = get_str(&entry, "answer_sha256") {
                if !sha.is_empty() {
                    let groups = &mut answer_groups
                        .iter_mut()
                        .find(|(name, _)| *name == op)
                        .unwrap()
                        .1;
                    if let Some((_, indices)) = groups.iter_mut().find(|(k, _)| k == sha) {
                        indices.push(idx);
                    } else {
                        groups.push((sha.to_string(), vec![idx]));
                    }
                }
            }
        }
        if let Some(cls) = get_str(&entry, "admission_class") {
            if !cls.is_empty() {
                if let Some((_, count)) = admission_counts.iter_mut().find(|(k, _)| k == cls) {
                    *count += 1;
                } else {
                    admission_counts.push((cls.to_string(), 1));
                }
            }
        }
        entries.push(entry);
    }
    let mut pass_rates: Vec<(String, J)> = Vec::new();
    for (op, counts_op) in &counts {
        pass_rates.push((op.clone(), rate_table(counts_op)));
    }
    pass_rates.push(("overall".to_string(), rate_table(&overall)));
    let counts_obj = J::obj(
        counts
            .iter()
            .map(|(op, c)| (op.clone(), counts_json(c)))
            .collect::<Vec<_>>(),
    );
    let manifest = J::obj(vec![
        ("manifest".to_string(), J::str(rel(root, path))),
        (
            "experiment".to_string(),
            generator_data.get("experiment").cloned().unwrap_or(J::Null),
        ),
        (
            "source_generator_manifest".to_string(),
            J::str(rel(root, generator_manifest)),
        ),
        (
            "source_generator_manifest_sha256".to_string(),
            J::str(sha256_file(generator_manifest)?),
        ),
        ("sweep_freeze".to_string(), J::str(rel(root, sweep_freeze_path))),
        (
            "sweep_freeze_sha256".to_string(),
            J::str(sha256_file(sweep_freeze_path)?),
        ),
        (
            "seeds".to_string(),
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        (
            "operators_order".to_string(),
            J::Arr(config.operators.iter().map(|s| J::str(*s)).collect()),
        ),
        ("freeze_before".to_string(), freeze_before.to_json()),
        ("freeze_after".to_string(), freeze_after.to_json()),
        ("freeze_unchanged".to_string(), J::bool(freeze_unchanged)),
        ("ledger".to_string(), ledger_info),
        ("stop".to_string(), J::str(stop)),
        ("counts".to_string(), counts_obj),
        ("overall_counts".to_string(), counts_json(&overall)),
        ("pass_rates".to_string(), J::obj(pass_rates)),
        (
            "admission_class_counts".to_string(),
            J::obj(
                admission_counts
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "normalisation_groups".to_string(),
            normalisation_groups_json(config.operators, &answer_groups),
        ),
        ("variants".to_string(), J::Arr(entries)),
    ]);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(
        path,
        format!("{}\n", manifest.dumps_pretty(2, false, true)).as_bytes(),
    )
    .map_err(|e| format!("{e}"))?;
    Ok(manifest)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

struct SweepArgs {
    generator_manifest: String,
    results: String,
    write_manifest: String,
    max: i64,
    help: bool,
}

fn parse_args(config: &WidenedSweepConfig, argv: &[String]) -> Result<SweepArgs, String> {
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
            "--max" => {
                let value = take(&mut i)?;
                args.max = value
                    .parse::<i64>()
                    .map_err(|_| format!("argument --max: invalid int value: '{value}'"))?;
            }
            "--generator-manifest" if !config.new_style => {
                args.generator_manifest = take(&mut i)?;
            }
            "--results" if !config.new_style => {
                args.results = take(&mut i)?;
            }
            "--write-manifest" if !config.new_style => {
                args.write_manifest = take(&mut i)?;
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(args)
}

pub fn run_cli(config: &WidenedSweepConfig, argv: &[String], root: &Path) -> i32 {
    let result = if config.new_style {
        run_new(config, argv, root)
    } else {
        run_old(config, argv, root)
    };
    match result {
        Ok(code) => code,
        Err(WError::Die(message)) => {
            eprintln!(
                "{}: {message} (refusing; nothing is fetched)",
                config.generator.tool_name
            );
            2
        }
        Err(WError::Runtime(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

fn run_old(config: &WidenedSweepConfig, argv: &[String], root: &Path) -> Result<i32, WError> {
    let args = parse_args(config, argv).map_err(WError::Runtime)?;
    if args.help {
        println!("usage: run_sweep.py [-h] [--generator-manifest GENERATOR_MANIFEST] [--results RESULTS] [--write-manifest WRITE_MANIFEST] [--max MAX]");
        return Ok(0);
    }
    let generator_manifest_path = join_root(root, &args.generator_manifest);
    let (generator_data, plan) = if config.adaptation_fields {
        load_plan_old_adapted(&generator_manifest_path, config.operators)
    } else {
        load_plan_old(&generator_manifest_path, config.operators)
    }
    .map_err(WError::Runtime)?;
    let ordered = operator_prefix(&plan, config.operators);
    let ledger = ledger_path_from_env(root, config.default_ledger);
    let ledger_before = count_ledger_lines(&ledger);
    let envs: Vec<(String, String)> = vec![(
        "TEKMERION_CAP_LEDGER".to_string(),
        ledger.to_string_lossy().into_owned(),
    )];
    println!(
        "sweep: ledger={} records_before={ledger_before}",
        rel(root, &ledger)
    );
    let freeze_before = verify_frozen(config.generator, root)?;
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
        let _ = fs::create_dir_all(parent);
    }
    let mut rows: Vec<J> = Vec::new();
    let mut done: std::collections::BTreeSet<(String, i64)> = std::collections::BTreeSet::new();
    if results_path.is_file() {
        let text = fs::read_to_string(&results_path)?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let mut row = py_json::parse(line, ParseOptions::relaxed())
                .map_err(|e| WError::Runtime(format!("{e:?}")))?;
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
    let _ = fs::create_dir_all(&log_dir);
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
        let seed = get_or_null(item, "seed");
        let (row, elapsed) = run_one_old(root, item, &log_dir, &workdir, &ledger, &envs);
        let mut full_members: Vec<(String, J)> = vec![
            ("operator".to_string(), J::str(&op)),
            ("index".to_string(), J::int(idx)),
            ("seed".to_string(), seed),
        ];
        if let J::Obj(members) = row {
            for (k, v) in members {
                if let Some((_, existing)) = full_members.iter_mut().find(|(ek, _)| *ek == k) {
                    *existing = v;
                } else {
                    full_members.push((k, v));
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
        println!(
            "[{:3}/{}] {:<24} {:03} {:<12} hyp={} frees={} mask={} bound={} adm={} {:.1}s",
            rows.len(),
            ordered.len(),
            op,
            idx,
            get_str(&full, "kernel_status").unwrap_or(""),
            py_opt_j(full.get("hyp")),
            py_opt_j(full.get("frees")),
            py_opt_j(full.get("axiom_mask")),
            py_opt_j(full.get("object_bound")),
            py_opt_j(full.get("admission_class")),
            elapsed
        );
        let ledger_info = J::obj(vec![
            ("path".to_string(), J::str(rel(root, &ledger))),
            ("records_before".to_string(), J::int(ledger_before)),
            ("records_after".to_string(), J::int(count_ledger_lines(&ledger))),
        ]);
        write_manifest_old(
            config,
            root,
            &manifest_path,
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
        .map_err(WError::Runtime)?;
    }
    let freeze_after = verify_frozen(config.generator, root)?;
    let freeze_unchanged = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_unchanged {
        eprintln!("sweep: FREEZE CHANGED DURING RUN");
        let ledger_info = J::obj(vec![
            ("path".to_string(), J::str(rel(root, &ledger))),
            ("records_before".to_string(), J::int(ledger_before)),
            ("records_after".to_string(), J::int(count_ledger_lines(&ledger))),
        ]);
        write_manifest_old(
            config,
            root,
            &manifest_path,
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
        .map_err(WError::Runtime)?;
        return Ok(3);
    }
    println!("sweep: freeze unchanged after run");
    let attempted: std::collections::BTreeSet<(String, i64)> = rows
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
        ("path".to_string(), J::str(rel(root, &ledger))),
        ("records_before".to_string(), J::int(ledger_before)),
        ("records_after".to_string(), J::int(ledger_after)),
        (
            "records_added_by_sweep_and_generation".to_string(),
            J::int(ledger_after - ledger_before),
        ),
    ]);
    let manifest = write_manifest_old(
        config,
        root,
        &manifest_path,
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
    .map_err(WError::Runtime)?;
    let sorted_counts =
        |v: Option<&J>| -> String { v.cloned().unwrap_or(J::Null).dumps_default(true) };
    println!("counts: {}", sorted_counts(manifest.get("counts")));
    println!("overall: {}", sorted_counts(manifest.get("overall_counts")));
    println!("pass_rates: {}", sorted_counts(manifest.get("pass_rates")));
    println!(
        "admission_class_counts: {}",
        sorted_counts(manifest.get("admission_class_counts"))
    );
    println!(
        "normalisation_groups: {}",
        sorted_counts(manifest.get("normalisation_groups"))
    );
    println!("stop: {stop}");
    println!("manifest: {}", args.write_manifest);
    Ok(0)
}

fn run_new(config: &WidenedSweepConfig, argv: &[String], root: &Path) -> Result<i32, WError> {
    let args = parse_args(config, argv).map_err(WError::Runtime)?;
    if args.help {
        println!("usage: run_sweep.py [-h] [--max MAX]");
        return Ok(0);
    }
    let generator_manifest = root.join(format!(
        "research/experiments/{}/generator-manifest.json",
        config.tag
    ));
    let sweep_freeze = root.join(format!(
        "research/experiments/{}/sweep-freeze.json",
        config.tag
    ));
    let variant_manifest = root.join(format!(
        "research/experiments/{}/variant-manifest.json",
        config.tag
    ));
    let out_root = root.join(config.bench_rel);
    let results_jsonl = out_root.join("results.jsonl");
    let ledger = out_root.join("sessions.jsonl");
    let log_dir = out_root.join("logs");
    let _ = fs::create_dir_all(out_root.join(""));
    if let Some(parent) = results_jsonl.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::create_dir_all(&log_dir);
    if !generator_manifest.is_file() {
        eprintln!("sweep: missing {}", rel(root, &generator_manifest));
        return Ok(2);
    }
    let (generator_data, plan) =
        load_plan_adapted(&generator_manifest, config.operators).map_err(WError::Runtime)?;
    let ordered = operator_prefix(&plan, config.operators);
    let ledger_before = count_ledger_lines(&ledger);
    println!(
        "sweep: ledger={} records_before={ledger_before}",
        rel(root, &ledger)
    );
    let freeze_before = verify_frozen(config.generator, root)?;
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
    let baseline = verify_baseline(root, &generator_data).map_err(WError::Runtime)?;
    if !get_truthy(&baseline, "match") {
        eprintln!("sweep: baseline answer does not match the sealed original");
        return Ok(2);
    }
    println!(
        "sweep: baseline ok sha256={} bytes={}",
        py_opt_j(baseline.get("sha256")),
        py_opt_j(baseline.get("bytes"))
    );
    let mut rows: Vec<J> = Vec::new();
    let mut done: std::collections::BTreeSet<(String, i64)> = std::collections::BTreeSet::new();
    if results_jsonl.is_file() {
        let text = fs::read_to_string(&results_jsonl)?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let mut row = py_json::parse(line, ParseOptions::relaxed())
                .map_err(|e| WError::Runtime(format!("{e:?}")))?;
            if get_str(&row, "kernel_status") == Some("no-verdict")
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
    }
    let mut existing: Option<J> = None;
    if sweep_freeze.is_file() {
        if let Ok(text) = fs::read_to_string(&sweep_freeze) {
            if let Ok(loaded) = py_json::parse(&text, ParseOptions::relaxed()) {
                if get_str(&loaded, "experiment") == Some(config.experiment) {
                    existing = Some(loaded);
                }
            }
        }
    }
    let mut freeze_pre = match existing {
        Some(value) => value,
        None => {
            let memory = memory_check(root, &root.join("tools/mem_guard.sh"));
            if !get_truthy(&memory, "allow") {
                eprintln!(
                    "sweep: memory guard refused before any kernel: {}",
                    py_opt_j(memory.get("mem_guard"))
                );
                return Ok(2);
            }
            let checks = freeze_before
                .checks
                .iter()
                .map(|c| c.to_json())
                .collect::<Vec<_>>();
            let mut check_map: Vec<(String, J)> = Vec::new();
            for c in &freeze_before.checks {
                check_map.push((
                    c.label.clone(),
                    J::obj(vec![
                        ("path".to_string(), J::str(&c.path)),
                        ("sha256".to_string(), J::str(&c.live_sha256)),
                        ("bytes".to_string(), J::int(c.live_bytes)),
                    ]),
                ));
            }
            let lock_check = freeze_before
                .checks
                .iter()
                .find(|c| c.label == "Cargo.lock");
            J::obj(vec![
                ("experiment".to_string(), J::str(config.experiment)),
                ("task".to_string(), J::str(TASK)),
                (
                    "base_commit".to_string(),
                    freeze_before
                        .git_revision
                        .clone()
                        .map(J::str)
                        .unwrap_or(J::Null),
                ),
                (
                    "frozen_json".to_string(),
                    J::obj(vec![
                        ("path".to_string(), J::str(&freeze_before.frozen_json)),
                        ("sha256".to_string(), J::str(&freeze_before.frozen_json_sha256)),
                    ]),
                ),
                ("engine_binaries".to_string(), J::Arr(checks)),
                ("freeze_check_map".to_string(), J::obj(check_map)),
                (
                    "cargo_lock".to_string(),
                    J::obj(vec![
                        ("path".to_string(), J::str("Cargo.lock")),
                        (
                            "sha256".to_string(),
                            lock_check
                                .map(|c| J::str(&c.live_sha256))
                                .unwrap_or(J::Null),
                        ),
                        (
                            "bytes".to_string(),
                            lock_check.map(|c| J::int(c.live_bytes)).unwrap_or(J::Null),
                        ),
                    ]),
                ),
                ("baseline_answer".to_string(), baseline.clone()),
                ("mem_guard".to_string(), memory),
                (
                    "caps".to_string(),
                    J::obj(vec![
                        ("cap".to_string(), J::str(CAP)),
                        ("timeout_s".to_string(), J::int(TIMEOUT.parse::<i64>().unwrap_or(900))),
                    ]),
                ),
                ("library_dir".to_string(), J::str(LIBRARY)),
                ("ledger".to_string(), J::str(rel(root, &ledger))),
                ("ledger_records_before".to_string(), J::int(ledger_before)),
                (
                    "generator_manifest".to_string(),
                    J::obj(vec![
                        ("path".to_string(), J::str(rel(root, &generator_manifest))),
                        (
                            "sha256".to_string(),
                            J::str(sha256_file(&generator_manifest).map_err(WError::Runtime)?),
                        ),
                    ]),
                ),
                ("variants".to_string(), freeze_variants(&ordered)),
                ("written_before_any_kernel_check".to_string(), J::bool(true)),
            ])
        }
    };
    let variants_len = freeze_pre
        .get("variants")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    println!(
        "sweep: sweep-freeze={} variants={variants_len}",
        rel(root, &sweep_freeze)
    );
    let mut new_runs = 0i64;
    let mut stop_reason: Option<String> = None;
    for (pos, item) in ordered.iter().enumerate() {
        let op = get_str(item, "operator").unwrap_or("").to_string();
        let idx = get_i64(item, "index").unwrap_or(0);
        let key = (op.clone(), idx);
        if done.contains(&key) {
            continue;
        }
        if args.max != 0 && new_runs >= args.max {
            break;
        }
        let memory = memory_check(root, &root.join("tools/mem_guard.sh"));
        if !get_truthy(&memory, "allow") {
            let reason = format!(
                "memory guard refused before {} {:03}: {}",
                op,
                idx,
                py_opt_j(memory.get("mem_guard"))
            );
            eprintln!("sweep: {reason}");
            stop_reason = Some(reason);
            break;
        }
        let (row, elapsed) = run_one_new(root, item, &log_dir, &out_root, &ledger, &memory);
        rows.push(row.clone());
        done.insert(key);
        new_runs += 1;
        {
            use std::io::Write;
            let mut handle = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&results_jsonl)?;
            writeln!(handle, "{}", row.dumps_default(false))?;
        }
        println!(
            "[{:02}/{:02}] {} {:03} {:<12} hyp={} frees={} mask={} bound={} adm={} {:.1}s",
            pos + 1,
            ordered.len(),
            op,
            idx,
            get_str(&row, "kernel_status").unwrap_or(""),
            py_opt_j(row.get("hyp")),
            py_opt_j(row.get("frees")),
            py_opt_j(row.get("axiom_mask")),
            py_opt_j(row.get("object_bound")),
            py_opt_j(row.get("admission_class")),
            row.get("elapsed_s").and_then(J::as_f64).unwrap_or(elapsed)
        );
        if get_str(&row, "kernel_status") == Some("capped") {
            stop_reason = Some(format!(
                "cap fired on {op} {idx:03}; recorded as capped and stopped without rerun"
            ));
            break;
        }
    }
    let freeze_after = verify_frozen(config.generator, root)?;
    let freeze_unchanged = freeze_before.frozen_json_sha256 == freeze_after.frozen_json_sha256
        && FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_unchanged {
        eprintln!("sweep: FREEZE CHANGED DURING RUN");
        if stop_reason.is_none() {
            stop_reason = Some("freeze changed during run".to_string());
        }
    }
    let attempted: std::collections::BTreeSet<(String, i64)> = rows
        .iter()
        .map(|r| {
            (
                get_str(r, "operator").unwrap_or("").to_string(),
                get_i64(r, "index").unwrap_or(0),
            )
        })
        .collect();
    let complete = ordered.iter().all(|item| {
        attempted.contains(&(
            get_str(item, "operator").unwrap_or("").to_string(),
            get_i64(item, "index").unwrap_or(0),
        ))
    });
    let stop = match &stop_reason {
        None => {
            if complete {
                format!("completed all {} variants", ordered.len())
            } else {
                format!(
                    "in progress: {}/{} variants",
                    attempted.len(),
                    ordered.len()
                )
            }
        }
        Some(reason) => reason.clone(),
    };
    let ledger_after = count_ledger_lines(&ledger);
    let before_for_ledger = get_i64(&freeze_pre, "ledger_records_before").unwrap_or(ledger_before);
    let ledger_info = J::obj(vec![
        ("path".to_string(), J::str(rel(root, &ledger))),
        ("records_before".to_string(), J::int(before_for_ledger)),
        ("records_after".to_string(), J::int(ledger_after)),
        (
            "records_added_by_sweep".to_string(),
            J::int(ledger_after - before_for_ledger),
        ),
    ]);
    freeze_pre.insert("freeze_after", freeze_after.to_json());
    freeze_pre.insert("freeze_unchanged", J::bool(freeze_unchanged));
    freeze_pre.insert("ledger_records_after", J::int(ledger_after));
    freeze_pre.insert("stop", J::str(&stop));
    freeze_pre.insert(
        "capped",
        J::bool(
            rows.iter()
                .any(|r| get_str(r, "kernel_status") == Some("capped")),
        ),
    );
    fs::write(
        &sweep_freeze,
        format!("{}\n", freeze_pre.dumps_pretty(2, false, true)).as_bytes(),
    )?;
    let manifest = write_manifest_new(
        config,
        root,
        &variant_manifest,
        &generator_manifest,
        &generator_data,
        &ordered,
        &rows,
        &stop,
        &freeze_before,
        &freeze_after,
        freeze_unchanged,
        ledger_info,
        &sweep_freeze,
    )
    .map_err(WError::Runtime)?;
    let sorted_counts =
        |v: Option<&J>| -> String { v.cloned().unwrap_or(J::Null).dumps_default(true) };
    println!("counts: {}", sorted_counts(manifest.get("counts")));
    println!("overall: {}", sorted_counts(manifest.get("overall_counts")));
    println!("pass_rates: {}", sorted_counts(manifest.get("pass_rates")));
    println!(
        "admission_class_counts: {}",
        sorted_counts(manifest.get("admission_class_counts"))
    );
    println!(
        "normalisation_groups: {}",
        sorted_counts(manifest.get("normalisation_groups"))
    );
    println!("stop: {stop}");
    println!("manifest: {}", rel(root, &variant_manifest));
    if !freeze_unchanged {
        return Ok(3);
    }
    if rows
        .iter()
        .any(|r| get_str(r, "kernel_status") == Some("capped"))
    {
        return Ok(1);
    }
    Ok(0)
}

#[allow(dead_code)]
fn _unused_w_error(error: WError) -> String {
    match error {
        WError::Die(m) | WError::Runtime(m) => m,
    }
}
