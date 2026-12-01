//! TELOS.008 controls: the obligation registry refuses invalid ledgers, derives
//! closure from evidence, and is immune to prose keywords.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::obligations::{
    verify_evidence, Closure, Evidence, EvidenceStatus, Obligation, Registry, Satisfied,
};
use tekmerion::tools::sha256;

fn base(id: &str, state: &str) -> Obligation {
    Obligation {
        id: id.to_string(),
        title: format!("obligation {id}"),
        origin: "tests/obligations.rs".to_string(),
        acceptance: "test acceptance criterion".to_string(),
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
        revision: "staging".to_string(),
        digest: Some(digest.to_string()),
    }
}

fn unbound_receipt() -> Evidence {
    Evidence {
        kind: "receipt".to_string(),
        path: "research/receipts/test.md".to_string(),
        detail: "test receipt".to_string(),
        revision: "staging".to_string(),
        digest: None,
    }
}

fn decision() -> Closure {
    Closure {
        decision: "evidence-satisfied".to_string(),
        justification: "test justification".to_string(),
        revision: "staging".to_string(),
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
