//! Ported `tests/test_mathematical_transaction.py` (T11.131.8e).
//!
//! Exercises the native `mathematical_transaction` library over bounded
//! in-memory DAGs and the committed T11.126.6 report; the OCaml-source check
//! reads `tools/bridge_fwd_mont.ml`. No Python runtime, no network, no HOL or
//! protected proof path is opened.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use tekmerion::tools::failure_store;
use tekmerion::tools::json::Json;
use tekmerion::tools::mathematical_transaction as mt;
use tekmerion::tools::measurement_util::PValue;

use crate::support::*;

macro_rules! assert_tx_err {
    ($expr:expr, $kind:expr) => {
        match $expr {
            Err(error) => assert_eq!(error.kind, $kind),
            Ok(_) => panic!("expected error kind {:?}", $kind),
        }
    };
}

fn valid_verifier(
    engine: &mt::TransactionEngine,
) -> impl FnOnce(&Rc<mt::MathNode>) -> mt::VerifierOutcome {
    let fingerprint = engine.fingerprint();
    move |node| {
        let proof_digest = mt::sha256_text(&format!("proof:{}", node.id));
        let witness = mt::VerificationWitness::new("test-kernel-check", &proof_digest, &fingerprint)
            .expect("valid witness");
        mt::VerifierOutcome::Witness(witness)
    }
}

fn engine() -> mt::TransactionEngine {
    mt::TransactionEngine::new(
        "test-kernel",
        mt::DEFAULT_LEDGER_RECORDS,
        mt::DEFAULT_CACHE_ENTRIES,
        mt::DEFAULT_CACHE_BYTES,
    )
    .expect("engine")
}

fn p_bool(value: &PValue, key: &str) -> bool {
    value
        .get_bool(key)
        .unwrap_or_else(|| panic!("PValue {key} is not a bool"))
}

fn p_i64(value: &PValue, key: &str) -> i64 {
    value
        .get_i64(key)
        .unwrap_or_else(|| panic!("PValue {key} is not an integer"))
}

fn p_str<'a>(value: &'a PValue, key: &str) -> &'a str {
    value
        .get_str(key)
        .unwrap_or_else(|| panic!("PValue {key} is not a string"))
}

fn p_f64(value: &PValue, key: &str) -> f64 {
    value
        .get_f64(key)
        .unwrap_or_else(|| panic!("PValue {key} is not a number"))
}

fn get_obj<'a>(value: &'a PValue, key: &str) -> &'a PValue {
    value
        .get(key)
        .unwrap_or_else(|| panic!("missing PValue key {key}"))
}

#[test]
fn persistent_dag_structural_sharing_and_weak_interning() {
    let mut interner = mt::WeakInterner::new();
    let (leaf, created) = interner.intern("leaf", "x", &[]).unwrap();
    assert!(created);
    let (unary_a, created_a) = interner.intern("unary", "u", &[leaf.clone()]).unwrap();
    let (unary_b, created_b) = interner.intern("unary", "u", &[leaf.clone()]).unwrap();
    assert!(created_a);
    assert!(!created_b);
    assert!(Rc::ptr_eq(&unary_a, &unary_b));
    assert_eq!(interner.hits, 1);
    assert_eq!(interner.total_created, 2);
    assert!(Rc::ptr_eq(&unary_a.children[0], &leaf));
    let ref_a = Rc::downgrade(&unary_a);
    let ref_leaf = Rc::downgrade(&leaf);
    assert_eq!(interner.live_count(), 2);
    drop(unary_a);
    drop(unary_b);
    assert!(ref_a.upgrade().is_none());
    assert_eq!(interner.live_count(), 1);
    drop(leaf);
    assert!(ref_leaf.upgrade().is_none());
    assert_eq!(interner.live_count(), 0);
}

#[test]
fn failure_isolation_and_explicit_lifetime() {
    let engine = engine();
    let mut base_tx = engine.begin(None, 0).unwrap();
    let base = base_tx.node("base", "root", &[]).unwrap();
    base_tx.write("base", base.clone()).unwrap();
    base_tx
        .commit_verified("base", valid_verifier(&engine))
        .unwrap();
    base_tx.finish().unwrap();
    let baseline_live = engine.interner_live_count();
    let baseline_digest = engine.committed_digest();

    let mut tx = engine.begin(None, 0).unwrap();
    let mut chain = tx.node("attempt", "leaf", &[base]).unwrap();
    for index in 0..5 {
        chain = tx
            .node("unary", &format!("u{index}"), &[chain.clone()])
            .unwrap();
    }
    tx.write("attempt", chain.clone()).unwrap();
    assert!(tx.get("attempt").unwrap().is_some());
    let record = tx
        .rollback(
            "FWD_CERT_NOMATCH",
            "failed attempt",
            Some(&PValue::Str("uniform-residual".to_string())),
            None,
            None,
        )
        .unwrap();
    drop(chain);
    assert!(record.verify().0);
    assert_eq!(
        record.statistics.get("discarded_nodes").copied().unwrap_or(0),
        6
    );
    assert!(
        record
            .statistics
            .get("discarded_bytes")
            .copied()
            .unwrap_or(0)
            > 0
    );
    assert_eq!(engine.committed_digest(), baseline_digest);
    assert_eq!(engine.interner_live_count(), baseline_live);
    assert_eq!(tx.state, "rolled_back");
    assert!(tx.scope.closed);
    assert_eq!(tx.scope.held_count(), 0);
    assert_tx_err!(tx.read("base"), mt::TxErrorKind::Invariant);
    assert_tx_err!(
        tx.rollback("AGAIN", "", None, None, None),
        mt::TxErrorKind::Invariant
    );
    assert_eq!(engine.obstructions_len(), 1);
    assert_eq!(engine.scheduler_used(), 0);
}

#[test]
fn snapshot_isolation_structural_sharing_and_restore() {
    let engine = engine();
    let mut base_tx = engine.begin(None, 0).unwrap();
    let mut node = base_tx.node("leaf", "base", &[]).unwrap();
    for index in 0..8 {
        node = base_tx
            .node("unary", &format!("b{index}"), &[node.clone()])
            .unwrap();
    }
    base_tx.write("base", node.clone()).unwrap();
    base_tx
        .commit_verified("base", valid_verifier(&engine))
        .unwrap();
    base_tx.finish().unwrap();
    let snap0 = engine.snapshot();
    let root0 = snap0.reachable();

    let mut tx1 = engine.begin(None, 0).unwrap();
    let mut tx2 = engine.begin(None, 0).unwrap();
    tx1.write_expr("a", "expr", "tx1", &[node.clone()]).unwrap();
    tx2.write_expr("b", "expr", "tx2", &[node.clone()]).unwrap();
    assert!(tx1.get("a").unwrap().is_some());
    assert!(tx1.get("b").unwrap().is_none());
    assert!(tx2.get("b").unwrap().is_some());
    assert!(tx2.get("a").unwrap().is_none());
    let snap1 = tx1.snapshot().unwrap();
    let snap1_nodes = snap1.reachable();
    assert!(root0.keys().all(|key| snap1_nodes.contains_key(key)));
    assert_eq!(snap1_nodes.len(), root0.len() + 1);
    tx1.rollback_basic("ISOLATED_FAILURE").unwrap();
    assert_eq!(snap1.reachable().len(), root0.len() + 1);
    assert!(tx2.get("b").unwrap().is_some());
    assert!(Rc::ptr_eq(&tx2.get("base").unwrap().unwrap(), &node));
    assert_eq!(engine.committed_digest(), snap0.digest);
    tx2.rollback_basic("ISOLATED_FAILURE").unwrap();

    let mut tx3 = engine.begin(None, 0).unwrap();
    tx3.write_expr("extra", "expr", "extra", &[node.clone()])
        .unwrap();
    tx3.commit_verified("extra", valid_verifier(&engine))
        .unwrap();
    tx3.finish().unwrap();
    assert_ne!(engine.committed_digest(), snap0.digest);
    let restored = engine.restore(&snap0).unwrap();
    assert_eq!(restored.digest, snap0.digest);
    assert_eq!(engine.committed_digest(), snap0.digest);
    assert_eq!(engine.restore_count(), 1);
    assert!(engine.committed_generation() > snap0.generation);
    let mut tampered = engine.snapshot();
    tampered.digest = "0".repeat(64);
    assert_tx_err!(
        engine.restore(&tampered),
        mt::TxErrorKind::RestoreRefused
    );
    let wrong_fp = mt::StateSnapshot::new(snap0.root.clone(), "other-kernel", 0, "wrong");
    assert_tx_err!(engine.restore(&wrong_fp), mt::TxErrorKind::RestoreRefused);
}

#[test]
fn compact_obstruction_bounded_and_admissible() {
    let engine = engine();
    let mut tx = engine.begin(None, 0).unwrap();
    let huge = "x".repeat(200_000);
    let residual = PValue::Str(huge.clone());
    let context = PValue::Str(huge.clone());
    let mut extra = BTreeMap::new();
    extra.insert("probe_nodes".to_string(), 123456789i64);
    extra.insert("probe_bytes".to_string(), 987654321i64);
    let record = tx
        .rollback(
            &format!("FWD_{}", "C".repeat(500)),
            &huge,
            Some(&residual),
            Some(&context),
            Some(&extra),
        )
        .unwrap();
    assert!(record.byte_size <= mt::MAX_OBSTRUCTION_BYTES);
    assert!(record.text.len() <= mt::MAX_OBSTRUCTION_BYTES);
    assert!(record.verify().0);
    let body = record.to_dict();
    assert_eq!(body.get_bool("may_exclude"), Some(false));
    assert_eq!(
        body.get_str("authority"),
        Some("empirical_strategy_failure")
    );
    assert_eq!(
        body.get_str("exclusion_authority"),
        Some("scheduling_weight_only")
    );
    assert_eq!(body.get_bool("logical_invalidity"), Some(false));
    assert_eq!(body.get_str("kind"), Some("mathematical_residual"));
    assert_eq!(
        body.get_str("epistemic_category"),
        Some("typed-residual")
    );
    assert!(!record.text.contains(&huge));

    let derived = failure_store::classify(&Json::object([(
        "type",
        Json::Str("residual".into()),
    )]))
    .expect("classifiable residual");
    assert_eq!(Some(derived.kind), body.get_str("kind"));
    assert_eq!(Some(derived.category), body.get_str("epistemic_category"));
    assert_eq!(
        Some(derived.logical_invalidity),
        body.get_bool("logical_invalidity")
    );
    assert!(!derived.can_exclude);

    let mut ledger = mt::ObstructionLedger::new(8).unwrap();
    let mut records = Vec::new();
    for index in 0..100 {
        let mut attempt = engine.begin(None, 0).unwrap();
        let residual_value = PValue::Str(format!("r-{index}"));
        let record = attempt
            .rollback("UNIQUE_OBSTRUCTION", "", Some(&residual_value), None, None)
            .unwrap();
        records.push(record);
    }
    for record in &records {
        ledger.add(record.clone());
    }
    assert!(ledger.len() <= 8);
    assert!(ledger.bytes <= 8 * mt::MAX_OBSTRUCTION_BYTES);
    assert_eq!(ledger.evicted, 92);
    let mut dedup = mt::ObstructionLedger::new(8).unwrap();
    let first = records[0].clone();
    for _ in 0..50 {
        dedup.add(first.clone());
    }
    assert_eq!(dedup.len(), 1);
    assert_eq!(dedup.bytes, first.byte_size);
    assert_eq!(dedup.occurrences(&first.obstruction_id), 50);
    assert_eq!(dedup.total_added, 50);

    let mut failing = engine.begin(None, 0).unwrap();
    let mut bad_stats = BTreeMap::new();
    bad_stats.insert("bad-key".to_string(), 1i64);
    assert_tx_err!(
        failing.rollback("X", "", None, None, Some(&bad_stats)),
        mt::TxErrorKind::Invariant
    );
    let mut many_stats = BTreeMap::new();
    for index in 0..=mt::MAX_OBSTRUCTION_STATS as i64 {
        many_stats.insert(format!("k{index}"), index);
    }
    assert_tx_err!(
        failing.rollback("X", "", None, None, Some(&many_stats)),
        mt::TxErrorKind::ObstructionBound
    );
    failing.rollback_basic("X").unwrap();
}

#[test]
fn bounded_cache_and_weak_interning_under_repeated_attempts() {
    let mut cache = mt::BoundedCache::new(16, 4096).unwrap();
    let engine = mt::TransactionEngine::new_full(
        "test-kernel",
        mt::DEFAULT_LEDGER_RECORDS,
        16,
        4096,
        None,
    )
    .unwrap();
    for attempt in 0..300 {
        let mut tx = engine.begin(None, 0).unwrap();
        let node = tx.node("attempt", &format!("a{attempt}"), &[]).unwrap();
        assert!(cache
            .put(
                &format!("k{attempt}"),
                mt::CacheValue::Node(node.clone()),
                None
            )
            .unwrap());
        tx.write("attempt", node.clone()).unwrap();
        tx.rollback_basic("FAILED_ATTEMPT").unwrap();
        drop(node);
        drop(tx);
    }
    assert!(cache.len() <= 16);
    assert!(cache.bytes() <= 4096);
    assert!(cache.evictions > 0);
    assert!(engine.interner_live_count() <= 16 + 1);
    assert!(!cache
        .put("oversize", mt::CacheValue::Dummy, Some(8192))
        .unwrap());
    assert_eq!(cache.too_large, 1);
    cache.clear();
    assert_eq!(engine.interner_live_count(), 0);
    assert_eq!(engine.obstructions_len(), 1);
    assert_eq!(engine.obstruction_total_added(), 300);
}

#[test]
fn resource_admission_and_host_policy() {
    let engine = mt::TransactionEngine::new_full(
        "test-kernel",
        mt::DEFAULT_LEDGER_RECORDS,
        mt::DEFAULT_CACHE_ENTRIES,
        mt::DEFAULT_CACHE_BYTES,
        Some(1000),
    )
    .unwrap();
    let mut tx1 = engine.begin(None, 600).unwrap();
    assert_eq!(engine.scheduler_used(), 600);
    assert_tx_err!(
        engine.begin(None, 500),
        mt::TxErrorKind::AdmissionRefused
    );
    assert_eq!(engine.scheduler_refusals(), 1);
    assert_eq!(engine.active_count(), 1);
    tx1.rollback_basic("BUDGET_TEST").unwrap();
    assert_eq!(engine.scheduler_used(), 0);
    let mut tx2 = engine.begin(None, 900).unwrap();
    assert_eq!(engine.scheduler_peak(), 900);
    tx2.finish().unwrap();

    let mut scheduler = mt::ResourceScheduler::new(1000).unwrap();
    assert_tx_err!(
        scheduler.release("missing"),
        mt::TxErrorKind::Invariant
    );
    assert_tx_err!(
        scheduler.reserve("x", -1),
        mt::TxErrorKind::Invariant
    );
    assert_tx_err!(
        scheduler.reserve("x", 1001),
        mt::TxErrorKind::AdmissionRefused
    );
    assert_tx_err!(mt::ResourceScheduler::new(0), mt::TxErrorKind::Invariant);

    let cap = 4i64 << 30;
    let allow = mt::HostMemoryGate::evaluate(
        cap,
        Some(3 * cap),
        "legacy_3x",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    let refuse = mt::HostMemoryGate::evaluate(
        cap,
        Some(3 * cap - 1),
        "legacy_3x",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    assert_eq!(p_str(&allow, "verdict"), "allow");
    assert_eq!(p_str(&refuse, "verdict"), "refuse");
    let reserve_allow = mt::HostMemoryGate::evaluate(
        cap,
        Some(cap + mt::DEFAULT_RESERVE_BYTES),
        "reserve",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    let reserve_refuse = mt::HostMemoryGate::evaluate(
        cap,
        Some(cap + mt::DEFAULT_RESERVE_BYTES - 1),
        "reserve",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    assert_eq!(p_str(&reserve_allow, "verdict"), "allow");
    assert_eq!(p_str(&reserve_refuse, "verdict"), "refuse");
    let unknown = mt::HostMemoryGate::evaluate(
        cap,
        None,
        "legacy_3x",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    assert_eq!(p_str(&unknown, "verdict"), "refuse");
    assert_tx_err!(
        mt::HostMemoryGate::evaluate(
            cap,
            Some(3 * cap),
            "unknown",
            mt::DEFAULT_RESERVE_BYTES
        ),
        mt::TxErrorKind::PolicyRefusal
    );
    assert_tx_err!(
        mt::HostMemoryGate::require(
            cap,
            Some(3 * cap - 1),
            "legacy_3x",
            mt::DEFAULT_RESERVE_BYTES
        ),
        mt::TxErrorKind::PolicyRefusal
    );
    let live = mt::HostMemoryGate::available_bytes(Path::new("/proc/meminfo"));
    assert!(matches!(live, Some(value) if value > 0));
    let live_result = mt::HostMemoryGate::evaluate(
        cap,
        live,
        "legacy_3x",
        mt::DEFAULT_RESERVE_BYTES,
    )
    .unwrap();
    assert!(matches!(p_str(&live_result, "verdict"), "allow" | "refuse"));

    let cap_text = fs::read_to_string(repo_root().join("tools/cap.sh")).unwrap();
    assert!(cap_text.contains("safety_factor=3"));
    assert!(cap_text.contains("MemAvailable >= cap + explicit host reserve"));
}

#[test]
fn verified_commit_accepts_only_witnessed_results() {
    let engine = engine();
    let mut tx = engine.begin(None, 0).unwrap();
    let node = tx.node("result", "theorem", &[]).unwrap();
    tx.write("result", node.clone()).unwrap();
    let initial_digest = engine.committed_digest();

    assert_tx_err!(
        tx.commit_verified("result", |_| mt::VerifierOutcome::Reject(
            "missing-verification-witness".to_string()
        )),
        mt::TxErrorKind::CommitRejected
    );
    assert_tx_err!(
        tx.commit_verified("result", |_| mt::VerifierOutcome::Reject(
            "missing-verification-witness".to_string()
        )),
        mt::TxErrorKind::CommitRejected
    );
    assert_tx_err!(
        tx.commit_verified("result", |_| mt::VerifierOutcome::Exception {
            kind: "RuntimeError",
            message: "checker failed".to_string(),
        }),
        mt::TxErrorKind::CommitRejected
    );
    let fingerprint = engine.fingerprint();
    assert_tx_err!(
        tx.commit_verified("result", move |_| {
            match mt::VerificationWitness::new("checker", "not-hex", &fingerprint) {
                Ok(witness) => mt::VerifierOutcome::Witness(witness),
                Err(error) => mt::VerifierOutcome::Exception {
                    kind: "TransactionInvariantError",
                    message: error.message,
                },
            }
        }),
        mt::TxErrorKind::CommitRejected
    );
    let bad_proof = "a".repeat(64);
    assert_tx_err!(
        tx.commit_verified("result", move |_| {
            let witness =
                mt::VerificationWitness::new("checker", &bad_proof, "other-kernel").unwrap();
            mt::VerifierOutcome::Witness(witness)
        }),
        mt::TxErrorKind::CommitRejected
    );
    assert_eq!(engine.committed_digest(), initial_digest);
    assert_eq!(engine.commits_len(), 0);
    assert!(tx.get("result").unwrap().is_some());

    let record = tx
        .commit_verified("result", valid_verifier(&engine))
        .unwrap();
    assert_eq!(record.name, "result");
    assert_eq!(record.node_id, node.id);
    assert_eq!(record.parent_committed_digest, initial_digest);
    assert_eq!(record.committed_digest, engine.committed_digest());
    assert_eq!(
        record.proof_digest,
        mt::sha256_text(&format!("proof:{}", node.id))
    );
    let reachable = engine.committed_reachable();
    assert_eq!(reachable.len(), 1);
    assert!(Rc::ptr_eq(reachable.get(&node.id).unwrap(), &node));
    let obstruction = tx.rollback_basic("POST_COMMIT_ROLLBACK").unwrap();
    assert!(obstruction.verify().0);
    assert_eq!(engine.committed_digest(), record.committed_digest);
    let root = engine.committed_root();
    assert!(root.is_some());
    assert!(Rc::ptr_eq(&mt::pmap_get(&root, "result").unwrap(), &node));

    let mut parent = engine.begin(None, 0).unwrap();
    let mut child = engine.begin(Some(&parent), 0).unwrap();
    child.write_expr("nested", "x", "nested", &[]).unwrap();
    assert_tx_err!(
        child.commit_verified("nested", valid_verifier(&engine)),
        mt::TxErrorKind::Invariant
    );
    child.finish().unwrap();
    parent.rollback_basic("PARENT_ROLLBACK").unwrap();
}

#[test]
fn report_integration_and_benchmark_invariants() {
    let result = mt::run_benchmark(&[1, 10, 50], 4, 5, 5, 8).unwrap();
    assert_eq!(p_str(&result, "schema"), mt::SCHEMA_BENCH);
    let failure_rollback = get_obj(&result, "failure_rollback");
    let cases = failure_rollback
        .get("cases")
        .and_then(PValue::as_arr)
        .expect("failure cases");
    assert_eq!(cases.len(), 3);
    for row in cases {
        assert_eq!(p_i64(row, "live_node_delta"), 0);
        assert_eq!(p_i64(row, "live_byte_delta"), 0);
        assert!(
            p_i64(row, "max_obstruction_bytes") <= mt::MAX_OBSTRUCTION_BYTES as i64
        );
        assert!(p_i64(row, "discarded_nodes_total") > 0);
    }
    assert_eq!(p_f64(failure_rollback, "live_byte_slope"), 0.0);
    assert_eq!(p_f64(failure_rollback, "live_node_slope"), 0.0);
    let obs = get_obj(failure_rollback, "uniform_obstruction");
    assert_eq!(p_i64(obs, "ledger_records"), 1);
    assert_eq!(p_i64(obs, "occurrences"), 61);
    assert!(p_i64(obs, "ledger_bytes") <= mt::MAX_OBSTRUCTION_BYTES as i64);

    let commit_rejection = get_obj(&result, "commit_rejection");
    assert!(p_bool(commit_rejection, "committed_unchanged"));
    assert_eq!(p_i64(commit_rejection, "rejected_attempts"), 5);
    let isolation = get_obj(&result, "snapshot_isolation");
    assert!(!p_bool(isolation, "tx1_sees_tx2"));
    assert!(!p_bool(isolation, "tx2_sees_tx1"));
    assert!(p_bool(isolation, "committed_digest_unchanged"));
    assert!(p_bool(isolation, "tx2_isolation_after_tx1_rollback"));
    let restore = get_obj(&result, "restore");
    assert!(p_bool(restore, "snapshot_restore_verified"));
    assert_eq!(p_i64(restore, "final_delta_nodes"), 0);
    assert_eq!(p_i64(restore, "max_abs_delta_nodes"), 0);
    let cache = get_obj(&result, "cache_and_weak_interning");
    assert!(p_i64(cache, "cache_entries") <= p_i64(cache, "cache_max_entries"));
    assert!(p_i64(cache, "cache_bytes") <= p_i64(cache, "cache_max_bytes"));
    assert_eq!(p_i64(cache, "interner_live_after_cache_clear"), 0);
    assert!(p_bool(cache, "too_large_refused"));
    let admission = get_obj(&result, "admission");
    assert_eq!(p_i64(admission, "scheduler_refusals"), 1);
    assert!(
        p_i64(admission, "peak_reserved_bytes") <= p_i64(admission, "budget_bytes")
    );
    assert_eq!(p_str(admission, "synthetic_legacy_refuse"), "refuse");
    assert_eq!(p_str(admission, "synthetic_reserve_refuse"), "refuse");
    assert_eq!(p_str(admission, "unknown_available_refuse"), "refuse");
    let gc = get_obj(&result, "gc");
    assert!(p_bool(gc, "disabled_during_measurement"));
    assert_eq!(p_i64(gc, "forced_gc_calls"), 0);

    let report_path = repo_root()
        .join("research/receipts/t11_126_6-measurements/failed_construction_benchmark.json");
    assert!(report_path.is_file());
    let ingest = mt::ingest_failed_construction_report(&report_path).unwrap();
    assert_eq!(p_str(&ingest, "schema"), mt::SCHEMA_INGEST);
    assert!(p_bool(&ingest, "report_gate_passed"));
    assert_eq!(p_i64(&ingest, "rejected_cases"), 0);
    assert!(p_i64(&ingest, "committed_cases") > 0);
    assert!(p_i64(&ingest, "failure_events_represented") > 0);
    assert!(p_i64(&ingest, "obstruction_max_bytes") <= mt::MAX_OBSTRUCTION_BYTES as i64);
    assert!(p_i64(&ingest, "obstruction_min_bytes") >= 1);
    assert!(
        p_i64(&ingest, "max_abandoned_live_delta_bytes")
            <= p_i64(&ingest, "live_delta_tolerance_bytes")
    );
    assert!(p_bool(&ingest, "restore_verification_complete"));
    let structural = get_obj(&ingest, "structural_sharing");
    assert_eq!(
        p_i64(structural, "case_nodes_sharing_schema"),
        p_i64(&ingest, "committed_cases")
    );
    let report_sha = mt::sha256_bytes(&fs::read(&report_path).unwrap());
    assert_eq!(p_str(&ingest, "report_sha256"), report_sha);
}

#[test]
fn ocaml_source_level_retention_cleanup_present() {
    let bridge = repo_root().join("tools/bridge_fwd_mont.ml");
    assert!(bridge.is_file(), "bridge source absent");
    let text = fs::read_to_string(&bridge).unwrap();
    let needle = "let fwd_clear_attempt_refs () =";
    let start = text.find(needle).expect("helper present");
    let rest = &text[start..];
    let end = rest.find(";;").expect("terminator") + 2;
    let helper = &rest[..end];
    assert!(helper.contains("fwd_contra_ref := None"));
    assert!(helper.contains("fwd_extra_ineq_ths := []"));
    assert!(text.contains("let fwd_close_branch_tac_body : tactic ="));
    assert!(text.contains("let fwd_close_branch_tac : tactic ="));
    let wrapper_start = text.find("let fwd_close_branch_tac : tactic =").unwrap();
    let wrapper_rest = &text[wrapper_start..];
    let wrapper_end = wrapper_rest
        .find("let BRIDGE_FWD_MONT_DECODED_TAC")
        .expect("next declaration");
    let wrapper = &wrapper_rest[..wrapper_end];
    assert!(wrapper.contains("fwd_clear_attempt_refs ()"));
    assert!(wrapper.contains("fwd_close_branch_tac_body (asl,w)"));
    assert!(wrapper.contains("| exception exn ->"));
    assert!(wrapper.contains("raise exn"));
}
