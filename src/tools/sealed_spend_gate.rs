//! Native port of the plan-only routing gate used by the reserve spend tools
//! (`tools/sealed_spend_gate.py`, T11.131.6). **Not on the verdict path.**
//!
//! The fail-closed attempt-budget extension is not ported; requesting it is
//! refused explicitly rather than silently accepted.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::gov_util;
use crate::tools::measurement_util::PValue;
use crate::tools::reuse_guard;
use crate::tools::sealed_common::*;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

#[derive(Debug, Clone)]
pub struct PlanGateRefused {
    pub reason: String,
    pub result: PValue,
}

impl PlanGateRefused {
    pub fn new(reason: impl Into<String>, result: PValue) -> Self {
        PlanGateRefused {
            reason: reason.into(),
            result,
        }
    }
}

pub const EXPECTED_ROUTES: [(&str, &str); 2] =
    [("tomont", "forward-mont"), ("cmul", "const-mul-mod")];
pub const EMITTER_NAMES: [(&str, &str); 2] = [("arm", "emit"), ("x86", "emit_x86")];
pub const FORBIDDEN_PATH_PARTS: [&str; 4] = [
    ".bench/s2n-bignum/arm/proofs",
    ".bench/s2n-bignum/x86/proofs",
    ".bench/ml_files",
    ".bench/toplevel-thms",
];

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn safe_public_path(path: &Path, repo: &Path) -> Result<PathBuf, PlanGateRefused> {
    let raw = if path.is_absolute() {
        path.to_path_buf()
    } else {
        repo.join(path)
    };
    let resolved = gov_util::realpath_py(&raw);
    let repo_real = gov_util::realpath_py(repo);
    let rel = resolved
        .strip_prefix(&repo_real)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .map_err(|_| {
            PlanGateRefused::new(
                format!("path-outside-repo: {}", resolved.display()),
                PValue::Null,
            )
        })?;
    for forbidden in FORBIDDEN_PATH_PARTS {
        if rel == forbidden || rel.starts_with(&format!("{forbidden}/")) {
            return Err(PlanGateRefused::new(
                format!("proof-path-refused: {rel}"),
                PValue::Null,
            ));
        }
    }
    if !resolved.is_file() {
        return Err(PlanGateRefused::new(
            format!("input-missing: {}", path.display()),
            PValue::Null,
        ));
    }
    Ok(resolved)
}

pub fn frozen_emitter(
    repo: &Path,
    arch: &str,
    frozen_json: Option<&Path>,
) -> Result<(PathBuf, String, PValue), PlanGateRefused> {
    let frozen_path = frozen_json
        .map(PathBuf::from)
        .unwrap_or_else(|| repo.join("research/sealed/frozen.json"));
    let frozen = read_json_pv(&frozen_path).map_err(|error| {
        PlanGateRefused::new(
            format!("frozen-json-unreadable: {}: {error}", frozen_path.display()),
            PValue::Null,
        )
    })?;
    reuse_guard::refuse_pvalue("sealed_spend_gate frozen.json", &frozen)
        .map_err(|message| PlanGateRefused::new(message, PValue::Null))?;
    let wanted = EMITTER_NAMES
        .iter()
        .find(|(a, _)| *a == arch)
        .map(|(_, n)| *n)
        .ok_or_else(|| {
            PlanGateRefused::new(
                format!("unsupported-arch: {}", gov_util::py_repr(arch)),
                PValue::Null,
            )
        })?;
    let rows = frozen
        .get("engine_binaries")
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    let entry = rows
        .iter()
        .find(|row| matches!(row, PValue::Obj(_)) && row.get_str("name") == Some(wanted))
        .ok_or_else(|| {
            PlanGateRefused::new(format!("frozen-emitter-missing: {wanted}"), PValue::Null)
        })?;
    let expected = entry
        .get_str("sha256")
        .ok_or_else(|| {
            PlanGateRefused::new(format!("frozen-emitter-missing: {wanted}"), PValue::Null)
        })?
        .to_string();
    let path_value = entry
        .get_str("path")
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("target/release/{wanted}"));
    let emitter = repo.join(path_value);
    if !emitter.is_file() {
        return Err(PlanGateRefused::new(
            format!("frozen-emitter-absent: {}", emitter.display()),
            PValue::Null,
        ));
    }
    let actual = sha256::hex_file(&emitter).unwrap_or_default();
    if actual != expected {
        return Err(PlanGateRefused::new(
            format!(
                "frozen-emitter-mismatch: {} sha256={actual} expected={expected}",
                emitter.display()
            ),
            PValue::Null,
        ));
    }
    Ok((emitter, actual, frozen))
}

fn parse_fields_line(line: &str, prefix: &str) -> Option<BTreeMap<String, String>> {
    if !line.starts_with(prefix) {
        return None;
    }
    let mut fields = BTreeMap::new();
    for token in line.split_whitespace().skip(1) {
        if let Some((key, value)) = token.split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    Some(fields)
}

fn str_map_to_pv(map: &BTreeMap<String, String>) -> PValue {
    PValue::Obj(
        map.iter()
            .map(|(k, v)| (k.clone(), PValue::str(v.clone())))
            .collect(),
    )
}

fn pv_summary_display(map: &BTreeMap<String, String>) -> String {
    let parts: Vec<String> = map
        .iter()
        .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), gov_util::py_repr(v)))
        .collect();
    format!("{{{}}}", parts.join(", "))
}

fn pv_routes_display(routes: &[String]) -> String {
    format!(
        "[{}]",
        routes
            .iter()
            .map(|r| gov_util::py_repr(r))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn ok_report(base: &PValue) -> bool {
    base.get_bool("ok") == Some(true)
}

pub fn evaluate_plan_only_target(
    target: &PValue,
    repo: &Path,
    frozen_json: Option<&Path>,
    sealed_manifest: Option<&Path>,
    freeze_attestation: Option<&Path>,
    timeout_secs: u64,
) -> PValue {
    if let Err(message) = reuse_guard::refuse_pvalue("sealed_spend_gate target", target) {
        return PValue::obj(vec![
            ("ok", PValue::Bool(false)),
            ("reason", PValue::str(message)),
            ("task", PValue::str(target.get_str("task").unwrap_or(""))),
            ("arch", PValue::str(target.get_str("arch").unwrap_or(""))),
            ("op", PValue::str(target.get_str("op").unwrap_or(""))),
        ]);
    }
    let task = target.get_str("task").unwrap_or("").to_string();
    let arch = target.get_str("arch").unwrap_or("").to_string();
    let op = target.get_str("op").unwrap_or("").to_string();
    let object_value = target.get_str("object").unwrap_or("").to_string();
    let query_value = target.get_str("query").unwrap_or("").to_string();
    let expected = EXPECTED_ROUTES
        .iter()
        .find(|(name, _)| *name == op)
        .map(|(_, route)| *route);
    let mut base_fields: Vec<(String, PValue)> = vec![
        ("task".into(), PValue::str(task.clone())),
        ("arch".into(), PValue::str(arch.clone())),
        ("op".into(), PValue::str(op.clone())),
        (
            "expected_route".into(),
            expected.map(|r| PValue::str(r)).unwrap_or(PValue::Null),
        ),
        ("observed_route".into(), PValue::Null),
        ("routes".into(), PValue::Arr(Vec::new())),
        ("returncode".into(), PValue::Null),
        ("answer_written".into(), PValue::Bool(false)),
        ("workdir_entries".into(), PValue::Arr(Vec::new())),
        ("command".into(), PValue::Arr(Vec::new())),
        ("stdout".into(), PValue::str("")),
        ("stderr".into(), PValue::str("")),
        ("ok".into(), PValue::Bool(false)),
        ("reason".into(), PValue::Null),
    ];
    let set_field = |fields: &mut Vec<(String, PValue)>, key: &str, value: PValue| {
        if let Some((_, existing)) = fields.iter_mut().find(|(k, _)| k == key) {
            *existing = value;
        } else {
            fields.push((key.to_string(), value));
        }
    };
    macro_rules! refuse {
        ($reason:expr) => {{
            set_field(&mut base_fields, "ok", PValue::Bool(false));
            set_field(&mut base_fields, "reason", PValue::str($reason));
            return PValue::Obj(base_fields);
        }};
    }
    if task.is_empty()
        || arch.is_empty()
        || op.is_empty()
        || object_value.is_empty()
        || query_value.is_empty()
    {
        refuse!("target-fields-missing".to_string());
    }
    let Some(expected) = expected else {
        refuse!(format!("no-preregistered-route-for-op: {op}"));
    };
    if sealed_manifest.is_some() != freeze_attestation.is_some() {
        refuse!("sealed-manifest-and-freeze-attestation-must-both-be-set".to_string());
    }
    let (emitter, emitter_sha, _frozen) = match frozen_emitter(repo, &arch, frozen_json) {
        Ok(value) => value,
        Err(error) => refuse!(error.reason),
    };
    let object_path = match safe_public_path(Path::new(&object_value), repo) {
        Ok(p) => p,
        Err(error) => refuse!(error.reason),
    };
    let query_path = match safe_public_path(Path::new(&query_value), repo) {
        Ok(p) => p,
        Err(error) => refuse!(error.reason),
    };
    let jail = repo.join("tools/sealed_jail.sh");
    if !jail.is_file() {
        refuse!(format!("jail-driver-missing: {}", jail.display()));
    }
    // T11.120.3 rehearsed-path equals run-path guard: canonicalise the driver,
    // repository root and public inputs before launch and fail closed on a
    // copied-driver ROOT drift (for example a driver copied under .bench/).
    if let Err(refusal) = crate::tools::rehearsal_path_guard::preflight_plan_only(
        repo,
        &jail,
        Some(&object_path),
        Some(&query_path),
    ) {
        refuse!(format!("path-guard: {refusal}"));
    }
    set_field(
        &mut base_fields,
        "emitter",
        PValue::obj(vec![
            ("path", PValue::str(relpath_string(&emitter, repo))),
            ("sha256", PValue::str(emitter_sha)),
        ]),
    );
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let workdir =
        std::env::temp_dir().join(format!("sealed-plan-gate-{}-{counter}", std::process::id()));
    if fs::create_dir_all(&workdir).is_err() {
        refuse!("plan-only-launch-error: cannot create temp workdir".to_string());
    }
    let out_path = workdir.join("answer.txt");
    let argv: Vec<String> = vec![
        jail.to_string_lossy().into_owned(),
        "--plan-only".into(),
        task.clone(),
        arch.clone(),
        object_path.to_string_lossy().into_owned(),
        query_path.to_string_lossy().into_owned(),
        out_path.to_string_lossy().into_owned(),
        workdir.to_string_lossy().into_owned(),
    ];
    set_field(
        &mut base_fields,
        "command",
        PValue::Arr(argv.iter().map(|s| PValue::str(s.clone())).collect()),
    );
    let mut envs: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| {
            k != "TEKMERION_JAIL_SEALED_MANIFEST" && k != "TEKMERION_JAIL_FREEZE_ATTESTATION"
        })
        .collect();
    if let (Some(manifest), Some(attestation)) = (sealed_manifest, freeze_attestation) {
        let manifest_path = if manifest.is_absolute() {
            manifest.to_path_buf()
        } else {
            repo.join(manifest)
        };
        let att_path = if attestation.is_absolute() {
            attestation.to_path_buf()
        } else {
            repo.join(attestation)
        };
        if !manifest_path.is_file() || !att_path.is_file() {
            let _ = fs::remove_dir_all(&workdir);
            refuse!("sealed-inputs-missing".to_string());
        }
        envs.push((
            "TEKMERION_JAIL_SEALED_MANIFEST".into(),
            gov_util::realpath_py(&manifest_path)
                .to_string_lossy()
                .into_owned(),
        ));
        envs.push((
            "TEKMERION_JAIL_FREEZE_ATTESTATION".into(),
            gov_util::realpath_py(&att_path)
                .to_string_lossy()
                .into_owned(),
        ));
    }
    let options = SubprocessOptions {
        cwd: Some(repo.to_path_buf()),
        timeout_ms: Some(timeout_secs * 1000),
        env_clear: true,
        envs,
        ..SubprocessOptions::default()
    };
    let completed = match subprocess::run(&argv, &options) {
        Ok(output) => output,
        Err(error) => {
            let _ = fs::remove_dir_all(&workdir);
            refuse!(format!("plan-only-launch-error: {error}"));
        }
    };
    let stdout = completed.stdout_lossy();
    let stderr = completed.stderr_lossy();
    let returncode = completed.exit_code.unwrap_or(-1);
    set_field(
        &mut base_fields,
        "returncode",
        PValue::Int(returncode as i64),
    );
    set_field(&mut base_fields, "stdout", PValue::str(stdout.clone()));
    set_field(&mut base_fields, "stderr", PValue::str(stderr));
    let selections: Vec<BTreeMap<String, String>> = stdout
        .lines()
        .filter_map(|line| parse_fields_line(line, "ROUTE_SELECTION"))
        .collect();
    let routes: Vec<String> = selections
        .iter()
        .map(|row| row.get("class").cloned().unwrap_or_default())
        .collect();
    set_field(
        &mut base_fields,
        "routes",
        PValue::Arr(routes.iter().map(|r| PValue::str(r.clone())).collect()),
    );
    set_field(
        &mut base_fields,
        "observed_route",
        routes
            .first()
            .map(|r| PValue::str(r.clone()))
            .unwrap_or(PValue::Null),
    );
    let summaries: Vec<BTreeMap<String, String>> = stdout
        .lines()
        .filter_map(|line| parse_fields_line(line, "PLAN_ONLY"))
        .collect();
    set_field(
        &mut base_fields,
        "plan_only",
        PValue::Arr(summaries.iter().map(str_map_to_pv).collect()),
    );
    let answer_written = out_path.exists();
    set_field(
        &mut base_fields,
        "answer_written",
        PValue::Bool(answer_written),
    );
    let mut entries: Vec<String> = fs::read_dir(&workdir)
        .map(|read| {
            read.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    set_field(
        &mut base_fields,
        "workdir_entries",
        PValue::Arr(entries.iter().map(|e| PValue::str(e.clone())).collect()),
    );
    let cleanup = |base_fields: Vec<(String, PValue)>| {
        let _ = fs::remove_dir_all(&workdir);
        PValue::Obj(base_fields)
    };
    if completed.timed_out {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(&mut base_fields, "reason", PValue::str("plan-only-timeout"));
        return cleanup(base_fields);
    }
    if returncode != 0 {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str(format!("jail-rc={returncode}")),
        );
        return cleanup(base_fields);
    }
    if selections.is_empty() {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str("route-selection-missing"),
        );
        return cleanup(base_fields);
    }
    if selections
        .iter()
        .any(|row| row.get("basis").map(String::as_str) != Some("conclusion"))
    {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str("route-selection-basis-not-conclusion"),
        );
        return cleanup(base_fields);
    }
    if routes.len() != 1 || routes[0] != expected {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str(format!(
                "route-mismatch: observed={} expected={}",
                pv_routes_display(&routes),
                gov_util::py_repr(expected)
            )),
        );
        return cleanup(base_fields);
    }
    if summaries.len() != 1 {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str(format!("plan-only-summary-count={}", summaries.len())),
        );
        return cleanup(base_fields);
    }
    let summary = &summaries[0];
    if summary.get("arch").map(String::as_str) != Some(arch.as_str())
        || summary.get("task").map(String::as_str) != Some(task.as_str())
        || summary.get("op").map(String::as_str) != Some(op.as_str())
        || summary.get("out").map(String::as_str) != Some("unwritten")
    {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str(format!(
                "plan-only-summary-mismatch: {}",
                pv_summary_display(summary)
            )),
        );
        return cleanup(base_fields);
    }
    if answer_written {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str("plan-only-wrote-answer"),
        );
        return cleanup(base_fields);
    }
    if !entries.is_empty() {
        set_field(&mut base_fields, "ok", PValue::Bool(false));
        set_field(
            &mut base_fields,
            "reason",
            PValue::str(format!("plan-only-wrote-files: {}", entries.join(","))),
        );
        return cleanup(base_fields);
    }
    set_field(&mut base_fields, "ok", PValue::Bool(true));
    set_field(&mut base_fields, "reason", PValue::Null);
    cleanup(base_fields)
}

pub fn targets_from_preregistration(
    prereg_path: &Path,
    _repo: &Path,
) -> Result<Vec<PValue>, PlanGateRefused> {
    let prereg = read_json_pv(prereg_path).map_err(|error| {
        PlanGateRefused::new(
            format!(
                "preregistration-unreadable: {}: {error}",
                prereg_path.display()
            ),
            PValue::Null,
        )
    })?;
    reuse_guard::refuse_pvalue("sealed_spend_gate preregistration", &prereg)
        .map_err(|message| PlanGateRefused::new(message, PValue::Null))?;
    let raw_targets = prereg
        .get("targets")
        .and_then(PValue::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| PlanGateRefused::new("preregistration-has-no-targets", PValue::Null))?;
    let mut sibling_map: BTreeMap<String, PValue> = BTreeMap::new();
    let sibling = prereg_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("targets.json");
    if sibling.is_file() {
        if let Ok(sib) = read_json_pv(&sibling) {
            reuse_guard::refuse_pvalue("sealed_spend_gate targets.json", &sib)
                .map_err(|message| PlanGateRefused::new(message, PValue::Null))?;
            if let Some(rows) = sib.get("targets").and_then(PValue::as_arr) {
                for row in rows {
                    if matches!(row, PValue::Obj(_)) {
                        if let Some(task) = row.get_str("task") {
                            sibling_map.insert(task.to_string(), row.clone());
                        }
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for row in raw_targets {
        let task = row.get_str("task").ok_or_else(|| {
            PlanGateRefused::new("malformed-preregistration-target", PValue::Null)
        })?;
        let mut merged: Vec<(String, PValue)> = sibling_map
            .get(task)
            .and_then(PValue::as_obj)
            .map(|members| members.to_vec())
            .unwrap_or_default();
        if let Some(members) = row.as_obj() {
            for (key, value) in members {
                if !matches!(value, PValue::Null) {
                    if let Some((_, existing)) = merged.iter_mut().find(|(k, _)| k == key) {
                        *existing = value.clone();
                    } else {
                        merged.push((key.clone(), value.clone()));
                    }
                }
            }
        }
        let merged_pv = PValue::Obj(merged);
        let has_object = merged_pv
            .get_str("object")
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        let has_query = merged_pv
            .get_str("query")
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if !has_object || !has_query {
            return Err(PlanGateRefused::new(
                format!("preregistration-target-missing-paths: {task}"),
                PValue::Null,
            ));
        }
        out.push(merged_pv);
    }
    Ok(out)
}

const UNLIMITED_STRINGS: [&str; 8] = [
    "unlimited",
    "infinite",
    "inf",
    "infinity",
    "none",
    "null",
    "*",
    "any",
];
const BUDGET_RECORD_INTS: [&str; 3] = [
    "attempt_budget",
    "per_target_attempt_budget",
    "max_attempts",
];
const FORBIDDEN_TRUE_FLAGS: [&str; 6] = [
    "unlimited",
    "allow_unlimited",
    "unlimited_allowed",
    "allow_budget_increase_after_results",
    "increase_after_results_allowed",
    "budget_increase_allowed",
];

fn py_value_repr(value: &PValue) -> String {
    match value {
        PValue::Null => "None".into(),
        PValue::Bool(true) => "True".into(),
        PValue::Bool(false) => "False".into(),
        PValue::Int(n) => n.to_string(),
        PValue::UInt(n) => n.to_string(),
        PValue::Float(n) => crate::tools::measurement_util::py_float_repr(*n),
        PValue::Str(s) => gov_util::py_repr(s),
        PValue::Arr(items) => format!(
            "[{}]",
            items
                .iter()
                .map(py_value_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        PValue::Obj(members) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_value_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_str_value(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(v) => py_value_repr(v),
    }
}

fn check_budget_value(value: Option<&PValue>, label: &str) -> (bool, Option<i64>, Vec<String>) {
    let mut problems = Vec::new();
    let mut resolved: Option<i64> = None;
    match value {
        None | Some(PValue::Null) => problems.push(format!("{label}:missing")),
        Some(PValue::Str(text)) => {
            let lowered = text.trim().to_lowercase();
            if UNLIMITED_STRINGS.contains(&lowered.as_str()) {
                problems.push(format!(
                    "{label}:unlimited-forbidden:{}",
                    gov_util::py_repr(text)
                ));
            } else {
                problems.push(format!(
                    "{label}:not-an-integer:{}",
                    gov_util::py_repr(text)
                ));
            }
        }
        Some(PValue::Bool(b)) => problems.push(format!(
            "{label}:boolean-not-allowed:{}",
            if *b { "True" } else { "False" }
        )),
        Some(PValue::Int(n)) => {
            if *n < 1 {
                problems.push(format!("{label}:must-be-positive:{n}"));
            } else {
                resolved = Some(*n);
            }
        }
        Some(PValue::UInt(n)) => {
            if *n < 1 || *n > i64::MAX as u64 {
                problems.push(format!("{label}:must-be-positive:{n}"));
            } else {
                resolved = Some(*n as i64);
            }
        }
        Some(other) => problems.push(format!("{label}:not-an-integer:{}", py_value_repr(other))),
    }
    let ok = problems.is_empty();
    (ok, if ok { resolved } else { None }, problems)
}

fn parse_budget_record(record: &PValue, label: &str) -> (Option<i64>, Vec<String>) {
    let mut problems = Vec::new();
    for flag in FORBIDDEN_TRUE_FLAGS {
        if record.get(flag).and_then(PValue::as_bool) == Some(true) {
            problems.push(format!("{label}:{flag}-forbidden"));
        }
    }
    let mut values: Vec<(String, i64)> = Vec::new();
    for key in BUDGET_RECORD_INTS {
        let Some(value) = record.get(key) else {
            continue;
        };
        let (ok, resolved, mut file_problems) =
            check_budget_value(Some(value), &format!("{label}.{key}"));
        if ok {
            values.push((key.to_string(), resolved.unwrap()));
        } else {
            problems.append(&mut file_problems);
        }
    }
    if values.is_empty() && problems.is_empty() {
        problems.push(format!("{label}:missing-positive-integer"));
    }
    let unique: BTreeMap<i64, ()> = values.iter().map(|(_, v)| (*v, ())).collect();
    if unique.len() > 1 {
        problems.push(format!(
            "{label}:conflicting-budgets:{}",
            values
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",")
        ));
        return (None, problems);
    }
    let result = if !values.is_empty() && problems.is_empty() {
        Some(values[0].1)
    } else {
        None
    };
    (result, problems)
}

fn add_int_candidate(
    candidates: &mut Vec<(String, i64)>,
    problems: &mut Vec<String>,
    value: Option<&PValue>,
    source: &str,
) {
    if let Some(v) = value {
        if matches!(v, PValue::Obj(_)) {
            let (parsed, mut record_problems) = parse_budget_record(v, source);
            problems.append(&mut record_problems);
            if let Some(budget) = parsed {
                candidates.push((source.to_string(), budget));
            }
            return;
        }
    }
    let (ok, resolved, mut value_problems) = check_budget_value(value, source);
    if ok {
        candidates.push((source.to_string(), resolved.unwrap()));
    } else {
        problems.append(&mut value_problems);
    }
}

fn dedupe(items: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn budget_value_or_null(value: Option<i64>) -> PValue {
    value.map(PValue::int).unwrap_or(PValue::Null)
}

fn extract_preregistered_budget(path: &Path) -> PValue {
    let doc = match read_json_pv(path) {
        Ok(doc) => doc,
        Err(error) => {
            return PValue::obj(vec![
                ("ok", PValue::Bool(false)),
                ("budget", PValue::Null),
                ("sources", PValue::Arr(Vec::new())),
                (
                    "problems",
                    PValue::Arr(vec![PValue::str(format!(
                        "preregistration-unreadable:{}:{error}",
                        path.display()
                    ))]),
                ),
            ])
        }
    };
    if let Err(message) = reuse_guard::refuse_pvalue("sealed_spend_gate attempt budget", &doc) {
        return PValue::obj(vec![
            ("ok", PValue::Bool(false)),
            ("budget", PValue::Null),
            ("sources", PValue::Arr(Vec::new())),
            ("problems", PValue::Arr(vec![PValue::str(message)])),
        ]);
    }
    if !matches!(doc, PValue::Obj(_)) {
        return PValue::obj(vec![
            ("ok", PValue::Bool(false)),
            ("budget", PValue::Null),
            ("sources", PValue::Arr(Vec::new())),
            (
                "problems",
                PValue::Arr(vec![PValue::str("preregistration-not-an-object")]),
            ),
        ]);
    }
    let mut problems: Vec<String> = Vec::new();
    let mut candidates: Vec<(String, i64)> = Vec::new();
    let targets = doc.get("targets").and_then(PValue::as_arr);
    let mut target_missing: Vec<String> = Vec::new();
    if let Some(targets) = targets {
        for (index, target) in targets.iter().enumerate() {
            if !matches!(target, PValue::Obj(_)) {
                continue;
            }
            let label = format!("targets[{index}]");
            let mut found_target_budget = false;
            for key in BUDGET_RECORD_INTS {
                if let Some(value) = target.get(key) {
                    found_target_budget = true;
                    add_int_candidate(
                        &mut candidates,
                        &mut problems,
                        Some(value),
                        &format!("{label}.{key}"),
                    );
                }
            }
            if !found_target_budget {
                let task = target.get("task");
                let truthy = task
                    .map(|v| match v {
                        PValue::Null => false,
                        PValue::Str(s) => !s.is_empty(),
                        PValue::Bool(b) => *b,
                        PValue::Int(n) => *n != 0,
                        PValue::UInt(n) => *n != 0,
                        PValue::Float(n) => *n != 0.0,
                        PValue::Arr(a) => !a.is_empty(),
                        PValue::Obj(o) => !o.is_empty(),
                    })
                    .unwrap_or(false);
                target_missing.push(if truthy {
                    py_str_value(task)
                } else {
                    label.clone()
                });
            }
        }
    }
    let mut global_present = false;
    if let Some(value) = doc.get("per_target_attempt_budget") {
        global_present = true;
        add_int_candidate(
            &mut candidates,
            &mut problems,
            Some(value),
            "per_target_attempt_budget",
        );
    }
    if let Some(value) = doc.get("attempt_budget") {
        global_present = true;
        add_int_candidate(
            &mut candidates,
            &mut problems,
            Some(value),
            "attempt_budget",
        );
    }
    if let Some(attempt) = doc.get("attempt") {
        if matches!(attempt, PValue::Obj(_)) {
            if let Some(value) = attempt.get("attempt_budget") {
                global_present = true;
                add_int_candidate(
                    &mut candidates,
                    &mut problems,
                    Some(value),
                    "attempt.attempt_budget",
                );
            }
        }
    }
    if !target_missing.is_empty() && !global_present {
        problems.push(format!(
            "attempt-budget:missing-for-target:{}",
            target_missing.join(",")
        ));
    }

    if candidates.is_empty() {
        if problems.is_empty() {
            problems.push("attempt-budget:missing".to_string());
        }
        return PValue::obj(vec![
            ("ok", PValue::Bool(false)),
            ("budget", PValue::Null),
            ("sources", PValue::Arr(Vec::new())),
            (
                "problems",
                PValue::Arr(dedupe(problems).into_iter().map(PValue::str).collect()),
            ),
        ]);
    }
    let mut budgets: Vec<i64> = candidates.iter().map(|(_, b)| *b).collect();
    budgets.sort_unstable();
    budgets.dedup();
    if budgets.len() != 1 {
        problems.push(format!(
            "attempt-budget:conflicting:{}",
            candidates
                .iter()
                .map(|(source, budget)| format!("{source}={budget}"))
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    let ok = problems.is_empty() && budgets.len() == 1;
    let budget = if budgets.len() == 1 && ok {
        Some(budgets[0])
    } else {
        None
    };
    PValue::obj(vec![
        ("ok", PValue::Bool(ok)),
        ("budget", budget_value_or_null(budget)),
        (
            "sources",
            PValue::Arr(
                candidates
                    .iter()
                    .map(|(source, _)| PValue::str(source.clone()))
                    .collect(),
            ),
        ),
        (
            "problems",
            PValue::Arr(dedupe(problems).into_iter().map(PValue::str).collect()),
        ),
    ])
}

pub fn check_preregistration_attempt_budget(prereg_path: &Path) -> PValue {
    extract_preregistered_budget(prereg_path)
}

pub fn evaluate_preregistration_gate(
    prereg_path: &Path,
    repo: &Path,
    frozen_json: Option<&Path>,
    sealed_manifest: Option<&Path>,
    freeze_attestation: Option<&Path>,
    timeout_secs: u64,
    require_attempt_budget: bool,
) -> PValue {
    let mut attempt_budget_report: Option<PValue> = None;
    if require_attempt_budget {
        let report = check_preregistration_attempt_budget(prereg_path);
        if report.get_bool("ok") != Some(true) {
            let problems: Vec<String> = report
                .get("problems")
                .and_then(PValue::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .filter(|v: &Vec<String>| !v.is_empty())
                .unwrap_or_else(|| vec!["invalid-budget".to_string()]);
            return PValue::obj(vec![
                ("ok", PValue::Bool(false)),
                (
                    "reason",
                    PValue::str(format!("attempt-budget-refused:{}", problems.join(";"))),
                ),
                ("results", PValue::Arr(Vec::new())),
                ("attempt_budget", report),
            ]);
        }
        attempt_budget_report = Some(report);
    }
    let targets = match targets_from_preregistration(prereg_path, repo) {
        Ok(targets) => targets,
        Err(error) => {
            let mut members = vec![
                ("ok".to_string(), PValue::Bool(false)),
                ("reason".to_string(), PValue::str(error.reason)),
                ("results".to_string(), PValue::Arr(Vec::new())),
            ];
            if let Some(report) = attempt_budget_report {
                members.push(("attempt_budget".to_string(), report));
            }
            return PValue::Obj(members);
        }
    };
    let mut results: Vec<PValue> = Vec::new();
    for target in &targets {
        let result = evaluate_plan_only_target(
            target,
            repo,
            frozen_json,
            sealed_manifest,
            freeze_attestation,
            timeout_secs,
        );
        results.push(result);
    }
    let ok = results.iter().all(ok_report);
    let reason = if ok {
        PValue::Null
    } else {
        results
            .iter()
            .find(|result| !ok_report(result))
            .and_then(|result| result.get("reason").cloned())
            .unwrap_or(PValue::Null)
    };
    let mut members = vec![
        ("ok".to_string(), PValue::Bool(ok)),
        ("reason".to_string(), reason),
        ("results".to_string(), PValue::Arr(results)),
    ];
    if let Some(report) = attempt_budget_report {
        members.push(("attempt_budget".to_string(), report));
    }
    PValue::Obj(members)
}

pub fn require_preregistration_gate(
    prereg_path: &Path,
    repo: &Path,
    frozen_json: Option<&Path>,
    sealed_manifest: Option<&Path>,
    freeze_attestation: Option<&Path>,
    timeout_secs: u64,
) -> Result<PValue, PlanGateRefused> {
    let report = evaluate_preregistration_gate(
        prereg_path,
        repo,
        frozen_json,
        sealed_manifest,
        freeze_attestation,
        timeout_secs,
        false,
    );
    if report.get_bool("ok") != Some(true) {
        let reason = report
            .get_str("reason")
            .unwrap_or("plan-gate-refused")
            .to_string();
        return Err(PlanGateRefused::new(reason, report));
    }
    Ok(report)
}

fn print_result(result: &PValue) {
    if let Some(stdout_text) = result.get_str("stdout") {
        for line in gov_util::splitlines_py(stdout_text) {
            println!("  {line}");
        }
    }
    if let Some(stderr_text) = result.get_str("stderr") {
        if !stderr_text.is_empty() {
            for line in gov_util::splitlines_py(stderr_text) {
                println!("  stderr: {line}");
            }
        }
    }
    if result.get_bool("ok") == Some(true) {
        println!(
            "PLAN_GATE OK task={} arch={} op={} expected_route={} observed_route={} rc={} answer_written=no workdir_entries=0",
            py_str_value(result.get("task")),
            py_str_value(result.get("arch")),
            py_str_value(result.get("op")),
            py_str_value(result.get("expected_route")),
            py_str_value(result.get("observed_route")),
            py_str_value(result.get("returncode")),
        );
    } else {
        println!(
            "PLAN_GATE REFUSED task={} arch={} op={} reason={}",
            py_str_value(result.get("task")),
            py_str_value(result.get("arch")),
            py_str_value(result.get("op")),
            py_str_value(result.get("reason")),
        );
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut preregistration: Option<PathBuf> = None;
    let mut task: Option<String> = None;
    let mut arch: Option<String> = None;
    let mut op: Option<String> = None;
    let mut object: Option<String> = None;
    let mut query: Option<String> = None;
    let mut frozen: Option<PathBuf> = None;
    let mut sealed_manifest: Option<PathBuf> = None;
    let mut freeze_attestation: Option<PathBuf> = None;
    let mut timeout: u64 = 120;
    let mut require_attempt_budget = false;
    let mut as_json = false;
    let mut i = 0usize;
    let needs_value = |i: usize| -> i32 {
        let _ = i;
        2
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--preregistration" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("sealed_spend_gate: error: argument --preregistration: expected one argument");
                    return needs_value(i);
                }
                preregistration = Some(PathBuf::from(&argv[i]));
            }
            "--task" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                task = Some(argv[i].clone());
            }
            "--arch" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                arch = Some(argv[i].clone());
            }
            "--op" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                op = Some(argv[i].clone());
            }
            "--object" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                object = Some(argv[i].clone());
            }
            "--query" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                query = Some(argv[i].clone());
            }
            "--frozen" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                frozen = Some(PathBuf::from(&argv[i]));
            }
            "--sealed-manifest" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                sealed_manifest = Some(PathBuf::from(&argv[i]));
            }
            "--freeze-attestation" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                freeze_attestation = Some(PathBuf::from(&argv[i]));
            }
            "--timeout" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                timeout = match argv[i].parse::<u64>() {
                    Ok(v) => v,
                    Err(_) => {
                        eprintln!(
                            "sealed_spend_gate: error: argument --timeout: invalid int value: '{}'",
                            argv[i]
                        );
                        return 2;
                    }
                };
            }
            "--require-attempt-budget" => require_attempt_budget = true,
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("usage: sealed_spend_gate [-h] [--preregistration PATH] [--task TASK] [--arch ARCH] [--op OP] [--object PATH] [--query PATH] [--frozen PATH] [--sealed-manifest PATH] [--freeze-attestation PATH] [--timeout N] [--require-attempt-budget] [--json]");
                return 0;
            }
            other => {
                eprintln!("sealed_spend_gate: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let explicit_all =
        task.is_some() && arch.is_some() && op.is_some() && object.is_some() && query.is_some();
    let any_explicit =
        task.is_some() || arch.is_some() || op.is_some() || object.is_some() || query.is_some();
    if preregistration.is_none() && !explicit_all {
        eprintln!("sealed_spend_gate: error: give --preregistration or all of --task/--arch/--op/--object/--query");
        return 2;
    }
    if preregistration.is_some() && any_explicit {
        eprintln!("sealed_spend_gate: error: --preregistration and explicit target arguments are mutually exclusive");
        return 2;
    }
    if require_attempt_budget && preregistration.is_none() {
        eprintln!("sealed_spend_gate: error: --require-attempt-budget requires --preregistration");
        return 2;
    }
    let frozen_ref = frozen.as_deref();
    let manifest_ref = sealed_manifest.as_deref();
    let attestation_ref = freeze_attestation.as_deref();
    let (results, report): (Vec<PValue>, PValue) = if let Some(prereg) = &preregistration {
        let report = evaluate_preregistration_gate(
            prereg,
            &root,
            frozen_ref,
            manifest_ref,
            attestation_ref,
            timeout,
            require_attempt_budget,
        );
        let results = report
            .get("results")
            .and_then(PValue::as_arr)
            .map(|v| v.to_vec())
            .unwrap_or_default();
        if report.get("reason").map(|r| !r.is_null()).unwrap_or(false) && results.is_empty() {
            println!(
                "PLAN_GATE REFUSED preregistration={} reason={}",
                prereg.display(),
                py_str_value(report.get("reason"))
            );
            println!("PLAN_GATE REFUSED count=0");
            return 1;
        }
        (results, report)
    } else {
        let target = PValue::obj(vec![
            ("task", PValue::str(task.clone().unwrap_or_default())),
            ("arch", PValue::str(arch.clone().unwrap_or_default())),
            ("op", PValue::str(op.clone().unwrap_or_default())),
            ("object", PValue::str(object.clone().unwrap_or_default())),
            ("query", PValue::str(query.clone().unwrap_or_default())),
        ]);
        let result = evaluate_plan_only_target(
            &target,
            &root,
            frozen_ref,
            manifest_ref,
            attestation_ref,
            timeout,
        );
        let results = vec![result.clone()];
        let report = PValue::obj(vec![
            (
                "ok",
                result.get("ok").cloned().unwrap_or(PValue::Bool(false)),
            ),
            (
                "reason",
                result.get("reason").cloned().unwrap_or(PValue::Null),
            ),
            ("results", PValue::Arr(results.clone())),
        ]);
        (results, report)
    };
    if as_json {
        println!("{}", report.dumps_pretty(2, true, true));
    } else {
        for result in &results {
            print_result(result);
        }
        if report.get_bool("ok") == Some(true) {
            println!("PLAN_GATE_ALL_OK count={}", results.len());
        } else {
            println!(
                "PLAN_GATE REFUSED count={} reason={}",
                results.len(),
                py_str_value(report.get("reason"))
            );
        }
    }
    if report.get_bool("ok") == Some(true) {
        0
    } else {
        1
    }
}
