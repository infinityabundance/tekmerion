//! Native port of `tests/test_t11_118_5_void_attempt2.py` (6 tests).
//!
//! Asserts the committed append-only attempt-1 void, the returned target and
//! versioned snapshots, the attempt-2 preregistration/preflight/result and the
//! attempt-2 spend transition on a bounded temporary fixture. OpenTimestamps
//! proofs are parsed natively (`ots_status::parse_ots`); no Python runtime is
//! invoked.

use std::fs;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::ots_status;
use tekmerion::tools::sealed_spend::{self, SpendError};

use crate::support::*;

const TASK: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";
const ATTEMPT2_DIR: &str = "research/sealed/reserve3/attempt2";
const PREREG_REL: &str = "research/sealed/reserve3/attempt2/preregistration.json";
const PREREG_OTS_REL: &str = "research/sealed/reserve3/attempt2/preregistration.json.ots";
const RUN_RESULT_REL: &str = "research/sealed/reserve3/attempt2/run-result.json";
const PREFLIGHT_STAMP_REL: &str = "research/sealed/reserve3/attempt2/preflight-stamp.json";
const VOID_REL: &str = "research/sealed/reserve3/void-attempt1.json";
const VOID_OTS_REL: &str = "research/sealed/reserve3/void-attempt1.json.ots";
const OLD_PREREG_REL: &str = "research/sealed/reserve3/preregistration.json";
const OLD_PREREG_OTS_REL: &str = "research/sealed/reserve3/preregistration.json.ots";
const OLD_RESULT_REL: &str = "research/sealed/reserve3/run-result.json";
const ACTIVE_REL: &str = "research/axis-a/sealed-reserve.json";
const SPENT_REL: &str = "research/axis-a/sealed-reserve-spent.json";
const ARCHIVE_V4_REL: &str = "research/axis-a/sealed-reserve-v4.json";
const ARCHIVE_V5_REL: &str = "research/axis-a/sealed-reserve-v5.json";
const ARCHIVE_V6_REL: &str = "research/axis-a/sealed-reserve-v6.json";
const SPENT_PRE_T11_139_REL: &str =
    "research/axis-a/sealed-reserve-spent-pre-t11-139-final-spend.json";
const SPENT_ATTEMPT1_REL: &str = "research/axis-a/sealed-reserve-spent-reserve3-attempt1.json";
const SPENT_PRE_ATTEMPT2_REL: &str =
    "research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json";

const OLD_EMIT: &str = "0bdff6fbebb542eae060d216069e9d1161430303013222ea79dc56431b72a142";
const NEW_EMIT: &str = "3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9";
const NEW_EMIT_X86: &str = "ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1";

const VOID_SHA: &str = "abcf4c94a3c28f4de6fa45b6063a5041cb6f4be524950a1cc954e331ae84ec1b";
const VOID_OTS_SHA: &str = "469ec344478173f0ecd9e26b0fa48f320832e9125086fb329eca55ca896410eb";
const ACTIVE_TASK_SHA: &str = "1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197";
const V5_TASK_SHA: &str = "a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a";
const FROZEN_JSON_SHA: &str = "38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6";

fn repo() -> std::path::PathBuf {
    repo_root()
}

fn path(rel: &str) -> std::path::PathBuf {
    repo().join(rel)
}

fn doc(rel: &str) -> PValue {
    parse_pv_file(&path(rel))
}

fn sha(rel: &str) -> String {
    sha256_file(&path(rel))
}

fn obj_len(value: &PValue) -> usize {
    value
        .as_obj()
        .unwrap_or_else(|| panic!("expected object, got {value:?}"))
        .len()
}

fn obj_contains(value: &PValue, key: &str) -> bool {
    value
        .as_obj()
        .map(|members| members.iter().any(|(k, _)| k == key))
        .unwrap_or(false)
}

fn str_items(value: &PValue) -> Vec<String> {
    value
        .as_arr()
        .unwrap_or_else(|| panic!("expected array, got {value:?}"))
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect()
}

/// Native equivalent of the Python `ots info` digest check: parse the detached
/// OpenTimestamps proof offline and assert it anchors the file's SHA-256.
fn assert_ots_anchors(ots_rel: &str, target_rel: &str) {
    let ots_path = path(ots_rel);
    let bytes = fs::read(&ots_path).unwrap_or_else(|e| panic!("read {ots_rel}: {e}"));
    assert!(!bytes.is_empty(), "{ots_rel} is empty");
    let info =
        ots_status::parse_ots(&bytes).unwrap_or_else(|error| panic!("parse {ots_rel}: {error}"));
    assert_eq!(pv_str(&info, &["file_hash_algorithm"]), "sha256");
    assert_eq!(
        pv_str(&info, &["anchored_file_digest"]),
        sha256_file(&path(target_rel)),
        "{ots_rel} does not anchor {target_rel}"
    );
}

#[test]
fn anchored_attempt1_files_are_byte_unchanged_and_voided() {
    assert_eq!(
        sha(OLD_PREREG_REL),
        "6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8"
    );
    assert_eq!(
        sha(OLD_PREREG_OTS_REL),
        "b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036"
    );
    assert_eq!(
        sha(OLD_RESULT_REL),
        "31299e0af2f92deea71c2e2b8bd2565ca68ad6a8002c3df421886a805d1c861d"
    );
    let void = doc(VOID_REL);
    assert_eq!(
        pv_str(&void, &["schema"]),
        "tekmerion.sealed-reserve-void/v1"
    );
    assert_eq!(pv_str(&void, &["target"]), TASK);
    assert_eq!(pv_i64(&void, &["attempt"]), 1);
    assert_eq!(pv_str(&void, &["status"]), "voided");
    assert_eq!(
        pv_str(&void, &["statement"]),
        "second attempt; first refused at routing before the kernel"
    );
    let reason = pv_str(&void, &["reason"]);
    assert!(reason.contains("refused before the kernel at op_of/CLI routing"));
    assert!(reason.contains("only the object SHA-256 was computed"));
    assert!(reason.contains("not decoded, disassembled or copied"));
    assert!(reason.contains("no answer and no kernel state"));
    let refusal = pv_path(&void, &["refusal"]);
    assert!(pv_bool(refusal, &["before_kernel"]));
    assert_eq!(pv_str(refusal, &["stage"]), "op_of/CLI routing");
    assert_eq!(pv_i64(refusal, &["emission_attempts"]), 1);
    assert_eq!(pv_i64(refusal, &["kernel_attempts"]), 0);
    assert!(pv_bool(refusal, &["object_sha256_computed"]));
    assert!(!pv_bool(refusal, &["object_decoded"]));
    assert!(!pv_bool(refusal, &["object_disassembled"]));
    assert!(!pv_bool(refusal, &["object_copied"]));
    assert!(!pv_bool(refusal, &["answer_emitted"]));
    assert!(pv_path(refusal, &["kernel_state"]).is_null());
    let anchored = pv_path(&void, &["anchored_artifacts"]);
    assert!(!pv_bool(anchored, &["preregistration", "edited"]));
    assert!(!pv_bool(anchored, &["run_result", "edited"]));
    assert_eq!(
        pv_str(anchored, &["preregistration", "sha256"]),
        sha(OLD_PREREG_REL)
    );
    assert_eq!(
        pv_str(anchored, &["preregistration_ots", "sha256"]),
        sha(OLD_PREREG_OTS_REL)
    );
    assert_eq!(
        pv_str(anchored, &["run_result", "sha256"]),
        sha(OLD_RESULT_REL)
    );
    let ots_path = path(VOID_OTS_REL);
    assert!(ots_path.is_file() && fs::metadata(&ots_path).unwrap().len() > 0);
    assert_ots_anchors(VOID_OTS_REL, VOID_REL);
}

#[test]
fn void_returned_target_and_versioned_snapshots_are_consistent() {
    let active = doc(ACTIVE_REL);
    let spent = doc(SPENT_REL);
    let void = doc(VOID_REL);
    assert_eq!(pv_i64(&active, &["size"]), 31);
    let active_tasks = str_items(pv_path(&active, &["tasks"]));
    assert_eq!(active_tasks.len(), 31);
    assert!(!active_tasks.contains(&TASK.to_string()));
    assert_eq!(pv_str(&active, &["sha256"]), ACTIVE_TASK_SHA);
    let spent_map = pv_path(&spent, &["spent"]);
    assert_eq!(obj_len(spent_map), 9);
    assert!(obj_contains(spent_map, TASK));
    for task in &active_tasks {
        assert!(!obj_contains(spent_map, task));
    }
    assert_eq!(pv_i64(&spent, &["active_size"]), 31);
    assert_eq!(pv_str(&spent, &["active_file_sha256"]), sha(ACTIVE_REL));
    assert_eq!(
        pv_str(&spent, &["active_task_list_sha256"]),
        pv_str(&active, &["sha256"])
    );
    assert_eq!(pv_i64(&spent, &["original_size"]), 40);
    assert_eq!(
        pv_i64(&spent, &["original_size"]),
        pv_i64(&spent, &["active_size"]) + obj_len(spent_map) as i64
    );
    let voids = pv_arr(&spent, &["voids"]);
    assert_eq!(voids.len(), 1);
    let entry = &voids[0];
    assert_eq!(pv_i64(entry, &["attempt"]), 1);
    assert_eq!(pv_str(entry, &["target"]), TASK);
    assert!(pv_bool(entry, &["returned_to_active_reserve"]));
    assert_eq!(pv_str(entry, &["void_record_sha256"]), sha(VOID_REL));
    assert_eq!(
        pv_str(entry, &["void_record_ots_sha256"]),
        sha(VOID_OTS_REL)
    );
    assert_eq!(
        pv_str(entry, &["preregistration_sha256"]),
        sha(OLD_PREREG_REL)
    );
    assert_eq!(pv_str(entry, &["run_result_sha256"]), sha(OLD_RESULT_REL));
    let attempts: Vec<(i64, String)> = pv_arr(&spent, &["attempts"])
        .iter()
        .map(|row| {
            (
                pv_i64(row, &["attempt"]),
                pv_str(row, &["status"]).to_string(),
            )
        })
        .collect();
    assert_eq!(
        attempts,
        vec![
            (1, "voided".to_string()),
            (2, "spent".to_string()),
            (1, "spent".to_string())
        ]
    );
    assert_eq!(sha(ARCHIVE_V4_REL), pv_str(&spent, &["archived_v4_sha256"]));
    assert_eq!(sha(ARCHIVE_V5_REL), pv_str(&spent, &["archived_v5_sha256"]));
    let v4 = doc(ARCHIVE_V4_REL);
    assert_eq!(pv_i64(&v4, &["size"]), 32);
    assert!(!str_items(pv_path(&v4, &["tasks"])).contains(&TASK.to_string()));
    let v5 = doc(ARCHIVE_V5_REL);
    assert_eq!(pv_i64(&v5, &["size"]), 33);
    assert!(str_items(pv_path(&v5, &["tasks"])).contains(&TASK.to_string()));
    assert_eq!(pv_str(&v5, &["sha256"]), V5_TASK_SHA);
    assert_eq!(
        pv_str(&v5, &["sha256"]),
        pv_str(
            &void,
            &["reserve_effect", "active_task_list_sha256_after_void"]
        )
    );
    assert_eq!(
        sha(SPENT_ATTEMPT1_REL),
        pv_str(&spent, &["archived_v4_spent_snapshot_sha256"])
    );
    assert_eq!(
        sha(SPENT_PRE_ATTEMPT2_REL),
        pv_str(&spent, &["pre_reserve3_attempt2_spent_snapshot_sha256"])
    );
    let prior_spent = doc(SPENT_ATTEMPT1_REL);
    assert_eq!(obj_len(pv_path(&prior_spent, &["spent"])), 8);
    assert!(obj_contains(pv_path(&prior_spent, &["spent"]), TASK));
    let pre_attempt2 = doc(SPENT_PRE_ATTEMPT2_REL);
    assert_eq!(obj_len(pv_path(&pre_attempt2, &["spent"])), 7);
    assert!(!obj_contains(pv_path(&pre_attempt2, &["spent"]), TASK));
    assert_eq!(pv_arr(&pre_attempt2, &["voids"]).len(), 1);
}

#[test]
fn preregistration_pins_new_freeze_and_void_and_is_ots_anchored() {
    let prereg = doc(PREREG_REL);
    assert_eq!(pv_i64(&prereg, &["attempt_number"]), 2);
    assert_eq!(
        pv_str(&prereg, &["statement"]),
        "second attempt; first refused at routing before the kernel"
    );
    assert_eq!(
        str_items(pv_path(&prereg, &["selected_task_ids"])),
        vec![TASK.to_string()]
    );
    assert_eq!(pv_i64(&prereg, &["selected_count"]), 1);
    assert!(pv_bool(&prereg, &["one_target_only"]));
    assert_eq!(pv_str(&prereg, &["claim_class"]), "templated");
    assert!(pv_bool(&prereg, &["modulus", "real_public_modulus"]));
    assert!(!pv_bool(&prereg, &["modulus", "like_modulus"]));
    assert_eq!(pv_str(&prereg, &["modulus", "symbol"]), "p_384");
    assert!(!pv_bool(
        &prereg,
        &["generator_exposure", "read_upstream_source"]
    ));
    assert!(!pv_bool(
        &prereg,
        &["generator_exposure", "disassembled_upstream_object"]
    ));
    assert_eq!(pv_str(&prereg, &["execution_mode", "mode"]), "cold");
    assert!(!pv_bool(&prereg, &["execution_mode", "fork_server_used"]));
    assert!(!pv_bool(
        &prereg,
        &["execution_mode", "preloaded_mont_help"]
    ));
    assert!(pv_arr(&prereg, &["execution_mode", "extra_modules"]).is_empty());
    assert_eq!(pv_str(&prereg, &["execution_mode", "memory_cap"]), "2G");
    assert_eq!(pv_i64(&prereg, &["attempt_budget", "max_attempts"]), 1);
    assert!(pv_str(&prereg, &["attempt_budget", "stopping_rule"]).contains("No retry"));
    assert!(pv_str(&prereg, &["attempt_budget", "stopping_rule"])
        .to_lowercase()
        .contains("second attempt; the first was refused at routing before the kernel"));
    let attempt = pv_path(&prereg, &["attempt"]);
    assert_eq!(pv_i64(attempt, &["previous_attempt"]), 1);
    assert_eq!(pv_str(attempt, &["previous_attempt_status"]), "voided");
    assert!(pv_bool(
        attempt,
        &["previous_attempt_refused_before_kernel"]
    ));
    assert_eq!(pv_str(attempt, &["void_record", "sha256"]), sha(VOID_REL));
    assert_eq!(
        pv_str(attempt, &["void_record", "ots_sha256"]),
        sha(VOID_OTS_REL)
    );
    assert_eq!(
        pv_str(&prereg, &["digests", "frozen_json_sha256"]),
        FROZEN_JSON_SHA
    );
    assert_eq!(
        pv_str(
            &prereg,
            &["frozen_engine", "engine_binaries", "emit", "sha256"]
        ),
        NEW_EMIT
    );
    assert_eq!(
        pv_str(
            &prereg,
            &["frozen_engine", "engine_binaries", "emit_x86", "sha256"]
        ),
        NEW_EMIT_X86
    );
    assert_ne!(
        pv_str(
            &prereg,
            &["frozen_engine", "engine_binaries", "emit", "sha256"]
        ),
        OLD_EMIT
    );
    assert_eq!(
        pv_str(&prereg, &["freeze_identity", "commit"]),
        "2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1"
    );
    assert_eq!(
        pv_str(&prereg, &["freeze_identity", "attestation", "sha256"]),
        sha(&format!("{ATTEMPT2_DIR}/freeze-attestation.json"))
    );
    assert_eq!(
        pv_str(&prereg, &["digests", "guard_manifest_sha256"]),
        sha(&format!("{ATTEMPT2_DIR}/guard-manifest.json"))
    );
    assert_eq!(
        pv_str(&prereg, &["digests", "harness_manifest_jail_sha256"]),
        sha(&format!("{ATTEMPT2_DIR}/harness-manifest-jail.json"))
    );
    assert_eq!(
        pv_str(&prereg, &["digests", "void_record_sha256"]),
        sha(VOID_REL)
    );
    assert_eq!(
        pv_str(&prereg, &["digests", "void_record_ots_sha256"]),
        sha(VOID_OTS_REL)
    );
    let ots_path = path(PREREG_OTS_REL);
    assert!(ots_path.is_file() && fs::metadata(&ots_path).unwrap().len() > 0);
    assert_ots_anchors(PREREG_OTS_REL, PREREG_REL);
    assert_eq!(
        pv_str(&prereg, &["digests", "attempt1_preregistration_sha256"]),
        sha(OLD_PREREG_REL)
    );
    assert_eq!(
        pv_str(&prereg, &["digests", "attempt1_run_result_sha256"]),
        sha(OLD_RESULT_REL)
    );
}

#[test]
fn preflight_stamp_all_gates_ok() {
    let stamp = doc(PREFLIGHT_STAMP_REL);
    assert!(pv_bool(&stamp, &["ok"]));
    assert!(pv_arr(&stamp, &["failures"]).is_empty());
    for name in [
        "blindness",
        "freeze_identity",
        "jail_selftest",
        "digest_pins",
        "reserve",
    ] {
        assert!(pv_bool(&stamp, &["checks", name, "ok"]), "{name}");
    }
    assert_eq!(pv_i64(&stamp, &["checks", "reserve", "reserve_size"]), 32);
    assert_eq!(obj_len(pv_path(&stamp, &["checks", "reserve", "leaks"])), 0);
    assert_eq!(pv_str(&stamp, &["digests", "frozen_json"]), FROZEN_JSON_SHA);
}

#[test]
fn attempt2_result_is_capped_honest_and_clean() {
    let result = doc(RUN_RESULT_REL);
    let prereg = doc(PREREG_REL);
    assert_eq!(pv_i64(&result, &["attempt_number"]), 2);
    assert_eq!(
        pv_str(&result, &["statement"]),
        "second attempt; first refused at routing before the kernel"
    );
    assert!(!pv_bool(&result, &["coverage_claim"]));
    assert_eq!(pv_str(&result, &["admission"]), "not-admitted");
    assert_eq!(pv_str(&result, &["outcome_class"]), "capped");
    assert_eq!(pv_str(&result, &["kernel_verdict"]), "capped");
    assert!(pv_str(&result, &["residual"]).contains("allocation failure during minor GC"));
    assert_eq!(pv_i64(&result, &["attempts", "budget"]), 1);
    assert_eq!(pv_i64(&result, &["attempts", "used"]), 1);
    assert_eq!(pv_i64(&result, &["attempts", "emission_attempts"]), 1);
    assert_eq!(pv_i64(&result, &["attempts", "kernel_replays_started"]), 1);
    assert!(pv_bool(&result, &["attempts", "cap_fired"]));
    assert_eq!(pv_str(&result, &["attempts", "cap_limit"]), "2G");
    let emission = pv_path(&result, &["emission"]);
    assert_eq!(pv_i64(emission, &["rc"]), 0);
    assert!(pv_bool(emission, &["answer_emitted"]));
    assert!(pv_str(emission, &["route_selection"]).contains("class=forward-mont"));
    assert_eq!(
        pv_str(emission, &["answer_sha256"]),
        "7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901"
    );
    assert_eq!(pv_i64(emission, &["answer_bytes"]), 428057);
    let cold = pv_path(&result, &["cold_capture"]);
    assert_eq!(pv_i64(cold, &["rc"]), 5);
    assert_eq!(pv_i64(cold, &["kernel_rc"]), 134);
    assert_eq!(pv_str(cold, &["kernel_verdict"]), "capped");
    assert!(pv_bool(cold, &["cap", "fired"]));
    assert_eq!(pv_str(cold, &["cap", "limit"]), "2G");
    assert_eq!(pv_i64(cold, &["cap", "inner_rc"]), 134);
    assert!(
        pv_i64(cold, &["cap", "inner_max_process_vmhwm_kb"]) > 1_800_000,
        "cap inner max vmhwm"
    );
    assert_eq!(pv_str(cold, &["mode"]), "cold");
    assert!(!pv_bool(cold, &["fork_server_used"]));
    assert!(!pv_bool(cold, &["preloaded_mont_help"]));
    assert!(pv_arr(cold, &["extra_modules"]).is_empty());
    assert_eq!(
        pv_str(
            cold,
            &["isolation", "isolation_kernel_state_constants_sha256"]
        ),
        "f9d0346a600504633ada69d094786b90c43d018c4a4d1119886a7b1411e2cd8e"
    );
    assert_eq!(
        pv_str(cold, &["isolation", "isolation_kernel_state_axioms_sha256"]),
        "5098ca5623fcb547ddb6c799d3c6a1a29f2a3e2635891cbaaa1511f15b6bf023"
    );
    assert_eq!(
        pv_str(
            cold,
            &["isolation", "isolation_kernel_state_definitions_sha256"]
        ),
        "ccd18f006bfee0d1cf56ada032cb8705e2c28769c1f6de6acbcdc60908c18417"
    );
    assert_eq!(pv_i64(&result, &["proof_exposure_log_lines"]), 0);
    assert_eq!(
        pv_str(&result, &["fingerprints", "preregistration_sha256"]),
        sha(PREREG_REL)
    );
    assert_eq!(
        pv_str(&result, &["fingerprints", "preregistration_ots_sha256"]),
        sha(PREREG_OTS_REL)
    );
    assert_eq!(
        pv_str(&result, &["fingerprints", "preflight_stamp_sha256"]),
        sha(PREFLIGHT_STAMP_REL)
    );
    assert_eq!(
        pv_str(&result, &["spent_ledger_effect", "active_file_sha256"]),
        sha(ARCHIVE_V6_REL)
    );
    assert_eq!(
        pv_str(&result, &["spent_ledger_effect", "spent_record_sha256"]),
        sha(SPENT_PRE_T11_139_REL)
    );
    assert_eq!(
        pv_str(&result, &["fingerprints", "engine_emit_sha256"]),
        pv_str(
            &prereg,
            &["frozen_engine", "engine_binaries", "emit", "sha256"]
        )
    );
}

#[test]
fn apply_spend_attempt2_gate_refusal_aborts_and_approval_matches_live_state() {
    let tmp = TempDir::new("void-attempt2-apply");
    let root = tmp.path();
    let axis = root.join("research/axis-a");
    let attempt2 = root.join("research/sealed/reserve3/attempt2");
    let void_dir = root.join("research/sealed/reserve3");
    fs::create_dir_all(&axis).unwrap();
    fs::create_dir_all(&attempt2).unwrap();
    // Pre-attempt-2 state: restored 33-id active (v5) and 7-id spent.
    copy_file(&path(ARCHIVE_V5_REL), &axis.join("sealed-reserve.json"));
    copy_file(&path(ARCHIVE_V5_REL), &axis.join("sealed-reserve-v5.json"));
    copy_file(
        &path("research/axis-a/sealed-reserve-v5.json.ots"),
        &axis.join("sealed-reserve-v5.json.ots"),
    );
    copy_file(
        &path(SPENT_PRE_ATTEMPT2_REL),
        &axis.join("sealed-reserve-spent.json"),
    );
    copy_file(&path(VOID_REL), &void_dir.join("void-attempt1.json"));
    copy_file(
        &path(VOID_OTS_REL),
        &void_dir.join("void-attempt1.json.ots"),
    );
    copy_file(&path(PREREG_REL), &attempt2.join("preregistration.json"));
    let snapshot = axis.join("sealed-reserve-spent-pre-reserve3-attempt2.json");
    let active_before = fs::read(axis.join("sealed-reserve.json")).unwrap();
    let spent_before = fs::read(axis.join("sealed-reserve-spent.json")).unwrap();

    let refused = sealed_spend::attempt2_apply_spend_with_gate(root, false, |_, _| {
        Err("route-mismatch: injected test refusal".to_string())
    });
    match refused {
        Err(SpendError::PlanGate(reason)) => {
            assert_eq!(reason, "route-mismatch: injected test refusal");
        }
        Err(other) => panic!("expected PlanGate refusal, got {other:?}"),
        Ok(_) => panic!("expected PlanGate refusal, got success"),
    }
    assert_eq!(
        fs::read(axis.join("sealed-reserve.json")).unwrap(),
        active_before
    );
    assert_eq!(
        fs::read(axis.join("sealed-reserve-spent.json")).unwrap(),
        spent_before
    );
    assert!(!snapshot.exists());
    let active_doc = parse_pv_text(std::str::from_utf8(&active_before).unwrap());
    assert!(str_items(pv_path(&active_doc, &["tasks"])).contains(&TASK.to_string()));
    assert_eq!(pv_i64(&active_doc, &["size"]), 33);

    let summary = sealed_spend::attempt2_apply_spend_with_gate(root, true, |_, _| Ok(()))
        .expect("check_only spend");
    assert!(summary.plan_gate_ok);
    assert!(!summary.wrote);
    assert_eq!(
        fs::read(axis.join("sealed-reserve.json")).unwrap(),
        active_before
    );
    assert_eq!(
        fs::read(axis.join("sealed-reserve-spent.json")).unwrap(),
        spent_before
    );
    assert!(!snapshot.exists());

    let written = sealed_spend::attempt2_apply_spend_with_gate(root, false, |_, _| Ok(()))
        .expect("approved spend");
    assert!(written.wrote);
    assert_eq!(written.attempt, Some(2));
    let active_after = fs::read(axis.join("sealed-reserve.json")).unwrap();
    let spent_after = fs::read(axis.join("sealed-reserve-spent.json")).unwrap();
    // The attempt-2 transition is historical: its post-attempt-2 state is
    // preserved as the pre-T11.139.40 archive and spent snapshot.
    assert_eq!(active_after, fs::read(path(ARCHIVE_V6_REL)).unwrap());
    assert_eq!(spent_after, fs::read(path(SPENT_PRE_T11_139_REL)).unwrap());
    assert!(snapshot.is_file());
    let active_doc_after = parse_pv_text(std::str::from_utf8(&active_after).unwrap());
    let spent_doc_after = parse_pv_text(std::str::from_utf8(&spent_after).unwrap());
    assert_eq!(pv_i64(&active_doc_after, &["size"]), 32);
    assert!(!str_items(pv_path(&active_doc_after, &["tasks"])).contains(&TASK.to_string()));
    assert!(obj_contains(pv_path(&spent_doc_after, &["spent"]), TASK));
    let attempts: Vec<(i64, String)> = pv_arr(&spent_doc_after, &["attempts"])
        .iter()
        .map(|row| {
            (
                pv_i64(row, &["attempt"]),
                pv_str(row, &["status"]).to_string(),
            )
        })
        .collect();
    assert_eq!(
        attempts,
        vec![(1, "voided".to_string()), (2, "spent".to_string())]
    );
}
