//! Ported `tests/test_failure_memory.py` (T11.131.8c).
//!
//! Exercises the native `failure_memory` module and CLI, including the
//! committed export/prompt, query filters, leakage filtering over a bounded
//! synthetic store, and tamper detection. No Python runtime, cargo build, HOL
//! or protected proof path is used.

use std::collections::BTreeMap;
use std::fs;

use tekmerion::tools::failure_memory as fm;
use tekmerion::tools::failure_store::{self as fsstore, FailureStore};
use tekmerion::tools::json::Json;
use tekmerion::tools::measurement_util::PValue;

use crate::support::*;

const PROVENANCE_PATH: &str = "dev/failure_store/README.md";

fn provenance_sha() -> String {
    fsstore::sha256_file(&repo_root().join(PROVENANCE_PATH)).expect("provenance README")
}

fn outcome_residual(text: &str) -> Json {
    Json::object([
        ("type", Json::Str("residual".to_string())),
        ("residual", Json::Str(text.to_string())),
    ])
}

fn outcome_unsupported(operation: &str) -> Json {
    Json::object([
        ("type", Json::Str("unsupported_semantics".to_string())),
        ("operation", Json::Str(operation.to_string())),
    ])
}

fn event_body(outcome: &Json, attempt: &str, obligation: &str, context: &str) -> Json {
    let derived = fsstore::classify(outcome).expect("outcome classifies");
    Json::object([
        ("schema", Json::Str(fsstore::SCHEMA_EVENT.to_string())),
        ("record_class", Json::Str("observation".to_string())),
        ("recorded_at", Json::Str("2026-12-18".to_string())),
        ("attempt", Json::Str(attempt.to_string())),
        ("parent", Json::Null),
        ("obligation", Json::Str(obligation.to_string())),
        ("context", Json::Str(context.to_string())),
        ("backend", Json::Str("synthetic test backend".to_string())),
        (
            "before",
            Json::object([("state", Json::Str("synthetic before state".to_string()))]),
        ),
        ("outcome", outcome.clone()),
        (
            "operation",
            Json::object([
                ("name", Json::Str("synthetic-op".to_string())),
                ("detail", Json::Str("test".to_string())),
            ]),
        ),
        ("dependencies", Json::Arr(Vec::new())),
        (
            "cost",
            Json::object([
                ("wall_millis", Json::Null),
                ("memory_bytes", Json::Null),
                ("steps", Json::Null),
            ]),
        ),
        (
            "provenance",
            Json::Arr(vec![Json::object([
                ("role", Json::Str("test".to_string())),
                ("path", Json::Str(PROVENANCE_PATH.to_string())),
                ("sha256", Json::Str(provenance_sha())),
            ])]),
        ),
        (
            "retention",
            Json::object([
                ("tier", Json::Str("structured".to_string())),
                ("artifact", Json::Null),
            ]),
        ),
        (
            "replay",
            Json::object([
                ("status", Json::Str("not-recorded".to_string())),
                ("reason", Json::Str("synthetic test".to_string())),
            ]),
        ),
        (
            "observation",
            Json::object([("status", Json::Str("synthetic".to_string()))]),
        ),
        (
            "epistemic",
            Json::object([
                ("category", Json::Str(derived.category.to_string())),
                ("logical_invalidity", Json::Bool(derived.logical_invalidity)),
                (
                    "note",
                    Json::Str("synthetic test observation; not a theorem or verdict".to_string()),
                ),
            ]),
        ),
    ])
}

fn negative_body(event_id: &str, statement: &str, domain: &str, kind: &str) -> Json {
    Json::object([
        ("schema", Json::Str(fsstore::SCHEMA_NEGATIVE.to_string())),
        ("record_class", Json::Str("negative-knowledge".to_string())),
        ("kind", Json::Str(kind.to_string())),
        ("statement", Json::Str(statement.to_string())),
        ("domain", Json::Str(domain.to_string())),
        (
            "authority",
            Json::Str("empirical_strategy_failure".to_string()),
        ),
        (
            "evidence",
            Json::Arr(vec![Json::object([
                ("source", Json::Str("test".to_string())),
                ("detail", Json::Str("synthetic dead end".to_string())),
            ])]),
        ),
        ("attempts", Json::Int(1)),
        ("events", Json::Arr(vec![Json::Str(event_id.to_string())])),
        ("scheduling_weight", Json::Int(2)),
    ])
}

fn dead_end_statements(export: &PValue) -> Vec<String> {
    pv_arr(export, &["known_dead_ends"])
        .iter()
        .map(|row| row.get_str("statement").unwrap_or("").to_string())
        .collect()
}

#[test]
fn test_committed_export_and_prompt_are_current_and_deterministic() {
    let repo = repo_root();
    let export = fm::build_export(&repo, None).expect("committed export builds");
    let again = fm::build_export(&repo, None).expect("committed export rebuilds");
    assert_eq!(
        fm::canonical_text_json(&export),
        fm::canonical_text_json(&again)
    );
    assert_eq!(pv_str(&export, &["schema"]), fm::SCHEMA_EXPORT);
    assert!(pv_bool(&export, &["store", "verified"]));
    assert!(pv_i64(&export, &["counts", "exported_known_dead_ends"]) >= 3);
    assert!(pv_i64(&export, &["counts", "exported_failure_events"]) >= 10);
    assert!(pv_i64(&export, &["counts", "failure_store_obstruction_classes"]) >= 5);
    assert!(
        pv_i64(
            &export,
            &["counts", "linear_certificate_obstruction_classes"]
        ) >= 5
    );
    let statements = dead_end_statements(&export);
    assert!(statements.iter().any(|statement| statement
        == "a memory destination without a typed stored-limb address cannot be lifted into the carry recurrence"));
    for row in pv_arr(&export, &["known_dead_ends"]) {
        assert_eq!(pv_str(row, &["authority"]), "empirical_strategy_failure");
        assert!(!pv_bool(row, &["may_exclude"]));
        assert_eq!(
            pv_str(row, &["exclusion_authority"]),
            "scheduling_weight_only"
        );
    }
    let classes: Vec<&str> = pv_arr(&export, &["obstruction_classes", "failure_store"])
        .iter()
        .map(|row| pv_str(row, &["class"]))
        .collect();
    assert!(classes.contains(&"semantic_gap"));
    assert!(classes.contains(&"mathematical_residual"));
    let linear = pv_path(&export, &["obstruction_classes", "linear_certificate"]);
    assert!(pv_bool(linear, &["available"]));
    let variants: Vec<&str> = pv_arr(linear, &["variants"])
        .iter()
        .filter_map(PValue::as_str)
        .collect();
    assert!(variants.contains(&"MissingMachineStateRelation"));
    assert!(variants.contains(&"InsufficientCarryRepresentation"));
    assert_eq!(
        pv_path(&export, &["filter", "dropped_reasons"])
            .as_obj()
            .unwrap()
            .len(),
        0
    );
    let prompt = pv_str(&export, &["prompt", "text"]);
    assert!(prompt.contains("Known dead ends"));
    assert!(prompt.contains("a memory destination without a typed stored-limb address"));
    assert!(prompt.contains("MissingMachineStateRelation"));
    assert!(prompt.contains("may_exclude=false"));

    let committed = repo.join(fm::DEFAULT_EXPORT_DIR);
    assert_eq!(
        fs::read_to_string(committed.join("export.json")).unwrap(),
        fm::canonical_text_json(&export)
    );
    assert_eq!(
        fs::read_to_string(committed.join("prompt.txt")).unwrap(),
        prompt
    );
}

#[test]
fn test_check_command_and_query_filters() {
    let repo = repo_root();
    let check = run_bin(
        "failure_memory",
        &[
            "--repo".to_string(),
            repo.to_string_lossy().into_owned(),
            "check".to_string(),
        ],
    );
    assert_eq!(check.code, 0, "{}", check.combined());
    assert!(check.stdout.contains("check=ok"), "{}", check.stdout);

    let export = fm::build_export(&repo, None).unwrap();
    let result = fm::query_document(&export, Some("semantic_gap"), None, None, None, None);
    assert_eq!(pv_i64(&result, &["counts", "known_dead_ends"]), 2);
    assert_eq!(pv_i64(&result, &["counts", "failure_events"]), 1);
    for row in pv_arr(&result, &["known_dead_ends"]) {
        assert_eq!(row.get_str("kind"), Some("semantic_gap"));
    }
    let by_domain = fm::query_document(&export, None, Some("memory destination"), None, None, None);
    assert_eq!(pv_i64(&by_domain, &["counts", "known_dead_ends"]), 1);
    let dead_ends = pv_arr(&by_domain, &["known_dead_ends"]);
    assert!(pv_str(&dead_ends[0], &["statement"]).contains("stored-limb address"));
    let by_task = fm::query_document(&export, None, None, Some("cmadd"), None, None);
    assert_eq!(pv_i64(&by_task, &["counts", "known_dead_ends"]), 2);
}

#[test]
fn test_no_protected_or_prohibited_terms_in_committed_export() {
    let repo = repo_root();
    let export = fm::build_export(&repo, None).unwrap();
    let protected = fm::load_protected_target_ids(&repo).unwrap();
    let prohibited = fm::load_prohibited_terms(&repo).unwrap();
    let serialised = format!(
        "{}{}",
        fm::canonical_text_json(&export),
        pv_str(&export, &["prompt", "text"])
    )
    .to_lowercase();
    for target in &protected.ids {
        assert!(
            !serialised.contains(&target.to_lowercase()),
            "protected target leaked: {target}"
        );
    }
    for term in &prohibited.terms {
        assert!(
            !serialised.contains(&term.to_lowercase()),
            "prohibited term leaked: {term}"
        );
    }
}

#[test]
fn test_known_dead_end_surfaced_and_leaky_records_dropped() {
    let repo = repo_root();
    let tmp = TempDir::new("fm-filter");
    let store = FailureStore::new(tmp.path().join("store"), Some(repo.clone()));
    let protected = fm::load_protected_target_ids(&repo).unwrap();
    let reserve_id = protected.ids.iter().next().unwrap().clone();
    let prohibited = "Mont_help";

    let (clean_event, _) = store
        .add_event(&event_body(
            &outcome_residual("clean residual"),
            "x86.synthetic_clean.CLEAN_CORRECT/close",
            "clean synthetic obligation",
            "clean synthetic context",
        ))
        .expect("clean event");
    let (leaky_target_event, _) = store
        .add_event(&event_body(
            &outcome_residual("protected target residual"),
            &format!("{reserve_id}/close"),
            &format!("target {reserve_id}"),
            "leaky by protected target",
        ))
        .expect("leaky target event");
    let (leaky_term_event, _) = store
        .add_event(&event_body(
            &outcome_unsupported("synthetic-op"),
            "x86.synthetic_leak.LEAK_CORRECT/close",
            "clean obligation",
            &format!("uses {prohibited} plugin"),
        ))
        .expect("leaky term event");
    store
        .add_negative(&negative_body(
            &clean_event,
            "known clean dead end: do not require the impossible synthetic order",
            "synthetic clean domain",
            "semantic_gap",
        ))
        .expect("clean negative");
    store
        .add_negative(&negative_body(
            &leaky_target_event,
            "this dead end names a protected target and must be dropped",
            &format!("domain for {reserve_id}"),
            "representation_mismatch",
        ))
        .expect("leaky target negative");
    store
        .add_negative(&negative_body(
            &leaky_term_event,
            &format!("this dead end mentions {prohibited} and must be dropped"),
            "clean domain with prohibited term",
            "abstraction_gap",
        ))
        .expect("leaky term negative");

    let export = fm::build_export(&repo, Some(store.root.as_path())).unwrap();
    assert_eq!(pv_i64(&export, &["counts", "exported_known_dead_ends"]), 1);
    assert_eq!(pv_i64(&export, &["counts", "exported_failure_events"]), 1);
    assert_eq!(pv_i64(&export, &["counts", "dropped_known_dead_ends"]), 2);
    assert_eq!(pv_i64(&export, &["counts", "dropped_events"]), 2);
    assert_eq!(pv_i64(&export, &["counts", "dropped_records"]), 4);
    let reasons: BTreeMap<String, i64> = pv_path(&export, &["filter", "dropped_reasons"])
        .as_obj()
        .unwrap()
        .iter()
        .map(|(key, value)| (key.clone(), value.as_i64().unwrap()))
        .collect();
    let mut expected_reasons = BTreeMap::new();
    expected_reasons.insert("prohibited-term".to_string(), 2);
    expected_reasons.insert("protected-target-hint".to_string(), 2);
    assert_eq!(reasons, expected_reasons);

    let dead_end = &pv_arr(&export, &["known_dead_ends"])[0];
    assert!(pv_str(dead_end, &["statement"]).contains("known clean dead end"));
    assert!(!pv_bool(dead_end, &["may_exclude"]));
    assert_eq!(
        pv_str(dead_end, &["exclusion_authority"]),
        "scheduling_weight_only"
    );
    assert_eq!(
        pv_str(&pv_arr(&export, &["failure_events"])[0], &["attempt"]),
        "x86.synthetic_clean.CLEAN_CORRECT/close"
    );
    let serialised = format!(
        "{}{}",
        fm::canonical_text_json(&export),
        pv_str(&export, &["prompt", "text"])
    );
    assert!(!serialised
        .to_lowercase()
        .contains(&reserve_id.to_lowercase()));
    assert!(!serialised
        .to_lowercase()
        .contains(&prohibited.to_lowercase()));
    assert!(!serialised.contains("protected target and must be dropped"));
    assert!(pv_str(&export, &["prompt", "text"]).contains("known clean dead end"));
}

#[test]
fn test_filter_public_query_does_not_leak_or_exclude() {
    let repo = repo_root();
    let tmp = TempDir::new("fm-query");
    let store = FailureStore::new(tmp.path().join("store"), Some(repo.clone()));
    let (clean_event, _) = store
        .add_event(&event_body(
            &outcome_unsupported("synthetic-op"),
            "x86.synthetic_clean.CLEAN_CORRECT/close",
            "clean obligation",
            "clean context",
        ))
        .unwrap();
    store
        .add_negative(&negative_body(
            &clean_event,
            "known dead end statement",
            "clean domain",
            "semantic_gap",
        ))
        .unwrap();
    let export = fm::build_export(&repo, Some(store.root.as_path())).unwrap();
    let result = fm::query_document(&export, Some("semantic_gap"), None, None, None, None);
    assert_eq!(pv_i64(&result, &["counts", "known_dead_ends"]), 1);
    assert_eq!(pv_i64(&result, &["counts", "failure_events"]), 1);
    for row in pv_arr(&result, &["known_dead_ends"]) {
        assert!(!pv_bool(row, &["may_exclude"]));
        assert_eq!(
            pv_str(row, &["exclusion_authority"]),
            "scheduling_weight_only"
        );
    }
    let filtered = PValue::obj(vec![
        ("store", export.get("store").cloned().unwrap()),
        ("counts", export.get("counts").cloned().unwrap()),
        ("filter", export.get("filter").cloned().unwrap()),
        (
            "obstruction_classes",
            PValue::obj(vec![
                (
                    "failure_store",
                    result.get("obstruction_classes").cloned().unwrap(),
                ),
                (
                    "linear_certificate",
                    result
                        .get("linear_certificate_obstruction_classes")
                        .cloned()
                        .unwrap(),
                ),
            ]),
        ),
        (
            "known_dead_ends",
            result.get("known_dead_ends").cloned().unwrap(),
        ),
        (
            "failure_events",
            result.get("failure_events").cloned().unwrap(),
        ),
        ("limits", export.get("limits").cloned().unwrap()),
    ]);
    let prompt = fm::render_prompt(&filtered);
    assert!(prompt.contains("known dead end statement"), "{prompt}");
}

#[test]
fn test_export_check_detects_tamper() {
    let repo = repo_root();
    let tmp = TempDir::new("fm-tamper");
    let store = FailureStore::new(tmp.path().join("store"), Some(repo.clone()));
    let (clean_event, _) = store
        .add_event(&event_body(
            &outcome_residual("clean residual"),
            "x86.synthetic_clean.CLEAN_CORRECT/close",
            "clean obligation",
            "synthetic",
        ))
        .unwrap();
    store
        .add_negative(&negative_body(
            &clean_event,
            "known dead end statement",
            "clean domain",
            "semantic_gap",
        ))
        .unwrap();
    let export = fm::build_export(&repo, Some(store.root.as_path())).unwrap();
    let out = tmp.path().join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("export.json"), fm::canonical_text_json(&export)).unwrap();
    fs::write(out.join("prompt.txt"), pv_str(&export, &["prompt", "text"])).unwrap();
    let store_root = store.root.to_string_lossy().into_owned();
    let repo_text = repo.to_string_lossy().into_owned();
    let out_text = out.to_string_lossy().into_owned();
    let args: Vec<String> = vec![
        "--repo".to_string(),
        repo_text.clone(),
        "--store-root".to_string(),
        store_root.clone(),
        "check".to_string(),
        "--dir".to_string(),
        out_text.clone(),
    ];
    let ok = run_bin("failure_memory", &args);
    assert_eq!(ok.code, 0, "{}", ok.combined());
    fs::write(out.join("prompt.txt"), "tampered\n").unwrap();
    let tampered = run_bin("failure_memory", &args);
    assert_eq!(tampered.code, 1, "{}", tampered.combined());
}
