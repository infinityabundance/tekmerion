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

fn safe_public_path(path: &Path, repo: &Path) -> Result<PathBuf, PlanGateRefused> {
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

pub fn evaluate_preregistration_gate(
    prereg_path: &Path,
    repo: &Path,
    frozen_json: Option<&Path>,
    sealed_manifest: Option<&Path>,
    freeze_attestation: Option<&Path>,
    timeout_secs: u64,
    require_attempt_budget: bool,
) -> PValue {
    if require_attempt_budget {
        return PValue::obj(vec![
            ("ok", PValue::Bool(false)),
            (
                "reason",
                PValue::str("attempt-budget-refused:attempt-budget-check-unported"),
            ),
            ("results", PValue::Arr(Vec::new())),
        ]);
    }
    let targets = match targets_from_preregistration(prereg_path, repo) {
        Ok(targets) => targets,
        Err(error) => {
            return PValue::obj(vec![
                ("ok", PValue::Bool(false)),
                ("reason", PValue::str(error.reason)),
                ("results", PValue::Arr(Vec::new())),
            ])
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
    PValue::obj(vec![
        ("ok", PValue::Bool(ok)),
        ("reason", reason),
        ("results", PValue::Arr(results)),
    ])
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
