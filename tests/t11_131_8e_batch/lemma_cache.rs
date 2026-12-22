//! Ported `tests/test_lemma_cache.py` (T11.131.8e).
//!
//! Exercises the native lemma cache library and CLI on bounded temporary
//! caches, synthetic graphs and the committed evidence/lemma records. The
//! native library has no pluggable rechecker argument; the equivalent
//! `local_rechecker` counts and reuse sets are asserted. No Python runtime, no
//! kernel run, no network.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use tekmerion::tools::lemma_cache::{
    self as lc, LemmaCache, LemmaContext, LemmaError, GRAPH_SCHEMA, PROTOCOL,
    REPORT_SCHEMA, SCHEMA_VERSION,
};
use tekmerion::tools::py_json::J;

use crate::support::*;

fn hexd(label: &str) -> String {
    lc::sha256_text(label)
}

fn make_context(seed: &str) -> LemmaContext {
    LemmaContext::new(
        &hexd(&format!("semantics-{seed}")),
        &hexd(&format!("type-{seed}")),
        &hexd(&format!("definition-{seed}")),
        vec![
            "ETA_AX".to_string(),
            "SELECT_AX".to_string(),
            "INFINITY_AX".to_string(),
        ],
        &format!("checker-{seed}"),
        &hexd(&format!("checker-digest-{seed}")),
        &hexd(&format!("algorithm-{seed}")),
        "lemma-cache-incremental-v1",
    )
    .unwrap()
}

fn make_result(material: &J, token: &str) -> J {
    let proof = lc::sha256_text(&format!(
        "proof:{token}:{}",
        lc::key_for_material(material)
    ));
    let dep_len = material
        .get("dependency_closure")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0) as i64;
    let axioms = material
        .get("axiom_policy")
        .cloned()
        .unwrap_or_else(|| J::arr(Vec::new()));
    J::obj(vec![
        ("status", J::str("proved")),
        ("proof_digest", J::str(proof)),
        ("steps", J::int(1 + dep_len)),
        ("axioms_used", axioms),
    ])
}

fn entry_path(cache: &LemmaCache, key: &str) -> PathBuf {
    cache.entries_dir.join(format!("lemma-{key}.json"))
}

fn write_entry(path: &Path, entry: &J) {
    if path.exists() {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    fs::write(path, format!("{}\n", lc::canonical_json(entry))).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o444)).unwrap();
}

fn rewrite_hashes(entry: &J) -> J {
    let mut out = entry.clone();
    if let Some(members) = out.as_obj_mut() {
        members.retain(|(key, _)| key != "entry_sha256");
    }
    let payload = out.get("payload").cloned().unwrap();
    let payload_sha = lc::sha256_text(&lc::canonical_json(&payload));
    out.insert("payload_sha256", J::str(payload_sha));
    let entry_sha = lc::sha256_text(&lc::canonical_json(&out));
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

fn refusal_reason<T: std::fmt::Debug>(result: Result<T, LemmaError>) -> String {
    match result {
        Err(LemmaError::Refusal { reason, .. }) => reason,
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn at<'a>(value: &'a J, path: &[&str]) -> &'a J {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    current
}

fn i_at(value: &J, path: &[&str]) -> i64 {
    at(value, path).as_i64().unwrap_or(0)
}

fn b_at(value: &J, path: &[&str]) -> bool {
    at(value, path).as_bool().unwrap_or(false)
}

fn strings_at(value: &J, path: &[&str]) -> Vec<String> {
    at(value, path)
        .as_arr()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn small_graph() -> J {
    J::obj(vec![
        ("schema", J::str(GRAPH_SCHEMA)),
        (
            "nodes",
            J::arr(vec![
                J::obj(vec![
                    ("id", J::str("A0")),
                    ("kind", J::str("artifact")),
                    ("digest", J::str(hexd("artifact-0"))),
                ]),
                J::obj(vec![
                    ("id", J::str("A1")),
                    ("kind", J::str("artifact")),
                    ("digest", J::str(hexd("artifact-1"))),
                ]),
                J::obj(vec![
                    ("id", J::str("L1")),
                    ("kind", J::str("lemma")),
                    ("statement", J::str("forall x. x = x")),
                    ("depends_on", J::arr(vec![J::str("A0")])),
                ]),
                J::obj(vec![
                    ("id", J::str("L2")),
                    ("kind", J::str("lemma")),
                    ("statement", J::str("forall x y. x = y ==> y = x")),
                    ("depends_on", J::arr(vec![J::str("L1")])),
                ]),
                J::obj(vec![
                    ("id", J::str("L3")),
                    ("kind", J::str("lemma")),
                    ("statement", J::str("forall x. x + 0 = x")),
                    ("depends_on", J::arr(Vec::new())),
                ]),
                J::obj(vec![
                    ("id", J::str("O1")),
                    ("kind", J::str("obligation")),
                    ("statement", J::str("ensures add 0 x = x")),
                    ("depends_on", J::arr(vec![J::str("A0"), J::str("L2")])),
                ]),
                J::obj(vec![
                    ("id", J::str("O2")),
                    ("kind", J::str("obligation")),
                    ("statement", J::str("ensures sub x x = 0")),
                    ("depends_on", J::arr(vec![J::str("A1")])),
                ]),
            ]),
        ),
    ])
}

fn make_cache(root: &Path, ctx: &LemmaContext, mode: &str, task_id: &str) -> LemmaCache {
    LemmaCache::new(&root.join("cache"), ctx, mode, task_id, None).unwrap()
}

fn get(
    cache: &mut LemmaCache,
    statement: Option<&str>,
    dependencies: Option<&[String]>,
) -> Result<Option<J>, LemmaError> {
    cache.get(statement, None, dependencies)
}

fn put_result(
    cache: &mut LemmaCache,
    statement: Option<&str>,
    dependencies: Option<&[String]>,
    result: &J,
) -> Result<bool, LemmaError> {
    cache.put_result(statement, None, dependencies, result)
}

#[test]
fn cache_hit_miss_and_exact_identity_binding() {
    let tmp = TempDir::new("lc-hit");
    let ctx = make_context("1");
    let mut cache = make_cache(tmp.path(), &ctx, "development", "task-a");
    let statement = "forall x. x + 0 = x";
    let dep = hexd("dependency-1");
    let deps = vec![dep.clone()];
    let (key, material) = cache.lemma_key(Some(statement), None, Some(deps.as_slice())).unwrap();
    assert_eq!(
        material.get("statement_digest").and_then(J::as_str),
        Some(lc::canonical_statement_digest(statement).unwrap().as_str())
    );
    assert_eq!(
        strings_at(&material, &["dependency_closure"]),
        vec![dep.clone()]
    );
    assert_eq!(
        material.get("protocol").and_then(J::as_str),
        Some(lc::PROTOCOL)
    );
    assert!(get(&mut cache, Some(statement), Some(deps.as_slice())).unwrap().is_none());
    assert_eq!(cache.stats.misses, 1);
    assert_eq!(cache.stats.hits, 0);

    let result = make_result(&material, "ok");
    assert!(put_result(&mut cache, Some(statement), Some(deps.as_slice()), &result).unwrap());
    let payload = get(&mut cache, Some(statement), Some(deps.as_slice()))
        .unwrap()
        .expect("payload");
    assert_eq!(
        payload.get("statement_digest").and_then(J::as_str),
        material.get("statement_digest").and_then(J::as_str)
    );
    assert_eq!(
        at(&payload, &["result", "proof_digest"]).as_str(),
        at(&result, &["proof_digest"]).as_str()
    );
    assert_eq!(cache.stats.hits, 1);

    assert!(!put_result(&mut cache, Some(statement), Some(deps.as_slice()), &result).unwrap());
    let conflict = make_result(&material, "different");
    let reason = refusal_reason(put_result(
        &mut cache,
        Some(statement),
        Some(deps.as_slice()),
        &conflict,
    ));
    assert_eq!(reason, "immutable-entry-conflict");

    let (key_stmt, _) = cache
        .lemma_key(Some("forall x. x + 1 = x"), None, Some(deps.as_slice()))
        .unwrap();
    assert_ne!(key_stmt, key);
    assert!(get(&mut cache, Some("forall x. x + 1 = x"), Some(deps.as_slice()))
        .unwrap()
        .is_none());
    let deps2 = vec![hexd("dependency-2")];
    let (key_dep, _) = cache.lemma_key(Some(statement), None, Some(&deps2)).unwrap();
    assert_ne!(key_dep, key);
    assert!(get(&mut cache, Some(statement), Some(&deps2))
        .unwrap()
        .is_none());

    let mut variants: Vec<(&str, LemmaContext)> = Vec::new();
    let mut c = ctx.clone();
    c.semantics_digest = hexd("changed-semantics");
    variants.push(("semantics_digest", c));
    let mut c = ctx.clone();
    c.type_context_digest = hexd("changed-type");
    variants.push(("type_context_digest", c));
    let mut c = ctx.clone();
    c.definition_context_digest = hexd("changed-definition");
    variants.push(("definition_context_digest", c));
    let mut c = ctx.clone();
    c.axiom_policy = vec!["CUT_AX".into(), "ETA_AX".into()];
    variants.push(("axiom_policy", c));
    let mut c = ctx.clone();
    c.checker_id = "other-checker".into();
    variants.push(("checker_id", c));
    let mut c = ctx.clone();
    c.checker_digest = hexd("changed-checker");
    variants.push(("checker_digest", c));
    let mut c = ctx.clone();
    c.algorithm_digest = hexd("changed-algorithm");
    variants.push(("algorithm_digest", c));
    let mut c = ctx.clone();
    c.algorithm_version = "lemma-cache-v2".into();
    variants.push(("algorithm_version", c));

    for (field_name, variant) in variants {
        let mut other = make_cache(tmp.path(), &variant, "development", "task-a");
        let (other_key, other_material) = other
            .lemma_key(Some(statement), None, Some(deps.as_slice()))
            .unwrap();
        assert_ne!(other_key, key, "{field_name} did not change key");
        assert!(
            get(&mut other, Some(statement), Some(deps.as_slice()))
                .unwrap()
                .is_none(),
            "{field_name} did not miss"
        );
        assert_ne!(
            lc::key_for_material(&other_material),
            lc::key_for_material(&material),
            "{field_name} did not change material"
        );
    }

    let stmt_digest = lc::canonical_statement_digest(statement).unwrap();
    let next_schema = lc::build_identity_material(
        &stmt_digest,
        Some(deps.as_slice()),
        &ctx,
        SCHEMA_VERSION as i64 + 1,
    )
    .unwrap();
    assert_ne!(lc::key_for_material(&next_schema), key);
}

#[test]
fn corrupt_tampered_and_poisoned_entries_are_refused() {
    let tmp = TempDir::new("lc-corrupt");
    let ctx = make_context("1");
    let mut cache = make_cache(tmp.path(), &ctx, "development", "task-a");
    let statement = "forall x. x + 0 = x";
    let dep = hexd("dep");
    let deps = vec![dep];
    let (key, material) = cache.lemma_key(Some(statement), None, Some(deps.as_slice())).unwrap();
    let result = make_result(&material, "ok");
    put_result(&mut cache, Some(statement), Some(deps.as_slice()), &result).unwrap();
    let path = entry_path(&cache, &key);
    let original = fs::read_to_string(&path).unwrap();
    let entry = parse_j_file(&path);

    let restore = || {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&path, &original).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    };
    let expect = |cache: &mut LemmaCache, deps: &[String], reason: &str| {
        let got = refusal_reason(get(cache, Some(statement), Some(deps)));
        assert_eq!(got, reason);
    };

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&path, "{not-json").unwrap();
    expect(&mut cache, &deps, "malformed-entry");
    restore();

    let mut tampered = entry.clone();
    set_path(&mut tampered, &["payload", "result", "status"], J::str("unproved"));
    write_entry(&path, &tampered);
    expect(&mut cache, &deps, "entry-hash-mismatch");
    restore();

    let mut tampered = entry.clone();
    set_path(&mut tampered, &["payload", "result", "steps"], J::int(99));
    if let Some(members) = tampered.as_obj_mut() {
        members.retain(|(key, _)| key != "entry_sha256");
    }
    let digest = lc::sha256_text(&lc::canonical_json(&tampered));
    tampered.insert("entry_sha256", J::str(digest));
    write_entry(&path, &tampered);
    expect(&mut cache, &deps, "payload-hash-mismatch");
    restore();

    let mut poisoned = entry.clone();
    poisoned.insert("schema_version", J::int(999));
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "schema-version-mismatch");
    restore();

    let mut poisoned = entry.clone();
    set_path(
        &mut poisoned,
        &["provenance", "tags"],
        J::arr(vec![J::str("target-certificate")]),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "prohibited-provenance");
    restore();

    let mut poisoned = entry.clone();
    poisoned.insert("capability", J::str("generic-instruction-effect"));
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "capability-refused");
    restore();

    let mut poisoned = entry.clone();
    set_path(
        &mut poisoned,
        &["provenance", "source"],
        J::str("sealed-task-local-recheck"),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "provenance-source-refused");
    restore();

    let mut poisoned = entry.clone();
    set_path(
        &mut poisoned,
        &["payload", "statement_digest"],
        J::str(hexd("different-statement")),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "payload-mismatch");
    restore();

    let mut poisoned = entry.clone();
    set_path(
        &mut poisoned,
        &["key_material", "checker_id"],
        J::str("other-checker"),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "key-material-mismatch");
    restore();

    let mut poisoned = entry.clone();
    set_path(
        &mut poisoned,
        &["payload", "result", "axioms_used"],
        J::arr(vec![J::str("OUTSIDE_AX")]),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&path, &poisoned);
    expect(&mut cache, &deps, "payload-schema-mismatch");
    restore();

    fs::remove_file(&path).unwrap();
    let target = tmp.path().join("elsewhere.json");
    fs::write(&target, &original).unwrap();
    symlink(&target, &path).unwrap();
    expect(&mut cache, &deps, "symlink-refused");
    fs::remove_file(&path).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&target, &original).unwrap();
    write_entry(&path, &entry);

    let identity = cache.namespace_dir.join(".namespace.json");
    let mut identity_entry = parse_j_file(&identity);
    identity_entry.insert("task_id", J::str("task-other"));
    fs::set_permissions(&identity, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(
        &identity,
        format!("{}\n", lc::canonical_json(&identity_entry)),
    )
    .unwrap();
    let error = LemmaCache::new(
        &tmp.path().join("cache"),
        &ctx,
        "development",
        "task-a",
        None,
    )
    .err()
    .unwrap();
    match error {
        LemmaError::Refusal { reason, .. } => {
            assert_eq!(reason, "namespace-identity-mismatch")
        }
        other => panic!("expected refusal, got {other:?}"),
    }
}

#[test]
fn sealed_policy_refuses_cross_task_and_dev_entries() {
    let tmp = TempDir::new("lc-sealed");
    let statement = "forall x. x + 0 = x";
    let dep = hexd("dep");
    let deps = vec![dep];
    let ctx = make_context("1");
    let mut task_a = LemmaCache::new(
        &tmp.path().join("sealed"),
        &ctx,
        "sealed",
        "sealed-a",
        None,
    )
    .unwrap();
    let mut task_b = LemmaCache::new(
        &tmp.path().join("sealed"),
        &ctx,
        "sealed",
        "sealed-b",
        None,
    )
    .unwrap();
    let (key, material) = task_a.lemma_key(Some(statement), None, Some(deps.as_slice())).unwrap();
    task_a
        .put_result(Some(statement), None, Some(deps.as_slice()), &make_result(&material, "ok"))
        .unwrap();
    let source_path = entry_path(&task_a, &key);
    let cross_path = entry_path(&task_b, &key);

    // Python `shutil.copyfile` writes data with default permissions, not the
    // source's 0444 mode, so the destination stays overwritable.
    fs::write(&cross_path, fs::read(&source_path).unwrap()).unwrap();
    let reason = refusal_reason(get(&mut task_b, Some(statement), Some(deps.as_slice())));
    assert_eq!(reason, "sealed-cross-task-reuse");

    let mut dev = LemmaCache::new(
        &tmp.path().join("dev"),
        &ctx,
        "development",
        "sealed-b",
        None,
    )
    .unwrap();
    dev.put_result(
        Some(statement),
        None,
        Some(deps.as_slice()),
        &make_result(&material, "ok"),
    )
    .unwrap();
    fs::write(
        &cross_path,
        fs::read(entry_path(&dev, &key)).unwrap(),
    )
    .unwrap();
    let reason = refusal_reason(get(&mut task_b, Some(statement), Some(deps.as_slice())));
    assert_eq!(reason, "sealed-cross-task-reuse");

    let dev_entry = parse_j_file(&entry_path(&dev, &key));
    let mut poisoned = dev_entry.clone();
    poisoned.insert(
        "scope",
        J::obj(vec![
            ("mode", J::str("sealed")),
            ("namespace", J::str("task-sealed-b")),
            ("task_id", J::str("sealed-b")),
        ]),
    );
    let poisoned = rewrite_hashes(&poisoned);
    write_entry(&cross_path, &poisoned);
    let reason = refusal_reason(get(&mut task_b, Some(statement), Some(deps.as_slice())));
    assert_eq!(reason, "sealed-provenance-refused");

    assert!(get(&mut task_a, Some(statement), Some(deps.as_slice()))
        .unwrap()
        .is_some());

    let error = LemmaCache::new(
        &tmp.path().join("sealed"),
        &ctx,
        "sealed",
        "sealed-a",
        Some("shared"),
    )
    .err()
    .unwrap();
    match error {
        LemmaError::Refusal { reason, .. } => assert_eq!(reason, "sealed-namespace-refused"),
        other => panic!("expected refusal, got {other:?}"),
    }
    let error = LemmaCache::new(
        &tmp.path().join("dev"),
        &ctx,
        "development",
        "task-a",
        Some("task-other"),
    )
    .err()
    .unwrap();
    match error {
        LemmaError::Refusal { reason, .. } => assert_eq!(reason, "namespace-outside-task"),
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn run_sequence(root: &Path, ctx: &LemmaContext, graph: &J) -> (J, J, J, J) {
    let mut cache = LemmaCache::new(root, ctx, "development", "task-inc", None).unwrap();
    let cold = lc::recheck_graph(&mut cache, graph, &[], true).unwrap();
    let warm = lc::recheck_graph(&mut cache, graph, &[], true).unwrap();

    let mut changed_graph = graph.clone();
    for node in changed_graph
        .get_mut("nodes")
        .and_then(J::as_arr_mut)
        .unwrap()
        .iter_mut()
    {
        if node.get("id").and_then(J::as_str) == Some("A0") {
            node.insert("digest", J::str(hexd("changed-artifact-0")));
        }
    }
    let inc_artifact = lc::recheck_graph(
        &mut cache,
        &changed_graph,
        &["A0".to_string()],
        true,
    )
    .unwrap();

    let mut lemma_graph = graph.clone();
    for node in lemma_graph
        .get_mut("nodes")
        .and_then(J::as_arr_mut)
        .unwrap()
        .iter_mut()
    {
        if node.get("id").and_then(J::as_str) == Some("L1") {
            let statement = format!(
                "{} (* changed *)",
                node.get("statement").and_then(J::as_str).unwrap_or("")
            );
            node.insert("statement", J::str(statement));
            if let Some(members) = node.as_obj_mut() {
                members.retain(|(key, _)| key != "statement_digest");
            }
        }
    }
    let inc_lemma = lc::recheck_graph(&mut cache, &lemma_graph, &["L1".to_string()], true).unwrap();
    (cold, warm, inc_artifact, inc_lemma)
}

#[test]
fn incremental_impact_report_is_deterministic() {
    let tmp = TempDir::new("lc-impact");
    let graph = small_graph();
    let ctx = make_context("1");
    let (cold1, warm1, art1, lem1) = run_sequence(&tmp.path().join("one/cache"), &ctx, &graph);
    let (cold2, warm2, art2, lem2) = run_sequence(&tmp.path().join("two/cache"), &ctx, &graph);
    assert_eq!(
        lc::canonical_json(&cold1),
        lc::canonical_json(&cold2)
    );
    assert_eq!(
        lc::canonical_json(&warm1),
        lc::canonical_json(&warm2)
    );
    assert_eq!(
        lc::canonical_json(&art1),
        lc::canonical_json(&art2)
    );
    assert_eq!(
        lc::canonical_json(&lem1),
        lc::canonical_json(&lem2)
    );
    assert_eq!(
        at(&art1, &["report_digest"]).as_str(),
        at(&art2, &["report_digest"]).as_str()
    );
    assert_eq!(
        at(&lem1, &["report_digest"]).as_str(),
        at(&lem2, &["report_digest"]).as_str()
    );

    assert_eq!(at(&cold1, &["schema"]).as_str(), Some(REPORT_SCHEMA));
    assert_eq!(i_at(&cold1, &["counts", "rechecker_calls"]), 5);
    assert_eq!(i_at(&cold1, &["counts", "reused"]), 0);
    assert_eq!(strings_at(&cold1, &["revalidated"]).len(), 5);
    assert_eq!(i_at(&warm1, &["counts", "rechecker_calls"]), 0);
    assert_eq!(i_at(&warm1, &["counts", "cache_hits"]), 5);
    assert_eq!(strings_at(&warm1, &["reused"]).len(), 5);

    assert_eq!(strings_at(&art1, &["changed_nodes"]), vec!["A0"]);
    assert_eq!(strings_at(&art1, &["affected_lemmas"]), vec!["L1", "L2"]);
    assert_eq!(strings_at(&art1, &["affected_obligations"]), vec!["O1"]);
    assert_eq!(strings_at(&art1, &["unaffected_lemmas"]), vec!["L3"]);
    assert_eq!(strings_at(&art1, &["unaffected_obligations"]), vec!["O2"]);
    assert_eq!(i_at(&art1, &["counts", "forced_revalidations"]), 3);
    assert_eq!(i_at(&art1, &["counts", "rechecker_calls"]), 3);
    assert_eq!(i_at(&art1, &["counts", "cache_hits"]), 2);
    assert_eq!(i_at(&art1, &["counts", "reused"]), 2);
    assert_eq!(strings_at(&art1, &["reused"]), vec!["L3", "O2"]);
    assert_eq!(strings_at(&art1, &["revalidated"]), vec!["L1", "L2", "O1"]);
    assert!(b_at(&art1, &["admission_ok"]));

    assert_eq!(strings_at(&lem1, &["changed_nodes"]), vec!["L1"]);
    assert_eq!(strings_at(&lem1, &["affected_lemmas"]), vec!["L1", "L2"]);
    assert_eq!(strings_at(&lem1, &["affected_obligations"]), vec!["O1"]);
    assert_eq!(strings_at(&lem1, &["unaffected_lemmas"]), vec!["L3"]);
    assert_eq!(strings_at(&lem1, &["unaffected_obligations"]), vec!["O2"]);
    assert_eq!(i_at(&lem1, &["counts", "rechecker_calls"]), 3);
    assert_eq!(i_at(&lem1, &["counts", "cache_hits"]), 2);
    assert!(b_at(&lem1, &["admission_ok"]));
}

#[test]
fn invalidated_cache_cannot_satisfy_admission() {
    let tmp = TempDir::new("lc-admit");
    let graph = small_graph();
    let ctx_a = make_context("a");
    let cache_root = tmp.path().join("cache");
    let mut cache_a = LemmaCache::new(&cache_root, &ctx_a, "development", "task-admit", None).unwrap();
    let cold = lc::recheck_graph(&mut cache_a, &graph, &[], true).unwrap();
    assert!(b_at(&cold, &["admission_ok"]));
    assert_eq!(i_at(&cold, &["counts", "rechecker_calls"]), 5);

    let mut ctx_b = ctx_a.clone();
    ctx_b.semantics_digest = hexd("semantics-b");
    let mut cache_b = LemmaCache::new(&cache_root, &ctx_b, "development", "task-admit", None).unwrap();
    let statement = "forall x. x + 0 = x";
    assert!(get(&mut cache_a, Some(statement), None).unwrap().is_some());
    assert!(get(&mut cache_b, Some(statement), None).unwrap().is_none());
    let reason = refusal_reason(lc::recheck_graph(&mut cache_b, &graph, &[], false));
    assert_eq!(reason, "admission-refused-cache-miss");

    let refreshed = lc::recheck_graph(&mut cache_b, &graph, &[], true).unwrap();
    assert!(b_at(&refreshed, &["admission_ok"]));
    assert_eq!(i_at(&refreshed, &["counts", "rechecker_calls"]), 5);
    let admitted = lc::recheck_graph(&mut cache_b, &graph, &[], false).unwrap();
    assert!(b_at(&admitted, &["admission_ok"]));
    assert_eq!(i_at(&admitted, &["counts", "reused"]), 5);
    assert_eq!(i_at(&admitted, &["counts", "rechecker_calls"]), 0);

    let reason = refusal_reason(lc::recheck_graph(
        &mut cache_b,
        &graph,
        &["L3".to_string()],
        false,
    ));
    assert_eq!(reason, "admission-refused-affected-node");

    let mut changed_graph = graph.clone();
    for node in changed_graph
        .get_mut("nodes")
        .and_then(J::as_arr_mut)
        .unwrap()
        .iter_mut()
    {
        if node.get("id").and_then(J::as_str) == Some("L3") {
            let statement = format!(
                "{} (* changed *)",
                node.get("statement").and_then(J::as_str).unwrap_or("")
            );
            node.insert("statement", J::str(statement));
            if let Some(members) = node.as_obj_mut() {
                members.retain(|(key, _)| key != "statement_digest");
            }
        }
    }
    let reason = refusal_reason(lc::recheck_graph(
        &mut cache_b,
        &changed_graph,
        &[],
        false,
    ));
    assert_eq!(reason, "admission-refused-cache-miss");

    let (key, _) = cache_b.lemma_key(Some(statement), None, None).unwrap();
    let path = entry_path(&cache_b, &key);
    let mut tampered = parse_j_file(&path);
    set_path(&mut tampered, &["payload", "result", "steps"], J::int(777));
    write_entry(&path, &tampered);
    let reason = refusal_reason(lc::recheck_graph(&mut cache_b, &graph, &[], false));
    assert_eq!(reason, "entry-hash-mismatch");
    let reason = refusal_reason(lc::recheck_graph(&mut cache_b, &graph, &[], true));
    assert_eq!(reason, "entry-hash-mismatch");
}

fn cli(args: &[String]) -> Run {
    run_bin_in("lemma_cache", args, &repo_root(), &[])
}

#[test]
fn cli_recheck_context_and_demo() {
    let tmp = TempDir::new("lc-cli");
    let root = repo_root();
    let root_arg = root.to_string_lossy().into_owned();
    let context_run = cli(&["--root".into(), root_arg.clone(), "context".into()]);
    assert_eq!(context_run.code, 0, "{}", context_run.stderr);
    let context_doc = parse_j(&context_run.stdout);
    assert!(context_doc.get("context").is_some());
    let ctx = lc::lemma_context_from_dict(context_doc.get("context").unwrap()).unwrap();
    assert!(!ctx.axiom_policy.is_empty());

    let graph_path = tmp.path().join("graph.json");
    fs::write(&graph_path, small_graph().dumps_canonical(false)).unwrap();
    let workdir = tmp.path().join("recheck");
    let out = tmp.path().join("report.json");
    let run = cli(&[
        "--root".into(),
        root_arg.clone(),
        "recheck".into(),
        "--graph".into(),
        graph_path.to_string_lossy().into_owned(),
        "--workdir".into(),
        workdir.to_string_lossy().into_owned(),
        "--mode".into(),
        "development".into(),
        "--task-id".into(),
        "cli-test".into(),
        "--out".into(),
        out.to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    let report = parse_j_file(&out);
    assert_eq!(i_at(&report, &["counts", "rechecker_calls"]), 5);
    assert!(b_at(&report, &["admission_ok"]));

    let warm_run = cli(&[
        "--root".into(),
        root_arg.clone(),
        "recheck".into(),
        "--graph".into(),
        graph_path.to_string_lossy().into_owned(),
        "--workdir".into(),
        workdir.to_string_lossy().into_owned(),
        "--mode".into(),
        "development".into(),
        "--task-id".into(),
        "cli-test".into(),
        "--admit-only".into(),
    ]);
    assert_eq!(warm_run.code, 0, "{}", warm_run.stderr);
    let warm = parse_j(&warm_run.stdout);
    assert_eq!(i_at(&warm, &["counts", "reused"]), 5);
    assert_eq!(i_at(&warm, &["counts", "rechecker_calls"]), 0);

    let changed_run = cli(&[
        "--root".into(),
        root_arg.clone(),
        "recheck".into(),
        "--graph".into(),
        graph_path.to_string_lossy().into_owned(),
        "--workdir".into(),
        workdir.to_string_lossy().into_owned(),
        "--mode".into(),
        "development".into(),
        "--task-id".into(),
        "cli-test".into(),
        "--changed".into(),
        "L3".into(),
        "--admit-only".into(),
    ]);
    assert_ne!(changed_run.code, 0);
    assert!(
        changed_run
            .stderr
            .contains("admission-refused-affected-node"),
        "{}",
        changed_run.stderr
    );

    let demo_dir = tmp.path().join("demo");
    let demo_out = tmp.path().join("demo-report.json");
    let demo_run = cli(&[
        "--root".into(),
        root_arg.clone(),
        "demo".into(),
        "--workdir".into(),
        demo_dir.to_string_lossy().into_owned(),
        "--mode".into(),
        "development".into(),
        "--task-id".into(),
        "cli-demo".into(),
        "--out".into(),
        demo_out.to_string_lossy().into_owned(),
    ]);
    assert_eq!(demo_run.code, 0, "{}", demo_run.stderr);
    let demo = parse_j_file(&demo_out);
    let evidence_text = fs::read_to_string(
        repo_root().join("research/axis-a/evidence-keys.csv"),
    )
    .unwrap();
    let expected_obligations =
        tekmerion::tools::csv::parse_dicts(&evidence_text).unwrap().len() as i64;
    let lemma_decl = |rel: &str| -> i64 {
        let doc = parse_j_file(&repo_root().join(rel));
        doc.get("lemmas")
            .and_then(J::as_arr)
            .map(|items| items.len() as i64)
            .unwrap_or(0)
    };
    let expected_lemmas = lemma_decl("research/axis-a/kernel-lemmas.json")
        + lemma_decl("research/axis-a/conservation-lemmas.json");
    assert_eq!(
        i_at(&demo, &["graph", "obligations"]),
        expected_obligations
    );
    assert_eq!(i_at(&demo, &["graph", "lemmas"]), expected_lemmas);
    let total = i_at(&demo, &["graph", "cached_obligations_and_lemmas"]);
    assert_eq!(total, expected_obligations + expected_lemmas);
    assert_eq!(
        i_at(&demo, &["scenarios", "cold", "counts", "rechecker_calls"]),
        total
    );
    assert_eq!(
        i_at(&demo, &["scenarios", "warm", "counts", "rechecker_calls"]),
        0
    );
    assert_eq!(i_at(&demo, &["scenarios", "warm", "counts", "reused"]), total);
    let artifact_dependents = i_at(&demo, &["changes", "artifact_dependents"]);
    assert_eq!(
        i_at(
            &demo,
            &["scenarios", "incremental_artifact", "counts", "rechecker_calls"]
        ),
        artifact_dependents
    );
    assert_eq!(
        i_at(
            &demo,
            &["scenarios", "incremental_artifact", "counts", "reused"]
        ),
        total - artifact_dependents
    );
    assert_eq!(
        i_at(
            &demo,
            &["scenarios", "incremental_lemma", "counts", "rechecker_calls"]
        ),
        2
    );
    assert_eq!(
        i_at(&demo, &["scenarios", "incremental_lemma", "affected_lemmas"]),
        2
    );
    for name in ["cold", "warm", "incremental_artifact", "incremental_lemma"] {
        assert!(
            at(&demo, &["scenarios", name, "admission_ok"])
                .as_bool()
                .unwrap_or(false),
            "{name}"
        );
    }
    assert_eq!(
        i_at(&demo, &["reuse_savings", "warm_rechecker_calls_avoided"]),
        total
    );
    assert_eq!(at(&demo, &["deterministic_digest"]).as_str().unwrap().len(), 64);

    let demo_dir2 = tmp.path().join("demo2");
    let run2 = cli(&[
        "--root".into(),
        root_arg,
        "demo".into(),
        "--workdir".into(),
        demo_dir2.to_string_lossy().into_owned(),
        "--mode".into(),
        "development".into(),
        "--task-id".into(),
        "cli-demo".into(),
    ]);
    assert_eq!(run2.code, 0, "{}", run2.stderr);
    let demo2 = parse_j(&run2.stdout);
    assert_eq!(
        at(&demo, &["deterministic_digest"]).as_str(),
        at(&demo2, &["deterministic_digest"]).as_str()
    );
}
