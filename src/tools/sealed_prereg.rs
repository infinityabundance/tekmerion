//! Native ports of the deterministic reserve preregistration builders
//! (T11.131.6):
//! * `research/sealed/reserve2/build_preregistration.py`
//! * `research/sealed/reserve3/build_preregistration.py`
//! * `research/sealed/reserve3/attempt2/build_preregistration.py`
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

fn sha256_str(path: &Path) -> Result<String, String> {
    sha256_file(path).map_err(|error| format!("cannot hash {}: {error}", path.display()))
}

fn require_file(path: &Path) -> Result<(), String> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!("missing file: {}", path.display()))
    }
}

pub const SOURCE_DIGEST_SCHEMA: &str = "tekmerion.preregistration-source-digests/v1";
pub const SOURCE_DIGEST_MANIFEST: &str = "preregistration-source-digests.json";

/// Load the committed historical source-digest manifest for a preregistration
/// builder. Live source files are never hashed: later edits to today's source
/// must not move a historical preregistration document or its hash.
fn load_source_digests(here: &Path) -> Result<BTreeMap<String, (String, String)>, String> {
    let path = here.join(SOURCE_DIGEST_MANIFEST);
    require_file(&path)?;
    let doc = read_json_pv(&path)?;
    if doc.get_str("schema") != Some(SOURCE_DIGEST_SCHEMA) {
        return Err(format!(
            "source digest manifest {}: schema must be {SOURCE_DIGEST_SCHEMA:?}",
            path.display()
        ));
    }
    let files = doc.get("files").and_then(PValue::as_obj).ok_or_else(|| {
        format!(
            "source digest manifest {}: missing files object",
            path.display()
        )
    })?;
    let mut out = BTreeMap::new();
    for (key, value) in files {
        let rel = value.get_str("path").unwrap_or("").to_string();
        let sha = value.get_str("sha256").unwrap_or("").to_string();
        if rel.is_empty()
            || rel.starts_with('/')
            || rel.contains("../")
            || sha.len() != 64
            || !sha.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(format!(
                "source digest manifest {}: invalid entry {key:?}",
                path.display()
            ));
        }
        out.insert(key.clone(), (rel, sha));
    }
    Ok(out)
}

fn source_field(digests: &BTreeMap<String, (String, String)>, key: &str) -> Result<PValue, String> {
    let (path, sha) = digests
        .get(key)
        .ok_or_else(|| format!("source digest manifest missing {key}"))?;
    Ok(PValue::obj(vec![
        ("path", PValue::str(path)),
        ("sha256", PValue::str(sha)),
    ]))
}

fn emitters_simple(attestation: &PValue) -> Result<PValue, String> {
    let emitters = attestation
        .get("emitters")
        .ok_or_else(|| "attestation has no emitters".to_string())?;
    let map = emitters
        .as_obj()
        .ok_or_else(|| "attestation emitters is not an object".to_string())?;
    let mut fields: Vec<(String, PValue)> = Vec::new();
    let mut keys: Vec<String> = map.iter().map(|(k, _)| k.clone()).collect();
    keys.sort();
    for key in keys {
        let value = map.iter().find(|(k, _)| *k == key).map(|(_, v)| v).unwrap();
        fields.push((
            key,
            PValue::obj(vec![
                ("path", value.get("path").cloned().unwrap_or(PValue::Null)),
                (
                    "sha256",
                    value.get("sha256").cloned().unwrap_or(PValue::Null),
                ),
            ]),
        ));
    }
    Ok(PValue::Obj(fields))
}

// ---------------------------------------------------------------------------
// reserve2/build_preregistration.py
// ---------------------------------------------------------------------------

pub const RESERVE2_FREEZE_COMMIT: &str = "84b59dba7e3a9e0da6092d7e91d288789f340dd4";
pub const RESERVE2_SELECTED_IDS: [&str; 3] = [
    "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
    "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
    "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
];
pub const RESERVE2_SELECTION_RULE: &str = "Among active reserve ids classified in-scope for a frozen constructor by public query shape alone, take all sorted by task id, up to 4 targets; if none, do not spend.";

pub fn reserve2_build_preregistration_doc(root: &Path) -> Result<PValue, String> {
    let here = root.join("research/sealed/reserve2");
    let root_str = root.to_string_lossy();
    let reserve_path = root.join("research/axis-a/sealed-reserve.json");
    let classification_path = root.join("research/experiments/xcii678/reserve-classification.json");
    let problems_path = root.join(".bench/problems.json");
    let reserve_raw = fs::read(&reserve_path)
        .map_err(|error| format!("cannot read {}: {error}", reserve_path.display()))?;
    let reserve = read_json_pv(&reserve_path)?;
    let targets = read_json_pv(&here.join("targets.json"))?;
    let queries = read_json_pv(&here.join("queries.json"))?;
    let _ = queries;
    let attestation = read_json_pv(&here.join("freeze-attestation.json"))?;
    let classification_doc = read_json_pv(&classification_path)?;
    let target_rows = targets
        .get("targets")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "reserve2: targets.json has no targets".to_string())?;
    let mut ops: Vec<String> = target_rows
        .iter()
        .filter_map(|row| row.get_str("op").map(|s| s.to_string()))
        .collect();
    ops.sort();
    ops.dedup();
    let selected_ops = PValue::Arr(ops.into_iter().map(PValue::str).collect());
    let selected_ids = PValue::Arr(
        RESERVE2_SELECTED_IDS
            .iter()
            .map(|s| PValue::str(*s))
            .collect(),
    );
    let freeze_id = RESERVE2_FREEZE_COMMIT;
    let targets_pv: Vec<PValue> = target_rows
        .iter()
        .map(|row| {
            PValue::obj(vec![
                ("task", row.get("task").cloned().unwrap_or(PValue::Null)),
                ("arch", row.get("arch").cloned().unwrap_or(PValue::Null)),
                ("op", row.get("op").cloned().unwrap_or(PValue::Null)),
                ("family", row.get("family").cloned().unwrap_or(PValue::Null)),
                (
                    "query_shape_class",
                    row.get("query_shape_class")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "object_sha256",
                    row.get("object_sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "spec_sha256",
                    row.get("spec_sha256").cloned().unwrap_or(PValue::Null),
                ),
            ])
        })
        .collect();
    let attestation_sha = sha256_str(&here.join("freeze-attestation.json"))?;
    let emitters = emitters_simple(&attestation)?;
    let document = PValue::Obj(vec![
        (
            "schema".into(),
            PValue::str("tekmerion-sealed-reserve2-preregistration/v1"),
        ),
        (
            "generated_for".into(),
            PValue::str("xcii679 / T11.109.1 (reserve2 jailed reserve run)"),
        ),
        (
            "status".into(),
            PValue::str("preregistered-before-spend-and-preflight"),
        ),
        ("harness_repo_root".into(), PValue::str(root.to_string_lossy())),
        (
            "selection_rule".into(),
            PValue::obj(vec![
                ("rule", PValue::str(RESERVE2_SELECTION_RULE)),
                ("max_targets", PValue::int(4)),
                (
                    "ordering",
                    PValue::str("selected ids sorted by task id"),
                ),
                (
                    "selector",
                    PValue::str("research/sealed/reserve2/select_reserve2.py"),
                ),
                (
                    "classification",
                    PValue::str("research/experiments/xcii678/classify_reserve.py"),
                ),
                (
                    "classification_path",
                    PValue::str("research/experiments/xcii678/reserve-classification.json"),
                ),
                ("classification_sha256", PValue::str(sha256_str(&classification_path)?)),
                (
                    "classification_counts",
                    classification_doc
                        .get("counts")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                ("written_before_any_engine_run", PValue::Bool(true)),
            ]),
        ),
        (
            "reserve".into(),
            PValue::obj(vec![
                (
                    "active_path",
                    PValue::str("research/axis-a/sealed-reserve.json"),
                ),
                ("active_file_sha256", PValue::str(sha256::hex(&reserve_raw))),
                (
                    "active_size",
                    reserve.get("size").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "active_task_list_sha256",
                    reserve.get("sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "schema",
                    reserve.get("schema").cloned().unwrap_or(PValue::Null),
                ),
                ("seed", reserve.get("seed").cloned().unwrap_or(PValue::Null)),
                (
                    "seed_sha256",
                    reserve.get("seed_sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "note",
                    PValue::str(
                        "At selection and preregistration time the active reserve had 36 ids (after the reserve1 spend). It is archived byte-identically as research/axis-a/sealed-reserve-v2.json after this preregistration is fixed and OTS-anchored, before preflight; the 3 selected ids are then spent and the active list becomes 33 ids.",
                    ),
                ),
            ]),
        ),
        ("targets".into(), PValue::Arr(targets_pv)),
        ("selected_task_ids".into(), selected_ids.clone()),
        ("selected_ops".into(), selected_ops),
        (
            "expected_checks".into(),
            PValue::obj(vec![
                (
                    "preflight_gates_expected_ok",
                    PValue::Arr(
                        [
                            "blindness",
                            "freeze_identity",
                            "jail_selftest",
                            "digest_pins",
                            "reserve",
                        ]
                        .iter()
                        .map(|s| PValue::str(*s))
                        .collect(),
                    ),
                ),
                (
                    "blindness_relaxations_required",
                    PValue::obj(vec![
                        (
                            "op_relaxation",
                            PValue::Arr(vec![PValue::str("deamont")]),
                        ),
                        (
                            "task_id_relaxation_kind",
                            PValue::str("publicly-enumerated-reserve"),
                        ),
                        ("task_ids", selected_ids.clone()),
                    ]),
                ),
                (
                    "freeze_commit_is_immutable_sha",
                    PValue::str(freeze_id),
                ),
                (
                    "selected_count",
                    PValue::int(RESERVE2_SELECTED_IDS.len() as i64),
                ),
                (
                    "active_reserve_after_spend_size",
                    PValue::int(33),
                ),
                (
                    "active_reserve_disjoint_from_selected_after_spend",
                    PValue::Bool(true),
                ),
                (
                    "target_shape_class",
                    PValue::str("fixed_width_x86_demont_inverse_mod"),
                ),
                (
                    "frozen_constructor_support",
                    PValue::str(
                        "registered fixed-width MontgomeryReduction shape on x86 (constructor proven at x86 demont p256/p384/p384_alt)",
                    ),
                ),
                (
                    "outcome_policy",
                    PValue::str(
                        "Record each target's verbatim sealed-results row and outcome (proved/refused/crashed) without suppression or retry; no kernel check is performed in this run and no coverage/synthesis claim is made merely from an emitter outcome.",
                    ),
                ),
            ]),
        ),
        (
            "blindness_check".into(),
            PValue::obj(vec![
                (
                    "corpus",
                    PValue::str(format!("git:{freeze_id}:research/receipts")),
                ),
                ("exit_code", PValue::int(1)),
                (
                    "finding",
                    PValue::str(
                        "Not blind. The reserve is publicly enumerated in research/axis-a/sealed-reserve.json, research/axis-a/sealed-reserve.md, and research/receipts/xcii599-reserve.md lists all 40 reserve ids, so all 3 selected task ids and the op token 'deamont' are named under research/receipts/** at the immutable commit. This is a protected, development-excluded evaluation reserve run, not a blind or independent-synthesis claim.",
                    ),
                ),
                (
                    "needles",
                    PValue::str("the 3 selected task ids and the op token 'deamont'"),
                ),
                (
                    "result_line",
                    PValue::str(
                        "RECEIPT_NAMES_SELECTED ['deamont', 'x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT', 'x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT', 'x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT']",
                    ),
                ),
                (
                    "selected_ops_named",
                    PValue::Arr(vec![PValue::str("deamont")]),
                ),
                ("selected_task_ids_named", selected_ids.clone()),
                ("selected_task_ids_relaxed", selected_ids.clone()),
                ("selected_task_ids_unrelaxed", PValue::Arr(Vec::new())),
                (
                    "task_id_relaxation_note",
                    PValue::str(
                        "The 3 selected task ids are covered by an explicit task-id-level relaxation (kind publicly-enumerated-reserve) because the reserve ids are publicly enumerated in research/receipts/xcii599-reserve.md and research/axis-a/sealed-reserve.json. This is a protected, development-excluded reserve run, not a blind/independent-synthesis claim.",
                    ),
                ),
                (
                    "saved_output",
                    PValue::str("research/sealed/reserve2/blindness-check-prefreeze.txt"),
                ),
            ]),
        ),
        (
            "relaxations".into(),
            PValue::Arr(vec![
                PValue::obj(vec![
                    (
                        "kind",
                        PValue::str("public-reserve-enumeration-op-relaxation"),
                    ),
                    ("ops", PValue::Arr(vec![PValue::str("deamont")])),
                    (
                        "reason",
                        PValue::str(
                            "The selected op token is already named in research/receipts/** because the reserve is publicly enumerated by design. No claim of blindness is made.",
                        ),
                    ),
                ]),
                PValue::obj(vec![
                    ("kind", PValue::str("publicly-enumerated-reserve")),
                    (
                        "reason",
                        PValue::str(
                            "The reserve ids are publicly enumerated in research/receipts/xcii599-reserve.md and research/axis-a/sealed-reserve.json, so the 3 selected task ids are already named under research/receipts/**. This task-id-level relaxation covers exactly those 3 preregistered ids. This is a protected, development-excluded reserve run, NOT a blind/independent-synthesis claim.",
                        ),
                    ),
                    ("tasks", selected_ids.clone()),
                ]),
            ]),
        ),
        (
            "digests".into(),
            PValue::obj(vec![
                (
                    "targets_sha256",
                    PValue::str(sha256_str(&here.join("targets.json"))?),
                ),
                (
                    "queries_sha256",
                    PValue::str(sha256_str(&here.join("queries.json"))?),
                ),
                (
                    "problems_sha256",
                    PValue::str(sha256_str(&problems_path)?),
                ),
                (
                    "harness_manifest_sha256",
                    PValue::str(sha256_str(&here.join("harness-manifest.json"))?),
                ),
                (
                    "harness_manifest_jail_sha256",
                    PValue::str(sha256_str(&here.join("harness-manifest-jail.json"))?),
                ),
                (
                    "guard_manifest_sha256",
                    PValue::str(sha256_str(&here.join("guard-manifest.json"))?),
                ),
                (
                    "frozen_json_sha256",
                    PValue::str(sha256_str(&here.join("frozen.json"))?),
                ),
                ("freeze_attestation_sha256", PValue::str(attestation_sha.clone())),
                (
                    "active_reserve_file_sha256_at_preregistration",
                    PValue::str(sha256::hex(&reserve_raw)),
                ),
                (
                    "active_reserve_task_list_sha256_at_preregistration",
                    reserve.get("sha256").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "active_reserve_size_at_preregistration",
                    reserve.get("size").cloned().unwrap_or(PValue::Null),
                ),
            ]),
        ),
        (
            "freeze_identity".into(),
            PValue::obj(vec![
                ("kind", PValue::str("commit-sha")),
                ("commit", PValue::str(freeze_id)),
                ("freeze_tag", PValue::str(freeze_id)),
                (
                    "note",
                    PValue::str(
                        "Immutable commit SHA at dispatch (branch staging, no tag created). Live release emitters were verified by byte-reproducible rebuild (tools/repro_build.sh) and match target/release/{emit,emit_x86}.",
                    ),
                ),
                (
                    "attestation",
                    PValue::obj(vec![
                        (
                            "path",
                            PValue::str("research/sealed/reserve2/freeze-attestation.json"),
                        ),
                        ("sha256", PValue::str(attestation_sha.clone())),
                        (
                            "tools_tree_digest",
                            attestation
                                .get("tools_tree_digest")
                                .cloned()
                                .unwrap_or(PValue::Null),
                        ),
                        ("emitters", emitters.clone()),
                        (
                            "verify_line",
                            PValue::str(format!(
                                "ATTESTATION_VERIFIED path=research/sealed/reserve2/freeze-attestation.json freeze_tag={freeze_id} source_commit={freeze_id} tools_tree_digest={} emitters=arm,x86",
                                attestation
                                    .get_str("tools_tree_digest")
                                    .unwrap_or("")
                            )),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "engine_build".into(),
            PValue::obj(vec![
                (
                    "repro_command",
                    PValue::str(format!(
                        "TEKMERION_CAP_LEDGER={root_str}/.bench/xcii678/sessions.jsonl REPRO_WORKDIR={root_str}/.bench/xcii678/repro-build tools/repro_build.sh"
                    )),
                ),
                (
                    "repro_result",
                    PValue::str(
                        "repro_build: RESULT REPRODUCIBLE (all emitters byte-identical)",
                    ),
                ),
                (
                    "guard_build",
                    PValue::str(format!(
                        "TEKMERION_CAP_LEDGER={root_str}/.bench/xcii678/sessions.jsonl tools/cap.sh --timeout 1800 8G -- cargo build --locked --offline --release --bin guard"
                    )),
                ),
                ("emitters", emitters),
                (
                    "frozen_json_command",
                    PValue::str(format!(
                        "TEKMERION_CAP_LEDGER={root_str}/.bench/xcii678/sessions.jsonl tools/cap.sh --timeout 300 8G -- python3 tools/freeze_sealed_engine.py --out research/sealed/reserve2/frozen.json"
                    )),
                ),
            ]),
        ),
        (
            "reserve_spend".into(),
            PValue::obj(vec![
                ("planned_spent_ids", selected_ids.clone()),
                ("planned_active_size", PValue::int(33)),
                (
                    "archive",
                    PValue::str("research/axis-a/sealed-reserve-v2.json"),
                ),
                (
                    "archive_ots",
                    PValue::str("research/axis-a/sealed-reserve-v2.json.ots"),
                ),
                (
                    "spent_record",
                    PValue::str("research/axis-a/sealed-reserve-spent.json"),
                ),
                (
                    "run_label",
                    PValue::str("reserve2 (xcii679 / T11.109.1)"),
                ),
                (
                    "applied_after_preregistration_fixed_and_anchored",
                    PValue::Bool(true),
                ),
                ("applied_before_preflight", PValue::Bool(true)),
            ]),
        ),
        (
            "record_rule".into(),
            PValue::obj(vec![
                (
                    "preregistration_bytes_fixed_before_preflight",
                    PValue::Bool(true),
                ),
                (
                    "preregistration_hashed_and_ots_anchored_before_preflight",
                    PValue::Bool(true),
                ),
                (
                    "spend_applied_after_preregistration_anchor_before_preflight",
                    PValue::Bool(true),
                ),
                ("receipt_written_after_run", PValue::Bool(true)),
            ]),
        ),
    ]);
    Ok(document)
}

fn pv_truthy(value: Option<&PValue>) -> bool {
    match value {
        None | Some(PValue::Null) => false,
        Some(PValue::Bool(b)) => *b,
        Some(PValue::Int(n)) => *n != 0,
        Some(PValue::UInt(n)) => *n != 0,
        Some(PValue::Float(f)) => *f != 0.0,
        Some(PValue::Str(s)) => !s.is_empty(),
        Some(PValue::Arr(items)) => !items.is_empty(),
        Some(PValue::Obj(map)) => !map.is_empty(),
    }
}

fn frozen_engine_map(frozen: &PValue) -> Result<(BTreeMap<String, PValue>, PValue), String> {
    let rows = frozen
        .get("engine_binaries")
        .and_then(PValue::as_arr)
        .unwrap_or(&[]);
    let mut map: BTreeMap<String, PValue> = BTreeMap::new();
    for row in rows {
        if !matches!(row, PValue::Obj(_)) {
            continue;
        }
        let Some(name) = row.get_str("name").filter(|s| !s.is_empty()) else {
            continue;
        };
        map.insert(
            name.to_string(),
            PValue::obj(vec![
                ("path", row.get("path").cloned().unwrap_or(PValue::Null)),
                ("sha256", row.get("sha256").cloned().unwrap_or(PValue::Null)),
                (
                    "profile",
                    row.get("profile").cloned().unwrap_or(PValue::Null),
                ),
            ]),
        );
    }
    let pv = PValue::Obj(map.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    Ok((map, pv))
}

// ---------------------------------------------------------------------------
// reserve3/build_preregistration.py
// ---------------------------------------------------------------------------

pub const RESERVE3_WITNESS: &str = "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT";
pub const RESERVE3_TASK_CONST: &str = "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT";

pub fn reserve3_build_preregistration_doc(root: &Path) -> Result<PValue, String> {
    let here = root.join("research/sealed/reserve3");
    let root_str = root.to_string_lossy();
    let task = RESERVE3_TASK_CONST;
    let targets = read_json_pv(&here.join("targets.json"))?;
    let _queries = read_json_pv(&here.join("queries.json"))?;
    let guard = read_json_pv(&here.join("guard-manifest.json"))?;
    let manifests = read_json_pv(&here.join("harness-manifest-jail.json"))?;
    let frozen = read_json_pv(&here.join("frozen.json"))?;
    let attestation = read_json_pv(&here.join("freeze-attestation.json"))?;
    let image_manifest_path = root.join("research/sealed/sealed-clean/manifest.arm.json");
    let image_meta = root.join("research/sealed/sealed-clean/meta.arm.ml");
    let allowlist_path = root.join("research/sealed/sealed-clean/allowlist.json");
    let v4_registry = root.join("research/sealed/reserve-populations-v4.json");
    let v4_eligibility = root.join("research/sealed/reserve-populations-v4-eligibility.json");
    let v4_contracts = root.join("research/axis-a/reserve-target-contracts-v4.json");
    let v4_witness_snapshot = root.join("research/sealed/reserve-populations-v4-witnesses.json");
    let witness_table = root.join("research/axis-a/reserve-shape-witnesses.json");
    let reserve_path = root.join("research/axis-a/sealed-reserve.json");
    let spent_path = root.join("research/axis-a/sealed-reserve-spent.json");
    let problems_path = root.join(".bench/problems.json");
    let source_digests = load_source_digests(&here)?;
    let image = read_json_pv(&image_manifest_path)?;
    let reserve = read_json_pv(&reserve_path)?;
    let spent = read_json_pv(&spent_path)?;
    let eligibility = read_json_pv(&v4_eligibility)?;

    let first_task = targets
        .get("targets")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.first())
        .and_then(|row| row.get_str("task"));
    if first_task != Some(task) {
        return Err("reserve3: targets.json does not name the single target".to_string());
    }
    let sealed_ids = guard.get("sealed_ids").and_then(PValue::as_arr);
    let sealed_ok = sealed_ids
        .map(|rows| rows.len() == 1 && rows[0].as_str() == Some(task))
        .unwrap_or(false);
    if !sealed_ok {
        return Err("reserve3: guard manifest sealed_ids disagree".to_string());
    }
    let manifest_tasks: Vec<Option<&str>> = manifests
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|rows| rows.iter().map(|r| r.get_str("task")).collect())
        .unwrap_or_default();
    if manifest_tasks != vec![Some(task)] {
        return Err("reserve3: jail manifest tasks disagree".to_string());
    }
    let freeze_commit = guard
        .get_str("freeze_commit")
        .ok_or_else(|| "reserve3: guard manifest lacks freeze_commit".to_string())?
        .to_string();
    if attestation.get_str("freeze_commit") != Some(freeze_commit.as_str()) {
        return Err("reserve3: attestation freeze_commit disagrees".to_string());
    }
    if attestation.get_str("source_commit") != Some(freeze_commit.as_str()) {
        return Err("reserve3: attestation source_commit disagrees".to_string());
    }
    if attestation.get_str("freeze_tag") != guard.get_str("freeze_tag") {
        return Err("reserve3: attestation freeze_tag disagrees".to_string());
    }
    let target = targets
        .get("targets")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.first())
        .ok_or_else(|| "reserve3: targets.json has no targets".to_string())?;
    let helper_files: Vec<PValue> = image
        .get("image_files")
        .and_then(PValue::as_arr)
        .map(|rows| {
            rows.iter()
                .filter(|row| {
                    row.get_str("path")
                        .map(|p| p.starts_with("lib/"))
                        .unwrap_or(false)
                })
                .map(|row| {
                    PValue::obj(vec![
                        ("path", row.get("path").cloned().unwrap_or(PValue::Null)),
                        ("sha256", row.get("sha256").cloned().unwrap_or(PValue::Null)),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let (frozen_map, frozen_engines_pv) = frozen_engine_map(&frozen)?;
    let v4_row = eligibility
        .get("rows")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.iter().find(|row| row.get_str("task") == Some(task)))
        .ok_or_else(|| "reserve3: target missing from v4 eligibility".to_string())?;
    let preflight_command = format!(
        "TEKMERION_CAP_LEDGER={root_str}/.bench/t1111715/sessions.jsonl tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py --preregistration research/sealed/reserve3/preregistration.json --manifest research/sealed/reserve3/harness-manifest-jail.json --guards research/sealed/reserve3/guard-manifest.json --freeze research/sealed/reserve3/frozen.json --receipts-at {freeze_commit} --stamp research/sealed/reserve3/preflight-stamp.json --spent-manifest research/axis-a/sealed-reserve-spent.json"
    );
    let emission_command = format!(
        "mkdir -p .bench/t1111715/emission && TEKMERION_CAP_LEDGER={root_str}/.bench/t1111715/sessions.jsonl TEKMERION_JAIL_SEALED_MANIFEST={root_str}/research/sealed/reserve3/guard-manifest.json TEKMERION_JAIL_FREEZE_ATTESTATION={root_str}/research/sealed/reserve3/freeze-attestation.json tools/cap.sh --timeout 900 16G -- tools/sealed_jail.sh {task} arm .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o research/sealed/reserve3/queries/{task}.txt .bench/t1111715/emission/answer.txt .bench/t1111715/emission"
    );
    let cold_capture_command = format!(
        "TEKMERION_CAP_LEDGER={root_str}/.bench/t1111715/sessions.jsonl tools/cap.sh --timeout 1200 16G -- python3 tools/sealed_clean_capture.py --mode cold --task {task} --arch arm --statement research/sealed/reserve3/queries/{task}.txt --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --answer .bench/t1111715/emission/answer.txt --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/sealed/reserve3/harness-manifest-jail.json --workdir .bench/t1111715/cold --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --cap 16G --timeout 900"
    );
    let attestation_sha = sha256_str(&here.join("freeze-attestation.json"))?;
    let emitters = emitters_simple(&attestation)?;
    let spent_count = spent
        .get("spent")
        .and_then(PValue::as_obj)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    let document = PValue::Obj(vec![
        ("schema".into(), PValue::str("tekmerion-sealed-reserve3-preregistration/v1")),
        ("generated_for".into(), PValue::str("T11.117.15 (XCII.728) first cold protected single-target reserve spend")),
        ("generated_by".into(), PValue::str("research/sealed/reserve3/build_preregistration.py")),
        ("status".into(), PValue::str("preregistered-before-spend-and-preflight")),
        ("harness_repo_root".into(), PValue::str(root.to_string_lossy())),
        ("selected_task_ids".into(), PValue::Arr(vec![PValue::str(task)])),
        ("selected_count".into(), PValue::int(1)),
        ("max_targets".into(), PValue::int(1)),
        ("claim_class".into(), PValue::str("templated")),
        ("claim_class_detail".into(), PValue::str("templated, not discovered: the constructor route is the templated forward-Montgomery route witnessed on private routines; no algorithmic discovery claim is made and no coverage claim is made unless admitted.")),
        ("modulus".into(), PValue::obj(vec![
            ("symbol", PValue::str("p_384")),
            ("real_public_modulus", PValue::Bool(true)),
            ("like_modulus", PValue::Bool(false)),
            ("note", PValue::str("real public NIST P-384 modulus p_384; no '-like' surrogate")),
        ])),
        ("generator_exposure".into(), PValue::obj(vec![
            ("statement", PValue::str("The generator/constructor was written without reading or disassembling the upstream tomont_p384 source or objects; it uses the private tomont development-corpus routines (arm.bignum_tomont_real_p384 and the private tomont family) of the same public query shape. The upstream proof tree was never read, listed or hashed; the public object bytes are hashed only for manifest integrity, as in the existing reserve protocols.")),
            ("read_upstream_source", PValue::Bool(false)),
            ("disassembled_upstream_object", PValue::Bool(false)),
            ("private_routines", PValue::Arr(vec![
                PValue::str(RESERVE3_WITNESS),
                PValue::str("arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT"),
                PValue::str("x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT"),
            ])),
            ("independently_constructed", PValue::Bool(false)),
        ])),
        ("execution_mode".into(), PValue::obj(vec![
            ("mode", PValue::str("cold")),
            ("capture_mode", PValue::str("cold")),
            ("fork_server_used", PValue::Bool(false)),
            ("preloaded_mont_help", PValue::Bool(false)),
            ("extra_modules", PValue::Arr(Vec::new())),
            ("one_heavy_process_at_a_time", PValue::Bool(true)),
            ("memory_cap", PValue::str("16G")),
        ])),
        ("targets".into(), PValue::Arr(vec![PValue::obj(vec![
            ("task", PValue::str(task)),
            ("arch", target.get("arch").cloned().unwrap_or(PValue::Null)),
            ("op", target.get("op").cloned().unwrap_or(PValue::Null)),
            ("family", target.get("family").cloned().unwrap_or(PValue::Null)),
            ("query_shape_class", target.get("query_shape_class").cloned().unwrap_or(PValue::Null)),
            ("object", target.get("object").cloned().unwrap_or(PValue::Null)),
            ("object_sha256", target.get("object_sha256").cloned().unwrap_or(PValue::Null)),
            ("query", target.get("query").cloned().unwrap_or(PValue::Null)),
            ("query_sha256", target.get("query_sha256").cloned().unwrap_or(PValue::Null)),
            ("modulus_symbol", PValue::str("p_384")),
            ("real_public_modulus", PValue::Bool(true)),
            ("like_modulus", PValue::Bool(false)),
        ])])),
        ("population_status".into(), PValue::obj(vec![
            ("v4_registry_assigned_population", PValue::str("B")),
            ("v4_registry_not_migrated", PValue::Bool(true)),
            ("v4_eligibility_report_v4_eligible", PValue::Bool(pv_truthy(v4_row.get("v4_eligible")))),
            ("v4_matching_witnesses", v4_row.get("v4_matching_witnesses").cloned().unwrap_or_else(|| PValue::Arr(Vec::new()))),
            ("protocol_basis", PValue::str("T11.117.15 single-target preregistered cold protected spend under decision 0004's separate preregistration path; the frozen v4 assignment snapshot is not edited or silently migrated.")),
        ])),
        ("attempt_budget".into(), PValue::obj(vec![
            ("max_attempts", PValue::int(1)),
            ("spent_targets_planned", PValue::Arr(vec![PValue::str(task)])),
            ("one_target_only", PValue::Bool(true)),
            ("stopping_rule", PValue::str("Exactly one emission attempt with the frozen engine inside the sealed jail; only if an answer is emitted, exactly one cold kernel replay of that same target under the sealed-clean image. No retry, no second target, no modified target-specific constructor; any refusal, residual, crash or cap is the recorded result and stops.")),
        ])),
        ("no_target_specific_constructor_modification".into(), PValue::obj(vec![
            ("allowed", PValue::Bool(false)),
            ("statement", PValue::str("No target-specific constructor modification is allowed before, during or after this single attempt; the frozen engine bytes are pinned below and a failure is recorded, never retried with an edit.")),
        ])),
        ("exact_commands".into(), PValue::obj(vec![
            ("preflight", PValue::str(preflight_command)),
            ("emission", PValue::str(emission_command)),
            ("cold_capture", PValue::str(cold_capture_command)),
            ("adjudication", PValue::str("internal to tools/sealed_clean_capture.py --mode cold using target/release/adjudicate with the transcript, answer and object digests")),
        ])),
        ("preflight_expectations".into(), PValue::obj(vec![
            ("preflight_gates_expected_ok", PValue::Arr(["blindness", "freeze_identity", "jail_selftest", "digest_pins", "reserve"].iter().map(|s| PValue::str(*s)).collect())),
            ("blindness_relaxations_required", PValue::obj(vec![
                ("op_relaxation", PValue::Arr(vec![PValue::str("tomont")])),
                ("task_id_relaxation_kind", PValue::str("publicly-enumerated-reserve")),
                ("task_ids", PValue::Arr(vec![PValue::str(task)])),
            ])),
            ("freeze_commit_is_immutable_sha", PValue::str(freeze_commit.clone())),
            ("selected_count", PValue::int(1)),
            ("active_reserve_before_spend_size", reserve.get("size").cloned().unwrap_or(PValue::Null)),
            ("active_reserve_after_spend_size", PValue::int(32)),
            ("spent_count_after_spend", PValue::int(spent_count + 1)),
            ("active_reserve_disjoint_from_selected_after_spend", PValue::Bool(true)),
            ("leaks_expected", PValue::int(0)),
        ])),
        ("relaxations".into(), PValue::Arr(vec![
            PValue::obj(vec![
                ("kind", PValue::str("public-reserve-enumeration-op-relaxation")),
                ("ops", PValue::Arr(vec![PValue::str("tomont")])),
                ("reason", PValue::str("The selected op token 'tomont' is already named in research/receipts/** because the reserve is publicly enumerated by design. No blindness claim is made.")),
            ]),
            PValue::obj(vec![
                ("kind", PValue::str("publicly-enumerated-reserve")),
                ("reason", PValue::str("The protected reserve ids are publicly enumerated in research/receipts/xcii599-reserve.md and research/axis-a/sealed-reserve.json, so the single selected task id is already named under research/receipts/**. This relaxation covers exactly that preregistered id. This is a protected, development-excluded reserve run, NOT a blind/independent-synthesis claim.")),
                ("tasks", PValue::Arr(vec![PValue::str(task)])),
            ]),
        ])),
        ("blindness_check".into(), PValue::obj(vec![
            ("corpus", PValue::str(format!("git:{freeze_commit}:research/receipts"))),
            ("finding", PValue::str("Not blind. The reserve is publicly enumerated in research/axis-a/sealed-reserve.json and research/receipts/, which name the selected id and the op token 'tomont'.")),
            ("needles", PValue::str("the single selected task id and the op token 'tomont'")),
            ("selected_ops_named", PValue::Arr(vec![PValue::str("tomont")])),
            ("selected_task_ids_named", PValue::Arr(vec![PValue::str(task)])),
            ("selected_task_ids_relaxed", PValue::Arr(vec![PValue::str(task)])),
            ("selected_task_ids_unrelaxed", PValue::Arr(Vec::new())),
        ])),
        ("reserve".into(), PValue::obj(vec![
            ("active_path", PValue::str("research/axis-a/sealed-reserve.json")),
            ("active_file_sha256", PValue::str(sha256_str(&reserve_path)?)),
            ("active_size", reserve.get("size").cloned().unwrap_or(PValue::Null)),
            ("active_task_list_sha256", reserve.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("schema", reserve.get("schema").cloned().unwrap_or(PValue::Null)),
            ("seed", reserve.get("seed").cloned().unwrap_or(PValue::Null)),
            ("seed_sha256", reserve.get("seed_sha256").cloned().unwrap_or(PValue::Null)),
            ("pre_spend_spent_count", PValue::int(spent_count)),
        ])),
        ("reserve_spend".into(), PValue::obj(vec![
            ("planned_spent_ids", PValue::Arr(vec![PValue::str(task)])),
            ("planned_active_size", PValue::int(32)),
            ("archive", PValue::str("research/axis-a/sealed-reserve-v3.json")),
            ("archive_ots", PValue::str("research/axis-a/sealed-reserve-v3.json.ots")),
            ("spent_record", PValue::str("research/axis-a/sealed-reserve-spent.json")),
            ("run_label", PValue::str("reserve3 (T11.117.15 / XCII.728)")),
            ("applied_after_preregistration_fixed_and_anchored", PValue::Bool(true)),
            ("applied_before_preflight", PValue::Bool(true)),
        ])),
        ("digests".into(), PValue::obj(vec![
            ("targets_sha256", PValue::str(sha256_str(&here.join("targets.json"))?)),
            ("queries_sha256", PValue::str(sha256_str(&here.join("queries.json"))?)),
            ("problems_sha256", PValue::str(sha256_str(&problems_path)?)),
            ("harness_manifest_sha256", PValue::str(sha256_str(&here.join("harness-manifest.json"))?)),
            ("harness_manifest_jail_sha256", PValue::str(sha256_str(&here.join("harness-manifest-jail.json"))?)),
            ("guard_manifest_sha256", PValue::str(sha256_str(&here.join("guard-manifest.json"))?)),
            ("frozen_json_sha256", PValue::str(sha256_str(&here.join("frozen.json"))?)),
            ("freeze_attestation_sha256", PValue::str(attestation_sha.clone())),
            ("v4_registry_sha256", PValue::str(sha256_str(&v4_registry)?)),
            ("v4_eligibility_sha256", PValue::str(sha256_str(&v4_eligibility)?)),
            ("v4_target_contracts_sha256", PValue::str(sha256_str(&v4_contracts)?)),
            ("v4_witness_snapshot_sha256", PValue::str(sha256_str(&v4_witness_snapshot)?)),
            ("witness_table_sha256", PValue::str(sha256_str(&witness_table)?)),
            ("active_reserve_file_sha256_at_preregistration", PValue::str(sha256_str(&reserve_path)?)),
            ("active_reserve_task_list_sha256_at_preregistration", reserve.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("active_reserve_size_at_preregistration", reserve.get("size").cloned().unwrap_or(PValue::Null)),
            ("spent_record_sha256_at_preregistration", PValue::str(sha256_str(&spent_path)?)),
        ])),
        ("freeze_identity".into(), PValue::obj(vec![
            ("kind", PValue::str("commit-sha")),
            ("commit", PValue::str(freeze_commit.clone())),
            ("freeze_tag", PValue::str(freeze_commit.clone())),
            ("attestation", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve3/freeze-attestation.json")),
                ("sha256", PValue::str(attestation_sha.clone())),
                ("tools_tree_digest", attestation.get("tools_tree_digest").cloned().unwrap_or(PValue::Null)),
                ("emitters", emitters),
            ])),
        ])),
        ("frozen_engine".into(), PValue::obj(vec![
            ("frozen_json_path", PValue::str("research/sealed/reserve3/frozen.json")),
            ("frozen_json_sha256", PValue::str(sha256_str(&here.join("frozen.json"))?)),
            ("engine_binaries", frozen_engines_pv),
            ("guard_binary", PValue::obj(vec![
                ("path", PValue::str("target/release/guard")),
                ("sha256", PValue::str(sha256_str(&root.join("target/release/guard"))?)),
            ])),
            ("adjudicator_binary", PValue::obj(vec![
                ("path", PValue::str("target/release/adjudicate")),
                ("sha256", PValue::str(sha256_str(&root.join("target/release/adjudicate"))?)),
            ])),
        ])),
        ("sealed_clean_image".into(), PValue::obj(vec![
            ("arch", PValue::str("arm")),
            ("image_dir", PValue::str(".bench/sealed-clean/arm/image")),
            ("manifest_path", PValue::str("research/sealed/sealed-clean/manifest.arm.json")),
            ("manifest_sha256", PValue::str(sha256_str(&image_manifest_path)?)),
            ("freeze_digest", image.get("freeze_digest").cloned().unwrap_or(PValue::Null)),
            ("meta_path", PValue::str("research/sealed/sealed-clean/meta.arm.ml")),
            ("meta_sha256", PValue::str(sha256_str(&image_meta)?)),
            ("allowlist_path", PValue::str("research/sealed/sealed-clean/allowlist.json")),
            ("allowlist_sha256", PValue::str(sha256_str(&allowlist_path)?)),
            ("helper_library_files", PValue::Arr(helper_files)),
            ("cold_loader_source", source_field(&source_digests, "cold_loader_source")?),
            ("capture_driver", source_field(&source_digests, "capture_driver")?),
            ("verdict_producer", source_field(&source_digests, "verdict_producer")?),
            ("library_trust_guard", source_field(&source_digests, "library_trust_guard")?),
            ("jail_wrapper", source_field(&source_digests, "jail_wrapper")?),
        ])),
        ("v4_artifacts".into(), PValue::obj(vec![
            ("registry", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve-populations-v4.json")),
                ("sha256", PValue::str(sha256_str(&v4_registry)?)),
            ])),
            ("eligibility", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve-populations-v4-eligibility.json")),
                ("sha256", PValue::str(sha256_str(&v4_eligibility)?)),
            ])),
            ("target_contracts", PValue::obj(vec![
                ("path", PValue::str("research/axis-a/reserve-target-contracts-v4.json")),
                ("sha256", PValue::str(sha256_str(&v4_contracts)?)),
            ])),
            ("witness_snapshot", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve-populations-v4-witnesses.json")),
                ("sha256", PValue::str(sha256_str(&v4_witness_snapshot)?)),
            ])),
            ("witness_table", PValue::obj(vec![
                ("path", PValue::str("research/axis-a/reserve-shape-witnesses.json")),
                ("sha256", PValue::str(sha256_str(&witness_table)?)),
            ])),
        ])),
        ("outcome_policy".into(), PValue::obj(vec![
            ("outcomes", PValue::Arr(["accepted", "refused", "residual", "exhausted"].iter().map(|s| PValue::str(*s)).collect())),
            ("closed", PValue::str("closed only when the cold kernel replay yields a CheckedVerdict (status=checked, hyp=0, frees=0, axiom_mask=1,2,3) accepted by the independent adjudicator; then the existing sanctioned record path (admission/ledger) may be followed only if every gate passed.")),
            ("otherwise", PValue::str("record the actual verdict/residual/outcome, attempt count 1, fingerprints and commands honestly in the spent ledger/receipt; no coverage claim.")),
            ("attempt_count_must_be_recorded", PValue::Bool(true)),
        ])),
        ("record_rule".into(), PValue::obj(vec![
            ("preregistration_bytes_fixed_before_preflight", PValue::Bool(true)),
            ("preregistration_hashed_and_ots_anchored_before_preflight", PValue::Bool(true)),
            ("spend_applied_after_preregistration_anchor_before_preflight", PValue::Bool(true)),
            ("receipt_written_after_run", PValue::Bool(true)),
        ])),
    ]);
    Ok(document)
}

pub fn reserve3_build_preregistration_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write = false;
    for arg in argv {
        match arg.as_str() {
            "--write" => write = true,
            "-h" | "--help" => {
                println!("usage: build_preregistration [--write]");
                return 0;
            }
            other => {
                eprintln!("build_preregistration: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let doc = match reserve3_build_preregistration_doc(&root) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&doc);
    let here = root.join("research/sealed/reserve3");
    if write {
        let destination = here.join("preregistration.json");
        if let Err(error) = write_text(&destination, &text) {
            eprintln!("build_preregistration: {error}");
            return 1;
        }
        println!(
            "wrote {}",
            rel_to(&root, &destination).unwrap_or_else(|_| destination.display().to_string())
        );
    }
    println!("preregistration_sha256 {}", sha256::hex(text.as_bytes()));
    0
}

// ---------------------------------------------------------------------------
// reserve3/attempt2/build_preregistration.py
// ---------------------------------------------------------------------------

pub const ATTEMPT2_MEMORY_CAP: &str = "2G";

fn arr_contains_str(value: Option<&PValue>, needle: &str) -> bool {
    value
        .and_then(PValue::as_arr)
        .map(|items| items.iter().any(|item| item.as_str() == Some(needle)))
        .unwrap_or(false)
}

pub fn attempt2_build_preregistration_doc(root: &Path) -> Result<PValue, String> {
    let here = root.join("research/sealed/reserve3/attempt2");
    let reserve3 = root.join("research/sealed/reserve3");
    let root_str = root.to_string_lossy();
    let task = RESERVE3_TASK_CONST;
    let query_rel = format!("research/sealed/reserve3/attempt2/queries/{task}.txt");
    let image_manifest = root.join("research/sealed/sealed-clean/manifest.arm.json");
    let image_meta = root.join("research/sealed/sealed-clean/meta.arm.ml");
    let allowlist_path = root.join("research/sealed/sealed-clean/allowlist.json");
    let v4_registry = root.join("research/sealed/reserve-populations-v4.json");
    let v4_eligibility = root.join("research/sealed/reserve-populations-v4-eligibility.json");
    let v4_contracts = root.join("research/axis-a/reserve-target-contracts-v4.json");
    let v4_witness_snapshot = root.join("research/sealed/reserve-populations-v4-witnesses.json");
    let witness_table = root.join("research/axis-a/reserve-shape-witnesses.json");
    let reserve_path = root.join("research/axis-a/sealed-reserve.json");
    let spent_path = root.join("research/axis-a/sealed-reserve-spent.json");
    let frozen_path = root.join("research/sealed/frozen.json");
    let old_frozen = reserve3.join("frozen.json");
    let void_path = reserve3.join("void-attempt1.json");
    let void_ots = reserve3.join("void-attempt1.json.ots");
    let old_prereg = reserve3.join("preregistration.json");
    let old_prereg_ots = reserve3.join("preregistration.json.ots");
    let old_result = reserve3.join("run-result.json");
    let problems_path = root.join(".bench/problems.json");
    let source_digests = load_source_digests(&here)?;

    let targets = read_json_pv(&here.join("targets.json"))?;
    let guard = read_json_pv(&here.join("guard-manifest.json"))?;
    let manifests = read_json_pv(&here.join("harness-manifest-jail.json"))?;
    let frozen = read_json_pv(&frozen_path)?;
    let attestation = read_json_pv(&here.join("freeze-attestation.json"))?;
    let image = read_json_pv(&image_manifest)?;
    let reserve = read_json_pv(&reserve_path)?;
    let spent = read_json_pv(&spent_path)?;
    let eligibility = read_json_pv(&v4_eligibility)?;
    let void = read_json_pv(&void_path)?;

    let first_task = targets
        .get("targets")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.first())
        .and_then(|row| row.get_str("task"));
    if first_task != Some(task) {
        return Err("reserve3 attempt2: targets.json does not name the single target".to_string());
    }
    let sealed_ids = guard.get("sealed_ids").and_then(PValue::as_arr);
    let sealed_ok = sealed_ids
        .map(|rows| rows.len() == 1 && rows[0].as_str() == Some(task))
        .unwrap_or(false);
    if !sealed_ok {
        return Err("reserve3 attempt2: guard manifest sealed_ids disagree".to_string());
    }
    let manifest_tasks: Vec<Option<&str>> = manifests
        .get("tasks")
        .and_then(PValue::as_arr)
        .map(|rows| rows.iter().map(|r| r.get_str("task")).collect())
        .unwrap_or_default();
    if manifest_tasks != vec![Some(task)] {
        return Err("reserve3 attempt2: jail manifest tasks disagree".to_string());
    }
    let freeze_commit = guard
        .get_str("freeze_commit")
        .ok_or_else(|| "reserve3 attempt2: guard manifest lacks freeze_commit".to_string())?
        .to_string();
    if attestation.get_str("freeze_commit") != Some(freeze_commit.as_str()) {
        return Err("reserve3 attempt2: attestation freeze_commit disagrees".to_string());
    }
    if attestation.get_str("source_commit") != Some(freeze_commit.as_str()) {
        return Err("reserve3 attempt2: attestation source_commit disagrees".to_string());
    }
    if attestation.get_str("freeze_tag") != guard.get_str("freeze_tag") {
        return Err("reserve3 attempt2: attestation freeze_tag disagrees".to_string());
    }
    if sha256_str(&frozen_path)? == sha256_str(&old_frozen)? {
        return Err("reserve3 attempt2: frozen.json is still the old attempt-1 freeze".to_string());
    }
    let (frozen_map, frozen_engines_pv) = frozen_engine_map(&frozen)?;
    let att_emit = attestation
        .get("emitters")
        .and_then(|e| e.get("arm"))
        .and_then(|v| v.get_str("sha256"));
    let att_emit_x86 = attestation
        .get("emitters")
        .and_then(|e| e.get("x86"))
        .and_then(|v| v.get_str("sha256"));
    if frozen_map.get("emit").and_then(|v| v.get_str("sha256")) != att_emit {
        return Err("reserve3 attempt2: arm emitter disagrees with frozen.json".to_string());
    }
    if frozen_map.get("emit_x86").and_then(|v| v.get_str("sha256")) != att_emit_x86 {
        return Err("reserve3 attempt2: x86 emitter disagrees with frozen.json".to_string());
    }
    for name in ["emit", "emit_x86"] {
        let engine = frozen_map
            .get(name)
            .ok_or_else(|| format!("reserve3 attempt2: frozen engine {name} missing"))?;
        let rel_path = engine.get_str("path").unwrap_or("");
        let path = root.join(rel_path);
        let expected = engine.get_str("sha256").unwrap_or("");
        if !path.is_file() || sha256_str(&path)? != expected {
            return Err(format!(
                "reserve3 attempt2: live {name} disagrees with frozen.json"
            ));
        }
    }
    let target = targets
        .get("targets")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.first())
        .ok_or_else(|| "reserve3 attempt2: targets.json has no targets".to_string())?;
    let helper_files: Vec<PValue> = image
        .get("image_files")
        .and_then(PValue::as_arr)
        .map(|rows| {
            rows.iter()
                .filter(|row| {
                    row.get_str("path")
                        .map(|p| p.starts_with("lib/"))
                        .unwrap_or(false)
                })
                .map(|row| {
                    PValue::obj(vec![
                        ("path", row.get("path").cloned().unwrap_or(PValue::Null)),
                        ("sha256", row.get("sha256").cloned().unwrap_or(PValue::Null)),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let v4_row = eligibility
        .get("rows")
        .and_then(PValue::as_arr)
        .and_then(|rows| rows.iter().find(|row| row.get_str("task") == Some(task)))
        .ok_or_else(|| "reserve3 attempt2: target missing from v4 eligibility".to_string())?;
    if void.get_str("target") != Some(task) || void.get_str("status") != Some("voided") {
        return Err("reserve3 attempt2: void record is not the attempt-1 void".to_string());
    }
    if !arr_contains_str(reserve.get("tasks"), task) || reserve.get_i64("size") != Some(33) {
        return Err(
            "reserve3 attempt2: target is not back in the 33-id active reserve".to_string(),
        );
    }
    let spent_map = spent.get("spent").and_then(PValue::as_obj);
    let spent_has_task = spent_map
        .map(|m| m.iter().any(|(k, _)| k == task))
        .unwrap_or(false);
    let spent_len = spent_map.map(|m| m.len()).unwrap_or(0);
    if spent_has_task || spent_len != 7 {
        return Err("reserve3 attempt2: spent record is not the post-void 7-id state".to_string());
    }
    let cap_ledger = format!("{root_str}/.bench/t1111185/sessions.jsonl");
    let preflight_command = format!(
        "TEKMERION_CAP_LEDGER={cap_ledger} tools/cap.sh --timeout 600 {cap} -- python3 tools/sealed_preflight.py --preregistration research/sealed/reserve3/attempt2/preregistration.json --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json --guards research/sealed/reserve3/attempt2/guard-manifest.json --freeze research/sealed/frozen.json --receipts-at {freeze_commit} --cap {cap} --stamp research/sealed/reserve3/attempt2/preflight-stamp.json --spent-manifest research/axis-a/sealed-reserve-spent.json",
        cap = ATTEMPT2_MEMORY_CAP
    );
    let emission_command = format!(
        "mkdir -p .bench/t1111185/emission && TEKMERION_CAP_LEDGER={cap_ledger} TEKMERION_JAIL_SEALED_MANIFEST={root_str}/research/sealed/reserve3/attempt2/guard-manifest.json TEKMERION_JAIL_FREEZE_ATTESTATION={root_str}/research/sealed/reserve3/attempt2/freeze-attestation.json tools/cap.sh --timeout 900 {cap} -- tools/sealed_jail.sh {task} arm .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o {query_rel} .bench/t1111185/emission/answer.txt .bench/t1111185/emission",
        cap = ATTEMPT2_MEMORY_CAP
    );
    let cold_capture_command = format!(
        "TEKMERION_CAP_LEDGER={cap_ledger} tools/cap.sh --timeout 1200 {cap} -- python3 tools/sealed_clean_capture.py --mode cold --task {task} --arch arm --statement {query_rel} --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --answer .bench/t1111185/emission/answer.txt --image-dir .bench/sealed-clean/arm/image --sealed-manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json --workdir .bench/t1111185/cold --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC --adjudicator target/release/adjudicate --cap {cap} --timeout 900",
        cap = ATTEMPT2_MEMORY_CAP
    );
    let void_reason = void.get("reason").cloned().unwrap_or(PValue::Null);
    let void_info = PValue::obj(vec![
        (
            "path",
            PValue::str("research/sealed/reserve3/void-attempt1.json"),
        ),
        ("sha256", PValue::str(sha256_str(&void_path)?)),
        (
            "ots_path",
            PValue::str("research/sealed/reserve3/void-attempt1.json.ots"),
        ),
        ("ots_sha256", PValue::str(sha256_str(&void_ots)?)),
    ]);
    let attestation_sha = sha256_str(&here.join("freeze-attestation.json"))?;
    let emitters = emitters_simple(&attestation)?;
    let spent_count = spent_len as i64;
    let document = PValue::Obj(vec![
        ("schema".into(), PValue::str("tekmerion-sealed-reserve3-attempt2-preregistration/v1")),
        ("generated_for".into(), PValue::str("T11.118.5 (XCII.750) second attempt; first refused at routing before the kernel")),
        ("generated_by".into(), PValue::str("research/sealed/reserve3/attempt2/build_preregistration.py")),
        ("status".into(), PValue::str("preregistered-before-spend-and-preflight")),
        ("statement".into(), PValue::str("second attempt; first refused at routing before the kernel")),
        ("attempt_number".into(), PValue::int(2)),
        ("attempt".into(), PValue::obj(vec![
            ("attempt_number", PValue::int(2)),
            ("previous_attempt", PValue::int(1)),
            ("previous_attempt_status", PValue::str("voided")),
            ("previous_attempt_refused_before_kernel", PValue::Bool(true)),
            ("previous_attempt_refusal_stage", PValue::str("op_of/CLI routing")),
            ("why_attempt_1_was_voided", void_reason),
            ("void_record", void_info.clone()),
            ("attempt_budget", PValue::int(1)),
            ("stopping_rule", PValue::str("Exactly one emission attempt of the single returned target with the current frozen engine inside the sealed jail; only if an answer is emitted, exactly one cold kernel replay of that same target under the sealed-clean image. No retry, no second target, no modified target-specific constructor or routing after seeing the result; any refusal, residual, crash or cap is the recorded result and stops. This is the second attempt; the first was refused at routing before the kernel.")),
        ])),
        ("void_record".into(), void_info),
        ("harness_repo_root".into(), PValue::str(root.to_string_lossy())),
        ("selected_task_ids".into(), PValue::Arr(vec![PValue::str(task)])),
        ("selected_count".into(), PValue::int(1)),
        ("max_targets".into(), PValue::int(1)),
        ("one_target_only".into(), PValue::Bool(true)),
        ("claim_class".into(), PValue::str("templated")),
        ("claim_class_detail".into(), PValue::str("templated, not discovered: the constructor route is the templated forward-Montgomery route witnessed on private routines; no algorithmic discovery claim is made and no coverage or admission claim is made unless the sanctioned protocol applies.")),
        ("modulus".into(), PValue::obj(vec![
            ("symbol", PValue::str("p_384")),
            ("real_public_modulus", PValue::Bool(true)),
            ("like_modulus", PValue::Bool(false)),
            ("note", PValue::str("real public NIST P-384 modulus p_384; no '-like' surrogate")),
        ])),
        ("generator_exposure".into(), PValue::obj(vec![
            ("statement", PValue::str("The generator/constructor was written without reading or disassembling the upstream tomont_p384 source or objects; it uses the private tomont development-corpus routines (arm.bignum_tomont_real_p384 and the private tomont family) of the same public query shape. The upstream proof tree was never read, listed or hashed; the public object bytes are hashed only for manifest integrity, as in the existing reserve protocols. Attempt 1 computed only the public object SHA-256 before refusing at routing; the object was not decoded, disassembled or copied and no answer or kernel state was produced.")),
            ("read_upstream_source", PValue::Bool(false)),
            ("disassembled_upstream_object", PValue::Bool(false)),
            ("private_routines", PValue::Arr(vec![
                PValue::str(RESERVE3_WITNESS),
                PValue::str("arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT"),
                PValue::str("x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT"),
            ])),
            ("independently_constructed", PValue::Bool(false)),
        ])),
        ("execution_mode".into(), PValue::obj(vec![
            ("mode", PValue::str("cold")),
            ("capture_mode", PValue::str("cold")),
            ("fork_server_used", PValue::Bool(false)),
            ("preloaded_mont_help", PValue::Bool(false)),
            ("extra_modules", PValue::Arr(Vec::new())),
            ("one_heavy_process_at_a_time", PValue::Bool(true)),
            ("memory_cap", PValue::str(ATTEMPT2_MEMORY_CAP)),
            ("memory_cap_default", PValue::str("16G")),
            ("memory_cap_justification", PValue::str("Available RAM was about 11 GiB, below the 48 GiB required by AGENTS.md 7a's 3x preflight for the 16G default (decision 0010), so a justified smaller cap is used. 2G requires 6 GiB available under the 3x rule and exceeds the measured arm p384 tomont cold-replay peak RSS (~315 MiB, XCII.727) by more than six times.")),
        ])),
        ("targets".into(), PValue::Arr(vec![PValue::obj(vec![
            ("task", PValue::str(task)),
            ("arch", target.get("arch").cloned().unwrap_or(PValue::Null)),
            ("op", target.get("op").cloned().unwrap_or(PValue::Null)),
            ("family", target.get("family").cloned().unwrap_or(PValue::Null)),
            ("query_shape_class", target.get("query_shape_class").cloned().unwrap_or(PValue::Null)),
            ("object", target.get("object").cloned().unwrap_or(PValue::Null)),
            ("object_sha256", target.get("object_sha256").cloned().unwrap_or(PValue::Null)),
            ("query", target.get("query").cloned().unwrap_or(PValue::Null)),
            ("query_sha256", target.get("query_sha256").cloned().unwrap_or(PValue::Null)),
            ("modulus_symbol", PValue::str("p_384")),
            ("real_public_modulus", PValue::Bool(true)),
            ("like_modulus", PValue::Bool(false)),
        ])])),
        ("population_status".into(), PValue::obj(vec![
            ("v4_registry_assigned_population", PValue::str("B")),
            ("v4_registry_not_migrated", PValue::Bool(true)),
            ("v4_eligibility_report_v4_eligible", PValue::Bool(pv_truthy(v4_row.get("v4_eligible")))),
            ("v4_matching_witnesses", v4_row.get("v4_matching_witnesses").cloned().unwrap_or_else(|| PValue::Arr(Vec::new()))),
            ("protocol_basis", PValue::str("T11.118.5 second-attempt single-target preregistered cold protected spend under decision 0004's separate preregistration path; the frozen v4 assignment snapshot is not edited or silently migrated.")),
        ])),
        ("attempt_budget".into(), PValue::obj(vec![
            ("max_attempts", PValue::int(1)),
            ("attempt_number", PValue::int(2)),
            ("spent_targets_planned", PValue::Arr(vec![PValue::str(task)])),
            ("one_target_only", PValue::Bool(true)),
            ("stopping_rule", PValue::str("Exactly one emission attempt with the frozen engine inside the sealed jail; only if an answer is emitted, exactly one cold kernel replay of that same target under the sealed-clean image. No retry, no second target, no modified target-specific constructor or routing; any refusal, residual, crash or cap is the recorded result and stops. Second attempt; the first was refused at routing before the kernel.")),
        ])),
        ("no_target_specific_constructor_modification".into(), PValue::obj(vec![
            ("allowed", PValue::Bool(false)),
            ("statement", PValue::str("No target-specific constructor modification is allowed before, during or after this single attempt; the frozen engine bytes are pinned below and a failure is recorded, never retried with an edit.")),
        ])),
        ("exact_commands".into(), PValue::obj(vec![
            ("preflight", PValue::str(preflight_command)),
            ("emission", PValue::str(emission_command)),
            ("cold_capture", PValue::str(cold_capture_command)),
            ("adjudication", PValue::str("internal to tools/sealed_clean_capture.py --mode cold using target/release/adjudicate with the transcript, answer and object digests")),
        ])),
        ("preflight_expectations".into(), PValue::obj(vec![
            ("preflight_gates_expected_ok", PValue::Arr(["blindness", "freeze_identity", "jail_selftest", "digest_pins", "reserve"].iter().map(|s| PValue::str(*s)).collect())),
            ("blindness_relaxations_required", PValue::obj(vec![
                ("op_relaxation", PValue::Arr(vec![PValue::str("tomont")])),
                ("task_id_relaxation_kind", PValue::str("publicly-enumerated-reserve")),
                ("task_ids", PValue::Arr(vec![PValue::str(task)])),
            ])),
            ("freeze_commit_is_immutable_sha", PValue::str(freeze_commit.clone())),
            ("selected_count", PValue::int(1)),
            ("active_reserve_before_spend_size", reserve.get("size").cloned().unwrap_or(PValue::Null)),
            ("active_reserve_after_spend_size", PValue::int(32)),
            ("spent_count_after_spend", PValue::int(spent_count + 1)),
            ("active_reserve_disjoint_from_selected_after_spend", PValue::Bool(true)),
            ("leaks_expected", PValue::int(0)),
        ])),
        ("relaxations".into(), PValue::Arr(vec![
            PValue::obj(vec![
                ("kind", PValue::str("public-reserve-enumeration-op-relaxation")),
                ("ops", PValue::Arr(vec![PValue::str("tomont")])),
                ("reason", PValue::str("The selected op token 'tomont' is already named in research/receipts/** because the reserve is publicly enumerated by design. No blindness claim is made.")),
            ]),
            PValue::obj(vec![
                ("kind", PValue::str("publicly-enumerated-reserve")),
                ("reason", PValue::str("The protected reserve ids are publicly enumerated in research/receipts/xcii599-reserve.md and research/axis-a/sealed-reserve.json, so the single selected task id is already named under research/receipts/**. This relaxation covers exactly that preregistered id. This is a protected, development-excluded reserve run, NOT a blind/independent-synthesis claim.")),
                ("tasks", PValue::Arr(vec![PValue::str(task)])),
            ]),
        ])),
        ("blindness_check".into(), PValue::obj(vec![
            ("corpus", PValue::str(format!("git:{freeze_commit}:research/receipts"))),
            ("finding", PValue::str("Not blind. The reserve is publicly enumerated in research/axis-a/sealed-reserve.json and research/receipts/, which name the selected id and the op token 'tomont'.")),
            ("needles", PValue::str("the single selected task id and the op token 'tomont'")),
            ("selected_ops_named", PValue::Arr(vec![PValue::str("tomont")])),
            ("selected_task_ids_named", PValue::Arr(vec![PValue::str(task)])),
            ("selected_task_ids_relaxed", PValue::Arr(vec![PValue::str(task)])),
            ("selected_task_ids_unrelaxed", PValue::Arr(Vec::new())),
        ])),
        ("reserve".into(), PValue::obj(vec![
            ("active_path", PValue::str("research/axis-a/sealed-reserve.json")),
            ("active_file_sha256", PValue::str(sha256_str(&reserve_path)?)),
            ("active_size", reserve.get("size").cloned().unwrap_or(PValue::Null)),
            ("active_task_list_sha256", reserve.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("schema", reserve.get("schema").cloned().unwrap_or(PValue::Null)),
            ("seed", reserve.get("seed").cloned().unwrap_or(PValue::Null)),
            ("seed_sha256", reserve.get("seed_sha256").cloned().unwrap_or(PValue::Null)),
            ("pre_spend_spent_count", PValue::int(spent_count)),
            ("attempt1_voided_target_returned", PValue::Bool(true)),
        ])),
        ("reserve_spend".into(), PValue::obj(vec![
            ("planned_spent_ids", PValue::Arr(vec![PValue::str(task)])),
            ("planned_active_size", PValue::int(32)),
            ("archive", PValue::str("research/axis-a/sealed-reserve-v5.json")),
            ("archive_ots", PValue::str("research/axis-a/sealed-reserve-v5.json.ots")),
            ("archive_sha256", PValue::str(sha256_str(&reserve_path)?)),
            ("spent_record", PValue::str("research/axis-a/sealed-reserve-spent.json")),
            ("run_label", PValue::str("reserve3 attempt 2 (T11.118.5 / XCII.750)")),
            ("attempt1_void_record", PValue::str("research/sealed/reserve3/void-attempt1.json")),
            ("applied_after_preregistration_fixed_and_anchored", PValue::Bool(true)),
            ("applied_before_preflight", PValue::Bool(true)),
        ])),
        ("digests".into(), PValue::obj(vec![
            ("targets_sha256", PValue::str(sha256_str(&here.join("targets.json"))?)),
            ("queries_sha256", PValue::str(sha256_str(&reserve3.join("queries.json"))?)),
            ("query_file_sha256", PValue::str(sha256_str(&root.join(&query_rel))?)),
            ("problems_sha256", PValue::str(sha256_str(&problems_path)?)),
            ("harness_manifest_sha256", PValue::str(sha256_str(&here.join("harness-manifest.json"))?)),
            ("harness_manifest_jail_sha256", PValue::str(sha256_str(&here.join("harness-manifest-jail.json"))?)),
            ("guard_manifest_sha256", PValue::str(sha256_str(&here.join("guard-manifest.json"))?)),
            ("frozen_json_sha256", PValue::str(sha256_str(&frozen_path)?)),
            ("freeze_attestation_sha256", PValue::str(attestation_sha.clone())),
            ("void_record_sha256", PValue::str(sha256_str(&void_path)?)),
            ("void_record_ots_sha256", PValue::str(sha256_str(&void_ots)?)),
            ("attempt1_preregistration_sha256", PValue::str(sha256_str(&old_prereg)?)),
            ("attempt1_preregistration_ots_sha256", PValue::str(sha256_str(&old_prereg_ots)?)),
            ("attempt1_run_result_sha256", PValue::str(sha256_str(&old_result)?)),
            ("v4_registry_sha256", PValue::str(sha256_str(&v4_registry)?)),
            ("v4_eligibility_sha256", PValue::str(sha256_str(&v4_eligibility)?)),
            ("v4_target_contracts_sha256", PValue::str(sha256_str(&v4_contracts)?)),
            ("v4_witness_snapshot_sha256", PValue::str(sha256_str(&v4_witness_snapshot)?)),
            ("witness_table_sha256", PValue::str(sha256_str(&witness_table)?)),
            ("active_reserve_file_sha256_at_preregistration", PValue::str(sha256_str(&reserve_path)?)),
            ("active_reserve_task_list_sha256_at_preregistration", reserve.get("sha256").cloned().unwrap_or(PValue::Null)),
            ("active_reserve_size_at_preregistration", reserve.get("size").cloned().unwrap_or(PValue::Null)),
            ("spent_record_sha256_at_preregistration", PValue::str(sha256_str(&spent_path)?)),
        ])),
        ("freeze_identity".into(), PValue::obj(vec![
            ("kind", PValue::str("commit-sha")),
            ("commit", PValue::str(freeze_commit.clone())),
            ("freeze_tag", PValue::str(freeze_commit.clone())),
            ("attestation", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve3/attempt2/freeze-attestation.json")),
                ("sha256", PValue::str(attestation_sha.clone())),
                ("tools_tree_digest", attestation.get("tools_tree_digest").cloned().unwrap_or(PValue::Null)),
                ("emitters", emitters),
            ])),
        ])),
        ("frozen_engine".into(), PValue::obj(vec![
            ("frozen_json_path", PValue::str("research/sealed/frozen.json")),
            ("frozen_json_sha256", PValue::str(sha256_str(&frozen_path)?)),
            ("engine_binaries", frozen_engines_pv),
            ("guard_binary", PValue::obj(vec![
                ("path", PValue::str("target/release/guard")),
                ("sha256", PValue::str(sha256_str(&root.join("target/release/guard"))?)),
            ])),
            ("adjudicator_binary", PValue::obj(vec![
                ("path", PValue::str("target/release/adjudicate")),
                ("sha256", PValue::str(sha256_str(&root.join("target/release/adjudicate"))?)),
            ])),
        ])),
        ("sealed_clean_image".into(), PValue::obj(vec![
            ("arch", PValue::str("arm")),
            ("image_dir", PValue::str(".bench/sealed-clean/arm/image")),
            ("manifest_path", PValue::str("research/sealed/sealed-clean/manifest.arm.json")),
            ("manifest_sha256", PValue::str(sha256_str(&image_manifest)?)),
            ("freeze_digest", image.get("freeze_digest").cloned().unwrap_or(PValue::Null)),
            ("meta_path", PValue::str("research/sealed/sealed-clean/meta.arm.ml")),
            ("meta_sha256", PValue::str(sha256_str(&image_meta)?)),
            ("allowlist_path", PValue::str("research/sealed/sealed-clean/allowlist.json")),
            ("allowlist_sha256", PValue::str(sha256_str(&allowlist_path)?)),
            ("helper_library_files", PValue::Arr(helper_files)),
            ("cold_loader_source", source_field(&source_digests, "cold_loader_source")?),
            ("capture_driver", source_field(&source_digests, "capture_driver")?),
            ("verdict_producer", source_field(&source_digests, "verdict_producer")?),
            ("library_trust_guard", source_field(&source_digests, "library_trust_guard")?),
            ("jail_wrapper", source_field(&source_digests, "jail_wrapper")?),
        ])),
        ("v4_artifacts".into(), PValue::obj(vec![
            ("registry", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve-populations-v4.json")),
                ("sha256", PValue::str(sha256_str(&v4_registry)?)),
            ])),
            ("eligibility", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve-populations-v4-eligibility.json")),
                ("sha256", PValue::str(sha256_str(&v4_eligibility)?)),
            ])),
            ("target_contracts", PValue::obj(vec![
                ("path", PValue::str("research/axis-a/reserve-target-contracts-v4.json")),
                ("sha256", PValue::str(sha256_str(&v4_contracts)?)),
            ])),
            ("witness_snapshot", PValue::obj(vec![
                ("path", PValue::str("research/sealed/reserve-populations-v4-witnesses.json")),
                ("sha256", PValue::str(sha256_str(&v4_witness_snapshot)?)),
            ])),
            ("witness_table", PValue::obj(vec![
                ("path", PValue::str("research/axis-a/reserve-shape-witnesses.json")),
                ("sha256", PValue::str(sha256_str(&witness_table)?)),
            ])),
        ])),
        ("outcome_policy".into(), PValue::obj(vec![
            ("outcomes", PValue::Arr(["accepted", "refused", "residual", "exhausted", "checked"].iter().map(|s| PValue::str(*s)).collect())),
            ("closed", PValue::str("closed only when the cold kernel replay yields a CheckedVerdict (status=checked, hyp=0, frees=0, axiom_mask=1,2,3) accepted by the independent adjudicator; no coverage or admission claim is made in T11.118.5 itself unless the sanctioned admission protocol is run separately.")),
            ("otherwise", PValue::str("record the actual verdict/residual/outcome, attempt number 2, fingerprints and commands honestly in the spent ledger/receipt; no coverage claim; state that the first attempt was refused at routing before the kernel.")),
            ("attempt_count_must_be_recorded", PValue::Bool(true)),
            ("statement", PValue::str("second attempt; first refused at routing before the kernel")),
        ])),
        ("record_rule".into(), PValue::obj(vec![
            ("preregistration_bytes_fixed_before_preflight", PValue::Bool(true)),
            ("preregistration_hashed_and_ots_anchored_before_preflight", PValue::Bool(true)),
            ("spend_applied_after_preregistration_anchor_before_preflight", PValue::Bool(true)),
            ("receipt_written_after_run", PValue::Bool(true)),
            ("attempt1_anchored_files_untouched", PValue::Bool(true)),
            ("attempt1_preregistration_sha256", PValue::str(sha256_str(&old_prereg)?)),
            ("attempt1_run_result_sha256", PValue::str(sha256_str(&old_result)?)),
        ])),
    ]);
    Ok(document)
}

pub fn attempt2_build_preregistration_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write = false;
    for arg in argv {
        match arg.as_str() {
            "--write" => write = true,
            "-h" | "--help" => {
                println!("usage: build_preregistration [--write]");
                return 0;
            }
            other => {
                eprintln!("build_preregistration: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let doc = match attempt2_build_preregistration_doc(&root) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&doc);
    let here = root.join("research/sealed/reserve3/attempt2");
    if write {
        let destination = here.join("preregistration.json");
        if let Err(error) = write_text(&destination, &text) {
            eprintln!("build_preregistration: {error}");
            return 1;
        }
        println!(
            "wrote {}",
            rel_to(&root, &destination).unwrap_or_else(|_| destination.display().to_string())
        );
    }
    println!("preregistration_sha256 {}", sha256::hex(text.as_bytes()));
    0
}

pub fn reserve2_build_preregistration_run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write = false;
    for arg in argv {
        match arg.as_str() {
            "--write" => write = true,
            "-h" | "--help" => {
                println!("usage: build_preregistration [--write]");
                return 0;
            }
            other => {
                eprintln!("build_preregistration: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let doc = match reserve2_build_preregistration_doc(&root) {
        Ok(doc) => doc,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&doc);
    let here = root.join("research/sealed/reserve2");
    if write {
        let destination = here.join("preregistration.json");
        if let Err(error) = write_text(&destination, &text) {
            eprintln!("build_preregistration: {error}");
            return 1;
        }
        println!(
            "wrote {}",
            rel_to(&root, &destination).unwrap_or_else(|_| destination.display().to_string())
        );
    }
    println!("preregistration_sha256 {}", sha256::hex(text.as_bytes()));
    0
}
