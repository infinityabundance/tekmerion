//! Deterministic memory-scaling benchmark corpus and report (T11.123.15),
//! plus constructor/regression gate fixtures (T11.123.16).
//!
//! **Not on the verdict path.** No wall-clock timing is emitted; every field
//! is exact structural/byte accounting under the documented owned-byte model
//! so repeated runs must produce byte-identical JSON and identical digests.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::tools::big_math::BigInt;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

use super::dag::{CanonicalDag, MemError, MemResult, NodeId, NodeKind, PersistentState};
use super::liveness::{
    analyze_liveness, build_peak_ladder, check_constructor_gate, check_regression_gate,
    derive_declared_space_certificate, derive_space_certificate, load_recorded_baselines,
    plan_dag_evaluation, replay_streaming, schedule_order, ConstructorBounds,
    ConstructorGateVerdict, DagEvaluationPlan, DepGraph, SpaceCertificate, PEAK_LADDER_MULTIPLIERS,
};

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::object(pairs)
}

fn jstr(text: &str) -> Json {
    Json::Str(text.to_string())
}

fn jbool(value: bool) -> Json {
    Json::Bool(value)
}

fn ju(value: u64) -> Json {
    Json::UInt(value)
}

fn ji(value: i64) -> Json {
    Json::Int(value)
}

fn ppm_decimal(value: u64) -> String {
    format!("{}.{:06}", value / 1_000_000, value % 1_000_000)
}

// ---------------------------------------------------------------------------
// Corpus builders
// ---------------------------------------------------------------------------

/// A binary DAG whose layer `l` multiplies layer `l-1` by itself. Unique
/// stored nodes grow linearly in `depth`; the fully expanded tree grows as
/// `2^depth` leaves.
pub fn build_shared_dag(depth: usize) -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(1024)?;
    let mut current = dag.atom("x")?;
    for layer in 0..depth {
        let (id, _) = dag.intern(
            NodeKind::Mul,
            "mul",
            &format!("layer{layer}"),
            &[current, current],
        )?;
        current = id;
    }
    Ok((dag, current))
}

fn build_expanded_tree(dag: &mut CanonicalDag, depth: usize, path: &str) -> MemResult<NodeId> {
    if depth == 0 {
        let (id, _) = dag.intern(NodeKind::Atom, "atom", &format!("x{path}"), &[])?;
        return Ok(id);
    }
    let left = build_expanded_tree(dag, depth - 1, &format!("{path}L"))?;
    let right = build_expanded_tree(dag, depth - 1, &format!("{path}R"))?;
    let (id, _) = dag.intern(NodeKind::Mul, "mul", &format!("mul{path}"), &[left, right])?;
    Ok(id)
}

fn build_expanded_dag(depth: usize) -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(4096)?;
    let root = build_expanded_tree(&mut dag, depth, "")?;
    Ok((dag, root))
}

/// A limb-width/carry-chain representation. `coeff_bits` is the bit length of
/// the exact coefficient label `2^coeff_bits - 1` (unless `coeff_bits == 0`).
pub fn build_limb_dag(width: usize, coeff_bits: u64) -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(4096)?;
    let coeff = if coeff_bits == 0 {
        "1".to_string()
    } else {
        BigInt::one()
            .shl(coeff_bits)
            .sub(&BigInt::one())
            .to_string()
    };
    let zero = dag.constant("0")?;
    let mut prev = zero;
    for i in 0..width {
        let (limb, _) = dag.intern(NodeKind::Atom, "limb", &format!("limb{i}:{coeff}"), &[])?;
        let (step, _) = dag.intern(
            NodeKind::ProofStep,
            "limb_step",
            &format!("step{i}:{coeff}"),
            &[limb, prev],
        )?;
        prev = step;
    }
    Ok((dag, prev))
}

fn build_instruction_dag(n: usize) -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(4096)?;
    let mut prev = dag.constant("0")?;
    for i in 0..n {
        let (step, _) = dag.intern(NodeKind::ProofStep, "instr", &format!("instr{i}"), &[prev])?;
        prev = step;
    }
    Ok((dag, prev))
}

fn build_nonlinear_dag(degree: usize) -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(1024)?;
    let x = dag.atom("x")?;
    let y = dag.atom("y")?;
    let mut current = x;
    for i in 0..degree {
        let (id, _) = dag.intern(NodeKind::Mul, "poly", &format!("degree{i}"), &[current, y])?;
        current = id;
    }
    Ok((dag, current))
}

fn build_inductive_dag(depth: usize) -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(1024)?;
    let invariant = dag.intern(NodeKind::Inductive, "invariant", "inv", &[])?;
    let mut current = dag.atom("base")?;
    for i in 0..depth {
        let (id, _) = dag.intern(
            NodeKind::Inductive,
            "induct",
            &format!("step{i}"),
            &[current, invariant.0],
        )?;
        current = id;
    }
    Ok((dag, current))
}

/// Canonical-DAG analogue of an unbalanced branch pair: node ids place the
/// small branch first, while the big branch nodes carry larger labels so
/// evaluating the big branch first reduces peak retained bytes.
pub fn build_unbalanced_canonical_dag() -> MemResult<(CanonicalDag, NodeId)> {
    let mut dag = CanonicalDag::new(1024)?;
    let small_leaf = dag.intern(NodeKind::Atom, "atom", "small0", &[])?;
    let small_root = dag.intern(NodeKind::ProofStep, "small", "small1", &[small_leaf.0])?;
    let big_label = "B".repeat(512);
    let (mut big_prev, _) = dag.intern(NodeKind::Atom, "atom", &format!("big0{big_label}"), &[])?;
    for i in 1..=4 {
        let (next, _) = dag.intern(
            NodeKind::ProofStep,
            "big",
            &format!("big{i}{big_label}"),
            &[big_prev],
        )?;
        big_prev = next;
    }
    let (root, _) = dag.intern(
        NodeKind::ProofStep,
        "root",
        "root",
        &[small_root.0, big_prev],
    )?;
    Ok((dag, root))
}

/// Structural sparse/dense system dependency DAG: `cols` column leaves and
/// `rows` row nodes, each depending on `nnz_per_row` distinct columns.
pub fn build_linear_system_graph(
    rows: usize,
    cols: usize,
    nnz_per_row: usize,
    size: u64,
) -> MemResult<DepGraph> {
    if rows == 0 || cols == 0 || nnz_per_row == 0 || nnz_per_row > cols || size == 0 {
        return Err(MemError::new(
            "invalid-system-shape",
            "rows, cols, nnz_per_row and size must be positive with nnz_per_row <= cols",
        ));
    }
    let mut nodes: Vec<super::liveness::DepNode> = (0..cols)
        .map(|_| super::liveness::DepNode { deps: vec![], size })
        .collect();
    for row in 0..rows {
        let mut deps = BTreeSet::new();
        let mut offset = 0usize;
        while deps.len() < nnz_per_row {
            deps.insert((row * 3 + offset) % cols);
            offset += 1;
        }
        nodes.push(super::liveness::DepNode {
            deps: deps.into_iter().collect(),
            size,
        });
    }
    let outputs: Vec<usize> = (0..rows).map(|r| cols + r).collect();
    DepGraph::new(nodes, outputs)
}

// ---------------------------------------------------------------------------
// Measurements
// ---------------------------------------------------------------------------

pub struct DagSummary {
    pub accounting: super::dag::DagAccounting,
    pub plan: DagEvaluationPlan,
    pub certificate: SpaceCertificate,
    pub gate: ConstructorGateVerdict,
    pub max_node_bytes: u64,
    pub live_values: u64,
    pub operations: u64,
}

pub fn summarize_dag(dag: &CanonicalDag, roots: &[NodeId]) -> MemResult<DagSummary> {
    let accounting = dag.accounting(roots)?;
    let plan = plan_dag_evaluation(dag, roots)?;
    let reachable = dag.reachable_ids(roots)?;
    let max_node_bytes = reachable
        .iter()
        .filter_map(|id| dag.get(*id))
        .map(|node| node.own_bytes)
        .max()
        .unwrap_or(1)
        .max(1);
    let operations = plan.node_ids.len().max(1) as u64;
    let live_values = plan.liveness.peak_live_nodes.max(1);
    let bounds = ConstructorBounds {
        max_live_values: live_values,
        node_term_size_bound: max_node_bytes,
        max_instructions: operations,
    };
    let certificate = derive_space_certificate(&plan.graph, &plan.plan.order, &bounds)?;
    let gate = check_constructor_gate(
        &bounds,
        plan.replay.peak_live_bytes,
        live_values,
        max_node_bytes,
        operations,
    )?;
    Ok(DagSummary {
        accounting,
        plan,
        certificate,
        gate,
        max_node_bytes,
        live_values,
        operations,
    })
}

fn dag_metrics_map(summary: &DagSummary) -> BTreeMap<String, u64> {
    let mut map = BTreeMap::new();
    let a = &summary.accounting;
    map.insert("unique_nodes".into(), a.unique_nodes);
    map.insert("expanded_nodes".into(), a.expanded_nodes);
    map.insert("stored_bytes".into(), a.stored_bytes);
    map.insert("expanded_bytes".into(), a.expanded_bytes);
    map.insert("sharing_ratio_ppm".into(), a.sharing_ratio_ppm);
    map.insert("snapshot_bytes".into(), a.snapshot_bytes);
    map.insert("max_depth".into(), a.max_depth as u64);
    map.insert("intern_hits".into(), a.intern_hits);
    map.insert("intern_misses".into(), a.intern_misses);
    map.insert("table_evictions".into(), a.table_evictions);
    let l = &summary.plan.liveness;
    map.insert("peak_live_bytes".into(), l.peak_live_bytes);
    map.insert("peak_live_nodes".into(), l.peak_live_nodes);
    map.insert("total_allocated_bytes".into(), l.total_allocated_bytes);
    map.insert(
        "naive_retention_peak_bytes".into(),
        l.naive_retention_peak_bytes,
    );
    map.insert("peak_reduction_ppm".into(), l.peak_reduction_ppm);
    map.insert(
        "declaration_peak_bytes".into(),
        summary.plan.plan.declaration_peak_bytes,
    );
    map.insert(
        "scheduled_peak_bytes".into(),
        summary.plan.plan.peak_live_bytes,
    );
    map.insert(
        "scheduler_reduction_ppm".into(),
        summary.plan.plan.reduction_ppm,
    );
    map.insert(
        "reclamation_events".into(),
        summary.plan.replay.reclamation_events,
    );
    map.insert(
        "space_certified_bound_bytes".into(),
        summary.certificate.certified_bound_bytes,
    );
    map.insert(
        "space_tightness_ppm".into(),
        summary.certificate.tightness_ppm,
    );
    map.insert(
        "space_within_2x".into(),
        if summary.certificate.within_2x { 1 } else { 0 },
    );
    map.insert(
        "space_admissible".into(),
        if summary.certificate.admissible { 1 } else { 0 },
    );
    map.insert(
        "constructor_declared_bound_bytes".into(),
        summary.gate.declared_bound_bytes,
    );
    map.insert(
        "constructor_gate_pass".into(),
        if summary.gate.pass { 1 } else { 0 },
    );
    map
}

fn measure_dag(dag: &CanonicalDag, roots: &[NodeId]) -> MemResult<Json> {
    let summary = summarize_dag(dag, roots)?;
    let map = dag_metrics_map(&summary);
    let mut fields: Vec<(String, Json)> = map
        .into_iter()
        .map(|(key, value)| (key, ju(value)))
        .collect();
    fields.push(("scheduler_method".into(), jstr(&summary.plan.plan.method)));
    fields.push(("space_model".into(), jstr(&summary.certificate.model)));
    Ok(Json::object(fields))
}

fn dep_metrics_map(graph: &DepGraph) -> MemResult<BTreeMap<String, u64>> {
    let plan = schedule_order(graph)?;
    let live = analyze_liveness(graph, &plan.order)?;
    let replay = replay_streaming(graph, &plan.order)?;
    let declaration = graph.declaration_order()?;
    let declaration_live = analyze_liveness(graph, &declaration)?;
    let mut map = BTreeMap::new();
    map.insert("nodes".into(), graph.len() as u64);
    map.insert("edges".into(), graph.total_edge_count());
    map.insert(
        "total_allocated_bytes".into(),
        graph.total_allocated_bytes(),
    );
    map.insert(
        "declaration_peak_bytes".into(),
        declaration_live.peak_live_bytes,
    );
    map.insert("scheduled_peak_bytes".into(), plan.peak_live_bytes);
    map.insert("scheduler_reduction_ppm".into(), plan.reduction_ppm);
    map.insert("peak_live_bytes".into(), live.peak_live_bytes);
    map.insert("peak_live_nodes".into(), live.peak_live_nodes);
    map.insert(
        "naive_retention_peak_bytes".into(),
        live.naive_retention_peak_bytes,
    );
    map.insert("peak_reduction_ppm".into(), live.peak_reduction_ppm);
    map.insert("frontier_min_bytes".into(), live.frontier_min_bytes);
    map.insert(
        "frontier_min_step".into(),
        live.frontier_min_step.map(|v| v as u64 + 1).unwrap_or(0),
    );
    map.insert("reclamation_events".into(), replay.reclamation_events);
    map.insert("final_retained_bytes".into(), replay.final_retained_bytes);
    Ok(map)
}

fn measure_dep_graph(name: &str, graph: &DepGraph) -> MemResult<Json> {
    let plan = schedule_order(graph)?;
    let live = analyze_liveness(graph, &plan.order)?;
    let replay = replay_streaming(graph, &plan.order)?;
    let declaration = graph.declaration_order()?;
    let declaration_live = analyze_liveness(graph, &declaration)?;
    let candidates = Json::Arr(
        plan.candidates
            .iter()
            .map(|candidate| {
                obj(vec![
                    ("method", jstr(&candidate.method)),
                    ("peak_live_bytes", ju(candidate.peak_live_bytes)),
                ])
            })
            .collect(),
    );
    Ok(obj(vec![
        ("name", jstr(name)),
        ("nodes", ju(graph.len() as u64)),
        ("edges", ju(graph.total_edge_count())),
        ("outputs", ju(graph.outputs.len() as u64)),
        ("total_allocated_bytes", ju(graph.total_allocated_bytes())),
        (
            "declaration_peak_bytes",
            ju(declaration_live.peak_live_bytes),
        ),
        ("scheduled_peak_bytes", ju(plan.peak_live_bytes)),
        ("scheduler_method", jstr(&plan.method)),
        ("scheduler_reduction_ppm", ju(plan.reduction_ppm)),
        ("candidates", candidates),
        ("peak_live_bytes", ju(live.peak_live_bytes)),
        ("peak_live_nodes", ju(live.peak_live_nodes)),
        (
            "naive_retention_peak_bytes",
            ju(live.naive_retention_peak_bytes),
        ),
        ("peak_reduction_ppm", ju(live.peak_reduction_ppm)),
        ("frontier_min_bytes", ju(live.frontier_min_bytes)),
        (
            "frontier_min_step",
            match live.frontier_min_step {
                Some(step) => ju(step as u64 + 1),
                None => Json::Null,
            },
        ),
        ("reclamation_events", ju(replay.reclamation_events)),
        ("final_retained_bytes", ju(replay.final_retained_bytes)),
        (
            "replay_matches_liveness_peak",
            jbool(replay.matches_liveness_peak),
        ),
    ]))
}

fn build_series(
    dimension: &str,
    x_name: &str,
    y_metric: &str,
    rows: Vec<(u64, BTreeMap<String, u64>)>,
    note: &str,
) -> MemResult<Json> {
    if rows.is_empty() {
        return Err(MemError::new(
            "empty-series",
            "scaling series must have at least one row",
        ));
    }
    let json_rows: Vec<Json> = rows
        .iter()
        .map(|(x, metrics)| {
            let mut fields: Vec<(String, Json)> = Vec::new();
            fields.push(("x".into(), ju(*x)));
            for (key, value) in metrics {
                fields.push((key.clone(), ju(*value)));
            }
            Json::object(fields)
        })
        .collect();
    let (x_first, first) = &rows[0];
    let (x_last, last) = &rows[rows.len() - 1];
    let y_first = first.get(y_metric).copied().unwrap_or(0);
    let y_last = last.get(y_metric).copied().unwrap_or(0);
    let dx = x_last.saturating_sub(*x_first);
    let slope_ppm: i64 = if dx == 0 {
        0
    } else {
        let dy = y_last as i128 - y_first as i128;
        let value = (dy * 1_000_000) / dx as i128;
        value.clamp(i64::MIN as i128, i64::MAX as i128) as i64
    };
    let endpoint_ratio_ppm = if y_first == 0 || *x_first == 0 || *x_last == 0 || y_last == 0 {
        0
    } else {
        let numerator = y_last as u128 * *x_first as u128 * 1_000_000u128;
        let denominator = y_first as u128 * *x_last as u128;
        (numerator / denominator) as u64
    };
    // Local-slope comparison avoids misclassifying an affine series with a
    // fixed intercept as sublinear.
    let local_slope_ratio_ppm = if rows.len() >= 3 {
        let (x0, m0) = &rows[0];
        let (x1, m1) = &rows[1];
        let (xp, mp) = &rows[rows.len() - 2];
        let (xn, mn) = &rows[rows.len() - 1];
        let y0 = m0.get(y_metric).copied().unwrap_or(0) as i128;
        let y1 = m1.get(y_metric).copied().unwrap_or(0) as i128;
        let yp = mp.get(y_metric).copied().unwrap_or(0) as i128;
        let yn = mn.get(y_metric).copied().unwrap_or(0) as i128;
        let dx0 = x1.saturating_sub(*x0) as i128;
        let dxn = xn.saturating_sub(*xp) as i128;
        let first = y1 - y0;
        let last = yn - yp;
        if first > 0 && last > 0 && dx0 > 0 && dxn > 0 {
            let numerator = last * dx0 * 1_000_000i128;
            let denominator = first * dxn;
            if denominator != 0 {
                (numerator / denominator).clamp(0, u64::MAX as i128) as u64
            } else {
                0
            }
        } else {
            0
        }
    } else {
        0
    };
    let classification = if local_slope_ratio_ppm != 0 {
        if (750_000..=1_333_333).contains(&local_slope_ratio_ppm) {
            "approximately_linear"
        } else if local_slope_ratio_ppm > 1_500_000 {
            "superlinear"
        } else if local_slope_ratio_ppm < 666_667 {
            "sublinear_or_saturating"
        } else {
            "near_linear_but_outside_25pct"
        }
    } else if endpoint_ratio_ppm == 0 {
        "undefined"
    } else if (950_000..=1_050_000).contains(&endpoint_ratio_ppm) {
        "approximately_linear"
    } else if endpoint_ratio_ppm > 1_100_000 {
        "superlinear"
    } else {
        "sublinear_or_saturating"
    };
    Ok(obj(vec![
        ("dimension", jstr(dimension)),
        ("x_name", jstr(x_name)),
        ("y_metric", jstr(y_metric)),
        ("rows", Json::Arr(json_rows)),
        ("endpoint_slope_units_ppm_per_unit", ji(slope_ppm)),
        ("endpoint_growth_ratio_vs_x_ppm", ju(endpoint_ratio_ppm)),
        ("local_slope_ratio_ppm", ju(local_slope_ratio_ppm)),
        ("classification", jstr(classification)),
        ("note", jstr(note)),
    ]))
}

fn dag_series_rows(
    entries: &[(u64, CanonicalDag, NodeId)],
) -> MemResult<Vec<(u64, BTreeMap<String, u64>)>> {
    let mut rows = Vec::with_capacity(entries.len());
    for (x, dag, root) in entries {
        let summary = summarize_dag(dag, &[*root])?;
        rows.push((*x, dag_metrics_map(&summary)));
    }
    Ok(rows)
}

// ---------------------------------------------------------------------------
// Full deterministic report
// ---------------------------------------------------------------------------

pub const REPORT_SCHEMA: &str = "tekmerion.memory-efficiency/1";
pub const REPORT_TASK: &str = "T11.123";

fn methodology() -> Json {
    obj(vec![
        (
            "accounting",
            jstr(
                "Exact deterministic owned-byte accounting: size_of::<NodeData>() plus actual String.capacity() and children Vec capacity * size_of::<NodeId>() for each reachable unique node. Expanded baseline sums the same node bytes over the fully expanded tree (every occurrence). Excludes allocator metadata, HashMap bucket overhead and process RSS.",
            ),
        ),
        (
            "scope",
            jstr(
                "Rust-native prototype for T11.123.3/.4/.10/.11/.15/.16. Not wired into emitted HOL Light proofs and not on the native verdict path. No HOL Light/OCaml build, no proof consultation, no protected path, no network.",
            ),
        ),
        (
            "measured_vs_modeled",
            jstr(
                "All peak-live, sharing, snapshot and certificate numbers are measured structural accounting under the declared model. Space certificates are modeled upper bounds in the same accounting model, not measured process RSS and not HOL Light checker memory.",
            ),
        ),
        (
            "determinism",
            jstr(
                "No wall-clock time, timestamps, hostname or randomized values are included. Structural/byte counts are exact integers. Repeated runs must produce byte-identical JSON and report_digest_sha256.",
            ),
        ),
        (
            "constant_factor_vs_asymptotic",
            jstr(
                "Scaling series report integer endpoint slopes and growth-ratio classification with the same deterministic counting model; no timing claim is made.",
            ),
        ),
        (
            "no_hol_claim",
            jstr(
                "No emitted proof was refrozen, re-emitted, profiled or re-checked by this report; T11.123.9 remains the recorded emitter-side result.",
            ),
        ),
    ])
}

fn dag_sharing_section() -> MemResult<Json> {
    let (shared_dag, shared_root) = build_shared_dag(10)?;
    let shared = measure_dag(&shared_dag, &[shared_root])?;
    let (expanded_dag, expanded_root) = build_expanded_dag(7)?;
    let expanded = measure_dag(&expanded_dag, &[expanded_root])?;

    // Bounded interning + compaction of transient nodes.
    let mut bounded = CanonicalDag::new(16)?;
    let mut transient = Vec::new();
    for i in 0..256 {
        let (id, _) = bounded.intern(NodeKind::Atom, "transient", &format!("t{i}"), &[])?;
        transient.push(id);
    }
    let table_len_before_compact = bounded.table_len();
    let table_evictions = bounded.stats().table_evictions;
    let nodes_before_compact = bounded.len();
    let bytes_before_compact: u64 = bounded
        .node_ids()
        .filter_map(|id| bounded.get(id))
        .map(|n| n.own_bytes)
        .sum();
    let compaction = bounded.compact(&[transient[255]])?;

    // State snapshot roundtrip.
    let mut state = PersistentState::new();
    state.insert("root", shared_root)?;
    let bytes = shared_dag.encode_state_snapshot(&state)?;
    let (decoded_dag, decoded_state) = CanonicalDag::decode_state_snapshot(&bytes, 1024)?;
    let decoded_root = decoded_state.get("root");
    let roundtrip_ok = decoded_root
        .map(|id| {
            decoded_dag
                .node(id)
                .map(|node| {
                    node.desc
                        == shared_dag
                            .node(shared_root)
                            .map(|n| n.desc.clone())
                            .unwrap_or(node.desc.clone())
                })
                .unwrap_or(false)
        })
        .unwrap_or(false);

    Ok(obj(vec![
        ("shared_fixture", shared),
        ("expanded_baseline_fixture", expanded),
        (
            "bounded_interning",
            obj(vec![
                ("table_max_entries", ju(16)),
                ("interned_transient_nodes", ju(256)),
                ("table_len_after_interning", ju(table_len_before_compact as u64)),
                ("table_evictions", ju(table_evictions)),
                ("nodes_before_compaction", ju(nodes_before_compact as u64)),
                ("bytes_before_compaction", ju(bytes_before_compact)),
                ("nodes_after_compaction", ju(compaction.nodes_after)),
                ("bytes_after_compaction", ju(compaction.bytes_after)),
                ("orphan_nodes_removed", ju(compaction.orphan_nodes_removed)),
                ("table_len_after_compaction", ju(bounded.table_len() as u64)),
            ]),
        ),
        ("state_snapshot_bytes", ju(bytes.len() as u64)),
        ("state_snapshot_roundtrip_ok", jbool(roundtrip_ok)),
        (
            "baseline_is_exact_model",
            jbool(true),
        ),
        (
            "note",
            jstr(
                "shared_fixture shares one binary layer repeatedly; expanded_baseline_fixture builds a distinct-label tree with no sharing. Sharing ratios compare the same owned-byte accounting on each fixture.",
            ),
        ),
    ]))
}

fn liveness_section() -> MemResult<Json> {
    let workloads = vec![
        measure_dep_graph("chain_64", &DepGraph::chain(64, 256)?)?,
        measure_dep_graph("balanced_tree_d6", &DepGraph::balanced_tree(6, 256)?)?,
        measure_dep_graph("diamond", &DepGraph::diamond(512)?)?,
        measure_dep_graph("shared_fanout_8", &DepGraph::shared_fanout(8, 256)?)?,
        measure_dep_graph(
            "unbalanced_branches",
            &DepGraph::unbalanced_branch_pair(2, 64, 4, 1024)?,
        )?,
    ];
    Ok(obj(vec![
        ("workloads", Json::Arr(workloads)),
        (
            "definition",
            jstr(
                "last(v) = max_{u: v in deps(u)} position(u), extended to n-1 for outputs; M_peak = max_t sum_{v live at t} size(v). Streaming replay releases values after their last-use step.",
            ),
        ),
        (
            "note",
            jstr(
                "Peak live is compared with naive retention (nonzero allocated bytes retained to the end). All sizes are exact owned-byte accounting.",
            ),
        ),
    ]))
}

fn space_certificates_section() -> MemResult<Json> {
    let standard_graphs = vec![
        ("chain_64_size512", DepGraph::chain(64, 512)?),
        ("balanced_tree_d5_size512", DepGraph::balanced_tree(5, 512)?),
        ("diamond_size512", DepGraph::diamond(512)?),
        ("shared_fanout_8_size512", DepGraph::shared_fanout(8, 512)?),
    ];
    let mut standard = Vec::new();
    for (name, graph) in &standard_graphs {
        let plan = schedule_order(graph)?;
        let liveness = analyze_liveness(graph, &plan.order)?;
        let max_node = graph.nodes.iter().map(|n| n.size).max().unwrap_or(1).max(1);
        let bounds = ConstructorBounds {
            max_live_values: liveness.peak_live_nodes.max(1),
            node_term_size_bound: max_node,
            max_instructions: graph.len().max(1) as u64,
        };
        let cert = derive_space_certificate(graph, &plan.order, &bounds)?;
        let admission = super::liveness::admit_space_certificate(&cert, cert.measured_peak_bytes);
        standard.push(obj(vec![
            ("name", jstr(name)),
            ("measured_peak_bytes", ju(cert.measured_peak_bytes)),
            ("peak_live_bytes", ju(cert.peak_live_bytes)),
            ("certified_bound_bytes", ju(cert.certified_bound_bytes)),
            ("node_size_bound_bytes", ju(cert.node_size_bound_bytes)),
            (
                "abbreviation_overhead_bytes",
                ju(cert.abbreviation_overhead_bytes),
            ),
            ("tightness_ppm", ju(cert.tightness_ppm)),
            ("tightness_decimal", jstr(&ppm_decimal(cert.tightness_ppm))),
            ("within_2x", jbool(cert.within_2x)),
            ("admissible", jbool(cert.admissible)),
            ("admission_ok", jbool(admission.is_ok())),
            ("model", jstr(&cert.model)),
        ]));
    }

    // One intentionally loose declared-bound certificate to report tightness
    // loss honestly.
    let loose_graph = DepGraph::chain(64, 512)?;
    let loose_plan = schedule_order(&loose_graph)?;
    let loose_bounds = ConstructorBounds {
        max_live_values: 4,
        node_term_size_bound: 2048,
        max_instructions: 64,
    };
    let loose_cert =
        derive_declared_space_certificate(&loose_graph, &loose_plan.order, &loose_bounds)?;
    let loose_admission =
        super::liveness::admit_space_certificate(&loose_cert, loose_cert.measured_peak_bytes);
    let looser = vec![obj(vec![
        ("name", jstr("chain_64_size512_declared_4x_bound")),
        ("measured_peak_bytes", ju(loose_cert.measured_peak_bytes)),
        ("certified_bound_bytes", ju(loose_cert.certified_bound_bytes)),
        (
            "declared_node_term_size_bound",
            ju(loose_bounds.node_term_size_bound),
        ),
        ("tightness_ppm", ju(loose_cert.tightness_ppm)),
        ("tightness_decimal", jstr(&ppm_decimal(loose_cert.tightness_ppm))),
        ("within_2x", jbool(loose_cert.within_2x)),
        ("admissible", jbool(loose_cert.admissible)),
        ("admission_ok", jbool(loose_admission.is_ok())),
        ("model", jstr(&loose_cert.model)),
        (
            "honesty_note",
            jstr(
                "The declared bound is intentionally 4x the actual node size; tightness is below the 2x target. Admission still holds because measured <= certified.",
            ),
        ),
    ])];
    Ok(obj(vec![
        ("standard_workloads", Json::Arr(standard)),
        ("looser_workloads", Json::Arr(looser)),
        (
            "target",
            jstr("modeled certified bound >= measured peak and measured peak >= certified/2 (within 2x) on standard workloads"),
        ),
        (
            "scope",
            jstr("Rust-native prototype; not yet attached to emitted HOL Light proofs."),
        ),
    ]))
}

fn scheduler_section() -> MemResult<Json> {
    let mut fixtures = Vec::new();
    for (name, graph) in [
        (
            "unbalanced_branches",
            DepGraph::unbalanced_branch_pair(2, 64, 4, 1024)?,
        ),
        ("chain_64", DepGraph::chain(64, 256)?),
        ("balanced_tree_d5", DepGraph::balanced_tree(5, 256)?),
        ("diamond", DepGraph::diamond(512)?),
    ] {
        fixtures.push(measure_dep_graph(name, &graph)?);
    }
    let (dag, root) = build_unbalanced_canonical_dag()?;
    let summary = summarize_dag(&dag, &[root])?;
    let integration = obj(vec![
        ("name", jstr("unbalanced_canonical_dag")),
        ("nodes", ju(summary.plan.node_ids.len() as u64)),
        (
            "declaration_order_node_ids",
            Json::Arr(
                summary
                    .plan
                    .declaration_order
                    .iter()
                    .map(|id| ju(id.raw() as u64))
                    .collect(),
            ),
        ),
        (
            "planned_order_node_ids",
            Json::Arr(
                summary
                    .plan
                    .planned_order
                    .iter()
                    .map(|id| ju(id.raw() as u64))
                    .collect(),
            ),
        ),
        ("scheduler_method", jstr(&summary.plan.plan.method)),
        (
            "declaration_peak_bytes",
            ju(summary.plan.plan.declaration_peak_bytes),
        ),
        (
            "planned_peak_bytes",
            ju(summary.plan.plan.peak_live_bytes),
        ),
        (
            "reduction_ppm",
            ju(summary.plan.plan.reduction_ppm),
        ),
        (
            "integration",
            jstr(
                "plan_dag_evaluation builds the dependency graph from a canonical DAG, schedules it, replays the planned order with reclamation, and returns both declaration and planned NodeId orders.",
            ),
        ),
        (
            "emitted_ocaml_order_blocker",
            jstr(
                "Not integrated into emitted HOL Light/OCaml script order: T11.123.9 bridge/emitter work is an active WIP (tools/bridge_fwd_mont.ml) and must not be modified by this brief; re-emission/refreeze also needs separate authorization.",
            ),
        ),
    ]);
    Ok(obj(vec![
        ("fixtures", Json::Arr(fixtures)),
        ("dag_integration", integration),
        (
            "tie_break",
            jstr("Deterministic: candidate preference exact > sethi_ullman > greedy > declaration, strict lower peak only; children/nodes tie-break by ascending index."),
        ),
    ]))
}

fn constructor_gates_section(root: Option<&Path>) -> MemResult<Json> {
    let bounds = ConstructorBounds {
        max_live_values: 4,
        node_term_size_bound: 512,
        max_instructions: 64,
    };
    let pass_gate = check_constructor_gate(&bounds, 2048, 2, 512, 64)?;
    let fail_measured = bounds.declared_bound_bytes()? + 1;
    let fail_gate = check_constructor_gate(&bounds, fail_measured, 2, 512, 64)?;
    let fail_observed = check_constructor_gate(&bounds, 2048, 5, 512, 64)?;

    let mut anchors = Vec::new();
    if let Some(root) = root {
        for anchor in load_recorded_baselines(root) {
            let ladder = build_peak_ladder(&anchor)?;
            let baseline = super::liveness::RegressionBaseline {
                fixture: anchor.name.clone(),
                peak_bytes: anchor.baseline_bytes,
            };
            let at_1x = check_regression_gate(&baseline, anchor.baseline_bytes)?;
            let at_2x = check_regression_gate(&baseline, anchor.baseline_bytes.saturating_mul(2))?;
            let at_2x_plus_1 = check_regression_gate(
                &baseline,
                anchor.baseline_bytes.saturating_mul(2).saturating_add(1),
            )?;
            anchors.push(obj(vec![
                ("name", jstr(&anchor.name)),
                ("source_path", jstr(&anchor.source_path)),
                ("source_sha256", jstr(&anchor.source_sha256)),
                ("metric_path", jstr(&anchor.metric_path)),
                ("baseline_bytes", ju(anchor.baseline_bytes)),
                (
                    "rungs",
                    Json::Arr(
                        ladder
                            .rungs
                            .iter()
                            .map(|rung| {
                                obj(vec![
                                    ("multiplier", ju(rung.multiplier)),
                                    ("bytes", ju(rung.bytes)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "regression_gate_examples",
                    obj(vec![
                        ("at_1x_pass", jbool(at_1x.pass)),
                        ("at_2x_pass", jbool(at_2x.pass)),
                        ("at_2x_plus_1_pass", jbool(at_2x_plus_1.pass)),
                        ("at_2x_plus_1_reason", jstr(&at_2x_plus_1.reason)),
                    ]),
                ),
            ]));
        }
    }
    Ok(obj(vec![
        ("ladder_multipliers", Json::Arr(PEAK_LADDER_MULTIPLIERS.iter().map(|v| ju(*v)).collect())),
        (
            "anchor_policy",
            jstr(
                "Only baselines actually recorded in repository receipts are anchored (loaded from parsed.rss_summary.max_peak_bytes); no baseline is invented.",
            ),
        ),
        ("anchors", Json::Arr(anchors)),
        (
            "pass_example",
            obj(vec![
                ("measured_peak_bytes", ju(pass_gate.measured_peak_bytes)),
                ("declared_bound_bytes", ju(pass_gate.declared_bound_bytes)),
                ("pass", jbool(pass_gate.pass)),
                ("reason", jstr(&pass_gate.reason)),
            ]),
        ),
        (
            "fail_measured_example",
            obj(vec![
                ("measured_peak_bytes", ju(fail_gate.measured_peak_bytes)),
                ("declared_bound_bytes", ju(fail_gate.declared_bound_bytes)),
                ("pass", jbool(fail_gate.pass)),
                ("reason", jstr(&fail_gate.reason)),
            ]),
        ),
        (
            "fail_observed_example",
            obj(vec![
                ("observed_live_values", ju(fail_observed.observed_live_values)),
                ("declared_max_live_values", ju(bounds.max_live_values)),
                ("pass", jbool(fail_observed.pass)),
                ("reason", jstr(&fail_observed.reason)),
            ]),
        ),
    ]))
}

fn scaling_section() -> MemResult<Json> {
    let mut series = Vec::new();

    let limb_widths = [1usize, 2, 4, 8, 16, 32];
    let mut limb_entries = Vec::new();
    for width in limb_widths {
        let (dag, root) = build_limb_dag(width, 64)?;
        limb_entries.push((width as u64, dag, root));
    }
    series.push(build_series(
        "limb_width",
        "limb_width",
        "stored_bytes",
        dag_series_rows(&limb_entries)?,
        "Limb/carry chain with exact coefficient label at fixed 64-bit coefficient width.",
    )?);

    let instruction_counts = [8usize, 16, 32, 64, 128];
    let mut instruction_entries = Vec::new();
    for n in instruction_counts {
        let (dag, root) = build_instruction_dag(n)?;
        instruction_entries.push((n as u64, dag, root));
    }
    series.push(build_series(
        "instruction_node_count",
        "instructions",
        "stored_bytes",
        dag_series_rows(&instruction_entries)?,
        "Proof-step chain; one node per instruction plus an initial constant.",
    )?);

    let mut relationship_rows = Vec::new();
    for width in [1usize, 2, 4, 8, 16] {
        let graph = DepGraph::wide_fan_in(16, width, 256)?;
        let x = graph.total_edge_count();
        relationship_rows.push((x, dep_metrics_map(&graph)?));
    }
    series.push(build_series(
        "relationship_edge_count",
        "edges",
        "scheduled_peak_bytes",
        relationship_rows,
        "16 fan-in rows over a varying edge/relationship width; schedule chooses the minimum peak candidate.",
    )?);

    let depths = [4usize, 8, 12, 16];
    let mut depth_entries = Vec::new();
    for depth in depths {
        let (dag, root) = build_shared_dag(depth)?;
        depth_entries.push((depth as u64, dag, root));
    }
    let depth_rows = dag_series_rows(&depth_entries)?;
    series.push(build_series(
        "expression_depth_shared_stored",
        "depth",
        "stored_bytes",
        depth_rows.clone(),
        "Binary self-multiplying DAG with shared layer; stored bytes grow linearly with depth.",
    )?);
    series.push(build_series(
        "expression_depth_expanded_tree",
        "depth",
        "expanded_nodes",
        depth_rows,
        "Same shared DAG measured against its fully expanded tree baseline; expanded nodes grow exponentially.",
    )?);

    let bits = [32u64, 64, 128, 256, 512];
    let mut coeff_entries = Vec::new();
    for bit_len in bits {
        let (dag, root) = build_limb_dag(4, bit_len)?;
        coeff_entries.push((bit_len, dag, root));
    }
    series.push(build_series(
        "coefficient_bit_length",
        "coefficient_bits",
        "stored_bytes",
        dag_series_rows(&coeff_entries)?,
        "Four-limb chain carrying the exact decimal label of 2^bits - 1; stored bytes grow with coefficient digits.",
    )?);

    let mut system_rows = Vec::new();
    for nnz_per_row in [2usize, 4, 8, 12, 24] {
        let graph = build_linear_system_graph(24, 24, nnz_per_row, 256)?;
        let mut row = dep_metrics_map(&graph)?;
        row.insert("rows".into(), 24);
        row.insert("cols".into(), 24);
        row.insert("nnz".into(), (24 * nnz_per_row) as u64);
        row.insert(
            "density_ppm".into(),
            ((24 * nnz_per_row) as u64 * 1_000_000) / (24u64 * 24),
        );
        system_rows.push((nnz_per_row as u64, row));
    }
    series.push(build_series(
        "sparse_dense_system",
        "nnz_per_row",
        "scheduled_peak_bytes",
        system_rows,
        "Structural sparse/dense linear-system dependency DAG (24x24, 2..24 nonzeros per row). This is not an arithmetic solver benchmark; existing xcii733/xcii737 receipts cover the solver/tiered arithmetic paths.",
    )?);

    let mut nonlinear_entries = Vec::new();
    for degree in [2usize, 3, 4, 5, 6] {
        let (dag, root) = build_nonlinear_dag(degree)?;
        nonlinear_entries.push((degree as u64, dag, root));
    }
    series.push(build_series(
        "nonlinear_obligation_degree",
        "degree",
        "stored_bytes",
        dag_series_rows(&nonlinear_entries)?,
        "Structural product-obligation representation; not an actual HOL theorem or polynomial expansion.",
    )?);

    let mut inductive_entries = Vec::new();
    for depth in [4usize, 8, 16, 32] {
        let (dag, root) = build_inductive_dag(depth)?;
        inductive_entries.push((depth as u64, dag, root));
    }
    series.push(build_series(
        "inductive_obligation_depth",
        "induction_depth",
        "stored_bytes",
        dag_series_rows(&inductive_entries)?,
        "Structural inductive-step chain sharing one invariant node; not an actual HOL inductive proof.",
    )?);

    Ok(obj(vec![
        ("series", Json::Arr(series)),
        (
            "method",
            jstr(
                "Deterministic exact owned-byte/structural accounting; no wall-clock timing. Endpoint slope is (y_last-y_first)*1e6/(x_last-x_first) in units per million; growth ratio is (y_last/y_first)/(x_last/x_first)*1e6; local_slope_ratio_ppm compares the last local slope to the first local slope (linear ~1,000,000) so an affine intercept is not misclassified as sublinear.",
            ),
        ),
        (
            "honest_limit",
            jstr(
                "These are model workloads for Rust-native memory mechanisms, not measurements of stock HOL Light or emitted OCaml proofs.",
            ),
        ),
    ]))
}

fn get_path<'a>(value: &'a Json, path: &[&str]) -> Option<&'a Json> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current)
}

fn get_u64(value: &Json, path: &[&str]) -> Option<u64> {
    get_path(value, path).and_then(Json::as_u64)
}

fn get_u64_in(value: &Json, path: &[&str]) -> Option<u64> {
    get_u64(value, path)
}

fn push_pair(
    pairs: &mut Vec<Json>,
    mechanism: &str,
    obligation: &str,
    metric_kind: &str,
    unit: &str,
    baseline: u64,
    candidate: u64,
    status: &str,
    source: &str,
    note: &str,
) -> MemResult<()> {
    if baseline == 0 || candidate == 0 {
        return Err(MemError::new(
            "invalid-matched-pair",
            format!("{mechanism}: baseline/candidate must be positive"),
        ));
    }
    let ratio_ppm = baseline
        .checked_mul(1_000_000)
        .ok_or_else(|| MemError::new("pair-overflow", "matched ratio overflow"))?
        / candidate;
    let mut rungs = Vec::new();
    let mut highest = 0u64;
    for multiplier in [2u64, 10, 50, 100] {
        let achieved = ratio_ppm >= multiplier * 1_000_000;
        if achieved {
            highest = multiplier;
        }
        rungs.push(obj(vec![
            ("multiplier", ju(multiplier)),
            ("achieved", jbool(achieved)),
        ]));
    }
    let regression = check_regression_gate(
        &super::liveness::RegressionBaseline {
            fixture: obligation.to_string(),
            peak_bytes: baseline,
        },
        candidate,
    )?;
    let label = if highest >= 100 {
        "achieved-100x"
    } else if highest >= 50 {
        "achieved-50x"
    } else if highest >= 10 {
        "achieved-10x"
    } else if highest >= 2 {
        "achieved-2x"
    } else {
        "not-achieved-2x"
    };
    pairs.push(obj(vec![
        ("mechanism", jstr(mechanism)),
        ("matched_obligation", jstr(obligation)),
        ("metric_kind", jstr(metric_kind)),
        ("unit", jstr(unit)),
        ("baseline_measured", ju(baseline)),
        ("candidate_measured", ju(candidate)),
        ("ratio_ppm", ju(ratio_ppm)),
        ("ratio_decimal", jstr(&ppm_decimal(ratio_ppm))),
        ("target_rungs", Json::Arr(rungs)),
        ("highest_target_achieved", ju(highest)),
        ("status", jstr(label)),
        ("mechanism_status", jstr(status)),
        (
            "matched_regression_gate",
            obj(vec![
                ("pass", jbool(regression.pass)),
                ("reason", jstr(&regression.reason)),
                ("limit_bytes", ju(regression.limit_bytes)),
                ("ratio_ppm", ju(regression.ratio_ppm)),
            ]),
        ),
        ("rust_to_hol_pipeline", jstr("not-measured")),
        ("source", jstr(source)),
        ("note", jstr(note)),
    ]));
    Ok(())
}

fn target_ladder_section(
    dag_sharing: &Json,
    liveness: &Json,
    symbolic: &Json,
    proof_replay: &Json,
    shared_kernel: &Json,
    compact_arithmetic: &Json,
) -> MemResult<Json> {
    let mut pairs: Vec<Json> = Vec::new();

    // Same shared DAG measured against its own fully expanded tree baseline.
    if let (Some(stored), Some(expanded)) = (
        get_u64(dag_sharing, &["shared_fixture", "stored_bytes"]),
        get_u64(dag_sharing, &["shared_fixture", "expanded_bytes"]),
    ) {
        push_pair(
            &mut pairs,
            "hash-consed canonical DAG sharing",
            "dag_sharing.shared_fixture (same DAG vs its own expanded tree)",
            "stored_bytes",
            "bytes",
            expanded,
            stored,
            "implemented-native-measured",
            "dag_sharing.shared_fixture",
            "Baseline is the expanded_bytes value reported for the same fixture in the same report run.",
        )?;
    }

    // Liveness vs naive retention on the identical matched workload.
    if let Some(workloads) = get_path(liveness, &["workloads"]).and_then(Json::as_array) {
        for workload in workloads {
            let Some(name) = workload.get("name").and_then(Json::as_str) else {
                continue;
            };
            let Some(naive) = workload
                .get("naive_retention_peak_bytes")
                .and_then(Json::as_u64)
            else {
                continue;
            };
            let Some(live) = workload.get("peak_live_bytes").and_then(Json::as_u64) else {
                continue;
            };
            push_pair(
                &mut pairs,
                "mathematical liveness / dependency-aware reclamation",
                &format!("liveness.{name} (same workload, naive retention vs peak live)"),
                "peak_live_bytes",
                "bytes",
                naive,
                live,
                "implemented-native-measured",
                &format!("liveness.workloads[name={name}]"),
                "Baseline is naive_retention_peak_bytes on the same dependency graph.",
            )?;
        }
    }

    if let Some(naive) = get_u64(
        symbolic,
        &["compact_weighted_relationship", "naive_stored_bytes"],
    ) {
        if let Some(compact) = get_u64(
            symbolic,
            &["compact_weighted_relationship", "compact_stored_bytes"],
        ) {
            push_pair(
                &mut pairs,
                "compact weighted arithmetic relationship",
                "symbolic_sharing.compact_weighted_relationship (16 repetitions, coefficient 3)",
                "stored_bytes",
                "bytes",
                naive,
                compact,
                "implemented-native-prototype",
                "symbolic_sharing.compact_weighted_relationship",
                "Matched naive vs compact representation of the same weighted term.",
            )?;
        }
    }
    if let Some(expanded) = get_u64(symbolic, &["factored_product", "expanded_stored_bytes"]) {
        if let Some(factored) = get_u64(symbolic, &["factored_product", "factored_stored_bytes"]) {
            push_pair(
                &mut pairs,
                "factored product (no distribution over sums)",
                "symbolic_sharing.factored_product (a+b)*(c+d)",
                "stored_bytes",
                "bytes",
                expanded,
                factored,
                "implemented-native-prototype",
                "symbolic_sharing.factored_product",
                "Matched expanded vs factored representation of the same expression.",
            )?;
        }
    }
    if let Some(naive) = get_u64(symbolic, &["substitution", "naive_expanded_nodes"]) {
        if let Some(shared) = get_u64(symbolic, &["substitution", "shared_nodes"]) {
            push_pair(
                &mut pairs,
                "shared substitution",
                "symbolic_sharing.substitution (same substitution)",
                "nodes",
                "nodes",
                naive,
                shared,
                "implemented-native-prototype",
                "symbolic_sharing.substitution",
                "Matched node count; representation efficiency, not peak-memory bytes.",
            )?;
        }
    }
    if let Some(expanded) = get_u64(
        symbolic,
        &[
            "existing_expr_subst_hotspot",
            "depth10_term8",
            "output_nodes_after_subst",
        ],
    ) {
        if let Some(shared) = get_u64(
            symbolic,
            &[
                "existing_expr_subst_hotspot",
                "depth10_term8",
                "shared_substitution_unique_nodes",
            ],
        ) {
            push_pair(
                &mut pairs,
                "measured existing Expr::subst expansion hotspot vs shared substitution",
                "symbolic_sharing.existing_expr_subst_hotspot.depth10_term8",
                "nodes",
                "nodes",
                expanded,
                shared,
                "measured-defect-prototype-remedy",
                "symbolic_sharing.existing_expr_subst_hotspot.depth10_term8",
                "Existing Expr::subst was not edited; the shared substitution is the prototype remedy and this pair is not an emitter change.",
            )?;
        }
    }
    if let Some(full) = get_u64(
        proof_replay,
        &["compact_arithmetic_replay", "full_records_bytes_model"],
    ) {
        if let Some(streaming) = get_u64(
            proof_replay,
            &[
                "compact_arithmetic_replay",
                "streaming_retained_bytes_model",
            ],
        ) {
            push_pair(
                &mut pairs,
                "streaming compact certificate replay",
                "proof_replay.compact_arithmetic_replay (same width-8 certificate)",
                "stored_bytes",
                "bytes",
                full,
                streaming,
                "implemented-native-prototype",
                "proof_replay.compact_arithmetic_replay",
                "Retained-model bytes vs streaming retained-model bytes on the same certificate replay.",
            )?;
        }
    }
    if let Some(certs) =
        get_path(proof_replay, &["native_certificate_replay"]).and_then(Json::as_array)
    {
        for cert in certs {
            if cert.get("name").and_then(Json::as_str) != Some("chain_64_valid") {
                continue;
            }
            if let (Some(retained), Some(frontier)) = (
                cert.get("retained_peak_live_bytes").and_then(Json::as_u64),
                cert.get("frontier_peak_live_bytes").and_then(Json::as_u64),
            ) {
                push_pair(
                    &mut pairs,
                    "frontier certificate replay",
                    "proof_replay.native_certificate_replay[chain_64_valid]",
                    "peak_live_bytes",
                    "bytes",
                    retained,
                    frontier,
                    "implemented-native-prototype",
                    "proof_replay.native_certificate_replay",
                    "Retained vs frontier replay on the same valid chain certificate.",
                )?;
            }
        }
    }
    if let Some(native) = get_u64(
        shared_kernel,
        &["sharing_stress", "native_model_retained_bytes"],
    ) {
        if let Some(shared) = get_u64(
            shared_kernel,
            &["sharing_stress", "shared_arena_bytes_with_table"],
        ) {
            push_pair(
                &mut pairs,
                "shared hash-consed term arena",
                "shared_kernel.sharing_stress (same 64-step stress trace)",
                "retained_bytes",
                "bytes",
                native,
                shared,
                "implemented-native-prototype-not-verdict-path",
                "shared_kernel.sharing_stress",
                "Same five-rule certificate calculus; prototype not on the verdict path.",
            )?;
        }
    }
    if let Some(before) = get_u64(compact_arithmetic, &["delayed_rational", "den_bits_before"]) {
        if let Some(after) = get_u64(compact_arithmetic, &["delayed_rational", "den_bits_after"]) {
            push_pair(
                &mut pairs,
                "delayed rational normalisation",
                "compact_arithmetic.delayed_rational.denominator_bits (24 terms)",
                "representation_bits",
                "bits",
                before,
                after,
                "implemented-native-prototype",
                "compact_arithmetic.delayed_rational",
                "Representation bit-width efficiency, not a peak-memory byte measurement.",
            )?;
        }
    }

    let summary = |rung: u64| -> i64 {
        pairs
            .iter()
            .filter(|p| {
                p.get("highest_target_achieved")
                    .and_then(Json::as_u64)
                    .unwrap_or(0)
                    >= rung
            })
            .count() as i64
    };
    Ok(obj(vec![
        ("targets", Json::Arr(vec![ju(2), ju(10), ju(50), ju(100)])),
        (
            "method",
            jstr(
                "Every pair is read from the same measured report run on matched equivalent obligations; no baseline is invented. ratio_ppm = baseline_measured * 1,000,000 / candidate_measured. Rungs label achieved vs not achieved; node/bit representation pairs are not peak-memory byte claims.",
            ),
        ),
        (
            "pairs",
            Json::Arr(pairs.clone()),
        ),
        (
            "summary",
            obj(vec![
                ("pairs_total", ji(pairs.len() as i64)),
                ("achieved_2x", ji(summary(2))),
                ("achieved_10x", ji(summary(10))),
                ("achieved_50x", ji(summary(50))),
                ("achieved_100x", ji(summary(100))),
                (
                    "peak_memory_pairs",
                    ji(pairs
                        .iter()
                        .filter(|p| {
                            matches!(
                                p.get("metric_kind").and_then(Json::as_str),
                                Some("peak_live_bytes" | "stored_bytes" | "retained_bytes")
                            )
                        })
                        .count() as i64),
                ),
                (
                    "representation_only_pairs",
                    ji(pairs
                        .iter()
                        .filter(|p| {
                            matches!(
                                p.get("metric_kind").and_then(Json::as_str),
                                Some("nodes" | "representation_bits")
                            )
                        })
                        .count() as i64),
                ),
            ]),
        ),
        (
            "hol_pipeline",
            obj(vec![
                ("measured", jbool(false)),
                (
                    "claim",
                    jstr("none: no emitted HOL Light/OCaml proof was measured for these mechanisms"),
                ),
                (
                    "statement",
                    jstr(
                        "Native Rust prototype/implementation gains are not claimed to survive the Rust-to-HOL pipeline. Existing anchored HOL receipts in constructor_gates remain baselines only; no HOL memory improvement is claimed.",
                    ),
                ),
            ]),
        ),
        (
            "honest_limits",
            jstr(
                "All ratios are under the declared structural/owned-byte accounting model; allocator metadata, OCaml runtime and stock HOL Light kernel memory are excluded. Negative or small ratios are reported as measured.",
            ),
        ),
    ]))
}

fn programme_status() -> Json {
    let rows = vec![
        ("T11.123.3", "implemented-native-measured", "src/tools/memory_efficiency/dag.rs: canonical hash-consed DAG, compact NodeId, persistent state, bounded interning/compaction, compact snapshot, certified transformations, exact accounting; tests and report rows present."),
        ("T11.123.4", "implemented-native-measured", "src/tools/memory_efficiency/liveness.rs: last-use, peak live state, minimum frontier, streaming reclamation replay, bounded cache, phase arena; tests and report rows present."),
        ("T11.123.5", "implemented-native-prototype", "src/tools/memory_efficiency/arithmetic.rs: adaptive sparse/dense exact matrices, checked i128 arithmetic with ExactInt promotion, delayed rationals, Bareiss fraction-free elimination, modular CRT reconstruction verified against exact determinant, scratch reuse, and reuse of existing linear/compact certificates. Not on the verdict path; existing xcii733/xcii737 benches remain."),
        ("T11.123.6", "implemented-native-prototype", "src/tools/memory_efficiency/symbolic.rs: shared CanonicalDag expressions, lazy/explicit substitutions over shared COW environments, memoised certified normalisation, bounded equality saturation, factored forms, compact weighted relationships, semantic evaluation equivalence, and a measured existing Expr::subst repeated-expansion hotspot (not edited). No emitter fix claimed."),
        ("T11.123.7", "implemented-native-prototype", "src/tools/memory_efficiency/replay.rs: frontier vs retained five-rule certificate replay agreeing with native::check, dependency-aware step ordering + space certificates, compact arithmetic certificate replay, and proof_object frontier/retained replay on valid and spliced fixtures through the existing public API. Emitted HOL construction not changed."),
        ("T11.123.8", "exact-blocker", "Profiling stock HOL Light/OCaml requires a HOL Light build/profile run not authorized/performed in this brief; existing Stage 0 receipt t11_123_1-tomont-memory-diagnosis.md is the recorded evidence."),
        ("T11.123.9", "blocked-active-wip", "tools/bridge_fwd_mont.ml and related root-elimination WIP must not be modified by this brief; no emitted-answer refreeze/re-emission was performed. Existing T11.123.9 receipt remains the recorded result."),
        ("T11.123.10", "implemented-native-prototype", "Modeled space certificate derivation and fail-closed admission gate in Rust; tightness measured on native workloads. Explicitly not wired to emitted HOL Light proofs and not a process-RSS bound."),
        ("T11.123.11", "implemented-native-rust-path-partial-emitted", "Sethi-Ullman/greedy/exact scheduler integrated into the Rust DAG planning/replay path and tested; emitted OCaml script order integration is blocked by the active T11.123.9 WIP and refreeze authorization."),
        ("T11.123.12", "exact-blocker", "Reflective arithmetic inside stock HOL Light requires a formal HOL soundness proof and stock-HOL integration resources outside this brief; not attempted and not claimed."),
        ("T11.123.13", "implemented-native-prototype-not-verdict-path", "src/tools/memory_efficiency/shared_kernel.rs: hash-consed shared-term arena prototype checking the same five-rule Certificate calculus (bitblast delegates to existing bitblast/LRAT primitives), with corpus agreement tests vs native::check and sharing/bounded-interning measurements. Not on the verdict path, not in the trusted base, no admission integration; stock-HOL agreement remains open."),
        ("T11.123.14", "exact-blocker", "Protected upstream human proofs were not opened; beating human proofs requires an authorized jailed resource-comparison protocol/run, which is not possible here."),
        ("T11.123.15", "implemented-native-deterministic", "Deterministic native benchmark corpus/report with limb width, node/instruction count, relationship/edges, expression depth, coefficient bits, sparse/dense structural systems, nonlinear/inductive structural obligations and slopes; tests regenerate/check digest."),
        ("T11.123.16", "implemented-native-gates-anchors", "Constructor bound formula, pass/fail gates, anchored 2x/5x/10x/25x/50x/100x ladder from actually recorded receipt values, and >2x regression refusal gate; tests cover pass/fail."),
        ("T11.123.17", "implemented-literature-ledger", "research/receipts/t11_123_17-literature-ledger.md records fetched sources, access status including 404/empty searches, and an ordered task ledger with honest statuses."),
    ];
    Json::Arr(
        rows.into_iter()
            .map(|(item, status, note)| {
                obj(vec![
                    ("item", jstr(item)),
                    ("status", jstr(status)),
                    ("note", jstr(note)),
                ])
            })
            .collect(),
    )
}

/// Build the complete deterministic report. `root` is used only to locate the
/// recorded receipt files for baseline anchoring; no value is invented when a
/// file is absent.
pub fn run_benchmark(root: Option<&Path>) -> MemResult<Json> {
    let dag_sharing = dag_sharing_section()?;
    let liveness = liveness_section()?;
    let space_certificates = space_certificates_section()?;
    let scheduler = scheduler_section()?;
    let constructor_gates = constructor_gates_section(root)?;
    let scaling = scaling_section()?;
    let compact_arithmetic = super::arithmetic::report_section()?;
    let symbolic_sharing = super::symbolic::report_section()?;
    let proof_replay = super::replay::report_section()?;
    let shared_kernel = super::shared_kernel::report_section()?;
    let target_ladder = target_ladder_section(
        &dag_sharing,
        &liveness,
        &symbolic_sharing,
        &proof_replay,
        &shared_kernel,
        &compact_arithmetic,
    )?;
    let mut report = obj(vec![
        ("schema", jstr(REPORT_SCHEMA)),
        ("task", jstr(REPORT_TASK)),
        ("methodology", methodology()),
        ("dag_sharing", dag_sharing),
        ("liveness", liveness),
        ("space_certificates", space_certificates),
        ("scheduler", scheduler),
        ("constructor_gates", constructor_gates),
        ("scaling", scaling),
        ("compact_arithmetic", compact_arithmetic),
        ("symbolic_sharing", symbolic_sharing),
        ("proof_replay", proof_replay),
        ("shared_kernel", shared_kernel),
        ("target_ladder", target_ladder),
        ("programme_status", programme_status()),
    ]);
    let digest = sha256::hex(json::encode(&report).as_bytes());
    if let Json::Obj(map) = &mut report {
        map.insert("report_digest_sha256".to_string(), jstr(&digest));
    }
    Ok(report)
}

// ---------------------------------------------------------------------------
// Deterministic Markdown rendering
// ---------------------------------------------------------------------------

fn scalar_text(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "null".to_string(),
        Some(Json::Bool(b)) => b.to_string(),
        Some(Json::Int(v)) => v.to_string(),
        Some(Json::UInt(v)) => v.to_string(),
        Some(Json::Num(v)) => format!("{v}"),
        Some(Json::Str(s)) => s.clone(),
        Some(Json::Arr(items)) => format!("[{} items]", items.len()),
        Some(Json::Obj(items)) => format!("{{{} keys}}", items.len()),
    }
}

fn field<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

fn markdown_table(rows: &[Vec<String>], headers: &[&str]) -> String {
    let mut out = String::new();
    out.push_str("| ");
    out.push_str(&headers.join(" | "));
    out.push_str(" |\n");
    out.push_str("| ");
    out.push_str(
        &headers
            .iter()
            .map(|_| "---")
            .collect::<Vec<_>>()
            .join(" | "),
    );
    out.push_str(" |\n");
    for row in rows {
        out.push_str("| ");
        out.push_str(&row.join(" | "));
        out.push_str(" |\n");
    }
    out
}

fn markdown_flat_section(out: &mut String, section: &Json, skip: &[&str]) {
    if let Some(map) = section.as_obj() {
        for (key, value) in map {
            if skip.contains(&key.as_str()) {
                continue;
            }
            match value {
                Json::Obj(inner) => {
                    out.push_str(&format!("- `{}`:\n", key));
                    for (inner_key, inner_value) in inner {
                        out.push_str(&format!(
                            "  - `{}`: {}\n",
                            inner_key,
                            scalar_text(Some(inner_value))
                        ));
                    }
                }
                Json::Arr(items) => {
                    out.push_str(&format!("- `{}`: [{} items]\n", key, items.len()));
                }
                _ => out.push_str(&format!("- `{}`: {}\n", key, scalar_text(Some(value)))),
            }
        }
    }
}

pub fn render_markdown(report: &Json) -> String {
    let mut out = String::new();
    out.push_str("# T11.123 memory-efficiency native benchmark report\n\n");
    out.push_str(&format!(
        "- Schema: `{}`\n- Task: `{}`\n- Report digest: `{}`\n\n",
        scalar_text(field(report, "schema")),
        scalar_text(field(report, "task")),
        scalar_text(field(report, "report_digest_sha256")),
    ));
    out.push_str("## Methodology\n\n");
    if let Some(methodology) = field(report, "methodology").and_then(Json::as_obj) {
        for (key, value) in methodology {
            out.push_str(&format!("- `{}`: {}\n", key, scalar_text(Some(value))));
        }
    }
    out.push_str("\n## DAG sharing (T11.123.3)\n\n");
    if let Some(section) = field(report, "dag_sharing") {
        let mut rows = Vec::new();
        for key in ["shared_fixture", "expanded_baseline_fixture"] {
            if let Some(item) = field(section, key) {
                rows.push(vec![
                    key.to_string(),
                    scalar_text(field(item, "unique_nodes")),
                    scalar_text(field(item, "expanded_nodes")),
                    scalar_text(field(item, "stored_bytes")),
                    scalar_text(field(item, "expanded_bytes")),
                    scalar_text(field(item, "sharing_ratio_ppm")),
                    scalar_text(field(item, "snapshot_bytes")),
                ]);
            }
        }
        out.push_str(&markdown_table(
            &rows,
            &[
                "fixture",
                "unique_nodes",
                "expanded_nodes",
                "stored_bytes",
                "expanded_bytes",
                "sharing_ppm",
                "snapshot_bytes",
            ],
        ));
        if let Some(bounded) = field(section, "bounded_interning") {
            out.push_str("\nBounded interning/compaction:\n\n");
            for (key, value) in bounded.as_obj().into_iter().flatten() {
                out.push_str(&format!("- `{}`: {}\n", key, scalar_text(Some(value))));
            }
        }
        out.push_str(&format!(
            "\n- state_snapshot_bytes: {}\n- state_snapshot_roundtrip_ok: {}\n- note: {}\n",
            scalar_text(field(section, "state_snapshot_bytes")),
            scalar_text(field(section, "state_snapshot_roundtrip_ok")),
            scalar_text(field(section, "note")),
        ));
    }

    out.push_str("\n## Liveness and bounded live state (T11.123.4)\n\n");
    if let Some(section) = field(report, "liveness") {
        let mut rows = Vec::new();
        for item in field(section, "workloads")
            .and_then(Json::as_array)
            .unwrap_or(&[])
        {
            rows.push(vec![
                scalar_text(field(item, "name")),
                scalar_text(field(item, "nodes")),
                scalar_text(field(item, "edges")),
                scalar_text(field(item, "peak_live_bytes")),
                scalar_text(field(item, "naive_retention_peak_bytes")),
                scalar_text(field(item, "peak_reduction_ppm")),
                scalar_text(field(item, "declaration_peak_bytes")),
                scalar_text(field(item, "scheduled_peak_bytes")),
                scalar_text(field(item, "scheduler_reduction_ppm")),
                scalar_text(field(item, "frontier_min_bytes")),
            ]);
        }
        out.push_str(&markdown_table(
            &rows,
            &[
                "workload",
                "nodes",
                "edges",
                "peak_live_bytes",
                "naive_retained_bytes",
                "peak_reduction_ppm",
                "declaration_peak",
                "scheduled_peak",
                "scheduler_reduction_ppm",
                "frontier_min_bytes",
            ],
        ));
        out.push_str(&format!(
            "\n- definition: {}\n- note: {}\n",
            scalar_text(field(section, "definition")),
            scalar_text(field(section, "note")),
        ));
    }

    out.push_str("\n## Space certificates (T11.123.10)\n\n");
    if let Some(section) = field(report, "space_certificates") {
        let mut rows = Vec::new();
        for key in ["standard_workloads", "looser_workloads"] {
            for item in field(section, key).and_then(Json::as_array).unwrap_or(&[]) {
                rows.push(vec![
                    scalar_text(field(item, "name")),
                    scalar_text(field(item, "measured_peak_bytes")),
                    scalar_text(field(item, "certified_bound_bytes")),
                    scalar_text(field(item, "tightness_decimal")),
                    scalar_text(field(item, "within_2x")),
                    scalar_text(field(item, "admissible")),
                    scalar_text(field(item, "admission_ok")),
                ]);
            }
        }
        out.push_str(&markdown_table(
            &rows,
            &[
                "workload",
                "measured_peak_bytes",
                "certified_bound_bytes",
                "tightness",
                "within_2x",
                "admissible",
                "admission_ok",
            ],
        ));
        out.push_str(&format!(
            "\n- target: {}\n- scope: {}\n",
            scalar_text(field(section, "target")),
            scalar_text(field(section, "scope")),
        ));
    }

    out.push_str("\n## Pebbling scheduler (T11.123.11)\n\n");
    if let Some(section) = field(report, "scheduler") {
        let mut rows = Vec::new();
        for item in field(section, "fixtures")
            .and_then(Json::as_array)
            .unwrap_or(&[])
        {
            rows.push(vec![
                scalar_text(field(item, "name")),
                scalar_text(field(item, "nodes")),
                scalar_text(field(item, "declaration_peak_bytes")),
                scalar_text(field(item, "scheduled_peak_bytes")),
                scalar_text(field(item, "scheduler_method")),
                scalar_text(field(item, "scheduler_reduction_ppm")),
            ]);
        }
        out.push_str(&markdown_table(
            &rows,
            &[
                "fixture",
                "nodes",
                "declaration_peak_bytes",
                "scheduled_peak_bytes",
                "method",
                "reduction_ppm",
            ],
        ));
        if let Some(integration) = field(section, "dag_integration") {
            out.push_str(&format!(
                "\n- DAG integration ({}) method={} declaration_peak={} planned_peak={} reduction_ppm={}\n- blocker: {}\n",
                scalar_text(field(integration, "name")),
                scalar_text(field(integration, "scheduler_method")),
                scalar_text(field(integration, "declaration_peak_bytes")),
                scalar_text(field(integration, "planned_peak_bytes")),
                scalar_text(field(integration, "reduction_ppm")),
                scalar_text(field(integration, "emitted_ocaml_order_blocker")),
            ));
        }
    }

    out.push_str("\n## Constructor bounds, gates and anchored ladder (T11.123.16)\n\n");
    if let Some(section) = field(report, "constructor_gates") {
        out.push_str(&format!(
            "- ladder multipliers: {}\n- anchor policy: {}\n",
            scalar_text(field(section, "ladder_multipliers")),
            scalar_text(field(section, "anchor_policy")),
        ));
        if let Some(anchors) = field(section, "anchors").and_then(Json::as_array) {
            if anchors.is_empty() {
                out.push_str("- anchors: none loaded (recorded receipt files absent)\n");
            }
            for anchor in anchors {
                out.push_str(&format!(
                    "\n### Anchor: {}\n\n- source: `{}`\n- source_sha256: `{}`\n- metric: `{}`\n- baseline_bytes: {}\n",
                    scalar_text(field(anchor, "name")),
                    scalar_text(field(anchor, "source_path")),
                    scalar_text(field(anchor, "source_sha256")),
                    scalar_text(field(anchor, "metric_path")),
                    scalar_text(field(anchor, "baseline_bytes")),
                ));
                let mut rows = Vec::new();
                for rung in field(anchor, "rungs")
                    .and_then(Json::as_array)
                    .unwrap_or(&[])
                {
                    rows.push(vec![
                        scalar_text(field(rung, "multiplier")),
                        scalar_text(field(rung, "bytes")),
                    ]);
                }
                out.push_str(&markdown_table(&rows, &["multiplier", "bytes"]));
                if let Some(gate) = field(anchor, "regression_gate_examples") {
                    out.push_str(&format!(
                        "\nRegression gate: at_1x_pass={} at_2x_pass={} at_2x_plus_1_pass={} reason={}\n",
                        scalar_text(field(gate, "at_1x_pass")),
                        scalar_text(field(gate, "at_2x_pass")),
                        scalar_text(field(gate, "at_2x_plus_1_pass")),
                        scalar_text(field(gate, "at_2x_plus_1_reason")),
                    ));
                }
            }
        }
        for key in [
            "pass_example",
            "fail_measured_example",
            "fail_observed_example",
        ] {
            if let Some(example) = field(section, key) {
                out.push_str(&format!(
                    "\n- {}: pass={} reason={} measured_peak_bytes={} declared_bound_bytes={}\n",
                    key,
                    scalar_text(field(example, "pass")),
                    scalar_text(field(example, "reason")),
                    scalar_text(field(example, "measured_peak_bytes")),
                    scalar_text(field(example, "declared_bound_bytes")),
                ));
            }
        }
    }

    out.push_str("\n## Memory-scaling benchmark (T11.123.15)\n\n");
    if let Some(section) = field(report, "scaling") {
        if let Some(series) = field(section, "series").and_then(Json::as_array) {
            for item in series {
                out.push_str(&format!(
                    "### {} (`y={}`, `x={}`)\n\n- classification: {}\n- endpoint_slope_ppm_per_unit: {}\n- endpoint_growth_ratio_vs_x_ppm: {}\n\n",
                    scalar_text(field(item, "dimension")),
                    scalar_text(field(item, "y_metric")),
                    scalar_text(field(item, "x_name")),
                    scalar_text(field(item, "classification")),
                    scalar_text(field(item, "endpoint_slope_units_ppm_per_unit")),
                    scalar_text(field(item, "endpoint_growth_ratio_vs_x_ppm")),
                ));
                let rows = field(item, "rows").and_then(Json::as_array).unwrap_or(&[]);
                let mut columns: Vec<String> = vec!["x".into()];
                let mut keys: BTreeSet<String> = BTreeSet::new();
                for row in rows {
                    if let Some(map) = row.as_obj() {
                        for key in map.keys() {
                            if key != "x" {
                                keys.insert(key.clone());
                            }
                        }
                    }
                }
                for key in &keys {
                    columns.push(key.clone());
                }
                let mut table_rows = Vec::new();
                for row in rows {
                    let mut cells = Vec::new();
                    for column in &columns {
                        cells.push(scalar_text(field(row, column)));
                    }
                    table_rows.push(cells);
                }
                let headers: Vec<&str> = columns.iter().map(String::as_str).collect();
                out.push_str(&markdown_table(&table_rows, &headers));
                out.push('\n');
            }
        }
        out.push_str(&format!(
            "- method: {}\n- honest_limit: {}\n",
            scalar_text(field(section, "method")),
            scalar_text(field(section, "honest_limit")),
        ));
    }

    out.push_str("\n## Compact exact arithmetic (T11.123.5)\n\n");
    if let Some(section) = field(report, "compact_arithmetic") {
        if let Some(adaptive) = field(section, "adaptive_matrices") {
            let mut rows = Vec::new();
            for key in ["sparse_band_12x12", "denser_12x12"] {
                if let Some(item) = field(adaptive, key) {
                    rows.push(vec![
                        key.to_string(),
                        scalar_text(field(item, "representation")),
                        scalar_text(field(item, "nnz")),
                        scalar_text(field(item, "logical_bytes")),
                        scalar_text(field(item, "allocated_bytes")),
                        scalar_text(field(item, "dense_allocated_bytes")),
                        scalar_text(field(item, "sparse_soa_allocated_bytes")),
                        scalar_text(field(item, "matvec_terms")),
                        scalar_text(field(item, "matvec_matches_dense")),
                    ]);
                }
            }
            out.push_str(&markdown_table(
                &rows,
                &[
                    "workload",
                    "representation",
                    "nnz",
                    "logical_bytes",
                    "allocated_bytes",
                    "dense_allocated_bytes",
                    "sparse_soa_allocated_bytes",
                    "matvec_terms",
                    "matvec_matches_dense",
                ],
            ));
            out.push('\n');
        }
        markdown_flat_section(&mut out, section, &["adaptive_matrices", "tier_int"]);
        if let Some(tier) = field(section, "tier_int") {
            out.push_str(&format!(
                "- tier_int: native={} big={} promotion_tested={}\n",
                scalar_text(field(tier, "native_type")),
                scalar_text(field(tier, "big_type")),
                scalar_text(field(tier, "promotion_tested")),
            ));
        }
    }

    out.push_str("\n## Symbolic expression sharing and factoring (T11.123.6)\n\n");
    if let Some(section) = field(report, "symbolic_sharing") {
        if let Some(depths) =
            field(section, "shared_expression_depth_scaling").and_then(Json::as_array)
        {
            let mut rows = Vec::new();
            for item in depths {
                rows.push(vec![
                    scalar_text(field(item, "depth")),
                    scalar_text(field(item, "shared_nodes")),
                    scalar_text(field(item, "shared_stored_bytes")),
                    scalar_text(field(item, "naive_expanded_nodes")),
                    scalar_text(field(item, "naive_expanded_bytes")),
                    scalar_text(field(item, "semantic_equal")),
                ]);
            }
            out.push_str(&markdown_table(
                &rows,
                &[
                    "depth",
                    "shared_nodes",
                    "shared_stored_bytes",
                    "naive_expanded_nodes",
                    "naive_expanded_bytes",
                    "semantic_equal",
                ],
            ));
            out.push('\n');
        }
        markdown_flat_section(
            &mut out,
            section,
            &["shared_expression_depth_scaling", "scope"],
        );
        out.push_str(&format!(
            "- scope: {}\n",
            scalar_text(field(section, "scope"))
        ));
    }

    out.push_str("\n## Proof construction and certificate replay (T11.123.7)\n\n");
    if let Some(section) = field(report, "proof_replay") {
        if let Some(cases) = field(section, "native_certificate_replay").and_then(Json::as_array) {
            let mut rows = Vec::new();
            for item in cases {
                rows.push(vec![
                    scalar_text(field(item, "name")),
                    scalar_text(field(item, "steps")),
                    scalar_text(field(item, "authoritative_accepted")),
                    scalar_text(field(item, "frontier_accepted")),
                    scalar_text(field(item, "frontier_peak_live_terms")),
                    scalar_text(field(item, "retained_peak_live_terms")),
                    scalar_text(field(item, "agreement")),
                    scalar_text(field(item, "scheduler_method")),
                    scalar_text(field(item, "scheduler_reduction_ppm")),
                    scalar_text(field(item, "space_within_2x")),
                ]);
            }
            out.push_str(&markdown_table(
                &rows,
                &[
                    "fixture",
                    "steps",
                    "authoritative_accepted",
                    "frontier_accepted",
                    "frontier_peak_live_terms",
                    "retained_peak_live_terms",
                    "agreement",
                    "scheduler_method",
                    "scheduler_reduction_ppm",
                    "space_within_2x",
                ],
            ));
            out.push('\n');
        }
        if let Some(cases) = field(section, "proof_object_replay").and_then(Json::as_array) {
            let mut rows = Vec::new();
            for item in cases {
                rows.push(vec![
                    scalar_text(field(item, "name")),
                    scalar_text(field(item, "nodes")),
                    scalar_text(field(item, "frontier_accepted")),
                    scalar_text(field(item, "frontier_peak_live_nodes")),
                    scalar_text(field(item, "retained_accepted")),
                    scalar_text(field(item, "retained_peak_live_nodes")),
                    scalar_text(field(item, "modes_agree")),
                    scalar_text(field(item, "statements_match")),
                ]);
            }
            out.push_str(&markdown_table(
                &rows,
                &[
                    "proof_object",
                    "nodes",
                    "frontier_accepted",
                    "frontier_peak_live_nodes",
                    "retained_accepted",
                    "retained_peak_live_nodes",
                    "modes_agree",
                    "statements_match",
                ],
            ));
            out.push('\n');
        }
        markdown_flat_section(
            &mut out,
            section,
            &["native_certificate_replay", "proof_object_replay", "scope"],
        );
        out.push_str(&format!(
            "- scope: {}\n",
            scalar_text(field(section, "scope"))
        ));
    }

    out.push_str("\n## Second memory kernel prototype (T11.123.13)\n\n");
    if let Some(section) = field(report, "shared_kernel") {
        if let Some(cases) = field(section, "corpus").and_then(Json::as_array) {
            let mut rows = Vec::new();
            for item in cases {
                rows.push(vec![
                    scalar_text(field(item, "name")),
                    scalar_text(field(item, "native_accepted")),
                    scalar_text(field(item, "shared_accepted")),
                    scalar_text(field(item, "agreement")),
                    scalar_text(field(item, "proposition_matches")),
                    scalar_text(field(item, "arena_nodes")),
                    scalar_text(field(item, "native_retained_term_bytes_model")),
                    scalar_text(field(item, "arena_allocated_bytes")),
                ]);
            }
            out.push_str(&markdown_table(
                &rows,
                &[
                    "case",
                    "native_accepted",
                    "shared_accepted",
                    "agreement",
                    "proposition_matches",
                    "arena_nodes",
                    "native_retained_term_bytes_model",
                    "arena_allocated_bytes",
                ],
            ));
            out.push('\n');
        }
        markdown_flat_section(
            &mut out,
            section,
            &["corpus", "authoritative_path", "soundness_and_trusted_base"],
        );
        out.push_str(&format!(
            "- authoritative_path: {}\n- soundness_and_trusted_base: {}\n",
            scalar_text(field(section, "authoritative_path")),
            scalar_text(field(section, "soundness_and_trusted_base")),
        ));
    }

    out.push_str("\n## Matched target-ladder assessment (T11.122.3)\n\n");
    if let Some(section) = field(report, "target_ladder") {
        out.push_str(&format!(
            "- method: {}\n",
            scalar_text(field(section, "method"))
        ));
        if let Some(summary) = field(section, "summary") {
            out.push_str(&format!(
                "- summary: pairs={} achieved_2x={} achieved_10x={} achieved_50x={} achieved_100x={} peak_memory_pairs={} representation_only_pairs={}\n",
                scalar_text(field(summary, "pairs_total")),
                scalar_text(field(summary, "achieved_2x")),
                scalar_text(field(summary, "achieved_10x")),
                scalar_text(field(summary, "achieved_50x")),
                scalar_text(field(summary, "achieved_100x")),
                scalar_text(field(summary, "peak_memory_pairs")),
                scalar_text(field(summary, "representation_only_pairs")),
            ));
        }
        if let Some(pairs) = field(section, "pairs").and_then(Json::as_array) {
            let mut rows = Vec::new();
            for pair in pairs {
                rows.push(vec![
                    scalar_text(field(pair, "mechanism")),
                    scalar_text(field(pair, "metric_kind")),
                    scalar_text(field(pair, "unit")),
                    scalar_text(field(pair, "baseline_measured")),
                    scalar_text(field(pair, "candidate_measured")),
                    scalar_text(field(pair, "ratio_decimal")),
                    scalar_text(field(pair, "highest_target_achieved")),
                    scalar_text(field(pair, "status")),
                    scalar_text(field(pair, "mechanism_status")),
                    scalar_text(field(pair, "rust_to_hol_pipeline")),
                ]);
            }
            out.push_str(&markdown_table(
                &rows,
                &[
                    "mechanism",
                    "metric",
                    "unit",
                    "baseline",
                    "candidate",
                    "ratio",
                    "highest_rung",
                    "status",
                    "mechanism_status",
                    "rust_to_hol",
                ],
            ));
            out.push('\n');
        }
        if let Some(hol) = field(section, "hol_pipeline") {
            out.push_str(&format!(
                "- hol_pipeline: measured={} claim={} statement={}\n",
                scalar_text(field(hol, "measured")),
                scalar_text(field(hol, "claim")),
                scalar_text(field(hol, "statement")),
            ));
        }
        out.push_str(&format!(
            "- honest_limits: {}\n",
            scalar_text(field(section, "honest_limits"))
        ));
    }

    out.push_str("\n## Programme status and blockers (T11.123.17)\n\n");
    let mut status_rows = Vec::new();
    for item in field(report, "programme_status")
        .and_then(Json::as_array)
        .unwrap_or(&[])
    {
        status_rows.push(vec![
            scalar_text(field(item, "item")),
            scalar_text(field(item, "status")),
            scalar_text(field(item, "note")),
        ]);
    }
    out.push_str(&markdown_table(&status_rows, &["item", "status", "note"]));
    out.push_str("\n");
    out
}
