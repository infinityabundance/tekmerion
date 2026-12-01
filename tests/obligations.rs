//! TELOS.008 controls: the obligation registry refuses invalid ledgers, derives
//! closure from evidence, and is immune to prose keywords.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::obligations::{
    acceptance_receipt_json, assurance_gate, import_inventory, run_acceptance, strict_gate_inputs,
    unfinished_justification, verify_evidence, write_acceptance_receipt, AcceptanceReport,
    Blockers, Closure, Critical, Evidence, EvidenceStatus, Obligation, Registry, Satisfied,
};
use tekmerion::tools::json::{encode, parse, Json};
use tekmerion::tools::sha256;

/// An immutable 40-hex git commit identity used by SATISFIED fixtures.
const COMMIT_SHA: &str = "690705f972411dd5c8e50970744f2cb85872c60a";

fn base(id: &str, state: &str) -> Obligation {
    Obligation {
        id: id.to_string(),
        title: format!("obligation {id}"),
        origin: "tests/obligations.rs".to_string(),
        acceptance: "test acceptance criterion".to_string(),
        acceptance_digest: None,
        state: state.to_string(),
        execution: if state == "SATISFIED" {
            "INACTIVE".to_string()
        } else {
            "QUEUED".to_string()
        },
        assurance: Vec::new(),
        dependencies: Vec::new(),
        equivalent_obligations: Vec::new(),
        supersedes: None,
        evidence: Vec::new(),
        closure: None,
        verification_command: String::new(),
        residual_assumptions: Vec::new(),
        defeaters: Vec::new(),
    }
}

fn receipt() -> Evidence {
    bound_receipt("research/receipts/test.md", &"a".repeat(64))
}

fn bound_receipt(path: &str, digest: &str) -> Evidence {
    Evidence {
        kind: "receipt".to_string(),
        path: path.to_string(),
        detail: "test receipt".to_string(),
        revision: COMMIT_SHA.to_string(),
        digest: Some(digest.to_string()),
    }
}

fn unbound_receipt() -> Evidence {
    Evidence {
        kind: "receipt".to_string(),
        path: "research/receipts/test.md".to_string(),
        detail: "test receipt".to_string(),
        revision: COMMIT_SHA.to_string(),
        digest: None,
    }
}

fn decision() -> Closure {
    Closure {
        decision: "evidence-satisfied".to_string(),
        justification: "test justification".to_string(),
        revision: COMMIT_SHA.to_string(),
    }
}

fn satisfied(id: &str) -> Obligation {
    let mut obligation = base(id, "SATISFIED");
    obligation.evidence.push(receipt());
    obligation.closure = Some(decision());
    obligation
}

fn dependencies(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_string()).collect()
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-obl-{}-{label}-{unique}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn bound_satisfied(id: &str, path: &str, digest: &str) -> Obligation {
    let mut obligation = base(id, "SATISFIED");
    obligation.evidence.push(bound_receipt(path, digest));
    obligation.closure = Some(decision());
    obligation
}

// ---------------------------------------------------------------------------
// 1. Duplicate identifiers
// ---------------------------------------------------------------------------

#[test]
fn duplicate_id_is_refused() {
    let registry =
        Registry::from_obligations(vec![base("TELOS.T1", "OPEN"), base("TELOS.T1", "OPEN")]);
    let error = registry.expect_err("a duplicate id must be refused");
    assert!(error.contains("duplicate obligation id"), "{error}");
    assert!(error.contains("TELOS.T1"), "{error}");
}

// ---------------------------------------------------------------------------
// 2. Unknown dependency
// ---------------------------------------------------------------------------

#[test]
fn unknown_dependency_is_refused() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.dependencies = dependencies(&["TELOS.MISSING"]);
    let registry = Registry::from_obligations(vec![obligation]);
    let error = registry.expect_err("an unknown dependency must be refused");
    assert!(error.contains("TELOS.MISSING"), "{error}");
    assert!(error.contains("not in the registry"), "{error}");
}

// ---------------------------------------------------------------------------
// 3. Dependency cycle
// ---------------------------------------------------------------------------

#[test]
fn dependency_cycle_is_refused() {
    let mut first = base("TELOS.T1", "OPEN");
    first.dependencies = dependencies(&["TELOS.T2"]);
    let mut second = base("TELOS.T2", "OPEN");
    second.dependencies = dependencies(&["TELOS.T1"]);
    let error = Registry::from_obligations(vec![first, second])
        .expect_err("a dependency cycle must be refused");
    assert!(error.contains("dependency cycle"), "{error}");

    let mut selfish = base("TELOS.T3", "OPEN");
    selfish.dependencies = dependencies(&["TELOS.T3"]);
    let error =
        Registry::from_obligations(vec![selfish]).expect_err("a self-dependency must be refused");
    assert!(error.contains("dependency cycle"), "{error}");
}

// ---------------------------------------------------------------------------
// 4. Supersession cycle
// ---------------------------------------------------------------------------

#[test]
fn supersession_cycle_is_refused() {
    let mut first = base("TELOS.T1", "SUPERSEDED");
    first.supersedes = Some("TELOS.T2".to_string());
    let mut second = base("TELOS.T2", "SUPERSEDED");
    second.supersedes = Some("TELOS.T1".to_string());
    let error = Registry::from_obligations(vec![first, second])
        .expect_err("a supersession cycle must be refused");
    assert!(error.contains("supersession cycle"), "{error}");

    let mut selfish = base("TELOS.T3", "SUPERSEDED");
    selfish.supersedes = Some("TELOS.T3".to_string());
    let error =
        Registry::from_obligations(vec![selfish]).expect_err("self-supersession must be refused");
    assert!(error.contains("supersession cycle"), "{error}");
}

// ---------------------------------------------------------------------------
// 5. SATISFIED without closure or evidence
// ---------------------------------------------------------------------------

#[test]
fn satisfied_without_closure_or_evidence_is_refused() {
    let error = Registry::from_obligations(vec![base("TELOS.T1", "SATISFIED")])
        .expect_err("SATISFIED without evidence must be refused");
    assert!(error.contains("SATISFIED"), "{error}");
}

// ---------------------------------------------------------------------------
// 6. SATISFIED with an unsatisfied dependency
// ---------------------------------------------------------------------------

#[test]
fn satisfied_with_unsatisfied_dependency_is_refused() {
    let mut obligation = satisfied("TELOS.T1");
    obligation.dependencies = dependencies(&["TELOS.T2"]);
    let error = Registry::from_obligations(vec![obligation, base("TELOS.T2", "OPEN")])
        .expect_err("SATISFIED with an open dependency must be refused");
    assert!(error.contains("TELOS.T2"), "{error}");
    assert!(error.contains("not SATISFIED or SUPERSEDED"), "{error}");
}

// ---------------------------------------------------------------------------
// 7. Closure with empty evidence
// ---------------------------------------------------------------------------

#[test]
fn closure_with_empty_evidence_is_refused() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.closure = Some(decision());
    let error = Registry::from_obligations(vec![obligation])
        .expect_err("a closure without evidence must be refused");
    assert!(error.contains("closure requires evidence"), "{error}");
}

// ---------------------------------------------------------------------------
// 8. Keyword immunity
// ---------------------------------------------------------------------------

#[test]
fn prose_keywords_cannot_confer_closure() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.title = "done fixed complete accepted".to_string();
    obligation.acceptance = "This work is done, fixed, complete and accepted.".to_string();
    obligation.verification_command = "done fixed complete accepted".to_string();
    obligation.defeaters = vec!["accepted".to_string()];

    let registry = Registry::from_obligations(vec![obligation]).expect("explicit OPEN is valid");
    let summary = registry.summary();

    assert_eq!(registry.get("TELOS.T1").unwrap().state, "OPEN");
    assert_eq!(summary.counts.get("OPEN"), Some(&1));
    assert_eq!(summary.counts.get("SATISFIED"), Some(&0));
    assert!(summary.actionable.contains(&"TELOS.T1".to_string()));
    assert!(summary.satisfied.is_empty());
}

// ---------------------------------------------------------------------------
// 9. Change sensitivity: a dependency change updates blocked_by
// ---------------------------------------------------------------------------

#[test]
fn blocked_by_tracks_dependency_state() {
    let mut dependent = base("TELOS.A", "OPEN");
    dependent.dependencies = dependencies(&["TELOS.B"]);
    let dependency = base("TELOS.B", "OPEN");

    let registry = Registry::from_obligations(vec![dependent.clone(), dependency])
        .expect("open dependency is a valid ledger");
    let summary = registry.summary();
    assert_eq!(
        summary.blocked_by.get("TELOS.A"),
        Some(&dependencies(&["TELOS.B"]))
    );

    let registry = Registry::from_obligations(vec![dependent, satisfied("TELOS.B")])
        .expect("satisfied dependency is a valid ledger");
    let summary = registry.summary();
    assert_eq!(summary.blocked_by.get("TELOS.A"), Some(&Vec::new()));
    assert_eq!(
        summary.satisfied,
        vec![Satisfied {
            id: "TELOS.B".to_string(),
            has_evidence: true,
        }]
    );
}

// ---------------------------------------------------------------------------
// 10. The real seed registry
// ---------------------------------------------------------------------------

#[test]
fn seed_registry_loads_and_telos_001_and_002_are_satisfied() {
    let path = repository_root().join("research/obligations.json");
    let registry = Registry::load(&path).expect("the seed registry validates");

    for number in 1..=42 {
        let id = format!("TELOS.{number:03}");
        assert!(registry.get(&id).is_some(), "seed registry is missing {id}");
    }

    let satisfied: Vec<&str> = registry
        .obligations()
        .iter()
        .filter(|obligation| obligation.state == "SATISFIED")
        .map(|obligation| obligation.id.as_str())
        .collect();
    assert_eq!(satisfied, vec!["TELOS.001", "TELOS.002"]);

    let root = registry.get("TELOS.001").unwrap();
    assert!(root.closure.is_some());
    assert!(!root.evidence.is_empty());
    assert_eq!(root.execution, "INACTIVE");
    assert!(root.dependencies.is_empty());

    let summary = registry.summary();
    assert_eq!(summary.satisfied.len(), 2);
    assert!(summary.satisfied[0].has_evidence);
    assert!(!summary.actionable.contains(&"TELOS.002".to_string()));
    assert!(summary.actionable.contains(&"TELOS.003".to_string()));
}

// ---------------------------------------------------------------------------
// Loader determinism
// ---------------------------------------------------------------------------

#[test]
fn loader_is_id_sorted() {
    let registry = Registry::from_obligations(vec![
        base("TELOS.C", "OPEN"),
        base("TELOS.A", "OPEN"),
        base("TELOS.B", "OPEN"),
    ])
    .expect("distinct ids are valid");
    let ids: Vec<&str> = registry
        .obligations()
        .iter()
        .map(|obligation| obligation.id.as_str())
        .collect();
    assert_eq!(ids, vec!["TELOS.A", "TELOS.B", "TELOS.C"]);
}

// ---------------------------------------------------------------------------
// 11. SATISFIED requires content-bound evidence (TELOS.008 rule 5b)
// ---------------------------------------------------------------------------

#[test]
fn satisfied_without_digest_bound_evidence_is_refused() {
    let mut obligation = base("TELOS.T1", "SATISFIED");
    obligation.evidence.push(unbound_receipt());
    obligation.closure = Some(decision());
    let error = Registry::from_obligations(vec![obligation])
        .expect_err("SATISFIED with only digest-less evidence must be refused");
    assert!(error.contains("TELOS.T1"), "{error}");
    assert!(error.contains("5b"), "{error}");
}

// ---------------------------------------------------------------------------
// 12. Continuing-validity checks bind closure to file bytes
// ---------------------------------------------------------------------------

#[test]
fn an_evidence_digest_with_correct_bytes_verifies_ok() {
    let dir = temp_dir("correct");
    let bytes = b"tekmerion evidence bytes";
    std::fs::write(dir.join("evidence.bin"), bytes).expect("write evidence");
    let digest = sha256::hex(bytes);

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");

    let report = verify_evidence(&registry, &dir);
    assert!(report.ok, "stale ids: {:?}", report.stale_ids);
    assert!(report.stale_ids.is_empty());
    assert_eq!(report.checks.len(), 1);
    assert_eq!(report.checks[0].status, EvidenceStatus::Ok);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn tampered_evidence_bytes_are_stale() {
    let dir = temp_dir("tampered");
    let file = dir.join("evidence.bin");
    std::fs::write(&file, b"original bytes").expect("write evidence");
    let digest = sha256::hex(b"original bytes");

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");

    std::fs::write(&file, b"tampered bytes").expect("retamper evidence");
    let report = verify_evidence(&registry, &dir);

    assert!(!report.ok, "tampered bytes must make the id stale");
    assert_eq!(report.stale_ids, vec!["TELOS.T1".to_string()]);
    match &report.checks[0].status {
        EvidenceStatus::DigestMismatch { expected, found } => {
            assert_eq!(expected, &digest);
            assert_eq!(found, &sha256::hex(b"tampered bytes"));
        }
        other => panic!("expected DigestMismatch, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_evidence_file_is_stale() {
    let dir = temp_dir("missing");
    let file = dir.join("evidence.bin");
    std::fs::write(&file, b"present bytes").expect("write evidence");
    let digest = sha256::hex(b"present bytes");

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");

    std::fs::remove_file(&file).expect("delete evidence");
    let report = verify_evidence(&registry, &dir);

    assert!(!report.ok, "a missing file must make the id stale");
    assert_eq!(report.stale_ids, vec!["TELOS.T1".to_string()]);
    assert_eq!(report.checks[0].status, EvidenceStatus::Missing);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unbound_evidence_is_reported_not_fatal() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.evidence.push(unbound_receipt());
    let registry =
        Registry::from_obligations(vec![obligation]).expect("OPEN may cite unbound evidence");

    let report = verify_evidence(&registry, &std::env::temp_dir());
    assert!(report.ok, "unbound evidence alone is not fatal");
    assert!(report.stale_ids.is_empty());
    assert_eq!(report.checks.len(), 1);
    assert_eq!(report.checks[0].status, EvidenceStatus::Unbound);
}

#[test]
fn seed_registry_verifies_ok() {
    let root = repository_root();
    let registry = Registry::load(&root.join("research/obligations.json"))
        .expect("the seed registry validates");
    let report = verify_evidence(&registry, &root);
    assert!(report.ok, "stale ids: {:?}", report.stale_ids);
    assert!(report.stale_ids.is_empty());
}

// ---------------------------------------------------------------------------
// TELOS.006: duplication is not dependency; equivalence does not close
// ---------------------------------------------------------------------------

#[test]
fn equivalence_does_not_confer_closure() {
    let mut subject = base("TELOS.A", "OPEN");
    subject.equivalent_obligations = dependencies(&["TELOS.B"]);
    let equivalent = satisfied("TELOS.B");

    let registry = Registry::from_obligations(vec![subject, equivalent])
        .expect("an equivalence to a satisfied id is a valid ledger");
    let summary = registry.summary();

    assert_eq!(registry.get("TELOS.A").unwrap().state, "OPEN");
    assert!(summary.actionable.contains(&"TELOS.A".to_string()));
    assert!(!summary.actionable.contains(&"TELOS.B".to_string()));
    assert_eq!(summary.blocked_by.get("TELOS.A"), Some(&Vec::new()));
    assert_eq!(
        summary.satisfied,
        vec![Satisfied {
            id: "TELOS.B".to_string(),
            has_evidence: true,
        }]
    );
    assert_eq!(summary.counts.get("OPEN"), Some(&1));
    assert_eq!(summary.counts.get("SATISFIED"), Some(&1));
}

#[test]
fn a_dependency_cannot_also_be_an_equivalent() {
    let mut obligation = base("TELOS.A", "OPEN");
    obligation.dependencies = dependencies(&["TELOS.B"]);
    obligation.equivalent_obligations = dependencies(&["TELOS.B"]);
    let dependency = base("TELOS.B", "OPEN");

    let error = Registry::from_obligations(vec![obligation, dependency])
        .expect_err("an id in both sets must be refused");
    assert!(error.contains("TELOS.006"), "{error}");
    assert!(error.contains("TELOS.B"), "{error}");

    let mut historical = base("TELOS.D", "OPEN");
    historical.equivalent_obligations = dependencies(&["XCII.2"]);
    Registry::from_obligations(vec![historical])
        .expect("a historical equivalent id may be absent from the registry");
}

// ---------------------------------------------------------------------------
// TELOS.037: blocker records
// ---------------------------------------------------------------------------

fn blocker_record(obligation: &str, status: &str, last_revalidated: &str) -> String {
    format!(
        "{{\"obligation\":\"{obligation}\",\"acceptance\":\"acceptance\",\"root_cause\":\"cause\",\"failing_command\":\"cmd\",\"exit_status\":null,\"environment\":\"env\",\"dependency\":\"dep\",\"resolution\":\"resolution\",\"verification_command\":\"verify\",\"required_evidence\":\"evidence\",\"workstream\":\"workstream\",\"last_revalidated\":\"{last_revalidated}\",\"status\":\"{status}\"}}"
    )
}

fn blockers_from_records(records: &[String]) -> Blockers {
    let body = format!("{{\"blockers\":[{}]}}", records.join(","));
    Blockers::from_bytes(body.as_bytes()).expect("blocker records parse")
}

fn empty_blockers() -> Blockers {
    Blockers::from_bytes(b"{\"blockers\":[]}").expect("an empty blocker list parses")
}

#[test]
fn blocker_on_unknown_obligation_is_refused() {
    let registry = Registry::from_obligations(vec![base("TELOS.A", "OPEN")])
        .expect("a single open obligation is valid");
    let blockers = blockers_from_records(&[blocker_record("TELOS.MISSING", "OPEN", "2026-12-01")]);

    let error = blockers
        .validate(&registry)
        .expect_err("a blocker on an unknown obligation must be refused");
    assert!(error.contains("TELOS.MISSING"), "{error}");
    assert!(error.contains("TELOS.037"), "{error}");
}

#[test]
fn open_blocker_on_satisfied_obligation_is_refused() {
    let registry = Registry::from_obligations(vec![satisfied("TELOS.A")])
        .expect("a satisfied obligation is valid");
    let blockers = blockers_from_records(&[blocker_record("TELOS.A", "OPEN", "2026-12-01")]);

    let error = blockers
        .validate(&registry)
        .expect_err("an open blocker on a satisfied obligation is contradictory");
    assert!(error.contains("TELOS.A"), "{error}");
    assert!(error.contains("SATISFIED"), "{error}");
    assert!(error.contains("stale"), "{error}");
}

#[test]
fn blocker_status_outside_enum_is_refused() {
    let registry = Registry::from_obligations(vec![base("TELOS.A", "OPEN")])
        .expect("a single open obligation is valid");

    let invalid_status = blockers_from_records(&[blocker_record("TELOS.A", "WEIRD", "2026-12-01")]);
    let error = invalid_status
        .validate(&registry)
        .expect_err("an unknown status must be refused");
    assert!(error.contains("WEIRD"), "{error}");
    assert!(error.contains("TELOS.037"), "{error}");

    let malformed_date = blockers_from_records(&[blocker_record("TELOS.A", "OPEN", "not-a-date")]);
    let error = malformed_date
        .validate(&registry)
        .expect_err("a malformed last_revalidated must be refused");
    assert!(error.contains("last_revalidated"), "{error}");
}

// ---------------------------------------------------------------------------
// TELOS.037: derived dashboard
// ---------------------------------------------------------------------------

#[test]
fn dashboard_critical_counts_transitive_dependents() {
    let mut middle = base("TELOS.B", "OPEN");
    middle.dependencies = dependencies(&["TELOS.A"]);
    let mut leaf = base("TELOS.C", "OPEN");
    leaf.dependencies = dependencies(&["TELOS.B"]);

    let registry = Registry::from_obligations(vec![base("TELOS.A", "OPEN"), middle, leaf])
        .expect("a linear chain is a valid ledger");
    let dashboard = registry.dashboard(&empty_blockers());

    assert_eq!(
        dashboard.critical,
        vec![
            Critical {
                id: "TELOS.A".to_string(),
                dependents: 2,
            },
            Critical {
                id: "TELOS.B".to_string(),
                dependents: 1,
            },
            Critical {
                id: "TELOS.C".to_string(),
                dependents: 0,
            },
        ]
    );
    assert_eq!(dashboard.actionable.len(), 3);
    assert_eq!(dashboard.blockers.get("OPEN"), Some(&0));
}

#[test]
fn dashboard_changes_when_a_state_changes() {
    let mut dependent = base("TELOS.A", "OPEN");
    dependent.dependencies = dependencies(&["TELOS.B"]);

    let open_registry =
        Registry::from_obligations(vec![dependent.clone(), base("TELOS.B", "OPEN")])
            .expect("an open dependency is valid");
    let closed_registry = Registry::from_obligations(vec![dependent, satisfied("TELOS.B")])
        .expect("a satisfied dependency is valid");

    let blockers = empty_blockers();
    let before = open_registry.dashboard(&blockers);
    let after = closed_registry.dashboard(&blockers);

    assert_ne!(before, after);
    assert!(before
        .critical
        .iter()
        .any(|entry| entry.id == "TELOS.B" && entry.dependents == 1));
    assert!(!after.critical.iter().any(|entry| entry.id == "TELOS.B"));
    assert_eq!(before.counts.get("OPEN"), Some(&2));
    assert_eq!(after.counts.get("OPEN"), Some(&1));
    assert_eq!(after.counts.get("SATISFIED"), Some(&1));
}

#[test]
fn seed_blockers_validate_against_registry() {
    let root = repository_root();
    let registry = Registry::load(&root.join("research/obligations.json"))
        .expect("the seed registry validates");
    let blockers =
        Blockers::load(&root.join("research/blockers.json")).expect("the seed blockers parse");
    blockers
        .validate(&registry)
        .expect("the seed blockers validate against the registry");

    assert!(blockers.list.len() >= 3);
    for id in ["TELOS.015", "TELOS.032", "TELOS.033"] {
        let entry = blockers
            .list
            .iter()
            .find(|blocker| blocker.obligation == id)
            .unwrap_or_else(|| panic!("the seed blockers are missing {id}"));
        assert_eq!(entry.status, "OPEN");
        assert_eq!(entry.last_revalidated, "2026-12-01");
    }
    assert_eq!(blockers.counts().get("OPEN"), Some(&3));

    for pair in blockers.list.windows(2) {
        let order = pair[0]
            .obligation
            .cmp(&pair[1].obligation)
            .then_with(|| pair[0].failing_command.cmp(&pair[1].failing_command));
        assert!(order.is_le(), "blockers must be deterministically ordered");
    }
}

// ---------------------------------------------------------------------------
// TELOS.037/.038: the single executable assurance gate
// ---------------------------------------------------------------------------

#[test]
fn gate_ok_on_clean_inputs() {
    let dir = temp_dir("gate-clean");
    let bytes = b"clean gate evidence";
    std::fs::write(dir.join("evidence.bin"), bytes).expect("write evidence");
    let digest = sha256::hex(bytes);

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");
    let report = assurance_gate(&registry, &empty_blockers(), &dir, None);

    assert!(report.ok, "violations: {:?}", report.violations);
    assert!(report.violations.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn gate_fails_on_tampered_evidence() {
    let dir = temp_dir("gate-tampered");
    let file = dir.join("evidence.bin");
    std::fs::write(&file, b"original gate bytes").expect("write evidence");
    let digest = sha256::hex(b"original gate bytes");

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");

    std::fs::write(&file, b"flipped gate bytes").expect("retamper evidence");
    let report = assurance_gate(&registry, &empty_blockers(), &dir, None);

    assert!(!report.ok, "tampered evidence must fail the gate");
    assert!(
        report
            .violations
            .iter()
            .any(|violation| violation.contains("stale evidence")),
        "violations: {:?}",
        report.violations
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn gate_fails_on_open_blocker_for_satisfied() {
    let dir = temp_dir("gate-blocker");
    let bytes = b"satisfied gate bytes";
    std::fs::write(dir.join("evidence.bin"), bytes).expect("write evidence");
    let digest = sha256::hex(bytes);

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.A", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");
    let blockers = blockers_from_records(&[blocker_record("TELOS.A", "OPEN", "2026-12-01")]);

    let report = assurance_gate(&registry, &blockers, &dir, None);

    assert!(!report.ok, "an OPEN blocker on SATISFIED must fail");
    assert!(
        report
            .violations
            .iter()
            .any(|violation| violation == "open blocker on satisfied obligation: TELOS.A"),
        "violations: {:?}",
        report.violations
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn gate_fails_on_disposition_completion_word() {
    let dir = temp_dir("gate-dispositions");
    let bytes = b"disposition gate bytes";
    std::fs::write(dir.join("evidence.bin"), bytes).expect("write evidence");
    let digest = sha256::hex(bytes);

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");
    let blockers = empty_blockers();

    let completed = br#"{"items":[{"id":"TELOS.T1","state":"SATISFIED"}]}"#;
    let report = assurance_gate(&registry, &blockers, &dir, Some(completed));
    assert!(!report.ok, "a completion word must fail the gate");
    assert!(
        report
            .violations
            .iter()
            .any(|violation| violation.contains("non-review state")),
        "violations: {:?}",
        report.violations
    );

    let pending = br#"{"items":[{"id":"TELOS.T1","state":"AWAITING_REVIEW"}]}"#;
    let clean = assurance_gate(&registry, &blockers, &dir, Some(pending));
    assert!(
        clean.ok,
        "an all-AWAITING_REVIEW ledger must not violate: {:?}",
        clean.violations
    );
    std::fs::remove_dir_all(&dir).ok();
}

// ---------------------------------------------------------------------------
// TELOS.008 / TELOS.005: a SATISFIED closure must not betray unfinished work
// ---------------------------------------------------------------------------

#[test]
fn satisfied_closure_without_revision_is_refused() {
    let mut obligation = satisfied("TELOS.T1");
    let mut closure = obligation.closure.take().expect("closure present");
    closure.revision = String::new();
    obligation.closure = Some(closure);

    let error = Registry::from_obligations(vec![obligation])
        .expect_err("a SATISFIED closure without a revision must be refused");
    assert!(error.contains("TELOS.T1"), "{error}");
    assert!(error.contains("revision"), "{error}");
    assert!(error.contains("TELOS.008 closure"), "{error}");
}

#[test]
fn satisfied_closure_future_tense_is_refused() {
    let mut obligation = satisfied("TELOS.T1");
    let mut closure = obligation.closure.take().expect("closure present");
    closure.justification = "will be completed next".to_string();
    obligation.closure = Some(closure);

    let error = Registry::from_obligations(vec![obligation])
        .expect_err("a future-tense closure must be refused");
    assert!(error.contains("TELOS.T1"), "{error}");
    assert!(error.contains("unfinished-closure"), "{error}");
    assert!(error.contains("will "), "{error}");
}

#[test]
fn satisfied_closure_partial_word_is_refused() {
    let mut obligation = satisfied("TELOS.T1");
    let mut closure = obligation.closure.take().expect("closure present");
    closure.justification = "partial: gates remain".to_string();
    obligation.closure = Some(closure);

    let error = Registry::from_obligations(vec![obligation])
        .expect_err("a partial closure must be refused");
    assert!(error.contains("TELOS.T1"), "{error}");
    assert!(error.contains("unfinished-closure"), "{error}");
    assert!(error.contains("partial"), "{error}");
}

#[test]
fn satisfied_closure_with_clean_justification_is_accepted() {
    let dir = temp_dir("clean-closure");
    let bytes = b"closed work evidence";
    std::fs::write(dir.join("evidence.bin"), bytes).expect("write evidence");
    let digest = sha256::hex(bytes);

    let mut obligation = bound_satisfied("TELOS.T1", "evidence.bin", &digest);
    let mut closure = obligation.closure.take().expect("closure present");
    closure.justification = "all gates verified and hashed".to_string();
    obligation.closure = Some(closure);

    let registry = Registry::from_obligations(vec![obligation]).expect("a clean closure is valid");
    assert_eq!(registry.get("TELOS.T1").unwrap().state, "SATISFIED");
    let report = verify_evidence(&registry, &dir);
    assert!(report.ok, "stale ids: {:?}", report.stale_ids);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn gate_also_flags_unfinished_justification() {
    // `Registry` exposes no constructor that admits a SATISFIED closure whose
    // justification carries an unfinished-work marker: `from_obligations`,
    // `from_bytes` and `load` all run the new load-time rule, and the `Registry`
    // fields are private. The gate composes the check through its public helper,
    // so the helper is exercised directly here. The `--check` CLI path that
    // calls `assurance_gate` is compiled and run by the acceptance commands.
    let id = "TELOS.T1";
    assert_eq!(
        unfinished_justification(id, "will be completed next"),
        Some("unfinished closure justification: TELOS.T1".to_string())
    );
    assert_eq!(
        unfinished_justification(id, "partial: gates remain"),
        Some("unfinished closure justification: TELOS.T1".to_string())
    );
    assert_eq!(
        unfinished_justification(id, "NOT YET verified"),
        Some("unfinished closure justification: TELOS.T1".to_string())
    );
    assert_eq!(unfinished_justification(id, "verified and hashed"), None);
}

#[test]
fn gate_is_deterministic() {
    let dir = temp_dir("gate-deterministic");
    let file = dir.join("evidence.bin");
    std::fs::write(&file, b"deterministic bytes").expect("write evidence");
    let digest = sha256::hex(b"deterministic bytes");

    let registry =
        Registry::from_obligations(vec![bound_satisfied("TELOS.T1", "evidence.bin", &digest)])
            .expect("a digest-bound SATISFIED is valid");
    std::fs::write(&file, b"changed bytes").expect("retamper evidence");

    let dispositions = br#"{"items":[{"id":"TELOS.T1","state":"DONE"}]}"#;
    let first = assurance_gate(&registry, &empty_blockers(), &dir, Some(dispositions));
    let second = assurance_gate(&registry, &empty_blockers(), &dir, Some(dispositions));

    assert!(!first.violations.is_empty(), "the fixture must violate");
    assert_eq!(first, second);
    std::fs::remove_dir_all(&dir).ok();
}

// ---------------------------------------------------------------------------
// TELOS.008 immutable-revision: a SATISFIED citation must name an immutable
// identity, never a mutable ref such as `staging`.
// ---------------------------------------------------------------------------

#[test]
fn satisfied_evidence_revision_must_be_immutable() {
    let mut obligation = satisfied("TELOS.T1");
    obligation.evidence[0].revision = "staging".to_string();

    let error = Registry::from_obligations(vec![obligation])
        .expect_err("a mutable evidence revision must be refused");
    assert!(error.contains("TELOS.T1"), "{error}");
    assert!(error.contains("immutable-revision"), "{error}");
}

#[test]
fn satisfied_evidence_revision_commit_sha_is_accepted() {
    let mut obligation = satisfied("TELOS.T1");
    obligation.evidence[0].revision = "0123456789abcdef0123456789abcdef01234567".to_string();

    let registry = Registry::from_obligations(vec![obligation])
        .expect("a 40-hex commit revision is an immutable identity");
    assert_eq!(registry.get("TELOS.T1").unwrap().state, "SATISFIED");
}

// ---------------------------------------------------------------------------
// TELOS.008 supersession: no false-closure through a dangling or undischarged
// supersession chain.
// ---------------------------------------------------------------------------

#[test]
fn dangling_supersession_is_refused() {
    let error = Registry::from_obligations(vec![base("TELOS.S", "SUPERSEDED")])
        .expect_err("a SUPERSEDED obligation with no superseder must be refused");
    assert!(error.contains("TELOS.S"), "{error}");
    assert!(error.contains("supersession"), "{error}");
}

#[test]
fn superseded_dependency_requires_satisfied_superseder() {
    // A depends on B; B is SUPERSEDED by C.
    let mut dependent = satisfied("TELOS.A");
    dependent.dependencies = dependencies(&["TELOS.B"]);
    let superseded = base("TELOS.B", "SUPERSEDED");
    let mut open_superseder = base("TELOS.C", "OPEN");
    open_superseder.supersedes = Some("TELOS.B".to_string());

    // An OPEN superseder does not discharge B, so A cannot be SATISFIED.
    let error = Registry::from_obligations(vec![
        dependent.clone(),
        superseded.clone(),
        open_superseder.clone(),
    ])
    .expect_err("an open superseder cannot discharge a superseded dependency");
    assert!(error.contains("TELOS.B"), "{error}");
    assert!(error.contains("rule 5"), "{error}");

    // blocked_by reflects the same discharge rule for an OPEN observer.
    let mut observer = base("TELOS.O", "OPEN");
    observer.dependencies = dependencies(&["TELOS.B"]);
    let observed_open =
        Registry::from_obligations(vec![observer.clone(), superseded.clone(), open_superseder])
            .expect("an open superseder is a valid ledger");
    assert_eq!(
        observed_open.summary().blocked_by.get("TELOS.O"),
        Some(&dependencies(&["TELOS.B"]))
    );

    // A satisfied superseder discharges B: A may now be SATISFIED.
    let mut satisfied_superseder = satisfied("TELOS.C");
    satisfied_superseder.supersedes = Some("TELOS.B".to_string());

    let registry = Registry::from_obligations(vec![
        dependent,
        superseded.clone(),
        satisfied_superseder.clone(),
    ])
    .expect("a satisfied superseder discharges the superseded dependency");
    assert_eq!(registry.get("TELOS.A").unwrap().state, "SATISFIED");

    let observed_satisfied =
        Registry::from_obligations(vec![observer, superseded, satisfied_superseder])
            .expect("a satisfied superseder is a valid ledger");
    assert_eq!(
        observed_satisfied.summary().blocked_by.get("TELOS.O"),
        Some(&Vec::new())
    );
}

// ---------------------------------------------------------------------------
// STALE and REGRESSED demand action and must be listed as actionable.
// ---------------------------------------------------------------------------

#[test]
fn stale_and_regressed_are_actionable() {
    let registry = Registry::from_obligations(vec![
        base("TELOS.STALE", "STALE"),
        base("TELOS.REGRESSED", "REGRESSED"),
    ])
    .expect("STALE and REGRESSED are valid states");

    let summary = registry.summary();
    assert!(summary.actionable.contains(&"TELOS.STALE".to_string()));
    assert!(summary.actionable.contains(&"TELOS.REGRESSED".to_string()));
    assert_eq!(summary.actionable.len(), 2);

    let dashboard = registry.dashboard(&empty_blockers());
    assert!(dashboard.actionable.contains(&"TELOS.STALE".to_string()));
    assert!(dashboard
        .actionable
        .contains(&"TELOS.REGRESSED".to_string()));
}

// ---------------------------------------------------------------------------
// The backlog fold: one truth system. AWAITING_REVIEW is actionable, never
// completion, and the historical inventory is its input rather than a rival
// store (TELOS.003/.040).
// ---------------------------------------------------------------------------

#[test]
fn awaiting_review_is_actionable_but_never_satisfied() {
    let obligation = base("TELOS.AWAIT", "AWAITING_REVIEW");
    let registry = Registry::from_obligations(vec![obligation]).expect("AWAITING_REVIEW is valid");

    let summary = registry.summary();
    assert!(
        summary.actionable.iter().any(|id| id == "TELOS.AWAIT"),
        "an item awaiting review demands action"
    );
    assert!(
        summary.satisfied.is_empty(),
        "awaiting review is not completion"
    );
    assert_eq!(summary.counts.get("AWAITING_REVIEW"), Some(&1));
    assert!(
        !summary.blocked_by.contains_key("TELOS.AWAIT"),
        "awaiting review has no dependency blocker"
    );

    let dashboard = registry.dashboard(&empty_blockers());
    assert!(dashboard.actionable.iter().any(|id| id == "TELOS.AWAIT"));
}

#[test]
fn import_selects_only_partial_blocked_and_contradiction() {
    let inventory = br#"{
        "total": 5,
        "counts": {},
        "contradictions": 1,
        "items": [
            {"id":"P.1","line":10,"marker":"~","kind":"PARTIAL","text":"a partial item","disposition":"PARTIAL","contradiction":false},
            {"id":"B.1","line":20,"marker":"!","kind":"BLOCKED","text":"a blocked item","disposition":"BLOCKED","contradiction":false},
            {"id":"T.1","line":30,"marker":"x","kind":"TICKED","text":"a partly ticked item","disposition":"TICKED_UNVERIFIED","contradiction":true},
            {"id":"T.2","line":40,"marker":"x","kind":"TICKED","text":"a plain ticked item","disposition":"TICKED_UNVERIFIED","contradiction":false},
            {"id":"O.1","line":50,"marker":" ","kind":"OPEN","text":"an open item","disposition":"OPEN","contradiction":false}
        ]
    }"#;

    let empty = Registry::from_obligations(Vec::new()).expect("an empty registry is valid");
    let report = import_inventory(&empty, inventory).expect("import selects backlog items");

    assert_eq!(report.added, 3, "PARTIAL + BLOCKED + contradicting TICKED");
    assert_eq!(report.registry.len(), 3);

    let ids: Vec<&str> = report
        .registry
        .obligations()
        .iter()
        .map(|obligation| obligation.id.as_str())
        .collect();
    assert!(ids.contains(&"P.1"));
    assert!(ids.contains(&"B.1"));
    assert!(ids.contains(&"T.1"));
    assert!(!ids.contains(&"T.2"), "a plain tick is not backlog");
    assert!(!ids.contains(&"O.1"), "an open item is already visible");

    for obligation in report.registry.obligations() {
        assert_eq!(obligation.state, "AWAITING_REVIEW");
        assert_eq!(obligation.execution, "QUEUED");
        let expected_line = match obligation.id.as_str() {
            "P.1" => 10,
            "B.1" => 20,
            _ => 30,
        };
        assert_eq!(obligation.origin, format!("TODO.md#L{expected_line}"));
        assert!(!obligation.acceptance.is_empty());
    }
}

#[test]
fn import_refuses_duplicate_id() {
    let existing = base("DUP.1", "OPEN");
    let registry = Registry::from_obligations(vec![existing]).expect("valid registry");
    let inventory = br#"{"items":[{"id":"DUP.1","line":5,"marker":"~","kind":"PARTIAL","text":"duplicate","disposition":"PARTIAL","contradiction":false}]}"#;

    let error = import_inventory(&registry, inventory).expect_err("a duplicate id is refused");
    assert!(
        error.contains("DUP.1"),
        "the refusal must name the offending id: {error}"
    );
}

#[test]
fn import_is_idempotent() {
    let dir = temp_dir("import-idempotent");
    let registry_path = dir.join("obligations.json");
    let inventory = br#"{"items":[
        {"id":"P.1","line":10,"marker":"~","kind":"PARTIAL","text":"partial","disposition":"PARTIAL","contradiction":false},
        {"id":"B.1","line":20,"marker":"!","kind":"BLOCKED","text":"blocked","disposition":"BLOCKED","contradiction":false}
    ]}"#;

    let empty = Registry::from_obligations(Vec::new()).expect("empty registry");
    let first = import_inventory(&empty, inventory).expect("first import");
    assert_eq!(first.added, 2);

    std::fs::write(&registry_path, encode(&first.registry.to_json()))
        .expect("write merged registry");
    let reloaded = Registry::load(&registry_path).expect("merged registry reloads");
    let second = import_inventory(&reloaded, inventory).expect("second import");

    assert_eq!(second.added, 0, "a repeated import adds nothing");
    assert_eq!(second.registry.len(), 2);
}

#[test]
fn merged_seed_has_the_full_backlog() {
    let path = repository_root().join("research/obligations.json");
    let registry = Registry::load(&path).expect("the merged registry validates");

    assert_eq!(
        registry.len(),
        232,
        "43 TELOS obligations plus 189 backlog items"
    );

    let awaiting = registry
        .obligations()
        .iter()
        .filter(|obligation| obligation.state == "AWAITING_REVIEW")
        .count();
    assert_eq!(awaiting, 189);

    let summary = registry.summary();
    assert_eq!(summary.counts.get("AWAITING_REVIEW"), Some(&189));
    assert_eq!(summary.counts.get("SATISFIED"), Some(&2));

    let satisfied: Vec<&str> = summary
        .satisfied
        .iter()
        .map(|record| record.id.as_str())
        .collect();
    assert_eq!(satisfied, vec!["TELOS.001", "TELOS.002"]);
    assert_eq!(summary.actionable.len(), 230);
}

// ---------------------------------------------------------------------------
// Acceptance runner (TELOS.008 / TELOS.036)
// ---------------------------------------------------------------------------

#[test]
fn acceptance_runs_true_and_is_ok() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.verification_command = "true".to_string();

    let report = run_acceptance(&obligation, 30).expect("true runs");
    assert!(report.ok, "a clean exit must be ok");
    assert_eq!(report.exit_code, Some(0));
    assert!(!report.timed_out);
    assert_eq!(report.id, "TELOS.T1");
    assert_eq!(report.output_sha256.len(), 64);
    assert!(
        report
            .output_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
        "sha256 must be 64 lowercase hex characters: {}",
        report.output_sha256
    );
}

#[test]
fn acceptance_reports_nonzero_exit() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.verification_command = "false".to_string();

    let report = run_acceptance(&obligation, 30).expect("false runs");
    assert!(!report.ok, "a non-zero exit must not be ok");
    assert_eq!(report.exit_code, Some(1));
    assert!(!report.timed_out);
}

#[test]
fn acceptance_times_out() {
    let mut obligation = base("TELOS.T1", "OPEN");
    obligation.verification_command = "sleep 5".to_string();

    let report = run_acceptance(&obligation, 1).expect("sleep runs");
    assert!(report.timed_out, "a timeout must be reported");
    assert!(!report.ok, "a timeout must not be ok");
    assert_eq!(report.exit_code, Some(124));
}

#[test]
fn acceptance_refuses_empty_command() {
    let obligation = base("TELOS.T1", "OPEN");

    let error = run_acceptance(&obligation, 30).expect_err("an empty command is refused");
    assert!(error.contains("no verification_command"), "{error}");
}

#[test]
fn seed_satisfied_obligations_have_verification_commands() {
    let path = repository_root().join("research/obligations.json");
    let registry = Registry::load(&path).expect("the seed registry validates");

    for id in ["TELOS.001", "TELOS.002"] {
        let obligation = registry.get(id).expect("seed registry has the obligation");
        assert!(
            !obligation.verification_command.trim().is_empty(),
            "{id} must record a non-empty verification_command"
        );
    }
}

// ---------------------------------------------------------------------------
// Canonical acceptance receipts (TELOS.008 / TELOS.036)
// ---------------------------------------------------------------------------

fn acceptance_report(command: &str, exit_code: Option<i32>, timed_out: bool) -> AcceptanceReport {
    AcceptanceReport {
        id: "TELOS.RECEIPT".to_string(),
        command: command.to_string(),
        exit_code,
        timed_out,
        output_sha256: "0".repeat(64),
        ok: !timed_out && exit_code == Some(0),
    }
}

#[test]
fn receipt_json_has_only_the_fact_keys() {
    let report = acceptance_report("true", Some(0), false);
    let json = acceptance_receipt_json(&report, "abc");
    let object = json.as_obj().expect("a receipt is a JSON object");

    let keys: Vec<&str> = object.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        vec!["command", "exit_code", "id", "revision", "timed_out"],
        "the receipt must carry exactly the five fact keys"
    );
    assert!(
        matches!(object.get("exit_code"), Some(Json::Num(_))),
        "a known exit code must be a JSON number"
    );
    for key in object.keys() {
        assert!(!key.contains("output"), "no output key may appear: {key}");
        if key.contains("time") {
            assert_eq!(key, "timed_out", "only timed_out may mention time: {key}");
        }
    }
}

#[test]
fn receipt_binds_to_a_real_file_digest() {
    let dir = temp_dir("receipt-bind");
    let path = dir.join("receipt.json");
    let report = acceptance_report("true", Some(0), false);

    let digest = write_acceptance_receipt(&path, &report, "abc").expect("receipt written");
    let bytes = std::fs::read(&path).expect("receipt readable");
    assert_eq!(
        digest,
        sha256::hex(&bytes),
        "digest covers the exact file bytes"
    );

    let parsed = parse(&bytes).expect("receipt parses back");
    assert_eq!(
        parsed.get("revision").and_then(Json::as_str),
        Some("abc"),
        "the receipt must record the supplied revision"
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn receipt_is_deterministic() {
    let dir = temp_dir("receipt-deterministic");
    let first = dir.join("a.json");
    let second = dir.join("b.json");
    let report = acceptance_report("true", Some(0), false);

    let first_digest = write_acceptance_receipt(&first, &report, "rev-1").expect("first written");
    let second_digest =
        write_acceptance_receipt(&second, &report, "rev-1").expect("second written");

    let first_bytes = std::fs::read(&first).expect("first readable");
    let second_bytes = std::fs::read(&second).expect("second readable");
    assert_eq!(
        first_bytes, second_bytes,
        "equal facts must serialise identically"
    );
    assert_eq!(first_digest, second_digest, "equal bytes must hash equally");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn receipt_timeout_is_recorded() {
    let dir = temp_dir("receipt-timeout");
    let path = dir.join("receipt.json");
    let report = acceptance_report("sleep 5", Some(124), true);

    write_acceptance_receipt(&path, &report, "rev").expect("receipt written");
    let parsed = parse(&std::fs::read(&path).expect("receipt readable")).expect("parses");

    assert_eq!(parsed.get("timed_out"), Some(&Json::Bool(true)));
    match parsed.get("exit_code") {
        Some(Json::Num(code)) => assert_eq!(*code, 124.0),
        other => panic!("expected a numeric exit_code, got {other:?}"),
    }

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn receipt_null_exit_code_when_unknown() {
    let dir = temp_dir("receipt-null-exit");
    let path = dir.join("receipt.json");
    let report = acceptance_report("some-command", None, false);

    write_acceptance_receipt(&path, &report, "rev").expect("receipt written");
    let parsed = parse(&std::fs::read(&path).expect("receipt readable")).expect("parses");

    assert_eq!(
        parsed.get("exit_code"),
        Some(&Json::Null),
        "an unknown exit code must serialise as null"
    );

    std::fs::remove_dir_all(&dir).ok();
}

// ---------------------------------------------------------------------------
// P0-A: a cycle formed by combining dependency and supersession edges
// ---------------------------------------------------------------------------

#[test]
fn mixed_dependency_supersession_cycle_is_refused() {
    // A depends on B; C supersedes B; C depends on A. The dependency-only graph
    // (A -> B, C -> A) and the supersession-only graph (C -> B) are each acyclic,
    // but the union A -> B -> C -> A is a cycle.
    let mut a = base("TELOS.A", "OPEN");
    a.dependencies = dependencies(&["TELOS.B"]);

    let b = base("TELOS.B", "SUPERSEDED");

    let mut c = base("TELOS.C", "OPEN");
    c.supersedes = Some("TELOS.B".to_string());
    c.dependencies = dependencies(&["TELOS.A"]);

    let error = Registry::from_obligations(vec![a, b, c])
        .expect_err("a mixed dependency/supersession cycle must be refused");
    assert!(error.contains("mixed-cycle"), "{error}");
}

// ---------------------------------------------------------------------------
// P0-B: every evidence entry of a SATISFIED obligation must be bound
// ---------------------------------------------------------------------------

#[test]
fn satisfied_with_an_unbound_evidence_entry_is_refused() {
    let dir = temp_dir("unbound-entry");
    let bytes = b"bound evidence bytes";
    std::fs::write(dir.join("bound.bin"), bytes).expect("write bound evidence");
    let digest = sha256::hex(bytes);

    // One genuinely bound entry (digest matches a real temp file) plus one
    // unbound entry: the only defect is the unbound one.
    let mut obligation = base("TELOS.T1", "SATISFIED");
    obligation
        .evidence
        .push(bound_receipt("bound.bin", &digest));
    obligation.evidence.push(unbound_receipt());
    obligation.closure = Some(decision());

    let error = Registry::from_obligations(vec![obligation])
        .expect_err("an unbound evidence entry on a SATISFIED obligation must be refused");
    assert!(error.contains("TELOS.T1"), "{error}");
    assert!(error.contains("unbound-evidence"), "{error}");
    assert!(error.contains("research/receipts/test.md"), "{error}");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn satisfied_with_all_evidence_bound_is_accepted() {
    let dir = temp_dir("all-bound");
    let first = b"first bound bytes";
    let second = b"second bound bytes";
    std::fs::write(dir.join("first.bin"), first).expect("write first evidence");
    std::fs::write(dir.join("second.bin"), second).expect("write second evidence");

    let mut obligation = base("TELOS.T1", "SATISFIED");
    obligation
        .evidence
        .push(bound_receipt("first.bin", &sha256::hex(first)));
    obligation
        .evidence
        .push(bound_receipt("second.bin", &sha256::hex(second)));
    obligation.closure = Some(decision());

    let registry = Registry::from_obligations(vec![obligation])
        .expect("a SATISFIED obligation with every entry bound is valid");

    let report = verify_evidence(&registry, &dir);
    assert!(report.ok, "stale ids: {:?}", report.stale_ids);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn seed_satisfied_evidence_is_fully_bound() {
    let root = repository_root();
    let registry = Registry::load(&root.join("research/obligations.json"))
        .expect("the seed registry validates");

    for id in ["TELOS.001", "TELOS.002"] {
        let obligation = registry.get(id).expect("seed obligation is present");
        assert!(!obligation.evidence.is_empty(), "{id} must cite evidence");
        for entry in &obligation.evidence {
            assert!(
                entry.digest.is_some(),
                "{id} evidence {:?} must be digest-bound",
                entry.path
            );
        }
    }
}

// ---------------------------------------------------------------------------
// P1: strict gate inputs are tested directly through the pure helper; the CLI
// formats its violations as `CHECK_FAIL missing <input>: <path>`.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// P1: the seed registry declares a real TELOS dependency graph.
// ---------------------------------------------------------------------------

#[test]
fn seed_registry_is_acyclic_and_loads() {
    let path = repository_root().join("research/obligations.json");
    Registry::load(&path).expect("the seed registry loads and its dependency graph is acyclic");
}

#[test]
fn declared_dependency_edges_are_present() {
    let registry = Registry::load(&repository_root().join("research/obligations.json"))
        .expect("the seed registry validates");
    let deps = |id: &str| {
        registry
            .get(id)
            .unwrap_or_else(|| panic!("{id} is present"))
            .dependencies
            .clone()
    };

    assert_eq!(deps("TELOS.033"), dependencies(&["TELOS.019", "TELOS.032"]));
    assert_eq!(deps("TELOS.032"), dependencies(&["TELOS.019"]));
    assert!(
        deps("TELOS.017").contains(&"TELOS.014".to_string()),
        "TELOS.017 depends on TELOS.014"
    );
}

#[test]
fn dashboard_critical_path_is_non_trivial() {
    let root = repository_root();
    let registry = Registry::load(&root.join("research/obligations.json"))
        .expect("the seed registry validates");
    let blockers =
        Blockers::load(&root.join("research/blockers.json")).expect("the seed blockers parse");
    blockers
        .validate(&registry)
        .expect("the seed blockers bind to the registry");

    let dashboard = registry.dashboard(&blockers);
    let dependents = |id: &str| {
        dashboard
            .critical
            .iter()
            .find(|entry| entry.id == id)
            .unwrap_or_else(|| panic!("{id} is ranked as a critical prerequisite"))
            .dependents
    };

    assert!(
        dependents("TELOS.019") >= 3,
        "TELOS.019 must have at least 3 transitive dependents, found {}",
        dependents("TELOS.019")
    );
    assert!(
        dependents("TELOS.033") >= 2,
        "TELOS.033 must have at least 2 transitive dependents, found {}",
        dependents("TELOS.033")
    );
}

#[test]
fn blocked_by_reflects_open_prerequisites() {
    let registry = Registry::load(&repository_root().join("research/obligations.json"))
        .expect("the seed registry validates");
    let summary = registry.summary();
    let blocked: &Vec<String> = summary
        .blocked_by
        .get("TELOS.033")
        .expect("TELOS.033 is open and tracked as blocked");

    assert_eq!(blocked, &dependencies(&["TELOS.019", "TELOS.032"]));
}

#[test]
fn strict_check_requires_blockers_and_dispositions() {
    let missing = strict_gate_inputs(None, None);
    assert!(
        missing
            .iter()
            .any(|violation| violation.contains("blockers")),
        "absent blockers must yield a violation: {missing:?}"
    );
    assert!(
        missing
            .iter()
            .any(|violation| violation.contains("dispositions")),
        "absent dispositions must yield a violation: {missing:?}"
    );

    let blockers = Blockers { list: Vec::new() };
    let present = strict_gate_inputs(Some(&blockers), Some(b"{}"));
    assert!(
        present.is_empty(),
        "present inputs must yield no violation: {present:?}"
    );
}

#[test]
fn import_uses_the_full_criterion_not_the_first_line() {
    let inventory = br#"{"items":[
      {"id":"F.1","line":7,"marker":"~","kind":"PARTIAL",
       "text":"**F.1. title.** Model",
       "detail":"**F.1. title.** Model\n  the full spec: clauses, polarity, order\n  Acceptance: machine-checked correspondence; validator soundness.",
       "disposition":"PARTIAL","contradiction":false}]}"#;
    let empty = Registry::from_obligations(Vec::new()).expect("empty registry");
    let report = import_inventory(&empty, inventory).expect("import");
    let obligation = report.registry.get("F.1").expect("F.1 imported");
    assert!(
        obligation.acceptance.contains("Acceptance:"),
        "the full criterion (not just the first line) is imported: {:?}",
        obligation.acceptance
    );
    assert!(obligation.acceptance.contains("validator soundness"));
    assert!(obligation.acceptance.starts_with("**F.1. title.** Model"));
    let digest = obligation
        .acceptance_digest
        .as_deref()
        .expect("the criterion is content-bound");
    assert_eq!(digest.len(), 64);
}

#[test]
fn import_refines_a_richer_capture_in_place() {
    let mut existing = base("R.1", "AWAITING_REVIEW");
    existing.acceptance = "**R.1. title.** first".to_string();
    let registry = Registry::from_obligations(vec![existing]).expect("valid registry");
    let inventory = br#"{"items":[
      {"id":"R.1","line":9,"marker":"~","kind":"PARTIAL",
       "text":"**R.1. title.** first",
       "detail":"**R.1. title.** first\n  more detail, Acceptance: X.",
       "disposition":"PARTIAL","contradiction":false}]}"#;
    let report = import_inventory(&registry, inventory).expect("richer capture refines in place");
    assert_eq!(report.added, 0, "no new obligation");
    assert_eq!(
        report.updated, 1,
        "the richer capture refines the stored one"
    );
    let obligation = report.registry.get("R.1").expect("R.1 present");
    assert!(obligation.acceptance.contains("Acceptance: X."));
    assert!(obligation.acceptance_digest.is_some());
}

#[test]
fn import_refuses_a_conflicting_criterion() {
    let mut existing = base("C.1", "AWAITING_REVIEW");
    existing.acceptance = "original unrelated criterion".to_string();
    let registry = Registry::from_obligations(vec![existing]).expect("valid registry");
    let inventory = br#"{"items":[
      {"id":"C.1","line":9,"marker":"~","kind":"PARTIAL",
       "text":"a completely different requirement",
       "detail":"a completely different requirement",
       "disposition":"PARTIAL","contradiction":false}]}"#;
    let error = import_inventory(&registry, inventory)
        .expect_err("a changed criterion that is not an extension is refused");
    assert!(error.contains("C.1"), "the refusal names the id: {error}");
}

#[test]
fn seed_registry_criteria_are_not_truncated() {
    let registry = Registry::load(&repository_root().join("research/obligations.json"))
        .expect("the seed registry validates");
    let ale = registry.get("ALE.01").expect("ALE.01 is present");
    assert!(
        ale.acceptance.len() > 200,
        "ALE.01 criterion is the full block, not a truncated first line (len={})",
        ale.acceptance.len()
    );
    assert!(ale.acceptance.contains("numbering bijection"));
    assert!(ale.acceptance.contains("Acceptance:"));
    assert_eq!(ale.state, "AWAITING_REVIEW");
    assert!(
        ale.acceptance_digest.as_deref().map(str::len) == Some(64),
        "the imported criterion is content-bound by a 64-hex digest"
    );
}
