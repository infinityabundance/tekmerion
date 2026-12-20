//! `--self-test` for the native evidence-dimension port (T11.131.2b),
//! ported from `tools/evidence_dimensions.py::self_test`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::current_evidence;
use crate::tools::evidence_adjudication as adj;
use crate::tools::evidence_bound as bound;
use crate::tools::evidence_dimensions as ed;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::evidence_withholding as withholding;
use crate::tools::json::{self, Json};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("tekmerion-{prefix}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TempDir { path }
    }
    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_file(path: &Path, data: &[u8]) -> (PathBuf, String, usize) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, data).expect("write fixture");
    (
        path.to_path_buf(),
        crate::tools::sha256::hex(data),
        data.len(),
    )
}

fn write_string(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, text).expect("write fixture");
}

fn capture_stdout<F: FnOnce() -> i32>(tag: &str, f: F) -> (i32, String) {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let capture = std::env::temp_dir().join(format!(
        "tekmerion-stdout-{}-{n}-{tag}.txt",
        std::process::id()
    ));
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&capture)
        .expect("open capture file");
    let _ = std::io::stdout().flush();
    let saved = unsafe { libc::dup(1) };
    unsafe {
        libc::dup2(file.as_raw_fd(), 1);
    }
    let rc = f();
    let _ = std::io::stdout().flush();
    unsafe {
        libc::dup2(saved, 1);
        libc::close(saved);
    }
    drop(file);
    let text = fs::read_to_string(&capture).unwrap_or_default();
    let _ = fs::remove_file(&capture);
    (rc, text)
}

fn arr_int(values: &[i64]) -> Json {
    Json::Arr(values.iter().map(|v| Json::Int(*v)).collect())
}

fn component_reasons_ok(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Str(text)) if !text.is_empty())
}

pub fn self_test(ctx: &eu::EvidenceContext) -> i32 {
    let mut cases: Vec<(String, bool)> = Vec::new();
    let mut check = |name: &str, cond: bool| {
        cases.push((name.to_string(), cond));
    };

    let frozen = Json::object([
        ("schema", Json::Str("sealed-engine-freeze/v1".into())),
        ("manifest_sha256", Json::Str("1".repeat(64))),
        (
            "engine_binaries",
            Json::Arr(vec![Json::object([
                ("name", Json::Str("emit".into())),
                ("path", Json::Str("target/release/emit".into())),
                ("present", Json::Bool(true)),
                ("bytes", Json::Int(10)),
                ("sha256", Json::Str("a".repeat(64))),
                ("profile", Json::Str("release".into())),
            ])]),
        ),
        (
            "cargo_lock",
            Json::object([
                ("path", Json::Str("Cargo.lock".into())),
                ("present", Json::Bool(true)),
                ("bytes", Json::Int(1)),
                ("sha256", Json::Str("b".repeat(64))),
            ]),
        ),
        (
            "dependency_closure",
            Json::Arr(vec![Json::object([
                ("name", Json::Str("tekmerion".into())),
                ("version", Json::Str("0.4.1".into())),
            ])]),
        ),
        (
            "hol",
            Json::object([
                (
                    "entry_point",
                    Json::object([
                        ("path", Json::Str("hol.sh".into())),
                        ("present", Json::Bool(true)),
                        ("bytes", Json::Int(1)),
                        ("sha256", Json::Str("c".repeat(64))),
                    ]),
                ),
                (
                    "library",
                    Json::Arr(vec![Json::object([
                        ("path", Json::Str("hol_lib.cmxa".into())),
                        ("present", Json::Bool(true)),
                        ("bytes", Json::Int(1)),
                        ("sha256", Json::Str("d".repeat(64))),
                    ])]),
                ),
            ]),
        ),
        (
            "kernel_library",
            Json::Arr(vec![Json::object([
                ("path", Json::Str("tools/telescope_check.ml".into())),
                ("present", Json::Bool(true)),
                ("bytes", Json::Int(1)),
                ("sha256", Json::Str("e".repeat(64))),
            ])]),
        ),
    ]);
    let ids = current_evidence::frozen_identities_from_doc(&frozen, None, false, true)
        .expect("frozen identities");
    let target = ids
        .get("target_manifest_sha256")
        .cloned()
        .unwrap_or_default();
    let engine = ids.get("engine_sha256").cloned().unwrap_or_default();
    let kernel = ids
        .get("kernel_environment_sha256")
        .cloned()
        .unwrap_or_default();
    check(
        "target manifest is a 64-hex digest",
        eu::is_hex64(Some(&target)),
    );
    check("engine is a 64-hex digest", eu::is_hex64(Some(&engine)));
    check("kernel is a 64-hex digest", eu::is_hex64(Some(&kernel)));
    check("target manifest differs from the kernel", target != kernel);
    check("engine differs from the kernel", engine != kernel);
    check("engine differs from the target manifest", engine != target);
    let mut kernel_changed = frozen.clone();
    if let Json::Obj(map) = &mut kernel_changed {
        if let Some(Json::Arr(library)) = map.get_mut("kernel_library") {
            if let Some(Json::Obj(entry)) = library.get_mut(0) {
                entry.insert("sha256".to_string(), Json::Str("9".repeat(64)));
            }
        }
    }
    check(
        "kernel identity changes with a kernel-library hash",
        current_evidence::kernel_identity_from_doc(&kernel_changed) != Some(kernel.clone()),
    );
    check(
        "kernel change leaves the engine fixed",
        current_evidence::engine_identity_from_doc(&kernel_changed) == Some(engine.clone()),
    );
    let mut engine_changed = frozen.clone();
    if let Json::Obj(map) = &mut engine_changed {
        if let Some(Json::Arr(binaries)) = map.get_mut("engine_binaries") {
            if let Some(Json::Obj(entry)) = binaries.get_mut(0) {
                entry.insert("sha256".to_string(), Json::Str("8".repeat(64)));
            }
        }
    }
    check(
        "engine identity changes with an engine-binary hash",
        current_evidence::engine_identity_from_doc(&engine_changed) != Some(engine.clone()),
    );
    check(
        "engine change leaves the kernel fixed",
        current_evidence::kernel_identity_from_doc(&engine_changed) == Some(kernel.clone()),
    );
    let task_a = "arm.example.TASK_A_CORRECT";
    let task_b = "arm.example.TASK_B_CORRECT";
    let row_a = Json::object([
        ("task", Json::Str(task_a.into())),
        ("arch", Json::Str("arm".into())),
        ("status", Json::Str("PASS".into())),
        ("answer_sha256", Json::Str("a".repeat(64))),
        ("axiom_mask_ids", arr_int(&[1, 2, 3])),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("identity", Json::Str("rerun-current".into())),
    ]);
    let mut row_b_map = row_a.as_obj().cloned().unwrap_or_default();
    row_b_map.insert("task".to_string(), Json::Str(task_b.into()));
    row_b_map.insert("answer_sha256".to_string(), Json::Str("b".repeat(64)));
    let row_b = Json::Obj(row_b_map);
    let mut replay_map = BTreeMap::new();
    replay_map.insert(task_a.to_string(), row_a.clone());
    replay_map.insert(task_b.to_string(), row_b.clone());
    let mut bindings = BTreeMap::new();
    bindings.insert(
        task_a.to_string(),
        BTreeMap::from([
            ("object_path".to_string(), "x".to_string()),
            ("object_sha256".to_string(), "c".repeat(64)),
        ]),
    );
    bindings.insert(
        task_b.to_string(),
        BTreeMap::from([
            ("object_path".to_string(), "y".to_string()),
            ("object_sha256".to_string(), "d".repeat(64)),
        ]),
    );
    let mut expected = BTreeMap::new();
    expected.insert(
        task_a.to_string(),
        BTreeMap::from([
            ("expected_statement_sha256".to_string(), "e".repeat(64)),
            ("statement_source".to_string(), "spec".to_string()),
            ("derivation".to_string(), "cmd".to_string()),
        ]),
    );
    expected.insert(
        task_b.to_string(),
        BTreeMap::from([
            ("expected_statement_sha256".to_string(), "f".repeat(64)),
            ("statement_source".to_string(), "spec".to_string()),
            ("derivation".to_string(), "cmd".to_string()),
        ]),
    );
    let ledger = "1".repeat(64);
    let audit_a = Json::object([("answer_sha256", Json::Str("a".repeat(64)))]);
    let (comps_a, reasons_a) = metrics::evidence_components(
        ctx,
        task_a,
        &bindings,
        "yes",
        &expected,
        "yes",
        Some(&audit_a),
        "yes",
        Some(&"a".repeat(64)),
        "",
        &replay_map,
        "yes",
        &ledger,
        &target,
        &ctx.root,
    );
    let (comps_b, _) = metrics::evidence_components(
        ctx,
        task_b,
        &bindings,
        "yes",
        &expected,
        "yes",
        None,
        "yes",
        Some(&"b".repeat(64)),
        "",
        &replay_map,
        "yes",
        &ledger,
        &target,
        &ctx.root,
    );
    check(
        "target manifest component is carried",
        comps_a.get("target_manifest").and_then(Json::as_str) == Some(target.as_str()),
    );
    check(
        "ledger component is carried",
        comps_a.get("ledger").and_then(Json::as_str) == Some(ledger.as_str()),
    );
    check(
        "observation is the row's structured verdict digest",
        comps_a.get("observation_sha256").and_then(Json::as_str)
            == current_evidence::observation_identity(&row_a).as_deref(),
    );
    check(
        "observation differs across tasks",
        comps_a.get("observation_sha256") != comps_b.get("observation_sha256"),
    );
    check(
        "observation differs from the ledger",
        comps_a.get("observation_sha256").and_then(Json::as_str) != Some(ledger.as_str())
            && comps_b.get("observation_sha256").and_then(Json::as_str) != Some(ledger.as_str()),
    );
    check(
        "transcript is unavailable without a capture",
        comps_a.get("transcript_sha256").map_or(true, Json::is_null)
            && reasons_a
                .get("transcript_sha256")
                .and_then(Json::as_str)
                .map(|s| s.starts_with("transcript-unavailable"))
                .unwrap_or(false),
    );
    check(
        "engine is unavailable without an adjudication-time record",
        comps_a.get("engine").map_or(true, Json::is_null)
            && reasons_a.get("engine").and_then(Json::as_str)
                == Some("not-recorded-at-adjudication"),
    );
    check(
        "kernel is unavailable without an adjudication-time record",
        comps_a.get("kernel").map_or(true, Json::is_null)
            && reasons_a.get("kernel").and_then(Json::as_str)
                == Some("not-recorded-at-adjudication"),
    );
    check(
        "engine is not silently bound to the current freeze",
        comps_a.get("engine").and_then(Json::as_str) != Some(engine.as_str()),
    );
    check(
        "kernel is not silently bound to the current freeze",
        comps_a.get("kernel").and_then(Json::as_str) != Some(kernel.as_str()),
    );
    let (key_a, reason_a) = metrics::compute_evidence_key(&comps_a, Some(&reasons_a));
    check(
        "key is unavailable when the kernel is unbound",
        key_a == "unknown",
    );
    check(
        "key reason names the unbound kernel",
        reason_a.contains("kernel") && !reason_a.contains("engine"),
    );
    let mut bound_row_map = row_a.as_obj().cloned().unwrap_or_default();
    bound_row_map.insert("engine_sha256".to_string(), Json::Str("2".repeat(64)));
    bound_row_map.insert(
        "kernel_environment_sha256".to_string(),
        Json::Str("3".repeat(64)),
    );
    bound_row_map.insert(
        "configuration_sha256".to_string(),
        Json::Str("5".repeat(64)),
    );
    let bound_row = Json::Obj(bound_row_map);
    let mut replay_bound = BTreeMap::new();
    replay_bound.insert(task_a.to_string(), bound_row.clone());
    let (comps_bound, reasons_bound) = metrics::evidence_components(
        ctx,
        task_a,
        &bindings,
        "yes",
        &expected,
        "yes",
        Some(&audit_a),
        "yes",
        Some(&"a".repeat(64)),
        "",
        &replay_bound,
        "yes",
        &ledger,
        &target,
        &ctx.root,
    );
    check(
        "a recorded engine digest binds the engine component",
        comps_bound.get("engine").and_then(Json::as_str) == Some("2".repeat(64).as_str())
            && reasons_bound.get("engine").and_then(Json::as_str) == Some(""),
    );
    check(
        "a recorded kernel digest binds the kernel component",
        comps_bound.get("kernel").and_then(Json::as_str) == Some("3".repeat(64).as_str())
            && reasons_bound.get("kernel").and_then(Json::as_str) == Some(""),
    );
    let (proof_key, proof_reason) =
        metrics::compute_evidence_key(&comps_bound, Some(&reasons_bound));
    let _ = proof_reason;
    check(
        "K_proof is available when every proof component is bound",
        eu::is_hex64(Some(&proof_key)),
    );
    check(
        "the engine is not a K_proof component",
        !metrics::PROOF_KEY_COMPONENTS.contains(&"engine"),
    );
    let engine_a = "2".repeat(64);
    let engine_b = "6".repeat(64);
    let kernel_x = "3".repeat(64);
    let kernel_y = "4".repeat(64);
    let mut base_components_map = BTreeMap::new();
    for name in metrics::PROOF_KEY_COMPONENTS {
        base_components_map.insert((*name).to_string(), Json::Str("8".repeat(64)));
    }
    base_components_map.insert("kernel".to_string(), Json::Str(kernel_x.clone()));
    base_components_map.insert("engine".to_string(), Json::Str(engine_a.clone()));
    base_components_map.insert("configuration".to_string(), Json::Str("7".repeat(64)));
    base_components_map.insert("observation_sha256".to_string(), Json::Str("9".repeat(64)));
    base_components_map.insert("transcript_sha256".to_string(), Json::Str("a".repeat(64)));
    base_components_map.insert("verdict".to_string(), Json::Str("b".repeat(64)));
    let base_components = Json::Obj(base_components_map.clone());
    let mut engine_b_map = base_components_map.clone();
    engine_b_map.insert("engine".to_string(), Json::Str(engine_b.clone()));
    let engine_b_components = Json::Obj(engine_b_map.clone());
    let mut kernel_y_map = base_components_map.clone();
    kernel_y_map.insert("kernel".to_string(), Json::Str(kernel_y.clone()));
    let kernel_y_components = Json::Obj(kernel_y_map.clone());
    let (proof_a, _) = metrics::compute_evidence_key(&base_components, None);
    let (proof_engine_b, _) = metrics::compute_evidence_key(&engine_b_components, None);
    let (proof_kernel_y, _) = metrics::compute_evidence_key(&kernel_y_components, None);
    let (construction_a, _) = metrics::compute_construction_key(&base_components, None);
    let (construction_engine_b, _) = metrics::compute_construction_key(&engine_b_components, None);
    let mut base_proof_map = base_components_map.clone();
    base_proof_map.insert("proof_key".to_string(), Json::Str(proof_a.clone()));
    let (observation_a, _) = metrics::compute_observation_key(&Json::Obj(base_proof_map), None);
    let mut engine_b_proof_map = engine_b_map.clone();
    engine_b_proof_map.insert("proof_key".to_string(), Json::Str(proof_engine_b.clone()));
    let (observation_engine_b, _) =
        metrics::compute_observation_key(&Json::Obj(engine_b_proof_map), None);
    check(
        "identical proof bytes under two engine versions share K_proof",
        proof_a == proof_engine_b,
    );
    check(
        "two engine versions differ in K_construction",
        construction_a != construction_engine_b,
    );
    check(
        "two engine versions differ in K_observation",
        observation_a != observation_engine_b,
    );
    check("a kernel change changes K_proof", proof_a != proof_kernel_y);
    check(
        "a kernel change leaves K_construction fixed",
        metrics::compute_construction_key(&kernel_y_components, None).0 == construction_a,
    );
    let mut replay_bound2 = BTreeMap::new();
    replay_bound2.insert(task_a.to_string(), bound_row.clone());
    let (mut different_ledger, _) = metrics::evidence_components(
        ctx,
        task_a,
        &bindings,
        "yes",
        &expected,
        "yes",
        Some(&audit_a),
        "yes",
        Some(&"a".repeat(64)),
        "",
        &replay_bound2,
        "yes",
        &"9".repeat(64),
        &target,
        &ctx.root,
    );
    eu::json_obj_mut_set(
        &mut different_ledger,
        "proof_key",
        Json::Str(proof_key.clone()),
    );
    check(
        "K_proof does not depend on the ledger digest",
        metrics::compute_evidence_key(&different_ledger, Some(&reasons_bound)).0 == proof_key,
    );
    let mut transcript_row_map = bound_row.as_obj().cloned().unwrap_or_default();
    transcript_row_map.insert("transcript_sha256".to_string(), Json::Str("4".repeat(64)));
    let transcript_row = Json::Obj(transcript_row_map);
    let mut replay_transcript = BTreeMap::new();
    replay_transcript.insert(task_a.to_string(), transcript_row);
    let (mut comps_transcript, reasons_transcript) = metrics::evidence_components(
        ctx,
        task_a,
        &bindings,
        "yes",
        &expected,
        "yes",
        Some(&audit_a),
        "yes",
        Some(&"a".repeat(64)),
        "",
        &replay_transcript,
        "yes",
        &ledger,
        &target,
        &ctx.root,
    );
    eu::json_obj_mut_set(
        &mut comps_transcript,
        "proof_key",
        Json::Str(proof_key.clone()),
    );
    check(
        "K_proof does not depend on the transcript",
        metrics::compute_evidence_key(&comps_transcript, Some(&reasons_transcript)).0 == proof_key,
    );
    check(
        "a recorded transcript binds the transcript component",
        comps_transcript
            .get("transcript_sha256")
            .and_then(Json::as_str)
            == Some("4".repeat(64).as_str())
            && reasons_transcript
                .get("transcript_sha256")
                .and_then(Json::as_str)
                == Some(""),
    );
    let (observation_key, observation_reason) =
        metrics::compute_observation_key(&comps_transcript, Some(&reasons_transcript));
    let _ = observation_reason;
    check(
        "K_observation is available with a transcript",
        eu::is_hex64(Some(&observation_key)),
    );
    check(
        "K_observation is unavailable without a transcript",
        metrics::compute_observation_key(&comps_bound, Some(&reasons_bound)).0 == "unknown",
    );
    let other = Json::object([
        ("artifact", Json::Str("7".repeat(64))),
        ("statement", Json::Str("7".repeat(64))),
        ("certificate", Json::Str("7".repeat(64))),
        ("semantics", Json::Str("7".repeat(64))),
        ("dependencies", Json::Str("7".repeat(64))),
        ("target_manifest", Json::Str("7".repeat(64))),
        ("kernel", Json::Str("7".repeat(64))),
        ("engine", Json::Str("7".repeat(64))),
        ("configuration", Json::Str("7".repeat(64))),
    ]);
    let (other_proof, _) = metrics::compute_evidence_key(&other, None);
    let other_observation_payload = Json::object([
        ("artifact", Json::Str("7".repeat(64))),
        ("statement", Json::Str("7".repeat(64))),
        ("certificate", Json::Str("7".repeat(64))),
        ("semantics", Json::Str("7".repeat(64))),
        ("dependencies", Json::Str("7".repeat(64))),
        ("target_manifest", Json::Str("7".repeat(64))),
        ("kernel", Json::Str("7".repeat(64))),
        ("engine", Json::Str("7".repeat(64))),
        ("configuration", Json::Str("7".repeat(64))),
        ("proof_key", Json::Str(other_proof)),
        ("observation_sha256", Json::Str("8".repeat(64))),
        ("transcript_sha256", Json::Str("8".repeat(64))),
        ("verdict", Json::Str("8".repeat(64))),
    ]);
    let (other_observation, _) = metrics::compute_observation_key(&other_observation_payload, None);
    let (root_one, _) = metrics::merkle_root(&[observation_key.clone()]);
    let (root_two, _) = metrics::merkle_root(&[observation_key.clone(), other_observation]);
    check(
        "appending an unrelated observation leaves K_proof unchanged",
        metrics::compute_evidence_key(&comps_transcript, Some(&reasons_transcript)).0 == proof_key,
    );
    check(
        "appending an unrelated observation changes only K_collection",
        root_one != root_two,
    );
    let a_key = "1".repeat(64);
    let b_key = "2".repeat(64);
    let c_key = "3".repeat(64);
    let (tri_root, _) = metrics::merkle_root(&[a_key.clone(), b_key.clone(), c_key.clone()]);
    let (quad_root, _) =
        metrics::merkle_root(&[a_key.clone(), b_key.clone(), c_key.clone(), c_key.clone()]);
    let (tri_collection, _) =
        metrics::collection_identity(&[a_key.clone(), b_key.clone(), c_key.clone()]);
    let (quad_collection, _) =
        metrics::collection_identity(&[a_key.clone(), b_key.clone(), c_key.clone(), c_key.clone()]);
    let (reversed_collection, _) =
        metrics::collection_identity(&[b_key.clone(), a_key.clone(), c_key.clone()]);
    check(
        "odd-node duplication makes the bare Merkle root collide",
        tri_root == quad_root,
    );
    check(
        "(A,B,C) and (A,B,C,C) have different collection identities",
        tri_collection != quad_collection,
    );
    check(
        "the collection is an ordered log, not a set",
        metrics::collection_identity(&[a_key, b_key, c_key]).0 != reversed_collection,
    );
    let only_key = "a".repeat(64);
    let (admitted_keys, refusals) = metrics::check_consistency(&[Json::object([
        ("task", Json::Str("t".into())),
        ("evidence_key", Json::Str(only_key)),
    ])]);
    check(
        "a key without components is refused",
        admitted_keys.is_empty()
            && refusals
                .first()
                .map(|(_, reason)| reason == "key-without-components")
                .unwrap_or(false),
    );
    let mut full_components_map = BTreeMap::new();
    for name in metrics::PROOF_KEY_COMPONENTS {
        full_components_map.insert((*name).to_string(), Json::Str("b".repeat(64)));
    }
    let full_components = Json::Obj(full_components_map.clone());
    let (matching_key, _) = metrics::compute_evidence_key(&full_components, None);
    let mut matching_row_map = full_components_map.clone();
    matching_row_map.insert("task".to_string(), Json::Str("t".into()));
    matching_row_map.insert("evidence_key".to_string(), Json::Str(matching_key));
    let (admitted_keys, refusals) =
        metrics::check_consistency(&[Json::Obj(matching_row_map.clone())]);
    check(
        "matching components are admitted",
        admitted_keys == vec!["t".to_string()] && refusals.is_empty(),
    );
    let mut bad_key_map = full_components_map.clone();
    bad_key_map.insert("task".to_string(), Json::Str("t".into()));
    bad_key_map.insert("evidence_key".to_string(), Json::Str("c".repeat(64)));
    let (admitted_keys, refusals) = metrics::check_consistency(&[Json::Obj(bad_key_map)]);
    check(
        "a supplied key that disagrees with its components is refused",
        admitted_keys.is_empty()
            && refusals
                .first()
                .map(|(_, reason)| reason.starts_with("key-components-mismatch"))
                .unwrap_or(false),
    );
    let (admitted_keys, refusals) = metrics::check_consistency(&[]);
    check(
        "an empty table is refused in consistency mode",
        admitted_keys.is_empty()
            && refusals
                .first()
                .map(|(_, reason)| reason == "empty-table")
                .unwrap_or(false),
    );
    let (admitted_keys, refusals) = metrics::admit_strict(ctx, &[]);
    check(
        "an empty table is refused in strict mode",
        admitted_keys.is_empty()
            && refusals
                .first()
                .map(|(_, reason)| reason == "empty-table")
                .unwrap_or(false),
    );
    let partial = Json::object([
        ("task", Json::Str("t".into())),
        ("artifact", Json::Str("b".repeat(64))),
        ("statement", Json::Str("b".repeat(64))),
        ("certificate", Json::Str("b".repeat(64))),
        ("semantics", Json::Str("b".repeat(64))),
        ("dependencies", Json::Str("b".repeat(64))),
    ]);
    let (partial_key, _) = metrics::compute_evidence_key(&partial, None);
    let mut partial_row_map = partial.as_obj().cloned().unwrap_or_default();
    partial_row_map.insert("evidence_key".to_string(), Json::Str(partial_key));
    let partial_row = Json::Obj(partial_row_map);
    let (admitted_keys, refusals) = metrics::check_consistency(&[partial_row.clone()]);
    check(
        "a partial component set passes consistency (historical/partial schemas allowed)",
        admitted_keys == vec!["t".to_string()] && refusals.is_empty(),
    );
    let (admitted_keys, refusals) = metrics::admit_strict(ctx, &[partial_row]);
    check(
        "a partial identity is refused in strict mode",
        admitted_keys.is_empty()
            && refusals
                .first()
                .map(|(_, reason)| reason.starts_with("partial-identity"))
                .unwrap_or(false),
    );

    let temp_strict = TempDir::new("selftest-strict");
    {
        let tmp = temp_strict.path();
        let (artifact_path, artifact_sha, _) =
            write_file(&tmp.join("object.o"), b"compiled-object");
        let (certificate_path, certificate_sha, _) =
            write_file(&tmp.join("answer.fed"), b"(fun g -> g)\n");
        let (statement_path, statement_file_sha, _) =
            write_file(&tmp.join("statement.txt"), b"`!x. x = x`\n");
        let transcript_raw = b"captured transcript";
        let gz = eu::gzip_compress9(transcript_raw).expect("gzip");
        let (transcript_path, _compressed_sha, _) = write_file(&tmp.join("transcript.gz"), &gz);
        let transcript_sha = crate::tools::sha256::hex(transcript_raw);
        let mut strict_row = Json::object([
            ("task", Json::Str("t".into())),
            ("artifact", Json::Str(artifact_sha.clone())),
            ("statement", Json::Str("c".repeat(64))),
            ("certificate", Json::Str(certificate_sha.clone())),
            ("semantics", Json::Str("d".repeat(64))),
            ("dependencies", Json::Str("e".repeat(64))),
            ("target_manifest", Json::Str("f".repeat(64))),
            ("kernel", Json::Str("0".repeat(64))),
            ("engine", Json::Str("1".repeat(64))),
            ("configuration", Json::Str("2".repeat(64))),
            ("observation_sha256", Json::Str("3".repeat(64))),
            ("transcript_sha256", Json::Str(transcript_sha.clone())),
            ("verdict", Json::Str("4".repeat(64))),
            (
                "artifact_path",
                Json::Str(artifact_path.to_string_lossy().to_string()),
            ),
            (
                "certificate_path",
                Json::Str(certificate_path.to_string_lossy().to_string()),
            ),
            (
                "statement_path",
                Json::Str(statement_path.to_string_lossy().to_string()),
            ),
            ("statement_file_sha256", Json::Str(statement_file_sha)),
            (
                "transcript_path",
                Json::Str(transcript_path.to_string_lossy().to_string()),
            ),
            ("transcript_encoding", Json::Str("gzip".into())),
        ]);
        let (proof_key, _) = metrics::compute_evidence_key(&strict_row, None);
        eu::json_obj_mut_set(&mut strict_row, "proof_key", Json::Str(proof_key.clone()));
        eu::json_obj_mut_set(&mut strict_row, "evidence_key", Json::Str(proof_key));
        let (construction_key, _) = metrics::compute_construction_key(&strict_row, None);
        eu::json_obj_mut_set(
            &mut strict_row,
            "construction_key",
            Json::Str(construction_key),
        );
        let (observation_key, _) = metrics::compute_observation_key(&strict_row, None);
        eu::json_obj_mut_set(
            &mut strict_row,
            "observation_key",
            Json::Str(observation_key),
        );
        let (admitted_keys, refusals) = metrics::admit_strict(ctx, &[strict_row.clone()]);
        check(
            "a complete, byte-verified observation is strictly admitted",
            admitted_keys == vec!["t".to_string()] && refusals.is_empty(),
        );
        let mut tampered = strict_row.clone();
        eu::json_obj_mut_set(
            &mut tampered,
            "transcript_sha256",
            Json::Str("9".repeat(64)),
        );
        let (observation_key, _) = metrics::compute_observation_key(&tampered, None);
        eu::json_obj_mut_set(&mut tampered, "observation_key", Json::Str(observation_key));
        let (admitted_keys, refusals) = metrics::admit_strict(ctx, &[tampered]);
        check(
            "strict refuses a transcript digest its bytes do not match",
            admitted_keys.is_empty()
                && refusals
                    .iter()
                    .any(|(_, r)| r.contains("authenticity-mismatch:transcript")),
        );
        let mut no_bytes = strict_row.clone();
        eu::json_obj_remove(&mut no_bytes, "transcript_path");
        let (observation_key, _) = metrics::compute_observation_key(&no_bytes, None);
        eu::json_obj_mut_set(&mut no_bytes, "observation_key", Json::Str(observation_key));
        let (admitted_keys, refusals) = metrics::admit_strict(ctx, &[no_bytes]);
        check(
            "strict refuses a recorded transcript digest with no captured bytes",
            admitted_keys.is_empty()
                && refusals
                    .iter()
                    .any(|(_, r)| r.contains("authenticity-unavailable:transcript")),
        );
    }

    // Synthetic bound-observation fixture with its own frozen descriptor and
    // expected-statements table.
    let temp_synthetic = TempDir::new("selftest-synthetic");
    {
        let tmp = temp_synthetic.path();
        let mut fixture_ctx = ctx.clone();
        fixture_ctx.frozen = tmp.join("frozen.json");
        fixture_ctx.expected_statements = tmp.join("expected-statements.csv");
        let task = "arm.test.T_CORRECT";
        let theorem = "T_CORRECT";
        let statement_term = "a".repeat(64);
        let (sem_path, sem_sha, sem_bytes) =
            write_file(&tmp.join("arm/proofs/base.ml"), b"semantics");
        let (obj_path, obj_sha, obj_bytes) = write_file(&tmp.join("object.o"), b"compiled-object");
        let answer_bytes = b"(fun g -> g)\n";
        let query_bytes = b"`!x. x = x`\n";
        let (stmt_path, stmt_file_sha, stmt_bytes) =
            write_file(&tmp.join("statement.txt"), query_bytes);
        let (cert_path, cert_sha, cert_bytes) = write_file(&tmp.join("answer.fed"), answer_bytes);
        let (emit_path, emit_sha, emit_bytes) =
            write_file(&tmp.join("emitted.answer"), answer_bytes);
        let (adj_path, adj_sha, adj_bytes) = write_file(&tmp.join("adjudicate"), b"adjudicator");
        let (runner_path, runner_sha, runner_bytes) =
            write_file(&tmp.join("sealed.exe"), b"runner");
        let (hol_path, hol_sha, hol_bytes) = write_file(&tmp.join("hol.sh"), b"hol");
        let (lib_path, lib_sha, lib_bytes) = write_file(&tmp.join("hol_lib.cmxa"), b"lib");
        let (kscript_path, kscript_sha, kscript_bytes) =
            write_file(&tmp.join("sealed.ml"), b"script");
        let (targets_path, targets_sha, targets_bytes) =
            write_file(&tmp.join("targets.json"), b"targets");
        let (cargo_path, cargo_sha, cargo_bytes) = write_file(&tmp.join("Cargo.lock"), b"lock");
        let closure = Json::Arr(vec![Json::object([
            ("name", Json::Str("tekmerion".into())),
            ("version", Json::Str("0.4.1".into())),
        ])]);
        let frozen_doc = Json::object([
            ("manifest_sha256", Json::Str(targets_sha.clone())),
            (
                "cargo_lock",
                Json::object([
                    ("path", Json::Str(cargo_path.to_string_lossy().to_string())),
                    ("bytes", Json::Int(cargo_bytes as i64)),
                    ("sha256", Json::Str(cargo_sha.clone())),
                    ("present", Json::Bool(true)),
                ]),
            ),
            ("dependency_closure", closure.clone()),
        ]);
        write_string(&tmp.join("frozen.json"), &json::encode(&frozen_doc));
        let expected_csv = eu::write_csv_crlf(&[
            vec![
                "task".into(),
                "statement_source".into(),
                "expected_statement_sha256".into(),
                "derivation".into(),
            ],
            vec![
                task.into(),
                "spec".into(),
                statement_term.clone(),
                "cmd".into(),
            ],
        ]);
        write_string(&tmp.join("expected-statements.csv"), &expected_csv);
        let engine_binaries = Json::Arr(vec![
            Json::object([
                ("name", Json::Str("adjudicate".into())),
                ("path", Json::Str(adj_path.to_string_lossy().to_string())),
                ("bytes", Json::Int(adj_bytes as i64)),
                ("sha256", Json::Str(adj_sha.clone())),
                ("present", Json::Bool(true)),
                ("role", Json::Str("verdict-adjudicator".into())),
            ]),
            Json::object([
                ("name", Json::Str("sealed".into())),
                ("path", Json::Str(runner_path.to_string_lossy().to_string())),
                ("bytes", Json::Int(runner_bytes as i64)),
                ("sha256", Json::Str(runner_sha.clone())),
                ("present", Json::Bool(true)),
            ]),
        ]);
        let cargo_lock = Json::object([
            ("path", Json::Str(cargo_path.to_string_lossy().to_string())),
            ("bytes", Json::Int(cargo_bytes as i64)),
            ("sha256", Json::Str(cargo_sha.clone())),
            ("present", Json::Bool(true)),
        ]);
        let engine_doc = Json::object([
            ("engine_binaries", engine_binaries.clone()),
            ("cargo_lock", cargo_lock),
            ("dependency_closure", closure.clone()),
        ]);
        let engine_sha = current_evidence::engine_identity_from_doc(&engine_doc);
        let kernel_doc = Json::object([
            (
                "hol",
                Json::object([
                    (
                        "entry_point",
                        Json::object([
                            ("path", Json::Str(hol_path.to_string_lossy().to_string())),
                            ("bytes", Json::Int(hol_bytes as i64)),
                            ("sha256", Json::Str(hol_sha.clone())),
                            ("present", Json::Bool(true)),
                        ]),
                    ),
                    (
                        "library",
                        Json::Arr(vec![Json::object([
                            ("path", Json::Str(lib_path.to_string_lossy().to_string())),
                            ("bytes", Json::Int(lib_bytes as i64)),
                            ("sha256", Json::Str(lib_sha.clone())),
                            ("present", Json::Bool(true)),
                        ])]),
                    ),
                ]),
            ),
            (
                "kernel_library",
                Json::Arr(vec![Json::object([
                    (
                        "path",
                        Json::Str(kscript_path.to_string_lossy().to_string()),
                    ),
                    ("bytes", Json::Int(kscript_bytes as i64)),
                    ("sha256", Json::Str(kscript_sha.clone())),
                    ("present", Json::Bool(true)),
                ])]),
            ),
        ]);
        let kernel_sha = current_evidence::kernel_identity_from_doc(&kernel_doc);
        let verdict_text = format!(
            "===VERDICT=== status=checked theorem={theorem} conclusion_sha256={statement_term} hyp=0 frees=0 axiom_mask=1,2,3 object_sha256={obj_sha}\n===RESIDUAL===\n===CLOSED===\n===END===\n"
        );
        let raw_transcript = verdict_text.as_bytes();
        let transcript_path = tmp.join("verdict.transcript.gz");
        write_file(
            &transcript_path,
            &eu::gzip_compress9(raw_transcript).expect("gzip transcript"),
        );
        let capture_text = format!(
            "===SEALED MANIFEST===\ntask={task}\nkernel={}/hol\nadjudicator={} sha256={adj_sha}\nanswer={} sha256={cert_sha}\nanswer_fed={}/fed/answer.fed sha256={cert_sha}\nstatement={} sha256={stmt_file_sha}\nobject={} sha256={obj_sha}\nexpected_statement_sha256={statement_term}\nexpected_object_sha256={obj_sha}\n===END MANIFEST===\n===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0\nCheckedVerdict theorem={theorem} conclusion_sha256={statement_term} answer_sha256={cert_sha} object_sha256={obj_sha} hyp=0 frees=0 mask=[1, 2, 3] source={task}\nsealed: CHECKED: kernel rc=0, adjudicator rc=0\n",
            tmp.display(),
            adj_path.display(),
            cert_path.display(),
            tmp.display(),
            stmt_path.display(),
            obj_path.display()
        );
        let capture_path = tmp.join("capture.log.gz");
        write_file(
            &capture_path,
            &eu::gzip_compress9(capture_text.as_bytes()).expect("gzip capture"),
        );
        let verdict_base = Json::object([
            ("status", Json::Str("checked".into())),
            ("theorem", Json::Str(theorem.into())),
            ("conclusion_sha256", Json::Str(statement_term.clone())),
            ("object_sha256", Json::Str(obj_sha.clone())),
            ("axiom_mask_ids", arr_int(&[1, 2, 3])),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
            ("adjudicator_exit", Json::Int(0)),
            ("kernel_exit", Json::Int(0)),
        ]);
        let verdict_sha = current_evidence::verdict_identity(&verdict_base).unwrap_or_default();
        let mut verdict = verdict_base.clone();
        eu::json_obj_mut_set(&mut verdict, "sha256", Json::Str(verdict_sha));
        let observation_base = Json::object([
            ("task", Json::Str(task.into())),
            ("status", Json::Str("checked".into())),
            ("answer_sha256", Json::Str(cert_sha.clone())),
            ("axiom_mask_ids", arr_int(&[1, 2, 3])),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
            ("arch", Json::Str("arm".into())),
            ("identity", Json::Str("sealed-capture-adjudication".into())),
        ]);
        let observation_sha =
            current_evidence::observation_identity(&observation_base).unwrap_or_default();
        let mut observation = observation_base.clone();
        eu::json_obj_mut_set(&mut observation, "sha256", Json::Str(observation_sha));
        let entry = |path: &Path, bytes: usize, sha: &str| {
            Json::object([
                ("path", Json::Str(path.to_string_lossy().to_string())),
                ("bytes", Json::Int(bytes as i64)),
                ("sha256", Json::Str(sha.to_string())),
                ("present", Json::Bool(true)),
            ])
        };
        let mut statement_obj = entry(&stmt_path, stmt_bytes, &stmt_file_sha);
        eu::json_obj_mut_set(
            &mut statement_obj,
            "file_sha256",
            Json::Str(stmt_file_sha.clone()),
        );
        eu::json_obj_mut_set(
            &mut statement_obj,
            "expected_statement_sha256",
            Json::Str(statement_term.clone()),
        );
        eu::json_obj_mut_set(&mut statement_obj, "source", Json::Str("spec".into()));
        let mut certificate_obj = entry(&cert_path, cert_bytes, &cert_sha);
        eu::json_obj_mut_set(
            &mut certificate_obj,
            "emitted",
            entry(&emit_path, emit_bytes, &emit_sha),
        );
        eu::json_obj_mut_set(
            &mut certificate_obj,
            "emission_path",
            Json::Str("standard".into()),
        );
        eu::json_obj_mut_set(
            &mut certificate_obj,
            "audit_answer_sha256",
            Json::Str(cert_sha.clone()),
        );
        eu::json_obj_mut_set(&mut certificate_obj, "origin", Json::Str("audited".into()));
        let mut artifact_obj = entry(&obj_path, obj_bytes, &obj_sha);
        eu::json_obj_mut_set(
            &mut artifact_obj,
            "role",
            Json::Str("compiled-object".into()),
        );
        let mut semantics_obj = entry(&sem_path, sem_bytes, &sem_sha);
        eu::json_obj_mut_set(
            &mut semantics_obj,
            "role",
            Json::Str("isa-semantics-model".into()),
        );
        let mut target_obj = entry(&targets_path, targets_bytes, &targets_sha);
        eu::json_obj_mut_set(
            &mut target_obj,
            "role",
            Json::Str("frozen-target-manifest".into()),
        );
        let dependency_sha =
            bound::dependency_closure_digest(&arr_int(&[1, 2, 3]), &Json::Int(0), &Json::Int(0));
        let driver = Json::object([
            ("name", Json::Str("sealed_capture".into())),
            ("role", Json::Str("capture-driver".into())),
            ("in_identity", Json::Bool(false)),
            ("path", Json::Str("tools/sealed_capture.sh".into())),
            ("bytes", Json::Int(1)),
            ("sha256", Json::Str("b".repeat(64))),
            ("present", Json::Bool(true)),
            ("sha256_at_capture", Json::Str("b".repeat(64))),
        ]);
        let mut engine_obj = Json::object([(
            "identity_sha256",
            Json::Str(engine_sha.clone().unwrap_or_default()),
        )]);
        eu::json_obj_mut_set(&mut engine_obj, "doc", engine_doc.clone());
        eu::json_obj_mut_set(&mut engine_obj, "capture_driver", driver);
        let mut kernel_obj = Json::object([(
            "identity_sha256",
            Json::Str(kernel_sha.clone().unwrap_or_default()),
        )]);
        eu::json_obj_mut_set(&mut kernel_obj, "doc", kernel_doc.clone());
        eu::json_obj_mut_set(
            &mut kernel_obj,
            "exec_ctor",
            Json::Str("ARM_MK_EXEC_RULE".into()),
        );
        eu::json_obj_mut_set(&mut kernel_obj, "exec_ctor_retried", Json::Bool(false));
        eu::json_obj_mut_set(&mut kernel_obj, "exec_ctor_attempts", Json::Int(1));
        let transcript_obj = Json::object([
            (
                "path",
                Json::Str(transcript_path.to_string_lossy().to_string()),
            ),
            ("encoding", Json::Str("gzip".into())),
            ("bytes", Json::Int(raw_transcript.len() as i64)),
            (
                "sha256",
                Json::Str(crate::tools::sha256::hex(raw_transcript)),
            ),
            (
                "verdict_line",
                adj::parse_verdict_line(&verdict_text).unwrap_or(Json::Null),
            ),
        ]);
        let record_map = vec![
            (
                "schema".to_string(),
                Json::Str(bound::BOUND_OBSERVATION_SCHEMA.into()),
            ),
            ("task".to_string(), Json::Str(task.into())),
            ("arch".to_string(), Json::Str("arm".into())),
            ("exposure".to_string(), Json::Str("clean-object".into())),
            (
                "exposure_record".to_string(),
                Json::Str("research/axis-a/construction-exposure.json".into()),
            ),
            ("artifact".to_string(), artifact_obj),
            ("statement".to_string(), statement_obj),
            ("certificate".to_string(), certificate_obj),
            ("semantics".to_string(), semantics_obj),
            (
                "dependencies".to_string(),
                Json::object([
                    ("axiom_mask_ids", arr_int(&[1, 2, 3])),
                    ("nhyps", Json::Int(0)),
                    ("nfrees", Json::Int(0)),
                    ("sha256", Json::Str(dependency_sha.clone())),
                ]),
            ),
            ("target_manifest".to_string(), target_obj),
            ("engine".to_string(), engine_obj),
            ("kernel".to_string(), kernel_obj),
            ("transcript".to_string(), transcript_obj),
            ("verdict".to_string(), verdict.clone()),
            ("observation".to_string(), observation.clone()),
        ];
        let mut record = Json::Obj(record_map.into_iter().collect());
        let configuration_sha = crate::tools::evidence_keys::configuration_identity(&record);
        eu::json_obj_mut_set(
            &mut record,
            "configuration",
            Json::object([(
                "sha256",
                Json::Str(configuration_sha.clone().unwrap_or_default()),
            )]),
        );
        let (entry_value, entry_problems) = adj::adjudication_event_entry(
            &capture_path.to_string_lossy(),
            &capture_text,
            task,
            &cert_sha,
            &statement_term,
            &obj_sha,
            &stmt_file_sha,
            &adj_sha,
        );
        eu::json_obj_mut_set(
            &mut record,
            "adjudication",
            entry_value.clone().unwrap_or(Json::Null),
        );
        let result = bound::recompute_bound_observation(&fixture_ctx, &record, false, None);
        let mut keys = Json::object([
            (
                "K_proof",
                result
                    .recomputed
                    .get("K_proof")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "K_construction",
                result
                    .recomputed
                    .get("K_construction")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
            (
                "K_observation",
                result
                    .recomputed
                    .get("K_observation")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
        ]);
        eu::json_obj_mut_set(&mut keys, "unused", Json::Null);
        eu::json_obj_remove(&mut keys, "unused");
        eu::json_obj_mut_set(&mut record, "keys", keys);
        let observation_dir = tmp.join("observations/t");
        fs::create_dir_all(&observation_dir).expect("obs dir");
        let record_path = observation_dir.join("observation.json");
        write_string(
            &record_path,
            &crate::tools::gov_util::encode_pretty_sorted(&record, 1, true),
        );
        let obs_root = tmp.join("observations");
        check(
            "a bound record builds from the adjudication event",
            entry_problems.is_empty() && result.problems.is_empty(),
        );
        let result2 = bound::recompute_bound_observation(&fixture_ctx, &record, true, None);
        check(
            "a record whose adjudication event binds its certificate is admitted",
            result2.problems.is_empty(),
        );
        for (label, banner) in [
            (
                "ADMITTED",
                "sealed: ADMITTED: kernel rc=0, adjudicator rc=0\n",
            ),
            (
                "CHECKED",
                "sealed: CHECKED: kernel rc=0, adjudicator rc=0\n",
            ),
        ] {
            let parsed_banner = adj::parse_adjudication_event(&format!(
                "CheckedVerdict theorem=T_CORRECT source=arm.test.T_CORRECT\n{banner}"
            ));
            check(
                &format!("the {label} sealed verdict line parses its exit codes"),
                parsed_banner
                    .as_ref()
                    .map(|p| {
                        p.get_i64("kernel_exit") == Some(0)
                            && p.get_i64("adjudicator_exit") == Some(0)
                    })
                    .unwrap_or(false),
            );
        }
        let mut no_exposure = record.clone();
        eu::json_obj_remove(&mut no_exposure, "exposure");
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &no_exposure, true, None).problems;
        check(
            "a bound observation without exposure is refused",
            problems.iter().any(|p| p.starts_with("exposure:missing")),
        );
        let mut bad_exposure = record.clone();
        eu::json_obj_mut_set(
            &mut bad_exposure,
            "exposure",
            Json::Str("maybe-clean".into()),
        );
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &bad_exposure, true, None).problems;
        check(
            "an invalid exposure value is refused",
            problems.iter().any(|p| p.starts_with("exposure:invalid:")),
        );
        let mut exposed_sealed = record.clone();
        eu::json_obj_mut_set(
            &mut exposed_sealed,
            "exposure",
            Json::Str("development-exposed".into()),
        );
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &exposed_sealed, true, None).problems;
        check(
            "a sealed identity with a development-exposed target is refused",
            problems
                .iter()
                .any(|p| p.starts_with("identity:sealed-capture-adjudication-with-exposure:")),
        );
        let mut exposed_qualified = record.clone();
        eu::json_obj_mut_set(
            &mut exposed_qualified,
            "exposure",
            Json::Str("development-exposed".into()),
        );
        if let Some(Json::Obj(obs)) = exposed_qualified.get_mut("observation") {
            obs.insert(
                "identity".to_string(),
                Json::Str(format!(
                    "{}/dev-exposed",
                    bound::SEALED_OBSERVATION_IDENTITY
                )),
            );
        }
        let obs_sha = exposed_qualified
            .get("observation")
            .and_then(current_evidence::observation_identity);
        if let Some(Json::Obj(obs)) = exposed_qualified.get_mut("observation") {
            obs.insert("sha256".to_string(), Json::Str(obs_sha.unwrap_or_default()));
        }
        check(
            "a qualified dev-exposed identity passes the exposure rule",
            bound::identity_exposure_problem(&exposed_qualified, Some("development-exposed"))
                .is_empty(),
        );
        check(
            "a clean-object target may keep the sealed identity",
            bound::identity_exposure_problem(&record, Some("clean-object")).is_empty(),
        );
        let current = bound::recompute_bound_observation(&fixture_ctx, &record, true, None);
        check(
            "a current-engine observation reports engine_freeze_match yes",
            current.problems.is_empty()
                && current
                    .recomputed
                    .get("engine_freeze_match")
                    .and_then(|f| f.get_str("value"))
                    == Some("yes"),
        );
        let frozen_path = tmp.join("frozen.json");
        let original_frozen_bytes = fs::read(&frozen_path).unwrap_or_default();
        let mut bumped = frozen_doc.clone();
        if let Json::Obj(map) = &mut bumped {
            if let Some(Json::Obj(lock)) = map.get_mut("cargo_lock") {
                lock.insert("sha256".to_string(), Json::Str("f".repeat(64)));
            }
            map.insert(
                "dependency_closure".to_string(),
                Json::Arr(vec![Json::object([
                    ("name", Json::Str("tekmerion".into())),
                    ("version", Json::Str("0.5.1".into())),
                ])]),
            );
        }
        write_string(&frozen_path, &json::encode(&bumped));
        let hist = bound::recompute_bound_observation(&fixture_ctx, &record, true, None);
        check(
            "a 0.4.1 observation stays historically valid under a 0.5.1 freeze",
            hist.problems.is_empty(),
        );
        check(
            "a historical observation reports engine_freeze_match no",
            hist.recomputed
                .get("engine_freeze_match")
                .and_then(|f| f.get_str("value"))
                == Some("no"),
        );
        check(
            "a version-only freeze change keeps K_construction",
            hist.recomputed
                .get_str("K_construction")
                .map(|v| eu::is_hex64(Some(v)))
                .unwrap_or(false)
                && hist.recomputed.get_str("K_construction")
                    == current.recomputed.get_str("K_construction"),
        );
        check(
            "a version-only freeze change keeps K_observation",
            hist.recomputed
                .get_str("K_observation")
                .map(|v| eu::is_hex64(Some(v)))
                .unwrap_or(false)
                && hist.recomputed.get_str("K_observation")
                    == current.recomputed.get_str("K_observation"),
        );
        check(
            "a version-only freeze change keeps K_proof",
            hist.recomputed.get_str("K_proof") == current.recomputed.get_str("K_proof"),
        );
        let mut mismatched_identity = record.clone();
        if let Some(Json::Obj(engine)) = mismatched_identity.get_mut("engine") {
            engine.insert("identity_sha256".to_string(), Json::Str("a".repeat(64)));
        }
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &mismatched_identity, true, None)
                .problems;
        check(
            "a mismatched internal engine identity is refused despite the freeze split",
            problems
                .iter()
                .any(|p| p.starts_with("engine:identity-mismatch")),
        );
        let mut missing_doc = record.clone();
        if let Some(Json::Obj(engine)) = missing_doc.get_mut("engine") {
            engine.remove("doc");
        }
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &missing_doc, true, None).problems;
        check(
            "a missing engine document is refused",
            problems
                .iter()
                .any(|p| p.starts_with("engine:doc-unreadable")),
        );
        let mut no_identity = record.clone();
        if let Some(Json::Obj(engine)) = no_identity.get_mut("engine") {
            engine.remove("identity_sha256");
        }
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &no_identity, true, None).problems;
        check(
            "a missing engine identity_sha256 is refused",
            problems
                .iter()
                .any(|p| p.starts_with("engine:identity-sha256-missing")),
        );
        write_file(&frozen_path, &original_frozen_bytes);
        // Certificate substitution.
        let mut substituted = record.clone();
        let new_answer = b"substituted-answer";
        write_file(&cert_path, new_answer);
        let new_sha = crate::tools::sha256::hex(new_answer);
        if let Some(Json::Obj(cert)) = substituted.get_mut("certificate") {
            cert.insert("sha256".to_string(), Json::Str(new_sha.clone()));
            cert.insert("bytes".to_string(), Json::Int(new_answer.len() as i64));
            if let Some(Json::Obj(emitted)) = cert.get_mut("emitted") {
                emitted.insert("sha256".to_string(), Json::Str(new_sha.clone()));
                emitted.insert("bytes".to_string(), Json::Int(new_answer.len() as i64));
            }
        }
        if let Some(Json::Obj(obs)) = substituted.get_mut("observation") {
            obs.insert("answer_sha256".to_string(), Json::Str(new_sha.clone()));
        }
        let obs_sha = substituted
            .get("observation")
            .and_then(current_evidence::observation_identity);
        if let Some(Json::Obj(obs)) = substituted.get_mut("observation") {
            obs.insert("sha256".to_string(), Json::Str(obs_sha.unwrap_or_default()));
        }
        if let Some(Json::Obj(adj)) = substituted.get_mut("adjudication") {
            adj.insert("answer_sha256".to_string(), Json::Str(new_sha.clone()));
        }
        let components = Json::object([
            ("artifact", Json::Str(obj_sha.clone())),
            ("statement", Json::Str(statement_term.clone())),
            ("certificate", Json::Str(new_sha.clone())),
            ("semantics", Json::Str(sem_sha.clone())),
            ("dependencies", Json::Str(dependency_sha.clone())),
            ("target_manifest", Json::Str(targets_sha.clone())),
            ("kernel", Json::Str(kernel_sha.clone().unwrap_or_default())),
        ]);
        let (proof_key, _) = metrics::compute_evidence_key(&components, None);
        let construction_key_payload = Json::object([
            ("engine", Json::Str(engine_sha.clone().unwrap_or_default())),
            (
                "configuration",
                Json::Str(configuration_sha.clone().unwrap_or_default()),
            ),
        ]);
        let (construction_key, _) =
            metrics::compute_construction_key(&construction_key_payload, None);
        let observation_payload = Json::object([
            ("proof_key", Json::Str(proof_key.clone())),
            ("construction_key", Json::Str(construction_key.clone())),
            (
                "observation_sha256",
                Json::Str(
                    substituted
                        .get("observation")
                        .and_then(|o| o.get_str("sha256"))
                        .unwrap_or("")
                        .to_string(),
                ),
            ),
            (
                "transcript_sha256",
                Json::Str(
                    substituted
                        .get("transcript")
                        .and_then(|t| t.get_str("sha256"))
                        .unwrap_or("")
                        .to_string(),
                ),
            ),
            (
                "verdict",
                Json::Str(
                    substituted
                        .get("verdict")
                        .and_then(|v| v.get_str("sha256"))
                        .unwrap_or("")
                        .to_string(),
                ),
            ),
        ]);
        let (observation_key, _) = metrics::compute_observation_key(&observation_payload, None);
        eu::json_obj_mut_set(
            &mut substituted,
            "keys",
            Json::object([
                ("K_proof", Json::Str(proof_key)),
                ("K_construction", Json::Str(construction_key)),
                ("K_observation", Json::Str(observation_key)),
            ]),
        );
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &substituted, true, None).problems;
        check(
            "a substituted certificate with recomputed record hashes is refused",
            problems.iter().any(|p| {
                p.starts_with("adjudication:answer") || p.starts_with("adjudication:answer_fed")
            }),
        );
        let bad_dir = tmp.join("observations_bad/t");
        fs::create_dir_all(&bad_dir).expect("bad dir");
        write_string(
            &bad_dir.join("observation.json"),
            &crate::tools::gov_util::encode_pretty_sorted(&substituted, 1, true),
        );
        let (rc, output) = capture_stdout("bad", || {
            bound::check_bound_observations_strict(
                &fixture_ctx,
                &tmp.join("observations_bad").to_string_lossy(),
            )
        });
        check(
            "strict admission refuses the substituted certificate",
            rc == 1 && output.contains("refused 1"),
        );
        write_file(&cert_path, b"(fun g -> g)\n");
        let (rc, output) = capture_stdout("good", || {
            bound::check_bound_observations_strict(&fixture_ctx, &obs_root.to_string_lossy())
        });
        check(
            "strict admission admits the unmodified record",
            rc == 0 && output.contains("admitted 1"),
        );
        // Substituted compiled object.
        let mut substituted_object = record.clone();
        let new_object = b"substituted-compiled-object";
        write_file(&obj_path, new_object);
        let new_obj_sha = crate::tools::sha256::hex(new_object);
        if let Some(Json::Obj(artifact)) = substituted_object.get_mut("artifact") {
            artifact.insert("sha256".to_string(), Json::Str(new_obj_sha));
            artifact.insert("bytes".to_string(), Json::Int(new_object.len() as i64));
        }
        let problems =
            bound::recompute_bound_observation(&fixture_ctx, &substituted_object, true, None)
                .problems;
        check(
            "a substituted compiled object with recomputed hashes is refused",
            problems.iter().any(|p| p.contains("object")),
        );
        // Historical-binary manifest validator.
        let store = tmp.join(".bench/historical-binaries");
        fs::create_dir_all(&store).expect("store");
        let blob = b"historical-constructor";
        let blob_sha = crate::tools::sha256::hex(blob);
        let preserved = store.join(&blob_sha);
        write_file(&preserved, blob);
        let manifest = tmp.join("construction-binaries.csv");
        let header: Vec<String> = crate::tools::preserve_binaries::MANIFEST_COLUMNS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let mut base_row = vec![
            "emit".to_string(),
            "arm".to_string(),
            blob_sha.clone(),
            blob.len().to_string(),
            "available-here".to_string(),
            "1".to_string(),
            String::new(),
            "yes".to_string(),
            "yes".to_string(),
            "preserved".to_string(),
        ];
        base_row[6] = format!(".bench/historical-binaries/{blob_sha}");
        let write_manifest = |rows: &[Vec<String>]| {
            let mut all = vec![header.clone()];
            all.extend(rows.iter().cloned());
            write_string(&manifest, &eu::write_csv_crlf(&all));
        };
        write_manifest(&[base_row.clone()]);
        let (ok, problems) =
            crate::tools::preserve_binaries::validate_manifest(&manifest, tmp, Some(&store));
        check("a valid historical-binary manifest validates", ok);
        check(
            "the manifest validator reports no problems for valid rows",
            problems.is_empty(),
        );
        let tampered = base_row.clone();
        write_manifest(&[tampered]);
        write_file(&preserved, b"changed");
        let (ok, _) =
            crate::tools::preserve_binaries::validate_manifest(&manifest, tmp, Some(&store));
        check("a changed preserved binary fails the manifest", !ok);
        let missing = base_row.clone();
        let _ = fs::remove_file(&preserved);
        write_manifest(&[missing]);
        let (ok, _) =
            crate::tools::preserve_binaries::validate_manifest(&manifest, tmp, Some(&store));
        check("a claimed preservation with missing bytes fails", !ok);
        let mut dishonest = base_row.clone();
        dishonest[7] = "no".into();
        dishonest[8] = "yes".into();
        write_manifest(&[dishonest]);
        let (ok, _) =
            crate::tools::preserve_binaries::validate_manifest(&manifest, tmp, Some(&store));
        check(
            "a row that is unavailable but claims retrievable bytes fails",
            !ok,
        );
        let mut malformed = base_row;
        malformed[2] = "not-a-digest".into();
        write_manifest(&[malformed]);
        let (ok, _) =
            crate::tools::preserve_binaries::validate_manifest(&manifest, tmp, Some(&store));
        check("a malformed identity fails the manifest", !ok);
    }

    // Denominator reporting.
    let temp_denom = TempDir::new("selftest-denom");
    {
        let tmp = temp_denom.path();
        let make_state = |name: &str, task: &str, observation: bool, refusal: bool| {
            let directory = tmp.join(name);
            fs::create_dir_all(&directory).expect("state dir");
            if observation {
                write_string(
                    &directory.join("observation.json"),
                    &json::encode(&Json::object([("task", Json::Str(task.into()))])),
                );
            }
            if refusal {
                write_string(
                    &directory.join("refusal.json"),
                    &json::encode(&Json::object([
                        ("task", Json::Str(task.into())),
                        ("reason", Json::Str("no-audited-answer-identity".into())),
                    ])),
                );
            }
        };
        make_state("a_obs", "arm.a.OBS", true, false);
        make_state("a_ref", "arm.a.REF", false, true);
        make_state("a_both", "arm.a.BOTH", true, true);
        let counts = metrics::observation_denominator(&tmp.to_string_lossy(), None);
        check(
            "a superseded refusal beside an observation is not a current refusal",
            counts
                .as_ref()
                .map(|c| {
                    c.get_i64("admitted") == Some(2)
                        && c.get_i64("refused") == Some(1)
                        && c.get_i64("total") == Some(3)
                })
                .unwrap_or(false),
        );
        let split = metrics::observation_denominator(
            &tmp.to_string_lossy(),
            Some(&BTreeSet::from([
                "arm.a.OBS".to_string(),
                "arm.a.REF".to_string(),
            ])),
        );
        check(
            "the denominator splits benchmark rows from extra observations",
            split
                .as_ref()
                .map(|s| {
                    s.get_i64("benchmark_admitted") == Some(1)
                        && s.get_i64("benchmark_refused") == Some(1)
                        && s.get_i64("benchmark_total") == Some(2)
                        && s.get_i64("extra_admitted") == Some(1)
                        && s.get_i64("extra_refused") == Some(0)
                        && s.get_i64("extra_total") == Some(1)
                })
                .unwrap_or(false),
        );
    }

    // Authenticity.
    let temp_auth = TempDir::new("selftest-auth");
    {
        let tmp = temp_auth.path();
        let object_path = tmp.join("object.o");
        write_file(&object_path, b"compiled-object");
        let object_sha = eu::file_sha256(&object_path).unwrap_or_default();
        let empty_map = BTreeMap::new();
        let good = metrics::authenticity_result(
            ctx,
            "t",
            &Json::object([
                ("task", Json::Str("t".into())),
                (
                    "artifact_path",
                    Json::Str(object_path.to_string_lossy().to_string()),
                ),
                ("artifact_sha256", Json::Str(object_sha.clone())),
            ]),
            &empty_map,
            &empty_map,
            &empty_map,
        );
        check(
            "matching artifact bytes authenticate",
            good.get("components")
                .and_then(|c| c.get("artifact"))
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(Json::as_str)
                == Some("yes"),
        );
        let bad = metrics::authenticity_result(
            ctx,
            "t",
            &Json::object([
                ("task", Json::Str("t".into())),
                (
                    "artifact_path",
                    Json::Str(object_path.to_string_lossy().to_string()),
                ),
                ("artifact_sha256", Json::Str("0".repeat(64))),
            ]),
            &empty_map,
            &empty_map,
            &empty_map,
        );
        check(
            "mismatched artifact bytes do not authenticate",
            bad.get("components")
                .and_then(|c| c.get("artifact"))
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(Json::as_str)
                == Some("no"),
        );
        let unknown = metrics::authenticity_result(
            ctx,
            "t",
            &Json::object([
                ("task", Json::Str("t".into())),
                (
                    "artifact_path",
                    Json::Str(tmp.join("absent").to_string_lossy().to_string()),
                ),
            ]),
            &empty_map,
            &empty_map,
            &empty_map,
        );
        check(
            "unavailable bytes are unknown, never yes",
            unknown
                .get("components")
                .and_then(|c| c.get("artifact"))
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(Json::as_str)
                == Some("unknown"),
        );
    }

    // Missing/malformed frozen descriptors, keys and inventory policy.
    let temp_frozen = TempDir::new("selftest-frozen");
    let refused;
    {
        let tmp = temp_frozen.path();
        let good_path = tmp.join("frozen.json");
        write_string(&good_path, &json::encode(&frozen));
        check(
            "kernel loader returns the kernel identity, not the target manifest",
            current_evidence::load_frozen_identities(&good_path, &ctx.root, false, true)
                .map(|ids| ids.get("kernel_environment_sha256") == Some(&kernel))
                .unwrap_or(false)
                && kernel != target,
        );
        let bad_path = tmp.join("bad.json");
        write_string(&bad_path, "{\"schema\": \"sealed-engine-freeze/v1\"}");
        refused =
            current_evidence::load_frozen_identities(&bad_path, &ctx.root, false, true).is_err();
    }
    check("loader refuses a descriptor with no identities", refused);
    let mut missing_kernel_map = BTreeMap::new();
    for name in metrics::EVIDENCE_KEY_COMPONENTS {
        if *name != "kernel" {
            missing_kernel_map.insert((*name).to_string(), Json::Str("a".repeat(64)));
        }
    }
    check(
        "a missing component makes the key unavailable",
        metrics::compute_evidence_key(&Json::Obj(missing_kernel_map), None).0 == "unknown",
    );
    let mut malformed_kernel_map = BTreeMap::new();
    for name in metrics::EVIDENCE_KEY_COMPONENTS {
        malformed_kernel_map.insert(
            (*name).to_string(),
            Json::Str(if *name == "kernel" {
                "XYZ".into()
            } else {
                "a".repeat(64)
            }),
        );
    }
    check(
        "a malformed component makes the key unavailable",
        metrics::compute_evidence_key(&Json::Obj(malformed_kernel_map), None).0 == "unknown",
    );
    check(
        "the recorded-inventory policy is declared",
        ed::inventory_policy_declared(Some(metrics::INVENTORY_POLICY)),
    );
    check(
        "an undeclared or unsupported inventory policy is refused",
        !ed::inventory_policy_declared(None)
            && !ed::inventory_policy_declared(Some("exhaustive-closure")),
    );

    // Withholding protocol v2.
    let temp_withholding = TempDir::new("selftest-withholding");
    {
        let tmp = temp_withholding.path();
        let receipt_path = tmp.join("receipt.md");
        write_file(&receipt_path, b"sealed pilot receipt");
        let good_receipt_sha = eu::file_sha256(&receipt_path).unwrap_or_default();
        let proto_v2 = Json::object([
            ("protocol", Json::Str("target-proof-withholding".into())),
            ("version", Json::Int(2)),
            (
                "withheld_artifacts",
                Json::Arr(vec![
                    Json::Str("human_target_proof".into()),
                    Json::Str("preproved_equivalent_theorem".into()),
                ]),
            ),
        ]);
        let fixture_protocol = tmp.join("protocol.json");
        let make_record = |withheld: Vec<Json>, receipt_sha: &str| {
            Json::object([
                ("task", Json::Str("arm.test.T_CORRECT".into())),
                ("protocol", Json::Str("target-proof-withholding".into())),
                ("protocol_version", Json::Int(2)),
                ("withheld", Json::Arr(withheld)),
                ("verifier", Json::Str("self-test".into())),
                ("run_id", Json::Str("self-test-run".into())),
                (
                    "receipt",
                    Json::Str(receipt_path.to_string_lossy().to_string()),
                ),
                ("receipt_sha256", Json::Str(receipt_sha.to_string())),
                ("sealed_at", Json::Str("2025-01-01T00:00:00Z".into())),
                ("verified", Json::Bool(true)),
            ])
        };
        let human = Json::object([
            ("artifact", Json::Str("human_target_proof".into())),
            ("sha256", Json::Str("a".repeat(64))),
        ]);
        let absent_equiv = Json::object([
            ("artifact", Json::Str("preproved_equivalent_theorem".into())),
            ("absent", Json::Bool(true)),
            (
                "reason",
                Json::Str("no pre-proved equivalent theorem was supplied".into()),
            ),
        ]);
        let (ok, _) = withholding::validate_withholding_record(
            ctx,
            &make_record(vec![human.clone(), absent_equiv.clone()], &good_receipt_sha),
            &proto_v2,
            &fixture_protocol,
        );
        check("an absent pre-proved theorem with a reason is accepted", ok);
        let (ok, reason) = withholding::validate_withholding_record(
            ctx,
            &make_record(
                vec![
                    Json::object([
                        ("artifact", Json::Str("human_target_proof".into())),
                        ("absent", Json::Bool(true)),
                        ("reason", Json::Str("none".into())),
                    ]),
                    absent_equiv.clone(),
                ],
                &good_receipt_sha,
            ),
            &proto_v2,
            &fixture_protocol,
        );
        check(
            "an absent human proof is refused (it must be present)",
            !ok && reason.contains("absent-not-permitted"),
        );
        let (ok, reason) = withholding::validate_withholding_record(
            ctx,
            &make_record(
                vec![
                    human.clone(),
                    Json::object([
                        ("artifact", Json::Str("preproved_equivalent_theorem".into())),
                        ("sha256", Json::Str("a".repeat(64))),
                        ("absent", Json::Bool(true)),
                        ("reason", Json::Str("contradiction".into())),
                    ]),
                ],
                &good_receipt_sha,
            ),
            &proto_v2,
            &fixture_protocol,
        );
        check(
            "a digest plus absent is refused",
            !ok && reason.contains("absent-with-digest"),
        );
        let (ok, reason) = withholding::validate_withholding_record(
            ctx,
            &make_record(
                vec![
                    Json::object([
                        ("artifact", Json::Str("human_target_proof".into())),
                        ("sha256", Json::Str("deadbeef".into())),
                    ]),
                    absent_equiv.clone(),
                ],
                &good_receipt_sha,
            ),
            &proto_v2,
            &fixture_protocol,
        );
        check(
            "a forged (malformed) proof digest is still refused",
            !ok && reason.contains("bad-digest"),
        );
        let (ok, reason) = withholding::validate_withholding_record(
            ctx,
            &make_record(vec![human, absent_equiv], &"b".repeat(64)),
            &proto_v2,
            &fixture_protocol,
        );
        check(
            "a forged receipt digest is still refused",
            !ok && reason.contains("receipt-sha256-mismatch"),
        );
    }

    let failed: Vec<String> = cases
        .iter()
        .filter(|(_, ok)| !ok)
        .map(|(name, _)| name.clone())
        .collect();
    for (name, ok) in &cases {
        println!("self-test {} {name}", if *ok { "ok" } else { "FAIL" });
    }
    if !failed.is_empty() {
        println!("self-test FAILED: {} case(s)", failed.len());
        return 1;
    }
    println!("self-test ok: {} cases", cases.len());
    0
}
