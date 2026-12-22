//! Ported `tests/test_acceleration_policy.py` (T11.131.8d).
//!
//! Exercises the native sealed-safe acceleration policy, effect/lemma caches,
//! library trust guard, isolation checks and firing control. Bounded temporary
//! fixtures only; no Python runtime and no fork server/HOL run.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tekmerion::tools::acceleration_policy as ap;
use tekmerion::tools::instruction_sim_cache as isc;
use tekmerion::tools::lemma_cache as lc;
use tekmerion::tools::library_trust_guard as guard;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_clean_capture as scc;
use tekmerion::tools::sha256;

use crate::support::*;

trait JGetExt {
    fn get_bool(&self, key: &str) -> Option<bool>;
    fn get_i64(&self, key: &str) -> Option<i64>;
}

impl JGetExt for J {
    fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(J::as_bool)
    }
    fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(J::as_i64)
    }
}

fn hexd(label: &str) -> String {
    sha256::hex(label.as_bytes())
}

fn sim_context() -> isc::CacheContext {
    isc::CacheContext {
        semantics_digest: hexd("semantics-1"),
        decoder_digest: hexd("decoder-1"),
        environment_digest: hexd("environment-1"),
        algorithm_digest: hexd("algorithm-1"),
    }
}

fn lemma_context() -> lc::LemmaContext {
    lc::LemmaContext::new(
        &hexd("semantics-1"),
        &hexd("type-1"),
        &hexd("definition-1"),
        vec![
            "ETA_AX".to_string(),
            "INFINITY_AX".to_string(),
            "SELECT_AX".to_string(),
        ],
        "checker-1",
        &hexd("checker-digest-1"),
        &hexd("algorithm-1"),
        lc::ALGORITHM_VERSION,
    )
    .unwrap()
}

fn j_remove(value: &mut J, key: &str) {
    if let J::Obj(members) = value {
        members.retain(|(k, _)| k != key);
    }
}

fn rewrite_entry_hashes(entry: &J) -> J {
    let mut out = entry.clone();
    j_remove(&mut out, "entry_sha256");
    let payload_sha = sha256::hex(
        &out.get("payload")
            .unwrap()
            .dumps_canonical(true)
            .into_bytes(),
    );
    out.insert("payload_sha256", J::str(payload_sha));
    let entry_sha = sha256::hex(&out.dumps_canonical(true).into_bytes());
    out.insert("entry_sha256", J::str(entry_sha));
    out
}

fn write_json_file(path: &Path, doc: &J) {
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    fs::write(path, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o444)).unwrap();
}

fn make_sim_cache(
    root: &Path,
    mode: &str,
    task_id: &str,
) -> (isc::InstructionSimCache, String, Vec<u8>) {
    let mut cache =
        isc::InstructionSimCache::new(root, &sim_context(), mode, task_id, None).unwrap();
    let raw = vec![0x8b, 0x01, 0x00, 0x00];
    let effect = J::obj(vec![
        ("registers", J::arr(vec![J::str("x0")])),
        ("writes_flags", J::bool(false)),
        ("writes_memory", J::bool(false)),
        ("control_flow", J::bool(false)),
    ]);
    let (key, _) = cache.effect_key("arm", &raw).unwrap();
    cache.put_effect("arm", &raw, &effect).unwrap();
    (cache, key, raw)
}

fn make_lemma_cache(root: &Path, mode: &str, task_id: &str) -> (lc::LemmaCache, String) {
    let mut cache = lc::LemmaCache::new(root, &lemma_context(), mode, task_id, None).unwrap();
    let statement = "forall x. x = x";
    let (key, material) = cache.lemma_key(Some(statement), None, None).unwrap();
    let result = J::obj(vec![
        ("status", J::str("proved")),
        ("proof_digest", J::str(hexd(&format!("proof:{key}")))),
        ("steps", J::int(1)),
        (
            "axioms_used",
            material.get("axiom_policy").cloned().unwrap_or(J::Null),
        ),
    ]);
    cache
        .put_result(Some(statement), None, None, &result)
        .unwrap();
    (cache, key)
}

fn sim_reason(result: Result<Option<J>, isc::CacheError>) -> String {
    match result {
        Err(isc::CacheError::Refusal { reason, .. }) => reason,
        Err(other) => panic!("expected refusal, got {other}"),
        Ok(value) => panic!("expected refusal, got {value:?}"),
    }
}

fn lemma_reason(result: Result<Option<J>, lc::LemmaError>) -> String {
    match result {
        Err(lc::LemmaError::Refusal { reason, .. }) => reason,
        Err(other) => panic!("expected refusal, got {other}"),
        Ok(value) => panic!("expected refusal, got {value:?}"),
    }
}

fn policy_refusal<T: std::fmt::Debug>(result: Result<T, ap::PolicyRefusal>) -> ap::PolicyRefusal {
    match result {
        Err(refusal) => refusal,
        Ok(value) => panic!("expected policy refusal, got {value:?}"),
    }
}

fn valid_isolation_request(root: &Path) -> J {
    let job = |id: &str, pid: i64, task: &str, dir: &str| {
        J::obj(vec![
            ("id", J::str(id)),
            ("pid", J::int(pid)),
            ("task_id", J::str(task)),
            (
                "workdir",
                J::str(
                    root.join(dir)
                        .join("scratch")
                        .to_string_lossy()
                        .into_owned(),
                ),
            ),
            ("workdir_mode", J::str("0700")),
            ("workdir_fresh", J::bool(true)),
            ("workdir_owner_ok", J::bool(true)),
            ("cleanup", J::bool(true)),
            ("scratch_purged", J::bool(true)),
            (
                "out",
                J::str(
                    root.join(dir)
                        .join("out.txt")
                        .to_string_lossy()
                        .into_owned(),
                ),
            ),
            (
                "isolation",
                J::str(
                    root.join(dir)
                        .join("isolation.txt")
                        .to_string_lossy()
                        .into_owned(),
                ),
            ),
            ("open_fds", J::arr(vec![J::int(0), J::int(1), J::int(2)])),
            ("inherited_fds", J::arr(Vec::new())),
            ("plugin_loaded_in", J::str("child")),
            ("parent_unchanged", J::bool(true)),
            ("pgrp_equal", J::bool(true)),
            ("setsid", J::bool(false)),
            ("cross_worker_channels", J::arr(Vec::new())),
            (
                "environment",
                J::obj(vec![("PATH", J::str("/usr/bin:/bin"))]),
            ),
        ])
    };
    J::obj(vec![
        (
            "jobs",
            J::arr(vec![
                job("j0", 101, "task-a", "j0"),
                job("j1", 102, "task-b", "j1"),
            ]),
        ),
        ("shared_temp_dirs", J::arr(Vec::new())),
    ])
}

fn job_mut<'a>(request: &'a mut J, index: usize) -> &'a mut J {
    let jobs = request.get_mut("jobs").unwrap().as_arr_mut().unwrap();
    &mut jobs[index]
}

fn load_policy() -> J {
    ap::load_policy(&repo_root(), None).unwrap()
}

#[test]
fn policy_is_valid_machine_readable_and_aligned() {
    let policy = load_policy();
    let result = ap::validate_policy(&policy, &repo_root(), true).unwrap();
    assert_eq!(result.get_bool("ok"), Some(true));
    let modes: Vec<String> = result
        .get("modes")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(J::py_str)
        .collect();
    assert_eq!(modes, ["development", "production", "sealed"]);
    assert_eq!(result.get_i64("prohibited_theorem_names"), Some(118));
    assert_eq!(result.get_i64("manifests_verified"), Some(2));
    assert_eq!(ap::normalize_mode("independent sealed").unwrap(), "sealed");
    assert_eq!(ap::normalize_mode("independent-sealed").unwrap(), "sealed");
    assert_eq!(
        policy
            .get("modes")
            .unwrap()
            .get("sealed")
            .unwrap()
            .get("independent_sealed")
            .and_then(J::as_bool),
        Some(true)
    );
    assert!(policy
        .get("invariant")
        .unwrap()
        .get("statement")
        .unwrap()
        .as_str()
        .unwrap()
        .contains("speed only"));
    assert!(policy
        .get("invariant")
        .unwrap()
        .get("formality")
        .unwrap()
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("not a mac"));
    let content = policy.get("cache_content").unwrap();
    let permitted: BTreeSet<String> = content
        .get("permitted")
        .and_then(|v| v.as_obj())
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    let required: BTreeSet<String> = ap::REQUIRED_PERMITTED
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(permitted, required);
    let prohibited_in_sealed: BTreeSet<String> = content
        .get("prohibited_in_sealed")
        .and_then(|v| v.as_obj())
        .unwrap()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    for required in ap::REQUIRED_PROHIBITED {
        assert!(
            prohibited_in_sealed.contains(required),
            "missing {required}"
        );
    }
    let mut broken = policy.clone();
    let arr = broken
        .get_mut("modes")
        .unwrap()
        .get_mut("sealed")
        .unwrap()
        .get_mut("prohibited_content_classes")
        .unwrap()
        .as_arr_mut()
        .unwrap();
    arr.retain(|v| v.as_str() != Some("obstructions"));
    let refusal = policy_refusal(ap::validate_policy(&broken, &repo_root(), false));
    assert_eq!(refusal.reason, "policy-prohibited-content");
}

#[test]
fn prohibited_theorem_names_attack_refused() {
    let policy = load_policy();
    for name in ["MONT_PIN", "DEV_B64_EQ"] {
        let refusal = policy_refusal(ap::check_prohibited_text(
            &policy,
            &format!("tag={name}"),
            false,
            "attack",
        ));
        assert_eq!(refusal.reason, "prohibited-theorem-name");
        assert!(refusal.detail.contains(name));
    }
    let tmp = TempDir::new("acc-prohibited");
    let (cache, key, _) = make_sim_cache(&tmp.path().join("cache"), "sealed", "task-a");
    let path = cache
        .entries_dir
        .join(format!("{}-{key}.json", isc::KIND_EFFECT));
    let mut entry = parse_j_file(&path);
    entry
        .get_mut("provenance")
        .unwrap()
        .insert("tags", J::arr(vec![J::str("MONT_PIN")]));
    let tampered = rewrite_entry_hashes(&entry);
    write_json_file(&path, &tampered);
    let refusal = policy_refusal(ap::check_entry_document(
        &policy,
        &tampered,
        "sealed",
        Some("task-a"),
        None,
    ));
    assert_eq!(refusal.reason, "prohibited-theorem-name");
    assert!(refusal.detail.contains("MONT_PIN"));
    ap::check_prohibited_text(&policy, "arm.bignum_add.BIGNUM_ADD_CORRECT", false, "").unwrap();
}

#[test]
fn poisoned_caches_refused_by_loaders_and_checker() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-poison");
    let (mut cache, key, raw) = make_sim_cache(&tmp.path().join("sim"), "sealed", "task-a");
    let path = cache
        .entries_dir
        .join(format!("{}-{key}.json", isc::KIND_EFFECT));
    let entry = parse_j_file(&path);
    let mut poisoned = entry.clone();
    poisoned
        .get_mut("payload")
        .unwrap()
        .get_mut("effect")
        .unwrap()
        .insert("registers", J::arr(vec![J::str("x0"), J::str("x9")]));
    write_json_file(&path, &poisoned);
    let reason = sim_reason(cache.get_effect("arm", &raw));
    assert!(
        reason == "entry-hash-mismatch" || reason == "payload-hash-mismatch",
        "{reason}"
    );
    let p_refusal = policy_refusal(ap::check_entry_document(
        &policy,
        &poisoned,
        "sealed",
        Some("task-a"),
        None,
    ));
    assert!(
        p_refusal.reason == "entry-hash-mismatch" || p_refusal.reason == "payload-hash-mismatch",
        "{}",
        p_refusal.reason
    );
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    fs::write(&path, "{not json").unwrap();
    assert_eq!(sim_reason(cache.get_effect("arm", &raw)), "malformed-entry");

    let (mut lemma, lkey) = make_lemma_cache(&tmp.path().join("lemma"), "sealed", "task-a");
    let lpath = lemma.entries_dir.join(format!("lemma-{lkey}.json"));
    let mut lentry = parse_j_file(&lpath);
    lentry
        .get_mut("payload")
        .unwrap()
        .get_mut("result")
        .unwrap()
        .insert("status", J::str("proved-forged"));
    write_json_file(&lpath, &lentry);
    let lreason = lemma_reason(lemma.get(Some("forall x. x = x"), None, None));
    assert!(
        lreason == "entry-hash-mismatch" || lreason == "payload-hash-mismatch",
        "{lreason}"
    );
}

#[test]
fn modified_image_manifests_refused() {
    let policy = load_policy();
    let root = repo_root();
    let base_manifest = root.join("research/sealed/sealed-clean/manifest.arm.json");
    let meta = root.join("research/sealed/sealed-clean/meta.arm.ml");
    let allowlist = root.join("research/sealed/sealed-clean/allowlist.json");
    let ok = ap::check_manifest(
        &policy,
        &base_manifest,
        Some(&meta),
        Some(&allowlist),
        &root,
    )
    .unwrap();
    assert_eq!(ok.get_bool("ok"), Some(true));
    assert_eq!(ok.get_str("arch"), Some("arm"));
    let tmp = TempDir::new("acc-manifest");
    let appended = tmp.path().join("manifest.append.json");
    let mut bytes = fs::read(&base_manifest).unwrap();
    bytes.push(b'\n');
    fs::write(&appended, &bytes).unwrap();
    let refusal = policy_refusal(ap::check_manifest(
        &policy,
        &appended,
        Some(&meta),
        Some(&allowlist),
        &root,
    ));
    assert_eq!(refusal.reason, "manifest-sha256-mismatch");
    let image_dir = tmp.path().join("image");
    fs::create_dir_all(&image_dir).unwrap();
    let image_manifest = image_dir.join("manifest.json");
    fs::copy(&appended, &image_manifest).unwrap();
    let expected = format!(
        "meta-manifest-sha256-mismatch:{}",
        sha256_file(&image_manifest)
    );
    assert_eq!(
        scc::meta_pin_check(&image_dir, &image_manifest, "arm"),
        Some(expected)
    );
    let mut doc = parse_j_file(&base_manifest);
    let freeze = doc.get_str("freeze_digest").unwrap().to_string();
    let first = if freeze.starts_with('0') { "1" } else { "0" };
    let new_freeze = format!("{first}{}", &freeze[1..]);
    doc.insert("freeze_digest", J::str(new_freeze));
    let modified = tmp.path().join("manifest.freeze.json");
    fs::write(&modified, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
    let refusal = policy_refusal(ap::check_manifest(
        &policy,
        &modified,
        Some(&meta),
        Some(&allowlist),
        &root,
    ));
    assert_eq!(refusal.reason, "freeze-digest-mismatch");
}

#[test]
fn inherited_file_descriptor_attack_refused() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-fd");
    let request = valid_isolation_request(tmp.path());
    assert_eq!(
        ap::check_isolation(&policy, &request, "sealed")
            .unwrap()
            .get_bool("ok"),
        Some(true)
    );
    for bad in [vec![3], vec![0, 1, 2, 9], vec![0, 1, 2, 4]] {
        let mut attack = request.clone();
        job_mut(&mut attack, 0).insert(
            "inherited_fds",
            J::arr(bad.into_iter().map(J::int).collect()),
        );
        let refusal = policy_refusal(ap::check_isolation(&policy, &attack, "sealed"));
        assert_eq!(refusal.reason, "inherited-fd-open");
    }
    let mut attack = request.clone();
    job_mut(&mut attack, 1).insert(
        "open_fds",
        J::arr(vec![J::int(0), J::int(1), J::int(2), J::int(7)]),
    );
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "inherited-fd-open"
    );
    assert_eq!(
        ap::check_server_enforcement(&policy, &repo_root())
            .unwrap()
            .get_bool("ok"),
        Some(true)
    );
    let fake = tmp.path().join("fake_root");
    fs::create_dir_all(fake.join("tools")).unwrap();
    fs::create_dir_all(fake.join("src/tools")).unwrap();
    for rel in [
        "tools/sealed_clean_fork_server.ml",
        "src/tools/sealed_clean_capture.rs",
        "src/tools/library_trust_guard.rs",
    ] {
        fs::copy(repo_root().join(rel), fake.join(rel)).unwrap();
    }
    let server_path = fake.join("tools/sealed_clean_fork_server.ml");
    let text = fs::read_to_string(&server_path).unwrap();
    fs::write(
        &server_path,
        text.replace("close_fds_above_two", "removed_close"),
    )
    .unwrap();
    let refusal = policy_refusal(ap::check_server_enforcement(&policy, &fake));
    assert_eq!(refusal.reason, "server-enforcement-missing");
    assert!(refusal.detail.contains("close_fds_above_two"));
}

#[test]
fn shared_temp_directory_and_private_scratch_attacks_refused() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-temp");
    let request = valid_isolation_request(tmp.path());
    let mut attack = request.clone();
    let workdir0 = job_mut(&mut attack, 0)
        .get_str("workdir")
        .unwrap()
        .to_string();
    job_mut(&mut attack, 1).insert("workdir", J::str(workdir0));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "shared-temp-directory"
    );
    let mut attack = request.clone();
    attack.insert(
        "shared_temp_dirs",
        J::arr(vec![J::str(
            tmp.path().join("shared").to_string_lossy().into_owned(),
        )]),
    );
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "shared-temp-directory"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert("workdir_mode", J::str("0755"));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "workdir-not-0700"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert("workdir_fresh", J::bool(false));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "workdir-not-fresh"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert("scratch_purged", J::bool(false));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "scratch-not-purged"
    );
    let mut attack = request;
    let out0 = job_mut(&mut attack, 0).get_str("out").unwrap().to_string();
    job_mut(&mut attack, 1).insert("out", J::str(out0));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "cross-worker-path-overlap"
    );
}

#[test]
fn environment_variable_attacks_refused() {
    let policy = load_policy();
    assert_eq!(
        ap::check_environment(
            &policy,
            &J::obj(vec![("PATH", J::str("/usr/bin")), ("HOME", J::str("/tmp")),]),
            "sealed",
        )
        .unwrap()
        .get_bool("ok"),
        Some(true)
    );
    for name in [
        "LD_PRELOAD",
        "LD_AUDIT",
        "TEKMERION_PRELOADED_IMAGE",
        "TEKMERION_PRELOADED_IMAGE_MARKER",
        "MONT_HELP_IMAGE",
    ] {
        let refusal = policy_refusal(ap::check_environment(
            &policy,
            &J::obj(vec![(name, J::str("/tmp/poison"))]),
            "sealed",
        ));
        assert_eq!(refusal.reason, "prohibited-env", "{name}");
        assert_eq!(refusal.detail, name);
    }
    let refusal = policy_refusal(ap::check_environment(
        &policy,
        &J::obj(vec![("PATH", J::str("/tmp/Marshal.from_string"))]),
        "sealed",
    ));
    assert_eq!(refusal.reason, "prohibited-env-value-token");
    let refusal = policy_refusal(ap::check_environment(
        &policy,
        &J::obj(vec![("TAG", J::str("MONT_PIN"))]),
        "sealed",
    ));
    assert_eq!(refusal.reason, "prohibited-theorem-name-in-env");
    let tmp = TempDir::new("acc-env");
    let mut attack = valid_isolation_request(tmp.path());
    job_mut(&mut attack, 0).insert(
        "environment",
        J::obj(vec![("LD_PRELOAD", J::str("/tmp/x.so"))]),
    );
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "prohibited-env"
    );
    let server = fs::read_to_string(repo_root().join("tools/sealed_clean_fork_server.ml")).unwrap();
    assert!(server.contains("check_environment ()"));
    assert!(server.contains("prohibited-env-value-token:"));
}

#[test]
fn cross_worker_communication_attack_refused() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-worker");
    let request = valid_isolation_request(tmp.path());
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert(
        "cross_worker_channels",
        J::arr(vec![J::str("/tmp/shared-worker.sock")]),
    );
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "cross-worker-channel"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert("setsid", J::bool(true));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "cross-worker-process-group"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 1).insert("pgrp_equal", J::bool(false));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "cross-worker-process-group"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert("plugin_loaded_in_parent", J::bool(true));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "plugin-loaded-in-parent"
    );
    let mut attack = request.clone();
    job_mut(&mut attack, 0).insert("parent_unchanged", J::bool(false));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "parent-state-mutated"
    );
    let mut attack = request;
    job_mut(&mut attack, 1).insert("pid", J::int(101));
    assert_eq!(
        policy_refusal(ap::check_isolation(&policy, &attack, "sealed")).reason,
        "cross-worker-pid-duplicate"
    );
    let server = fs::read_to_string(repo_root().join("tools/sealed_clean_fork_server.ml")).unwrap();
    assert!(!server.contains("Unix.setsid"));
    assert!(!server.contains("Marshal.from_string"));
    assert!(server.contains("Dynlink.loadfile"));
}

#[test]
fn cross_task_cache_entries_refused() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-crosstask");
    let root = tmp.path().join("sim");
    let (cache_a, key, raw) = make_sim_cache(&root, "sealed", "task-a");
    let mut cache_b =
        isc::InstructionSimCache::new(&root, &sim_context(), "sealed", "task-b", None).unwrap();
    let src = cache_a
        .entries_dir
        .join(format!("{}-{key}.json", isc::KIND_EFFECT));
    let dst = cache_b
        .entries_dir
        .join(format!("{}-{key}.json", isc::KIND_EFFECT));
    fs::copy(&src, &dst).unwrap();
    fs::set_permissions(&dst, fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(
        sim_reason(cache_b.get_effect("arm", &raw)),
        "sealed-cross-task-reuse"
    );
    let entry = parse_j_file(&src);
    let refusal = policy_refusal(ap::check_entry_document(
        &policy,
        &entry,
        "sealed",
        Some("task-b"),
        None,
    ));
    assert_eq!(refusal.reason, "sealed-cross-task-reuse");

    let lroot = tmp.path().join("lemma");
    let (lemma_a, lkey) = make_lemma_cache(&lroot, "sealed", "task-a");
    let mut lemma_b =
        lc::LemmaCache::new(&lroot, &lemma_context(), "sealed", "task-b", None).unwrap();
    let lsrc = lemma_a.entries_dir.join(format!("lemma-{lkey}.json"));
    let ldst = lemma_b.entries_dir.join(format!("lemma-{lkey}.json"));
    fs::copy(&lsrc, &ldst).unwrap();
    fs::set_permissions(&ldst, fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(
        lemma_reason(lemma_b.get(Some("forall x. x = x"), None, None)),
        "sealed-cross-task-reuse"
    );
}

#[test]
fn mont_help_preloaded_image_attack_refused() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-monthelp");
    let lib = tmp.path().join("poisoned_lib");
    fs::create_dir_all(&lib).unwrap();
    fs::write(
        lib.join(guard::MARKER_FILE_NAME),
        format!(
            "format=tekmerion-preloaded-image-marker/v1\nmarker={}\n",
            guard::MARKER_TOKEN
        ),
    )
    .unwrap();
    fs::write(
        lib.join("mont_help.ml"),
        "let image = Marshal.from_string \"x\" 0;;\n",
    )
    .unwrap();
    let statement = write_text(tmp.path(), "statement.txt", "`!x. x = x`");
    let obj = repo_root().join("tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o");
    let proc = run_bin(
        "library_trust_guard",
        &[
            "--task".into(),
            "arm.bignum_add.BIGNUM_ADD_CORRECT".into(),
            "--arch".into(),
            "arm".into(),
            "--library-dir".into(),
            lib.to_string_lossy().into_owned(),
            "--object".into(),
            obj.to_string_lossy().into_owned(),
            "--statement".into(),
            statement.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(proc.code, 3, "{}", proc.combined());
    assert!(proc.stderr.contains("preloaded-image-forbidden"));
    assert!(proc.stderr.contains("sealed: refused:"));
    let findings = guard::detect_preloaded(&lib, &["mont_help".to_string()]);
    assert!(findings.iter().any(|f| f.contains("marker-file")));
    assert!(findings.iter().any(|f| f.contains("marshal-from-string")));
    let (cache, key, _) = make_sim_cache(&tmp.path().join("cache"), "sealed", "task-a");
    let entry = parse_j_file(
        &cache
            .entries_dir
            .join(format!("{}-{key}.json", isc::KIND_EFFECT)),
    );
    for tag in ["Mont_help", "mont_help.ml", "preloaded"] {
        let mut attack = entry.clone();
        attack
            .get_mut("provenance")
            .unwrap()
            .insert("tags", J::arr(vec![J::str(tag)]));
        let attack = rewrite_entry_hashes(&attack);
        let refusal = policy_refusal(ap::check_entry_document(
            &policy,
            &attack,
            "sealed",
            Some("task-a"),
            None,
        ));
        assert!(
            refusal.reason.starts_with("prohibited-"),
            "{tag}: {}",
            refusal.reason
        );
    }
    assert_eq!(scc::ALLOWED_EXTRA_MODULES, ["x25_bignum_defs"]);
    assert!(!scc::ALLOWED_EXTRA_MODULES.contains(&"mont_help"));
    let allowlist = parse_j_file(&repo_root().join("research/sealed/sealed-clean/allowlist.json"));
    let module_names: Vec<&str> = allowlist
        .get("prohibited_module_names")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(module_names.contains(&"Mont_help"));
    let file_names: Vec<&str> = allowlist
        .get("prohibited_file_names")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(file_names.contains(&"TEKMERION_PRELOADED_IMAGE_MARKER"));
    assert_eq!(
        allowlist
            .get("construction")
            .unwrap()
            .get("mont_help_image_loaded")
            .and_then(J::as_bool),
        Some(false)
    );
}

#[test]
fn sealed_cache_hit_without_valid_provenance_refused() {
    let policy = load_policy();
    let tmp = TempDir::new("acc-provenance");
    let (mut cache, key, raw) = make_sim_cache(&tmp.path().join("sim"), "sealed", "task-a");
    let path = cache
        .entries_dir
        .join(format!("{}-{key}.json", isc::KIND_EFFECT));
    let entry = parse_j_file(&path);
    assert_eq!(
        ap::check_entry_document(&policy, &entry, "sealed", Some("task-a"), None)
            .unwrap()
            .get_bool("ok"),
        Some(true)
    );

    let mut attack = entry.clone();
    attack
        .get_mut("provenance")
        .unwrap()
        .insert("source", J::str("local-recheck"));
    let attack = rewrite_entry_hashes(&attack);
    write_json_file(&path, &attack);
    assert_eq!(
        sim_reason(cache.get_effect("arm", &raw)),
        "sealed-provenance-refused"
    );
    assert_eq!(
        policy_refusal(ap::check_entry_document(
            &policy,
            &attack,
            "sealed",
            Some("task-a"),
            None,
        ))
        .reason,
        "sealed-provenance-refused"
    );

    let mut missing = entry.clone();
    j_remove(&mut missing, "provenance");
    let missing = rewrite_entry_hashes(&missing);
    write_json_file(&path, &missing);
    assert_eq!(
        sim_reason(cache.get_effect("arm", &raw)),
        "entry-schema-mismatch"
    );
    assert_eq!(
        policy_refusal(ap::check_entry_document(
            &policy,
            &missing,
            "sealed",
            Some("task-a"),
            None,
        ))
        .reason,
        "missing-provenance"
    );

    let mut wrong_cap = entry.clone();
    wrong_cap.insert("capability", J::str("target-certificate"));
    let wrong_cap = rewrite_entry_hashes(&wrong_cap);
    write_json_file(&path, &wrong_cap);
    assert_eq!(
        sim_reason(cache.get_effect("arm", &raw)),
        "capability-refused"
    );
    assert_eq!(
        policy_refusal(ap::check_entry_document(
            &policy,
            &wrong_cap,
            "sealed",
            Some("task-a"),
            None,
        ))
        .reason,
        "prohibited-capability"
    );

    let (mut lemma, lkey) = make_lemma_cache(&tmp.path().join("lemma"), "sealed", "task-a");
    let lpath = lemma.entries_dir.join(format!("lemma-{lkey}.json"));
    let mut lentry = parse_j_file(&lpath);
    lentry
        .get_mut("provenance")
        .unwrap()
        .insert("source", J::str(lc::PROVENANCE_SOURCE_LOCAL));
    let lentry = rewrite_entry_hashes(&lentry);
    write_json_file(&lpath, &lentry);
    assert_eq!(
        lemma_reason(lemma.get(Some("forall x. x = x"), None, None)),
        "sealed-provenance-refused"
    );
}

#[test]
fn firing_control_cached_vs_uncached_rows_identical() {
    let tmp = TempDir::new("acc-firing");
    let report =
        ap::run_firing_control(&repo_root(), &tmp.path().join("firing"), "sealed", None).unwrap();
    assert_eq!(report.get_str("schema"), Some(ap::FIRING_SCHEMA));
    assert_eq!(report.get_str("invariant"), Some("acceleration-speed-only"));
    let summary = report.get("summary").unwrap();
    assert_eq!(summary.get_i64("rows"), Some(2));
    assert_eq!(summary.get_i64("matching_rows"), Some(2));
    assert_eq!(summary.get_i64("mismatching_rows"), Some(0));
    assert_eq!(summary.get_bool("verdict_identical"), Some(true));
    assert_eq!(summary.get_bool("matches_committed_report"), Some(true));
    for row in report.get("rows").and_then(J::as_arr).unwrap() {
        assert_eq!(row.get_str("verdict"), Some("identical"));
        let uncached = row.get_str("uncached_state_sha256").unwrap();
        assert_eq!(row.get_str("cached_state_sha256"), Some(uncached));
        assert_eq!(row.get_str("cached_replay_state_sha256"), Some(uncached));
        assert_eq!(row.get_bool("cached_equals_uncached"), Some(true));
        assert_eq!(row.get_bool("cached_replay_equals_uncached"), Some(true));
        assert_eq!(row.get_bool("matches_committed_report"), Some(true));
    }
}

#[test]
fn cli_validate_and_refusal_exit_codes() {
    let ok = run_bin_in(
        "acceleration_policy",
        &["validate".to_string()],
        &repo_root(),
        &[],
    );
    assert_eq!(ok.code, 0, "{}", ok.stderr);
    assert_eq!(parse_j(&ok.stdout).get_bool("ok"), Some(true));
    let tmp = TempDir::new("acc-cli");
    let (cache, key, _) = make_sim_cache(&tmp.path().join("cli_cache"), "sealed", "task-a");
    let path = cache
        .entries_dir
        .join(format!("{}-{key}.json", isc::KIND_EFFECT));
    let mut entry = parse_j_file(&path);
    entry
        .get_mut("provenance")
        .unwrap()
        .insert("tags", J::arr(vec![J::str("DEV_B64_EQ")]));
    let entry = rewrite_entry_hashes(&entry);
    let bad = tmp.path().join("bad_entry.json");
    fs::write(&bad, format!("{}\n", entry.dumps_canonical(true))).unwrap();
    let refused = run_bin_in(
        "acceleration_policy",
        &[
            "check-entry".into(),
            "--entry".into(),
            bad.to_string_lossy().into_owned(),
            "--mode".into(),
            "sealed".into(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(refused.code, 3, "{}", refused.stderr);
    assert!(refused.stderr.contains("reason=prohibited-theorem-name"));
    let tampered = tmp.path().join("manifest.arm.json");
    let mut bytes =
        fs::read(repo_root().join("research/sealed/sealed-clean/manifest.arm.json")).unwrap();
    bytes.push(b' ');
    fs::write(&tampered, bytes).unwrap();
    let mref = run_bin_in(
        "acceleration_policy",
        &[
            "check-manifest".into(),
            "--manifest".into(),
            tampered.to_string_lossy().into_owned(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(mref.code, 3, "{}", mref.stderr);
    assert!(mref.stderr.contains("manifest-sha256-mismatch"));
}
