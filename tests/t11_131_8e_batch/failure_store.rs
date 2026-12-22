//! Ported `dev/test_failure_store.py` (T11.131.8e).
//!
//! Exercises the native `failure_store` library and `seed_real` ingestion on
//! bounded temporary stores and the committed failure store. No Python
//! runtime, no network, no proof/kernel run.

use std::collections::BTreeMap;
use std::fs;

use tekmerion::tools::failure_store::{self, FailureStore};
use tekmerion::tools::failure_store_seed;
use tekmerion::tools::json::Json;

use crate::support::*;

const FAKE_SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn s(text: &str) -> Json {
    Json::Str(text.to_string())
}

fn jobj(pairs: Vec<(&str, Json)>) -> Json {
    Json::object(pairs)
}

fn jarr(items: Vec<Json>) -> Json {
    Json::Arr(items)
}

fn evidence(source: &str, detail: &str) -> Json {
    jobj(vec![("source", s(source)), ("detail", s(detail))])
}

fn outcome(kind: &str, extra: Vec<(&str, Json)>) -> Json {
    let mut pairs = vec![("type", s(kind))];
    pairs.extend(extra);
    jobj(pairs)
}

fn event_body(outcome_value: &Json, attempt: &str) -> Json {
    let derived = failure_store::classify(outcome_value).expect("classifiable outcome");
    jobj(vec![
        ("schema", s(failure_store::SCHEMA_EVENT)),
        ("record_class", s("observation")),
        ("recorded_at", s("2026-12-10")),
        ("attempt", s(attempt)),
        ("parent", Json::Null),
        ("obligation", s("synthetic test obligation")),
        ("context", s("synthetic test context")),
        ("backend", s("synthetic test backend")),
        ("before", jobj(vec![("state", s("synthetic before state"))])),
        ("outcome", outcome_value.clone()),
        (
            "operation",
            jobj(vec![("name", s("synthetic-operation")), ("detail", s(""))]),
        ),
        ("dependencies", jarr(Vec::new())),
        (
            "cost",
            jobj(vec![
                ("wall_millis", Json::Null),
                ("memory_bytes", Json::Null),
                ("steps", Json::Null),
                ("note", s("not measured")),
            ]),
        ),
        (
            "provenance",
            jarr(vec![jobj(vec![
                ("role", s("test")),
                ("path", s("test/source.json")),
                ("sha256", s(FAKE_SHA)),
            ])]),
        ),
        (
            "retention",
            jobj(vec![("tier", s("structured")), ("artifact", Json::Null)]),
        ),
        (
            "replay",
            jobj(vec![
                ("status", s("not-recorded")),
                ("reason", s("synthetic test")),
            ]),
        ),
        ("observation", jobj(vec![("status", s("synthetic"))])),
        (
            "epistemic",
            jobj(vec![
                ("category", s(derived.category)),
                ("logical_invalidity", Json::Bool(derived.logical_invalidity)),
                ("note", s("synthetic test record; not a theorem or verdict")),
            ]),
        ),
    ])
}

fn diagnostic_body(of: &str, overrides: Vec<(&str, Json)>) -> Json {
    let mut pairs = vec![
        ("schema", s(failure_store::SCHEMA_DIAGNOSIS)),
        ("record_class", s("diagnosis")),
        ("of", s(of)),
        ("kind", s("mathematical_residual")),
        ("confidence", s("medium")),
        ("relation", s("confirms")),
        ("supersedes", Json::Null),
        (
            "evidence",
            jarr(vec![evidence("test", "synthetic diagnosis")]),
        ),
        ("rationale", s("synthetic test diagnosis")),
    ];
    for (key, value) in overrides {
        if let Some(existing) = pairs.iter_mut().find(|(k, _)| *k == key) {
            existing.1 = value;
        } else {
            pairs.push((key, value));
        }
    }
    jobj(pairs)
}

fn sha256_text(text: &str) -> String {
    tekmerion::tools::sha256::hex(text.as_bytes())
}

fn repo_committed_index() -> Json {
    parse_json_file(&repo_root().join("research/failures/index.json"))
}

#[test]
fn canonical_json_and_address_are_deterministic() {
    let one = jobj(vec![
        ("b", Json::Int(2)),
        ("a", Json::Int(1)),
        (
            "nested",
            jobj(vec![
                ("z", jarr(vec![Json::Int(3), Json::Int(2), Json::Int(1)])),
                ("y", s("é")),
            ]),
        ),
    ]);
    let two = jobj(vec![
        (
            "nested",
            jobj(vec![
                ("y", s("é")),
                ("z", jarr(vec![Json::Int(3), Json::Int(2), Json::Int(1)])),
            ]),
        ),
        ("a", Json::Int(1)),
        ("b", Json::Int(2)),
    ]);
    assert_eq!(
        failure_store::canonical_bytes(&one),
        failure_store::canonical_bytes(&two)
    );
    let raw = failure_store::canonical_bytes(&one);
    assert!(!raw.contains(&b' '));
    assert!(!raw.contains(&b'\n'));
    assert!(raw.starts_with(br#"{"a":1,"b":2,"#));
    let digest = tekmerion::tools::sha256::hex(&raw);
    assert_eq!(failure_store::address(&one), digest);
    assert_eq!(failure_store::address(&two), digest);
    assert_eq!(digest.len(), 64);
}

#[test]
fn record_file_name_is_the_content_address() {
    let tmp = TempDir::new("fs-name");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let (record_id, added) = store
        .add_event(&event_body(
            &outcome("residual", vec![("residual", s("r"))]),
            "test/attempt",
        ))
        .unwrap();
    assert!(added);
    let path = store.path_for("event", &record_id).unwrap();
    let raw = fs::read(&path).unwrap();
    assert_eq!(tekmerion::tools::sha256::hex(&raw), record_id);
    assert_eq!(
        path.file_stem().and_then(|v| v.to_str()),
        Some(record_id.as_str())
    );
    let parsed = tekmerion::tools::json::parse_exact(&raw).unwrap();
    assert_eq!(failure_store::canonical_bytes(&parsed), raw);
    let loaded = store.events().unwrap();
    assert_eq!(
        loaded.get(&record_id).and_then(|e| e.get_str("id")),
        Some(record_id.as_str())
    );
    assert!(parsed.get("id").is_none());
}

#[test]
fn duplicate_ingestion_is_a_noop() {
    let tmp = TempDir::new("fs-dup");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let body = event_body(
        &outcome("residual", vec![("residual", s("r"))]),
        "test/attempt",
    );
    let (first_id, first_added) = store.add_event(&body).unwrap();
    let raw_before = fs::read(store.path_for("event", &first_id).unwrap()).unwrap();
    let (second_id, second_added) = store.add_event(&body).unwrap();
    assert!(first_added);
    assert!(!second_added);
    assert_eq!(first_id, second_id);
    let count = fs::read_dir(store.directory("event").unwrap())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("json"))
        .count();
    assert_eq!(count, 1);
    assert_eq!(
        fs::read(store.path_for("event", &first_id).unwrap()).unwrap(),
        raw_before
    );
}

#[test]
fn append_only_refuses_to_overwrite_an_address() {
    let tmp = TempDir::new("fs-append");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let body = event_body(
        &outcome("residual", vec![("residual", s("r"))]),
        "test/attempt",
    );
    let (record_id, _) = store.add_event(&body).unwrap();
    let path = store.path_for("event", &record_id).unwrap();
    let original = fs::read(&path).unwrap();
    fs::write(&path, b"{\"tampered\":true}").unwrap();
    assert!(store.add_event(&body).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"{\"tampered\":true}");
    assert_ne!(fs::read(&path).unwrap(), original);
    let problems = store.verify();
    assert!(!problems.is_empty());
    assert!(problems.iter().any(|problem| problem.contains("mismatch")));
}

#[test]
fn changed_source_is_drift_missing_source_is_hard() {
    let tmp = TempDir::new("fs-drift");
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let source_path = repo.join("source.txt");
    fs::write(&source_path, "original\n").unwrap();
    let recorded = failure_store::sha256_file(&source_path).unwrap();
    let store = FailureStore::new(tmp.path().join("drift-store"), Some(repo.clone()));
    let mut body = event_body(
        &outcome("residual", vec![("residual", s("r"))]),
        "test/attempt",
    );
    body.as_obj_mut().unwrap().insert(
        "provenance".into(),
        jarr(vec![jobj(vec![
            ("role", s("test")),
            ("path", s("source.txt")),
            ("sha256", s(&recorded)),
        ])]),
    );
    let (event_id, _) = store.add_event(&body).unwrap();
    assert!(store.provenance_drift().is_empty());
    assert!(store.verify().is_empty());

    fs::write(&source_path, "changed\n").unwrap();
    let drift = store.provenance_drift();
    assert_eq!(drift.len(), 1);
    assert_eq!(drift[0].get_str("event_id"), Some(event_id.as_str()));
    assert_eq!(drift[0].get_str("recorded"), Some(recorded.as_str()));
    assert_eq!(
        drift[0].get_str("current"),
        Some(failure_store::sha256_file(&source_path).unwrap().as_str())
    );
    assert_eq!(
        store.events().unwrap()[&event_id]
            .get("provenance")
            .and_then(Json::as_array)
            .and_then(|items| items.first())
            .and_then(|item| item.get_str("sha256")),
        Some(recorded.as_str())
    );
    assert!(store.verify().is_empty());

    fs::remove_file(&source_path).unwrap();
    assert!(store.provenance_drift().is_empty());
    let problems = store.verify();
    assert!(!problems.is_empty());
    assert!(problems
        .iter()
        .any(|problem| problem.contains("provenance source missing")));
}

#[test]
fn retired_source_accepted_only_with_matching_deletion_ledger_digest() {
    let tmp = TempDir::new("fs-retired");
    let repo = tmp.path().join("repo");
    fs::create_dir_all(repo.join("research")).unwrap();
    let recorded = "1111111111111111111111111111111111111111111111111111111111111111";
    let store = FailureStore::new(tmp.path().join("retired-store"), Some(repo.clone()));
    let mut body = event_body(
        &outcome("residual", vec![("residual", s("r"))]),
        "test/attempt",
    );
    body.as_obj_mut().unwrap().insert(
        "provenance".into(),
        jarr(vec![jobj(vec![
            ("role", s("test")),
            ("path", s("tools/retired.py")),
            ("sha256", s(recorded)),
        ])]),
    );
    store.add_event(&body).unwrap();
    let missing = store.verify();
    assert!(
        missing
            .iter()
            .any(|problem| problem.contains("provenance source missing: tools/retired.py")),
        "{missing:?}"
    );

    let ledger_match = format!(
        "{{\"deletions\":[{{\"path\":\"tools/retired.py\",\"sha256\":\"{recorded}\",\"status\":\"retired\"}}]}}"
    );
    fs::write(repo.join("research/rust-port-deletions.json"), ledger_match).unwrap();
    assert!(store.verify().is_empty());

    let ledger_mismatch = "{\"deletions\":[{\"path\":\"tools/retired.py\",\"sha256\":\"2222222222222222222222222222222222222222222222222222222222222222\",\"status\":\"retired\"}]}";
    fs::write(
        repo.join("research/rust-port-deletions.json"),
        ledger_mismatch,
    )
    .unwrap();
    assert!(store
        .verify()
        .iter()
        .any(|problem| problem.contains("provenance source missing: tools/retired.py")));
}

#[test]
fn all_eight_outcomes_classify_conservatively() {
    let tmp = TempDir::new("fs-outcomes");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let cases: Vec<(&str, Json, &str, &str, bool)> = vec![
        (
            "residual",
            outcome("residual", vec![("residual", s("r"))]),
            "mathematical_residual",
            "typed-residual",
            false,
        ),
        (
            "missing_premise",
            outcome(
                "missing_premise",
                vec![("theorem", s("T")), ("required", jarr(vec![s("p")]))],
            ),
            "missing_premise",
            "insufficient-evidence",
            false,
        ),
        (
            "representation_mismatch",
            outcome(
                "representation_mismatch",
                vec![("expected", s("e")), ("actual", s("a"))],
            ),
            "representation_mismatch",
            "typed-residual",
            false,
        ),
        (
            "unsupported_semantics",
            outcome("unsupported_semantics", vec![("operation", s("op"))]),
            "semantic_gap",
            "unsupported-functionality",
            false,
        ),
        (
            "resource_exhausted",
            outcome(
                "resource_exhausted",
                vec![(
                    "limit",
                    jobj(vec![("resource", s("memory")), ("limit", s("cap"))]),
                )],
            ),
            "resource_exhaustion",
            "exhausted-resources",
            false,
        ),
        (
            "backend_exception",
            outcome("backend_exception", vec![("diagnostic", s("boom"))]),
            "implementation_defect",
            "implementation-fault",
            false,
        ),
        (
            "policy_refusal",
            outcome("policy_refusal", vec![("violation", s("v"))]),
            "assurance_refusal",
            "policy-refusal",
            false,
        ),
    ];
    for (label, outcome_value, kind, category, invalid) in cases {
        let derived =
            failure_store::classify(&outcome_value).unwrap_or_else(|e| panic!("{label}: {}", e.0));
        assert_eq!(derived.kind, kind, "{label}");
        assert_eq!(derived.category, category, "{label}");
        assert_eq!(derived.logical_invalidity, invalid, "{label}");
        assert!(!derived.can_exclude, "{label}");
        let record_id = store
            .add_event(&event_body(&outcome_value, &format!("test/{label}")))
            .map(|(id, added)| {
                assert!(added);
                id
            })
            .unwrap_or_else(|e| panic!("{label}: {}", e.0));
        assert!(store.path_for("event", &record_id).unwrap().is_file());
    }
    let unvalidated = outcome(
        "counterexample",
        vec![
            ("proposition", s("P")),
            ("witness", s("w")),
            ("validation", jobj(vec![("status", s("unvalidated"))])),
        ],
    );
    let derived = failure_store::classify(&unvalidated).unwrap();
    assert_eq!(derived.kind, "missing_witness");
    assert_eq!(derived.category, "insufficient-evidence");
    assert!(!derived.logical_invalidity);
    let validated = outcome(
        "counterexample",
        vec![
            ("proposition", s("P")),
            ("witness", s("w")),
            (
                "validation",
                jobj(vec![
                    ("status", s("checked")),
                    ("checker", s("kernel")),
                    ("domain", s("64-bit")),
                ]),
            ),
        ],
    );
    let derived = failure_store::classify(&validated).unwrap();
    assert_eq!(derived.kind, "verified_counterexample");
    assert_eq!(derived.category, "validated-refutation");
    assert!(derived.logical_invalidity);
    assert!(derived.can_exclude);
}

#[test]
fn a_resource_limit_or_policy_gate_is_never_a_false_theorem() {
    let tmp = TempDir::new("fs-resource");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let cases = vec![
        (
            "resource",
            outcome(
                "resource_exhausted",
                vec![(
                    "limit",
                    jobj(vec![("resource", s("time")), ("limit", s("1s"))]),
                )],
            ),
        ),
        (
            "backend",
            outcome("backend_exception", vec![("diagnostic", s("boom"))]),
        ),
        (
            "policy",
            outcome("policy_refusal", vec![("violation", s("v"))]),
        ),
        (
            "unsupported",
            outcome("unsupported_semantics", vec![("operation", s("op"))]),
        ),
        (
            "missing-premise",
            outcome(
                "missing_premise",
                vec![("theorem", s("T")), ("required", jarr(vec![s("p")]))],
            ),
        ),
    ];
    for (label, outcome_value) in cases {
        let mut body = event_body(&outcome_value, &format!("test/{label}"));
        assert_eq!(
            body.get("epistemic")
                .and_then(|e| e.get("logical_invalidity"))
                .and_then(Json::as_bool),
            Some(false)
        );
        let epistemic = body.as_obj_mut().unwrap().get_mut("epistemic").unwrap();
        epistemic
            .as_obj_mut()
            .unwrap()
            .insert("logical_invalidity".into(), Json::Bool(true));
        assert!(
            store.add_event(&body).is_err(),
            "{label}: false theorem accepted"
        );
    }
}

#[test]
fn unknown_outcome_is_refused() {
    let outcome_value = jobj(vec![("type", s("proved-false")), ("detail", s("invented"))]);
    assert!(failure_store::classify(&outcome_value).is_err());
    let tmp = TempDir::new("fs-unknown");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let body = jobj(vec![
        ("schema", s(failure_store::SCHEMA_EVENT)),
        ("record_class", s("observation")),
        ("recorded_at", s("2026-12-10")),
        ("attempt", s("test/unknown")),
        ("parent", Json::Null),
        ("obligation", s("obligation")),
        ("context", s("context")),
        ("backend", s("backend")),
        ("before", jobj(vec![("state", s("before"))])),
        ("outcome", outcome_value),
        (
            "operation",
            jobj(vec![("name", s("op")), ("detail", s(""))]),
        ),
        ("dependencies", jarr(Vec::new())),
        (
            "cost",
            jobj(vec![
                ("wall_millis", Json::Null),
                ("memory_bytes", Json::Null),
                ("steps", Json::Null),
                ("note", s("not measured")),
            ]),
        ),
        (
            "provenance",
            jarr(vec![jobj(vec![
                ("role", s("test")),
                ("path", s("test/source.json")),
                ("sha256", s(FAKE_SHA)),
            ])]),
        ),
        (
            "retention",
            jobj(vec![("tier", s("structured")), ("artifact", Json::Null)]),
        ),
        (
            "replay",
            jobj(vec![
                ("status", s("not-recorded")),
                ("reason", s("synthetic test")),
            ]),
        ),
        ("observation", jobj(vec![("status", s("synthetic"))])),
        (
            "epistemic",
            jobj(vec![
                ("category", s("typed-residual")),
                ("logical_invalidity", Json::Bool(false)),
                ("note", s("not a verdict")),
            ]),
        ),
    ]);
    assert!(store.add_event(&body).is_err());
}

#[test]
fn all_edge_kinds_and_status_discipline() {
    let tmp = TempDir::new("fs-links");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let (first, _) = store
        .add_event(&event_body(
            &outcome("residual", vec![("residual", s("a"))]),
            "test/a",
        ))
        .unwrap();
    let (second, _) = store
        .add_event(&event_body(
            &outcome("residual", vec![("residual", s("b"))]),
            "test/b",
        ))
        .unwrap();
    for kind in failure_store::EDGE_KINDS {
        let link = jobj(vec![
            ("schema", s(failure_store::SCHEMA_LINK)),
            ("record_class", s("link")),
            ("from", s(&first)),
            ("to", s(&second)),
            ("kind", s(kind)),
            ("status", s("hypothesis")),
            (
                "evidence",
                jarr(vec![evidence("test", &format!("synthetic {kind}"))]),
            ),
        ]);
        let (record_id, added) = store.add_link(&link).unwrap();
        assert!(added, "{kind}");
        assert_eq!(
            store.links().unwrap()[&record_id].get_str("status"),
            Some("hypothesis")
        );
    }
    let established = jobj(vec![
        ("schema", s(failure_store::SCHEMA_LINK)),
        ("record_class", s("link")),
        ("from", s(&second)),
        ("to", s(&first)),
        ("kind", s("depends_on")),
        ("status", s("established")),
        (
            "evidence",
            jarr(vec![evidence("test", "synthetic established edge")]),
        ),
    ]);
    store.add_link(&established).unwrap();

    let mut no_evidence = established.clone();
    no_evidence
        .as_obj_mut()
        .unwrap()
        .insert("kind".into(), s("generalizes"));
    no_evidence
        .as_obj_mut()
        .unwrap()
        .insert("evidence".into(), jarr(Vec::new()));
    assert!(store.add_link(&no_evidence).is_err());

    let (_, duplicate_added) = store.add_link(&established).unwrap();
    assert!(!duplicate_added);

    let mut conflicting = established.clone();
    conflicting.as_obj_mut().unwrap().insert(
        "evidence".into(),
        jarr(vec![evidence("test", "different evidence")]),
    );
    assert!(store.add_link(&conflicting).is_err());

    let mut dangling = established.clone();
    dangling
        .as_obj_mut()
        .unwrap()
        .insert("to".into(), s(&"f".repeat(64)));
    assert!(store.add_link(&dangling).is_err());

    let mut self_loop = established.clone();
    self_loop
        .as_obj_mut()
        .unwrap()
        .insert("from".into(), s(&first));
    self_loop
        .as_obj_mut()
        .unwrap()
        .insert("to".into(), s(&first));
    assert!(store.add_link(&self_loop).is_err());

    let index = store.index().unwrap();
    let counts = index.get("counts").unwrap();
    assert_eq!(
        counts.get_i64("links"),
        Some(failure_store::EDGE_KINDS.len() as i64 + 1)
    );
    assert_eq!(counts.get_i64("links_established"), Some(1));
    assert_eq!(
        counts.get_i64("links_hypothesis"),
        Some(failure_store::EDGE_KINDS.len() as i64)
    );
}

#[test]
fn diagnoses_are_appended_and_supersession_is_checked() {
    let tmp = TempDir::new("fs-diag");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let (event_id, _) = store
        .add_event(&event_body(
            &outcome("residual", vec![("residual", s("r"))]),
            "test/attempt",
        ))
        .unwrap();
    let (first, _) = store
        .add_diagnosis(&diagnostic_body(&event_id, vec![]))
        .unwrap();
    let (second, _) = store
        .add_diagnosis(&diagnostic_body(
            &event_id,
            vec![
                ("relation", s("supersedes")),
                ("supersedes", s(&first)),
                ("rationale", s("corrected reading")),
            ],
        ))
        .unwrap();
    assert_eq!(
        store.diagnoses().unwrap()[&second]
            .get("supersedes")
            .and_then(Json::as_str),
        Some(first.as_str())
    );
    assert_eq!(
        store.events().unwrap()[&event_id]
            .get("outcome")
            .and_then(|o| o.get_str("type")),
        Some("residual")
    );
    assert!(store
        .add_diagnosis(&diagnostic_body(
            &event_id,
            vec![
                ("relation", s("supersedes")),
                ("supersedes", s(&"e".repeat(64))),
            ],
        ))
        .is_err());
    assert!(store
        .add_diagnosis(&diagnostic_body(&"d".repeat(64), vec![]))
        .is_err());
}

#[test]
fn empirical_failure_only_schedules() {
    let tmp = TempDir::new("fs-neg");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let (event_id, _) = store
        .add_event(&event_body(
            &outcome("unsupported_semantics", vec![("operation", s("op"))]),
            "test/attempt",
        ))
        .unwrap();
    let entry = jobj(vec![
        ("schema", s(failure_store::SCHEMA_NEGATIVE)),
        ("record_class", s("negative-knowledge")),
        ("kind", s("semantic_gap")),
        ("statement", s("the strategy did not work")),
        ("domain", s("test-domain")),
        ("authority", s("empirical_strategy_failure")),
        (
            "evidence",
            jarr(vec![evidence("test", "one failed attempt")]),
        ),
        ("attempts", Json::Int(1)),
        ("events", jarr(vec![s(&event_id)])),
        ("scheduling_weight", Json::Int(1)),
    ]);
    store.add_negative(&entry).unwrap();
    assert_eq!(store.may_exclude("test-domain").unwrap().0, false);
    assert_eq!(store.scheduling_weight("test-domain").unwrap(), 1);
    assert_eq!(store.may_exclude("another-domain").unwrap().0, false);
}

#[test]
fn certified_impossibility_needs_a_validated_refutation() {
    let tmp = TempDir::new("fs-cert");
    let store = FailureStore::new(tmp.path().join("store"), None);
    let (residual_id, _) = store
        .add_event(&event_body(
            &outcome("residual", vec![("residual", s("r"))]),
            "test/residual",
        ))
        .unwrap();
    let certified = jobj(vec![
        ("schema", s(failure_store::SCHEMA_NEGATIVE)),
        ("record_class", s("negative-knowledge")),
        ("kind", s("mathematical_residual")),
        ("statement", s("impossible")),
        ("domain", s("test-domain")),
        ("authority", s("certified_impossibility")),
        ("evidence", jarr(vec![evidence("test", "claimed")])),
        ("attempts", Json::Int(1)),
        ("events", jarr(vec![s(&residual_id)])),
        ("scheduling_weight", Json::Int(0)),
        (
            "refutation",
            jobj(vec![
                ("event", s(&residual_id)),
                ("domain", s("test-domain")),
            ]),
        ),
    ]);
    assert!(store.add_negative(&certified).is_err());

    let (counterexample_id, _) = store
        .add_event(&event_body(
            &outcome(
                "counterexample",
                vec![
                    ("proposition", s("P")),
                    ("witness", s("w")),
                    (
                        "validation",
                        jobj(vec![
                            ("status", s("checked")),
                            ("checker", s("kernel")),
                            ("domain", s("test-domain")),
                        ]),
                    ),
                ],
            ),
            "test/counterexample",
        ))
        .unwrap();
    let mut fixed = certified.clone();
    fixed
        .as_obj_mut()
        .unwrap()
        .insert("events".into(), jarr(vec![s(&counterexample_id)]));
    fixed.as_obj_mut().unwrap().insert(
        "refutation".into(),
        jobj(vec![
            ("event", s(&counterexample_id)),
            ("domain", s("test-domain")),
        ]),
    );
    store.add_negative(&fixed).unwrap();
    let (may_exclude, by) = store.may_exclude("test-domain").unwrap();
    assert!(may_exclude);
    assert!(by.is_some());
    assert!(!store.may_exclude("other-domain").unwrap().0);

    let mut missing_evidence = fixed.clone();
    missing_evidence
        .as_obj_mut()
        .unwrap()
        .insert("evidence".into(), jarr(Vec::new()));
    assert!(store.add_negative(&missing_evidence).is_err());
}

// ---------------------------------------------------------------------------
// Real committed store
// ---------------------------------------------------------------------------

fn seeded_store(tmp: &TempDir) -> (FailureStore, i64, i64) {
    let store = FailureStore::new(tmp.path().join("failures"), Some(repo_root()));
    let (added, duplicate) = failure_store_seed::seed_real(&store, &repo_root()).unwrap();
    (store, added, duplicate)
}

fn only_event<F: Fn(&Json) -> bool>(store: &FailureStore, predicate: F) -> Json {
    let events = store.events().unwrap();
    let matches: Vec<&Json> = events.values().filter(|event| predicate(event)).collect();
    assert_eq!(matches.len(), 1, "expected exactly one match");
    matches[0].clone()
}

fn get_array<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value.get(key).and_then(Json::as_array).unwrap_or(&[])
}

#[test]
fn real_records_are_reproducible_and_content_addressed() {
    let tmp = TempDir::new("fs-real");
    let (store, added, _duplicate) = seeded_store(&tmp);
    let committed_index = repo_committed_index();
    let counts = committed_index.get("counts").unwrap();
    let expected_records = counts.get_i64("events").unwrap()
        + counts.get_i64("diagnoses").unwrap()
        + counts.get_i64("links").unwrap()
        + counts.get_i64("negative_knowledge").unwrap();
    assert_eq!(added, expected_records);

    // The committed events predate the T11.134.5 repository-state correction
    // appended to research/receipts/xcii455-modular-close.md. That correction
    // changes only the receipt digest recorded in the two n25519 event
    // provenance blocks (and therefore their content addresses and parent
    // reference); the original records are preserved unchanged. The erratum
    // (research/receipts/xcii455-provenance-erratum.md) records the exact
    // before/after digests and addresses. Assert those exact values rather
    // than normalising the different addresses into equality.
    const XCII455_ORIGINAL_SHA256: &str =
        "98ce8c9de3f214a83d47eb5f8a87fe3fb78680e370b5531b7ae1754e9d9ef549";
    const XCII455_CURRENT_SHA256: &str =
        "518a05a797ff988ec3e10a0d6b080a7e4d1f607fce8869bd4db6c098fef89c71";
    const XCII455_ORIGINAL_COARSE_ID: &str =
        "90ad1a7542b5945615b037707bbd3544c135fa9aaae92fb98eb56fe49710f24d";
    const XCII455_ORIGINAL_REFINED_ID: &str =
        "fec891158671822410fc3e29a3e5264b8d6dd870a72e42ff2a22da74e4aaad69";
    const XCII455_CURRENT_COARSE_ID: &str =
        "9faf404b6d7c1ca318432ab50160e0362cb66e1463feffe7bb94d4ca5a679f43";
    const XCII455_CURRENT_REFINED_ID: &str =
        "78bff674fbe4bf07c87a6c68eac050c57cdb72bad621e47cda2072746281c99a";
    const XCII455_COARSE_ATTEMPT: &str = "x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close";
    const XCII455_REFINED_ATTEMPT: &str =
        "x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT/close-refined";
    let committed_store =
        FailureStore::new(repo_root().join("research/failures"), Some(repo_root()));
    let committed_events = committed_store.events().unwrap();
    let generated_events = store.events().unwrap();
    let attempt_map = |events: &BTreeMap<String, Json>| -> BTreeMap<String, String> {
        events
            .iter()
            .map(|(id, event)| {
                (
                    event.get_str("attempt").unwrap_or("").to_string(),
                    id.clone(),
                )
            })
            .collect()
    };
    let committed_attempts = attempt_map(&committed_events);
    let generated_attempts = attempt_map(&generated_events);
    assert_eq!(
        committed_attempts.len() as i64,
        counts.get_i64("events").unwrap()
    );
    assert_eq!(
        generated_attempts
            .keys()
            .collect::<std::collections::BTreeSet<_>>(),
        committed_attempts
            .keys()
            .collect::<std::collections::BTreeSet<_>>()
    );
    let current_xcii455 =
        failure_store::sha256_file(&repo_root().join("research/receipts/xcii455-modular-close.md"))
            .unwrap();
    assert_eq!(current_xcii455, XCII455_CURRENT_SHA256);

    assert_eq!(
        committed_attempts[XCII455_COARSE_ATTEMPT],
        XCII455_ORIGINAL_COARSE_ID
    );
    assert_eq!(
        committed_attempts[XCII455_REFINED_ATTEMPT],
        XCII455_ORIGINAL_REFINED_ID
    );
    assert_eq!(
        generated_attempts[XCII455_COARSE_ATTEMPT],
        XCII455_CURRENT_COARSE_ID
    );
    assert_eq!(
        generated_attempts[XCII455_REFINED_ATTEMPT],
        XCII455_CURRENT_REFINED_ID
    );
    let committed_refined = &committed_events[XCII455_ORIGINAL_REFINED_ID];
    assert_eq!(
        committed_refined.get_str("parent"),
        Some(XCII455_ORIGINAL_COARSE_ID)
    );
    let generated_refined = &generated_events[XCII455_CURRENT_REFINED_ID];
    assert_eq!(
        generated_refined.get_str("parent"),
        Some(XCII455_CURRENT_COARSE_ID)
    );
    let committed_coarse = &committed_events[XCII455_ORIGINAL_COARSE_ID];
    assert!(matches!(
        committed_coarse.get("parent"),
        None | Some(Json::Null)
    ));
    for (event, expected) in [
        (committed_coarse, XCII455_ORIGINAL_SHA256),
        (committed_refined, XCII455_ORIGINAL_SHA256),
    ] {
        let sha = get_array(event, "provenance")
            .iter()
            .find(|source| {
                source.get_str("path") == Some("research/receipts/xcii455-modular-close.md")
            })
            .and_then(|source| source.get_str("sha256"));
        assert_eq!(sha, Some(expected));
    }
    for (event, expected) in [
        (
            &generated_events[XCII455_CURRENT_COARSE_ID],
            current_xcii455.as_str(),
        ),
        (
            &generated_events[XCII455_CURRENT_REFINED_ID],
            current_xcii455.as_str(),
        ),
    ] {
        let sha = get_array(event, "provenance")
            .iter()
            .find(|source| {
                source.get_str("path") == Some("research/receipts/xcii455-modular-close.md")
            })
            .and_then(|source| source.get_str("sha256"));
        assert_eq!(sha, Some(expected));
    }
    let erratum =
        fs::read_to_string(repo_root().join("research/receipts/xcii455-provenance-erratum.md"))
            .expect("xcii455 erratum receipt");
    for token in [
        XCII455_ORIGINAL_SHA256,
        XCII455_CURRENT_SHA256,
        XCII455_ORIGINAL_COARSE_ID,
        XCII455_ORIGINAL_REFINED_ID,
        XCII455_CURRENT_COARSE_ID,
        XCII455_CURRENT_REFINED_ID,
    ] {
        assert!(erratum.contains(token), "erratum missing {token}");
    }

    // After the exact address/parent/provenance assertions above, verify that
    // all other event content is reproduced byte-for-byte. Only the documented
    // receipt-provenance digest, id and parent differ for the two n25519 events;
    // every other attempt must match with no substitution at all.
    let mut differing_attempts: Vec<String> = Vec::new();
    for attempt in committed_attempts.keys() {
        let committed_id = &committed_attempts[attempt];
        let generated_id = &generated_attempts[attempt];
        if committed_id != generated_id {
            differing_attempts.push(attempt.clone());
        }
        let committed_event = &committed_events[committed_id];
        let generated_event = &generated_events[generated_id];
        if committed_id == generated_id {
            assert_eq!(
                tekmerion::tools::json::encode_canonical(generated_event),
                tekmerion::tools::json::encode_canonical(committed_event),
                "event parity for {attempt}"
            );
            continue;
        }
        let strip_documented_receipt_diff = |event: &Json| -> Json {
            let mut copy = event.clone();
            let map = copy.as_obj_mut().unwrap();
            map.remove("id");
            map.remove("parent");
            if let Some(Json::Arr(provenance)) = map.get_mut("provenance") {
                for source in provenance.iter_mut() {
                    if source.get_str("path") == Some("research/receipts/xcii455-modular-close.md")
                    {
                        source.as_obj_mut().unwrap().insert(
                            "sha256".into(),
                            Json::Str("<documented-receipt-digest>".into()),
                        );
                    }
                }
            }
            copy
        };
        assert_eq!(
            tekmerion::tools::json::encode_canonical(&strip_documented_receipt_diff(
                generated_event
            )),
            tekmerion::tools::json::encode_canonical(&strip_documented_receipt_diff(
                committed_event
            )),
            "event parity outside documented receipt provenance for {attempt}"
        );
    }
    differing_attempts.sort();
    assert_eq!(
        differing_attempts,
        vec![
            XCII455_COARSE_ATTEMPT.to_string(),
            XCII455_REFINED_ATTEMPT.to_string()
        ]
    );

    for entry in fs::read_dir(store.directory("event").unwrap()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let raw = fs::read(&path).unwrap();
        let stem = path.file_stem().unwrap().to_str().unwrap();
        assert_eq!(tekmerion::tools::sha256::hex(&raw), stem);
        let parsed = tekmerion::tools::json::parse_exact(&raw).unwrap();
        assert_eq!(failure_store::canonical_bytes(&parsed), raw);
    }

    let ledger = tekmerion::tools::json::parse_exact(
        &fs::read(repo_root().join("research/rust-port-deletions.json")).unwrap(),
    )
    .unwrap();
    let retired: BTreeMap<String, String> = ledger
        .get("deletions")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| entry.get_str("status") == Some("retired"))
        .filter_map(|entry| {
            Some((
                entry.get_str("path")?.to_string(),
                entry.get_str("sha256")?.to_string(),
            ))
        })
        .collect();
    let drift: BTreeMap<(String, String), Json> = store
        .provenance_drift()
        .into_iter()
        .map(|item| {
            (
                (
                    item.get_str("event_id").unwrap_or("").to_string(),
                    item.get_str("path").unwrap_or("").to_string(),
                ),
                item,
            )
        })
        .collect();
    for (event_id, event) in store.events().unwrap() {
        for source in get_array(&event, "provenance") {
            let path_text = source.get_str("path").unwrap_or("");
            let path = repo_root().join(path_text);
            if !path.is_file() {
                assert_eq!(
                    retired.get(path_text).map(String::as_str),
                    source.get_str("sha256"),
                    "missing provenance source must match a retired deletion-ledger digest: {path_text}"
                );
                continue;
            }
            let actual = failure_store::sha256_file(&path).unwrap();
            let key = (event_id.clone(), path_text.to_string());
            match drift.get(&key) {
                Some(item) => {
                    assert_eq!(
                        item.get_str("recorded"),
                        source.get_str("sha256"),
                        "unreported drift for {key:?}"
                    );
                    assert_eq!(item.get_str("current"), Some(actual.as_str()));
                }
                None => assert_eq!(
                    actual,
                    source.get_str("sha256").unwrap_or(""),
                    "unexpected drift for {key:?}"
                ),
            }
        }
    }

    // The committed index is reproduced exactly from the committed records;
    // the freshly seeded index matches it in counts and is deterministic, with
    // only the two receipt-corrected n25519 links/diagnoses re-addressed.
    let committed_rebuilt = committed_store.index().unwrap();
    assert_eq!(
        tekmerion::tools::json::encode_canonical(&committed_rebuilt),
        tekmerion::tools::json::encode_canonical(&committed_index)
    );
    let index = store.index().unwrap();
    let index_again = store.index().unwrap();
    assert_eq!(
        tekmerion::tools::json::encode_canonical(&index),
        tekmerion::tools::json::encode_canonical(&index_again)
    );
    assert_eq!(
        tekmerion::tools::json::encode_canonical(index.get("counts").unwrap()),
        tekmerion::tools::json::encode_canonical(counts)
    );

    let (again_added, again_duplicate) =
        failure_store_seed::seed_real(&store, &repo_root()).unwrap();
    assert_eq!(again_added, 0);
    assert_eq!(again_duplicate, expected_records);
}

#[test]
fn real_epistemic_discipline() {
    let tmp = TempDir::new("fs-real-epi");
    let (store, _, _) = seeded_store(&tmp);
    let index = store.index().unwrap();
    let counts = index.get("counts").unwrap();
    assert_eq!(counts.get_i64("logical_refutations"), Some(0));
    assert_eq!(counts.get_i64("certified_impossibilities"), Some(0));
    assert_eq!(counts.get_i64("empirical_strategy_failures"), Some(3));
    let events = store.events().unwrap();
    for event in events.values() {
        assert_eq!(
            event
                .get("epistemic")
                .and_then(|e| e.get("logical_invalidity"))
                .and_then(Json::as_bool),
            Some(false)
        );
        assert_ne!(
            event
                .get("outcome")
                .and_then(|o| o.get_str("type"))
                .unwrap_or(""),
            "counterexample"
        );
    }
    let statuses: std::collections::BTreeSet<String> = events
        .values()
        .filter_map(|event| event.get("replay"))
        .filter_map(|replay| replay.get_str("status"))
        .map(str::to_string)
        .collect();
    assert!(!statuses.contains("replayed"));
    assert!(statuses.contains("not-recorded"));
    assert!(statuses.contains("command-recorded-not-run"));
    for event in events.values() {
        let replay = event.get("replay").unwrap();
        if replay.get_str("status") == Some("not-recorded") {
            assert!(!replay.get_str("reason").unwrap_or("").is_empty());
        }
        if replay.get_str("status") == Some("command-recorded-not-run") {
            assert!(!replay.get_str("command").unwrap_or("").is_empty());
        }
    }
}

#[test]
fn the_five_real_failure_stories() {
    let tmp = TempDir::new("fs-real-stories");
    let (store, _, _) = seeded_store(&tmp);
    let refusal = only_event(&store, |e| {
        e.get("outcome").and_then(|o| o.get_str("type")) == Some("policy_refusal")
    });
    assert_eq!(
        refusal.get("outcome").and_then(|o| o.get_str("violation")),
        Some("no-audited-answer-identity")
    );
    assert_eq!(
        refusal.get("observation").and_then(|o| o.get_str("status")),
        Some("refused")
    );
    assert_eq!(
        refusal.get("epistemic").and_then(|e| e.get_str("category")),
        Some("policy-refusal")
    );

    let coarse = only_event(&store, |e| {
        e.get("outcome").and_then(|o| o.get_str("residual"))
            == Some("modular-reduction-of-product-plus-addend")
    });
    let refined = only_event(&store, |e| {
        e.get("outcome").and_then(|o| o.get_str("residual")) == Some("REDUCE_STEP_ARITH")
    });
    let links = store.links().unwrap();
    let refine_links = links.values().filter(|link| {
        link.get_str("from") == coarse.get_str("id")
            && link.get_str("to") == refined.get_str("id")
            && link.get_str("kind") == Some("refines")
            && link.get_str("status") == Some("established")
    });
    assert_eq!(refine_links.count(), 1);

    let memdest = only_event(&store, |e| {
        e.get("outcome").and_then(|o| o.get_str("type")) == Some("unsupported_semantics")
    });
    let gap = only_event(&store, |e| {
        e.get("outcome")
            .and_then(|o| o.get_str("residual"))
            .unwrap_or("")
            .starts_with("sequential-assembly")
    });
    let established = only_event(&store, |e| {
        e.get("outcome")
            .and_then(|o| o.get_str("residual"))
            .unwrap_or("")
            .starts_with("kernel-instantiation")
    });
    let resolved_memdest = links.values().filter(|link| {
        link.get_str("from") == memdest.get_str("id")
            && link.get_str("to") == gap.get_str("id")
            && link.get_str("kind") == Some("resolved_by")
            && link.get_str("status") == Some("established")
    });
    assert_eq!(resolved_memdest.count(), 1);
    let resolved_gap = links.values().filter(|link| {
        link.get_str("from") == gap.get_str("id")
            && link.get_str("to") == established.get_str("id")
            && link.get_str("kind") == Some("resolved_by")
            && link.get_str("status") == Some("established")
    });
    assert_eq!(resolved_gap.count(), 1);
    assert_eq!(
        established
            .get("observation")
            .and_then(|o| o.get_str("kernel_verdict")),
        Some("absent")
    );

    let tactic = only_event(&store, |e| {
        e.get("outcome").and_then(|o| o.get_str("type")) == Some("backend_exception")
            && e.get("observation")
                .and_then(|o| o.get_str("kernel_verdict"))
                == Some("absent")
    });
    let order_fix = only_event(&store, |e| {
        e.get("outcome").and_then(|o| o.get_str("type")) == Some("resource_exhausted")
    });
    assert_eq!(
        tactic
            .get("observation")
            .and_then(|o| o.get_str("kernel_verdict")),
        Some("absent")
    );
    assert_eq!(
        order_fix
            .get("observation")
            .and_then(|o| o.get_str("kernel_verdict")),
        Some("absent")
    );
    let hypothesis_links = links.values().filter(|link| {
        link.get_str("from") == tactic.get_str("id")
            && link.get_str("to") == order_fix.get_str("id")
            && link.get_str("kind") == Some("resolved_by")
            && link.get_str("status") == Some("hypothesis")
    });
    assert_eq!(hypothesis_links.count(), 1);

    let diagnoses = store.diagnoses().unwrap();
    let tactic_id = tactic.get_str("id").unwrap();
    let of_tactic: Vec<&Json> = diagnoses
        .values()
        .filter(|diagnosis| diagnosis.get_str("of") == Some(tactic_id))
        .collect();
    let superseding: Vec<&&Json> = of_tactic
        .iter()
        .filter(|diagnosis| diagnosis.get_str("relation") == Some("supersedes"))
        .collect();
    assert_eq!(superseding.len(), 1);
    let target = &diagnoses[superseding[0].get_str("supersedes").unwrap()];
    assert_eq!(target.get_str("of"), Some(tactic_id));
    assert_eq!(target.get_str("kind"), Some("implementation_defect"));
    assert_eq!(
        superseding[0].get_str("kind"),
        Some("representation_mismatch")
    );

    let control_path = repo_root().join(
        "research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json",
    );
    let control = parse_json_file(&control_path);
    assert_eq!(
        control.get("observation").and_then(|o| o.get_str("status")),
        Some("checked")
    );
    assert_eq!(
        control.get("verdict").and_then(|v| v.get_str("status")),
        Some("checked")
    );
    let events = store.events().unwrap();
    let paths: std::collections::BTreeSet<String> = events
        .values()
        .flat_map(|event| get_array(event, "provenance"))
        .filter_map(|source| source.get_str("path"))
        .map(str::to_string)
        .collect();
    assert!(!paths.contains(
        "research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json"
    ));
    assert!(!events
        .values()
        .any(|event| event.get_str("attempt").unwrap_or("").starts_with("arm.")));
}

#[test]
fn verify_is_clean() {
    let tmp = TempDir::new("fs-real-verify");
    let (store, _, _) = seeded_store(&tmp);
    assert_eq!(store.verify(), Vec::<String>::new());
}

#[test]
fn provenance_drift_is_named_and_non_fatal() {
    let tmp = TempDir::new("fs-real-drift");
    let (store, _, _) = seeded_store(&tmp);
    let event_id = "c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068";
    let path_text = "src/tools/emit.rs";
    let drift = store
        .provenance_drift()
        .into_iter()
        .find(|item| {
            item.get_str("event_id") == Some(event_id) && item.get_str("path") == Some(path_text)
        })
        .expect("recorded emit.rs drift reported");
    assert_eq!(
        drift.get_str("recorded"),
        Some("9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468")
    );
    let current = failure_store::sha256_file(&repo_root().join(path_text)).unwrap();
    assert_eq!(drift.get_str("current"), Some(current.as_str()));
    let events = store.events().unwrap();
    let source = get_array(&events[event_id], "provenance")
        .iter()
        .find(|source| source.get_str("path") == Some(path_text))
        .unwrap();
    assert_eq!(source.get_str("sha256"), drift.get_str("recorded"));
    assert_eq!(store.verify(), Vec::<String>::new());
}
