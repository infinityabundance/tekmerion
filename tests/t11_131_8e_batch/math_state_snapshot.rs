//! Ported `tests/test_math_state_snapshot.py` (T11.131.8e).
//!
//! Exercises the native `math_state_snapshot` library and store over bounded
//! temporary stores and the committed policy/image pins. No Python runtime, no
//! network, no HOL/kernel build and no human-proof file is opened.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tekmerion::tools::math_state_snapshot as mss;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

use crate::support::*;

trait JGetExt {
    fn get_bool(&self, key: &str) -> Option<bool>;
    fn get_i64(&self, key: &str) -> Option<i64>;
    fn get_f64(&self, key: &str) -> Option<f64>;
}

impl JGetExt for J {
    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(J::as_bool)
    }
    fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(J::as_i64)
    }
    fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(J::as_f64)
    }
}

/// Python dict/list equality ignores object member order; `J` preserves it, so
/// compare objects order-insensitively for parity with the Python assertions.
fn j_equal(left: &J, right: &J) -> bool {
    match (left, right) {
        (J::Obj(a), J::Obj(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.iter()
                        .find(|(other, _)| other == key)
                        .map(|(_, other)| j_equal(value, other))
                        .unwrap_or(false)
                })
        }
        (J::Arr(a), J::Arr(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| j_equal(x, y))
        }
        (J::IntKeyObj(a), J::IntKeyObj(b)) => {
            a.len() == b.len()
                && a.iter().all(|(key, value)| {
                    b.iter()
                        .find(|(other, _)| other == key)
                        .map(|(_, other)| j_equal(value, other))
                        .unwrap_or(false)
                })
        }
        _ => left == right,
    }
}

fn empty_obj() -> J {
    J::obj(Vec::<(&str, J)>::new())
}

fn j_remove(value: &mut J, key: &str) {
    if let J::Obj(members) = value {
        members.retain(|(k, _)| k != key);
    }
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn write_readonly(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    if path.exists() {
        fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
    }
    fs::write(path, data).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o444)).unwrap();
}

fn isolation_json(env: &Env) -> J {
    J::obj(vec![
        ("env", empty_obj()),
        (
            "scratch_parent",
            J::Str(env.scratch_parent.display().to_string()),
        ),
    ])
}

fn isolation_with(env: &Env, extra: Vec<(&str, J)>) -> J {
    let mut iso = isolation_json(env);
    for (key, value) in extra {
        iso.insert(key, value);
    }
    iso
}

struct Env {
    tmp: TempDir,
    store: mss::SnapshotStore,
    witness: J,
    layers: J,
    fp: J,
    semantic_context: J,
    knowledge_policy: J,
    tier_scope: J,
    assumptions: J,
    dependencies: J,
    scratch_parent: PathBuf,
}

impl Env {
    fn new(tag: &str) -> Env {
        let tmp = TempDir::new(tag);
        let repo = repo_root();
        let store =
            mss::SnapshotStore::new(&tmp.path().join("store"), None, Some(&repo)).expect("store");
        let (witness, layers) = mss::make_demo_fixture(&store, "arm", 3).expect("demo fixture");
        let fp = witness
            .get("kernel_fingerprint")
            .cloned()
            .expect("kernel fingerprint");
        let semantic_context = mss::demo_semantic_context();
        let knowledge_policy = mss::demo_knowledge_policy_development();
        let tier_scope = J::obj(vec![
            ("tier", J::str("development")),
            ("trusted_run_id", J::str("run-dev-1")),
            ("store_scope", J::str("persisted")),
            ("task_id", J::str("task-dev")),
            ("worker_id", J::str("worker-dev")),
        ]);
        let (assumptions, dependencies) = mss::demo_assumptions_and_dependencies();
        let scratch_parent = tmp.path().join("scratch");
        Env {
            tmp,
            store,
            witness,
            layers,
            fp,
            semantic_context,
            knowledge_policy,
            tier_scope,
            assumptions,
            dependencies,
            scratch_parent,
        }
    }

    fn witness_for(&self, layers: &J, assumptions: &J, dependencies: &J) -> J {
        let mut witness = self.witness.clone();
        let digest =
            mss::initial_state_digest(layers, assumptions, dependencies).expect("state digest");
        witness.insert("state_digest", J::Str(digest));
        witness
    }

    fn create_with(
        &self,
        layers: &J,
        semantic_context: &J,
        knowledge_policy: &J,
        tier_scope: &J,
        assumptions: &J,
        dependencies: &J,
        witness: Option<&J>,
    ) -> mss::SnapResult<J> {
        let witness = match witness {
            Some(value) => value.clone(),
            None => self.witness_for(layers, assumptions, dependencies),
        };
        self.store.create_snapshot(
            layers,
            &witness,
            semantic_context,
            knowledge_policy,
            tier_scope,
            assumptions,
            dependencies,
        )
    }

    fn create(&self, layers: &J) -> mss::SnapResult<J> {
        self.create_with(
            layers,
            &self.semantic_context,
            &self.knowledge_policy,
            &self.tier_scope,
            &self.assumptions,
            &self.dependencies,
            None,
        )
    }

    fn create_witness(&self, witness: &J) -> mss::SnapResult<J> {
        self.create_with(
            &self.layers,
            &self.semantic_context,
            &self.knowledge_policy,
            &self.tier_scope,
            &self.assumptions,
            &self.dependencies,
            Some(witness),
        )
    }

    fn create_default(&self) -> J {
        self.create(&self.layers).expect("create default snapshot")
    }

    fn default_digest(&self) -> String {
        self.create_default()
            .get_str("snapshot_digest")
            .expect("digest")
            .to_string()
    }

    fn base_with_requires(&self) -> (J, J, J) {
        let mut layers = self.layers.clone();
        layers
            .get_mut("construction")
            .unwrap()
            .insert(
                "requires",
                J::obj(vec![
                    ("assumptions", J::Arr(vec![J::str("A")])),
                    ("dependencies", J::Arr(vec![J::str("D")])),
                ]),
            );
        let assumptions = J::Arr(vec![mss::assumption_entry(
            "A",
            &J::obj(vec![("assumption", J::str("A"))]),
        )]);
        let dependencies = J::Arr(vec![mss::dependency_entry(
            "D",
            &J::obj(vec![("dependency", J::str("D"))]),
        )]);
        (layers, assumptions, dependencies)
    }
}

fn seal_scope(
    tier: &str,
    run_id: &str,
    task_id: &str,
    worker_id: &str,
    store_scope: &str,
) -> J {
    J::obj(vec![
        ("tier", J::str(tier)),
        ("trusted_run_id", J::str(run_id)),
        ("store_scope", J::str(store_scope)),
        ("task_id", J::str(task_id)),
        ("worker_id", J::str(worker_id)),
    ])
}

#[derive(Clone)]
struct RestoreArgs {
    snapshot_digest: Option<String>,
    current_kernel_fingerprint: J,
    semantic_context: J,
    knowledge_policy: J,
    tier: String,
    trusted_run_id: Option<String>,
    task_id: Option<String>,
    worker_id: Option<String>,
    isolation: Option<J>,
    cold_replay: bool,
    write_verdict: Option<PathBuf>,
}

impl RestoreArgs {
    fn new(env: &Env, digest: Option<&str>) -> RestoreArgs {
        RestoreArgs {
            snapshot_digest: digest.map(str::to_string),
            current_kernel_fingerprint: env.fp.clone(),
            semantic_context: env.semantic_context.clone(),
            knowledge_policy: env.knowledge_policy.clone(),
            tier: "development".to_string(),
            trusted_run_id: Some("run-dev-1".to_string()),
            task_id: Some("task-dev".to_string()),
            worker_id: Some("worker-dev".to_string()),
            isolation: Some(isolation_json(env)),
            cold_replay: false,
            write_verdict: None,
        }
    }
}

fn restore<'a>(
    env: &'a Env,
    args: &'a RestoreArgs,
    firing_control: Option<&'a mut mss::FiringControl>,
    obligation: Option<&'a mut dyn FnMut(&J)>,
) -> mss::SnapResult<J> {
    env.store.restore(mss::RestoreRequest {
        snapshot_digest: args.snapshot_digest.as_deref(),
        current_kernel_fingerprint: &args.current_kernel_fingerprint,
        semantic_context: &args.semantic_context,
        knowledge_policy: &args.knowledge_policy,
        tier: &args.tier,
        trusted_run_id: args.trusted_run_id.as_deref(),
        task_id: args.task_id.as_deref(),
        worker_id: args.worker_id.as_deref(),
        isolation: args.isolation.as_ref(),
        firing_control,
        obligation,
        write_verdict: args.write_verdict.as_deref(),
        cold_replay: args.cold_replay,
    })
}

fn branch_digest(env: &Env, base: &str, content: &J) -> String {
    let changes = J::obj(vec![("construction", content.clone())]);
    env.store
        .branch_snapshot(base, &changes, None, None)
        .expect("branch")
        .get_str("snapshot_digest")
        .expect("branch digest")
        .to_string()
}

fn obj_dir_names(env: &Env) -> BTreeSet<String> {
    fs::read_dir(env.tmp.path().join("store/objects"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                path.file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_string)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn policy_layers_and_committed_image_pins() {
    let env = Env::new("mss-policy");
    let expected: Vec<String> = mss::EXPECTED_LAYERS
        .iter()
        .map(|layer| (*layer).to_string())
        .collect();
    assert_eq!(env.store.layers, expected);
    assert_eq!(env.store.prohibited.theorem_names.len(), 118);
    for arch in ["arm", "x86"] {
        let pins = env.store.image_pins(arch).expect("image pins");
        assert_eq!(pins.get_str("manifest_sha256").unwrap().len(), 64);
        assert_eq!(pins.get_str("image_freeze_digest").unwrap().len(), 64);
    }
    let result = mss::validate_policy_cli().expect("policy summary");
    assert_eq!(result.get_bool("ok"), Some(true));
    assert_eq!(result.get_i64("layer_count"), Some(9));
    let tiers = result.get("tiers").and_then(J::as_arr).expect("tiers");
    assert!(tiers.iter().any(|tier| tier.as_str() == Some("sealed")));
    assert_eq!(result.get_i64("prohibited_theorem_names"), Some(118));
}

#[test]
fn create_content_addressed_immutable_layers() {
    let env = Env::new("mss-create");
    let made = env.create(&env.layers).expect("create");
    let digest = made.get_str("snapshot_digest").unwrap().to_string();
    let manifest = made.get("manifest").unwrap();
    assert_eq!(
        digest,
        sha256::hex(&mss::canonical_json_bytes(manifest))
    );
    let snap_file = env
        .tmp
        .path()
        .join("store/snapshots")
        .join(format!("{digest}.json"));
    assert!(snap_file.is_file());
    assert_eq!(mode_of(&snap_file), 0o444);
    let transition_file = env
        .tmp
        .path()
        .join("store/transitions")
        .join(format!("{digest}.json"));
    assert!(transition_file.is_file());
    assert_eq!(mode_of(&transition_file), 0o444);
    let objects = fs::read_dir(env.tmp.path().join("store/objects"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().extension().and_then(|s| s.to_str()) == Some("json"))
        .count();
    assert_eq!(objects, 9);
    let verified = env.store.verify_snapshot(&digest).expect("verify");
    assert_eq!(verified.get_i64("chain_length"), Some(1));
    assert!(j_equal(
        verified
            .get("layers")
            .unwrap()
            .get("foundational")
            .unwrap()
            .get("entries")
            .unwrap()
            .get("kernel_fingerprint")
            .unwrap(),
        &env.fp
    ));
    assert_eq!(
        verified
            .get("manifest")
            .unwrap()
            .get("creation")
            .unwrap()
            .get_str("source"),
        Some("kernel_replay")
    );
    assert_eq!(
        verified
            .get("manifest")
            .unwrap()
            .get("creation")
            .unwrap()
            .get("image_freeze_digest"),
        env.store
            .image_pins("arm")
            .unwrap()
            .get("image_freeze_digest")
    );
}

#[test]
fn creation_refuses_development_session_deletion_and_target_flags() {
    let env = Env::new("mss-flags");
    for flag in [
        "development_session_deletion",
        "target_specific_knowledge",
        "prohibited_knowledge_included",
    ] {
        let mut witness = env.witness.clone();
        witness.insert(flag, J::Bool(true));
        let error = env.create_witness(&witness).unwrap_err();
        assert!(
            error.reason == "creation-witness-flag"
                || error.reason == "prohibited-creation-flag",
            "{flag}: {}",
            error.reason
        );
    }
    let mut layers = env.layers.clone();
    layers
        .get_mut("adjudication")
        .unwrap()
        .get_mut("entries")
        .unwrap()
        .insert("development_session_deletion", J::Bool(true));
    let error = env.create(&layers).unwrap_err();
    assert_eq!(error.reason, "prohibited-creation-flag");
    let mut layers = env.layers.clone();
    layers
        .get_mut("construction")
        .unwrap()
        .get_mut("entries")
        .unwrap()
        .insert("target_specific_proofs", J::Bool(true));
    let error = env.create(&layers).unwrap_err();
    assert_eq!(error.reason, "prohibited-creation-flag");
}

#[test]
fn creation_refuses_prohibited_theorem_names_and_tokens() {
    let env = Env::new("mss-prohibited");
    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("DEV_B64_EQ", vec!["prohibited-theorem-name"]),
        ("Mont_help", vec!["prohibited-module-name"]),
        (
            "dev_moduli.ml",
            vec!["prohibited-module-name", "prohibited-file-name"],
        ),
        ("Marshal.from_string", vec!["prohibited-token"]),
        (
            "TEKMERION_PRELOADED_IMAGE_MARKER_V1",
            vec!["prohibited-token", "prohibited-file-name"],
        ),
    ];
    for (payload, allowed) in cases {
        let mut layers = env.layers.clone();
        layers
            .get_mut("mathematical-knowledge")
            .unwrap()
            .get_mut("entries")
            .unwrap()
            .insert("bad", J::str(payload));
        let error = env.create(&layers).unwrap_err();
        assert!(
            allowed.contains(&error.reason.as_str()),
            "{payload}: {}",
            error.reason
        );
    }
    let mut witness = env.witness.clone();
    witness.insert("note", J::str("prohibited theorem DEV_B64_EQ"));
    let error = env.create_witness(&witness).unwrap_err();
    assert_eq!(error.reason, "prohibited-theorem-name");
}

#[test]
fn creation_refuses_wrong_image_pins_source_and_build_inputs() {
    let env = Env::new("mss-pins");
    let mut witness = env.witness.clone();
    witness.insert("manifest_sha256", J::str("0".repeat(64)));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-image-pin-mismatch"
    );
    let mut witness = env.witness.clone();
    witness.insert("image_freeze_digest", J::str("0".repeat(64)));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-image-pin-mismatch"
    );
    let mut witness = env.witness.clone();
    witness
        .get_mut("build_inputs")
        .unwrap()
        .insert("toolchain", J::str("tampered"));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-build-inputs-digest-mismatch"
    );
    let recomputed = sha256::hex(&mss::canonical_json_bytes(witness.get("build_inputs").unwrap()));
    witness.insert("build_inputs_digest", J::Str(recomputed));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-build-inputs-pin-mismatch"
    );
    let mut witness = env.witness.clone();
    witness.insert("source", J::str("development_session"));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-source-refused"
    );
    let mut witness = env.witness.clone();
    witness.insert("protocol", J::str("forged"));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-witness-protocol"
    );
}

#[test]
fn creation_requires_kernel_fingerprint_and_state_digest_binding() {
    let env = Env::new("mss-binding");
    let mut layers = env.layers.clone();
    j_remove(
        layers
            .get_mut("foundational")
            .unwrap()
            .get_mut("entries")
            .unwrap(),
        "kernel_fingerprint",
    );
    assert_eq!(
        env.create(&layers).unwrap_err().reason,
        "foundational-fingerprint-missing"
    );
    let mut layers = env.layers.clone();
    {
        let fingerprint = layers
            .get_mut("foundational")
            .unwrap()
            .get_mut("entries")
            .unwrap()
            .get_mut("kernel_fingerprint")
            .unwrap();
        let constants = fingerprint.get_i64("constants").unwrap();
        fingerprint.insert("constants", J::Int(constants + 1));
    }
    assert_eq!(
        env.create(&layers).unwrap_err().reason,
        "foundational-fingerprint-mismatch"
    );
    let mut witness = env.witness.clone();
    witness
        .get_mut("kernel_fingerprint")
        .unwrap()
        .insert("axioms_sha256", J::str("not-hex"));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "kernel-fingerprint-digest"
    );
    let mut witness = env.witness.clone();
    witness.insert("state_digest", J::str("0".repeat(64)));
    assert_eq!(
        env.create_witness(&witness).unwrap_err().reason,
        "creation-state-digest-mismatch"
    );
}

#[test]
fn creation_requires_approved_witness_and_layer_requires_declarations() {
    let env = Env::new("mss-requires");
    let mut witness = env.witness.clone();
    witness.insert("source", J::str("approved_deterministic_build"));
    let made = env.create_witness(&witness).expect("approved build");
    assert_eq!(
        made.get("manifest")
            .unwrap()
            .get("creation")
            .unwrap()
            .get_str("source"),
        Some("approved_deterministic_build")
    );
    let (layers, assumptions, dependencies) = env.base_with_requires();
    let made = env
        .create_with(
            &layers,
            &env.semantic_context,
            &env.knowledge_policy,
            &env.tier_scope,
            &assumptions,
            &dependencies,
            None,
        )
        .expect("requires satisfied");
    assert_eq!(
        made.get("manifest").unwrap().get("assumptions"),
        Some(&assumptions)
    );
    let empty = J::Arr(Vec::new());
    let error = env
        .create_with(
            &layers,
            &env.semantic_context,
            &env.knowledge_policy,
            &env.tier_scope,
            &assumptions,
            &empty,
            None,
        )
        .unwrap_err();
    assert_eq!(error.reason, "layer-requires-missing-dependency");
    let error = env
        .create_with(
            &layers,
            &env.semantic_context,
            &env.knowledge_policy,
            &env.tier_scope,
            &empty,
            &dependencies,
            None,
        )
        .unwrap_err();
    assert_eq!(error.reason, "layer-requires-missing-assumption");
}

#[test]
fn restore_verifies_and_records_kernel_fingerprint() {
    let env = Env::new("mss-restore");
    let digest = env.default_digest();
    let fp = env.fp.clone();
    let definitions = env.fp.get_str("definitions_table_digest").unwrap().to_string();
    let mut seen_digest: Option<String> = None;
    let mut obligation_called = false;
    let out_path = env.tmp.path().join("verdict.json");
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.write_verdict = Some(out_path.clone());
    let verdict = {
        let mut obligation = |verdict: &J| {
            obligation_called = true;
            assert_eq!(verdict.get("kernel_fingerprint"), Some(&fp));
            assert_eq!(
                verdict.get_str("definitions_table_digest"),
                Some(definitions.as_str())
            );
            assert_eq!(
                verdict.get_bool("kernel_fingerprint_verified_before_obligation"),
                Some(true)
            );
            assert_eq!(verdict.get_bool("parent_state_unchanged"), Some(true));
            seen_digest = verdict.get_str("snapshot_digest").map(str::to_string);
        };
        restore(&env, &args, None, Some(&mut obligation)).expect("restore")
    };
    assert!(obligation_called);
    assert_eq!(verdict.get_str("status"), Some("restored"));
    assert_eq!(verdict.get_bool("obligation_started"), Some(true));
    assert_eq!(verdict.get("kernel_fingerprint"), Some(&env.fp));
    assert_eq!(
        verdict.get_str("definitions_table_digest"),
        Some(definitions.as_str())
    );
    assert_eq!(seen_digest.as_deref(), Some(digest.as_str()));
    let written = parse_j_file(&out_path);
    assert!(j_equal(
        written.get("kernel_fingerprint").unwrap(),
        &env.fp
    ));
    assert_eq!(written.get_str("snapshot_digest"), Some(digest.as_str()));
    let isolation = verdict.get("isolation").unwrap();
    assert_eq!(isolation.get_str("environment"), Some("clean"));
    assert!(isolation
        .get_str("scratch")
        .map(|value| !value.is_empty())
        .unwrap_or(false));
}

#[test]
fn restore_refuses_kernel_fingerprint_mismatch_before_obligation() {
    let env = Env::new("mss-fp-mismatch");
    let digest = env.default_digest();
    let called = Cell::new(0u32);
    let mut fingerprints = Vec::new();
    for (field, delta) in [
        ("constants", 1i64),
        ("axioms", 1i64),
        ("definitions", 1i64),
    ] {
        let mut fp = env.fp.clone();
        let value = fp.get_i64(field).unwrap();
        fp.insert(field, J::Int(value + delta));
        fingerprints.push(fp);
    }
    for field in [
        "constants_sha256",
        "axioms_sha256",
        "definitions_table_digest",
    ] {
        let mut fp = env.fp.clone();
        fp.insert(field, J::Str("0".repeat(64)));
        fingerprints.push(fp);
    }
    for fp in fingerprints {
        let mut args = RestoreArgs::new(&env, Some(&digest));
        args.current_kernel_fingerprint = fp;
        let mut obligation = |_verdict: &J| {
            called.set(called.get() + 1);
        };
        let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
        assert_eq!(error.reason, "kernel-fingerprint-mismatch");
        assert_eq!(called.get(), 0);
    }
}

#[test]
fn restore_refuses_modified_snapshot_layer_manifest_and_transition() {
    let env = Env::new("mss-tamper");
    let made = env.create_default();
    let digest = made.get_str("snapshot_digest").unwrap().to_string();
    let snap_file = env
        .tmp
        .path()
        .join("store/snapshots")
        .join(format!("{digest}.json"));
    fs::set_permissions(&snap_file, fs::Permissions::from_mode(0o644)).unwrap();
    let raw = fs::read(&snap_file).unwrap();
    let mut tampered = raw.clone();
    tampered.push(b' ');
    fs::write(&snap_file, &tampered).unwrap();
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&digest)),
        None,
        None,
    )
    .unwrap_err();
    assert!(
        error.reason == "snapshot-writable" || error.reason == "snapshot-hash-mismatch",
        "{}",
        error.reason
    );
    fs::set_permissions(&snap_file, fs::Permissions::from_mode(0o444)).unwrap();
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&digest)),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "snapshot-hash-mismatch");
    write_readonly(&snap_file, &raw);

    let tmp2 = TempDir::new("mss-tamper2");
    let store2 =
        mss::SnapshotStore::new(&tmp2.path().join("store"), None, Some(&repo_root())).unwrap();
    let (witness2, layers2) = mss::make_demo_fixture(&store2, "arm", 2).unwrap();
    let made2 = store2
        .create_snapshot(
            &layers2,
            &witness2,
            &env.semantic_context,
            &env.knowledge_policy,
            &env.tier_scope,
            &env.assumptions,
            &env.dependencies,
        )
        .unwrap();
    let made2_digest = made2.get_str("snapshot_digest").unwrap().to_string();
    let layer_digest = made2
        .get("layer_digests")
        .unwrap()
        .get_str("semantic")
        .unwrap()
        .to_string();
    let layer_file = tmp2
        .path()
        .join("store/objects")
        .join(format!("{layer_digest}.json"));
    fs::set_permissions(&layer_file, fs::Permissions::from_mode(0o644)).unwrap();
    let mut layer_bytes = fs::read(&layer_file).unwrap();
    layer_bytes.push(b'\n');
    fs::write(&layer_file, &layer_bytes).unwrap();
    let error = store2.verify_snapshot(&made2_digest).unwrap_err();
    assert!(
        error.reason == "layer-object-writable" || error.reason == "layer-object-hash-mismatch",
        "{}",
        error.reason
    );
    fs::set_permissions(&layer_file, fs::Permissions::from_mode(0o444)).unwrap();
    let error = store2.verify_snapshot(&made2_digest).unwrap_err();
    assert_eq!(error.reason, "layer-object-hash-mismatch");

    let transition_file = env
        .tmp
        .path()
        .join("store/transitions")
        .join(format!("{digest}.json"));
    fs::set_permissions(&transition_file, fs::Permissions::from_mode(0o644)).unwrap();
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&digest)),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "transition-writable");
    fs::set_permissions(&transition_file, fs::Permissions::from_mode(0o444)).unwrap();
    fs::remove_file(&transition_file).unwrap();
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&digest)),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "transition-missing");
}

#[test]
fn forged_snapshot_and_forged_witness_refused() {
    let env = Env::new("mss-forged");
    let made = env.create_default();
    let digest = made.get_str("snapshot_digest").unwrap().to_string();
    let manifest = made.get("manifest").unwrap().clone();
    let _old_digest = manifest
        .get("layers")
        .unwrap()
        .get("semantic")
        .unwrap()
        .get_str("digest")
        .unwrap()
        .to_string();
    let verified = env.store.verify_snapshot(&digest).unwrap();
    let mut content = verified
        .get("layers")
        .unwrap()
        .get("semantic")
        .unwrap()
        .clone();
    content
        .get_mut("entries")
        .unwrap()
        .insert("forged", J::obj(vec![("value", J::str("changed"))]));
    let raw = mss::canonical_json_bytes(&content);
    let new_layer_digest = sha256::hex(&raw);
    write_readonly(
        &env.tmp
            .path()
            .join("store/objects")
            .join(format!("{new_layer_digest}.json")),
        &raw,
    );
    let mut manifest_forged = manifest.clone();
    *manifest_forged
        .get_mut("layers")
        .unwrap()
        .get_mut("semantic")
        .unwrap() = J::obj(vec![
        ("digest", J::Str(new_layer_digest)),
        ("schema", J::str(mss::LAYER_SCHEMA)),
        ("bytes", J::Int(raw.len() as i64)),
    ]);
    let forged_digest = sha256::hex(&mss::canonical_json_bytes(&manifest_forged));
    write_readonly(
        &env.tmp
            .path()
            .join("store/snapshots")
            .join(format!("{forged_digest}.json")),
        &mss::canonical_json_bytes(&manifest_forged),
    );
    let transition = J::obj(vec![
        ("protocol", J::str(mss::TRANSITION_PROTOCOL)),
        ("version", J::Int(mss::TRANSITION_VERSION)),
        ("schema", J::str(mss::TRANSITION_SCHEMA)),
        ("kind", J::str("create")),
        ("rule", J::str("create-root/v1")),
        ("before", J::Null),
        ("inputs", J::Arr(Vec::new())),
        ("snapshot_digest", J::Str(forged_digest.clone())),
    ]);
    write_readonly(
        &env.tmp
            .path()
            .join("store/transitions")
            .join(format!("{forged_digest}.json")),
        &mss::canonical_json_bytes(&transition),
    );
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&forged_digest)),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "creation-state-digest-mismatch");

    let mut witness = env.witness.clone();
    witness.insert("manifest_sha256", J::str("f".repeat(64)));
    let mut manifest2 = made.get("manifest").unwrap().clone();
    {
        let creation = manifest2.get_mut("creation").unwrap();
        creation.insert("witness", witness.clone());
        creation.insert(
            "manifest_sha256",
            witness.get("manifest_sha256").unwrap().clone(),
        );
        creation.insert(
            "witness_digest",
            J::Str(sha256::hex(&mss::canonical_json_bytes(&witness))),
        );
    }
    let forged2 = sha256::hex(&mss::canonical_json_bytes(&manifest2));
    write_readonly(
        &env.tmp
            .path()
            .join("store/snapshots")
            .join(format!("{forged2}.json")),
        &mss::canonical_json_bytes(&manifest2),
    );
    let mut transition2 = transition.clone();
    transition2.insert("snapshot_digest", J::Str(forged2.clone()));
    write_readonly(
        &env.tmp
            .path()
            .join("store/transitions")
            .join(format!("{forged2}.json")),
        &mss::canonical_json_bytes(&transition2),
    );
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&forged2)),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "creation-image-pin-mismatch");

    let mut manifest3 = made.get("manifest").unwrap().clone();
    {
        let deps = manifest3
            .get_mut("dependencies")
            .unwrap()
            .as_arr_mut()
            .unwrap();
        deps[0].insert("digest", J::str("a".repeat(64)));
    }
    let forged3 = sha256::hex(&mss::canonical_json_bytes(&manifest3));
    write_readonly(
        &env.tmp
            .path()
            .join("store/snapshots")
            .join(format!("{forged3}.json")),
        &mss::canonical_json_bytes(&manifest3),
    );
    let mut transition3 = transition.clone();
    transition3.insert("snapshot_digest", J::Str(forged3.clone()));
    write_readonly(
        &env.tmp
            .path()
            .join("store/transitions")
            .join(format!("{forged3}.json")),
        &mss::canonical_json_bytes(&transition3),
    );
    let error = restore(
        &env,
        &RestoreArgs::new(&env, Some(&forged3)),
        None,
        None,
    )
    .unwrap_err();
    assert_eq!(error.reason, "creation-state-digest-mismatch");
    let restored = restore(
        &env,
        &RestoreArgs::new(&env, Some(&digest)),
        None,
        None,
    )
    .unwrap();
    assert_eq!(restored.get_str("snapshot_digest"), Some(digest.as_str()));
}

#[test]
fn restore_refuses_cross_policy_and_cross_task() {
    let env = Env::new("mss-cross");
    let digest = env.default_digest();
    let called = Cell::new(0u32);

    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.knowledge_policy.insert("mode", J::str("production"));
    let mut obligation = |_verdict: &J| {
        called.set(called.get() + 1);
    };
    let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
    assert_eq!(error.reason, "knowledge-policy-mismatch");

    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.semantic_context.insert("id", J::str("different-context"));
    let mut obligation = |_verdict: &J| {
        called.set(called.get() + 1);
    };
    let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
    assert_eq!(error.reason, "semantic-context-mismatch");

    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.task_id = Some("task-other".to_string());
    let mut obligation = |_verdict: &J| {
        called.set(called.get() + 1);
    };
    let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
    assert_eq!(error.reason, "cross-task-restore-refused");

    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.tier = "production".to_string();
    let mut obligation = |_verdict: &J| {
        called.set(called.get() + 1);
    };
    let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
    assert_eq!(error.reason, "tier-mismatch");

    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.worker_id = Some("worker-other".to_string());
    let mut obligation = |_verdict: &J| {
        called.set(called.get() + 1);
    };
    let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
    assert_eq!(error.reason, "cross-worker-restore-refused");
    assert_eq!(called.get(), 0);
}

#[test]
fn branch_is_cheap_and_diff_reports_layer_changes() {
    let env = Env::new("mss-branch");
    let base = env.default_digest();
    let objects_before = obj_dir_names(&env);
    let parent_content = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .clone();
    let mut content = parent_content.clone();
    content
        .get_mut("entries")
        .unwrap()
        .insert("new_fact", J::obj(vec![("value", J::Int(42))]));
    let changes = J::obj(vec![("construction", content.clone())]);
    let branch = env
        .store
        .branch_or_fork(&base, &changes, None, None)
        .unwrap();
    let branch_digest = branch.get_str("snapshot_digest").unwrap().to_string();
    let branched = env
        .store
        .branch_snapshot(&base, &changes, None, None)
        .unwrap();
    assert_eq!(
        branched.get_str("snapshot_digest"),
        Some(branch_digest.as_str())
    );
    let objects_after = obj_dir_names(&env);
    assert_eq!(objects_after.difference(&objects_before).count(), 1);
    let branch_verified = env.store.verify_snapshot(&branch_digest).unwrap();
    assert_eq!(
        branch_verified
            .get("manifest")
            .unwrap()
            .get_str("parent"),
        Some(base.as_str())
    );
    assert_eq!(
        branch_verified
            .get("manifest")
            .unwrap()
            .get("layers")
            .unwrap()
            .get("semantic"),
        env.store
            .verify_snapshot(&base)
            .unwrap()
            .get("manifest")
            .unwrap()
            .get("layers")
            .unwrap()
            .get("semantic")
    );
    let diff = env.store.diff(&base, &branch_digest).unwrap();
    let changed_layers: Vec<&str> = diff
        .get("changed_layers")
        .unwrap()
        .as_arr()
        .unwrap()
        .iter()
        .filter_map(J::as_str)
        .collect();
    assert_eq!(changed_layers, vec!["construction"]);
    assert_eq!(
        diff.get("layers")
            .unwrap()
            .get("semantic")
            .unwrap()
            .get_str("status"),
        Some("same")
    );
    let changes_list = diff
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .get("changes")
        .unwrap()
        .as_arr()
        .unwrap();
    assert!(changes_list
        .iter()
        .any(|item| item.get_str("path").unwrap_or("").contains("new_fact")));
    assert_eq!(
        diff.get("metadata_equal")
            .unwrap()
            .get_bool("semantic_context"),
        Some(true)
    );
    assert_eq!(
        diff.get("assumptions").unwrap().get_bool("equal"),
        Some(true)
    );
}

#[test]
fn branch_refuses_invalid_layer_and_missing_declarations() {
    let env = Env::new("mss-branch-refuse");
    let base = env.default_digest();
    let empty = J::obj(Vec::<(&str, J)>::new());
    let error = env
        .store
        .branch_snapshot(&base, &empty, None, None)
        .unwrap_err();
    assert_eq!(error.reason, "branch-empty-changes");
    let invalid = J::obj(vec![(
        "no-such-layer",
        J::obj(vec![("a", J::Int(1))]),
    )]);
    let error = env
        .store
        .branch_snapshot(&base, &invalid, None, None)
        .unwrap_err();
    assert_eq!(error.reason, "branch-layer-name");
    let mut content = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .clone();
    content.insert(
        "requires",
        J::obj(vec![
            ("assumptions", J::Arr(vec![J::str("UNDECLARED")])),
            ("dependencies", J::Arr(Vec::new())),
        ]),
    );
    let changes = J::obj(vec![("construction", content)]);
    let error = env
        .store
        .branch_snapshot(&base, &changes, None, None)
        .unwrap_err();
    assert_eq!(error.reason, "layer-requires-missing-assumption");
}

#[test]
fn rollback_and_ancestor_check() {
    let env = Env::new("mss-rollback");
    let base = env.default_digest();
    let mut content = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .clone();
    content
        .get_mut("entries")
        .unwrap()
        .insert("temporary", J::obj(vec![("value", J::Bool(true))]));
    let branch = branch_digest(&env, &base, &content);
    let rolled = env.store.rollback(&branch, &base).unwrap();
    let rolled_digest = rolled.get_str("snapshot_digest").unwrap().to_string();
    let replayed = env.store.deterministic_replay(&rolled_digest).unwrap();
    assert_eq!(
        replayed.get("manifest").unwrap().get_str("parent"),
        Some(branch.as_str())
    );
    assert_eq!(
        replayed.get("manifest").unwrap().get("layers"),
        env.store
            .verify_snapshot(&base)
            .unwrap()
            .get("manifest")
            .unwrap()
            .get("layers")
    );
    assert!(replayed
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .get("entries")
        .unwrap()
        .get("temporary")
        .is_none());
    assert_eq!(
        replayed.get("replayed_snapshots").unwrap().as_arr().unwrap().len(),
        3
    );
    let error = env.store.rollback(&base, &branch).unwrap_err();
    assert_eq!(error.reason, "rollback-not-ancestor");
}

#[test]
fn merge_disjoint_changes_and_requires() {
    let env = Env::new("mss-merge-disjoint");
    let (layers, assumptions, dependencies) = env.base_with_requires();
    let base = env
        .create_with(
            &layers,
            &env.semantic_context,
            &env.knowledge_policy,
            &env.tier_scope,
            &assumptions,
            &dependencies,
            None,
        )
        .unwrap()
        .get_str("snapshot_digest")
        .unwrap()
        .to_string();
    let base_content = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .clone();
    let mut left_content = base_content.clone();
    left_content
        .get_mut("entries")
        .unwrap()
        .insert("left_fact", J::obj(vec![("value", J::str("L"))]));
    let mut right_content = base_content.clone();
    right_content
        .get_mut("entries")
        .unwrap()
        .insert("right_fact", J::obj(vec![("value", J::str("R"))]));
    let left = env
        .store
        .branch_snapshot(
            &base,
            &J::obj(vec![("construction", left_content)]),
            Some(&assumptions),
            Some(&dependencies),
        )
        .unwrap()
        .get_str("snapshot_digest")
        .unwrap()
        .to_string();
    let right = env
        .store
        .branch_snapshot(
            &base,
            &J::obj(vec![("construction", right_content)]),
            Some(&assumptions),
            Some(&dependencies),
        )
        .unwrap()
        .get_str("snapshot_digest")
        .unwrap()
        .to_string();
    let merged = env.store.merge(&base, &left, &right).unwrap();
    let merged_digest = merged.get_str("snapshot_digest").unwrap().to_string();
    let replayed = env.store.deterministic_replay(&merged_digest).unwrap();
    let entries = replayed
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .get("entries")
        .unwrap();
    assert_eq!(
        entries.get("left_fact").and_then(|v| v.get_str("value")),
        Some("L")
    );
    assert_eq!(
        entries.get("right_fact").and_then(|v| v.get_str("value")),
        Some("R")
    );
    assert!(j_equal(
        replayed.get("manifest").unwrap().get("assumptions").unwrap(),
        &assumptions
    ));
    assert!(j_equal(
        replayed.get("manifest").unwrap().get("dependencies").unwrap(),
        &dependencies
    ));
    assert_eq!(
        replayed.get("sidecar").unwrap().get_str("kind"),
        Some("merge")
    );
    let verdict = restore(
        &env,
        &RestoreArgs::new(&env, Some(&merged_digest)),
        None,
        None,
    )
    .unwrap();
    assert_eq!(verdict.get_str("status"), Some("restored"));
}

#[test]
fn merge_conflicts_and_assumption_dependency_incompatibility() {
    let env = Env::new("mss-merge-conflict");
    let (layers, assumptions, dependencies) = env.base_with_requires();
    let base = env
        .create_with(
            &layers,
            &env.semantic_context,
            &env.knowledge_policy,
            &env.tier_scope,
            &assumptions,
            &dependencies,
            None,
        )
        .unwrap()
        .get_str("snapshot_digest")
        .unwrap()
        .to_string();
    let base_content = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .clone();
    let mut left_content = base_content.clone();
    left_content
        .get_mut("entries")
        .unwrap()
        .insert("conflict", J::obj(vec![("value", J::str("L"))]));
    let mut right_content = base_content.clone();
    right_content
        .get_mut("entries")
        .unwrap()
        .insert("conflict", J::obj(vec![("value", J::str("R"))]));
    let branch = |content: &J, assumptions: &J, dependencies: &J| -> String {
        let changes = J::obj(vec![("construction", content.clone())]);
        env.store
            .branch_snapshot(&base, &changes, Some(assumptions), Some(dependencies))
            .unwrap()
            .get_str("snapshot_digest")
            .unwrap()
            .to_string()
    };
    let left = branch(&left_content, &assumptions, &dependencies);
    let right = branch(&right_content, &assumptions, &dependencies);
    let error = env.store.merge(&base, &left, &right).unwrap_err();
    assert_eq!(error.reason, "merge-conflict");

    let mut left_assumptions = assumptions.clone();
    if let J::Arr(items) = &mut left_assumptions {
        items.push(mss::assumption_entry(
            "X",
            &J::obj(vec![("version", J::Int(1))]),
        ));
    }
    let mut right_assumptions = assumptions.clone();
    if let J::Arr(items) = &mut right_assumptions {
        items.push(mss::assumption_entry(
            "X",
            &J::obj(vec![("version", J::Int(2))]),
        ));
    }
    let left2 = branch(&left_content, &left_assumptions, &dependencies);
    let right2 = branch(&right_content, &right_assumptions, &dependencies);
    let error = env.store.merge(&base, &left2, &right2).unwrap_err();
    assert_eq!(error.reason, "merge-assumption-conflict");

    let mut left_deps = dependencies.clone();
    if let J::Arr(items) = &mut left_deps {
        items.push(mss::dependency_entry(
            "E",
            &J::obj(vec![("version", J::Int(1))]),
        ));
    }
    let mut right_deps = dependencies.clone();
    if let J::Arr(items) = &mut right_deps {
        items.push(mss::dependency_entry(
            "E",
            &J::obj(vec![("version", J::Int(2))]),
        ));
    }
    let left3 = branch(&left_content, &assumptions, &left_deps);
    let right3 = branch(&right_content, &assumptions, &right_deps);
    let error = env.store.merge(&base, &left3, &right3).unwrap_err();
    assert_eq!(error.reason, "merge-dependency-conflict");

    let mut content_bad = base_content.clone();
    content_bad.insert(
        "requires",
        J::obj(vec![
            ("assumptions", J::Arr(vec![J::str("A")])),
            ("dependencies", J::Arr(vec![J::str("D")])),
        ]),
    );
    let empty_deps = J::Arr(Vec::new());
    let error = env
        .store
        .branch_snapshot(
            &base,
            &J::obj(vec![("construction", content_bad)]),
            Some(&assumptions),
            Some(&empty_deps),
        )
        .unwrap_err();
    assert_eq!(error.reason, "layer-requires-missing-dependency");

    let mut removed_content = base_content.clone();
    removed_content.insert(
        "requires",
        J::obj(vec![
            ("assumptions", J::Arr(vec![J::str("A")])),
            ("dependencies", J::Arr(Vec::new())),
        ]),
    );
    let removed_decl = match &dependencies {
        J::Arr(items) => J::Arr(
            items
                .iter()
                .filter(|item| item.get_str("id") != Some("D"))
                .cloned()
                .collect(),
        ),
        _ => panic!("dependencies array"),
    };
    let left4 = branch(&removed_content, &assumptions, &removed_decl);
    let right4 = branch(&base_content, &assumptions, &dependencies);
    let merged4 = env.store.merge(&base, &left4, &right4).unwrap();
    let merged4_digest = merged4.get_str("snapshot_digest").unwrap().to_string();
    let restored4 = env.store.verify_snapshot(&merged4_digest).unwrap();
    assert!(
        restored4
            .get("layers")
            .unwrap()
            .get("construction")
            .unwrap()
            .get("requires")
            .unwrap()
            .get("dependencies")
            .unwrap()
            .as_arr()
            .unwrap()
            .is_empty()
    );
    let dependency_ids: Vec<&str> = restored4
        .get("manifest")
        .unwrap()
        .get("dependencies")
        .unwrap()
        .as_arr()
        .unwrap()
        .iter()
        .filter_map(|item| item.get_str("id"))
        .collect();
    assert!(dependency_ids.is_empty());
    let verdict = restore(
        &env,
        &RestoreArgs::new(&env, Some(&merged4_digest)),
        None,
        None,
    )
    .unwrap();
    assert_eq!(verdict.get_str("status"), Some("restored"));
}

#[test]
fn deterministic_replay_chain_and_tampered_transition() {
    let env = Env::new("mss-replay");
    let base = env.default_digest();
    let mut content = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .clone();
    content
        .get_mut("entries")
        .unwrap()
        .insert("branch", J::obj(vec![("value", J::Int(1))]));
    let branch = branch_digest(&env, &base, &content);
    let mut right_content = content.clone();
    right_content
        .get_mut("entries")
        .unwrap()
        .insert("right", J::obj(vec![("value", J::Int(2))]));
    let right = branch_digest(&env, &base, &right_content);
    let merged = env
        .store
        .merge(&base, &branch, &right)
        .unwrap()
        .get_str("snapshot_digest")
        .unwrap()
        .to_string();
    let replay1 = env.store.deterministic_replay(&merged).unwrap();
    let replay2 = env.store.deterministic_replay(&merged).unwrap();
    assert_eq!(replay1.get("manifest"), replay2.get("manifest"));
    assert_eq!(replay1.get_str("snapshot_digest"), Some(merged.as_str()));
    assert_eq!(
        replay1.get("sidecar").unwrap().get_str("kind"),
        Some("merge")
    );
    assert_eq!(
        replay1.get("replayed_snapshots").unwrap().as_arr().unwrap().len(),
        4
    );
    let state1 = env.store.state_digest(
        &merged,
        replay1.get("manifest").unwrap(),
        replay1.get("layers").unwrap(),
    );
    let state2 = env.store.state_digest(
        &merged,
        replay2.get("manifest").unwrap(),
        replay2.get("layers").unwrap(),
    );
    assert_eq!(state1, state2);

    let transition_file = env
        .tmp
        .path()
        .join("store/transitions")
        .join(format!("{branch}.json"));
    let mut sidecar = parse_j_file(&transition_file);
    let base_construction_digest = env
        .store
        .verify_snapshot(&base)
        .unwrap()
        .get("manifest")
        .unwrap()
        .get("layers")
        .unwrap()
        .get("construction")
        .unwrap()
        .get_str("digest")
        .unwrap()
        .to_string();
    sidecar
        .get_mut("layer_replaced")
        .unwrap()
        .insert("construction", J::Str(base_construction_digest));
    write_readonly(&transition_file, &mss::canonical_json_bytes(&sidecar));
    let error = env.store.verify_snapshot(&branch).unwrap_err();
    assert!(
        error.reason == "branch-layer-mismatch" || error.reason == "branch-replay-mismatch",
        "{}",
        error.reason
    );
    assert!(restore(
        &env,
        &RestoreArgs::new(&env, Some(&merged)),
        None,
        None
    )
    .is_err());
}

#[test]
fn parent_state_mutation_refused() {
    let env = Env::new("mss-parent");
    let digest = env.default_digest();
    let calls = Cell::new(0u32);
    let seq = Cell::new(0u32);
    env.store.set_store_fingerprint_hook_for_test(move || {
        let next = seq.get() + 1;
        seq.set(next);
        format!("fingerprint-{next}")
    });
    let args = RestoreArgs::new(&env, Some(&digest));
    let error = {
        let mut obligation = |_verdict: &J| {
            calls.set(calls.get() + 1);
        };
        restore(&env, &args, None, Some(&mut obligation)).unwrap_err()
    };
    env.store.clear_store_fingerprint_hook_for_test();
    assert_eq!(error.reason, "parent-state-mutated");
    assert_eq!(calls.get(), 0);
    let verdict = restore(&env, &args, None, None).unwrap();
    assert_eq!(verdict.get_str("status"), Some("restored"));
}

#[test]
fn sealed_admitted_reserve_ephemeral_same_run_only() {
    let env = Env::new("mss-sealed");
    let sealed_kp = mss::demo_knowledge_policy_sealed();
    for tier in ["admitted", "reserve", "sealed"] {
        let scope = seal_scope(tier, "run-1", "task-sealed", "worker-1", "ephemeral-same-run");
        let mut persisted = scope.clone();
        persisted.insert("store_scope", J::str("persisted"));
        let error = env
            .create_with(
                &env.layers,
                &env.semantic_context,
                &sealed_kp,
                &persisted,
                &env.assumptions,
                &env.dependencies,
                None,
            )
            .unwrap_err();
        assert_eq!(error.reason, "persisted-snapshot-refused-for-tier");
        let made = env
            .create_with(
                &env.layers,
                &env.semantic_context,
                &sealed_kp,
                &scope,
                &env.assumptions,
                &env.dependencies,
                None,
            )
            .unwrap();
        let digest = made.get_str("snapshot_digest").unwrap().to_string();
        let restore_args = |run_id: &str, task_id: &str, worker_id: &str, tier_name: &str| {
            let mut args = RestoreArgs::new(&env, Some(&digest));
            args.knowledge_policy = sealed_kp.clone();
            args.tier = tier_name.to_string();
            args.trusted_run_id = Some(run_id.to_string());
            args.task_id = Some(task_id.to_string());
            args.worker_id = Some(worker_id.to_string());
            args
        };
        let verdict = restore(
            &env,
            &restore_args("run-1", "task-sealed", "worker-1", tier),
            None,
            None,
        )
        .unwrap();
        assert_eq!(verdict.get_str("status"), Some("restored"));
        let error = restore(
            &env,
            &restore_args("run-2", "task-sealed", "worker-1", tier),
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(error.reason, "earlier-run-snapshot-refused");
        let error = restore(
            &env,
            &restore_args("run-1", "task-other", "worker-1", tier),
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(error.reason, "cross-task-restore-refused");
        let error = restore(
            &env,
            &restore_args("run-1", "task-sealed", "worker-other", tier),
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(error.reason, "cross-worker-restore-refused");
        let other_tier = if tier != "reserve" { "reserve" } else { "sealed" };
        let error = restore(
            &env,
            &restore_args("run-1", "task-sealed", "worker-1", other_tier),
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(error.reason, "tier-mismatch");
    }
}

#[test]
fn development_persisted_snapshot_refused_in_sealed_tier() {
    let env = Env::new("mss-dev-sealed");
    let digest = env.default_digest();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.knowledge_policy = mss::demo_knowledge_policy_sealed();
    args.tier = "sealed".to_string();
    args.trusted_run_id = Some("run-1".to_string());
    args.task_id = Some("task-dev".to_string());
    args.worker_id = Some("worker-dev".to_string());
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "tier-mismatch");
}

#[test]
fn cold_replay_allowed_and_persisted_snapshot_used_false() {
    let env = Env::new("mss-cold");
    let sealed_kp = mss::demo_knowledge_policy_sealed();
    let mut seen_status: Option<String> = None;
    let mut args = RestoreArgs::new(&env, None);
    args.cold_replay = true;
    args.tier = "sealed".to_string();
    args.knowledge_policy = sealed_kp.clone();
    args.task_id = Some("task-sealed".to_string());
    args.worker_id = Some("worker-1".to_string());
    let verdict = {
        let mut obligation = |verdict: &J| {
            seen_status = verdict.get_str("status").map(str::to_string);
        };
        restore(&env, &args, None, Some(&mut obligation)).unwrap()
    };
    assert_eq!(verdict.get_str("status"), Some("cold_replay"));
    assert_eq!(verdict.get_bool("persisted_snapshot_used"), Some(false));
    assert_eq!(verdict.get_bool("obligation_started"), Some(true));
    assert_eq!(seen_status.as_deref(), Some("cold_replay"));
    let mut args2 = RestoreArgs::new(&env, None);
    args2.cold_replay = false;
    args2.tier = "sealed".to_string();
    args2.knowledge_policy = sealed_kp;
    args2.task_id = Some("task-sealed".to_string());
    args2.worker_id = Some("worker-1".to_string());
    let error = restore(&env, &args2, None, None).unwrap_err();
    assert_eq!(error.reason, "cold-replay-required");
}

#[test]
fn firing_control_periodic_and_fail_closed() {
    let env = Env::new("mss-firing");
    let digest = env.default_digest();
    let args = RestoreArgs::new(&env, Some(&digest));
    let mut control = mss::FiringControl::new(Some(2));
    let first = restore(&env, &args, Some(&mut control), None).unwrap();
    assert_eq!(
        first.get("firing_control").unwrap().get_bool("fired"),
        Some(false)
    );
    let second = restore(&env, &args, Some(&mut control), None).unwrap();
    let firing = second.get("firing_control").unwrap();
    assert_eq!(firing.get_bool("fired"), Some(true));
    assert_eq!(firing.get_bool("match"), Some(true));
    assert_eq!(
        firing.get_str("restored_state_digest"),
        firing.get_str("cold_state_digest")
    );
    let third = restore(&env, &args, Some(&mut control), None).unwrap();
    assert_eq!(
        third.get("firing_control").unwrap().get_bool("fired"),
        Some(false)
    );

    let mut bad = mss::FiringControl::with_provider(
        Some(1),
        Box::new(|store, digest| {
            let mut state = store.cold_replay_state(digest)?;
            state
                .get_mut("kernel_fingerprint")
                .unwrap()
                .insert("constants", J::Int(999));
            Ok(state)
        }),
    );
    let calls = Cell::new(0u32);
    let error = {
        let mut obligation = |_verdict: &J| {
            calls.set(calls.get() + 1);
        };
        restore(&env, &args, Some(&mut bad), Some(&mut obligation)).unwrap_err()
    };
    assert_eq!(error.reason, "firing-control-mismatch");
    assert!(bad.failed_closed);
    assert_eq!(calls.get(), 0);
    let error = restore(&env, &args, Some(&mut bad), None).unwrap_err();
    assert_eq!(error.reason, "firing-control-failed-closed");

    let mut broken = mss::FiringControl::with_provider(
        Some(1),
        Box::new(|_store, _digest| {
            Err(mss::SnapshotRefusal::new(
                "RuntimeError",
                "cold replay unavailable",
            ))
        }),
    );
    let error = restore(&env, &args, Some(&mut broken), None).unwrap_err();
    assert_eq!(error.reason, "firing-control-cold-failed");
    assert!(error.detail.contains("RuntimeError"), "{}", error.detail);
    assert!(
        error.detail.contains("cold replay unavailable"),
        "{}",
        error.detail
    );
    assert!(broken.failed_closed);
    let error = restore(&env, &args, Some(&mut broken), None).unwrap_err();
    assert_eq!(error.reason, "firing-control-failed-closed");

    // Explicit fail-closed contract for the default cold-replay path too: a
    // missing snapshot is wrapped as firing-control-cold-failed and the
    // control remains failed closed for every later check.
    let made = env.create(&env.layers).expect("create for cold-failure check");
    let manifest = made.get("manifest").unwrap().clone();
    let mut default_control = mss::FiringControl::new(Some(1));
    let missing = "0".repeat(64);
    let error = default_control
        .check(&env.store, &missing, &manifest, &env.layers, false)
        .unwrap_err();
    assert_eq!(error.reason, "firing-control-cold-failed");
    assert!(error.detail.contains("snapshot-missing"), "{}", error.detail);
    assert!(default_control.failed_closed);
    let error = default_control
        .check(&env.store, &digest, &manifest, &env.layers, false)
        .unwrap_err();
    assert_eq!(error.reason, "firing-control-failed-closed");
}

#[test]
fn environment_prohibitions() {
    let env = Env::new("mss-env");
    let digest = env.default_digest();
    let cases: Vec<(J, &str)> = vec![
        (
            J::obj(vec![("LD_PRELOAD", J::str("/tmp/x.so"))]),
            "prohibited-env",
        ),
        (
            J::obj(vec![("TEKMERION_PRELOADED_IMAGE", J::str("1"))]),
            "prohibited-env",
        ),
        (
            J::obj(vec![("SAFE", J::str("value Marshal.from_string"))]),
            "prohibited-env-value-token",
        ),
        (
            J::obj(vec![("SAFE", J::str("new_axiom"))]),
            "prohibited-env-value-token",
        ),
        (
            J::obj(vec![("SAFE", J::str("mont_help.image"))]),
            "prohibited-env-value-token",
        ),
    ];
    let calls = Cell::new(0u32);
    for (env_json, reason) in cases {
        let mut args = RestoreArgs::new(&env, Some(&digest));
        args.isolation = Some(isolation_with(&env, vec![("env", env_json)]));
        let mut obligation = |_verdict: &J| {
            calls.set(calls.get() + 1);
        };
        let error = restore(&env, &args, None, Some(&mut obligation)).unwrap_err();
        assert_eq!(error.reason, reason);
    }
    assert_eq!(calls.get(), 0);
}

const FD_PROBE_SOURCE: &str = r#"use std::fs;
use std::path::Path;

fn main() {
    let mut fds: Vec<i64> = Vec::new();
    let pid = std::process::id();
    let own = format!("/proc/{pid}/fd");
    if let Ok(entries) = fs::read_dir("/proc/self/fd") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Ok(number) = name.parse::<i64>() {
                if let Ok(target) = fs::read_link(format!("/proc/self/fd/{number}")) {
                    if target != Path::new(&own) {
                        fds.push(number);
                    }
                }
            }
        }
    }
    fds.sort();
    let joined: Vec<String> = fds.iter().map(|n| n.to_string()).collect();
    println!("fds: {}", joined.join(","));
}
"#;

fn mark_inherited_fds_cloexec() {
    let max = unsafe { libc::sysconf(libc::_SC_OPEN_MAX) };
    let limit = if max > 0 { max.min(65536) } else { 4096 };
    for fd in 3..limit {
        unsafe {
            libc::fcntl(fd as libc::c_int, libc::F_SETFD, libc::FD_CLOEXEC);
        }
    }
}

fn parse_probe_fds(stdout: &str) -> Vec<i64> {
    let line = stdout
        .lines()
        .find(|line| line.starts_with("fds: "))
        .unwrap_or_else(|| panic!("missing fds line in {stdout:?}"));
    line[5..]
        .split(',')
        .filter(|part| !part.trim().is_empty())
        .map(|part| part.trim().parse::<i64>().expect("fd integer"))
        .collect()
}

#[test]
fn inherited_fd_refused_and_os_fd_detection() {
    let env = Env::new("mss-fd");
    let digest = env.default_digest();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![(
            "inherited_fds",
            J::Arr(vec![J::Int(0), J::Int(1), J::Int(2), J::Int(9)]),
        )],
    ));
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "inherited-fd");
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![(
            "inherited_fds",
            J::Arr(vec![J::Int(0), J::Int(1), J::Int(2)]),
        )],
    ));
    let verdict = restore(&env, &args, None, None).unwrap();
    assert_eq!(
        verdict
            .get("isolation")
            .unwrap()
            .get_str("inherited_fds_check"),
        Some("passed")
    );

    let tmp = TempDir::new("mss-fd-probe");
    let source = tmp.path().join("fd_probe.rs");
    fs::write(&source, FD_PROBE_SOURCE).unwrap();
    let bin = tmp.path().join("fd_probe");
    let compiled = compile_rust(&source, &bin, false);
    assert_rustc_ok(&compiled, "fd_probe");
    let mut clean_command = Command::new(&bin);
    clean_command.current_dir(repo_root());
    clean_command.stdout(Stdio::piped()).stderr(Stdio::piped());
    unsafe {
        clean_command.pre_exec(|| {
            mark_inherited_fds_cloexec();
            Ok(())
        });
    }
    let clean = output_to_run(clean_command.output().expect("spawn fd probe"));
    assert_eq!(clean.code, 0, "{}", clean.stderr);
    let clean_fds = parse_probe_fds(&clean.stdout);
    assert_eq!(clean_fds, vec![0, 1, 2]);
    assert!(mss::check_open_fd_set(&clean_fds, &[0, 1, 2]).is_ok());

    let mut pipe = [0 as libc::c_int; 2];
    assert_eq!(unsafe { libc::pipe(pipe.as_mut_ptr()) }, 0);
    let read_fd = pipe[0];
    let write_fd = pipe[1];
    unsafe {
        libc::fcntl(read_fd, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(write_fd, libc::F_SETFD, libc::FD_CLOEXEC);
    }
    let mut command = Command::new(&bin);
    command.current_dir(repo_root());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    unsafe {
        command.pre_exec(move || {
            mark_inherited_fds_cloexec();
            libc::fcntl(read_fd, libc::F_SETFD, 0);
            Ok(())
        });
    }
    let output = command.output().expect("spawn fd probe");
    unsafe {
        libc::close(read_fd);
        libc::close(write_fd);
    }
    let inherited = output_to_run(output);
    assert_eq!(inherited.code, 0, "{}", inherited.stderr);
    let inherited_fds = parse_probe_fds(&inherited.stdout);
    assert!(
        inherited_fds.contains(&(read_fd as i64)),
        "fds={inherited_fds:?} read_fd={read_fd}"
    );
    let refused = mss::check_open_fd_set(&inherited_fds, &[0, 1, 2]).unwrap_err();
    assert_eq!(refused.reason, "inherited-fd");
}

#[test]
fn temp_directory_isolation() {
    let env = Env::new("mss-temp");
    let digest = env.default_digest();
    let tmp_path = env.tmp.path().to_path_buf();
    let bad_mode = tmp_path.join("bad_mode");
    fs::create_dir_all(&bad_mode).unwrap();
    fs::set_permissions(&bad_mode, fs::Permissions::from_mode(0o755)).unwrap();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![(
            "scratch_dir",
            J::Str(bad_mode.display().to_string()),
        )],
    ));
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "scratch-not-0700");

    let nonempty = tmp_path.join("nonempty");
    fs::create_dir_all(&nonempty).unwrap();
    fs::set_permissions(&nonempty, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(nonempty.join("stale"), "x").unwrap();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![(
            "scratch_dir",
            J::Str(nonempty.display().to_string()),
        )],
    ));
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "scratch-not-fresh");

    let link = tmp_path.join("scratch-link");
    symlink(&bad_mode, &link).unwrap();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![("scratch_dir", J::Str(link.display().to_string()))],
    ));
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "scratch-symlink");

    let frozen = tmp_path.join("frozen_image");
    fs::create_dir_all(&frozen).unwrap();
    fs::set_permissions(&frozen, fs::Permissions::from_mode(0o700)).unwrap();
    let inside = frozen.join("scratch");
    fs::create_dir_all(&inside).unwrap();
    fs::set_permissions(&inside, fs::Permissions::from_mode(0o700)).unwrap();
    let frozen_str = frozen.display().to_string();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![
            ("scratch_dir", J::Str(inside.display().to_string())),
            (
                "frozen_image_paths",
                J::Arr(vec![J::Str(frozen_str.clone())]),
            ),
        ],
    ));
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "scratch-inside-frozen-image");

    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![
            (
                "frozen_image_paths",
                J::Arr(vec![J::Str(frozen_str.clone())]),
            ),
            ("scratch_parent", J::Str(frozen_str)),
        ],
    ));
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "temp-inside-frozen-image");

    let active = mss::create_fresh_scratch(&tmp_path, Some("worker-1"), &[]).unwrap();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.isolation = Some(isolation_with(
        &env,
        vec![(
            "scratch_dir",
            J::Str(active.display().to_string()),
        )],
    ));
    let result = restore(&env, &args, None, None);
    mss::purge_scratch(&active, Some("worker-1"));
    let error = result.unwrap_err();
    assert_eq!(error.reason, "shared-temp-dir");
}

#[test]
fn worker_and_task_isolation_and_cross_run_development() {
    let env = Env::new("mss-worker");
    let digest = env.default_digest();
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.worker_id = Some("worker-other".to_string());
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "cross-worker-restore-refused");
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.trusted_run_id = Some("run-other".to_string());
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "earlier-run-snapshot-refused");
    let mut args = RestoreArgs::new(&env, Some(&digest));
    args.task_id = None;
    let error = restore(&env, &args, None, None).unwrap_err();
    assert_eq!(error.reason, "cross-task-restore-refused");
}

#[test]
fn no_human_proof_paths_referenced_and_exposure_log_zero() {
    let source =
        fs::read_to_string(repo_root().join("src/tools/math_state_snapshot.rs")).unwrap();
    for forbidden in [
        ".bench/s2n-bignum/",
        "/proofs",
        ".bench/ml_files",
        ".bench/toplevel-thms",
    ] {
        assert!(
            !source.contains(forbidden),
            "native source references {forbidden}"
        );
    }
    let log_path = repo_root().join("research/axis-a/proof-consultations.jsonl");
    if log_path.exists() {
        assert_eq!(
            fs::read_to_string(log_path).unwrap().lines().count(),
            0
        );
    }
}

#[test]
fn benchmark_schema_measurements_and_honest_scope() {
    let tmp = TempDir::new("mss-bench");
    let workdir = tmp.path().join("bench");
    let report = mss::run_benchmark(&workdir, 3, 2).unwrap();
    assert_eq!(report.get_str("schema"), Some(mss::BENCH_SCHEMA));
    let fixture = report.get("fixture").unwrap();
    assert_eq!(fixture.get_i64("layers"), Some(9));
    assert_eq!(
        fixture.get_str("kernel_fingerprint_origin"),
        Some("synthetic-prototype-fixture-not-a-hol-kernel-run")
    );
    let timings = report.get("timings_ms").unwrap();
    for key in [
        "restore_full_fence",
        "store_startup:image_pin_verify",
        "cold_rebuild_create",
        "branch",
        "diff",
        "merge",
        "deterministic_replay",
        "verify_snapshot",
    ] {
        let timing = timings
            .get(key)
            .unwrap_or_else(|| panic!("missing timing {key}"));
        assert!(timing.get_f64("median_ms").unwrap() > 0.0, "{key}");
        assert_eq!(timing.get_i64("iterations"), Some(3), "{key}");
    }
    let overhead = report.get("restoration_overhead").unwrap();
    assert!(overhead
        .get_f64("cold_vs_restored_speedup_multiplier")
        .unwrap()
        > 0.0);
    assert!(overhead.get_f64("restore_over_cold_ratio").unwrap() > 0.0);
    assert_eq!(
        report
            .get("firing_control")
            .unwrap()
            .get_bool("match"),
        Some(true)
    );
    let scope = report.get("honest_scope").unwrap();
    assert_eq!(scope.get_bool("hol_kernel_speedup_claimed"), Some(false));
    assert_eq!(
        scope.get_bool("coverage_reserve_admission_claimed"),
        Some(false)
    );
    assert_eq!(
        scope.get_bool("kernel_state_serialization_implemented"),
        Some(false)
    );
    assert_eq!(
        scope.get_bool("kernel_fingerprint_is_synthetic_fixture"),
        Some(true)
    );
    let summary = report.get("restore_verdict_summary").unwrap();
    assert_eq!(summary.get_str("status"), Some("restored"));
    let expected_fp = mss::demo_fingerprint();
    assert_eq!(summary.get("kernel_fingerprint"), Some(&expected_fp));
    assert_eq!(summary.get_bool("parent_state_unchanged"), Some(true));
    assert_eq!(
        summary.get_bool("kernel_fingerprint_verified_before_obligation"),
        Some(true)
    );
}
