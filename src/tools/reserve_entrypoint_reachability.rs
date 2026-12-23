//! Eligibility reachability through the exact frozen production entry point
//! (T11.118.18).
//!
//! The frozen v4 eligibility rule accepts a same-shape private witness that was
//! kernel-checked by the construction machinery.  This additive rule strengthens
//! eligibility: a shape class is reachable only when at least one private
//! development witness is *also* demonstrated through the exact frozen
//! production entry point chain — the plan-only route gate
//! (`sealed_spend_gate::evaluate_plan_only_target`) invoking the frozen emitter
//! inside `tools/sealed_jail.sh --plan-only` with the frozen emitter SHA-256
//! from `research/sealed/frozen.json`.
//!
//! Safety properties:
//!
//! * only `private_dev_corpus` witnesses are accepted; an exposed-only witness
//!   does not satisfy the new rule;
//! * the target task must be a reserve task and the rehearsal must name only a
//!   private dev-corpus witness, never a protected reserve target;
//! * rehearsal never spends reserve budget (`reserve_spend_applied=false`) and
//!   never probes a protected target before preregistration
//!   (`protected_target_probed=false`);
//! * paths outside `research/dev-corpus/`, proof paths, `.ml` files and sealed
//!   `.bench` trees are refused before reading;
//! * the frozen JSON and native modules remain untouched, so frozen-oracle
//!   parity is preserved; gates can consume this report as an additional
//!   precondition.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::reserve_scope;
use crate::tools::sealed_common;
use crate::tools::sealed_spend_gate;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.reserve-entrypoint-reachability/v1";
pub const REHEARSAL_SCHEMA: &str = "tekmerion.reserve-entrypoint-rehearsal/v1";
pub const TASK: &str = "T11.118.18";
pub const RULE: &str = "Eligibility additionally requires a demonstrated same-shape PRIVATE development witness through the exact frozen production entry point chain: sealed_spend_gate::evaluate_plan_only_target -> tools/sealed_jail.sh --plan-only with the frozen emitter SHA-256 pinned in research/sealed/frozen.json, and excludes targets recorded spent in research/axis-a/sealed-reserve-spent.json or development-exposed in research/axis-a/disclosed-development-allowlist.json. Exposed-only witnesses, mathematical construction machinery alone, and protected-target probes before preregistration do not qualify. No reserve spend is applied.";
pub const DEFAULT_WITNESS_REL: &str = "research/axis-a/reserve-shape-witnesses.json";
pub const DEFAULT_CONTRACTS_REL: &str = "research/axis-a/reserve-target-contracts-v4.json";
pub const DEFAULT_REHEARSAL_REL: &str = "research/receipts/t11_118_18-entrypoint-rehearsal.json";
pub const FROZEN_REL: &str = "research/sealed/frozen.json";
pub const JAIL_REL: &str = "tools/sealed_jail.sh";
pub const RESERVE_REL: &str = "research/axis-a/sealed-reserve.json";
pub const SPENT_REL: &str = "research/axis-a/sealed-reserve-spent.json";
pub const DEV_ALLOWLIST_REL: &str = "research/axis-a/disclosed-development-allowlist.json";
pub const EXACT_ENTRY_POINT: &str =
    "sealed_spend_gate::evaluate_plan_only_target -> tools/sealed_jail.sh --plan-only";

fn pv_str(value: Option<&PValue>) -> String {
    match value {
        Some(PValue::Str(text)) => text.clone(),
        _ => String::new(),
    }
}

fn pv_i64(value: Option<&PValue>) -> Option<i64> {
    match value {
        Some(PValue::Int(n)) => Some(*n),
        Some(PValue::UInt(n)) if *n <= i64::MAX as u64 => Some(*n as i64),
        _ => None,
    }
}

fn pv_bool(value: Option<&PValue>) -> Option<bool> {
    match value {
        Some(PValue::Bool(v)) => Some(*v),
        _ => None,
    }
}

fn pv_str_list(value: Option<&PValue>) -> Vec<String> {
    match value {
        Some(PValue::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                PValue::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn guarded_private_path(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let normalized = rel.replace('\\', "/");
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.contains("/../")
        || normalized.starts_with("../")
        || normalized.ends_with(".ml")
        || normalized.contains("/proofs/")
        || normalized.contains("/.bench/s2n-bignum")
        || normalized.contains("/.bench/sealed")
        || normalized.contains("/.bench/ml_files")
        || normalized.contains("/.bench/toplevel-thms")
    {
        return Err(format!("forbidden or non-relative private path: {rel}"));
    }
    if !normalized.starts_with("research/dev-corpus/") {
        return Err(format!(
            "rehearsal input is not under research/dev-corpus/: {rel}"
        ));
    }
    let path = root.join(&normalized);
    if !path.is_file() {
        return Err(format!("private input missing: {rel}"));
    }
    Ok(path)
}

fn sha256_path(path: &Path) -> Result<String, String> {
    sha256::hex_file(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn load_reserve_tasks(root: &Path) -> Result<BTreeSet<String>, String> {
    let path = root.join(RESERVE_REL);
    let doc = sealed_common::read_json_pv(&path)?;
    let tasks = doc
        .get("tasks")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "reserve document has no tasks array".to_string())?;
    Ok(tasks
        .iter()
        .filter_map(|item| item.as_str().map(str::to_string))
        .collect())
}

fn load_task_keys(root: &Path, rel: &str, what: &str) -> Result<BTreeSet<String>, String> {
    let path = root.join(rel);
    let doc = sealed_common::read_json_pv(&path)?;
    let map = doc
        .get("spent")
        .and_then(PValue::as_obj)
        .ok_or_else(|| format!("{what} {rel} has no spent object"))?;
    Ok(map.iter().map(|(task, _)| task.clone()).collect())
}

fn load_reserve_exclusions(root: &Path) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
    let spent = load_task_keys(root, SPENT_REL, "spent manifest")?;
    let development_exposed =
        load_task_keys(root, DEV_ALLOWLIST_REL, "development-exposed allowlist")?;
    Ok((spent, development_exposed))
}

fn operation_for_class(operation_class: &str) -> Option<&'static str> {
    match operation_class {
        "forward_montgomery_conversion" => Some("tomont"),
        "constant_multiply_mod" => Some("cmul"),
        _ => None,
    }
}

fn expected_route(op: &str) -> Option<&'static str> {
    sealed_spend_gate::EXPECTED_ROUTES
        .iter()
        .find(|(name, _)| *name == op)
        .map(|(_, route)| *route)
}

fn frozen_emitter_pin(root: &Path, arch: &str) -> Result<(String, String, String), String> {
    let frozen_path = root.join(FROZEN_REL);
    let frozen_sha = sha256_path(&frozen_path)?;
    let frozen = sealed_common::read_json_pv(&frozen_path)?;
    let wanted = if arch == "arm" { "emit" } else { "emit_x86" };
    let rows = frozen
        .get("engine_binaries")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "frozen.json has no engine_binaries".to_string())?;
    let entry = rows
        .iter()
        .find(|row| row.get_str("name") == Some(wanted))
        .ok_or_else(|| format!("frozen.json has no engine binary {wanted}"))?;
    let path = entry
        .get_str("path")
        .ok_or_else(|| format!("frozen engine binary {wanted} lacks path"))?
        .to_string();
    let sha = entry
        .get_str("sha256")
        .ok_or_else(|| format!("frozen engine binary {wanted} lacks sha256"))?
        .to_string();
    Ok((path, sha, frozen_sha))
}

fn validate_rehearsal_record(
    root: &Path,
    record: &PValue,
    witness: &PValue,
    contract: &PValue,
    reserve_tasks: &BTreeSet<String>,
) -> Result<(), String> {
    if !matches!(record, PValue::Obj(_)) {
        return Err("rehearsal record is not an object".to_string());
    }
    if pv_str(record.get("schema")) != REHEARSAL_SCHEMA {
        return Err("rehearsal record schema is not the rehearsal schema".to_string());
    }
    let witness_task = pv_str(witness.get("task"));
    let record_task = pv_str(record.get("witness_task"));
    if record_task != witness_task {
        return Err(format!(
            "rehearsal witness_task {record_task:?} != private witness {witness_task:?}"
        ));
    }
    if witness.get_str("source_class") != Some("private_dev_corpus") {
        return Err("rehearsal witness is not a private_dev_corpus witness".to_string());
    }
    if reserve_tasks.contains(&witness_task) {
        return Err("rehearsal names a protected reserve target as witness".to_string());
    }
    let record_shape = pv_str(record.get("witness_shape_class"));
    let contract_shape = pv_str(contract.get("query_shape_class"));
    if record_shape != contract_shape {
        return Err(format!(
            "rehearsal witness shape {record_shape:?} != target contract shape {contract_shape:?}"
        ));
    }
    let operation_class = pv_str(contract.get("operation_class"));
    let Some(op) = operation_for_class(&operation_class) else {
        return Err(format!(
            "no frozen plan-only entry route is registered for operation_class {operation_class:?}"
        ));
    };
    let arch = pv_str(contract.get("arch"));
    let normalized_arch = if arch == "arm" { "arm" } else { "x86" };
    let record_arch = pv_str(record.get("arch"));
    if record_arch != normalized_arch {
        return Err(format!(
            "rehearsal arch {record_arch:?} != target contract arch {normalized_arch:?}"
        ));
    }
    if pv_str(record.get("op")) != op {
        return Err(format!(
            "rehearsal op {:?} != expected frozen route op {op:?}",
            pv_str(record.get("op"))
        ));
    }
    let Some(expected) = expected_route(op) else {
        return Err(format!("no registered route for op {op:?}"));
    };
    if pv_str(record.get("expected_route")) != expected {
        return Err("rehearsal expected_route does not match the frozen route".to_string());
    }
    if pv_str(record.get("entry_point")) != EXACT_ENTRY_POINT {
        return Err(format!(
            "rehearsal entry_point {:?} is not the exact frozen production entry point",
            pv_str(record.get("entry_point"))
        ));
    }
    if pv_str(record.get("jail_path")) != JAIL_REL {
        return Err("rehearsal jail_path is not tools/sealed_jail.sh".to_string());
    }
    let jail_hash = sha256_path(&root.join(JAIL_REL))?;
    if pv_str(record.get("jail_sha256")) != jail_hash {
        return Err("rehearsal jail_sha256 does not match the frozen jail driver".to_string());
    }
    let (frozen_emitter_path, frozen_emitter_sha, frozen_sha) =
        frozen_emitter_pin(root, normalized_arch)?;
    if pv_str(record.get("emitter_path")) != frozen_emitter_path
        || pv_str(record.get("emitter_sha256")) != frozen_emitter_sha
    {
        return Err("rehearsal emitter pin disagrees with research/sealed/frozen.json".to_string());
    }
    if pv_str(record.get("frozen_path")) != FROZEN_REL
        || pv_str(record.get("frozen_sha256")) != frozen_sha
    {
        return Err("rehearsal frozen pin disagrees with research/sealed/frozen.json".to_string());
    }
    let emitter_actual = sha256_path(&root.join(&frozen_emitter_path))?;
    if emitter_actual != frozen_emitter_sha {
        return Err("frozen emitter file SHA-256 does not match frozen.json".to_string());
    }
    let object_rel = pv_str(record.get("object_path"));
    let query_rel = pv_str(record.get("query_path"));
    let object_path = guarded_private_path(root, &object_rel)?;
    let query_path = guarded_private_path(root, &query_rel)?;
    if pv_str(record.get("object_sha256")) != sha256_path(&object_path)? {
        return Err("rehearsal object_sha256 does not match the private object".to_string());
    }
    if pv_str(record.get("query_sha256")) != sha256_path(&query_path)? {
        return Err("rehearsal query_sha256 does not match the private query".to_string());
    }
    if pv_i64(record.get("returncode")) != Some(0) {
        return Err("rehearsal returncode is not 0".to_string());
    }
    if pv_str(record.get("observed_route")) != expected {
        return Err(format!(
            "rehearsal observed_route {:?} != expected route {expected:?}",
            pv_str(record.get("observed_route"))
        ));
    }
    let routes = pv_str_list(record.get("routes"));
    if !routes.iter().any(|route| route == expected) {
        return Err("rehearsal routes do not include the expected frozen route".to_string());
    }
    if pv_bool(record.get("answer_written")) != Some(false) {
        return Err("plan-only rehearsal must not write an answer".to_string());
    }
    let workdir_entries = record
        .get("workdir_entries")
        .and_then(PValue::as_arr)
        .map(|items| items.len())
        .unwrap_or(1);
    if workdir_entries != 0 {
        return Err("plan-only rehearsal workdir must have zero entries".to_string());
    }
    if pv_bool(record.get("protected_target_probed")) != Some(false) {
        return Err("rehearsal must not probe a protected target".to_string());
    }
    if pv_bool(record.get("reserve_spend_applied")) != Some(false) {
        return Err("rehearsal must not apply a reserve spend".to_string());
    }
    let command = record.get("command");
    let command_text = match command {
        Some(PValue::Arr(items)) => items
            .iter()
            .filter_map(|item| item.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        Some(PValue::Str(text)) => text.clone(),
        _ => String::new(),
    };
    if !command_text.contains("--plan-only") || !command_text.contains("sealed_jail.sh") {
        return Err("rehearsal command does not show the jail --plan-only entry".to_string());
    }
    if reserve_tasks
        .iter()
        .any(|task| !task.is_empty() && command_text.contains(task))
    {
        return Err("rehearsal command names a protected reserve target".to_string());
    }
    Ok(())
}

fn find_rehearsal<'a>(doc: &'a PValue, witness_task: &str) -> Option<&'a PValue> {
    doc.get("records")
        .and_then(PValue::as_arr)
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.get_str("witness_task") == Some(witness_task))
        })
}

/// Audit the committed witness/contract/rehearsal documents.
pub fn audit(
    root: &Path,
    witness_path: Option<&Path>,
    contracts_path: Option<&Path>,
    rehearsal_path: Option<&Path>,
) -> Result<PValue, String> {
    let witness_doc = reserve_scope::load_witnesses(root, witness_path)?;
    let contracts_doc = reserve_scope::load_target_contracts_v4(root, contracts_path)?;
    let rehearsal_file = rehearsal_path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(DEFAULT_REHEARSAL_REL));
    let rehearsal_doc = if rehearsal_file.is_file() {
        sealed_common::read_json_pv(&rehearsal_file)?
    } else {
        PValue::obj(vec![
            ("schema", PValue::str(REHEARSAL_SCHEMA)),
            ("records", PValue::Arr(Vec::new())),
        ])
    };
    let reserve_tasks = load_reserve_tasks(root)?;
    let (spent_tasks, development_exposed_tasks) = load_reserve_exclusions(root)?;
    let contracts_rows = contracts_doc
        .get("rows")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "v4 target contracts has no rows".to_string())?;
    let mut rows: Vec<PValue> = Vec::new();
    let mut targets_total = 0i64;
    let mut targets_v4_supported = 0i64;
    let mut eligible_count = 0i64;
    let mut private_only_count = 0i64;
    let mut excluded_spent_count = 0i64;
    let mut excluded_development_count = 0i64;
    for contract in contracts_rows {
        targets_total += 1;
        let task = pv_str(contract.get("task"));
        let supported = contract.get_bool("v4_supported") == Some(true);
        if !supported {
            rows.push(PValue::obj(vec![
                ("task", PValue::str(task)),
                ("v4_supported", PValue::Bool(false)),
                ("eligible", PValue::Bool(false)),
                (
                    "reasons",
                    PValue::Arr(vec![PValue::str("v4 contract unsupported")]),
                ),
            ]));
            continue;
        }
        targets_v4_supported += 1;
        let shape_class = pv_str(contract.get("query_shape_class"));
        let entry = witness_doc
            .get("classes")
            .and_then(|classes| classes.get(&shape_class));
        let witnesses: Vec<PValue> = entry
            .and_then(|entry| entry.get("witnesses"))
            .and_then(PValue::as_arr)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let mut private_witnesses: Vec<PValue> = Vec::new();
        let mut exposed_witnesses: Vec<PValue> = Vec::new();
        for witness in &witnesses {
            let source = witness.get_str("source_class").unwrap_or("");
            let (ok, _reason) = reserve_scope::validate_witness_v4(witness, contract, root);
            if !ok {
                continue;
            }
            if source == "private_dev_corpus" {
                private_witnesses.push(witness.clone());
            } else if source == "exposed" {
                exposed_witnesses.push(witness.clone());
            }
        }
        let old_rule_would_accept = !private_witnesses.is_empty() || !exposed_witnesses.is_empty();
        let private_only = !private_witnesses.is_empty();
        if private_only {
            private_only_count += 1;
        }
        let mut reason_list: Vec<String> = Vec::new();
        if !private_only {
            if exposed_witnesses.is_empty() {
                reason_list.push("no valid same-shape kernel-checked witness".to_string());
            } else {
                reason_list.push(
                    "exposed-only witness does not satisfy private-witness-only rule".to_string(),
                );
            }
        }
        let mut rehearsed: Vec<String> = Vec::new();
        let mut rejected: Vec<String> = Vec::new();
        for witness in &private_witnesses {
            let witness_task = pv_str(witness.get("task"));
            match find_rehearsal(&rehearsal_doc, &witness_task) {
                Some(record) => {
                    match validate_rehearsal_record(root, record, witness, contract, &reserve_tasks)
                    {
                        Ok(()) => rehearsed.push(witness_task),
                        Err(error) => {
                            rejected.push(format!("{witness_task}: {error}"));
                        }
                    }
                }
                None => rejected.push(format!("{witness_task}: no entrypoint rehearsal record")),
            }
        }
        let spent_target = spent_tasks.contains(&task);
        let development_exposed_target = development_exposed_tasks.contains(&task);
        let excluded_by_reserve_metadata = spent_target || development_exposed_target;
        if spent_target {
            excluded_spent_count += 1;
        }
        if development_exposed_target {
            excluded_development_count += 1;
        }
        let exact_reachability = !rehearsed.is_empty() && !excluded_by_reserve_metadata;
        let eligible = private_only && exact_reachability && !excluded_by_reserve_metadata;
        if excluded_by_reserve_metadata {
            let mut why = Vec::new();
            if spent_target {
                why.push(format!("recorded spent in {SPENT_REL}"));
            }
            if development_exposed_target {
                why.push(format!("development-exposed in {DEV_ALLOWLIST_REL}"));
            }
            reason_list.insert(
                0,
                format!(
                    "excluded from reserve eligibility: target is {}",
                    why.join(" and ")
                ),
            );
        } else if eligible {
            eligible_count += 1;
        } else if private_only && !rehearsed.is_empty() && rejected.is_empty() {
            reason_list.push("no rehearsed private witness".to_string());
        }
        if !rejected.is_empty() {
            reason_list.extend(rejected.iter().cloned());
        }
        if eligible {
            reason_list.insert(
                0,
                "eligible: private dev witness demonstrated through the exact frozen production entry point; no protected target probed and no spend applied".to_string(),
            );
        }
        rows.push(PValue::obj(vec![
            ("task", PValue::str(task)),
            ("v4_supported", PValue::Bool(true)),
            ("query_shape_class", PValue::str(shape_class)),
            (
                "operation_class",
                contract
                    .get("operation_class")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            ("private_witness_only", PValue::Bool(private_only)),
            ("old_rule_would_accept", PValue::Bool(old_rule_would_accept)),
            ("spent_target", PValue::Bool(spent_target)),
            (
                "development_exposed_target",
                PValue::Bool(development_exposed_target),
            ),
            (
                "excluded_by_reserve_metadata",
                PValue::Bool(excluded_by_reserve_metadata),
            ),
            (
                "exact_entrypoint_reachability",
                PValue::Bool(exact_reachability),
            ),
            ("eligible", PValue::Bool(eligible)),
            (
                "private_witness_tasks",
                PValue::Arr(
                    private_witnesses
                        .iter()
                        .map(|w| PValue::str(pv_str(w.get("task"))))
                        .collect(),
                ),
            ),
            (
                "rehearsed_entrypoint_tasks",
                PValue::Arr(rehearsed.into_iter().map(PValue::str).collect()),
            ),
            (
                "reasons",
                PValue::Arr(reason_list.into_iter().map(PValue::str).collect()),
            ),
        ]));
    }
    rows.sort_by(|a, b| pv_str(a.get("task")).cmp(&pv_str(b.get("task"))));
    let witness_file = witness_path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(DEFAULT_WITNESS_REL));
    let contracts_file = contracts_path
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(DEFAULT_CONTRACTS_REL));
    let source = |path: &Path| -> PValue {
        let raw = fs::read(path).unwrap_or_default();
        PValue::obj(vec![
            (
                "path",
                PValue::str(
                    path.strip_prefix(root)
                        .map(|p| p.to_string_lossy().replace('\\', "/"))
                        .unwrap_or_else(|_| path.to_string_lossy().into_owned()),
                ),
            ),
            ("bytes", PValue::int(raw.len() as i64)),
            ("sha256", PValue::str(sha256::hex(&raw))),
        ])
    };
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        ("rule", PValue::str(RULE)),
        (
            "entry_point_chain",
            PValue::Arr(vec![
                PValue::str("sealed_spend_gate::evaluate_plan_only_target"),
                PValue::str("tools/sealed_jail.sh --plan-only"),
                PValue::str("frozen emitter sha256 pinned in research/sealed/frozen.json"),
            ]),
        ),
        ("private_witness_only", PValue::Bool(true)),
        ("protected_targets_probed", PValue::Bool(false)),
        ("reserve_spend_applied", PValue::Bool(false)),
        (
            "sources",
            PValue::obj(vec![
                ("witnesses", source(&witness_file)),
                ("target_contracts", source(&contracts_file)),
                ("rehearsal", source(&rehearsal_file)),
                ("spent", source(&root.join(SPENT_REL))),
                ("development_exposed", source(&root.join(DEV_ALLOWLIST_REL))),
            ]),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("targets_total", PValue::int(targets_total)),
                ("targets_v4_supported", PValue::int(targets_v4_supported)),
                ("private_witness_only", PValue::int(private_only_count)),
                ("eligible", PValue::int(eligible_count)),
                ("excluded_spent_targets", PValue::int(excluded_spent_count)),
                (
                    "excluded_development_exposed_targets",
                    PValue::int(excluded_development_count),
                ),
            ]),
        ),
        ("rows", PValue::Arr(rows)),
    ]))
}

fn rehearsal_record_from_gate(
    root: &Path,
    witness_task: &str,
    shape_class: &str,
    arch: &str,
    op: &str,
    object_rel: &str,
    query_rel: &str,
    gate: &PValue,
) -> Result<PValue, String> {
    let object_path = guarded_private_path(root, object_rel)?;
    let query_path = guarded_private_path(root, query_rel)?;
    let jail_path = root.join(JAIL_REL);
    let jail_sha = sha256_path(&jail_path)?;
    let normalized_arch = if arch == "arm" { "arm" } else { "x86" };
    let (emitter_path, emitter_sha, frozen_sha) = frozen_emitter_pin(root, normalized_arch)?;
    let command = gate
        .get("command")
        .cloned()
        .unwrap_or_else(|| PValue::Arr(Vec::new()));
    let workdir_entries = gate
        .get("workdir_entries")
        .cloned()
        .unwrap_or_else(|| PValue::Arr(Vec::new()));
    let answer_written = gate.get_bool("answer_written").unwrap_or(true);
    let returncode = gate.get_i64("returncode").unwrap_or(-1);
    Ok(PValue::obj(vec![
        ("schema", PValue::str(REHEARSAL_SCHEMA)),
        ("witness_task", PValue::str(witness_task)),
        ("witness_shape_class", PValue::str(shape_class)),
        ("arch", PValue::str(normalized_arch)),
        ("op", PValue::str(op)),
        ("object_path", PValue::str(object_rel)),
        ("query_path", PValue::str(query_rel)),
        ("object_sha256", PValue::str(sha256_path(&object_path)?)),
        ("query_sha256", PValue::str(sha256_path(&query_path)?)),
        ("entry_point", PValue::str(EXACT_ENTRY_POINT)),
        ("jail_path", PValue::str(JAIL_REL)),
        ("jail_sha256", PValue::str(jail_sha)),
        ("emitter_path", PValue::str(emitter_path)),
        ("emitter_sha256", PValue::str(emitter_sha)),
        ("frozen_path", PValue::str(FROZEN_REL)),
        ("frozen_sha256", PValue::str(frozen_sha)),
        ("returncode", PValue::int(returncode)),
        (
            "expected_route",
            PValue::str(gate.get_str("expected_route").unwrap_or("")),
        ),
        (
            "observed_route",
            PValue::str(gate.get_str("observed_route").unwrap_or("")),
        ),
        (
            "routes",
            gate.get("routes")
                .cloned()
                .unwrap_or_else(|| PValue::Arr(Vec::new())),
        ),
        ("answer_written", PValue::Bool(answer_written)),
        ("workdir_entries", workdir_entries),
        ("protected_target_probed", PValue::Bool(false)),
        ("reserve_spend_applied", PValue::Bool(false)),
        ("command", command),
        (
            "stdout_sha256",
            PValue::str(sha256::hex(gate.get_str("stdout").unwrap_or("").as_bytes())),
        ),
        (
            "stderr_sha256",
            PValue::str(sha256::hex(gate.get_str("stderr").unwrap_or("").as_bytes())),
        ),
    ]))
}

/// Run the exact frozen production plan-only entry point on a private witness
/// and emit one deterministic rehearsal record.  Refuses anything that is not
/// a committed `private_dev_corpus` witness; never spends.
pub fn rehearse_private_witness(
    root: &Path,
    task: &str,
    arch: &str,
    op: &str,
    object_rel: &str,
    query_rel: &str,
    timeout_secs: u64,
) -> Result<PValue, String> {
    let witness_doc = reserve_scope::load_witnesses(root, None)?;
    let reserve_tasks = load_reserve_tasks(root)?;
    if reserve_tasks.contains(task) {
        return Err("refusing to rehearse a protected reserve target".to_string());
    }
    let mut found: Option<(PValue, String)> = None;
    if let Some(classes) = witness_doc.get("classes").and_then(PValue::as_obj) {
        for (shape_class, entry) in classes {
            if let Some(witnesses) = entry.get("witnesses").and_then(PValue::as_arr) {
                for witness in witnesses {
                    if witness.get_str("task") == Some(task) {
                        let (ok, reason) = reserve_scope::validate_witness(witness, root);
                        if !ok {
                            return Err(format!("witness is not valid: {reason}"));
                        }
                        if witness.get_str("source_class") != Some("private_dev_corpus") {
                            return Err(
                                "rehearsal requires a private_dev_corpus witness".to_string()
                            );
                        }
                        found = Some((witness.clone(), shape_class.clone()));
                    }
                }
            }
        }
    }
    let Some((witness, shape_class)) = found else {
        return Err(format!("no private witness record for task {task}"));
    };
    let normalized_arch = if arch == "arm" { "arm" } else { "x86" };
    if witness.get_str("arch").map(|a| a == normalized_arch) != Some(true) {
        return Err("rehearsal arch disagrees with the private witness arch".to_string());
    }
    let object_path = guarded_private_path(root, object_rel)?;
    let query_path = guarded_private_path(root, query_rel)?;
    let target = PValue::obj(vec![
        ("task", PValue::str(task)),
        ("arch", PValue::str(normalized_arch)),
        ("op", PValue::str(op)),
        (
            "object",
            PValue::str(object_path.to_string_lossy().into_owned()),
        ),
        (
            "query",
            PValue::str(query_path.to_string_lossy().into_owned()),
        ),
    ]);
    let gate =
        sealed_spend_gate::evaluate_plan_only_target(&target, root, None, None, None, timeout_secs);
    if gate.get_bool("ok") != Some(true) {
        return Err(format!(
            "plan-only entry point refused: {}",
            gate.get_str("reason").unwrap_or("unknown")
        ));
    }
    rehearsal_record_from_gate(
        root,
        task,
        &shape_class,
        normalized_arch,
        op,
        object_rel,
        query_rel,
        &gate,
    )
}

fn write_rehearsal_doc(path: &Path, record: PValue) -> Result<(), String> {
    let doc = PValue::obj(vec![
        ("schema", PValue::str(REHEARSAL_SCHEMA)),
        ("records", PValue::Arr(vec![record])),
    ]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", doc.dumps_pretty(2, true, true));
    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut command = "audit".to_string();
    let mut rehearsal: Option<PathBuf> = None;
    let mut witness: Option<PathBuf> = None;
    let mut contracts: Option<PathBuf> = None;
    let mut task = String::new();
    let mut arch = String::new();
    let mut op = String::new();
    let mut object = String::new();
    let mut query = String::new();
    let mut out: Option<PathBuf> = None;
    let mut timeout: u64 = 120;
    let mut i = 0usize;
    let mut take = |argv: &[String], i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        argv.get(*i)
            .cloned()
            .ok_or_else(|| format!("{flag} needs a value"))
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "audit" => command = "audit".to_string(),
            "rehearse" => command = "rehearse".to_string(),
            "--root" => match take(argv, &mut i, "--root") {
                Ok(v) => root = PathBuf::from(v),
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--rehearsal" => match take(argv, &mut i, "--rehearsal") {
                Ok(v) => rehearsal = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--witnesses" => match take(argv, &mut i, "--witnesses") {
                Ok(v) => witness = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--contracts" => match take(argv, &mut i, "--contracts") {
                Ok(v) => contracts = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--task" => match take(argv, &mut i, "--task") {
                Ok(v) => task = v,
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--arch" => match take(argv, &mut i, "--arch") {
                Ok(v) => arch = v,
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--op" => match take(argv, &mut i, "--op") {
                Ok(v) => op = v,
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--object" => match take(argv, &mut i, "--object") {
                Ok(v) => object = v,
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--query" => match take(argv, &mut i, "--query") {
                Ok(v) => query = v,
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--out" => match take(argv, &mut i, "--out") {
                Ok(v) => out = Some(PathBuf::from(v)),
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "--timeout" => match take(argv, &mut i, "--timeout") {
                Ok(v) => timeout = v.parse().unwrap_or(120),
                Err(e) => {
                    eprintln!("reserve_entrypoint_reachability: {e}");
                    return 2;
                }
            },
            "-h" | "--help" => {
                println!(
                    "usage: reserve_entrypoint_reachability audit [--root DIR] [--rehearsal PATH]"
                );
                println!("       reserve_entrypoint_reachability rehearse --task TASK --arch ARCH --op OP --object REL --query REL --out PATH [--root DIR]");
                return 0;
            }
            other => {
                eprintln!("reserve_entrypoint_reachability: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let root = crate::tools::gov_util::realpath_py(&root);
    if command == "rehearse" {
        if task.is_empty()
            || arch.is_empty()
            || op.is_empty()
            || object.is_empty()
            || query.is_empty()
        {
            eprintln!("reserve_entrypoint_reachability: rehearse requires --task --arch --op --object --query");
            return 2;
        }
        let Some(out_path) = out else {
            eprintln!("reserve_entrypoint_reachability: rehearse requires --out");
            return 2;
        };
        return match rehearse_private_witness(&root, &task, &arch, &op, &object, &query, timeout)
            .and_then(|record| write_rehearsal_doc(&out_path, record))
        {
            Ok(()) => {
                println!("wrote {}", out_path.display());
                0
            }
            Err(error) => {
                eprintln!("reserve_entrypoint_reachability: refused: {error}");
                1
            }
        };
    }
    match audit(
        &root,
        witness.as_deref(),
        contracts.as_deref(),
        rehearsal.as_deref(),
    ) {
        Ok(report) => {
            println!("{}", report.dumps_pretty(2, true, true));
            0
        }
        Err(error) => {
            eprintln!("reserve_entrypoint_reachability: {error}");
            1
        }
    }
}
