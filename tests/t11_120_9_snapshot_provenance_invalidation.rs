//! T11.120.9 tests: production snapshot trust boundary, transitive provenance
//! closure and dependency-directed invalidation.
//!
//! Covers the restore invariant `Restore(s,c)=Ok(v) => Valid(v) & Applicable(v,c)
//! & Admissible(v,c)` with separate validity/applicability/admissibility
//! refusals, checked deserialization (no unchecked or lenient path), transitive
//! provenance closure over every mathematical object kind, validity separated
//! from knowledge admissibility, and dependency-directed invalidation with
//! preserved, invalidated and adversarial-refusal cases.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use tekmerion::tools::canonical_equivalence::KnowledgePolicyFence;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::sha256;
use tekmerion::tools::snapshot_trust_boundary::{
    check_admissible, check_applicable, design_summary, invalidate, make_payload, make_pin,
    restore, restore_canonical_json, semantic_identity, Change, EquivalenceBasis, EquivalenceClaim,
    MathObject, ObjectId, ObjectKind, ObjectStatus, PinMode, ProvenanceClosure, ProvenanceRecord,
    RestoreContext, Snapshot, SnapshotPolicy, TrustRefusal, OBJECT_KINDS, RESTORE_INVARIANT,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn policy() -> Arc<SnapshotPolicy> {
    Arc::new(SnapshotPolicy::load(&repo_root()).expect("load snapshot policy"))
}

fn test_fingerprint(seed: &str) -> J {
    let h = |part: &str| sha256::hex(format!("{seed}|{part}").as_bytes());
    J::obj(vec![
        ("constants", J::int(128)),
        ("axioms", J::int(3)),
        ("definitions", J::int(16)),
        ("constants_sha256", J::str(h("constants"))),
        ("axioms_sha256", J::str(h("axioms"))),
        ("definitions_table_digest", J::str(h("definitions"))),
    ])
}

fn test_semantic_context(id: &str, seed: &str) -> J {
    J::obj(vec![
        ("id", J::str(id)),
        (
            "digest",
            J::str(sha256::hex(format!("{seed}|semantic").as_bytes())),
        ),
    ])
}

fn local(origin: &str, detail: &str) -> ProvenanceClosure {
    let digest = sha256::hex(detail.as_bytes());
    ProvenanceClosure::from_records(vec![
        ProvenanceRecord::new(origin, &digest, detail).expect("provenance record")
    ])
    .expect("local provenance")
}

fn local_record(origin: &str, detail: &str) -> ProvenanceRecord {
    ProvenanceRecord::new(origin, &sha256::hex(detail.as_bytes()), detail)
        .expect("provenance record")
}

fn object_id(name: &str) -> ObjectId {
    ObjectId::parse(name).expect("object id")
}

fn dep_set(deps: &[&str]) -> BTreeSet<ObjectId> {
    deps.iter().map(|dep| object_id(dep)).collect()
}

#[allow(clippy::too_many_arguments)]
fn make_object(
    id: &str,
    kind: &str,
    statement: &str,
    data: J,
    pins: Vec<J>,
    deps: &[&str],
    origin: &str,
    detail: &str,
) -> MathObject {
    MathObject::new(
        object_id(id),
        ObjectKind::parse(kind).expect("kind"),
        make_payload(statement, data, pins),
        dep_set(deps),
        local(origin, detail),
    )
    .expect("valid math object")
}

fn bound_const_data(value: &str) -> J {
    J::obj(vec![(
        "bound",
        J::obj(vec![("kind", J::str("constant")), ("value", J::str(value))]),
    )])
}

fn bound_between_data(low: &str, high: &str) -> J {
    J::obj(vec![(
        "bound",
        J::obj(vec![
            ("kind", J::str("between")),
            ("low", J::str(low)),
            ("high", J::str(high)),
        ]),
    )])
}

fn relationship_data() -> J {
    J::obj(vec![
        ("relation", J::str("eq")),
        ("operands", J::Arr(vec![J::str("x"), J::str("y")])),
    ])
}

fn certificate_data(rule: &str, premises: &[&str], conclusion: &str) -> J {
    J::obj(vec![
        ("rule", J::str(rule)),
        (
            "premises",
            J::Arr(premises.iter().map(|p| J::str(*p)).collect()),
        ),
        ("conclusion", J::str(conclusion)),
    ])
}

fn canonicalisation_data(expression: &str) -> J {
    J::obj(vec![("expression", J::str(expression))])
}

fn dsfb_data(class: &str, residuals: &[&str]) -> J {
    J::obj(vec![
        ("obstruction_class", J::str(class)),
        (
            "residuals",
            J::Arr(residuals.iter().map(|r| J::str(*r)).collect()),
        ),
    ])
}

fn lemma_data(key: &str) -> J {
    J::obj(vec![
        ("proof_kind", J::str("local-recheck")),
        ("lemma_key", J::str(key)),
    ])
}

fn snapshot_data() -> J {
    J::obj(vec![
        ("referenced_snapshot_digest", J::str("0".repeat(64))),
        ("scope", J::str("nested")),
    ])
}

#[derive(Clone)]
struct MetaArgs {
    tier: &'static str,
    task: Option<&'static str>,
    worker: Option<&'static str>,
    run: Option<&'static str>,
    fp: J,
    sem: J,
    kp: J,
}

fn dev_meta(policy: &SnapshotPolicy) -> MetaArgs {
    MetaArgs {
        tier: "development",
        task: None,
        worker: None,
        run: None,
        fp: test_fingerprint("base"),
        sem: test_semantic_context("sem-1", "base"),
        kp: policy
            .knowledge_policy_for_mode("development")
            .expect("development policy object"),
    }
}

fn sealed_meta(policy: &SnapshotPolicy, run: &'static str) -> MetaArgs {
    MetaArgs {
        tier: "sealed",
        task: Some("task-sealed"),
        worker: Some("worker-1"),
        run: Some(run),
        fp: test_fingerprint("base"),
        sem: test_semantic_context("sem-1", "base"),
        kp: policy
            .knowledge_policy_for_mode("sealed")
            .expect("sealed policy object"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tamper {
    None,
    ProhibitedStatement,
    ProhibitedProvenanceDetail,
    DisallowedOrigin,
}

struct Fixture {
    snapshot: Snapshot,
}

fn build_fixture(meta: &MetaArgs, tamper: Tamper) -> Fixture {
    let mut builder = Snapshot::builder(
        meta.tier,
        meta.task,
        meta.worker,
        meta.run,
        &meta.fp,
        &meta.sem,
        &meta.kp,
    )
    .expect("snapshot builder");

    // Leaf objects.
    let rel0 = make_object(
        "rel0",
        "relationship",
        "relation x equals y",
        relationship_data(),
        vec![],
        &[],
        "approved-decoder",
        "free relation derivation",
    );

    let (rel_free_statement, rel_free_origin, rel_free_detail) = match tamper {
        Tamper::ProhibitedStatement => (
            "DEV_B64_EQ relation copy",
            "approved-decoder",
            "free branch relation",
        ),
        Tamper::ProhibitedProvenanceDetail => (
            "relation x equals y copy",
            "approved-decoder",
            "target_proof note",
        ),
        Tamper::DisallowedOrigin => (
            "relation x equals y copy",
            "remote-cache",
            "free branch relation",
        ),
        Tamper::None => (
            "relation x equals y copy",
            "approved-decoder",
            "free branch relation",
        ),
    };
    let rel_free = make_object(
        "rel_free",
        "relationship",
        rel_free_statement,
        relationship_data(),
        vec![],
        &[],
        rel_free_origin,
        rel_free_detail,
    );

    let bound0 = make_object(
        "bound0",
        "bound",
        "bounded value five",
        bound_const_data("5"),
        vec![],
        &[],
        "local-recheck",
        "interval bound local replay",
    );
    let bound_semantic = semantic_identity(&bound0).expect("bound semantic identity");
    let rel0_identity = semantic_identity(&rel0).expect("relationship semantic identity");

    let canon0 = make_object(
        "canon0",
        "canonicalisation",
        "algebraic canonical form",
        canonicalisation_data("(+ 0 (* x (+ y z)))"),
        vec![],
        &[],
        "approved-decoder",
        "canonical form derivation",
    );
    let canon_semantic = semantic_identity(&canon0).expect("canonicalisation identity");

    let cert0 = make_object(
        "cert0",
        "certificate",
        "premise combination",
        certificate_data("combine", &["bound0", "rel0"], "value five and x equals y"),
        vec![
            make_pin("bound0", &bound_semantic, PinMode::Semantic),
            make_pin("rel0", &rel0_identity, PinMode::Semantic),
        ],
        &["bound0", "rel0"],
        "local-recheck",
        "premise combination check",
    );
    let cert_identity = semantic_identity(&cert0).expect("certificate semantic identity");

    let dsfb0 = make_object(
        "dsfb0",
        "dsfb",
        "residual frontier one",
        dsfb_data("carry-overflow", &["r1"]),
        vec![make_pin("bound0", &bound_semantic, PinMode::Semantic)],
        &["bound0"],
        "task-local-simulation",
        "residual frontier review",
    );

    let lemma0 = make_object(
        "lemma0",
        "lemma",
        "lemma one",
        lemma_data("L1"),
        vec![
            make_pin("canon0", &canon_semantic, PinMode::Semantic),
            make_pin("cert0", &cert_identity, PinMode::Semantic),
        ],
        &["canon0", "cert0"],
        "local-recheck",
        "lemma entry check",
    );

    // Content-pinned audit object: valid initially because the content identity
    // equals the bound's digest, but it must be invalidated by an equivalent
    // replacement whose content digest changes.
    let audit0 = make_object(
        "audit0",
        "lemma",
        "audit entry one",
        lemma_data("A1"),
        vec![make_pin("bound0", bound0.digest(), PinMode::Content)],
        &["bound0"],
        "local-recheck",
        "audit entry check",
    );

    let dsfb_free = make_object(
        "dsfb_free",
        "dsfb",
        "free residual frontier",
        dsfb_data("borrow", &["r2"]),
        vec![make_pin(
            "rel_free",
            &semantic_identity(&rel_free).expect("free relation identity"),
            PinMode::Semantic,
        )],
        &["rel_free"],
        "task-local-simulation",
        "free residual frontier review",
    );

    // Nested snapshot object depends on the components and carries its own
    // local provenance; its closure propagates every component's provenance.
    let snap_inner = make_object(
        "snap_inner",
        "snapshot",
        "nested snapshot of components",
        snapshot_data(),
        vec![],
        &["audit0", "dsfb0", "dsfb_free", "lemma0"],
        "sealed-clean-image-manifest",
        "nested snapshot components",
    );

    for object in [
        rel0, rel_free, bound0, canon0, cert0, dsfb0, lemma0, audit0, dsfb_free, snap_inner,
    ] {
        builder.add_object(object).expect("add object");
    }
    builder.set_roots(&["snap_inner"]).expect("set roots");
    Fixture {
        snapshot: builder.build().expect("build snapshot"),
    }
}

fn dev_context(policy: Arc<SnapshotPolicy>, meta: &MetaArgs) -> RestoreContext {
    RestoreContext::new(
        policy,
        "development",
        "development",
        &meta.fp,
        &meta.sem,
        &meta.kp,
        None,
        None,
        None,
    )
    .expect("development context")
}

fn parse_json(text: &str) -> J {
    py_json::parse(
        text,
        ParseOptions {
            reject_duplicates: true,
            reject_floats: true,
            reject_constants: true,
        },
    )
    .expect("parse canonical snapshot")
}

fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

fn object_mut<'a>(snapshot: &'a mut J, id: &str) -> &'a mut J {
    let objects = snapshot
        .get_mut("objects")
        .and_then(J::as_arr_mut)
        .expect("objects array");
    objects
        .iter_mut()
        .find(|object| object.get("id").and_then(J::as_str) == Some(id))
        .expect("object id present")
}

fn expect_stage<T>(result: Result<T, TrustRefusal>, stage: &str, reason: &str) {
    match result {
        Ok(_) => panic!("expected refusal at stage {stage} ({reason}), but call succeeded"),
        Err(error) => {
            assert_eq!(error.stage(), stage, "unexpected stage: {error}");
            if !reason.is_empty() {
                assert_eq!(error.reason(), reason, "unexpected reason: {error}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 1. Restore invariant: valid + applicable + admissible
// ---------------------------------------------------------------------------

#[test]
fn restore_accepts_valid_applicable_admissible_snapshot_and_roundtrips() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;

    assert_eq!(snapshot.object_count(), 10);
    let canonical = snapshot.canonical_json();
    let parsed = Snapshot::from_canonical_json(&canonical).expect("roundtrip parse");
    assert_eq!(parsed.canonical_json(), canonical);
    assert_eq!(parsed.digest(), snapshot.digest());

    let context = dev_context(Arc::clone(&policy), &meta);
    let restored = restore(snapshot, &context).expect("restore accepts");
    assert_eq!(restored.invariant(), RESTORE_INVARIANT);
    assert_eq!(restored.digest(), snapshot.digest());
    assert_eq!(restored.validity().object_count(), 10);
    for kind in OBJECT_KINDS {
        assert!(
            restored.validity().kind_count(kind) >= 1,
            "fixture must contain kind {kind}"
        );
    }
    let kind_total: usize = OBJECT_KINDS
        .iter()
        .map(|kind| restored.validity().kind_count(kind))
        .sum();
    assert_eq!(kind_total, 10);
    assert_eq!(restored.validity().pins_checked(), 7);
    assert_eq!(
        restored.validity().relation(),
        "P(v)=P_local(v) union union P(u_i)"
    );
    assert_eq!(restored.applicability().tier(), "development");
    assert_eq!(restored.applicability().mode(), "development");
    assert_eq!(
        restored.applicability().policy_digest(),
        policy.policy_digest()
    );
    assert_eq!(restored.admissibility().mode(), "development");
    assert_eq!(restored.admissibility().objects_in_closure(), 10);
    assert!(restored.admissibility().closure_provenance_records() >= 10);
    assert!(restored.admissibility().distinct_provenance_records() >= 10);

    let restored_from_json = restore_canonical_json(&canonical, &context).expect("checked restore");
    assert_eq!(restored_from_json.digest(), snapshot.digest());

    let report = restored.to_json();
    assert_eq!(
        report.get("invariant").and_then(J::as_str),
        Some(RESTORE_INVARIANT)
    );
    let summary = design_summary();
    assert_eq!(summary.get("task").and_then(J::as_str), Some("T11.120.9"));
    assert_eq!(
        summary
            .get("unchecked_deserialization")
            .and_then(J::as_bool),
        Some(false)
    );
}

// ---------------------------------------------------------------------------
// 2. Checked deserialization: tampered/malformed JSON refused as invalid
// ---------------------------------------------------------------------------

#[test]
fn tampered_or_malformed_snapshot_json_is_refused_without_unchecked_deserialization() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let canonical = fixture.snapshot.canonical_json();

    // Unchecked/lenient parse failures.
    expect_stage(Snapshot::from_canonical_json("{"), "malformed", "");
    let duplicate = format!("{{\"tier\":\"development\",{}", &canonical[1..]);
    expect_stage(
        Snapshot::from_canonical_json(&duplicate),
        "malformed",
        "duplicate-json-key",
    );
    let float_version = canonical.replacen("\"version\":1", "\"version\":1.0", 1);
    assert_ne!(float_version, canonical);
    expect_stage(
        Snapshot::from_canonical_json(&float_version),
        "malformed",
        "",
    );
    let padded = format!("{canonical} ");
    expect_stage(
        Snapshot::from_canonical_json(&padded),
        "invalid",
        "non-canonical-json",
    );

    // Tampered payload without recomputed digest.
    let mut root = parse_json(&canonical);
    *object_mut(&mut root, "lemma0")
        .get_mut("payload")
        .unwrap()
        .get_mut("statement")
        .unwrap() = J::str("tampered statement");
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "object-digest-mismatch",
    );

    // Tampered top-level digest.
    let mut root = parse_json(&canonical);
    *root.get_mut("digest").unwrap() = J::str("0".repeat(64));
    let error = Snapshot::from_canonical_json(&canonical_json(&root)).expect_err("digest");
    assert_eq!(error.stage(), "invalid");

    // Tampered transitive provenance closure (removed record).
    let mut root = parse_json(&canonical);
    let provenance = object_mut(&mut root, "lemma0")
        .get_mut("provenance")
        .and_then(J::as_arr_mut)
        .unwrap();
    provenance.pop();
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "provenance-closure-mismatch",
    );

    // Forged extra provenance record in the declared closure.
    let mut root = parse_json(&canonical);
    {
        let provenance = object_mut(&mut root, "lemma0")
            .get_mut("provenance")
            .and_then(J::as_arr_mut)
            .unwrap();
        provenance.push(J::obj(vec![
            ("origin", J::str("approved-decoder")),
            ("digest", J::str("1".repeat(64))),
            ("detail", J::str("forged source")),
        ]));
    }
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "provenance-not-canonical",
    );
    {
        let provenance = object_mut(&mut root, "lemma0")
            .get_mut("provenance")
            .and_then(J::as_arr_mut)
            .unwrap();
        provenance.pop();
        provenance.push(J::obj(vec![
            ("origin", J::str("local-recheck")),
            ("digest", J::str("1".repeat(64))),
            ("detail", J::str("forged source")),
        ]));
    }
    let error = Snapshot::from_canonical_json(&canonical_json(&root)).expect_err("forged");
    assert_eq!(error.stage(), "invalid");

    // Unknown top-level key and unknown object key.
    let mut root = parse_json(&canonical);
    root.insert("extra", J::int(1));
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "snapshot-schema",
    );
    let mut root = parse_json(&canonical);
    object_mut(&mut root, "bound0").insert("extra", J::int(1));
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "object-schema",
    );

    // Unknown kind.
    let mut root = parse_json(&canonical);
    *object_mut(&mut root, "lemma0").get_mut("kind").unwrap() = J::str("mystery");
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "object-kind",
    );

    // Non-canonical/duplicated dependency list.
    let mut root = parse_json(&canonical);
    *object_mut(&mut root, "cert0")
        .get_mut("dependencies")
        .unwrap() = J::Arr(vec![J::str("bound0"), J::str("bound0")]);
    expect_stage(
        Snapshot::from_canonical_json(&canonical_json(&root)),
        "invalid",
        "dependencies-not-canonical",
    );

    // Restore from tampered JSON refuses at the validity boundary before
    // applicability/admissibility.
    let context = dev_context(Arc::clone(&policy), &meta);
    let mut root = parse_json(&canonical);
    *object_mut(&mut root, "bound0")
        .get_mut("payload")
        .unwrap()
        .get_mut("data")
        .unwrap() = bound_const_data("6");
    let error = restore_canonical_json(&canonical_json(&root), &context).expect_err("tampered");
    assert_eq!(error.stage(), "invalid");
    assert_eq!(error.reason(), "object-digest-mismatch");
}

#[test]
fn builder_refuses_cycles_dangling_dependencies_unreachable_objects_and_bad_pins() {
    let policy = policy();
    let meta = dev_meta(&policy);

    // Dependency cycle.
    let mut builder = Snapshot::builder(
        meta.tier,
        meta.task,
        meta.worker,
        meta.run,
        &meta.fp,
        &meta.sem,
        &meta.kp,
    )
    .unwrap();
    builder
        .add_object(make_object(
            "a",
            "relationship",
            "cycle a",
            relationship_data(),
            vec![],
            &["b"],
            "approved-decoder",
            "cycle a source",
        ))
        .unwrap();
    builder
        .add_object(make_object(
            "b",
            "relationship",
            "cycle b",
            relationship_data(),
            vec![],
            &["a"],
            "approved-decoder",
            "cycle b source",
        ))
        .unwrap();
    builder.set_roots(&["a"]).unwrap();
    expect_stage(builder.build(), "invalid", "dependency-cycle");

    // Missing dependency.
    let mut builder = Snapshot::builder(
        meta.tier,
        meta.task,
        meta.worker,
        meta.run,
        &meta.fp,
        &meta.sem,
        &meta.kp,
    )
    .unwrap();
    builder
        .add_object(make_object(
            "a",
            "relationship",
            "dangling a",
            relationship_data(),
            vec![],
            &["ghost"],
            "approved-decoder",
            "dangling source",
        ))
        .unwrap();
    builder.set_roots(&["a"]).unwrap();
    expect_stage(builder.build(), "invalid", "unknown-dependency");

    // Unreachable object.
    let mut builder = Snapshot::builder(
        meta.tier,
        meta.task,
        meta.worker,
        meta.run,
        &meta.fp,
        &meta.sem,
        &meta.kp,
    )
    .unwrap();
    builder
        .add_object(make_object(
            "a",
            "relationship",
            "root a",
            relationship_data(),
            vec![],
            &[],
            "approved-decoder",
            "root source",
        ))
        .unwrap();
    builder
        .add_object(make_object(
            "orphan",
            "relationship",
            "orphan",
            relationship_data(),
            vec![],
            &[],
            "approved-decoder",
            "orphan source",
        ))
        .unwrap();
    builder.set_roots(&["a"]).unwrap();
    expect_stage(builder.build(), "invalid", "unreachable-object");

    // Pin identity mismatch.
    let mut builder = Snapshot::builder(
        meta.tier,
        meta.task,
        meta.worker,
        meta.run,
        &meta.fp,
        &meta.sem,
        &meta.kp,
    )
    .unwrap();
    let leaf = make_object(
        "leaf",
        "relationship",
        "leaf",
        relationship_data(),
        vec![],
        &[],
        "approved-decoder",
        "leaf source",
    );
    let pinned = make_object(
        "pinned",
        "relationship",
        "pinned",
        relationship_data(),
        vec![make_pin("leaf", &"0".repeat(64), PinMode::Semantic)],
        &["leaf"],
        "approved-decoder",
        "pinned source",
    );
    builder.add_object(leaf).unwrap();
    builder.add_object(pinned).unwrap();
    builder.set_roots(&["pinned"]).unwrap();
    expect_stage(builder.build(), "invalid", "pin-identity-mismatch");
}

// ---------------------------------------------------------------------------
// 3. Applicability refusals (snapshot stays valid)
// ---------------------------------------------------------------------------

#[test]
fn restore_refuses_inapplicable_contexts_while_snapshot_remains_valid() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;
    assert!(snapshot.validate().is_ok());

    // Wrong kernel fingerprint.
    let other_fp = test_fingerprint("other");
    let context = RestoreContext::new(
        Arc::clone(&policy),
        "development",
        "development",
        &other_fp,
        &meta.sem,
        &meta.kp,
        None,
        None,
        None,
    )
    .unwrap();
    expect_stage(
        restore(snapshot, &context),
        "inapplicable",
        "kernel-fingerprint-mismatch",
    );

    // Wrong semantic context.
    let other_sem = test_semantic_context("sem-2", "other");
    let context = RestoreContext::new(
        Arc::clone(&policy),
        "development",
        "development",
        &meta.fp,
        &other_sem,
        &meta.kp,
        None,
        None,
        None,
    )
    .unwrap();
    expect_stage(
        restore(snapshot, &context),
        "inapplicable",
        "semantic-context-mismatch",
    );

    // Cross-task restore.
    let context = RestoreContext::new(
        Arc::clone(&policy),
        "development",
        "development",
        &meta.fp,
        &meta.sem,
        &meta.kp,
        Some("task-1"),
        None,
        None,
    )
    .unwrap();
    expect_stage(
        restore(snapshot, &context),
        "inapplicable",
        "cross-task-restore-refused",
    );

    // Cross-worker restore.
    let context = RestoreContext::new(
        Arc::clone(&policy),
        "development",
        "development",
        &meta.fp,
        &meta.sem,
        &meta.kp,
        None,
        Some("worker-7"),
        None,
    )
    .unwrap();
    expect_stage(
        restore(snapshot, &context),
        "inapplicable",
        "cross-worker-restore-refused",
    );

    // Tier mismatch.
    let production_kp = policy.knowledge_policy_for_mode("production").unwrap();
    let context = RestoreContext::new(
        Arc::clone(&policy),
        "production",
        "production",
        &meta.fp,
        &meta.sem,
        &production_kp,
        None,
        None,
        None,
    )
    .unwrap();
    expect_stage(restore(snapshot, &context), "inapplicable", "tier-mismatch");

    // Context constructor refuses a mismatched tier/mode pairing and a wrong
    // policy digest.
    expect_stage(
        RestoreContext::new(
            Arc::clone(&policy),
            "production",
            "development",
            &meta.fp,
            &meta.sem,
            &meta.kp,
            None,
            None,
            None,
        ),
        "inapplicable",
        "knowledge-policy-mode-mismatch",
    );
    let forged_policy = J::obj(vec![
        ("mode", J::str("development")),
        ("policy_digest", J::str("0".repeat(64))),
    ]);
    expect_stage(
        RestoreContext::new(
            Arc::clone(&policy),
            "development",
            "development",
            &meta.fp,
            &meta.sem,
            &forged_policy,
            None,
            None,
            None,
        ),
        "inapplicable",
        "policy-digest-mismatch",
    );

    // Context constructor refuses a malformed kernel fingerprint.
    let bad_fp = J::obj(vec![("constants", J::int(1))]);
    expect_stage(
        RestoreContext::new(
            Arc::clone(&policy),
            "development",
            "development",
            &bad_fp,
            &meta.sem,
            &meta.kp,
            None,
            None,
            None,
        ),
        "inapplicable",
        "kernel-fingerprint-fields",
    );

    // Sealed tier requires same trusted run; a different run is inapplicable.
    let sealed = sealed_meta(&policy, "run-1");
    let sealed_fixture = build_fixture(&sealed, Tamper::None);
    let sealed_context = RestoreContext::new(
        Arc::clone(&policy),
        "sealed",
        "sealed",
        &sealed.fp,
        &sealed.sem,
        &sealed.kp,
        sealed.task,
        sealed.worker,
        Some("run-1"),
    )
    .unwrap();
    assert!(check_applicable(&sealed_fixture.snapshot, &sealed_context).is_ok());
    let other_run = RestoreContext::new(
        Arc::clone(&policy),
        "sealed",
        "sealed",
        &sealed.fp,
        &sealed.sem,
        &sealed.kp,
        sealed.task,
        sealed.worker,
        Some("run-2"),
    )
    .unwrap();
    expect_stage(
        restore(&sealed_fixture.snapshot, &other_run),
        "inapplicable",
        "earlier-run-restore-refused",
    );
    expect_stage(
        RestoreContext::new(
            Arc::clone(&policy),
            "sealed",
            "sealed",
            &sealed.fp,
            &sealed.sem,
            &sealed.kp,
            sealed.task,
            sealed.worker,
            None,
        ),
        "inapplicable",
        "trusted-run-missing",
    );
}

// ---------------------------------------------------------------------------
// 4. Validity and knowledge admissibility are separate
// ---------------------------------------------------------------------------

#[test]
fn mathematical_validity_and_knowledge_admissibility_are_separate_checks() {
    let policy = policy();
    let meta = dev_meta(&policy);

    // Prohibited theorem name in a valid object payload.
    let fixture = build_fixture(&meta, Tamper::ProhibitedStatement);
    assert!(fixture.snapshot.validate().is_ok());
    Snapshot::from_canonical_json(&fixture.snapshot.canonical_json()).expect("still valid");
    let context = dev_context(Arc::clone(&policy), &meta);
    expect_stage(
        restore(&fixture.snapshot, &context),
        "inadmissible",
        "prohibited-theorem-name",
    );
    assert!(check_applicable(&fixture.snapshot, &context).is_ok());
    assert!(check_admissible(&fixture.snapshot, &context).is_err());

    // Prohibited provenance term in provenance detail.
    let fixture = build_fixture(&meta, Tamper::ProhibitedProvenanceDetail);
    assert!(fixture.snapshot.validate().is_ok());
    expect_stage(
        restore(&fixture.snapshot, &context),
        "inadmissible",
        "prohibited-provenance",
    );

    // Origin not allowed for the mode.
    let fixture = build_fixture(&meta, Tamper::DisallowedOrigin);
    assert!(fixture.snapshot.validate().is_ok());
    expect_stage(
        restore(&fixture.snapshot, &context),
        "inadmissible",
        "provenance-origin-not-allowed",
    );

    // Sealed mode: valid and applicable, but the development origin
    // `local-recheck` is not allowed in sealed mode.
    let sealed = sealed_meta(&policy, "run-1");
    let sealed_fixture = build_fixture(&sealed, Tamper::None);
    let sealed_context = RestoreContext::new(
        Arc::clone(&policy),
        "sealed",
        "sealed",
        &sealed.fp,
        &sealed.sem,
        &sealed.kp,
        sealed.task,
        sealed.worker,
        Some("run-1"),
    )
    .unwrap();
    assert!(sealed_fixture.snapshot.validate().is_ok());
    assert!(check_applicable(&sealed_fixture.snapshot, &sealed_context).is_ok());
    expect_stage(
        restore(&sealed_fixture.snapshot, &sealed_context),
        "inadmissible",
        "provenance-origin-not-allowed",
    );

    // The knowledge policy fence is the existing canonical_equivalence fence.
    let fence = KnowledgePolicyFence::load(&repo_root()).expect("fence");
    let dev_policy = fence.policy_object_for_mode("development").unwrap();
    assert!(policy.validate_knowledge_policy(&dev_policy).is_ok());
    let prohibited = J::obj(vec![
        ("mode", J::str("development")),
        ("policy_digest", J::str(policy.policy_digest())),
        ("prohibited_knowledge_included", J::bool(true)),
    ]);
    assert!(policy.validate_knowledge_policy(&prohibited).is_err());
}

// ---------------------------------------------------------------------------
// 5. Transitive provenance closure
// ---------------------------------------------------------------------------

#[test]
fn provenance_closure_is_transitive_over_every_mathematical_object_kind() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;

    // All required kinds are represented.
    let kinds: BTreeSet<&str> = snapshot
        .objects()
        .values()
        .map(|object| object.kind().name())
        .collect();
    for required in [
        "relationship",
        "bound",
        "certificate",
        "canonicalisation",
        "dsfb",
        "lemma",
        "snapshot",
    ] {
        assert!(kinds.contains(required), "missing kind {required}");
    }

    // P(v) = P_local(v) ∪ ⋃ P(u_i) for every object.
    for (id, object) in snapshot.objects() {
        let mut expected: BTreeSet<ProvenanceRecord> = object.local_provenance().records().clone();
        for dependency in object.dependencies() {
            let dep_closure = snapshot
                .provenance_of(dependency)
                .expect("dependency closure");
            for record in dep_closure.records() {
                expected.insert(record.clone());
            }
        }
        let actual = snapshot.provenance_of(id).expect("object closure");
        assert_eq!(actual.records(), &expected, "closure mismatch for {id}");
        for record in object.local_provenance().records() {
            assert!(actual.contains(record), "P_local(v) must be inside P(v)");
        }
    }

    let lemma_closure = snapshot.provenance_of(&object_id("lemma0")).unwrap();
    let lemma_sources: BTreeSet<&str> = lemma_closure
        .records()
        .iter()
        .map(ProvenanceRecord::origin)
        .collect();
    for origin in ["local-recheck", "approved-decoder"] {
        assert!(lemma_sources.contains(origin));
    }
    for record in [
        local_record("local-recheck", "lemma entry check"),
        local_record("local-recheck", "premise combination check"),
        local_record("local-recheck", "interval bound local replay"),
        local_record("approved-decoder", "free relation derivation"),
        local_record("approved-decoder", "canonical form derivation"),
    ] {
        assert!(
            lemma_closure.contains(&record),
            "lemma closure missing {}",
            record.detail()
        );
    }
    assert_eq!(lemma_closure.len(), 5);

    // The nested snapshot object carries the union of all component closures.
    let root_closure = snapshot.provenance_of(&object_id("snap_inner")).unwrap();
    assert_eq!(root_closure.len(), 10);
    assert_eq!(
        snapshot.snapshot_provenance().records(),
        root_closure.records()
    );
    for record in root_closure.records() {
        assert!(
            snapshot.snapshot_provenance().contains(record),
            "snapshot provenance missing {}",
            record.detail()
        );
    }

    // Validity report counts every closure record across objects.
    let validity = snapshot.validate().expect("valid");
    assert!(validity.provenance_records() >= 10);
    assert_eq!(validity.kind_count("snapshot"), 1);
}

// ---------------------------------------------------------------------------
// 6. Dependency-directed invalidation
// ---------------------------------------------------------------------------

fn replacement_bound(old: &MathObject, data: J, statement: &str, new_detail: &str) -> MathObject {
    let new_record = local_record("local-recheck", new_detail);
    let provenance = old
        .local_provenance()
        .union(&ProvenanceClosure::from_records(vec![new_record]).unwrap());
    MathObject::new(
        old.id().clone(),
        old.kind(),
        make_payload(statement, data, vec![]),
        BTreeSet::new(),
        provenance,
    )
    .expect("replacement bound")
}

#[test]
fn invalidation_preserves_equivalent_semantic_dependents_and_invalidates_others() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;
    let bound_id = object_id("bound0");
    let old_bound = snapshot.object(&bound_id).unwrap().clone();

    // Equal bounds with different representations: Const(5) and Between(5,5)
    // both have canonical render `[5]` and the same replay fingerprint.
    let replacement = replacement_bound(
        &old_bound,
        bound_between_data("5", "5"),
        "bounded value five in closed interval",
        "equivalent closed interval replay",
    );
    assert_ne!(replacement.digest(), old_bound.digest());
    assert_eq!(
        semantic_identity(&old_bound).unwrap(),
        semantic_identity(&replacement).unwrap()
    );
    let change = Change::new(snapshot, &bound_id, replacement.clone()).expect("change");
    let claim =
        EquivalenceClaim::establish(snapshot, &bound_id, &replacement).expect("equivalence");
    assert_eq!(claim.basis(), EquivalenceBasis::CanonicalReplay);

    let report = invalidate(snapshot, &[change], &[claim]).expect("invalidation report");
    assert!(report.provenance_monotonic());
    assert!(report.pins_rechecked() >= 6);
    let replaced = report.replaced();
    assert_eq!(replaced, &[bound_id.clone()]);
    match report.status(&bound_id).unwrap() {
        ObjectStatus::Replaced { equivalent, basis } => {
            assert!(*equivalent);
            assert_eq!(*basis, Some(EquivalenceBasis::CanonicalReplay));
        }
        other => panic!("bound status should be replaced: {other:?}"),
    }

    // Semantic-pinned dependents are preserved by the independently
    // established equivalence; the content-pinned audit object is invalidated.
    for preserved in ["cert0", "dsfb0", "lemma0"] {
        let id = object_id(preserved);
        match report.status(&id).expect("status") {
            ObjectStatus::PreservedByEquivalence {
                changed_dependencies,
            } => {
                assert_eq!(changed_dependencies, &vec!["bound0".to_string()])
            }
            other => panic!("{preserved} should be preserved by equivalence: {other:?}"),
        }
    }
    match report.status(&object_id("audit0")).unwrap() {
        ObjectStatus::Invalidated { reason, .. } => assert_eq!(reason, "content-pin-mismatch"),
        other => panic!("audit0 must be invalidated: {other:?}"),
    }
    match report.status(&object_id("snap_inner")).unwrap() {
        ObjectStatus::Invalidated { reason, .. } => assert_eq!(reason, "dependency-invalidated"),
        other => panic!("snap_inner must be invalidated through audit0: {other:?}"),
    }
    for unaffected in ["rel0", "rel_free", "canon0", "dsfb_free"] {
        assert_eq!(
            report.status(&object_id(unaffected)),
            Some(&ObjectStatus::PreservedUnaffected),
            "{unaffected} must be preserved unaffected"
        );
    }
    assert_eq!(report.preserved_by_equivalence().len(), 3);
    assert_eq!(report.invalidated().len(), 2);
    assert_eq!(report.preserved_unaffected().len(), 4);

    // The report is serialisable and records every status.
    let json = report.to_json();
    assert_eq!(
        json.get("provenance_monotonic").and_then(J::as_bool),
        Some(true)
    );

    // The same semantically equal replacement WITHOUT an equivalence claim
    // must not preserve dependents: preservation requires independent
    // establishment, not a repeated hash comparison.
    let change_no_claim = Change::new(snapshot, &bound_id, replacement.clone()).expect("change");
    let report_no_claim = invalidate(snapshot, &[change_no_claim], &[]).expect("report");
    match report_no_claim.status(&bound_id).unwrap() {
        ObjectStatus::Replaced { equivalent, .. } => assert!(!*equivalent),
        other => panic!("unexpected: {other:?}"),
    }
    match report_no_claim.status(&object_id("cert0")).unwrap() {
        ObjectStatus::Invalidated { reason, .. } => {
            assert_eq!(reason, "dependency-changed-without-equivalence")
        }
        other => panic!("cert0 must be invalidated without equivalence: {other:?}"),
    }
}

#[test]
fn invalidation_without_equivalence_invalidates_all_downstream_and_preserves_unaffected() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;
    let bound_id = object_id("bound0");
    let old_bound = snapshot.object(&bound_id).unwrap().clone();

    let replacement = replacement_bound(
        &old_bound,
        bound_const_data("6"),
        "bounded value six",
        "changed interval bound",
    );
    expect_stage(
        EquivalenceClaim::establish(snapshot, &bound_id, &replacement),
        "invalid",
        "not-equivalent",
    );
    let change = Change::new(snapshot, &bound_id, replacement).expect("change");
    let report = invalidate(snapshot, &[change], &[]).expect("report");
    match report.status(&bound_id).unwrap() {
        ObjectStatus::Replaced { equivalent, .. } => assert!(!*equivalent),
        other => panic!("unexpected: {other:?}"),
    }
    for downstream in ["cert0", "dsfb0", "audit0"] {
        match report.status(&object_id(downstream)).unwrap() {
            ObjectStatus::Invalidated { reason, .. } => {
                assert_eq!(reason, "dependency-changed-without-equivalence")
            }
            other => panic!("{downstream} must be invalidated: {other:?}"),
        }
    }
    for downstream in ["lemma0", "snap_inner"] {
        match report.status(&object_id(downstream)).unwrap() {
            ObjectStatus::Invalidated { reason, .. } => {
                assert_eq!(reason, "dependency-invalidated")
            }
            other => panic!("{downstream} must be invalidated transitively: {other:?}"),
        }
    }
    for unaffected in ["rel0", "rel_free", "canon0", "dsfb_free"] {
        assert_eq!(
            report.status(&object_id(unaffected)),
            Some(&ObjectStatus::PreservedUnaffected)
        );
    }
    assert_eq!(report.replaced(), &[bound_id]);
    assert!(report.preserved_unaffected().len() == 4);
    assert!(report.invalidated().len() == 5);
}

#[test]
fn invalidation_preserves_everything_on_identical_content_without_a_claim() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;
    let bound_id = object_id("bound0");
    let old_bound = snapshot.object(&bound_id).unwrap().clone();

    let change = Change::new(snapshot, &bound_id, old_bound).expect("no-op change");
    let report = invalidate(snapshot, &[change], &[]).expect("report");
    match report.status(&bound_id).unwrap() {
        ObjectStatus::Replaced { equivalent, basis } => {
            assert!(*equivalent);
            assert_eq!(*basis, Some(EquivalenceBasis::Identical));
        }
        other => panic!("unexpected: {other:?}"),
    }
    // Identical content keeps every pin valid, so the whole graph is preserved
    // by the independent content-identity dependency condition.
    assert!(report.preserved_by_equivalence().len() == 5);
    assert!(report.invalidated().is_empty());
}

#[test]
fn invalidation_adversarial_inputs_are_refused() {
    let policy = policy();
    let meta = dev_meta(&policy);
    let fixture = build_fixture(&meta, Tamper::None);
    let snapshot = &fixture.snapshot;
    let bound_id = object_id("bound0");
    let old_bound = snapshot.object(&bound_id).unwrap().clone();

    let equivalent = replacement_bound(
        &old_bound,
        bound_between_data("5", "5"),
        "bounded value five in closed interval",
        "equivalent closed interval replay",
    );
    let non_equivalent = replacement_bound(
        &old_bound,
        bound_const_data("6"),
        "bounded value six",
        "changed interval bound",
    );

    // Forged equivalence: non-equivalent replacement is refused.
    expect_stage(
        EquivalenceClaim::establish(snapshot, &bound_id, &non_equivalent),
        "invalid",
        "not-equivalent",
    );

    // Forged equivalence across a kind with no independent procedure.
    let rel_id = object_id("rel0");
    let old_rel = snapshot.object(&rel_id).unwrap().clone();
    let changed_rel = MathObject::new(
        rel_id.clone(),
        old_rel.kind(),
        make_payload("relation x equals z", relationship_data(), vec![]),
        BTreeSet::new(),
        old_rel
            .local_provenance()
            .union(&local("approved-decoder", "changed relation derivation")),
    )
    .unwrap();
    expect_stage(
        EquivalenceClaim::establish(snapshot, &rel_id, &changed_rel),
        "invalid",
        "no-independent-equivalence",
    );

    // Unknown change id.
    expect_stage(
        Change::new(snapshot, &object_id("ghost"), equivalent.clone()),
        "invalid",
        "unknown-change-id",
    );

    // Replacement id mismatch.
    let wrong_id = MathObject::new(
        object_id("other"),
        ObjectKind::Bound,
        make_payload("other bound", bound_const_data("5"), vec![]),
        BTreeSet::new(),
        local("local-recheck", "other source"),
    )
    .unwrap();
    expect_stage(
        Change::new(snapshot, &bound_id, wrong_id),
        "invalid",
        "change-id-mismatch",
    );

    // Replacement kind mismatch.
    let wrong_kind = make_object(
        "bound0",
        "lemma",
        "lemma in bound slot",
        lemma_data("X1"),
        vec![],
        &[],
        "local-recheck",
        "wrong kind source",
    );
    expect_stage(
        Change::new(snapshot, &bound_id, wrong_kind),
        "invalid",
        "change-kind-mismatch",
    );

    // Provenance regression: replacement drops the old local provenance.
    let regressed = MathObject::new(
        bound_id.clone(),
        ObjectKind::Bound,
        make_payload("bounded value five", bound_const_data("5"), vec![]),
        BTreeSet::new(),
        local("local-recheck", "brand new source"),
    )
    .unwrap();
    expect_stage(
        Change::new(snapshot, &bound_id, regressed),
        "invalid",
        "provenance-regression",
    );

    // Wrong claim digest (claim established against another replacement).
    let claim = EquivalenceClaim::establish(snapshot, &bound_id, &equivalent).unwrap();
    let change_other = Change::new(snapshot, &bound_id, non_equivalent.clone()).expect("change");
    expect_stage(
        invalidate(snapshot, &[change_other], &[claim]).map(|report| report.to_json()),
        "invalid",
        "claim-digest-mismatch",
    );

    // Claim for a changed id that is not in the change set.
    let claim2 = EquivalenceClaim::establish(snapshot, &bound_id, &equivalent).unwrap();
    let canon_id = object_id("canon0");
    let old_canon = snapshot.object(&canon_id).unwrap().clone();
    let canon_replacement = MathObject::new(
        canon_id.clone(),
        old_canon.kind(),
        make_payload(
            "algebraic canonical form",
            canonicalisation_data("(* (+ z y) x)"),
            vec![],
        ),
        BTreeSet::new(),
        old_canon.local_provenance().union(&local(
            "approved-decoder",
            "equivalent canonical expression",
        )),
    )
    .unwrap();
    let canon_change = Change::new(snapshot, &canon_id, canon_replacement).unwrap();
    expect_stage(
        invalidate(snapshot, &[canon_change], &[claim2]).map(|report| report.to_json()),
        "invalid",
        "unknown-claim",
    );

    // Duplicate change.
    let change = Change::new(snapshot, &bound_id, equivalent.clone()).unwrap();
    let duplicate = change.clone();
    expect_stage(
        invalidate(snapshot, &[change.clone(), duplicate], &[]).map(|report| report.to_json()),
        "invalid",
        "duplicate-change",
    );

    // Replacement introduces a dependency cycle (bound0 -> dsfb0 -> bound0).
    let cyclic_provenance = old_bound
        .local_provenance()
        .union(&local("local-recheck", "cyclic replacement source"));
    let cyclic = MathObject::new(
        bound_id.clone(),
        ObjectKind::Bound,
        make_payload("bounded value five", bound_const_data("5"), vec![]),
        dep_set(&["dsfb0"]),
        cyclic_provenance.clone(),
    )
    .unwrap();
    let context = dev_context(Arc::clone(&policy), &meta);
    let change_cyclic = Change::new(snapshot, &bound_id, cyclic).unwrap();
    expect_stage(
        invalidate(snapshot, &[change_cyclic], &[]).map(|report| report.to_json()),
        "invalid",
        "dependency-cycle",
    );

    // Replacement dangling dependency.
    let dangling = MathObject::new(
        bound_id.clone(),
        ObjectKind::Bound,
        make_payload("bounded value five", bound_const_data("5"), vec![]),
        dep_set(&["ghost"]),
        cyclic_provenance.clone(),
    )
    .unwrap();
    let change_dangling = Change::new(snapshot, &bound_id, dangling).unwrap();
    expect_stage(
        invalidate(snapshot, &[change_dangling], &[]).map(|report| report.to_json()),
        "invalid",
        "unknown-dependency",
    );

    // Replacement pin mismatch.
    let bad_pin = MathObject::new(
        bound_id.clone(),
        ObjectKind::Bound,
        make_payload(
            "bounded value five",
            bound_const_data("5"),
            vec![make_pin("canon0", &"0".repeat(64), PinMode::Content)],
        ),
        dep_set(&["canon0"]),
        cyclic_provenance,
    )
    .unwrap();
    let change_bad_pin = Change::new(snapshot, &bound_id, bad_pin).unwrap();
    expect_stage(
        invalidate(snapshot, &[change_bad_pin], &[]).map(|report| report.to_json()),
        "invalid",
        "replacement-pin-mismatch",
    );

    // The context is only used above to keep the policy path exercised; the
    // same policy fence also refuses a snapshot whose closure contains a
    // dependency's prohibited provenance.
    let tampered = build_fixture(&meta, Tamper::ProhibitedProvenanceDetail);
    let root_closure = tampered
        .snapshot
        .provenance_of(&object_id("snap_inner"))
        .unwrap();
    assert!(root_closure.contains(&local_record("approved-decoder", "target_proof note")));
    assert_eq!(
        restore(&tampered.snapshot, &context).unwrap_err().stage(),
        "inadmissible"
    );
}
