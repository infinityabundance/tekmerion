//! T11.123 native memory-efficiency tests: canonical persistent DAG (.3),
//! liveness/bounded live state (.4), modeled space certificates (.10),
//! pebbling scheduler (.11), deterministic scaling benchmark (.15),
//! constructor/regression gates (.16) and literature ledger (.17).
//!
//! These tests operate only on native Rust data structures and temporary
//! files. They do not open protected proof paths, do not run HOL Light/OCaml,
//! do not use the network, and do not write repository receipts.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::mathematical_transaction::WeakInterner;
use tekmerion::tools::memory_efficiency as me;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-123-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn build_add_zero() -> (me::CanonicalDag, me::NodeId, me::NodeId, me::NodeId) {
    let mut dag = me::CanonicalDag::new(64).unwrap();
    let zero = dag.zero().unwrap();
    let x = dag.atom("x").unwrap();
    let sum = dag
        .intern(me::NodeKind::Add, "add", "sum", &[zero, x])
        .unwrap()
        .0;
    (dag, zero, x, sum)
}

// ---------------------------------------------------------------------------
// T11.123.3 persistent canonical immutable DAG
// ---------------------------------------------------------------------------

#[test]
fn t11_123_3_hash_consing_sharing_accounting_and_compact_ids() {
    assert_eq!(std::mem::size_of::<me::NodeId>(), 4);
    let mut dag = me::CanonicalDag::new(256).unwrap();
    let x = dag.atom("x").unwrap();
    let add1 = dag.intern(me::NodeKind::Add, "add", "a", &[x, x]).unwrap();
    let add2 = dag.intern(me::NodeKind::Add, "add", "a", &[x, x]).unwrap();
    assert_eq!(add1.0, add2.0);
    assert!(add1.1);
    assert!(!add2.1);
    assert_eq!(dag.stats().intern_hits, 1);
    assert_eq!(dag.stats().intern_misses, 2);
    assert!(dag.structural_eq(add1.0, add2.0).unwrap());
    let neg = dag
        .intern(me::NodeKind::Neg, "neg", "n", &[add1.0])
        .unwrap()
        .0;
    assert!(!dag.structural_eq(add1.0, neg).unwrap());

    // Shared binary layer DAG has far fewer unique nodes/bytes than its
    // expanded tree baseline.
    let (shared_dag, shared_root) = me::build_shared_dag(10).unwrap();
    let shared = shared_dag.accounting(&[shared_root]).unwrap();
    assert_eq!(shared.unique_nodes, 11);
    assert_eq!(shared.expanded_nodes, 2047);
    assert!(shared.stored_bytes > 0);
    assert!(shared.expanded_bytes > shared.stored_bytes * 50);
    assert!(shared.sharing_ratio_ppm > 1_000_000);
    assert!(shared.snapshot_bytes < shared.expanded_bytes);
    assert_eq!(shared.max_depth, 10);
    assert!(shared_dag
        .verify_digest(shared_root, &shared_dag.node(shared_root).unwrap().digest)
        .is_ok());

    // Two independent DAGs with the same shape get the same content digest.
    let (dag_a, root_a) = me::build_shared_dag(4).unwrap();
    let (dag_b, root_b) = me::build_shared_dag(4).unwrap();
    assert_eq!(dag_a.len(), dag_b.len());
    assert_eq!(
        dag_a.node(root_a).unwrap().digest,
        dag_b.node(root_b).unwrap().digest
    );
    let missing = me::NodeId::from_raw(9999);
    assert!(dag_a.structural_eq(root_a, missing).is_err());
}

#[test]
fn t11_123_3_tampered_and_colliding_descriptions_are_not_equivalent() {
    let (mut dag, zero, x, sum) = build_add_zero();
    let zero_node = dag.node(zero).unwrap();
    let ok_desc = zero_node.desc.clone();
    assert!(dag
        .verify_description(zero, &ok_desc, Some(&zero_node.digest))
        .is_ok());

    // Tampered description for the same node id is refused.
    let mut tampered = ok_desc.clone();
    tampered.label = "not-zero".to_string();
    let error = dag
        .verify_description(zero, &tampered, Some(&zero_node.digest))
        .unwrap_err();
    assert_eq!(error.code, "description-mismatch");

    // A forged "colliding" digest claim is refused even if the description is
    // correct.
    let mut forged_digest = zero_node.digest;
    forged_digest[0] ^= 0xff;
    let error = dag
        .verify_description(zero, &ok_desc, Some(&forged_digest))
        .unwrap_err();
    assert_eq!(error.code, "digest-mismatch");

    // Valid structural rewrite: 0 + x -> x.
    let cert = dag.certify_rule(me::RewriteRule::AddZeroLeft, sum).unwrap();
    assert_eq!(cert.output, x);
    assert!(dag.validate_transformation(&cert).is_ok());
    assert!(dag.certified_equivalent(sum, x, &cert).unwrap());

    let claim = me::EquivalenceClaim {
        left: sum,
        right: x,
        left_digest: dag.node(sum).unwrap().digest,
        right_digest: dag.node(x).unwrap().digest,
        certificate: Some(cert.clone()),
    };
    assert_eq!(
        dag.verify_equivalence_claim(&claim).unwrap(),
        me::EquivalenceWitness::Certified(me::RewriteRule::AddZeroLeft)
    );

    // Hash-equality claim without a transformation certificate is refused.
    let mut no_cert = claim.clone();
    no_cert.certificate = None;
    let error = dag.verify_equivalence_claim(&no_cert).unwrap_err();
    assert_eq!(error.code, "certificate-required");

    // Duplicate the nominal digests in the claim: still not equivalent without
    // a validated transformation. (A hash collision is not a semantic proof.)
    let mut collision_claim = no_cert.clone();
    collision_claim.left_digest = collision_claim.right_digest;
    let error = dag.verify_equivalence_claim(&collision_claim).unwrap_err();
    assert_eq!(error.code, "digest-mismatch");

    // A tampered certificate pointing at an unrelated output is refused.
    let unrelated = dag.atom("unrelated").unwrap();
    let bad_cert = me::TransformationCert {
        rule: me::RewriteRule::AddZeroLeft,
        input: sum,
        output: unrelated,
    };
    let error = dag.validate_transformation(&bad_cert).unwrap_err();
    assert_eq!(error.code, "certificate-mismatch");
    assert!(dag.certified_equivalent(sum, unrelated, &bad_cert).is_err());

    // A wrong rule name for a valid pair is also refused.
    let wrong_rule = me::TransformationCert {
        rule: me::RewriteRule::NegNeg,
        input: sum,
        output: x,
    };
    assert!(dag.validate_transformation(&wrong_rule).is_err());

    // Commutative and associativity rules validate through the same replay.
    let comm_sum = dag
        .intern(me::NodeKind::Add, "add", "sum", &[x, zero])
        .unwrap()
        .0;
    let comm_cert = dag.certify_rule(me::RewriteRule::AddCommute, sum).unwrap();
    assert_eq!(comm_cert.output, comm_sum);
    assert!(dag.validate_transformation(&comm_cert).is_ok());

    let a = dag.atom("a").unwrap();
    let b = dag.atom("b").unwrap();
    let c = dag.atom("c").unwrap();
    let ab = dag
        .intern(me::NodeKind::Add, "add", "assoc", &[a, b])
        .unwrap()
        .0;
    let abc = dag
        .intern(me::NodeKind::Add, "add", "assoc", &[ab, c])
        .unwrap()
        .0;
    let assoc_cert = dag.certify_add_assoc_right(abc).unwrap();
    assert!(dag.validate_transformation(&assoc_cert).is_ok());
}

#[test]
fn t11_123_3_persistent_state_cow_and_compact_snapshot_roundtrip() {
    let (dag, zero, x, sum) = build_add_zero();
    let mut parent = me::PersistentState::new();
    parent.insert("zero", zero).unwrap();
    parent.insert("x", x).unwrap();
    let fork = parent.clone();
    assert!(parent.shares_storage(&fork));
    let mut child = fork.clone();
    child.insert("sum", sum).unwrap();
    assert!(parent.shares_storage(&child) == false);
    assert_eq!(parent.len(), 2);
    assert_eq!(child.len(), 3);
    assert_eq!(parent.get("sum"), None);
    assert_eq!(child.get("sum"), Some(sum));
    let parent_digest = parent.state_digest(&dag).unwrap();
    let child_digest = child.state_digest(&dag).unwrap();
    assert_ne!(parent_digest, child_digest);
    assert_eq!(parent_digest.len(), 64);
    let mut removed = child.clone();
    assert_eq!(removed.remove("zero"), Some(zero));
    assert_eq!(removed.get("zero"), None);
    assert_eq!(removed.len(), 2);

    // Compact state snapshot: deterministic bytes, roundtrip, tamper refusal.
    let bytes1 = dag.encode_state_snapshot(&child).unwrap();
    let bytes2 = dag.encode_state_snapshot(&child).unwrap();
    assert_eq!(bytes1, bytes2);
    let (decoded_dag, decoded_state) =
        me::CanonicalDag::decode_state_snapshot(&bytes1, 64).unwrap();
    assert_eq!(decoded_state.len(), 3);
    let dsum = decoded_state.get("sum").unwrap();
    assert_eq!(
        decoded_dag.node(dsum).unwrap().digest,
        dag.node(sum).unwrap().digest
    );
    assert_eq!(
        decoded_state.state_digest(&decoded_dag).unwrap(),
        child_digest
    );

    let mut tampered = bytes1.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    let error = me::CanonicalDag::decode_state_snapshot(&tampered, 64).unwrap_err();
    assert_eq!(error.code, "snapshot-trailer");

    let mut trailing = bytes1.clone();
    trailing.push(0);
    assert!(me::CanonicalDag::decode_state_snapshot(&trailing, 64).is_err());
    assert!(me::CanonicalDag::decode_state_snapshot(&bytes1[..bytes1.len() - 1], 64).is_err());

    // Snapshot bytes are much smaller than an expanded tree for the shared DAG.
    let (shared_dag, root) = me::build_shared_dag(10).unwrap();
    let mut state = me::PersistentState::new();
    state.insert("root", root).unwrap();
    let snapshot = shared_dag.encode_state_snapshot(&state).unwrap();
    let accounting = shared_dag.accounting(&[root]).unwrap();
    assert!(snapshot.len() as u64 > accounting.snapshot_bytes);
    assert!((snapshot.len() as u64) < accounting.expanded_bytes);
}

#[test]
fn t11_123_3_bounded_interning_and_gc_prevent_unbounded_retention() {
    let mut dag = me::CanonicalDag::new(8).unwrap();
    let mut ids = Vec::new();
    for i in 0..128 {
        let (id, _) = dag
            .intern(me::NodeKind::Atom, "t", &format!("t{i}"), &[])
            .unwrap();
        ids.push(id);
    }
    assert_eq!(dag.table_len(), 8);
    assert_eq!(dag.stats().table_evictions, 120);
    assert!(dag.len() == 128);

    // Re-interning an evicted descriptor creates a new id, but structural
    // equality still holds (identity is not assumed from hash equality alone,
    // and bounded retention never corrupts existing ids).
    let (reused, created) = dag.intern(me::NodeKind::Atom, "t", "t0", &[]).unwrap();
    assert!(created);
    assert_ne!(reused, ids[0]);
    assert!(dag.structural_eq(reused, ids[0]).unwrap());

    let bytes_before: u64 = dag
        .node_ids()
        .filter_map(|id| dag.get(id))
        .map(|n| n.own_bytes)
        .sum();
    let report = dag.compact(&[ids[127]]).unwrap();
    assert_eq!(report.nodes_after, 1);
    assert_eq!(report.orphan_nodes_removed, 128);
    assert!(report.bytes_after < bytes_before);
    assert_eq!(dag.table_len(), 1);
    assert!(dag.stats().table_evictions <= 8);

    // Empty-root compaction reclaims every node.
    let empty = dag.compact(&[]).unwrap();
    assert_eq!(empty.nodes_after, 0);
    assert_eq!(empty.bytes_after, 0);
    assert_eq!(dag.len(), 0);
}

#[test]
fn t11_123_3_integrates_with_existing_weak_interner() {
    let (dag, root) = me::build_shared_dag(8).unwrap();
    let accounting = dag.accounting(&[root]).unwrap();
    let mut existing = WeakInterner::new();
    let math_root = me::replicate_into_weak_interner(&dag, root, &mut existing).unwrap();
    assert_eq!(math_root.op, "mul");
    assert_eq!(existing.total_created as u64, accounting.unique_nodes);
    assert_eq!(existing.total_reused as u64, accounting.intern_hits);
    assert!(existing.live_bytes() > 0);
}

// ---------------------------------------------------------------------------
// T11.123.4 liveness and bounded live state
// ---------------------------------------------------------------------------

#[test]
fn t11_123_4_liveness_formula_and_streaming_reclamation() {
    let graph = me::DepGraph::chain(4, 100).unwrap();
    let declaration = graph.declaration_order().unwrap();
    assert_eq!(declaration, vec![0, 1, 2, 3]);
    let live = me::analyze_liveness(&graph, &declaration).unwrap();
    // last(0)=1, last(1)=2, last(2)=3, last(3)=3 (output retained to end).
    assert_eq!(live.last_use, vec![1, 2, 3, 3]);
    assert_eq!(live.peak_live_bytes, 200);
    assert_eq!(live.peak_live_nodes, 2);
    assert_eq!(live.frontier_min_bytes, 100);
    assert_eq!(live.naive_retention_peak_bytes, 400);
    assert_eq!(live.peak_reduction_ppm, 500_000);
    let replay = me::replay_streaming(&graph, &declaration).unwrap();
    assert!(replay.matches_liveness_peak);
    assert_eq!(replay.peak_live_bytes, live.peak_live_bytes);
    assert_eq!(replay.reclamation_events, 4);
    assert_eq!(replay.final_retained_bytes, 0);
    assert_eq!(replay.total_allocated_bytes, 400);

    // Invalid orders fail closed.
    assert!(me::analyze_liveness(&graph, &[1, 0, 2, 3]).is_err());
    assert!(me::analyze_liveness(&graph, &[0, 1, 2]).is_err());
    assert!(me::analyze_liveness(&graph, &[0, 1, 1, 3]).is_err());

    let diamond = me::DepGraph::diamond(10).unwrap();
    let order = diamond.declaration_order().unwrap();
    let live_d = me::analyze_liveness(&diamond, &order).unwrap();
    assert_eq!(live_d.peak_live_bytes, 30);
    assert_eq!(live_d.naive_retention_peak_bytes, 40);
    assert_eq!(live_d.frontier_min_bytes, 10);

    let fan = me::DepGraph::shared_fanout(4, 10).unwrap();
    let fan_order = fan.declaration_order().unwrap();
    let live_fan = me::analyze_liveness(&fan, &fan_order).unwrap();
    // base + four fanout nodes + final output.
    assert_eq!(live_fan.peak_live_bytes, 50);
    assert_eq!(live_fan.naive_retention_peak_bytes, 60);
    let replay_fan = me::replay_streaming(&fan, &fan_order).unwrap();
    assert!(replay_fan.matches_liveness_peak);
}

#[test]
fn t11_123_4_bounded_cache_and_phase_arena_are_bounded() {
    let mut cache = me::BoundedRetentionCache::new(4, 100).unwrap();
    for i in 0..50 {
        assert!(cache.put(i, 30).unwrap());
        assert!(cache.len() <= 4);
        assert!(cache.bytes() <= 100);
    }
    assert!(cache.evictions > 0);
    assert_eq!(cache.get(49), Some(30));
    assert_eq!(cache.get(12345), None);
    assert!(cache.misses >= 1);
    assert!(cache.hits >= 1);
    assert!(!cache.put(999, 101).unwrap());
    assert_eq!(cache.too_large, 1);
    assert!(me::BoundedRetentionCache::new(0, 10).is_err());
    assert!(me::BoundedRetentionCache::new(10, 0).is_err());
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(cache.bytes(), 0);

    let mut arena = me::PhaseArena::new("symbolic_simulation", 100).unwrap();
    assert!(arena.allocate(0, 40));
    assert!(arena.allocate(1, 40));
    assert_eq!(arena.used_bytes(), 80);
    assert!(!arena.allocate(2, 30));
    assert_eq!(arena.refused, 1);
    assert_eq!(arena.release(0), Some(40));
    assert!(arena.allocate(2, 30));
    assert_eq!(arena.peak_bytes, 80);
    assert_eq!(arena.close(), 70);
    assert!(arena.is_empty());
    assert_eq!(arena.used_bytes(), 0);
}

// ---------------------------------------------------------------------------
// T11.123.10 space certificates
// ---------------------------------------------------------------------------

#[test]
fn t11_123_10_space_certificate_admission_and_tightness() {
    for (name, graph) in [
        ("chain", me::DepGraph::chain(32, 512).unwrap()),
        ("tree", me::DepGraph::balanced_tree(4, 512).unwrap()),
        ("diamond", me::DepGraph::diamond(512).unwrap()),
    ] {
        let plan = me::schedule_order(&graph).unwrap();
        let live = me::analyze_liveness(&graph, &plan.order).unwrap();
        let max_node = graph.nodes.iter().map(|n| n.size).max().unwrap_or(1);
        let bounds = me::ConstructorBounds {
            max_live_values: live.peak_live_nodes.max(1),
            node_term_size_bound: max_node,
            max_instructions: graph.len() as u64,
        };
        let cert = me::derive_space_certificate(&graph, &plan.order, &bounds).unwrap();
        assert!(
            cert.measured_peak_bytes <= cert.certified_bound_bytes,
            "{name}: measured > certified"
        );
        assert!(
            cert.tightness_ppm >= 500_000,
            "{name}: tightness {}",
            cert.tightness_ppm
        );
        assert!(cert.within_2x, "{name}: not within 2x");
        assert!(cert.admissible);
        assert!(me::admit_space_certificate(&cert, cert.measured_peak_bytes).is_ok());
        let error = me::admit_space_certificate(&cert, cert.certified_bound_bytes + 1).unwrap_err();
        assert_eq!(error.code, "space-admission-refused");

        // A declared bound below the observed node size fails closed.
        let bad_bounds = me::ConstructorBounds {
            max_live_values: bounds.max_live_values,
            node_term_size_bound: max_node.saturating_sub(1).max(1),
            max_instructions: bounds.max_instructions,
        };
        if max_node > 1 {
            let error = me::derive_space_certificate(&graph, &plan.order, &bad_bounds).unwrap_err();
            assert_eq!(error.code, "constructor-bound-exceeded");
        }
    }

    // Deliberately loose declared bound reports tightness < 2x honestly.
    let graph = me::DepGraph::chain(64, 512).unwrap();
    let plan = me::schedule_order(&graph).unwrap();
    let loose_bounds = me::ConstructorBounds {
        max_live_values: 4,
        node_term_size_bound: 2048,
        max_instructions: 64,
    };
    let loose = me::derive_declared_space_certificate(&graph, &plan.order, &loose_bounds).unwrap();
    assert!(loose.admissible);
    assert!(!loose.within_2x);
    assert!(loose.tightness_ppm < 500_000);
    assert!(me::admit_space_certificate(&loose, loose.measured_peak_bytes).is_ok());
}

// ---------------------------------------------------------------------------
// T11.123.11 pebbling scheduler
// ---------------------------------------------------------------------------

#[test]
fn t11_123_11_scheduler_reduces_peak_and_integrates_with_dag_planning() {
    let graph = me::DepGraph::unbalanced_branch_pair(2, 64, 4, 1024).unwrap();
    let declaration = graph.declaration_order().unwrap();
    let declaration_peak = me::analyze_liveness(&graph, &declaration)
        .unwrap()
        .peak_live_bytes;
    assert_eq!(declaration_peak, 2112);
    let exact = me::exact_min_peak_order(&graph).unwrap().unwrap();
    assert_eq!(
        me::analyze_liveness(&graph, &exact)
            .unwrap()
            .peak_live_bytes,
        2048
    );
    let plan = me::schedule_order(&graph).unwrap();
    assert_eq!(plan.peak_live_bytes, 2048);
    assert_eq!(plan.declaration_peak_bytes, 2112);
    assert!(plan.reduction_ppm > 0);
    assert_eq!(plan.method, "exact");
    assert!(graph.validate_order(&plan.order).is_ok());
    let repeat = me::schedule_order(&graph).unwrap();
    assert_eq!(plan.order, repeat.order);
    assert_eq!(plan.method, repeat.method);

    // Heuristic orders remain valid topological orders and deterministic.
    for order in [
        me::sethi_ullman_order(&graph).unwrap(),
        me::greedy_ready_order(&graph).unwrap(),
    ] {
        graph.validate_order(&order).unwrap();
    }
    assert_eq!(
        me::sethi_ullman_order(&graph).unwrap(),
        me::sethi_ullman_order(&graph).unwrap()
    );
    assert_eq!(
        me::greedy_ready_order(&graph).unwrap(),
        me::greedy_ready_order(&graph).unwrap()
    );
    assert!(
        me::exact_min_peak_order(&me::DepGraph::chain(20, 10).unwrap())
            .unwrap()
            .is_none()
    );

    // Canonical-DAG planning path returns NodeId orders and matched peaks.
    let (dag, root) = me::build_unbalanced_canonical_dag().unwrap();
    let dag_plan = me::plan_dag_evaluation(&dag, &[root]).unwrap();
    assert_eq!(
        dag_plan.declaration_order.len(),
        dag_plan.planned_order.len()
    );
    assert_eq!(
        dag_plan.liveness.peak_live_bytes,
        dag_plan.replay.peak_live_bytes
    );
    assert!(dag_plan.plan.peak_live_bytes < dag_plan.plan.declaration_peak_bytes);
    assert_eq!(
        dag_plan.plan.peak_live_bytes,
        dag_plan.liveness.peak_live_bytes
    );
    assert!(dag_plan.plan.reduction_ppm > 0);
    assert_eq!(dag_plan.plan.method, "exact");
    assert_eq!(
        dag_plan.replay.reclamation_events as usize,
        dag_plan.node_ids.len()
    );
    // The planned NodeId order is a permutation of the reachable node ids.
    let mut declared = dag_plan.declaration_order.clone();
    let mut planned = dag_plan.planned_order.clone();
    declared.sort();
    planned.sort();
    assert_eq!(declared, planned);
}

// ---------------------------------------------------------------------------
// T11.123.15 deterministic scaling benchmark
// ---------------------------------------------------------------------------

#[test]
fn t11_123_15_benchmark_is_deterministic_and_matches_committed_receipt() {
    let root = repo_root();
    let first = me::run_benchmark(Some(&root)).unwrap();
    let second = me::run_benchmark(Some(&root)).unwrap();
    assert_eq!(json::encode(&first), json::encode(&second));
    assert!(me::verify_report_digest(&first));
    assert_eq!(
        first.get("schema").and_then(Json::as_str),
        Some(me::REPORT_SCHEMA)
    );
    assert_eq!(
        first.get("task").and_then(Json::as_str),
        Some(me::REPORT_TASK)
    );

    // Corpus spans the required dimensions.
    let series = first
        .get("scaling")
        .and_then(|s| s.get("series"))
        .and_then(Json::as_array)
        .unwrap();
    let dimensions: Vec<&str> = series
        .iter()
        .filter_map(|item| item.get("dimension").and_then(Json::as_str))
        .collect();
    for required in [
        "limb_width",
        "instruction_node_count",
        "relationship_edge_count",
        "expression_depth_shared_stored",
        "expression_depth_expanded_tree",
        "coefficient_bit_length",
        "sparse_dense_system",
        "nonlinear_obligation_degree",
        "inductive_obligation_depth",
    ] {
        assert!(
            dimensions.contains(&required),
            "missing scaling dimension {required}: {dimensions:?}"
        );
    }
    let depth_stored = series
        .iter()
        .find(|s| {
            s.get("dimension").and_then(Json::as_str) == Some("expression_depth_shared_stored")
        })
        .unwrap();
    let depth_expanded = series
        .iter()
        .find(|s| {
            s.get("dimension").and_then(Json::as_str) == Some("expression_depth_expanded_tree")
        })
        .unwrap();
    assert_eq!(
        depth_expanded.get("classification").and_then(Json::as_str),
        Some("superlinear")
    );
    // Stored bytes grow far more slowly than the expanded tree.
    let stored_rows = depth_stored.get("rows").and_then(Json::as_array).unwrap();
    let expanded_rows = depth_expanded.get("rows").and_then(Json::as_array).unwrap();
    assert!(
        stored_rows
            .last()
            .unwrap()
            .get("stored_bytes")
            .and_then(Json::as_u64)
            .unwrap()
            < expanded_rows
                .last()
                .unwrap()
                .get("expanded_nodes")
                .and_then(Json::as_u64)
                .unwrap()
                * 100
    );

    // Liveness, space certificates, scheduler and recorded-baseline anchors.
    let workloads = first
        .get("liveness")
        .and_then(|l| l.get("workloads"))
        .and_then(Json::as_array)
        .unwrap();
    assert!(workloads.len() >= 5);
    let standard = first
        .get("space_certificates")
        .and_then(|s| s.get("standard_workloads"))
        .and_then(Json::as_array)
        .unwrap();
    assert!(standard
        .iter()
        .all(|item| item.get("within_2x").and_then(Json::as_bool) == Some(true)));
    let anchors = first
        .get("constructor_gates")
        .and_then(|c| c.get("anchors"))
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(anchors.len(), 2);
    let values: Vec<u64> = anchors
        .iter()
        .filter_map(|a| a.get("baseline_bytes").and_then(Json::as_u64))
        .collect();
    assert_eq!(values, vec![397_303_808, 454_541_312]);

    // Committed receipt regenerates byte-for-byte in canonical JSON form.
    let receipt = root.join(me::DEFAULT_REPORT_REL);
    let expected = format!("{}\n", json::encode(&first));
    let actual = fs::read_to_string(&receipt).unwrap_or_else(|e| {
        panic!(
            "missing committed receipt {}: {e}; regenerate with memory_efficiency --out",
            receipt.display()
        )
    });
    assert_eq!(actual, expected, "committed JSON receipt differs");
    let markdown = root.join(me::DEFAULT_MARKDOWN_REL);
    let actual_md = fs::read_to_string(&markdown)
        .unwrap_or_else(|e| panic!("missing committed markdown {}: {e}", markdown.display()));
    assert_eq!(actual_md, me::render_markdown(&first));
    assert!(me::verify_report_digest(
        &json::parse(actual.as_bytes()).unwrap()
    ));
}

// ---------------------------------------------------------------------------
// T11.123.16 constructor bounds, ladder and regression gates
// ---------------------------------------------------------------------------

#[test]
fn t11_123_16_constructor_bounds_ladder_and_regression_gates() {
    let bounds = me::ConstructorBounds {
        max_live_values: 4,
        node_term_size_bound: 512,
        max_instructions: 64,
    };
    assert_eq!(bounds.declared_bound_bytes().unwrap(), 131_072);
    let pass = me::check_constructor_gate(&bounds, 2048, 2, 512, 64).unwrap();
    assert!(pass.pass);
    assert_eq!(pass.reason, "pass");
    let fail_measured = me::check_constructor_gate(&bounds, 131_073, 2, 512, 64).unwrap();
    assert!(!fail_measured.pass);
    assert_eq!(
        fail_measured.reason,
        "measured-peak-exceeds-declared-constructor-bound"
    );
    let fail_live = me::check_constructor_gate(&bounds, 2048, 5, 512, 64).unwrap();
    assert!(!fail_live.pass);
    assert_eq!(
        fail_live.reason,
        "observed-live-values-exceed-declared-constructor-bound"
    );
    let fail_node = me::check_constructor_gate(&bounds, 2048, 2, 513, 64).unwrap();
    assert!(!fail_node.pass);
    let fail_ops = me::check_constructor_gate(&bounds, 2048, 2, 512, 65).unwrap();
    assert!(!fail_ops.pass);

    // Overflow and zero bounds fail closed.
    let overflow = me::ConstructorBounds {
        max_live_values: u64::MAX,
        node_term_size_bound: 2,
        max_instructions: 2,
    };
    assert_eq!(
        overflow.declared_bound_bytes().unwrap_err().code,
        "bound-overflow"
    );
    let zero = me::ConstructorBounds {
        max_live_values: 0,
        node_term_size_bound: 1,
        max_instructions: 1,
    };
    assert_eq!(
        zero.declared_bound_bytes().unwrap_err().code,
        "invalid-constructor-bound"
    );

    // Anchored ladder concept 2x/5x/10x/25x/50x/100x.
    assert_eq!(me::PEAK_LADDER_MULTIPLIERS, [2, 5, 10, 25, 50, 100]);
    let anchor = me::AnchoredBaseline {
        name: "test".into(),
        source_path: "test".into(),
        source_sha256: "0".repeat(64),
        metric_path: "m".into(),
        baseline_bytes: 1000,
    };
    let ladder = me::build_peak_ladder(&anchor).unwrap();
    let rungs: Vec<(u64, u64)> = ladder
        .rungs
        .iter()
        .map(|rung| (rung.multiplier, rung.bytes))
        .collect();
    assert_eq!(
        rungs,
        vec![
            (2, 2000),
            (5, 5000),
            (10, 10_000),
            (25, 25_000),
            (50, 50_000),
            (100, 100_000)
        ]
    );
    assert!(me::build_peak_ladder(&me::AnchoredBaseline {
        baseline_bytes: 0,
        ..anchor.clone()
    })
    .is_err());

    // Regression gate: fail only when peak more than doubles.
    let baseline = me::RegressionBaseline {
        fixture: "fixture".into(),
        peak_bytes: 1000,
    };
    assert!(me::check_regression_gate(&baseline, 1000).unwrap().pass);
    assert!(me::check_regression_gate(&baseline, 2000).unwrap().pass);
    let doubled_plus = me::check_regression_gate(&baseline, 2001).unwrap();
    assert!(!doubled_plus.pass);
    assert_eq!(doubled_plus.reason, "peak-more-than-doubled");
    assert_eq!(doubled_plus.limit_bytes, 2000);
    assert!(me::check_regression_gate(
        &me::RegressionBaseline {
            fixture: "bad".into(),
            peak_bytes: 0,
        },
        1
    )
    .is_err());

    // Recorded anchors are loaded from actual receipt files, not invented.
    let root = repo_root();
    let recorded = me::load_recorded_baselines(&root);
    assert_eq!(recorded.len(), 2);
    for baseline in recorded {
        let path = root.join(&baseline.source_path);
        assert_eq!(sha256::hex_file(&path).unwrap(), baseline.source_sha256);
    }
}

// ---------------------------------------------------------------------------
// CLI and T11.123.17 ledger
// ---------------------------------------------------------------------------

#[test]
fn t11_123_cli_outputs_deterministic_json_and_refuses_bad_args() {
    let bin = env!("CARGO_BIN_EXE_memory_efficiency");
    let root = repo_root();
    let out_dir = temp_dir("cli");
    let out_json = out_dir.join("report.json");
    let out_md = out_dir.join("report.md");
    let output = Command::new(bin)
        .args([
            "--root",
            root.to_str().unwrap(),
            "--verify-determinism",
            "--out",
            out_json.to_str().unwrap(),
            "--markdown",
            out_md.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("determinism ok"), "{stderr}");
    let written = fs::read(&out_json).unwrap();
    let parsed = json::parse(&written).unwrap();
    assert!(me::verify_report_digest(&parsed));
    let digest = parsed
        .get("report_digest_sha256")
        .and_then(Json::as_str)
        .unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.chars().all(|c| c.is_ascii_hexdigit()));
    assert!(fs::metadata(&out_md).unwrap().len() > 500);

    let bad = Command::new(bin).args(["--unknown-flag"]).output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown argument"));
    let missing = Command::new(bin).args(["--out"]).output().unwrap();
    assert_eq!(missing.status.code(), Some(2));

    let json_out = Command::new(bin)
        .args(["--root", root.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(json_out.status.code(), Some(0));
    assert!(json::parse(&json_out.stdout).is_ok());
}

#[test]
fn t11_123_17_literature_ledger_and_receipt_exist_with_verified_sources() {
    let root = repo_root();
    let ledger = root.join("research/receipts/t11_123_17-literature-ledger.md");
    let text = fs::read_to_string(&ledger).expect("literature ledger must exist");
    for topic in [
        "hash-consing",
        "persistent functional data structures",
        "term graph rewriting",
        "proof compression",
        "certifying algorithms",
        "reflection",
        "pebbling",
        "liveness",
        "register allocation",
        "memory-aware DAG scheduling",
        "streaming verification",
        "sparse exact linear algebra",
        "OCaml GC",
        "memory-efficient theorem proving",
        "incremental computation",
        "compact symbolic execution",
    ] {
        assert!(
            text.to_ascii_lowercase()
                .contains(&topic.to_ascii_lowercase()),
            "ledger missing topic {topic}"
        );
    }
    assert!(text.contains("https://"));
    assert!(text.contains("T11.123.3"));
    assert!(text.contains("T11.123.17"));
    let foundations = root.join("research/receipts/t11_123_memory_foundations.md");
    assert!(foundations.is_file());
    let receipt = root.join("research/receipts/t11_123_measurements/memory_efficiency_report.json");
    assert!(receipt.is_file());
    assert!(fs::metadata(&receipt).unwrap().len() < 8_388_608);
    let _ = Path::new(&receipt);
}
