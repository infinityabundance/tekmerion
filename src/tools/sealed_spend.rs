//! Native ports of the sealed reserve spend and attempt-2 accounting tools
//! (T11.131.6):
//! * `research/sealed/reserve2/apply_spend.py`
//! * `research/sealed/reserve3/apply_spend.py`
//! * `research/sealed/reserve3/attempt2/apply_spend_attempt2.py`
//! * `research/sealed/reserve3/attempt2/void_attempt1.py`
//! * `research/sealed/reserve3/attempt2/build_run_result.py`
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sealed_spend_gate::{require_preregistration_gate, PlanGateRefused};
use crate::tools::sha256;

#[derive(Debug, Clone)]
pub enum SpendError {
    PlanGate(String),
    Fail(String),
}

impl SpendError {
    fn fail(message: impl Into<String>) -> Self {
        SpendError::Fail(message.into())
    }
}

fn sha256_str(path: &Path) -> Result<String, String> {
    sha256_file(path).map_err(|error| format!("cannot hash {}: {error}", path.display()))
}

fn read_bytes_checked(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn active_tasks(active: &PValue) -> Vec<String> {
    active
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn map_to_pv(map: &BTreeMap<String, PValue>) -> PValue {
    PValue::Obj(map.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

fn map_from_pv(value: Option<&PValue>) -> BTreeMap<String, PValue> {
    let mut out = BTreeMap::new();
    if let Some(PValue::Obj(members)) = value {
        for (k, v) in members {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

// ---------------------------------------------------------------------------
// reserve2/apply_spend.py
// ---------------------------------------------------------------------------

pub const RESERVE2_EXPECTED_ACTIVE_SHA: &str =
    "8699a2a0dada0c3c667a85049fec9c265cfe9186e2dfbe9a7dcdc8604fe1dcf7";
pub const RESERVE2_EXPECTED_ACTIVE_SIZE: usize = 36;
pub const RESERVE2_EXPECTED_SELECTED: [&str; 3] = [
    "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
    "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
    "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
];

pub fn reserve2_apply_spend(root: &Path) -> Result<(), SpendError> {
    let axis = root.join("research/axis-a");
    let active_path = axis.join("sealed-reserve.json");
    let archive_v2 = axis.join("sealed-reserve-v2.json");
    let archive_v2_ots = axis.join("sealed-reserve-v2.json.ots");
    let archive_v1 = axis.join("sealed-reserve-v1.json");
    let archive_v1_ots = axis.join("sealed-reserve-v1.json.ots");
    let spent_path = axis.join("sealed-reserve-spent.json");
    let prereg_path = root.join("research/sealed/reserve2/preregistration.json");

    let active_raw = read_bytes_checked(&active_path).map_err(SpendError::fail)?;
    let active_sha = sha256::hex(&active_raw);
    if active_sha != RESERVE2_EXPECTED_ACTIVE_SHA {
        return Err(SpendError::fail(format!(
            "active reserve sha changed unexpectedly: {active_sha}"
        )));
    }
    let active = read_json_pv_ordered(&active_path).map_err(SpendError::fail)?;
    if active.get_i64("size") != Some(RESERVE2_EXPECTED_ACTIVE_SIZE as i64) {
        return Err(SpendError::fail(format!(
            "active reserve size changed unexpectedly: {}",
            active.get_i64("size").unwrap_or(-1)
        )));
    }
    let archive_v2_raw = read_bytes_checked(&archive_v2).map_err(SpendError::fail)?;
    if archive_v2_raw != active_raw {
        return Err(SpendError::fail(
            "sealed-reserve-v2.json is not byte-identical to the active reserve",
        ));
    }
    if !archive_v2_ots.is_file() {
        return Err(SpendError::fail(
            "sealed-reserve-v2.json.ots must exist before the spend",
        ));
    }
    let prereg = read_json_pv(&prereg_path).map_err(SpendError::fail)?;
    let mut selected: Vec<String> = prereg
        .get("selected_task_ids")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    selected.sort();
    if selected != RESERVE2_EXPECTED_SELECTED {
        return Err(SpendError::fail(format!(
            "preregistered selection disagrees: {}",
            gov_util::py_list_repr(&selected)
        )));
    }
    let tasks = active_tasks(&active);
    for task in &selected {
        if !tasks.contains(task) {
            return Err(SpendError::fail("selected id missing from active reserve"));
        }
    }
    let mut remaining: Vec<String> = tasks
        .iter()
        .filter(|t| !selected.contains(t))
        .cloned()
        .collect();
    remaining.sort();
    if remaining.len() != RESERVE2_EXPECTED_ACTIVE_SIZE - selected.len() {
        return Err(SpendError::fail("remaining count unexpected"));
    }
    let task_list_sha = reserve_digest(&remaining);
    let v1_sha = sha256_str(&archive_v1).map_err(SpendError::fail)?;
    let v1_ots_sha = sha256_str(&archive_v1_ots).map_err(SpendError::fail)?;
    let v2_sha = sha256::hex(&active_raw);
    let v2_ots_sha = sha256_str(&archive_v2_ots).map_err(SpendError::fail)?;
    let new_note = format!(
        "Protected, development-excluded evaluation reserve. The guard refuses every id here in every mode (develop, sealed-eval and spent), and tools/sealed_preflight.py fails if any id leaks into the disclosed allow-list, a spent manifest or a selected population. The original 40-task v1 reserve is archived byte-identically as research/axis-a/sealed-reserve-v1.json (file sha256 {v1_sha}, task-list sha256 d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8) with its OTS proof as research/axis-a/sealed-reserve-v1.json.ots (sha256 {v1_ots_sha}). The 4 ids spent by the preregistered reserve1 jailed run (T11.105.14 / xcii641) are arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT, arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT, x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT, x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT. The current 36-task active list was archived byte-identically as research/axis-a/sealed-reserve-v2.json (file sha256 {v2_sha}, task-list sha256 56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac) with its OTS proof as research/axis-a/sealed-reserve-v2.json.ots (sha256 {v2_ots_sha}) before the reserve2 spend. The 3 ids spent by the preregistered reserve2 jailed run (T11.109.1 / xcii679) are {}; they are recorded in research/axis-a/sealed-reserve-spent.json and removed from this active list (33 remaining).",
        selected.join(", ")
    );
    let mut active_doc = active.clone();
    active_doc.set(
        "generated_for",
        PValue::str("T11.109.1; spent in xcii679 reserve2 run"),
    );
    active_doc.set("size", PValue::int(remaining.len() as i64));
    active_doc.set(
        "tasks",
        PValue::Arr(remaining.iter().map(|s| PValue::str(s)).collect()),
    );
    active_doc.set("sha256", PValue::str(task_list_sha.clone()));
    active_doc.set("note", PValue::str(new_note));
    let new_active_raw = json_indent2_ordered(&active_doc).into_bytes();
    let new_active_sha = sha256::hex(&new_active_raw);

    let spent_raw = read_bytes_checked(&spent_path).map_err(SpendError::fail)?;
    let spent_doc = read_json_pv_ordered(&spent_path).map_err(SpendError::fail)?;
    let mut spent_map = map_from_pv(spent_doc.get("spent"));
    for task in &selected {
        spent_map.insert(
            task.clone(),
            PValue::str(
                "Spent by the preregistered reserve2 jailed run (xcii679 / T11.109.1; research/sealed/reserve2/preregistration.json). Removed from the active 36-task reserve after archiving v2 byte-identically.",
            ),
        );
    }
    let mut spent_doc = spent_doc;
    spent_doc.set("schema", PValue::str("tekmerion.sealed-reserve-spent/v1"));
    spent_doc.set(
        "generated_for",
        PValue::str("xcii679 / T11.109.1 (reserve2 jailed reserve run)"),
    );
    spent_doc.set("run_label", PValue::str("reserve2 (xcii679 / T11.109.1)"));
    spent_doc.set(
        "preregistration",
        PValue::str("research/sealed/reserve2/preregistration.json"),
    );
    spent_doc.set("active_size", PValue::int(remaining.len() as i64));
    spent_doc.set("active_file_sha256", PValue::str(new_active_sha.clone()));
    spent_doc.set(
        "active_task_list_sha256",
        PValue::str(task_list_sha.clone()),
    );
    spent_doc.set(
        "archived_v2",
        PValue::str("research/axis-a/sealed-reserve-v2.json"),
    );
    spent_doc.set("archived_v2_sha256", PValue::str(v2_sha));
    spent_doc.set(
        "archived_v2_ots",
        PValue::str("research/axis-a/sealed-reserve-v2.json.ots"),
    );
    spent_doc.set("archived_v2_ots_sha256", PValue::str(v2_ots_sha));
    spent_doc.set(
        "note",
        PValue::str(
            "The disclosed-development-allowlist is separate and does not list these ids; sealed_preflight --spent-manifest checks that the active reserve is disjoint from both this spent set and the selected population. Spent map accumulates the 4 reserve1 ids and the 3 reserve2 ids (7 total).",
        ),
    );
    spent_doc.set("spent", map_to_pv(&spent_map));
    let new_spent_raw = json_indent2_sorted(&spent_doc).into_bytes();
    write_bytes(&active_path, &new_active_raw).map_err(SpendError::fail)?;
    write_bytes(&spent_path, &new_spent_raw).map_err(SpendError::fail)?;
    println!("active_size {}", remaining.len());
    println!("active_file_sha256 {new_active_sha}");
    println!("active_task_list_sha256 {task_list_sha}");
    println!("spent_record_sha256 {}", sha256::hex(&new_spent_raw));
    println!("spent_count {}", spent_map.len());
    println!("spent_ids {}", selected.join(","));
    Ok(())
}

pub fn reserve2_apply_spend_run_cli(argv: &[String]) -> i32 {
    for arg in argv {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: apply_spend");
                return 0;
            }
            other => {
                eprintln!("apply_spend: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = root_abs();
    match reserve2_apply_spend(&root) {
        Ok(()) => 0,
        Err(SpendError::Fail(message)) => {
            eprintln!("{message}");
            1
        }
        Err(SpendError::PlanGate(reason)) => {
            eprintln!("apply_spend refused: {reason}");
            1
        }
    }
}

// ---------------------------------------------------------------------------
// reserve3/apply_spend.py
// ---------------------------------------------------------------------------

pub const RESERVE3_TARGET: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";
pub const RESERVE3_EXPECTED_ACTIVE_SHA: &str =
    "656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b";
pub const RESERVE3_EXPECTED_ACTIVE_SIZE: usize = 33;
pub const RESERVE3_EXPECTED_ACTIVE_TASK_SHA: &str =
    "a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a";

pub struct SpendSummary {
    pub active_size: usize,
    pub active_file_sha256: String,
    pub active_task_list_sha256: String,
    pub spent_record_sha256: String,
    pub spent_count: usize,
    pub spent_ids: String,
    pub plan_gate_ok: bool,
    pub wrote: bool,
    pub attempt: Option<i64>,
    pub void_record_sha256: Option<String>,
}

pub fn reserve3_apply_spend(root: &Path, check_only: bool) -> Result<SpendSummary, SpendError> {
    reserve3_apply_spend_with_gate(root, check_only, |prereg_path, gate_root| {
        let frozen_json = gate_root.join("research/sealed/frozen.json");
        require_preregistration_gate(prereg_path, gate_root, Some(&frozen_json), None, None, 120)
            .map(|_| ())
            .map_err(|error: PlanGateRefused| error.reason)
    })
}

/// Test-only seam: run the reserve3 spend with an injected plan gate. The
/// production `reserve3_apply_spend` always supplies the real preregistration
/// gate above; this helper exists so tests can exercise refusal/approval
/// without weakening the gate.
pub fn reserve3_apply_spend_with_gate<F>(
    root: &Path,
    check_only: bool,
    gate: F,
) -> Result<SpendSummary, SpendError>
where
    F: FnOnce(&Path, &Path) -> Result<(), String>,
{
    let axis = root.join("research/axis-a");
    let active_path = axis.join("sealed-reserve.json");
    let archive_v1 = axis.join("sealed-reserve-v1.json");
    let archive_v1_ots = axis.join("sealed-reserve-v1.json.ots");
    let archive_v2 = axis.join("sealed-reserve-v2.json");
    let archive_v2_ots = axis.join("sealed-reserve-v2.json.ots");
    let archive_v3 = axis.join("sealed-reserve-v3.json");
    let archive_v3_ots = axis.join("sealed-reserve-v3.json.ots");
    let spent_path = axis.join("sealed-reserve-spent.json");
    let spent_snapshot = axis.join("sealed-reserve-spent-pre-reserve3.json");
    let prereg_path = root.join("research/sealed/reserve3/preregistration.json");
    let target = RESERVE3_TARGET;

    let active_raw = read_bytes_checked(&active_path).map_err(SpendError::fail)?;
    let active_sha = sha256::hex(&active_raw);
    if active_sha != RESERVE3_EXPECTED_ACTIVE_SHA {
        return Err(SpendError::fail(format!(
            "active reserve sha changed unexpectedly: {active_sha}"
        )));
    }
    let active = read_json_pv_ordered(&active_path).map_err(SpendError::fail)?;
    if active.get_i64("size") != Some(RESERVE3_EXPECTED_ACTIVE_SIZE as i64) {
        return Err(SpendError::fail(format!(
            "active reserve size changed unexpectedly: {}",
            active.get_i64("size").unwrap_or(-1)
        )));
    }
    if active.get_str("sha256") != Some(RESERVE3_EXPECTED_ACTIVE_TASK_SHA) {
        return Err(SpendError::fail(
            "active reserve task-list digest changed unexpectedly",
        ));
    }
    if !archive_v3.is_file() {
        return Err(SpendError::fail(
            "sealed-reserve-v3.json is not byte-identical to the active reserve",
        ));
    }
    if read_bytes_checked(&archive_v3).map_err(SpendError::fail)? != active_raw {
        return Err(SpendError::fail(
            "sealed-reserve-v3.json is not byte-identical to the active reserve",
        ));
    }
    if !archive_v3_ots.is_file() {
        return Err(SpendError::fail(
            "sealed-reserve-v3.json.ots must exist before the spend",
        ));
    }
    let prereg = read_json_pv(&prereg_path).map_err(SpendError::fail)?;
    let selected = prereg
        .get("selected_task_ids")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if selected != vec![target.to_string()] {
        return Err(SpendError::fail(format!(
            "preregistered selection disagrees: {}",
            gov_util::py_list_repr(&selected)
        )));
    }
    gate(&prereg_path, root).map_err(SpendError::PlanGate)?;

    let old_spent_raw = read_bytes_checked(&spent_path).map_err(SpendError::fail)?;
    let tasks = active_tasks(&active);
    if !tasks.contains(&target.to_string()) {
        return Err(SpendError::fail("selected id missing from active reserve"));
    }
    let mut remaining: Vec<String> = tasks
        .iter()
        .filter(|t| t.as_str() != target)
        .cloned()
        .collect();
    remaining.sort();
    if remaining.len() != RESERVE3_EXPECTED_ACTIVE_SIZE - 1 {
        return Err(SpendError::fail("remaining count unexpected"));
    }
    let task_list_sha = reserve_digest(&remaining);
    let v1_sha = sha256_str(&archive_v1).map_err(SpendError::fail)?;
    let v1_ots_sha = sha256_str(&archive_v1_ots).map_err(SpendError::fail)?;
    let v2_sha = sha256_str(&archive_v2).map_err(SpendError::fail)?;
    let v2_ots_sha = sha256_str(&archive_v2_ots).map_err(SpendError::fail)?;
    let v3_sha = sha256::hex(&active_raw);
    let v3_ots_sha = sha256_str(&archive_v3_ots).map_err(SpendError::fail)?;
    let new_note = format!(
        "Protected, development-excluded evaluation reserve. The guard refuses every id here in every mode (develop, sealed-eval and spent), and tools/sealed_preflight.py fails if any id leaks into the disclosed allow-list, a spent manifest or a selected population. The original 40-task v1 reserve is archived byte-identically as research/axis-a/sealed-reserve-v1.json (file sha256 {v1_sha}, task-list sha256 d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8) with its OTS proof as research/axis-a/sealed-reserve-v1.json.ots (sha256 {v1_ots_sha}). The 4 ids spent by the preregistered reserve1 jailed run (T11.105.14 / xcii641) are arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT, arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT, x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT, x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT. The 36-task reserve was archived byte-identically as research/axis-a/sealed-reserve-v2.json (file sha256 {v2_sha}, task-list sha256 56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac) with its OTS proof as research/axis-a/sealed-reserve-v2.json.ots (sha256 {v2_ots_sha}). The 3 ids spent by the preregistered reserve2 jailed run (T11.109.1 / xcii679) are x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT, x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT, x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT. The 33-task reserve was archived byte-identically as research/axis-a/sealed-reserve-v3.json (file sha256 {v3_sha}, task-list sha256 {RESERVE3_EXPECTED_ACTIVE_TASK_SHA}) with its OTS proof as research/axis-a/sealed-reserve-v3.json.ots (sha256 {v3_ots_sha}) before the reserve3 cold protected spend. The single id spent by the preregistered reserve3 cold run (T11.117.15 / xcii728) is {target}; it is recorded in research/axis-a/sealed-reserve-spent.json and removed from this active list (32 remaining)."
    );
    let mut active_doc = active.clone();
    active_doc.set(
        "generated_for",
        PValue::str("T11.117.15; spent in xcii728 reserve3 cold run"),
    );
    active_doc.set("size", PValue::int(remaining.len() as i64));
    active_doc.set(
        "tasks",
        PValue::Arr(remaining.iter().map(|s| PValue::str(s)).collect()),
    );
    active_doc.set("sha256", PValue::str(task_list_sha.clone()));
    active_doc.set("note", PValue::str(new_note));
    let new_active_raw = json_indent2_ordered(&active_doc).into_bytes();
    let new_active_sha = sha256::hex(&new_active_raw);

    let spent_doc = read_json_pv_ordered(&spent_path).map_err(SpendError::fail)?;
    let mut spent_map = map_from_pv(spent_doc.get("spent"));
    spent_map.insert(
        target.to_string(),
        PValue::str(
            "Spent by the preregistered reserve3 cold protected run (T11.117.15 / research/sealed/reserve3/preregistration.json). Removed from the active 33-task reserve after archiving v3 byte-identically.",
        ),
    );
    let mut spent_doc = spent_doc;
    spent_doc.set("schema", PValue::str("tekmerion.sealed-reserve-spent/v1"));
    spent_doc.set(
        "generated_for",
        PValue::str("T11.117.15 (reserve3 cold protected spend)"),
    );
    spent_doc.set("run_label", PValue::str("reserve3 (T11.117.15)"));
    spent_doc.set(
        "preregistration",
        PValue::str("research/sealed/reserve3/preregistration.json"),
    );
    spent_doc.set("active_size", PValue::int(remaining.len() as i64));
    spent_doc.set("active_file_sha256", PValue::str(new_active_sha.clone()));
    spent_doc.set(
        "active_task_list_sha256",
        PValue::str(task_list_sha.clone()),
    );
    spent_doc.set(
        "archived_v3",
        PValue::str("research/axis-a/sealed-reserve-v3.json"),
    );
    spent_doc.set("archived_v3_sha256", PValue::str(v3_sha));
    spent_doc.set(
        "archived_v3_task_list_sha256",
        PValue::str(RESERVE3_EXPECTED_ACTIVE_TASK_SHA),
    );
    spent_doc.set(
        "archived_v3_ots",
        PValue::str("research/axis-a/sealed-reserve-v3.json.ots"),
    );
    spent_doc.set("archived_v3_ots_sha256", PValue::str(v3_ots_sha));
    spent_doc.set(
        "pre_reserve3_spent_snapshot",
        PValue::str("research/axis-a/sealed-reserve-spent-pre-reserve3.json"),
    );
    spent_doc.set(
        "pre_reserve3_spent_snapshot_sha256",
        PValue::str(sha256::hex(&old_spent_raw)),
    );
    spent_doc.set(
        "note",
        PValue::str(
            "The disclosed-development-allowlist is separate and does not list these ids; sealed_preflight --spent-manifest checks that the active reserve is disjoint from both this spent set and the selected population. Spent map accumulates the 4 reserve1 ids, 3 reserve2 ids and 1 reserve3 id (8 total).",
        ),
    );
    spent_doc.set("spent", map_to_pv(&spent_map));
    let new_spent_raw = json_indent2_sorted(&spent_doc).into_bytes();
    let summary = SpendSummary {
        active_size: remaining.len(),
        active_file_sha256: new_active_sha,
        active_task_list_sha256: task_list_sha,
        spent_record_sha256: sha256::hex(&new_spent_raw),
        spent_count: spent_map.len(),
        spent_ids: target.to_string(),
        plan_gate_ok: true,
        wrote: !check_only,
        attempt: None,
        void_record_sha256: None,
    };
    if check_only {
        return Ok(summary);
    }
    write_bytes(&spent_snapshot, &old_spent_raw).map_err(SpendError::fail)?;
    if read_bytes_checked(&spent_snapshot).map_err(SpendError::fail)? != old_spent_raw {
        return Err(SpendError::fail(
            "pre-spend spent snapshot is not byte-identical",
        ));
    }
    write_bytes(&active_path, &new_active_raw).map_err(SpendError::fail)?;
    write_bytes(&spent_path, &new_spent_raw).map_err(SpendError::fail)?;
    Ok(summary)
}

pub fn reserve3_apply_spend_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut check_only = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--check-only" {
            check_only = true;
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("usage: apply_spend [--check-only]");
            return 0;
        } else {
            eprintln!("apply_spend: error: unrecognized arguments: {arg}");
            return 2;
        }
    }
    match reserve3_apply_spend(&root, check_only) {
        Ok(summary) => {
            println!("active_size {}", summary.active_size);
            println!("active_file_sha256 {}", summary.active_file_sha256);
            println!(
                "active_task_list_sha256 {}",
                summary.active_task_list_sha256
            );
            println!("spent_record_sha256 {}", summary.spent_record_sha256);
            println!("spent_count {}", summary.spent_count);
            println!("spent_ids {}", summary.spent_ids);
            println!(
                "plan_gate_ok {}",
                if summary.plan_gate_ok {
                    "true"
                } else {
                    "false"
                }
            );
            println!("wrote {}", if summary.wrote { "true" } else { "false" });
            0
        }
        Err(SpendError::PlanGate(reason)) => {
            eprintln!("apply_spend refused: {reason}");
            1
        }
        Err(SpendError::Fail(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

// ---------------------------------------------------------------------------
// reserve3/attempt2/apply_spend_attempt2.py
// ---------------------------------------------------------------------------

pub const ATTEMPT2_PREREG_REL: &str = "research/sealed/reserve3/attempt2/preregistration.json";
pub const VOID_RECORD_REL: &str = "research/sealed/reserve3/void-attempt1.json";
pub const VOID_OTS_REL: &str = "research/sealed/reserve3/void-attempt1.json.ots";

pub fn attempt2_apply_spend(root: &Path, check_only: bool) -> Result<SpendSummary, SpendError> {
    attempt2_apply_spend_with_gate(root, check_only, |prereg_path, gate_root| {
        let frozen_json = gate_root.join("research/sealed/frozen.json");
        require_preregistration_gate(prereg_path, gate_root, Some(&frozen_json), None, None, 120)
            .map(|_| ())
            .map_err(|error: PlanGateRefused| error.reason)
    })
}

/// Test-only seam mirroring `reserve3_apply_spend_with_gate` for attempt 2.
pub fn attempt2_apply_spend_with_gate<F>(
    root: &Path,
    check_only: bool,
    gate: F,
) -> Result<SpendSummary, SpendError>
where
    F: FnOnce(&Path, &Path) -> Result<(), String>,
{
    let axis = root.join("research/axis-a");
    let active_path = axis.join("sealed-reserve.json");
    let archive_v5 = axis.join("sealed-reserve-v5.json");
    let archive_v5_ots = axis.join("sealed-reserve-v5.json.ots");
    let spent_path = axis.join("sealed-reserve-spent.json");
    let spent_snapshot = axis.join("sealed-reserve-spent-pre-reserve3-attempt2.json");
    let prereg_path = root.join(ATTEMPT2_PREREG_REL);
    let void_path = root.join(VOID_RECORD_REL);
    let void_ots = root.join(VOID_OTS_REL);
    let target = RESERVE3_TARGET;

    let active_raw = read_bytes_checked(&active_path).map_err(SpendError::fail)?;
    let active_sha = sha256::hex(&active_raw);
    let active = read_json_pv_ordered(&active_path).map_err(SpendError::fail)?;
    let prereg = read_json_pv(&prereg_path).map_err(SpendError::fail)?;
    let selected = prereg
        .get("selected_task_ids")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if selected != vec![target.to_string()] {
        return Err(SpendError::fail(format!(
            "attempt2 preregistration selection disagrees: {}",
            gov_util::py_list_repr(&selected)
        )));
    }
    if prereg.get_i64("attempt_number") != Some(2)
        || prereg
            .get("attempt")
            .and_then(|a| a.get_i64("attempt_number"))
            != Some(2)
    {
        return Err(SpendError::fail(
            "attempt2 preregistration is not attempt number 2",
        ));
    }
    let expected_active_sha = prereg
        .get("reserve")
        .and_then(|r| r.get_str("active_file_sha256"));
    if Some(active_sha.as_str()) != expected_active_sha {
        return Err(SpendError::fail(format!(
            "active reserve sha {active_sha} != preregistered {}",
            expected_active_sha.unwrap_or("None")
        )));
    }
    if active.get_i64("size") != Some(33)
        || active.get_str("sha256")
            != prereg
                .get("reserve")
                .and_then(|r| r.get_str("active_task_list_sha256"))
    {
        return Err(SpendError::fail(
            "active 33-id reserve task digest disagrees with the preregistration",
        ));
    }
    if !archive_v5.is_file()
        || read_bytes_checked(&archive_v5).map_err(SpendError::fail)? != active_raw
    {
        return Err(SpendError::fail(
            "sealed-reserve-v5.json is not byte-identical to the active reserve",
        ));
    }
    if !archive_v5_ots.is_file() {
        return Err(SpendError::fail(
            "sealed-reserve-v5.json.ots must exist before the attempt-2 spend",
        ));
    }
    if !void_path.is_file() || !void_ots.is_file() {
        return Err(SpendError::fail(
            "attempt-1 void record and its OTS proof must exist before attempt 2",
        ));
    }
    if Some(sha256_str(&void_path).map_err(SpendError::fail)?.as_str())
        != prereg.get("void_record").and_then(|v| v.get_str("sha256"))
    {
        return Err(SpendError::fail(
            "void record digest disagrees with the attempt-2 preregistration",
        ));
    }
    if Some(sha256_str(&void_ots).map_err(SpendError::fail)?.as_str())
        != prereg
            .get("void_record")
            .and_then(|v| v.get_str("ots_sha256"))
    {
        return Err(SpendError::fail(
            "void record OTS digest disagrees with the attempt-2 preregistration",
        ));
    }
    if Some(sha256_str(&archive_v5).map_err(SpendError::fail)?.as_str())
        != prereg
            .get("reserve_spend")
            .and_then(|v| v.get_str("archive_sha256"))
    {
        return Err(SpendError::fail(
            "v5 archive digest disagrees with the attempt-2 preregistration",
        ));
    }
    gate(&prereg_path, root).map_err(SpendError::PlanGate)?;

    let old_spent_raw = read_bytes_checked(&spent_path).map_err(SpendError::fail)?;
    let spent_doc_in = read_json_pv_ordered(&spent_path).map_err(SpendError::fail)?;
    let spent_in_map = map_from_pv(spent_doc_in.get("spent"));
    if spent_in_map.contains_key(target) {
        return Err(SpendError::fail("target is already spent before attempt 2"));
    }
    if spent_in_map.len() != 7 {
        return Err(SpendError::fail("unexpected pre-attempt-2 spent count"));
    }
    let tasks = active_tasks(&active);
    if !tasks.contains(&target.to_string()) {
        return Err(SpendError::fail("selected id missing from active reserve"));
    }
    let mut remaining: Vec<String> = tasks
        .iter()
        .filter(|t| t.as_str() != target)
        .cloned()
        .collect();
    remaining.sort();
    if remaining.len() != 32 {
        return Err(SpendError::fail("remaining count unexpected"));
    }
    let task_list_sha = reserve_digest(&remaining);
    if task_list_sha != "91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42" {
        return Err(SpendError::fail("remaining task-list digest unexpected"));
    }
    let void_sha = sha256_str(&void_path).map_err(SpendError::fail)?;
    let void_ots_sha = sha256_str(&void_ots).map_err(SpendError::fail)?;
    let archive_v5_sha = sha256::hex(&active_raw);
    let archive_v5_ots_sha = sha256_str(&archive_v5_ots).map_err(SpendError::fail)?;
    let active_note = active.get_str("note").unwrap_or("");
    let new_note = format!(
        "{active_note} Attempt 2 (T11.118.5 / XCII.750; second attempt; first refused at routing before the kernel) is preregistered in research/sealed/reserve3/attempt2/preregistration.json. The returned 33-id pre-attempt-2 active state is archived byte-identically as research/axis-a/sealed-reserve-v5.json (sha256 {archive_v5_sha}) with its OTS proof research/axis-a/sealed-reserve-v5.json.ots (sha256 {archive_v5_ots_sha}); the target {target} is removed again from the active 33-task reserve (32 remaining) and recorded in research/axis-a/sealed-reserve-spent.json as spent by attempt 2 while the voided attempt 1 remains in voids/attempts."
    );
    let mut active_doc = active.clone();
    active_doc.set(
        "generated_for",
        PValue::str("T11.118.5; reserve3 attempt 2 spent after attempt 1 was voided append-only"),
    );
    active_doc.set("size", PValue::int(remaining.len() as i64));
    active_doc.set(
        "tasks",
        PValue::Arr(remaining.iter().map(|s| PValue::str(s)).collect()),
    );
    active_doc.set("sha256", PValue::str(task_list_sha.clone()));
    active_doc.set("note", PValue::str(new_note));
    let new_active_raw = json_indent2_ordered(&active_doc).into_bytes();
    let new_active_sha = sha256::hex(&new_active_raw);

    let spent_doc = read_json_pv_ordered(&spent_path).map_err(SpendError::fail)?;
    let mut spent_map = map_from_pv(spent_doc.get("spent"));
    spent_map.insert(
        target.to_string(),
        PValue::str(
            "Spent by the preregistered reserve3 attempt 2 cold protected run (T11.118.5 / XCII.750; second attempt; first refused at routing before the kernel; research/sealed/reserve3/attempt2/preregistration.json) after attempt 1 was voided append-only (research/sealed/reserve3/void-attempt1.json). Removed from the active 33-task reserve after archiving v5 byte-identically.",
        ),
    );
    let mut attempts: Vec<PValue> = spent_doc
        .get("attempts")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let attempt2_entry = PValue::obj(vec![
        ("attempt", PValue::int(2)),
        ("target", PValue::str(target)),
        ("status", PValue::str("spent")),
        ("preregistration", PValue::str(ATTEMPT2_PREREG_REL)),
        (
            "preregistration_sha256",
            PValue::str(sha256_str(&prereg_path).map_err(SpendError::fail)?),
        ),
        ("void_record", PValue::str(VOID_RECORD_REL)),
        ("void_record_sha256", PValue::str(void_sha.clone())),
        ("void_record_ots_sha256", PValue::str(void_ots_sha.clone())),
        (
            "active_archive",
            PValue::str("research/axis-a/sealed-reserve-v5.json"),
        ),
        ("active_archive_sha256", PValue::str(archive_v5_sha.clone())),
        (
            "active_archive_ots_sha256",
            PValue::str(archive_v5_ots_sha.clone()),
        ),
        ("refused_before_kernel_attempt1", PValue::Bool(true)),
    ]);
    let attempt2_exists = attempts.iter().any(|entry| {
        entry.get_i64("attempt") == Some(2) && entry.get_str("target") == Some(target)
    });
    if !attempt2_exists {
        attempts.push(attempt2_entry);
    }
    let voids = spent_doc
        .get("voids")
        .cloned()
        .unwrap_or_else(|| PValue::Arr(Vec::new()));
    let mut spent_doc = spent_doc;
    spent_doc.set("schema", PValue::str("tekmerion.sealed-reserve-spent/v1"));
    spent_doc.set(
        "generated_for",
        PValue::str("T11.118.5 (reserve3 attempt 2 cold protected spend after attempt 1 void)"),
    );
    spent_doc.set(
        "run_label",
        PValue::str("reserve3 attempt 2 (T11.118.5 / XCII.750)"),
    );
    spent_doc.set("preregistration", PValue::str(ATTEMPT2_PREREG_REL));
    spent_doc.set("active_size", PValue::int(remaining.len() as i64));
    spent_doc.set("active_file_sha256", PValue::str(new_active_sha.clone()));
    spent_doc.set(
        "active_task_list_sha256",
        PValue::str(task_list_sha.clone()),
    );
    spent_doc.set(
        "archived_v5",
        PValue::str("research/axis-a/sealed-reserve-v5.json"),
    );
    spent_doc.set("archived_v5_sha256", PValue::str(archive_v5_sha));
    spent_doc.set(
        "archived_v5_task_list_sha256",
        active.get("sha256").cloned().unwrap_or(PValue::Null),
    );
    spent_doc.set(
        "archived_v5_ots",
        PValue::str("research/axis-a/sealed-reserve-v5.json.ots"),
    );
    spent_doc.set("archived_v5_ots_sha256", PValue::str(archive_v5_ots_sha));
    spent_doc.set(
        "pre_reserve3_attempt2_spent_snapshot",
        PValue::str("research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json"),
    );
    spent_doc.set(
        "pre_reserve3_attempt2_spent_snapshot_sha256",
        PValue::str(sha256::hex(&old_spent_raw)),
    );
    spent_doc.set("void_record", PValue::str(VOID_RECORD_REL));
    spent_doc.set("void_record_sha256", PValue::str(void_sha.clone()));
    spent_doc.set("void_record_ots", PValue::str(VOID_OTS_REL));
    spent_doc.set("void_record_ots_sha256", PValue::str(void_ots_sha));
    spent_doc.set("voids", voids);
    spent_doc.set("attempts", PValue::Arr(attempts));
    spent_doc.set(
        "note",
        PValue::str(
            "The disclosed-development-allowlist is separate and does not list these ids; sealed_preflight --spent-manifest checks that the active reserve is disjoint from both this spent set and the selected population. Spent map accumulates the 4 reserve1 ids, 3 reserve2 ids and 1 reserve3 attempt-2 id (8 total). Reserve3 attempt 1 was voided append-only and remains in voids/attempts; attempt 2 is the second attempt; first refused at routing before the kernel.",
        ),
    );
    spent_doc.set("spent", map_to_pv(&spent_map));
    let new_spent_raw = json_indent2_sorted(&spent_doc).into_bytes();
    let summary = SpendSummary {
        active_size: remaining.len(),
        active_file_sha256: new_active_sha,
        active_task_list_sha256: task_list_sha,
        spent_record_sha256: sha256::hex(&new_spent_raw),
        spent_count: spent_map.len(),
        spent_ids: target.to_string(),
        plan_gate_ok: true,
        wrote: !check_only,
        attempt: Some(2),
        void_record_sha256: Some(void_sha),
    };
    if check_only {
        return Ok(summary);
    }
    write_bytes(&spent_snapshot, &old_spent_raw).map_err(SpendError::fail)?;
    if read_bytes_checked(&spent_snapshot).map_err(SpendError::fail)? != old_spent_raw {
        return Err(SpendError::fail(
            "pre-spend spent snapshot is not byte-identical",
        ));
    }
    write_bytes(&active_path, &new_active_raw).map_err(SpendError::fail)?;
    write_bytes(&spent_path, &new_spent_raw).map_err(SpendError::fail)?;
    Ok(summary)
}

// ---------------------------------------------------------------------------
// reserve3/attempt2/void_attempt1.py
// ---------------------------------------------------------------------------

pub const VOID_EXPECTED_ACTIVE_SHA: &str =
    "a8e59edb0fda5b13703bcd239f0628604059325bc47e494b0e45df14192b5624";
pub const VOID_EXPECTED_ACTIVE_SIZE: usize = 32;
pub const VOID_EXPECTED_ACTIVE_TASK_SHA: &str =
    "91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42";
pub const VOID_EXPECTED_SPENT_SHA: &str =
    "a8c0fde6840958ee28b47f91c64e16b1684e00bf79eb5809c5868883d9c3a9f4";
pub const VOID_EXPECTED_PREREG_SHA: &str =
    "6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8";
pub const VOID_EXPECTED_PREREG_OTS_SHA: &str =
    "b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036";
pub const VOID_EXPECTED_RESULT_SHA: &str =
    "31299e0af2f92deea71c2e2b8bd2565ca68ad6a8002c3df421886a805d1c861d";
pub const VOID_RESTORED_TASK_SHA: &str =
    "a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a";

struct VoidInputs {
    active_raw: Vec<u8>,
    spent_raw: Vec<u8>,
    active: PValue,
    spent: PValue,
}

fn void_paths(
    root: &Path,
) -> (
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
    PathBuf,
) {
    let axis = root.join("research/axis-a");
    let reserve3 = root.join("research/sealed/reserve3");
    (
        axis.join("sealed-reserve.json"),
        axis.join("sealed-reserve-spent.json"),
        axis.join("sealed-reserve-v4.json"),
        axis.join("sealed-reserve-spent-reserve3-attempt1.json"),
        reserve3.join("void-attempt1.json"),
        reserve3.join("preregistration.json"),
        reserve3.join("preregistration.json.ots"),
        reserve3.join("run-result.json"),
    )
}

fn void_load_inputs(root: &Path) -> Result<VoidInputs, String> {
    let (active_path, spent_path, _v4, _snap, _void, prereg, prereg_ots, result) = void_paths(root);
    let active_raw = read_bytes_checked(&active_path).map_err(|e| format!("void_attempt1: {e}"))?;
    let spent_raw = read_bytes_checked(&spent_path).map_err(|e| format!("void_attempt1: {e}"))?;
    if sha256::hex(&active_raw) != VOID_EXPECTED_ACTIVE_SHA {
        return Err(format!(
            "void_attempt1: active reserve sha changed: {}",
            sha256::hex(&active_raw)
        ));
    }
    if sha256::hex(&spent_raw) != VOID_EXPECTED_SPENT_SHA {
        return Err(format!(
            "void_attempt1: spent record sha changed: {}",
            sha256::hex(&spent_raw)
        ));
    }
    if sha256_str(&prereg).map_err(|e| format!("void_attempt1: {e}"))? != VOID_EXPECTED_PREREG_SHA {
        return Err("void_attempt1: anchored preregistration bytes changed".to_string());
    }
    if sha256_str(&prereg_ots).map_err(|e| format!("void_attempt1: {e}"))?
        != VOID_EXPECTED_PREREG_OTS_SHA
    {
        return Err("void_attempt1: anchored preregistration OTS bytes changed".to_string());
    }
    if sha256_str(&result).map_err(|e| format!("void_attempt1: {e}"))? != VOID_EXPECTED_RESULT_SHA {
        return Err("void_attempt1: anchored run-result bytes changed".to_string());
    }
    let active = read_json_pv(&active_path).map_err(|e| format!("void_attempt1: {e}"))?;
    let spent = read_json_pv(&spent_path).map_err(|e| format!("void_attempt1: {e}"))?;
    if active.get_i64("size") != Some(VOID_EXPECTED_ACTIVE_SIZE as i64) {
        return Err("void_attempt1: unexpected active reserve size".to_string());
    }
    if active.get_str("sha256") != Some(VOID_EXPECTED_ACTIVE_TASK_SHA) {
        return Err("void_attempt1: unexpected active task-list digest".to_string());
    }
    if active_tasks(&active).contains(&RESERVE3_TARGET.to_string()) {
        return Err("void_attempt1: target is already in the active reserve".to_string());
    }
    let spent_map = map_from_pv(spent.get("spent"));
    if !spent_map.contains_key(RESERVE3_TARGET) {
        return Err("void_attempt1: target is not in the spent record".to_string());
    }
    if spent_map.len() != 8 {
        return Err("void_attempt1: unexpected pre-void spent count".to_string());
    }
    Ok(VoidInputs {
        active_raw,
        spent_raw,
        active,
        spent,
    })
}

pub fn void_attempt1_build_record(root: &Path) -> Result<PValue, String> {
    let inputs = void_load_inputs(root)?;
    let (_active_path, _spent_path, _v4, _snap, _void, _prereg, _prereg_ots, result_path) =
        void_paths(root);
    let result = read_json_pv(&result_path).map_err(|e| format!("void_attempt1: {e}"))?;
    let emission = result.get("emission");
    let refusal_line = emission
        .and_then(|e| e.get("refusal_line"))
        .cloned()
        .unwrap_or(PValue::Null);
    let refusal_text = refusal_line.as_str().unwrap_or("None");
    if result.get_str("task") != Some(RESERVE3_TARGET)
        || result.get_str("outcome_class") != Some("refused")
    {
        return Err("void_attempt1: anchored run-result is not the attempt-1 refusal".to_string());
    }
    if !refusal_text.contains("not a bignum")
        || !refusal_text.contains("BIGNUM_TOMONT_P384_CORRECT")
    {
        return Err("void_attempt1: refusal line is not the op_of/CLI routing refusal".to_string());
    }
    let fingerprints = result.get("fingerprints");
    let object_sha = fingerprints
        .and_then(|f| f.get("object_sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let statement_sha = fingerprints
        .and_then(|f| f.get("statement_sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let prereg_path = root.join("research/sealed/reserve3/preregistration.json");
    let prereg_ots_path = root.join("research/sealed/reserve3/preregistration.json.ots");
    let result_path2 = root.join("research/sealed/reserve3/run-result.json");
    Ok(PValue::Obj(vec![
        ("schema".into(), PValue::str("tekmerion.sealed-reserve-void/v1")),
        ("generated_by".into(), PValue::str("research/sealed/reserve3/attempt2/void_attempt1.py")),
        ("generated_for".into(), PValue::str("T11.118.5 (XCII.750) append-only void of reserve3 attempt 1")),
        ("target".into(), PValue::str(RESERVE3_TARGET)),
        ("attempt".into(), PValue::int(1)),
        ("status".into(), PValue::str("voided")),
        ("statement".into(), PValue::str("second attempt; first refused at routing before the kernel")),
        ("reason".into(), PValue::str("attempt 1 was refused before the kernel at op_of/CLI routing (the frozen emitter's task-id operation registry lacked the generic 'tomont' token); only the object SHA-256 was computed; the object was not decoded, disassembled or copied; no answer and no kernel state were produced")),
        ("refusal".into(), PValue::obj(vec![
            ("stage", PValue::str("op_of/CLI routing")),
            ("refusal_line", refusal_line),
            ("before_kernel", PValue::Bool(true)),
            ("emission_attempts", PValue::int(1)),
            ("kernel_attempts", PValue::int(0)),
            ("attempt_budget", PValue::int(1)),
            ("object_sha256_computed", PValue::Bool(true)),
            ("object_decoded", PValue::Bool(false)),
            ("object_disassembled", PValue::Bool(false)),
            ("object_copied", PValue::Bool(false)),
            ("answer_emitted", PValue::Bool(false)),
            ("kernel_state", PValue::Null),
        ])),
        ("anchored_artifacts".into(), PValue::obj(vec![
            ("preregistration", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve3/preregistration.json")),
                ("sha256", PValue::str(sha256_str(&prereg_path)?)),
                ("edited", PValue::Bool(false)),
            ])),
            ("preregistration_ots", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve3/preregistration.json.ots")),
                ("sha256", PValue::str(sha256_str(&prereg_ots_path)?)),
                ("edited", PValue::Bool(false)),
            ])),
            ("run_result", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve3/run-result.json")),
                ("sha256", PValue::str(sha256_str(&result_path2)?)),
                ("edited", PValue::Bool(false)),
            ])),
            ("object", PValue::obj(vec![
                ("path", PValue::str(".bench/s2n-bignum/arm/p384/bignum_tomont_p384.o")),
                ("sha256", object_sha),
            ])),
            ("query", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt")),
                ("sha256", statement_sha),
            ])),
        ])),
        ("pre_void_reserve".into(), PValue::obj(vec![
            ("active_path", PValue::str("research/axis-a/sealed-reserve.json")),
            ("active_file_sha256", PValue::str(sha256::hex(&inputs.active_raw))),
            ("active_size", inputs.active.get("size").cloned().unwrap_or(PValue::Null)),
            ("active_task_list_sha256", inputs.active.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("spent_path", PValue::str("research/axis-a/sealed-reserve-spent.json")),
            ("spent_record_sha256", PValue::str(sha256::hex(&inputs.spent_raw))),
            ("spent_count", PValue::int(map_from_pv(inputs.spent.get("spent")).len() as i64)),
            ("target_in_active", PValue::Bool(false)),
            ("target_in_spent", PValue::Bool(true)),
        ])),
        ("reserve_effect".into(), PValue::obj(vec![
            ("return_target_to_active_reserve", PValue::Bool(true)),
            ("target", PValue::str(RESERVE3_TARGET)),
            ("active_size_after_void", PValue::int(33)),
            ("active_task_list_sha256_after_void", PValue::str(VOID_RESTORED_TASK_SHA)),
            ("spent_count_after_void", PValue::int(7)),
            ("archived_active_snapshot", PValue::str("research/axis-a/sealed-reserve-v4.json")),
            ("archived_active_snapshot_sha256", PValue::str(sha256::hex(&inputs.active_raw))),
            ("archived_active_snapshot_task_list_sha256", inputs.active.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("archived_spent_snapshot", PValue::str("research/axis-a/sealed-reserve-spent-reserve3-attempt1.json")),
            ("archived_spent_snapshot_sha256", PValue::str(sha256::hex(&inputs.spent_raw))),
        ])),
        ("append_only".into(), PValue::Bool(true)),
        ("attempt1_record_retained".into(), PValue::Bool(true)),
        ("note".into(), PValue::str("The anchored attempt-1 preregistration and run-result bytes are not edited; this append-only record voids the spent status of attempt 1 and returns the target to the active reserve before attempt 2. The attempt-1 history remains in the spent ledger's voids/attempts lists.")),
    ]))
}

pub fn void_attempt1_write_record(root: &Path) -> Result<(), String> {
    let inputs = void_load_inputs(root)?;
    let (_active_path, _spent_path, archive_v4, snapshot, void_record, _prereg, _ots, _result) =
        void_paths(root);
    if archive_v4.exists()
        && read_bytes_checked(&archive_v4).map_err(|e| format!("void_attempt1: {e}"))?
            != inputs.active_raw
    {
        return Err("void_attempt1: existing v4 archive disagrees with active reserve".to_string());
    }
    write_bytes(&archive_v4, &inputs.active_raw).map_err(|e| format!("void_attempt1: {e}"))?;
    if snapshot.exists()
        && read_bytes_checked(&snapshot).map_err(|e| format!("void_attempt1: {e}"))?
            != inputs.spent_raw
    {
        return Err(
            "void_attempt1: existing spent snapshot disagrees with spent record".to_string(),
        );
    }
    write_bytes(&snapshot, &inputs.spent_raw).map_err(|e| format!("void_attempt1: {e}"))?;
    let record = void_attempt1_build_record(root)?;
    let raw = json_indent2_sorted(&record).into_bytes();
    write_bytes(&void_record, &raw).map_err(|e| format!("void_attempt1: {e}"))?;
    println!(
        "wrote {}",
        rel_to(root, &void_record).unwrap_or_else(|_| void_record.display().to_string())
    );
    println!("void_record_sha256 {}", sha256::hex(&raw));
    println!(
        "wrote {}",
        rel_to(root, &archive_v4).unwrap_or_else(|_| archive_v4.display().to_string())
    );
    println!("archived_v4_sha256 {}", sha256::hex(&inputs.active_raw));
    println!(
        "wrote {}",
        rel_to(root, &snapshot).unwrap_or_else(|_| snapshot.display().to_string())
    );
    println!(
        "archived_spent_snapshot_sha256 {}",
        sha256::hex(&inputs.spent_raw)
    );
    Ok(())
}

pub fn void_attempt1_apply(
    root: &Path,
    void_ots: &Path,
    archive_ots: &Path,
    check_only: bool,
) -> Result<(), String> {
    let inputs = void_load_inputs(root)?;
    let (active_path, spent_path, archive_v4, snapshot, void_record, _prereg, _ots, _result) =
        void_paths(root);
    let record_raw = read_bytes_checked(&void_record).map_err(|e| format!("void_attempt1: {e}"))?;
    let record = read_json_pv(&void_record).map_err(|e| format!("void_attempt1: {e}"))?;
    if record.get_str("status") != Some("voided")
        || record.get_str("target") != Some(RESERVE3_TARGET)
    {
        return Err("void_attempt1: void record is not the expected attempt-1 void".to_string());
    }
    if !void_ots.is_file() {
        return Err(format!(
            "void_attempt1: void OTS proof missing: {}",
            void_ots.display()
        ));
    }
    if !archive_ots.is_file() {
        return Err(format!(
            "void_attempt1: archive v4 OTS proof missing: {}",
            archive_ots.display()
        ));
    }
    if read_bytes_checked(&archive_v4).map_err(|e| format!("void_attempt1: {e}"))?
        != inputs.active_raw
    {
        return Err(
            "void_attempt1: v4 archive is not byte-identical to the active reserve".to_string(),
        );
    }
    if read_bytes_checked(&snapshot).map_err(|e| format!("void_attempt1: {e}"))? != inputs.spent_raw
    {
        return Err(
            "void_attempt1: spent snapshot is not byte-identical to the spent record".to_string(),
        );
    }
    let mut tasks = active_tasks(&inputs.active);
    tasks.push(RESERVE3_TARGET.to_string());
    tasks.sort();
    if tasks.len() != 33 || reserve_digest(&tasks) != VOID_RESTORED_TASK_SHA {
        return Err("void_attempt1: restored task list digest disagrees with v3".to_string());
    }
    let void_sha = sha256::hex(&record_raw);
    let void_ots_sha = sha256_str(void_ots).map_err(|e| format!("void_attempt1: {e}"))?;
    let archive_ots_sha = sha256_str(archive_ots).map_err(|e| format!("void_attempt1: {e}"))?;
    let active_note = inputs.active.get_str("note").unwrap_or("");
    let new_note = format!(
        "{active_note} Attempt 1 (T11.117.15 / xcii728) was voided before the kernel at op_of/CLI routing; only the object SHA-256 was computed, the object was not decoded/disassembled/copied, and no answer or kernel state was produced. The target {RESERVE3_TARGET} is returned to the active reserve by the append-only void record research/sealed/reserve3/void-attempt1.json (sha256 {void_sha}, OTS sha256 {void_ots_sha}). The post-attempt-1 32-id active state is archived byte-identically as research/axis-a/sealed-reserve-v4.json (sha256 {}) with its OTS proof research/axis-a/sealed-reserve-v4.json.ots (sha256 {archive_ots_sha}); the 8-id spent record is archived byte-identically as research/axis-a/sealed-reserve-spent-reserve3-attempt1.json (sha256 {}).",
        sha256::hex(&inputs.active_raw),
        sha256::hex(&inputs.spent_raw),
    );
    let mut active_doc = inputs.active.clone();
    active_doc.set(
        "generated_for",
        PValue::str("T11.118.5: attempt 1 voided append-only; target returned to active reserve before attempt 2"),
    );
    active_doc.set("size", PValue::int(tasks.len() as i64));
    active_doc.set(
        "tasks",
        PValue::Arr(tasks.iter().map(|s| PValue::str(s)).collect()),
    );
    active_doc.set("sha256", PValue::str(reserve_digest(&tasks)));
    active_doc.set("note", PValue::str(new_note));
    let new_active_raw = json_indent2_sorted(&active_doc).into_bytes();
    let new_active_sha = sha256::hex(&new_active_raw);
    let anchored = record.get("anchored_artifacts");
    let prereg_sha = anchored
        .and_then(|a| a.get("preregistration"))
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let result_sha = anchored
        .and_then(|a| a.get("run_result"))
        .and_then(|v| v.get("sha256"))
        .cloned()
        .unwrap_or(PValue::Null);
    let reason = record.get("reason").cloned().unwrap_or(PValue::Null);
    let void_entry = PValue::obj(vec![
        ("target", PValue::str(RESERVE3_TARGET)),
        ("attempt", PValue::int(1)),
        ("status", PValue::str("voided")),
        (
            "preregistration",
            PValue::str("research/sealed/reserve3/preregistration.json"),
        ),
        ("preregistration_sha256", prereg_sha),
        (
            "run_result",
            PValue::str("research/sealed/reserve3/run-result.json"),
        ),
        ("run_result_sha256", result_sha),
        (
            "void_record",
            PValue::str("research/sealed/reserve3/void-attempt1.json"),
        ),
        ("void_record_sha256", PValue::str(void_sha.clone())),
        (
            "void_record_ots",
            PValue::str("research/sealed/reserve3/void-attempt1.json.ots"),
        ),
        ("void_record_ots_sha256", PValue::str(void_ots_sha.clone())),
        ("reason", reason.clone()),
        ("returned_to_active_reserve", PValue::Bool(true)),
    ]);
    let mut spent_doc = inputs.spent.clone();
    let mut spent_map = map_from_pv(inputs.spent.get("spent"));
    spent_map.remove(RESERVE3_TARGET);
    let mut voids: Vec<PValue> = inputs
        .spent
        .get("voids")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let void_exists = voids.iter().any(|entry| {
        entry.get_i64("attempt") == Some(1) && entry.get_str("target") == Some(RESERVE3_TARGET)
    });
    if !void_exists {
        voids.push(void_entry);
    }
    let mut attempts: Vec<PValue> = inputs
        .spent
        .get("attempts")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let attempt_exists = attempts.iter().any(|entry| {
        entry.get_i64("attempt") == Some(1) && entry.get_str("target") == Some(RESERVE3_TARGET)
    });
    if !attempt_exists {
        attempts.push(PValue::obj(vec![
            ("attempt", PValue::int(1)),
            ("target", PValue::str(RESERVE3_TARGET)),
            ("status", PValue::str("voided")),
            (
                "void_record",
                PValue::str("research/sealed/reserve3/void-attempt1.json"),
            ),
            ("void_record_sha256", PValue::str(void_sha.clone())),
            ("void_record_ots_sha256", PValue::str(void_ots_sha.clone())),
            ("reason", reason),
            ("returned_to_active_reserve", PValue::Bool(true)),
        ]));
    }
    spent_doc.set("schema", PValue::str("tekmerion.sealed-reserve-spent/v1"));
    spent_doc.set(
        "generated_for",
        PValue::str("T11.118.5 (reserve3 attempt 1 voided; attempt 2 pending)"),
    );
    spent_doc.set(
        "run_label",
        PValue::str("reserve3 (attempt 1 voided; T11.118.5)"),
    );
    spent_doc.set(
        "preregistration",
        PValue::str("research/sealed/reserve3/preregistration.json"),
    );
    spent_doc.set("active_size", PValue::int(tasks.len() as i64));
    spent_doc.set("active_file_sha256", PValue::str(new_active_sha.clone()));
    spent_doc.set(
        "active_task_list_sha256",
        PValue::str(reserve_digest(&tasks)),
    );
    spent_doc.set(
        "archived_v4",
        PValue::str("research/axis-a/sealed-reserve-v4.json"),
    );
    spent_doc.set(
        "archived_v4_sha256",
        PValue::str(sha256::hex(&inputs.active_raw)),
    );
    spent_doc.set(
        "archived_v4_task_list_sha256",
        inputs.active.get("sha256").cloned().unwrap_or(PValue::Null),
    );
    spent_doc.set(
        "archived_v4_ots",
        PValue::str("research/axis-a/sealed-reserve-v4.json.ots"),
    );
    spent_doc.set("archived_v4_ots_sha256", PValue::str(archive_ots_sha));
    spent_doc.set(
        "archived_v4_spent_snapshot",
        PValue::str("research/axis-a/sealed-reserve-spent-reserve3-attempt1.json"),
    );
    spent_doc.set(
        "archived_v4_spent_snapshot_sha256",
        PValue::str(sha256::hex(&inputs.spent_raw)),
    );
    spent_doc.set(
        "void_record",
        PValue::str("research/sealed/reserve3/void-attempt1.json"),
    );
    spent_doc.set("void_record_sha256", PValue::str(void_sha.clone()));
    spent_doc.set(
        "void_record_ots",
        PValue::str("research/sealed/reserve3/void-attempt1.json.ots"),
    );
    spent_doc.set("void_record_ots_sha256", PValue::str(void_ots_sha.clone()));
    spent_doc.set("voids", PValue::Arr(voids));
    spent_doc.set("attempts", PValue::Arr(attempts));
    spent_doc.set(
        "note",
        PValue::str(
            "The disclosed-development-allowlist is separate and does not list these ids; sealed_preflight --spent-manifest checks that the active reserve is disjoint from both this spent set and the selected population. Reserve3 attempt 1 was voided append-only (refused before the kernel at op_of/CLI routing) and its target was returned to the active reserve; the live spent map accumulates the 4 reserve1 ids and 3 reserve2 ids (7 total) while preserving the voided attempt 1 in voids/attempts.",
        ),
    );
    spent_doc.set("spent", map_to_pv(&spent_map));
    let new_spent_raw = json_indent2_sorted(&spent_doc).into_bytes();
    println!("active_size {}", tasks.len());
    println!("active_file_sha256 {new_active_sha}");
    println!("active_task_list_sha256 {}", reserve_digest(&tasks));
    println!("spent_record_sha256 {}", sha256::hex(&new_spent_raw));
    println!("spent_count {}", spent_map.len());
    println!("void_record_sha256 {void_sha}");
    println!("void_record_ots_sha256 {void_ots_sha}");
    println!("wrote {}", if check_only { "false" } else { "true" });
    if check_only {
        return Ok(());
    }
    write_bytes(&active_path, &new_active_raw).map_err(|e| format!("void_attempt1: {e}"))?;
    write_bytes(&spent_path, &new_spent_raw).map_err(|e| format!("void_attempt1: {e}"))?;
    Ok(())
}

pub fn void_attempt1_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write_record = false;
    let mut apply_flag = false;
    let mut check_only = false;
    let mut void_ots = root.join("research/sealed/reserve3/void-attempt1.json.ots");
    let mut archive_ots = root.join("research/axis-a/sealed-reserve-v4.json.ots");
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "--write-record" {
            write_record = true;
            i += 1;
        } else if arg == "--apply" {
            apply_flag = true;
            i += 1;
        } else if arg == "--check-only" {
            check_only = true;
            i += 1;
        } else if arg == "--void-ots" || arg == "--archive-ots" {
            if i + 1 >= argv.len() {
                eprintln!("void_attempt1: error: argument {arg}: expected one argument");
                return 2;
            }
            let value = PathBuf::from(&argv[i + 1]);
            i += 2;
            if arg == "--void-ots" {
                void_ots = value;
            } else {
                archive_ots = value;
            }
        } else if let Some(value) = arg.strip_prefix("--void-ots=") {
            void_ots = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--archive-ots=") {
            archive_ots = PathBuf::from(value);
            i += 1;
        } else if arg == "-h" || arg == "--help" {
            println!("usage: void_attempt1 (--write-record | --apply [--check-only]) [--void-ots PATH] [--archive-ots PATH]");
            return 0;
        } else {
            eprintln!("void_attempt1: error: unrecognized arguments: {arg}");
            return 2;
        }
    }
    if write_record {
        return match void_attempt1_write_record(&root) {
            Ok(()) => 0,
            Err(message) => {
                eprintln!("{message}");
                1
            }
        };
    }
    if apply_flag {
        return match void_attempt1_apply(&root, &void_ots, &archive_ots, check_only) {
            Ok(()) => 0,
            Err(message) => {
                eprintln!("{message}");
                1
            }
        };
    }
    eprintln!("usage: void_attempt1: give --write-record or --apply");
    2
}

pub fn attempt2_apply_spend_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut check_only = false;
    for arg in argv {
        match arg.as_str() {
            "--check-only" => check_only = true,
            "-h" | "--help" => {
                println!("usage: apply_spend_attempt2 [--check-only]");
                return 0;
            }
            other => {
                eprintln!("apply_spend_attempt2: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    match attempt2_apply_spend(&root, check_only) {
        Ok(summary) => {
            println!("active_size {}", summary.active_size);
            println!("active_file_sha256 {}", summary.active_file_sha256);
            println!(
                "active_task_list_sha256 {}",
                summary.active_task_list_sha256
            );
            println!("spent_record_sha256 {}", summary.spent_record_sha256);
            println!("spent_count {}", summary.spent_count);
            println!("spent_ids {}", summary.spent_ids);
            println!("attempt {}", summary.attempt.unwrap_or(2));
            println!(
                "void_record_sha256 {}",
                summary.void_record_sha256.unwrap_or_default()
            );
            println!(
                "plan_gate_ok {}",
                if summary.plan_gate_ok {
                    "true"
                } else {
                    "false"
                }
            );
            println!("wrote {}", if summary.wrote { "true" } else { "false" });
            0
        }
        Err(SpendError::PlanGate(reason)) => {
            eprintln!("apply_spend_attempt2 refused: {reason}");
            1
        }
        Err(SpendError::Fail(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

// ---------------------------------------------------------------------------
// generic apply-spend (T11.139)
// ---------------------------------------------------------------------------

pub struct GenericSpendArgs<'a> {
    pub preregistration: &'a str,
    pub target: &'a str,
    pub archive_version: u32,
    pub snapshot_label: &'a str,
    pub label: &'a str,
    pub attempt_number: i64,
    pub check_only: bool,
}

fn generic_validate_rel_path(field: &str, value: &str) -> Result<(), SpendError> {
    if value.trim().is_empty() {
        return Err(SpendError::fail(format!("{field} must not be empty")));
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(SpendError::fail(format!(
            "{field} must be repository-relative: {value}"
        )));
    }
    if path.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_)
        )
    }) {
        return Err(SpendError::fail(format!(
            "{field} must not contain parent traversal: {value}"
        )));
    }
    Ok(())
}

fn generic_validate_snapshot_label(value: &str) -> Result<(), SpendError> {
    if value.trim().is_empty() {
        return Err(SpendError::fail("snapshot_label must not be empty"));
    }
    if value.contains('/') || value.contains('\\') || value.contains("..") {
        return Err(SpendError::fail(format!(
            "snapshot_label must be a simple path component: {value}"
        )));
    }
    Ok(())
}

fn generic_is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn generic_expect_sha256(
    section: &str,
    key: &str,
    value: Option<&str>,
) -> Result<String, SpendError> {
    match value {
        Some(text) if generic_is_sha256_hex(text) => Ok(text.to_string()),
        Some(text) => Err(SpendError::fail(format!(
            "{section}.{key} is malformed: {text}"
        ))),
        None => Err(SpendError::fail(format!(
            "{section}.{key} is missing or malformed"
        ))),
    }
}

fn generic_parse_tasks(active: &PValue) -> Result<Vec<String>, SpendError> {
    let items = match active.get("tasks").and_then(PValue::as_arr) {
        Some(items) => items,
        None => return Err(SpendError::fail("active reserve tasks must be an array")),
    };
    let mut tasks = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(task) => tasks.push(task.to_string()),
            None => {
                return Err(SpendError::fail(format!(
                    "active reserve task at index {index} is not a string"
                )))
            }
        }
    }
    Ok(tasks)
}

pub fn generic_apply_spend(
    root: &Path,
    args: &GenericSpendArgs,
) -> Result<SpendSummary, SpendError> {
    generic_apply_spend_with_gate(root, args, |prereg_path, gate_root| {
        let budget =
            crate::tools::sealed_spend_gate::check_preregistration_attempt_budget(prereg_path);
        if budget.get_bool("ok") != Some(true) {
            let problems: Vec<String> = budget
                .get("problems")
                .and_then(PValue::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|value| value.as_str().map(|s| s.to_string()))
                        .collect::<Vec<_>>()
                })
                .filter(|items: &Vec<String>| !items.is_empty())
                .unwrap_or_else(|| vec!["invalid-budget".to_string()]);
            return Err(format!("attempt-budget-refused:{}", problems.join(";")));
        }
        let frozen_json = gate_root.join("research/sealed/frozen.json");
        require_preregistration_gate(prereg_path, gate_root, Some(&frozen_json), None, None, 120)
            .map(|_| ())
            .map_err(|error: PlanGateRefused| error.reason)
    })
}

/// Test-only seam: run the generic spend with an injected plan gate. The
/// production `generic_apply_spend` always supplies the real native gate and
/// attempt-budget check above; this helper exists so tests can exercise
/// refusal/approval without weakening the gate.
pub fn generic_apply_spend_with_gate<F>(
    root: &Path,
    args: &GenericSpendArgs,
    gate: F,
) -> Result<SpendSummary, SpendError>
where
    F: FnOnce(&Path, &Path) -> Result<(), String>,
{
    generic_validate_rel_path("preregistration", args.preregistration)?;
    generic_validate_snapshot_label(args.snapshot_label)?;
    if args.target.trim().is_empty() {
        return Err(SpendError::fail("target must not be empty"));
    }
    if args.label.trim().is_empty() {
        return Err(SpendError::fail("label must not be empty"));
    }

    let axis = root.join("research/axis-a");
    let active_path = axis.join("sealed-reserve.json");
    let archive_rel = format!(
        "research/axis-a/sealed-reserve-v{}.json",
        args.archive_version
    );
    let archive_path = root.join(&archive_rel);
    let spent_rel = "research/axis-a/sealed-reserve-spent.json";
    let spent_path = root.join(spent_rel);
    let snapshot_rel = format!(
        "research/axis-a/sealed-reserve-spent-pre-{}.json",
        args.snapshot_label
    );
    let snapshot_path = root.join(&snapshot_rel);
    let prereg_path = root.join(args.preregistration);
    let target = args.target;

    let prereg = read_json_pv(&prereg_path).map_err(SpendError::fail)?;
    let selected_items = match prereg.get("selected_task_ids").and_then(PValue::as_arr) {
        Some(items) => items,
        None => {
            return Err(SpendError::fail(
                "preregistration selected_task_ids must be an array",
            ))
        }
    };
    let mut selected = Vec::with_capacity(selected_items.len());
    for (index, item) in selected_items.iter().enumerate() {
        match item.as_str() {
            Some(task) => selected.push(task.to_string()),
            None => {
                return Err(SpendError::fail(format!(
                    "preregistration selected_task_ids[{index}] is not a string"
                )))
            }
        }
    }
    if selected != vec![target.to_string()] {
        return Err(SpendError::fail(format!(
            "preregistered selection disagrees: {}",
            gov_util::py_list_repr(&selected)
        )));
    }
    let prereg_sha = sha256_str(&prereg_path).map_err(SpendError::fail)?;
    let target_block = match prereg.get("target") {
        Some(value) if value.as_obj().is_some() => value,
        Some(_) => {
            return Err(SpendError::fail(
                "preregistration target block is not an object",
            ))
        }
        None => return Err(SpendError::fail("preregistration target block is missing")),
    };
    if let Some(task_value) = target_block.get("task") {
        match task_value.as_str() {
            Some(task) if task == target => {}
            Some(task) => {
                return Err(SpendError::fail(format!(
                    "preregistration target.task disagrees with --target: {task}"
                )))
            }
            None => {
                return Err(SpendError::fail(
                    "preregistration target.task is not a string",
                ))
            }
        }
    }
    let expected_active_sha = generic_expect_sha256(
        "preregistration target",
        "active_reserve_file_sha256",
        target_block.get_str("active_reserve_file_sha256"),
    )?;
    let expected_task_sha = generic_expect_sha256(
        "preregistration target",
        "active_reserve_task_list_sha256",
        target_block.get_str("active_reserve_task_list_sha256"),
    )?;
    let expected_size_i64 = match target_block.get_i64("active_reserve_size") {
        Some(value) if value > 0 => value,
        Some(value) => {
            return Err(SpendError::fail(format!(
                "preregistration target.active_reserve_size must be positive: {value}"
            )))
        }
        None => {
            return Err(SpendError::fail(
                "preregistration target.active_reserve_size is missing or malformed",
            ))
        }
    };
    let expected_size = usize::try_from(expected_size_i64)
        .map_err(|_| SpendError::fail("preregistration target.active_reserve_size out of range"))?;

    let active_raw = read_bytes_checked(&active_path).map_err(SpendError::fail)?;
    let active_sha = sha256::hex(&active_raw);
    if active_sha != expected_active_sha {
        return Err(SpendError::fail(format!(
            "active reserve sha changed unexpectedly: {active_sha} != preregistered {expected_active_sha}"
        )));
    }
    let active = read_json_pv_ordered(&active_path).map_err(SpendError::fail)?;
    if active.get_i64("size") != Some(expected_size_i64) {
        return Err(SpendError::fail(format!(
            "active reserve size changed unexpectedly: {} != preregistered {expected_size_i64}",
            active.get_i64("size").unwrap_or(-1)
        )));
    }
    match active.get_str("sha256") {
        Some(value) if value == expected_task_sha => {}
        Some(value) => {
            return Err(SpendError::fail(format!(
                "active reserve task-list digest changed unexpectedly: {value} != preregistered {expected_task_sha}"
            )))
        }
        None => {
            return Err(SpendError::fail(
                "active reserve sha256 field is missing or malformed",
            ))
        }
    }
    let tasks = generic_parse_tasks(&active)?;
    if tasks.is_empty() {
        return Err(SpendError::fail("active reserve tasks are empty"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for task in &tasks {
        if !seen.insert(task.clone()) {
            return Err(SpendError::fail(format!(
                "active reserve has duplicate task id: {task}"
            )));
        }
    }
    if tasks.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(SpendError::fail(
            "active reserve tasks are not strictly sorted",
        ));
    }
    if tasks.len() != expected_size {
        return Err(SpendError::fail(format!(
            "active reserve task count {} != preregistered active_reserve_size {expected_size}",
            tasks.len()
        )));
    }
    let target_count = tasks.iter().filter(|task| task.as_str() == target).count();
    if target_count != 1 {
        return Err(SpendError::fail(format!(
            "active reserve contains target {target} {target_count} times (expected exactly once)"
        )));
    }
    let computed_task_sha = reserve_digest(&tasks);
    if computed_task_sha != expected_task_sha {
        return Err(SpendError::fail(format!(
            "active reserve task-list digest disagrees with the preregistration: {computed_task_sha} != {expected_task_sha}"
        )));
    }

    if archive_path.exists() {
        let archive_raw = read_bytes_checked(&archive_path).map_err(SpendError::fail)?;
        if archive_raw != active_raw {
            return Err(SpendError::fail(format!(
                "{archive_rel} is not byte-identical to the active reserve"
            )));
        }
    }

    if fs::symlink_metadata(&snapshot_path).is_ok() {
        return Err(SpendError::fail(format!(
            "pre-spend spent snapshot already exists: {snapshot_rel}"
        )));
    }

    let old_spent_raw = read_bytes_checked(&spent_path).map_err(SpendError::fail)?;
    let old_spent_sha = sha256::hex(&old_spent_raw);
    let spent_doc_in = read_json_pv_ordered(&spent_path).map_err(SpendError::fail)?;
    if spent_doc_in.get("spent").and_then(PValue::as_obj).is_none() {
        return Err(SpendError::fail(
            "spent document is missing an object spent map",
        ));
    }
    let spent_in_map = map_from_pv(spent_doc_in.get("spent"));
    if spent_in_map.contains_key(target) {
        return Err(SpendError::fail(format!(
            "target is already spent: {target}"
        )));
    }
    if let Some(attempts_value) = spent_doc_in.get("attempts") {
        if attempts_value.as_arr().is_none() {
            return Err(SpendError::fail("spent document attempts is not an array"));
        }
    }
    let remaining: Vec<String> = tasks
        .iter()
        .filter(|task| task.as_str() != target)
        .cloned()
        .collect();
    if remaining.is_empty() {
        return Err(SpendError::fail("remaining active reserve would be empty"));
    }
    if remaining.len() != expected_size - 1 {
        return Err(SpendError::fail("remaining count unexpected"));
    }
    let task_list_sha = reserve_digest(&remaining);

    gate(&prereg_path, root).map_err(SpendError::PlanGate)?;

    let old_active_note = active.get_str("note").unwrap_or("").to_string();
    let active_sentence = format!(
        "Generic reserve spend {label} removed target {target} after archiving the pre-spend active reserve byte-identically as {archive_rel} (sha256 {active_sha}); the active reserve now has {remaining_len} tasks and the spend is recorded in {spent_rel}.",
        label = args.label,
        target = target,
        archive_rel = archive_rel,
        active_sha = active_sha,
        remaining_len = remaining.len(),
        spent_rel = spent_rel,
    );
    let new_active_note = if old_active_note.trim().is_empty() {
        active_sentence
    } else {
        format!("{old_active_note} {active_sentence}")
    };
    let mut active_doc = active.clone();
    active_doc.set("generated_for", PValue::str(args.label));
    active_doc.set("size", PValue::int(remaining.len() as i64));
    active_doc.set(
        "tasks",
        PValue::Arr(remaining.iter().map(|s| PValue::str(s)).collect()),
    );
    active_doc.set("sha256", PValue::str(task_list_sha.clone()));
    active_doc.set("note", PValue::str(new_active_note));
    let new_active_raw = json_indent2_ordered(&active_doc).into_bytes();
    let new_active_sha = sha256::hex(&new_active_raw);

    let mut spent_doc = spent_doc_in;
    let old_spent_note = spent_doc.get_str("note").unwrap_or("").to_string();
    let spent_sentence = format!(
        "Generic reserve spend {label} recorded target {target} as spent under preregistration {preregistration} (sha256 {prereg_sha}); pre-spend active {archive_rel} (sha256 {active_sha}, task-list sha256 {expected_task_sha}); the active reserve now has {remaining_len} tasks (task-list sha256 {task_list_sha}); pre-spend spent snapshot {snapshot_rel} (sha256 {old_spent_sha}).",
        label = args.label,
        target = target,
        preregistration = args.preregistration,
        prereg_sha = prereg_sha,
        archive_rel = archive_rel,
        active_sha = active_sha,
        expected_task_sha = expected_task_sha,
        remaining_len = remaining.len(),
        task_list_sha = task_list_sha,
        snapshot_rel = snapshot_rel,
        old_spent_sha = old_spent_sha,
    );
    let new_spent_note = if old_spent_note.trim().is_empty() {
        spent_sentence
    } else {
        format!("{old_spent_note} {spent_sentence}")
    };
    let mut spent_map = spent_in_map;
    spent_map.insert(
        target.to_string(),
        PValue::str(format!(
            "Spent by generic reserve spend {label} under preregistration {preregistration} (sha256 {prereg_sha}); pre-spend active reserve archived byte-identically as {archive_rel}; removed from the active reserve ({remaining_len} remaining).",
            label = args.label,
            preregistration = args.preregistration,
            prereg_sha = prereg_sha,
            archive_rel = archive_rel,
            remaining_len = remaining.len(),
        )),
    );
    let mut attempts: Vec<PValue> = match spent_doc.get("attempts").and_then(PValue::as_arr) {
        Some(items) => items.to_vec(),
        None => Vec::new(),
    };
    let attempt_exists = attempts.iter().any(|entry| {
        entry.get_i64("attempt") == Some(args.attempt_number)
            && entry.get_str("target") == Some(target)
    });
    if !attempt_exists {
        attempts.push(PValue::obj(vec![
            ("attempt", PValue::int(args.attempt_number)),
            ("target", PValue::str(target)),
            ("status", PValue::str("spent")),
            ("preregistration", PValue::str(args.preregistration)),
            ("preregistration_sha256", PValue::str(prereg_sha.clone())),
            ("active_archive", PValue::str(archive_rel.clone())),
            ("active_archive_sha256", PValue::str(active_sha.clone())),
            ("label", PValue::str(args.label)),
        ]));
    }
    let archive_key = format!("archived_v{}", args.archive_version);
    let archive_sha_key = format!("archived_v{}_sha256", args.archive_version);
    let archive_task_key = format!("archived_v{}_task_list_sha256", args.archive_version);
    let snapshot_key = format!("pre_{}_spent_snapshot", args.snapshot_label);
    let snapshot_sha_key = format!("pre_{}_spent_snapshot_sha256", args.snapshot_label);
    spent_doc.set("schema", PValue::str("tekmerion.sealed-reserve-spent/v1"));
    spent_doc.set("generated_for", PValue::str(args.label));
    spent_doc.set("run_label", PValue::str(args.label));
    spent_doc.set("preregistration", PValue::str(args.preregistration));
    spent_doc.set("preregistration_sha256", PValue::str(prereg_sha.clone()));
    spent_doc.set("active_size", PValue::int(remaining.len() as i64));
    spent_doc.set("active_file_sha256", PValue::str(new_active_sha.clone()));
    spent_doc.set(
        "active_task_list_sha256",
        PValue::str(task_list_sha.clone()),
    );
    spent_doc.set(&archive_key, PValue::str(archive_rel.clone()));
    spent_doc.set(&archive_sha_key, PValue::str(active_sha.clone()));
    spent_doc.set(&archive_task_key, PValue::str(expected_task_sha.clone()));
    spent_doc.set(&snapshot_key, PValue::str(snapshot_rel.clone()));
    spent_doc.set(&snapshot_sha_key, PValue::str(old_spent_sha.clone()));
    spent_doc.set("note", PValue::str(new_spent_note));
    spent_doc.set("spent", map_to_pv(&spent_map));
    spent_doc.set("attempts", PValue::Arr(attempts));
    let new_spent_raw = json_indent2_sorted(&spent_doc).into_bytes();

    let summary = SpendSummary {
        active_size: remaining.len(),
        active_file_sha256: new_active_sha,
        active_task_list_sha256: task_list_sha,
        spent_record_sha256: sha256::hex(&new_spent_raw),
        spent_count: spent_map.len(),
        spent_ids: target.to_string(),
        plan_gate_ok: true,
        wrote: !args.check_only,
        attempt: Some(args.attempt_number),
        void_record_sha256: None,
    };
    if args.check_only {
        return Ok(summary);
    }
    write_bytes(&archive_path, &active_raw).map_err(SpendError::fail)?;
    if read_bytes_checked(&archive_path).map_err(SpendError::fail)? != active_raw {
        return Err(SpendError::fail(format!(
            "{archive_rel} is not byte-identical after write"
        )));
    }
    write_bytes(&snapshot_path, &old_spent_raw).map_err(SpendError::fail)?;
    if read_bytes_checked(&snapshot_path).map_err(SpendError::fail)? != old_spent_raw {
        return Err(SpendError::fail(
            "pre-spend spent snapshot is not byte-identical",
        ));
    }
    write_bytes(&active_path, &new_active_raw).map_err(SpendError::fail)?;
    write_bytes(&spent_path, &new_spent_raw).map_err(SpendError::fail)?;
    Ok(summary)
}

pub fn generic_apply_spend_run_cli(argv: &[String]) -> i32 {
    let mut preregistration: Option<String> = None;
    let mut target: Option<String> = None;
    let mut archive_version: Option<u32> = None;
    let mut snapshot_label: Option<String> = None;
    let mut label: Option<String> = None;
    let mut attempt_number: i64 = 1;
    let mut check_only = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "-h" | "--help" => {
                println!("usage: sealed_reserve_generic_apply_spend --preregistration PATH --target TASK --archive-version N --snapshot-label LABEL --label TEXT [--attempt-number N] [--check-only]");
                return 0;
            }
            "--check-only" => {
                check_only = true;
                i += 1;
            }
            "--preregistration" | "--target" | "--archive-version" | "--snapshot-label"
            | "--label" | "--attempt-number" => {
                if i + 1 >= argv.len() {
                    eprintln!("sealed_reserve_generic_apply_spend: error: {arg} requires a value");
                    return 2;
                }
                let value = argv[i + 1].clone();
                match arg {
                    "--preregistration" => preregistration = Some(value),
                    "--target" => target = Some(value),
                    "--archive-version" => match value.parse::<u32>() {
                        Ok(parsed) => archive_version = Some(parsed),
                        Err(_) => {
                            eprintln!(
                                "sealed_reserve_generic_apply_spend: error: invalid --archive-version: {value}"
                            );
                            return 2;
                        }
                    },
                    "--snapshot-label" => snapshot_label = Some(value),
                    "--label" => label = Some(value),
                    "--attempt-number" => match value.parse::<i64>() {
                        Ok(parsed) if parsed >= 1 => attempt_number = parsed,
                        Ok(parsed) => {
                            eprintln!(
                                "sealed_reserve_generic_apply_spend: error: --attempt-number must be positive: {parsed}"
                            );
                            return 2;
                        }
                        Err(_) => {
                            eprintln!(
                                "sealed_reserve_generic_apply_spend: error: invalid --attempt-number: {value}"
                            );
                            return 2;
                        }
                    },
                    _ => unreachable!(),
                }
                i += 2;
            }
            other => {
                eprintln!(
                    "sealed_reserve_generic_apply_spend: error: unrecognized arguments: {other}"
                );
                return 2;
            }
        }
    }
    let preregistration = match preregistration {
        Some(value) => value,
        None => {
            eprintln!("sealed_reserve_generic_apply_spend: error: --preregistration is required");
            return 2;
        }
    };
    let target = match target {
        Some(value) => value,
        None => {
            eprintln!("sealed_reserve_generic_apply_spend: error: --target is required");
            return 2;
        }
    };
    let archive_version = match archive_version {
        Some(value) => value,
        None => {
            eprintln!("sealed_reserve_generic_apply_spend: error: --archive-version is required");
            return 2;
        }
    };
    let snapshot_label = match snapshot_label {
        Some(value) => value,
        None => {
            eprintln!("sealed_reserve_generic_apply_spend: error: --snapshot-label is required");
            return 2;
        }
    };
    let label = match label {
        Some(value) => value,
        None => {
            eprintln!("sealed_reserve_generic_apply_spend: error: --label is required");
            return 2;
        }
    };
    let args = GenericSpendArgs {
        preregistration: &preregistration,
        target: &target,
        archive_version,
        snapshot_label: &snapshot_label,
        label: &label,
        attempt_number,
        check_only,
    };
    let root = root_abs();
    match generic_apply_spend(&root, &args) {
        Ok(summary) => {
            let archive_rel = format!(
                "research/axis-a/sealed-reserve-v{}.json",
                args.archive_version
            );
            let archive_path = root.join(&archive_rel);
            let archive_sha = if archive_path.is_file() {
                match sha256_str(&archive_path) {
                    Ok(value) => value,
                    Err(message) => {
                        eprintln!("{message}");
                        return 1;
                    }
                }
            } else {
                let active_path = root.join("research/axis-a/sealed-reserve.json");
                match sha256_str(&active_path) {
                    Ok(value) => value,
                    Err(message) => {
                        eprintln!("{message}");
                        return 1;
                    }
                }
            };
            println!("active_size {}", summary.active_size);
            println!("active_file_sha256 {}", summary.active_file_sha256);
            println!(
                "active_task_list_sha256 {}",
                summary.active_task_list_sha256
            );
            println!("spent_record_sha256 {}", summary.spent_record_sha256);
            println!("spent_count {}", summary.spent_count);
            println!("spent_ids {}", summary.spent_ids);
            println!("attempt {}", summary.attempt.unwrap_or(args.attempt_number));
            println!("archive_path {archive_rel}");
            println!("archive_sha256 {archive_sha}");
            println!(
                "plan_gate_ok {}",
                if summary.plan_gate_ok {
                    "true"
                } else {
                    "false"
                }
            );
            println!("wrote {}", if summary.wrote { "true" } else { "false" });
            0
        }
        Err(SpendError::PlanGate(reason)) => {
            eprintln!("apply_spend refused: {reason}");
            1
        }
        Err(SpendError::Fail(message)) => {
            eprintln!("{message}");
            1
        }
    }
}
