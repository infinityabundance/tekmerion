//! Ported `tests/test_instruction_sim_cache.py` (T11.131.8e).
//!
//! Exercises the native instruction-effect/prefix cache library and CLI on
//! bounded temporary stores and the committed bench object fixtures. No Python
//! runtime, no network, no kernel run.

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use tekmerion::tools::instruction_sim_cache::{
    self as isc, CacheContext, CacheError, InstructionSimCache,
};
use tekmerion::tools::instruction_sim_core as core;
use tekmerion::tools::py_json::J;

use crate::support::*;

fn context(seed: &str) -> CacheContext {
    CacheContext::validate(
        &isc::sha256_text(&format!("semantics-{seed}")),
        &isc::sha256_text(&format!("decoder-{seed}")),
        &isc::sha256_text(&format!("environment-{seed}")),
        &isc::sha256_text(&format!("algorithm-{seed}")),
    )
    .unwrap()
}

fn make_instruction(raw: &[u8], mnemonic: &str, operands: &[&str]) -> core::Instruction {
    core::Instruction {
        address: 0,
        raw_bytes: raw.to_vec(),
        mnemonic: mnemonic.to_string(),
        operands: operands.iter().map(|o| o.to_string()).collect(),
    }
}

fn effect_json(registers: &[&str], writes_flags: bool) -> J {
    J::obj(vec![
        (
            "registers",
            J::arr(registers.iter().map(|r| J::str(*r)).collect()),
        ),
        ("writes_flags", J::Bool(writes_flags)),
    ])
}

fn make_cache(
    root: &Path,
    mode: &str,
    task_id: &str,
    ctx: CacheContext,
) -> InstructionSimCache {
    InstructionSimCache::new(&root.join("cache"), &ctx, mode, task_id, None).unwrap()
}

fn refusal_reason<T: std::fmt::Debug>(result: Result<T, CacheError>) -> String {
    match result {
        Err(CacheError::Refusal { reason, .. }) => reason,
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn entry_path(cache: &InstructionSimCache, kind: &str, key: &str) -> PathBuf {
    cache.entries_dir.join(format!("{kind}-{key}.json"))
}

fn write_entry(path: &Path, entry: &J) {
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(path, format!("{}\n", isc::canonical_json(entry))).unwrap();
}

fn rewrite_hashes(entry: &J) -> J {
    let mut out = entry.clone();
    if let Some(members) = out.as_obj_mut() {
        members.retain(|(key, _)| key != "entry_sha256");
    }
    let payload = out.get("payload").cloned().unwrap();
    let payload_sha = isc::sha256_text(&isc::canonical_json(&payload));
    out.insert("payload_sha256", J::str(payload_sha));
    let entry_sha = isc::sha256_text(&isc::canonical_json(&out));
    out.insert("entry_sha256", J::str(entry_sha));
    out
}

fn set_path(value: &mut J, path: &[&str], new_value: J) {
    let mut current = value;
    for key in &path[..path.len() - 1] {
        current = current.get_mut(key).expect("path key");
    }
    current.insert(path[path.len() - 1], new_value);
}

#[test]
fn effect_cache_hit_miss_and_decode_once() {
    let tmp = TempDir::new("isc-effect");
    let mut cache = make_cache(tmp.path(), "development", "task-a", context("1"));
    let instr_a = make_instruction(b"\x8b\x01\x00\x00", "add", &["x0", "x0", "x1"]);
    let instr_b = make_instruction(b"\xaa\x1f\x03\xe6", "mov", &["x12", "xzr"]);
    let instr_c = make_instruction(b"\xcb\x02\x00\x00", "sub", &["x0", "x0", "x2"]);
    let calls: RefCell<Vec<(String, Vec<u8>)>> = RefCell::new(Vec::new());
    let raw_a = instr_a.raw_bytes.clone();
    let mut decoder = |arch: &str, raw: &[u8]| -> Result<J, CacheError> {
        calls.borrow_mut().push((arch.to_string(), raw.to_vec()));
        let (mnemonic, operands): (&str, Vec<String>) = if raw == raw_a.as_slice() {
            ("add", vec!["x0".into(), "x0".into(), "x1".into()])
        } else {
            ("mov", vec!["x12".into(), "xzr".into()])
        };
        let effect = core::decode_instruction_effect(arch, mnemonic, &operands)
            .map_err(CacheError::Message)?;
        Ok(effect.to_json())
    };
    let state1_cached = cache
        .simulate_routine(
            "arm",
            &[instr_a.clone(), instr_b.clone()],
            Some(&mut decoder),
            false,
        )
        .unwrap();
    assert_eq!(calls.borrow().len(), 2);
    assert_eq!(cache.stats.effect_misses, 2);
    assert_eq!(cache.stats.effect_decoder_calls, 2);

    let state2_cached = cache
        .simulate_routine(
            "arm",
            &[instr_c.clone(), instr_b.clone()],
            Some(&mut decoder),
            false,
        )
        .unwrap();
    assert_eq!(calls.borrow().len(), 3);
    assert_eq!(cache.stats.effect_hits, 1);
    assert_eq!(cache.stats.effect_misses, 3);
    let rates = isc::CacheStats::rates(&cache.stats.snapshot());
    assert!(rates.get("effect_hit_rate").and_then(J::as_f64).unwrap_or(0.0) > 0.0);

    let uncached1 = core::simulate_uncached("arm", &[instr_a.clone(), instr_b.clone()]).unwrap();
    // The Python test passes the same custom decoder to `simulate_uncached`, so
    // instr_c decodes to the `mov x12, xzr` effect rather than its own mnemonic.
    let instr_c_decoded = make_instruction(b"\xcb\x02\x00\x00", "mov", &["x12", "xzr"]);
    let uncached2 =
        core::simulate_uncached("arm", &[instr_c_decoded, instr_b.clone()]).unwrap();
    assert_eq!(
        isc::canonical_json(&state1_cached.to_json()),
        isc::canonical_json(&uncached1.to_json())
    );
    assert_eq!(
        isc::canonical_json(&state2_cached.to_json()),
        isc::canonical_json(&uncached2.to_json())
    );

    let (key1, material1) = cache.effect_key("arm", &instr_a.raw_bytes).unwrap();
    let (key2, material2) = cache.effect_key("arm", &instr_a.raw_bytes).unwrap();
    assert_eq!(key1, key2);
    assert_eq!(
        isc::canonical_json(&material1),
        isc::canonical_json(&material2)
    );
    let stat_key_misses = cache.stats.effect_misses;
    assert!(cache.get_effect("arm", &instr_a.raw_bytes).unwrap().is_some());
    assert_eq!(cache.stats.effect_hits, 2);
    assert!(cache.get_effect("x86", &instr_a.raw_bytes).unwrap().is_none());
    assert_eq!(cache.stats.effect_misses, stat_key_misses + 1);
    assert!(cache
        .get_effect("arm", &[0, 0, 0, 0])
        .unwrap()
        .is_none());
    cache
        .put_effect("x86", &[0x48, 0x01, 0xd8], &effect_json(&["rax"], true))
        .unwrap();
    assert!(cache
        .get_effect("x86", &[0x48, 0x01, 0xd8])
        .unwrap()
        .is_some());
    assert!(cache
        .get_effect("arm", &[0x48, 0x01, 0xd8])
        .unwrap()
        .is_none());
}

#[test]
fn prefix_reuse_is_unchanged_and_matches_uncached_bytes() {
    let tmp = TempDir::new("isc-prefix");
    let mut cache = make_cache(tmp.path(), "development", "task-a", context("1"));
    let prefix = vec![
        make_instruction(b"\x01\x00\x00\x00", "add", &["x0", "x0", "x1"]),
        make_instruction(b"\x02\x00\x00\x00", "add", &["x0", "x0", "x1"]),
    ];
    let mut routine_a = prefix.clone();
    routine_a.push(make_instruction(b"\x03\x00\x00\x00", "add", &["x0", "x0", "x1"]));
    let mut routine_b = prefix.clone();
    routine_b.push(make_instruction(b"\x04\x00\x00\x00", "add", &["x0", "x0", "x1"]));
    let changed = vec![
        make_instruction(b"\x01\x00\x00\x00", "add", &["x0", "x0", "x1"]),
        make_instruction(b"\x99\x00\x00\x00", "add", &["x0", "x0", "x1"]),
        make_instruction(b"\x03\x00\x00\x00", "add", &["x0", "x0", "x1"]),
    ];
    let cached_a = cache.simulate_routine("arm", &routine_a, None, true).unwrap();
    let cached_b = cache.simulate_routine("arm", &routine_b, None, true).unwrap();
    assert_eq!(cache.stats.prefix_steps_reused, 2);
    assert_eq!(cache.stats.prefix_routine_hits, 1);
    assert_eq!(
        isc::canonical_json(&cached_a.to_json()),
        isc::canonical_json(&core::simulate_uncached("arm", &routine_a).unwrap().to_json())
    );
    assert_eq!(
        isc::canonical_json(&cached_b.to_json()),
        isc::canonical_json(&core::simulate_uncached("arm", &routine_b).unwrap().to_json())
    );
    let before_reused = cache.stats.prefix_steps_reused;
    let cached_changed = cache.simulate_routine("arm", &changed, None, true).unwrap();
    assert_eq!(
        isc::canonical_json(&cached_changed.to_json()),
        isc::canonical_json(&core::simulate_uncached("arm", &changed).unwrap().to_json())
    );
    assert_eq!(cache.stats.prefix_steps_reused, before_reused + 1);

    let initial_digest = core::state_digest(&core::initial_state("arm").unwrap());
    let (key_a, _) = cache
        .prefix_key(
            "arm",
            b"\x01\x00\x00\x00\x02\x00\x00\x00",
            2,
            &initial_digest,
        )
        .unwrap();
    let (key_b, _) = cache
        .prefix_key(
            "arm",
            b"\x01\x00\x00\x00\x99\x00\x00\x00",
            2,
            &initial_digest,
        )
        .unwrap();
    assert_ne!(key_a, key_b);

    let other_ctx = context("other");
    let mut other = make_cache(tmp.path(), "development", "task-a", other_ctx);
    assert!(other
        .get_prefix(
            "arm",
            b"\x01\x00\x00\x00\x02\x00\x00\x00",
            2,
            &initial_digest,
        )
        .unwrap()
        .is_none());
}

#[test]
fn context_digest_invalidation_is_a_miss() {
    let tmp = TempDir::new("isc-context");
    let raw = b"\x8b\x01\x00\x00";
    let base = context("base");
    let mut cache = make_cache(tmp.path(), "development", "task-a", base.clone());
    cache
        .put_effect("arm", raw, &effect_json(&["x0"], true))
        .unwrap();
    assert!(cache.get_effect("arm", raw).unwrap().is_some());
    for field in [
        "semantics_digest",
        "decoder_digest",
        "environment_digest",
        "algorithm_digest",
    ] {
        let mut digests = base.as_dict();
        digests.insert(
            field,
            J::str(isc::sha256_text(&format!("changed-{field}"))),
        );
        let ctx = isc::context_from_digests(&digests).unwrap();
        let mut other = make_cache(tmp.path(), "development", "task-a", ctx);
        assert!(
            other.get_effect("arm", raw).unwrap().is_none(),
            "{field} did not invalidate"
        );
    }
}

#[test]
fn corrupt_tampered_and_poisoned_entries_are_refused() {
    let tmp = TempDir::new("isc-corrupt");
    let raw = b"\x8b\x01\x00\x00";
    let effect = effect_json(&["x0"], true);
    let mut cache = make_cache(tmp.path(), "development", "task-a", context("1"));
    cache.put_effect("arm", raw, &effect).unwrap();
    let (key, _) = cache.effect_key("arm", raw).unwrap();
    let path = entry_path(&cache, isc::KIND_EFFECT, &key);

    assert!(!cache.put_effect("arm", raw, &effect).unwrap());
    let reason = refusal_reason(cache.put_effect("arm", raw, &effect_json(&["x1"], true)));
    assert_eq!(reason, "immutable-entry-conflict");

    let original = fs::read_to_string(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&path, "{not-json").unwrap();
    let reason = refusal_reason(cache.get_effect("arm", raw));
    assert_eq!(reason, "malformed-entry");
    fs::write(&path, &original).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();

    let entry = parse_j_file(&path);
    let mut tampered = entry.clone();
    set_path(
        &mut tampered,
        &["payload", "effect", "writes_flags"],
        J::Bool(false),
    );
    write_entry(&path, &tampered);
    let reason = refusal_reason(cache.get_effect("arm", raw));
    assert_eq!(reason, "entry-hash-mismatch");

    let mut tampered = entry.clone();
    set_path(
        &mut tampered,
        &["payload", "effect", "writes_flags"],
        J::Bool(false),
    );
    if let Some(members) = tampered.as_obj_mut() {
        members.retain(|(key, _)| key != "entry_sha256");
    }
    let digest = isc::sha256_text(&isc::canonical_json(&tampered));
    tampered.insert("entry_sha256", J::str(digest));
    write_entry(&path, &tampered);
    let reason = refusal_reason(cache.get_effect("arm", raw));
    assert_eq!(reason, "payload-hash-mismatch");

    let mut poisoned = entry.clone();
    set_path(
        &mut poisoned,
        &["provenance", "tags"],
        J::arr(vec![J::str("target-certificate")]),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    let reason = refusal_reason(cache.get_effect("arm", raw));
    assert_eq!(reason, "prohibited-provenance");

    let mut wrong_schema = entry.clone();
    wrong_schema.insert("schema_version", J::int(999));
    let wrong_schema = rewrite_hashes(&wrong_schema);
    write_entry(&path, &wrong_schema);
    let reason = refusal_reason(cache.get_effect("arm", raw));
    assert_eq!(reason, "schema-version-mismatch");

    fs::remove_file(&path).unwrap();
    let link_target = tmp.path().join("elsewhere.json");
    fs::write(&link_target, &original).unwrap();
    symlink(&link_target, &path).unwrap();
    let reason = refusal_reason(cache.get_effect("arm", raw));
    assert_eq!(reason, "symlink-refused");

    let mut prefix_cache = make_cache(tmp.path(), "development", "prefix-corrupt", context("1"));
    let prefix = vec![make_instruction(b"\x01\x00\x00\x00", "add", &["x0", "x0", "x1"])];
    prefix_cache
        .simulate_routine("arm", &prefix, None, true)
        .unwrap();
    let initial_digest = core::state_digest(&core::initial_state("arm").unwrap());
    let (pkey, _) = prefix_cache
        .prefix_key("arm", b"\x01\x00\x00\x00", 1, &initial_digest)
        .unwrap();
    let ppath = entry_path(&prefix_cache, isc::KIND_PREFIX, &pkey);
    fs::set_permissions(&ppath, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&ppath, "{}").unwrap();
    let reason = refusal_reason(prefix_cache.get_prefix(
        "arm",
        b"\x01\x00\x00\x00",
        1,
        &initial_digest,
    ));
    assert_eq!(reason, "entry-schema-mismatch");
}

#[test]
fn namespace_identity_is_immutable() {
    let tmp = TempDir::new("isc-ns");
    let ctx = context("1");
    let cache = make_cache(tmp.path(), "development", "task-a", ctx.clone());
    assert_eq!(cache.namespace, "task-task-a");
    let identity = cache.namespace_dir.join(".namespace.json");
    let mut entry = parse_j_file(&identity);
    entry.insert("task_id", J::str("task-other"));
    fs::set_permissions(&identity, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&identity, format!("{}\n", isc::canonical_json(&entry))).unwrap();
    let error = InstructionSimCache::new(
        &tmp.path().join("cache"),
        &ctx,
        "development",
        "task-a",
        None,
    )
    .err()
    .unwrap();
    match error {
        CacheError::Refusal { reason, .. } => {
            assert_eq!(reason, "namespace-identity-mismatch")
        }
        other => panic!("expected refusal, got {other:?}"),
    }
    let error = InstructionSimCache::new(
        &tmp.path().join("sealed"),
        &ctx,
        "sealed",
        "task-a",
        Some("shared"),
    )
    .err()
    .unwrap();
    match error {
        CacheError::Refusal { reason, .. } => assert_eq!(reason, "sealed-namespace-refused"),
        other => panic!("expected refusal, got {other:?}"),
    }
}

#[test]
fn sealed_policy_refuses_cross_task_and_prohibited_reuse() {
    let tmp = TempDir::new("isc-sealed");
    let raw = b"\x8b\x01\x00\x00";
    let effect = effect_json(&["x0"], true);
    let ctx = context("1");
    let mut task_a = make_cache(tmp.path(), "sealed", "sealed-a", ctx.clone());
    let mut task_b = make_cache(tmp.path(), "sealed", "sealed-b", ctx.clone());
    task_a.put_effect("arm", raw, &effect).unwrap();
    let (key, _) = task_a.effect_key("arm", raw).unwrap();
    let source_path = entry_path(&task_a, isc::KIND_EFFECT, &key);
    let cross_path = entry_path(&task_b, isc::KIND_EFFECT, &key);
    // Python `shutil.copyfile` writes data with default permissions, not the
    // source's 0444 mode, so the destination stays overwritable.
    fs::write(&cross_path, fs::read(&source_path).unwrap()).unwrap();
    let reason = refusal_reason(task_b.get_effect("arm", raw));
    assert_eq!(reason, "sealed-cross-task-reuse");

    let mut dev = make_cache(tmp.path(), "development", "sealed-b", ctx.clone());
    dev.put_effect("arm", raw, &effect).unwrap();
    fs::write(
        &cross_path,
        fs::read(entry_path(&dev, isc::KIND_EFFECT, &key)).unwrap(),
    )
    .unwrap();
    let reason = refusal_reason(task_b.get_effect("arm", raw));
    assert_eq!(reason, "sealed-cross-task-reuse");

    let valid = parse_j_file(&source_path);
    for tag in ["target-certificate", "obstruction", "dev-hint"] {
        let mut poisoned = valid.clone();
        set_path(
            &mut poisoned,
            &["scope", "task_id"],
            J::str("sealed-b"),
        );
        set_path(
            &mut poisoned,
            &["scope", "namespace"],
            J::str("task-sealed-b"),
        );
        set_path(
            &mut poisoned,
            &["provenance", "tags"],
            J::arr(vec![J::str(tag)]),
        );
        let poisoned = rewrite_hashes(&poisoned);
        write_entry(&cross_path, &poisoned);
        let reason = refusal_reason(task_b.get_effect("arm", raw));
        assert_eq!(reason, "prohibited-provenance", "{tag}");
    }

    let mut poisoned = valid.clone();
    set_path(&mut poisoned, &["scope", "task_id"], J::str("sealed-b"));
    set_path(
        &mut poisoned,
        &["scope", "namespace"],
        J::str("task-sealed-b"),
    );
    set_path(
        &mut poisoned,
        &["provenance", "source"],
        J::str("task-local-simulation"),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&cross_path, &poisoned);
    let reason = refusal_reason(task_b.get_effect("arm", raw));
    assert_eq!(reason, "sealed-provenance-refused");
    assert!(task_a.get_effect("arm", raw).unwrap().is_some());
}

#[test]
fn cli_measure_real_objects_reports_equivalence_and_hits() {
    let tmp = TempDir::new("isc-cli-dev");
    let arm_add = repo_root().join("tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o");
    let x86_add = repo_root().join("tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o");
    let workdir = tmp.path().join("measure");
    let out = tmp.path().join("report.json");
    let args = vec![
        "--root".to_string(),
        repo_root().to_string_lossy().into_owned(),
        "measure".into(),
        "--objects".into(),
        arm_add.to_string_lossy().into_owned(),
        x86_add.to_string_lossy().into_owned(),
        "--workdir".into(),
        workdir.to_string_lossy().into_owned(),
        "--mode".into(),
        "development".into(),
        "--task-id".into(),
        "t1111165-test".into(),
        "--passes".into(),
        "2".into(),
        "--out".into(),
        out.to_string_lossy().into_owned(),
    ];
    let result = run_bin_in("instruction_sim_cache", &args, &repo_root(), &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report = parse_j_file(&out);
    assert!(report.get("equivalence_ok").and_then(J::as_bool).unwrap());
    let objects = report.get("objects").and_then(J::as_arr).unwrap();
    assert_eq!(objects.len(), 2);
    for obj in objects {
        assert!(obj.get("equal_to_uncached").and_then(J::as_bool).unwrap());
        assert_eq!(
            obj.get("cached_state_sha256").and_then(J::as_str),
            obj.get("uncached_state_sha256").and_then(J::as_str)
        );
    }
    let passes = report.get("passes").and_then(J::as_arr).unwrap();
    let pass1 = &passes[0];
    let stats1 = pass1.get("stats").unwrap();
    assert!(stats1.get("effect_lookups").and_then(J::as_i64).unwrap() > 0);
    assert!(stats1.get("effect_hits").and_then(J::as_i64).unwrap() > 0);
    assert!(
        stats1
            .get("prefix_entries_written")
            .and_then(J::as_i64)
            .unwrap()
            > 0
    );
    let pass2 = &passes[1];
    assert_eq!(
        pass2
            .get("rates")
            .and_then(|r| r.get("prefix_routine_hit_rate"))
            .and_then(J::as_f64),
        Some(1.0)
    );
    assert_eq!(
        pass2
            .get("rates")
            .and_then(|r| r.get("prefix_step_reuse_rate"))
            .and_then(J::as_f64),
        Some(1.0)
    );
    assert_eq!(
        pass2
            .get("stats")
            .and_then(|s| s.get("effect_lookups"))
            .and_then(J::as_i64),
        Some(0)
    );
    assert_eq!(
        pass2
            .get("stats")
            .and_then(|s| s.get("prefix_steps_reused"))
            .and_then(J::as_i64),
        Some(116)
    );
}

#[test]
fn sealed_cli_measure_works_task_local() {
    let tmp = TempDir::new("isc-cli-sealed");
    let arm_add = repo_root().join("tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o");
    let workdir = tmp.path().join("sealed_measure");
    let args = vec![
        "--root".to_string(),
        repo_root().to_string_lossy().into_owned(),
        "measure".into(),
        "--objects".into(),
        arm_add.to_string_lossy().into_owned(),
        "--workdir".into(),
        workdir.to_string_lossy().into_owned(),
        "--mode".into(),
        "sealed".into(),
        "--task-id".into(),
        "t1111165-sealed".into(),
        "--passes".into(),
        "1".into(),
    ];
    let result = run_bin_in("instruction_sim_cache", &args, &repo_root(), &[]);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let report = parse_j(&result.stdout);
    assert!(report.get("equivalence_ok").and_then(J::as_bool).unwrap());
    assert_eq!(report.get("mode").and_then(J::as_str), Some("sealed"));
    assert_eq!(
        report.get("objects").and_then(J::as_arr).map(|a| a.len()),
        Some(1)
    );
}

#[test]
fn effect_model_matches_known_shapes() {
    let cases: Vec<(&str, &str, Vec<&str>, Vec<&str>, bool, bool, bool)> = vec![
        (
            "arm",
            "adds",
            vec!["x8", "x8", "x9"],
            vec!["x8"],
            true,
            false,
            false,
        ),
        (
            "arm",
            "ldr",
            vec!["x7", "[x3, x6, lsl #3]"],
            vec!["x7"],
            false,
            false,
            false,
        ),
        (
            "arm",
            "str",
            vec!["x7", "[x1, x6, lsl #3]"],
            vec![],
            false,
            true,
            false,
        ),
        (
            "x86",
            "adcq",
            vec!["rax", "qword ptr [r9]"],
            vec!["rax"],
            true,
            false,
            false,
        ),
        (
            "x86",
            "mov",
            vec!["qword ptr [rsi]", "rax"],
            vec![],
            false,
            true,
            false,
        ),
        (
            "x86",
            "push",
            vec!["rbx"],
            vec!["rsp"],
            false,
            true,
            false,
        ),
    ];
    for (arch, mnemonic, operands, registers, writes_flags, writes_memory, control_flow) in cases {
        let operands: Vec<String> = operands.into_iter().map(str::to_string).collect();
        let effect = core::decode_instruction_effect(arch, mnemonic, &operands)
            .unwrap_or_else(|e| panic!("{arch} {mnemonic}: {e}"));
        let canonical = isc::canonical_effect_j(&effect.to_json()).unwrap();
        let expected = J::obj(vec![
            (
                "registers",
                J::arr(registers.into_iter().map(J::str).collect()),
            ),
            ("writes_flags", J::Bool(writes_flags)),
            ("writes_memory", J::Bool(writes_memory)),
            ("control_flow", J::Bool(control_flow)),
        ]);
        assert_eq!(
            isc::canonical_json(&canonical),
            isc::canonical_json(&expected),
            "{arch} {mnemonic}"
        );
    }
    assert!(core::decode_instruction_effect("arm", "made_up_op", &["x0".into()]).is_err());
}
