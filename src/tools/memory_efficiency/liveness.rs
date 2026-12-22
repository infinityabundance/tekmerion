//! Mathematical liveness, bounded-live-state replay, pebbling scheduling,
//! space certificates, constructor bounds and permanent acceptance gates
//! (T11.123.4, T11.123.10, T11.123.11, T11.123.16).
//!
//! **Not on the verdict path.** All numbers here are exact accounting under a
//! declared node-size model; they are not process RSS measurements.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::measurement_util::{read_json_str_py_loose, PValue};
use crate::tools::sha256;

use super::dag::{CanonicalDag, MemError, MemResult, NodeId};

fn err<T>(code: &'static str, message: impl Into<String>) -> MemResult<T> {
    Err(MemError::new(code, message))
}

// ---------------------------------------------------------------------------
// Dependency graph
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepNode {
    pub deps: Vec<usize>,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepGraph {
    pub nodes: Vec<DepNode>,
    pub outputs: Vec<usize>,
}

impl DepGraph {
    pub fn new(nodes: Vec<DepNode>, outputs: Vec<usize>) -> MemResult<DepGraph> {
        let n = nodes.len();
        let mut output_seen = BTreeSet::new();
        for &out in &outputs {
            if out >= n {
                return err(
                    "invalid-output",
                    format!("output node {out} is out of range (n={n})"),
                );
            }
            if !output_seen.insert(out) {
                return err("duplicate-output", format!("duplicate output node {out}"));
            }
        }
        for (index, node) in nodes.iter().enumerate() {
            let mut dep_seen = BTreeSet::new();
            for &dep in &node.deps {
                if dep >= n {
                    return err(
                        "invalid-dependency",
                        format!("node {index} has out-of-range dependency {dep}"),
                    );
                }
                if dep == index {
                    return err("self-dependency", format!("node {index} depends on itself"));
                }
                if !dep_seen.insert(dep) {
                    return err(
                        "duplicate-dependency",
                        format!("node {index} repeats dependency {dep}"),
                    );
                }
            }
        }
        let graph = DepGraph { nodes, outputs };
        // Acyclicity check via Kahn's algorithm.
        let order = graph.declaration_order()?;
        if order.len() != n {
            return err("cyclic-graph", "dependency graph contains a cycle");
        }
        Ok(graph)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn total_allocated_bytes(&self) -> u64 {
        self.nodes
            .iter()
            .fold(0u64, |acc, n| acc.saturating_add(n.size))
    }

    pub fn total_edge_count(&self) -> u64 {
        self.nodes.iter().map(|n| n.deps.len() as u64).sum()
    }

    pub fn validate_order(&self, order: &[usize]) -> MemResult<()> {
        let n = self.nodes.len();
        if order.len() != n {
            return err(
                "order-length",
                format!("order length {} does not match graph size {n}", order.len()),
            );
        }
        let mut position = vec![usize::MAX; n];
        for (index, &node) in order.iter().enumerate() {
            if node >= n {
                return err(
                    "order-node",
                    format!("order position {index} names out-of-range node {node}"),
                );
            }
            if position[node] != usize::MAX {
                return err("order-duplicate", format!("order repeats node {node}"));
            }
            position[node] = index;
        }
        for (index, &node) in order.iter().enumerate() {
            for &dep in &self.nodes[node].deps {
                if position[dep] >= index {
                    return err(
                        "order-dependency",
                        format!(
                            "node {node} at position {index} is scheduled before dependency {dep} at position {}",
                            position[dep]
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// Deterministic topological order preferring the lowest node index at
    /// every step (the "declaration order" baseline).
    pub fn declaration_order(&self) -> MemResult<Vec<usize>> {
        let n = self.nodes.len();
        let mut remaining_deps: Vec<usize> = self.nodes.iter().map(|n| n.deps.len()).collect();
        let mut consumers: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (node_index, node) in self.nodes.iter().enumerate() {
            for &dep in &node.deps {
                consumers[dep].push(node_index);
            }
        }
        let mut ready: BTreeSet<usize> = (0..n).filter(|i| remaining_deps[*i] == 0).collect();
        let mut order = Vec::with_capacity(n);
        while let Some(node) = ready.iter().next().copied() {
            ready.remove(&node);
            order.push(node);
            for &consumer in &consumers[node] {
                remaining_deps[consumer] -= 1;
                if remaining_deps[consumer] == 0 {
                    ready.insert(consumer);
                }
            }
        }
        if order.len() != n {
            return err("cyclic-graph", "dependency graph contains a cycle");
        }
        Ok(order)
    }

    pub fn chain(n: usize, size: u64) -> MemResult<DepGraph> {
        if size == 0 {
            return err("zero-size", "node size must be positive");
        }
        let mut nodes = Vec::with_capacity(n);
        for i in 0..n {
            let deps = if i == 0 { vec![] } else { vec![i - 1] };
            nodes.push(DepNode { deps, size });
        }
        let outputs = if n == 0 { vec![] } else { vec![n - 1] };
        DepGraph::new(nodes, outputs)
    }

    pub fn balanced_tree(depth: usize, size: u64) -> MemResult<DepGraph> {
        if size == 0 {
            return err("zero-size", "node size must be positive");
        }
        fn build(nodes: &mut Vec<DepNode>, depth: usize, size: u64) -> usize {
            if depth == 0 {
                let index = nodes.len();
                nodes.push(DepNode { deps: vec![], size });
                return index;
            }
            let left = build(nodes, depth - 1, size);
            let right = build(nodes, depth - 1, size);
            let index = nodes.len();
            nodes.push(DepNode {
                deps: vec![left, right],
                size,
            });
            index
        }
        let mut nodes = Vec::new();
        let root = build(&mut nodes, depth, size);
        DepGraph::new(nodes, vec![root])
    }

    pub fn diamond(size: u64) -> MemResult<DepGraph> {
        if size == 0 {
            return err("zero-size", "node size must be positive");
        }
        let nodes = vec![
            DepNode { deps: vec![], size },
            DepNode {
                deps: vec![0],
                size,
            },
            DepNode {
                deps: vec![0],
                size,
            },
            DepNode {
                deps: vec![1, 2],
                size,
            },
        ];
        DepGraph::new(nodes, vec![3])
    }

    pub fn shared_fanout(fanout: usize, size: u64) -> MemResult<DepGraph> {
        if fanout == 0 {
            return err("empty-fanout", "fanout must be positive");
        }
        if size == 0 {
            return err("zero-size", "node size must be positive");
        }
        let mut nodes = vec![DepNode { deps: vec![], size }];
        for _ in 0..fanout {
            nodes.push(DepNode {
                deps: vec![0],
                size,
            });
        }
        let final_deps: Vec<usize> = (1..=fanout).collect();
        let final_index = nodes.len();
        nodes.push(DepNode {
            deps: final_deps,
            size,
        });
        DepGraph::new(nodes, vec![final_index])
    }

    /// A root whose declaration order evaluates a small branch before a large
    /// branch (holding the small result across the large branch's peak), where
    /// reordering the children reduces peak live bytes. Node indices place the
    /// small chain first so declaration order prefers it.
    pub fn unbalanced_branch_pair(
        small_len: usize,
        small_size: u64,
        big_len: usize,
        big_size: u64,
    ) -> MemResult<DepGraph> {
        if small_len == 0 || big_len == 0 || small_size == 0 || big_size == 0 {
            return err("invalid-shape", "branch lengths and sizes must be positive");
        }
        let mut nodes = Vec::new();
        let mut small_root = 0usize;
        for i in 0..small_len {
            let deps = if i == 0 { vec![] } else { vec![i - 1] };
            small_root = i;
            nodes.push(DepNode {
                deps,
                size: small_size,
            });
        }
        let big_start = nodes.len();
        let mut big_root = big_start;
        for i in 0..big_len {
            let deps = if i == 0 {
                vec![]
            } else {
                vec![big_start + i - 1]
            };
            big_root = big_start + i;
            nodes.push(DepNode {
                deps,
                size: big_size,
            });
        }
        let root = nodes.len();
        nodes.push(DepNode {
            deps: vec![small_root, big_root],
            size: small_size,
        });
        DepGraph::new(nodes, vec![root])
    }

    pub fn wide_fan_in(rows: usize, width: usize, size: u64) -> MemResult<DepGraph> {
        if width == 0 || size == 0 {
            return err("invalid-shape", "width and size must be positive");
        }
        if rows == 0 {
            return DepGraph::new(vec![], vec![]);
        }
        let mut nodes = Vec::new();
        for _ in 0..width {
            nodes.push(DepNode { deps: vec![], size });
        }
        for _ in 0..rows {
            let deps: Vec<usize> = (0..width).collect();
            nodes.push(DepNode { deps, size });
        }
        let outputs: Vec<usize> = (0..rows).map(|r| width + r).collect();
        DepGraph::new(nodes, outputs)
    }

    /// Build a dependency graph from the reachable subgraph of a canonical DAG.
    /// Returns `(graph, node_ids)` where `node_ids[index]` is the DAG id for
    /// graph node `index`; node sizes are the exact stored `own_bytes`.
    pub fn from_dag(dag: &CanonicalDag, roots: &[NodeId]) -> MemResult<(DepGraph, Vec<NodeId>)> {
        let ids = dag.reachable_ids(roots)?;
        let mut index_of: HashMap<NodeId, usize> = HashMap::new();
        for (index, id) in ids.iter().enumerate() {
            index_of.insert(*id, index);
        }
        let mut nodes = Vec::with_capacity(ids.len());
        for id in &ids {
            let data = dag.node(*id)?;
            let mut deps = Vec::with_capacity(data.desc.children.len());
            for child in &data.desc.children {
                let mapped = index_of.get(child).copied().ok_or_else(|| {
                    MemError::new(
                        "missing-child-index",
                        "reachable subgraph references a child outside the reachable set",
                    )
                })?;
                deps.push(mapped);
            }
            deps.sort_unstable();
            deps.dedup();
            nodes.push(DepNode {
                deps,
                size: data.own_bytes,
            });
        }
        let outputs: Vec<usize> = roots
            .iter()
            .map(|root| {
                index_of.get(root).copied().ok_or_else(|| {
                    MemError::new("missing-root-index", "root is not in reachable set")
                })
            })
            .collect::<MemResult<Vec<_>>>()?;
        let graph = DepGraph::new(nodes, outputs)?;
        Ok((graph, ids))
    }
}

// ---------------------------------------------------------------------------
// Liveness analysis and streaming replay
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LivenessReport {
    pub order: Vec<usize>,
    /// `last(v) = max_{u: v in deps(u)} position(u)`, extended to `n-1` for
    /// output nodes so outputs remain live until the end of the schedule.
    pub last_use: Vec<usize>,
    pub peak_live_bytes: u64,
    pub peak_live_nodes: u64,
    pub peak_step: usize,
    pub live_bytes_at_step: Vec<u64>,
    pub live_nodes_at_step: Vec<u64>,
    pub live_bytes_after_step: Vec<u64>,
    pub frontier_min_bytes: u64,
    pub frontier_min_step: Option<usize>,
    pub total_allocated_bytes: u64,
    pub total_allocated_nodes: u64,
    pub naive_retention_peak_bytes: u64,
    pub peak_reduction_ppm: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayReport {
    pub peak_live_bytes: u64,
    pub peak_live_nodes: u64,
    pub total_allocated_bytes: u64,
    pub reclamation_events: u64,
    pub final_retained_bytes: u64,
    pub matches_liveness_peak: bool,
}

pub fn analyze_liveness(graph: &DepGraph, order: &[usize]) -> MemResult<LivenessReport> {
    graph.validate_order(order)?;
    let n = graph.nodes.len();
    if n == 0 {
        return Ok(LivenessReport {
            order: vec![],
            last_use: vec![],
            peak_live_bytes: 0,
            peak_live_nodes: 0,
            peak_step: 0,
            live_bytes_at_step: vec![],
            live_nodes_at_step: vec![],
            live_bytes_after_step: vec![],
            frontier_min_bytes: 0,
            frontier_min_step: None,
            total_allocated_bytes: 0,
            total_allocated_nodes: 0,
            naive_retention_peak_bytes: 0,
            peak_reduction_ppm: 0,
        });
    }
    let mut position = vec![usize::MAX; n];
    for (t, &node) in order.iter().enumerate() {
        position[node] = t;
    }
    let mut last_use = vec![0usize; n];
    for (t, &node) in order.iter().enumerate() {
        last_use[node] = last_use[node].max(t);
        for &dep in &graph.nodes[node].deps {
            last_use[dep] = last_use[dep].max(t);
        }
    }
    for &output in &graph.outputs {
        last_use[output] = last_use[output].max(n - 1);
    }

    let mut live = vec![false; n];
    let mut live_bytes = 0u64;
    let mut live_nodes = 0u64;
    let mut peak_live_bytes = 0u64;
    let mut peak_live_nodes = 0u64;
    let mut peak_step = 0usize;
    let mut live_bytes_at_step = Vec::with_capacity(n);
    let mut live_nodes_at_step = Vec::with_capacity(n);
    let mut live_bytes_after_step = Vec::with_capacity(n);
    for (t, &node) in order.iter().enumerate() {
        if live[node] {
            return err("duplicate-production", "node produced twice");
        }
        live[node] = true;
        live_bytes = live_bytes
            .checked_add(graph.nodes[node].size)
            .ok_or_else(|| MemError::new("accounting-overflow", "live byte overflow"))?;
        live_nodes += 1;
        live_bytes_at_step.push(live_bytes);
        live_nodes_at_step.push(live_nodes);
        if live_bytes > peak_live_bytes {
            peak_live_bytes = live_bytes;
            peak_live_nodes = live_nodes;
            peak_step = t;
        }
        // Reclaim everything whose last use is this step after observing the
        // step's live set (the consumer reads its inputs during this step).
        for candidate in 0..n {
            if live[candidate] && last_use[candidate] == t {
                live[candidate] = false;
                live_bytes -= graph.nodes[candidate].size;
                live_nodes -= 1;
            }
        }
        live_bytes_after_step.push(live_bytes);
    }
    let (frontier_min_bytes, frontier_min_step) = if n >= 2 {
        let mut min_bytes = u64::MAX;
        let mut min_step = None;
        for t in 0..n - 1 {
            let bytes = live_bytes_after_step[t];
            if bytes < min_bytes {
                min_bytes = bytes;
                min_step = Some(t);
            }
        }
        (min_bytes, min_step)
    } else {
        (0, None)
    };
    let total_allocated_bytes = graph.total_allocated_bytes();
    let total_allocated_nodes = n as u64;
    let peak_reduction_ppm = if total_allocated_bytes == 0 {
        0
    } else {
        total_allocated_bytes
            .saturating_sub(peak_live_bytes)
            .saturating_mul(1_000_000)
            / total_allocated_bytes
    };
    Ok(LivenessReport {
        order: order.to_vec(),
        last_use,
        peak_live_bytes,
        peak_live_nodes,
        peak_step,
        live_bytes_at_step,
        live_nodes_at_step,
        live_bytes_after_step,
        frontier_min_bytes,
        frontier_min_step,
        total_allocated_bytes,
        total_allocated_nodes,
        naive_retention_peak_bytes: total_allocated_bytes,
        peak_reduction_ppm,
    })
}

/// Replay the schedule while retaining only live values. Dependencies whose
/// last use was the current step are released immediately after the step.
pub fn replay_streaming(graph: &DepGraph, order: &[usize]) -> MemResult<ReplayReport> {
    let liveness = analyze_liveness(graph, order)?;
    let n = graph.nodes.len();
    let mut held: BTreeMap<usize, u64> = BTreeMap::new();
    let mut live_bytes = 0u64;
    let mut peak_live_bytes = 0u64;
    let mut peak_live_nodes = 0u64;
    let mut total_allocated_bytes = 0u64;
    let mut reclamation_events = 0u64;
    for (t, &node) in order.iter().enumerate() {
        for &dep in &graph.nodes[node].deps {
            if !held.contains_key(&dep) {
                return err(
                    "replay-missing-dependency",
                    format!(
                        "node {node} at step {t} reads dependency {dep} that was already reclaimed"
                    ),
                );
            }
        }
        let size = graph.nodes[node].size;
        held.insert(node, size);
        live_bytes = live_bytes
            .checked_add(size)
            .ok_or_else(|| MemError::new("accounting-overflow", "live byte overflow"))?;
        total_allocated_bytes = total_allocated_bytes
            .checked_add(size)
            .ok_or_else(|| MemError::new("accounting-overflow", "allocation byte overflow"))?;
        if live_bytes > peak_live_bytes {
            peak_live_bytes = live_bytes;
            peak_live_nodes = held.len() as u64;
        }
        let to_release: Vec<usize> = held
            .keys()
            .copied()
            .filter(|candidate| liveness.last_use[*candidate] == t)
            .collect();
        for candidate in to_release {
            if let Some(released) = held.remove(&candidate) {
                live_bytes -= released;
                reclamation_events += 1;
            }
        }
    }
    let final_retained_bytes = live_bytes;
    let matches_liveness_peak = peak_live_bytes == liveness.peak_live_bytes;
    if !matches_liveness_peak {
        return err(
            "replay-liveness-mismatch",
            format!(
                "streaming replay peak {} differs from liveness peak {}",
                peak_live_bytes, liveness.peak_live_bytes
            ),
        );
    }
    Ok(ReplayReport {
        peak_live_bytes,
        peak_live_nodes,
        total_allocated_bytes,
        reclamation_events,
        final_retained_bytes,
        matches_liveness_peak,
    })
}

// ---------------------------------------------------------------------------
// Bounded retention cache and phase-scoped arena
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct BoundedRetentionCache {
    pub max_entries: usize,
    pub max_bytes: u64,
    entries: Vec<(usize, u64)>,
    used_bytes: u64,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub too_large: u64,
}

impl BoundedRetentionCache {
    pub fn new(max_entries: usize, max_bytes: u64) -> MemResult<Self> {
        if max_entries == 0 || max_bytes == 0 {
            return err("invalid-cache-bound", "cache bounds must be positive");
        }
        Ok(BoundedRetentionCache {
            max_entries,
            max_bytes,
            entries: Vec::new(),
            used_bytes: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            too_large: 0,
        })
    }

    pub fn put(&mut self, key: usize, size: u64) -> MemResult<bool> {
        if size == 0 {
            return err("zero-size", "cache entry size must be positive");
        }
        if size > self.max_bytes {
            self.too_large += 1;
            return Ok(false);
        }
        if let Some(position) = self.entries.iter().position(|(k, _)| *k == key) {
            let (_, old) = self.entries.remove(position);
            self.used_bytes -= old;
        }
        self.entries.push((key, size));
        self.used_bytes += size;
        while !self.entries.is_empty()
            && (self.entries.len() > self.max_entries || self.used_bytes > self.max_bytes)
        {
            let (_, old) = self.entries.remove(0);
            self.used_bytes -= old;
            self.evictions += 1;
        }
        Ok(true)
    }

    pub fn get(&mut self, key: usize) -> Option<u64> {
        let Some(position) = self.entries.iter().position(|(k, _)| *k == key) else {
            self.misses += 1;
            return None;
        };
        let entry = self.entries.remove(position);
        let size = entry.1;
        self.entries.push(entry);
        self.hits += 1;
        Some(size)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn bytes(&self) -> u64 {
        self.used_bytes
    }
}

#[derive(Clone, Debug)]
pub struct PhaseArena {
    pub phase: String,
    pub max_bytes: u64,
    held: BTreeMap<usize, u64>,
    used_bytes: u64,
    pub peak_bytes: u64,
    pub refused: u64,
}

impl PhaseArena {
    pub fn new(phase: &str, max_bytes: u64) -> MemResult<Self> {
        if phase.is_empty() || max_bytes == 0 {
            return err(
                "invalid-arena",
                "phase name and byte bound must be positive",
            );
        }
        Ok(PhaseArena {
            phase: phase.to_string(),
            max_bytes,
            held: BTreeMap::new(),
            used_bytes: 0,
            peak_bytes: 0,
            refused: 0,
        })
    }

    pub fn allocate(&mut self, key: usize, size: u64) -> bool {
        if self.held.contains_key(&key) {
            self.refused += 1;
            return false;
        }
        let Some(next) = self.used_bytes.checked_add(size) else {
            self.refused += 1;
            return false;
        };
        if next > self.max_bytes {
            self.refused += 1;
            return false;
        }
        self.held.insert(key, size);
        self.used_bytes = next;
        if self.used_bytes > self.peak_bytes {
            self.peak_bytes = self.used_bytes;
        }
        true
    }

    pub fn release(&mut self, key: usize) -> Option<u64> {
        let size = self.held.remove(&key)?;
        self.used_bytes -= size;
        Some(size)
    }

    /// Close the phase and release all retained values; returns reclaimed bytes.
    pub fn close(&mut self) -> u64 {
        let reclaimed = self.used_bytes;
        self.held.clear();
        self.used_bytes = 0;
        reclaimed
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub fn used_bytes(&self) -> u64 {
        self.used_bytes
    }
}

// ---------------------------------------------------------------------------
// Pebbling / Sethi-Ullman / exact scheduling
// ---------------------------------------------------------------------------

pub const EXACT_SCHEDULE_NODE_LIMIT: usize = 9;
const EXACT_SEARCH_BUDGET: u64 = 200_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidatePeak {
    pub method: String,
    pub peak_live_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulePlan {
    pub order: Vec<usize>,
    pub method: String,
    pub peak_live_bytes: u64,
    pub declaration_peak_bytes: u64,
    pub reduction_ppm: u64,
    pub candidates: Vec<CandidatePeak>,
}

fn peak_for_order(graph: &DepGraph, order: &[usize]) -> MemResult<u64> {
    Ok(analyze_liveness(graph, order)?.peak_live_bytes)
}

/// Sethi-Ullman / Strahler-style bottom-up numbering for trees, extended to
/// DAGs by memoising shared children. Children are visited in descending
/// register-need order with the node index as a deterministic tie-break.
pub fn sethi_ullman_order(graph: &DepGraph) -> MemResult<Vec<usize>> {
    let n = graph.nodes.len();
    if n == 0 {
        return Ok(vec![]);
    }
    fn need(node: usize, graph: &DepGraph, memo: &mut Vec<Option<u64>>) -> MemResult<u64> {
        if let Some(value) = memo[node] {
            return Ok(value);
        }
        memo[node] = Some(0); // cycle sentinel
        let mut child_needs = Vec::new();
        for &dep in &graph.nodes[node].deps {
            child_needs.push(need(dep, graph, memo)?);
        }
        if child_needs.is_empty() {
            memo[node] = Some(1);
            return Ok(1);
        }
        child_needs.sort_by(|a, b| b.cmp(a));
        let mut result = 0u64;
        for (index, value) in child_needs.iter().enumerate() {
            result = result.max(value.saturating_add(index as u64));
        }
        memo[node] = Some(result.max(1));
        Ok(result.max(1))
    }
    let mut memo = vec![None; n];
    for node in 0..n {
        need(node, graph, &mut memo)?;
    }
    fn emit(
        node: usize,
        graph: &DepGraph,
        memo: &[Option<u64>],
        emitted: &mut [bool],
        visiting: &mut [bool],
        order: &mut Vec<usize>,
    ) -> MemResult<()> {
        if emitted[node] {
            return Ok(());
        }
        if visiting[node] {
            return err(
                "cyclic-graph",
                "cycle detected while emitting Sethi-Ullman order",
            );
        }
        visiting[node] = true;
        let mut deps = graph.nodes[node].deps.clone();
        deps.sort_by(|a, b| {
            let na = memo[*a].unwrap_or(0);
            let nb = memo[*b].unwrap_or(0);
            nb.cmp(&na).then_with(|| a.cmp(b))
        });
        for dep in deps {
            emit(dep, graph, memo, emitted, visiting, order)?;
        }
        visiting[node] = false;
        emitted[node] = true;
        order.push(node);
        Ok(())
    }
    let mut emitted = vec![false; n];
    let mut visiting = vec![false; n];
    let mut order = Vec::with_capacity(n);
    // Emit from a virtual sink over all outputs, then any remaining nodes.
    let mut roots = graph.outputs.clone();
    for root in roots.drain(..) {
        emit(root, graph, &memo, &mut emitted, &mut visiting, &mut order)?;
    }
    for node in 0..n {
        if !emitted[node] {
            emit(node, graph, &memo, &mut emitted, &mut visiting, &mut order)?;
        }
    }
    graph.validate_order(&order)?;
    Ok(order)
}

/// Greedy memory-aware topological list scheduling: at each step choose the
/// ready node with the largest last-use release (`freed_bytes - size`, with a
/// deterministic node-index tie-break).
pub fn greedy_ready_order(graph: &DepGraph) -> MemResult<Vec<usize>> {
    let n = graph.nodes.len();
    let mut remaining_deps: Vec<usize> = graph.nodes.iter().map(|node| node.deps.len()).collect();
    let mut consumers: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (node_index, node) in graph.nodes.iter().enumerate() {
        for &dep in &node.deps {
            consumers[dep].push(node_index);
        }
    }
    let mut ready: BTreeSet<usize> = (0..n).filter(|i| remaining_deps[*i] == 0).collect();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    while !ready.is_empty() {
        let mut best: Option<(i128, usize)> = None;
        for &candidate in &ready {
            let mut freed = 0u64;
            for &dep in &graph.nodes[candidate].deps {
                // A dependency is freed if this candidate is its last
                // pending consumer and it is not an output.
                let is_output = graph.outputs.contains(&dep);
                let current_scheduled_consumers = consumers[dep]
                    .iter()
                    .filter(|consumer| order.contains(*consumer))
                    .count();
                let pending_before = consumers[dep].len() - current_scheduled_consumers;
                if pending_before == 1 && !is_output {
                    freed = freed.saturating_add(graph.nodes[dep].size);
                }
            }
            let score = freed as i128 - graph.nodes[candidate].size as i128;
            let replace = match best {
                None => true,
                Some((best_score, best_node)) => {
                    score > best_score || (score == best_score && candidate < best_node)
                }
            };
            if replace {
                best = Some((score, candidate));
            }
        }
        let (_, node) = best.expect("ready set is non-empty");
        ready.remove(&node);
        order.push(node);
        for &consumer in &consumers[node] {
            remaining_deps[consumer] -= 1;
            if remaining_deps[consumer] == 0 {
                ready.insert(consumer);
            }
        }
    }
    if order.len() != n {
        return err("cyclic-graph", "dependency graph contains a cycle");
    }
    graph.validate_order(&order)?;
    Ok(order)
}

#[derive(Clone)]
struct ExactState {
    produced: Vec<bool>,
    remaining_consumers: Vec<i64>,
    live_bytes: u64,
    live_nodes: u64,
    peak: u64,
    order: Vec<usize>,
}

/// Exact branch-and-bound minimum-peak order for small graphs. Returns `None`
/// when the graph exceeds the declared node limit or the search budget is
/// exhausted; callers then use a deterministic heuristic.
pub fn exact_min_peak_order(graph: &DepGraph) -> MemResult<Option<Vec<usize>>> {
    let n = graph.nodes.len();
    if n == 0 {
        return Ok(Some(vec![]));
    }
    if n > EXACT_SCHEDULE_NODE_LIMIT {
        return Ok(None);
    }
    let mut consumer_count = vec![0i64; n];
    for (node_index, node) in graph.nodes.iter().enumerate() {
        for &dep in &node.deps {
            consumer_count[dep] += 1;
        }
    }
    for &output in &graph.outputs {
        consumer_count[output] += 1; // output retained to end
    }
    let initial = ExactState {
        produced: vec![false; n],
        remaining_consumers: consumer_count,
        live_bytes: 0,
        live_nodes: 0,
        peak: 0,
        order: Vec::with_capacity(n),
    };
    let mut best_peak = u64::MAX;
    let mut best_order: Option<Vec<usize>> = None;
    let mut explored = 0u64;
    fn dfs(
        graph: &DepGraph,
        state: ExactState,
        best_peak: &mut u64,
        best_order: &mut Option<Vec<usize>>,
        explored: &mut u64,
    ) -> MemResult<()> {
        if state.order.len() == graph.nodes.len() {
            if state.peak < *best_peak {
                *best_peak = state.peak;
                *best_order = Some(state.order.clone());
            }
            return Ok(());
        }
        if *explored >= EXACT_SEARCH_BUDGET {
            return Ok(());
        }
        if state.peak >= *best_peak {
            return Ok(());
        }
        for node in 0..graph.nodes.len() {
            if state.produced[node] {
                continue;
            }
            if !graph.nodes[node].deps.iter().all(|d| state.produced[*d]) {
                continue;
            }
            *explored += 1;
            if *explored > EXACT_SEARCH_BUDGET {
                return Ok(());
            }
            let mut next = state.clone();
            next.produced[node] = true;
            next.order.push(node);
            next.live_bytes = next.live_bytes.saturating_add(graph.nodes[node].size);
            next.live_nodes += 1;
            if next.live_bytes > next.peak {
                next.peak = next.live_bytes;
            }
            if next.peak >= *best_peak {
                continue;
            }
            for &dep in &graph.nodes[node].deps {
                next.remaining_consumers[dep] -= 1;
                if next.remaining_consumers[dep] == 0 {
                    next.live_bytes = next.live_bytes.saturating_sub(graph.nodes[dep].size);
                    next.live_nodes = next.live_nodes.saturating_sub(1);
                }
            }
            if next.remaining_consumers[node] == 0 {
                next.live_bytes = next.live_bytes.saturating_sub(graph.nodes[node].size);
                next.live_nodes = next.live_nodes.saturating_sub(1);
            }
            dfs(graph, next, best_peak, best_order, explored)?;
        }
        Ok(())
    }
    dfs(
        graph,
        initial,
        &mut best_peak,
        &mut best_order,
        &mut explored,
    )?;
    if best_order.is_none() || explored > EXACT_SEARCH_BUDGET {
        return Ok(None);
    }
    let order = best_order.unwrap();
    graph.validate_order(&order)?;
    Ok(Some(order))
}

pub fn schedule_order(graph: &DepGraph) -> MemResult<SchedulePlan> {
    let declaration = graph.declaration_order()?;
    let declaration_peak = peak_for_order(graph, &declaration)?;
    let mut candidates: Vec<(String, Vec<usize>, u64)> = Vec::new();
    if let Some(exact) = exact_min_peak_order(graph)? {
        let peak = peak_for_order(graph, &exact)?;
        candidates.push(("exact".to_string(), exact, peak));
    }
    let sethi = sethi_ullman_order(graph)?;
    let sethi_peak = peak_for_order(graph, &sethi)?;
    candidates.push(("sethi_ullman".to_string(), sethi, sethi_peak));
    let greedy = greedy_ready_order(graph)?;
    let greedy_peak = peak_for_order(graph, &greedy)?;
    candidates.push(("greedy".to_string(), greedy, greedy_peak));
    candidates.push((
        "declaration".to_string(),
        declaration.clone(),
        declaration_peak,
    ));

    let mut chosen_index = 0usize;
    for index in 1..candidates.len() {
        if candidates[index].2 < candidates[chosen_index].2 {
            chosen_index = index;
        }
    }
    let (method, order, peak_live_bytes) = candidates[chosen_index].clone();
    let reduction_ppm = if declaration_peak == 0 {
        0
    } else {
        declaration_peak
            .saturating_sub(peak_live_bytes)
            .saturating_mul(1_000_000)
            / declaration_peak
    };
    let candidate_rows = candidates
        .iter()
        .map(|(name, _, peak)| CandidatePeak {
            method: name.clone(),
            peak_live_bytes: *peak,
        })
        .collect();
    Ok(SchedulePlan {
        order,
        method,
        peak_live_bytes,
        declaration_peak_bytes: declaration_peak,
        reduction_ppm,
        candidates: candidate_rows,
    })
}

/// Planned evaluation over a canonical DAG: maps graph indices back to
/// [`NodeId`]s and stores matched declaration/planned measurements.
#[derive(Clone, Debug)]
pub struct DagEvaluationPlan {
    pub graph: DepGraph,
    pub node_ids: Vec<NodeId>,
    pub declaration_order: Vec<NodeId>,
    pub planned_order: Vec<NodeId>,
    pub plan: SchedulePlan,
    pub liveness: LivenessReport,
    pub replay: ReplayReport,
}

pub fn plan_dag_evaluation(dag: &CanonicalDag, roots: &[NodeId]) -> MemResult<DagEvaluationPlan> {
    let (graph, node_ids) = DepGraph::from_dag(dag, roots)?;
    let plan = schedule_order(&graph)?;
    let declaration = graph.declaration_order()?;
    let liveness = analyze_liveness(&graph, &plan.order)?;
    let replay = replay_streaming(&graph, &plan.order)?;
    let map_order =
        |order: &[usize]| -> Vec<NodeId> { order.iter().map(|index| node_ids[*index]).collect() };
    Ok(DagEvaluationPlan {
        graph,
        declaration_order: map_order(&declaration),
        planned_order: map_order(&plan.order),
        node_ids,
        plan,
        liveness,
        replay,
    })
}

// ---------------------------------------------------------------------------
// Space certificates
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstructorBounds {
    pub max_live_values: u64,
    pub node_term_size_bound: u64,
    pub max_instructions: u64,
}

impl ConstructorBounds {
    pub fn validate(&self) -> MemResult<()> {
        if self.max_live_values == 0 || self.node_term_size_bound == 0 || self.max_instructions == 0
        {
            return err(
                "invalid-constructor-bound",
                "constructor bounds must all be positive",
            );
        }
        Ok(())
    }

    /// Declared constructor memory bound:
    /// `max_live_values * node_term_size_bound * max_instructions`.
    pub fn declared_bound_bytes(&self) -> MemResult<u64> {
        self.validate()?;
        self.max_live_values
            .checked_mul(self.node_term_size_bound)
            .and_then(|v| v.checked_mul(self.max_instructions))
            .ok_or_else(|| MemError::new("bound-overflow", "constructor bound overflow"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceCertificate {
    pub model: String,
    pub peak_live_bytes: u64,
    pub peak_live_nodes: u64,
    pub measured_peak_bytes: u64,
    pub node_size_bound_bytes: u64,
    pub abbreviation_overhead_bytes: u64,
    pub certified_bound_bytes: u64,
    pub tightness_ppm: u64,
    pub within_2x: bool,
    pub admissible: bool,
}

/// Derive a tight modeled space certificate from liveness and the largest
/// actual node-size bound: `certified = peak_live_bytes + one_descriptor`.
/// The admission condition is `measured_peak <= certified`.
pub fn derive_space_certificate(
    graph: &DepGraph,
    order: &[usize],
    bounds: &ConstructorBounds,
) -> MemResult<SpaceCertificate> {
    bounds.validate()?;
    let liveness = analyze_liveness(graph, order)?;
    let replay = replay_streaming(graph, order)?;
    let actual_nodes = graph.nodes.len() as u64;
    let actual_max_node = graph.nodes.iter().map(|n| n.size).max().unwrap_or(0);
    if bounds.max_live_values < liveness.peak_live_nodes {
        return err(
            "constructor-bound-exceeded",
            format!(
                "declared max_live_values {} is below observed peak live nodes {}",
                bounds.max_live_values, liveness.peak_live_nodes
            ),
        );
    }
    if bounds.node_term_size_bound < actual_max_node {
        return err(
            "constructor-bound-exceeded",
            format!(
                "declared node/term size bound {} is below observed max node size {}",
                bounds.node_term_size_bound, actual_max_node
            ),
        );
    }
    if bounds.max_instructions < actual_nodes {
        return err(
            "constructor-bound-exceeded",
            format!(
                "declared instruction/operation count {} is below graph node count {}",
                bounds.max_instructions, actual_nodes
            ),
        );
    }
    let overhead = actual_max_node;
    let certified_bound_bytes = liveness
        .peak_live_bytes
        .checked_add(overhead)
        .ok_or_else(|| MemError::new("bound-overflow", "space certificate overflow"))?;
    let measured_peak_bytes = replay.peak_live_bytes;
    let tightness_ppm = if certified_bound_bytes == 0 {
        0
    } else {
        measured_peak_bytes.saturating_mul(1_000_000) / certified_bound_bytes
    };
    let within_2x = measured_peak_bytes
        .checked_mul(2)
        .map(|double| certified_bound_bytes <= double)
        .unwrap_or(false);
    let admissible = measured_peak_bytes <= certified_bound_bytes;
    Ok(SpaceCertificate {
        model: "rust-native: exact owned-byte liveness peak plus one max-node descriptor overhead; not a process-RSS bound".to_string(),
        peak_live_bytes: liveness.peak_live_bytes,
        peak_live_nodes: liveness.peak_live_nodes,
        measured_peak_bytes,
        node_size_bound_bytes: actual_max_node,
        abbreviation_overhead_bytes: overhead,
        certified_bound_bytes,
        tightness_ppm,
        within_2x,
        admissible,
    })
}

/// A deliberately looser "declared constructor" certificate that charges the
/// declared per-value node/term size bound for every peak-live value plus one
/// workspace. Useful for reporting honest tightness loss when the declaration
/// is far above the actual node sizes.
pub fn derive_declared_space_certificate(
    graph: &DepGraph,
    order: &[usize],
    bounds: &ConstructorBounds,
) -> MemResult<SpaceCertificate> {
    bounds.validate()?;
    let liveness = analyze_liveness(graph, order)?;
    let replay = replay_streaming(graph, order)?;
    let actual_nodes = graph.nodes.len() as u64;
    let actual_max_node = graph.nodes.iter().map(|n| n.size).max().unwrap_or(0);
    if bounds.max_live_values < liveness.peak_live_nodes
        || bounds.node_term_size_bound < actual_max_node
        || bounds.max_instructions < actual_nodes
    {
        return err(
            "constructor-bound-exceeded",
            "observed graph exceeds declared constructor bounds",
        );
    }
    let per_value = bounds.node_term_size_bound;
    let certified_bound_bytes = liveness
        .peak_live_nodes
        .checked_mul(per_value)
        .and_then(|v| v.checked_add(per_value))
        .ok_or_else(|| MemError::new("bound-overflow", "declared space certificate overflow"))?;
    let measured_peak_bytes = replay.peak_live_bytes;
    let tightness_ppm = if certified_bound_bytes == 0 {
        0
    } else {
        measured_peak_bytes.saturating_mul(1_000_000) / certified_bound_bytes
    };
    let within_2x = measured_peak_bytes
        .checked_mul(2)
        .map(|double| certified_bound_bytes <= double)
        .unwrap_or(false);
    let admissible = measured_peak_bytes <= certified_bound_bytes;
    Ok(SpaceCertificate {
        model: "rust-native: declared per-value term-size bound times peak-live count plus one workspace; intentionally conservative".to_string(),
        peak_live_bytes: liveness.peak_live_bytes,
        peak_live_nodes: liveness.peak_live_nodes,
        measured_peak_bytes,
        node_size_bound_bytes: actual_max_node,
        abbreviation_overhead_bytes: per_value,
        certified_bound_bytes,
        tightness_ppm,
        within_2x,
        admissible,
    })
}

/// Admission gate: a measurement may be admitted only if it does not exceed
/// the certificate's certified bound. Fails closed on any excess.
pub fn admit_space_certificate(cert: &SpaceCertificate, measured_peak_bytes: u64) -> MemResult<()> {
    if measured_peak_bytes > cert.certified_bound_bytes {
        return err(
            "space-admission-refused",
            format!(
                "measured peak {} exceeds certified bound {}",
                measured_peak_bytes, cert.certified_bound_bytes
            ),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Constructor bounds, regression gates and anchored peak ladder
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstructorGateVerdict {
    pub pass: bool,
    pub reason: String,
    pub declared_bound_bytes: u64,
    pub measured_peak_bytes: u64,
    pub observed_live_values: u64,
    pub observed_max_node_bytes: u64,
    pub observed_operations: u64,
    pub ratio_ppm: u64,
}

pub fn check_constructor_gate(
    bounds: &ConstructorBounds,
    measured_peak_bytes: u64,
    observed_live_values: u64,
    observed_max_node_bytes: u64,
    observed_operations: u64,
) -> MemResult<ConstructorGateVerdict> {
    let declared_bound_bytes = bounds.declared_bound_bytes()?;
    let ratio_ppm = if declared_bound_bytes == 0 {
        0
    } else {
        measured_peak_bytes.saturating_mul(1_000_000) / declared_bound_bytes
    };
    let mut reason = "pass".to_string();
    let mut pass = true;
    if observed_live_values > bounds.max_live_values {
        pass = false;
        reason = "observed-live-values-exceed-declared-constructor-bound".to_string();
    } else if observed_max_node_bytes > bounds.node_term_size_bound {
        pass = false;
        reason = "observed-node-size-exceeds-declared-constructor-bound".to_string();
    } else if observed_operations > bounds.max_instructions {
        pass = false;
        reason = "observed-operations-exceed-declared-constructor-bound".to_string();
    } else if measured_peak_bytes > declared_bound_bytes {
        pass = false;
        reason = "measured-peak-exceeds-declared-constructor-bound".to_string();
    }
    Ok(ConstructorGateVerdict {
        pass,
        reason,
        declared_bound_bytes,
        measured_peak_bytes,
        observed_live_values,
        observed_max_node_bytes,
        observed_operations,
        ratio_ppm,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegressionBaseline {
    pub fixture: String,
    pub peak_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegressionGateVerdict {
    pub pass: bool,
    pub reason: String,
    pub baseline_peak_bytes: u64,
    pub current_peak_bytes: u64,
    pub limit_bytes: u64,
    pub ratio_ppm: u64,
}

/// Permanent regression gate: fail when a fixture's peak more than doubles
/// relative to its anchored baseline. At exactly 2x it passes (not more than
/// double); overflow refuses fail-closed.
pub fn check_regression_gate(
    baseline: &RegressionBaseline,
    current_peak_bytes: u64,
) -> MemResult<RegressionGateVerdict> {
    if baseline.peak_bytes == 0 {
        return err(
            "invalid-regression-baseline",
            "regression baseline peak must be positive",
        );
    }
    let limit_bytes = baseline
        .peak_bytes
        .checked_mul(2)
        .ok_or_else(|| MemError::new("gate-overflow", "regression limit overflow"))?;
    let ratio_ppm = current_peak_bytes.saturating_mul(1_000_000) / baseline.peak_bytes;
    let pass = current_peak_bytes <= limit_bytes;
    Ok(RegressionGateVerdict {
        pass,
        reason: if pass {
            "pass".to_string()
        } else {
            "peak-more-than-doubled".to_string()
        },
        baseline_peak_bytes: baseline.peak_bytes,
        current_peak_bytes,
        limit_bytes,
        ratio_ppm,
    })
}

pub const PEAK_LADDER_MULTIPLIERS: [u64; 6] = [2, 5, 10, 25, 50, 100];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchoredBaseline {
    pub name: String,
    pub source_path: String,
    pub source_sha256: String,
    pub metric_path: String,
    pub baseline_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LadderRung {
    pub multiplier: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeakLadder {
    pub anchor: AnchoredBaseline,
    pub rungs: Vec<LadderRung>,
}

pub fn build_peak_ladder(anchor: &AnchoredBaseline) -> MemResult<PeakLadder> {
    if anchor.baseline_bytes == 0 {
        return err("invalid-ladder-anchor", "ladder anchor must be positive");
    }
    let mut rungs = Vec::with_capacity(PEAK_LADDER_MULTIPLIERS.len());
    for multiplier in PEAK_LADDER_MULTIPLIERS {
        let bytes = anchor
            .baseline_bytes
            .checked_mul(multiplier)
            .ok_or_else(|| MemError::new("ladder-overflow", "peak ladder overflow"))?;
        rungs.push(LadderRung { multiplier, bytes });
    }
    Ok(PeakLadder {
        anchor: anchor.clone(),
        rungs,
    })
}

fn pvalue_get_path<'a>(value: &'a PValue, path: &[&str]) -> Option<&'a PValue> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current)
}

/// Load only baselines that are actually recorded in repository receipts.
/// Missing or malformed files are skipped; no value is invented. The receipt
/// files are Python-written measurement JSON, which may contain the Python
/// non-finite token `Infinity` in unrelated fields (`goal_hash`); the existing
/// Python-compatible loose reader handles that token without relaxing the
/// strict wire parser.
pub fn load_recorded_baselines(root: &Path) -> Vec<AnchoredBaseline> {
    let recorded = [
        (
            "t11_123_1 dev_real_p384 recorded run",
            "research/receipts/t11_123_1-measurements/dev_real_p384.json",
            "parsed.rss_summary.max_peak_bytes",
            &["parsed", "rss_summary", "max_peak_bytes"][..],
        ),
        (
            "t11_123_9 dev_real_p384_final recorded run",
            "research/receipts/t11_123_9-measurements/dev_real_p384_final.json",
            "parsed.rss_summary.max_peak_bytes",
            &["parsed", "rss_summary", "max_peak_bytes"][..],
        ),
    ];
    let mut out = Vec::new();
    for (name, relative, metric_path, path) in recorded {
        let full = root.join(relative);
        let Ok(bytes) = fs::read(&full) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        let Ok(parsed) = read_json_str_py_loose(text) else {
            continue;
        };
        let Some(value) = pvalue_get_path(&parsed, path).and_then(PValue::as_u64) else {
            continue;
        };
        let digest = sha256::hex(&bytes);
        out.push(AnchoredBaseline {
            name: name.to_string(),
            source_path: relative.to_string(),
            source_sha256: digest,
            metric_path: metric_path.to_string(),
            baseline_bytes: value,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// T11.127.10 — mathematical liveness as an invariant and memory-aware schedule
// ---------------------------------------------------------------------------

pub const LIVENESS_INVARIANT_SCHEMA: &str = "tekmerion.liveness-invariant/1";
pub const LIVENESS_INVARIANT_TASK: &str = "T11.127.10";

/// The four distinguished state classes in the liveness invariant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StateClass {
    FoundationalImmutable,
    EstablishedTask,
    Speculative,
    ReplayFrontier,
}

pub const STATE_CLASSES: [StateClass; 4] = [
    StateClass::FoundationalImmutable,
    StateClass::EstablishedTask,
    StateClass::Speculative,
    StateClass::ReplayFrontier,
];

impl StateClass {
    pub fn token(self) -> &'static str {
        match self {
            StateClass::FoundationalImmutable => "foundational_immutable",
            StateClass::EstablishedTask => "established_task",
            StateClass::Speculative => "speculative",
            StateClass::ReplayFrontier => "replay_frontier",
        }
    }

    pub fn index(self) -> usize {
        match self {
            StateClass::FoundationalImmutable => 0,
            StateClass::EstablishedTask => 1,
            StateClass::Speculative => 2,
            StateClass::ReplayFrontier => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvariantCheck {
    pub name: &'static str,
    pub passed: bool,
    pub detail: String,
}

impl InvariantCheck {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("name", Json::Str(self.name.to_string())),
            ("passed", Json::Bool(self.passed)),
            ("detail", Json::Str(self.detail.clone())),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontierSnapshot {
    pub step: usize,
    pub live_bytes: u64,
    pub frontier_after_bytes: u64,
    pub by_class: [u64; 4],
}

impl FrontierSnapshot {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("step", Json::UInt(self.step as u64)),
            ("live_bytes", Json::UInt(self.live_bytes)),
            (
                "frontier_after_bytes",
                Json::UInt(self.frontier_after_bytes),
            ),
            (
                "by_class",
                Json::object([
                    ("foundational_immutable", Json::UInt(self.by_class[0])),
                    ("established_task", Json::UInt(self.by_class[1])),
                    ("speculative", Json::UInt(self.by_class[2])),
                    ("replay_frontier", Json::UInt(self.by_class[3])),
                ]),
            ),
        ])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifiedLivenessReport {
    pub order: Vec<usize>,
    pub peak_live_bytes: u64,
    pub formula_peak_bytes: u64,
    pub formula_peak_step: usize,
    pub peak_step_matches: bool,
    pub formula_peak_matches: bool,
    pub frontier_formula_matches: bool,
    pub frontier_min_bytes: u64,
    pub frontier_min_formula_bytes: u64,
    pub frontier_min_matches: bool,
    pub peak_by_class: [u64; 4],
    pub final_by_class: [u64; 4],
    pub total_by_class: [u64; 4],
    pub speculative_retained_final: u64,
    pub outputs_not_speculative: bool,
    pub replay_peak_matches: bool,
    pub replay_final_retained_bytes: u64,
    pub trace: Vec<FrontierSnapshot>,
    pub invariant_checks: Vec<InvariantCheck>,
    pub all_invariants_hold: bool,
}

impl ClassifiedLivenessReport {
    pub fn to_json(&self) -> Json {
        let class_json = |values: [u64; 4]| {
            Json::object([
                ("foundational_immutable", Json::UInt(values[0])),
                ("established_task", Json::UInt(values[1])),
                ("speculative", Json::UInt(values[2])),
                ("replay_frontier", Json::UInt(values[3])),
            ])
        };
        Json::object([
            (
                "order",
                Json::Arr(self.order.iter().map(|n| Json::UInt(*n as u64)).collect()),
            ),
            ("peak_live_bytes", Json::UInt(self.peak_live_bytes)),
            ("formula_peak_bytes", Json::UInt(self.formula_peak_bytes)),
            (
                "formula_peak_step",
                Json::UInt(self.formula_peak_step as u64),
            ),
            ("peak_step_matches", Json::Bool(self.peak_step_matches)),
            (
                "formula_peak_matches",
                Json::Bool(self.formula_peak_matches),
            ),
            (
                "frontier_formula_matches",
                Json::Bool(self.frontier_formula_matches),
            ),
            ("frontier_min_bytes", Json::UInt(self.frontier_min_bytes)),
            (
                "frontier_min_formula_bytes",
                Json::UInt(self.frontier_min_formula_bytes),
            ),
            (
                "frontier_min_matches",
                Json::Bool(self.frontier_min_matches),
            ),
            ("peak_by_class", class_json(self.peak_by_class)),
            ("final_by_class", class_json(self.final_by_class)),
            ("total_by_class", class_json(self.total_by_class)),
            (
                "speculative_retained_final",
                Json::UInt(self.speculative_retained_final),
            ),
            (
                "outputs_not_speculative",
                Json::Bool(self.outputs_not_speculative),
            ),
            ("replay_peak_matches", Json::Bool(self.replay_peak_matches)),
            (
                "replay_final_retained_bytes",
                Json::UInt(self.replay_final_retained_bytes),
            ),
            (
                "trace",
                Json::Arr(self.trace.iter().map(FrontierSnapshot::to_json).collect()),
            ),
            (
                "invariant_checks",
                Json::Arr(
                    self.invariant_checks
                        .iter()
                        .map(InvariantCheck::to_json)
                        .collect(),
                ),
            ),
            ("all_invariants_hold", Json::Bool(self.all_invariants_hold)),
        ])
    }

    pub fn to_summary_json(&self) -> Json {
        Json::object([
            ("peak_live_bytes", Json::UInt(self.peak_live_bytes)),
            ("formula_peak_bytes", Json::UInt(self.formula_peak_bytes)),
            (
                "formula_peak_matches",
                Json::Bool(self.formula_peak_matches),
            ),
            (
                "frontier_formula_matches",
                Json::Bool(self.frontier_formula_matches),
            ),
            ("frontier_min_bytes", Json::UInt(self.frontier_min_bytes)),
            (
                "frontier_min_matches",
                Json::Bool(self.frontier_min_matches),
            ),
            (
                "speculative_retained_final",
                Json::UInt(self.speculative_retained_final),
            ),
            (
                "outputs_not_speculative",
                Json::Bool(self.outputs_not_speculative),
            ),
            ("replay_peak_matches", Json::Bool(self.replay_peak_matches)),
            ("all_invariants_hold", Json::Bool(self.all_invariants_hold)),
        ])
    }
}

/// Verify the four-class liveness invariant, the live dependency frontier
/// formula `M_pi = max_t sum_{v in L_pi(t)} s(v)`, and replay frontier
/// consistency against the existing liveness and streaming replay analysis.
pub fn check_liveness_invariants(
    graph: &DepGraph,
    order: &[usize],
    classes: &[StateClass],
) -> MemResult<ClassifiedLivenessReport> {
    graph.validate_order(order)?;
    let n = graph.nodes.len();
    if classes.len() != n {
        return err(
            "class-length",
            format!(
                "state-class vector length {} does not match graph size {n}",
                classes.len()
            ),
        );
    }
    let liveness = analyze_liveness(graph, order)?;
    let replay = replay_streaming(graph, order)?;
    let position = {
        let mut pos = vec![usize::MAX; n];
        for (t, &node) in order.iter().enumerate() {
            pos[node] = t;
        }
        pos
    };
    let mut last_use = vec![0usize; n];
    for (t, &node) in order.iter().enumerate() {
        last_use[node] = last_use[node].max(t);
        for &dep in &graph.nodes[node].deps {
            last_use[dep] = last_use[dep].max(t);
        }
    }
    for &output in &graph.outputs {
        last_use[output] = last_use[output].max(n.saturating_sub(1));
    }
    let mut trace = Vec::with_capacity(n);
    let mut peak_by_class = [0u64; 4];
    let mut total_by_class = [0u64; 4];
    for (v, node) in graph.nodes.iter().enumerate() {
        total_by_class[classes[v].index()] += node.size;
    }
    let mut formula_peak = 0u64;
    let mut formula_peak_step = 0usize;
    let mut live_set_formula_ok = true;
    let mut frontier_formula_ok = true;
    let mut partition_ok = true;
    let mut final_by_class = [0u64; 4];
    for t in 0..n {
        let mut live_bytes = 0u64;
        let mut by_class = [0u64; 4];
        for v in 0..n {
            if position[v] <= t && last_use[v] >= t {
                let size = graph.nodes[v].size;
                live_bytes = live_bytes.saturating_add(size);
                by_class[classes[v].index()] = by_class[classes[v].index()].saturating_add(size);
            }
        }
        if live_bytes != liveness.live_bytes_at_step[t] {
            live_set_formula_ok = false;
        }
        let by_class_sum: u64 = by_class.iter().sum();
        if by_class_sum != live_bytes {
            partition_ok = false;
        }
        for index in 0..4 {
            if by_class[index] > peak_by_class[index] {
                peak_by_class[index] = by_class[index];
            }
        }
        if live_bytes > formula_peak {
            formula_peak = live_bytes;
            formula_peak_step = t;
        }
        let mut after_bytes = 0u64;
        let mut after_by_class = [0u64; 4];
        for v in 0..n {
            if position[v] <= t && last_use[v] > t {
                let size = graph.nodes[v].size;
                after_bytes = after_bytes.saturating_add(size);
                after_by_class[classes[v].index()] =
                    after_by_class[classes[v].index()].saturating_add(size);
            }
        }
        if after_bytes != liveness.live_bytes_after_step[t] {
            frontier_formula_ok = false;
        }
        if t + 1 == n {
            final_by_class = after_by_class;
        }
        trace.push(FrontierSnapshot {
            step: t,
            live_bytes,
            frontier_after_bytes: after_bytes,
            by_class,
        });
    }
    let (frontier_min_formula, _) = if n >= 2 {
        let mut min_bytes = u64::MAX;
        let mut min_step = None;
        for t in 0..n - 1 {
            let bytes = trace[t].frontier_after_bytes;
            if bytes < min_bytes {
                min_bytes = bytes;
                min_step = Some(t);
            }
        }
        (min_bytes, min_step)
    } else {
        (0, None)
    };
    let formula_peak_matches = live_set_formula_ok
        && formula_peak == liveness.peak_live_bytes
        && formula_peak == replay.peak_live_bytes;
    let peak_step_matches = formula_peak_step == liveness.peak_step;
    let frontier_min_matches = frontier_min_formula == liveness.frontier_min_bytes;
    let outputs_not_speculative = graph
        .outputs
        .iter()
        .all(|&node| classes[node] != StateClass::Speculative);
    let speculative_retained_final = final_by_class[StateClass::Speculative.index()];
    let total_by_class_sum: u64 = total_by_class.iter().sum();
    let foundational_accounted =
        total_by_class_sum == graph.total_allocated_bytes() && partition_ok;
    let replay_final_retained_bytes = replay.final_retained_bytes;
    let mut checks = Vec::new();
    checks.push(InvariantCheck {
        name: "dependency_order_preserved",
        passed: true,
        detail: "graph.validate_order accepted the schedule".to_string(),
    });
    checks.push(InvariantCheck {
        name: "live_dependency_frontier_formula",
        passed: formula_peak_matches,
        detail: format!(
            "formula peak {formula_peak} vs liveness {} vs replay {}",
            liveness.peak_live_bytes, replay.peak_live_bytes
        ),
    });
    checks.push(InvariantCheck {
        name: "peak_step_formula",
        passed: peak_step_matches,
        detail: format!(
            "formula peak step {formula_peak_step} vs liveness peak step {}",
            liveness.peak_step
        ),
    });
    checks.push(InvariantCheck {
        name: "replay_frontier_formula",
        passed: frontier_formula_ok && frontier_min_matches,
        detail: format!(
            "frontier minimum formula {frontier_min_formula} vs liveness {}",
            liveness.frontier_min_bytes
        ),
    });
    checks.push(InvariantCheck {
        name: "live_set_class_partition",
        passed: partition_ok,
        detail: "live bytes partition into the four state classes at every step".to_string(),
    });
    checks.push(InvariantCheck {
        name: "foundational_immutable_accounted",
        passed: foundational_accounted,
        detail: format!(
            "sum of class totals {total_by_class_sum} vs allocated {}",
            graph.total_allocated_bytes()
        ),
    });
    checks.push(InvariantCheck {
        name: "speculative_state_reclaimed",
        passed: speculative_retained_final == 0,
        detail: format!(
            "speculative bytes retained after final step: {speculative_retained_final}"
        ),
    });
    checks.push(InvariantCheck {
        name: "outputs_not_speculative",
        passed: outputs_not_speculative,
        detail: "no output node is classified speculative".to_string(),
    });
    checks.push(InvariantCheck {
        name: "replay_streaming_matches",
        passed: replay.matches_liveness_peak,
        detail: format!(
            "replay peak {} vs liveness peak {}; final retained {}",
            replay.peak_live_bytes, liveness.peak_live_bytes, replay.final_retained_bytes
        ),
    });
    let all_invariants_hold = checks.iter().all(|check| check.passed);
    Ok(ClassifiedLivenessReport {
        order: order.to_vec(),
        peak_live_bytes: liveness.peak_live_bytes,
        formula_peak_bytes: formula_peak,
        formula_peak_step,
        peak_step_matches,
        formula_peak_matches,
        frontier_formula_matches: frontier_formula_ok && frontier_min_matches,
        frontier_min_bytes: liveness.frontier_min_bytes,
        frontier_min_formula_bytes: frontier_min_formula,
        frontier_min_matches,
        peak_by_class,
        final_by_class,
        total_by_class,
        speculative_retained_final,
        outputs_not_speculative,
        replay_peak_matches: replay.matches_liveness_peak,
        replay_final_retained_bytes,
        trace,
        invariant_checks: checks,
        all_invariants_hold,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepeatedInvariance {
    pub repeats: usize,
    pub distinct_digests: usize,
    pub invariant: bool,
    pub digest: String,
}

impl RepeatedInvariance {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("repeats", Json::UInt(self.repeats as u64)),
            ("distinct_digests", Json::UInt(self.distinct_digests as u64)),
            ("invariant", Json::Bool(self.invariant)),
            ("digest", Json::Str(self.digest.clone())),
        ])
    }
}

/// Run the liveness invariant check `repeats` times and require byte-identical
/// canonical JSON digests and all invariants to hold each time.
pub fn repeated_run_invariance(
    graph: &DepGraph,
    order: &[usize],
    classes: &[StateClass],
    repeats: usize,
) -> MemResult<RepeatedInvariance> {
    if repeats == 0 {
        return err("invalid-repeats", "repeats must be positive");
    }
    let mut digests: BTreeSet<String> = BTreeSet::new();
    let mut all_hold = true;
    let mut last_digest = String::new();
    for _ in 0..repeats {
        let report = check_liveness_invariants(graph, order, classes)?;
        all_hold &= report.all_invariants_hold;
        let encoded = json::encode(&report.to_json());
        last_digest = sha256::hex(encoded.as_bytes());
        digests.insert(last_digest.clone());
    }
    Ok(RepeatedInvariance {
        repeats,
        distinct_digests: digests.len(),
        invariant: all_hold && digests.len() == 1,
        digest: last_digest,
    })
}

/// Structural classification used only for accounting on unlabelled benchmark
/// DAGs: source nodes are foundational immutable, outputs are the replay
/// frontier, and all other nodes are established task state.
pub fn classify_structural(graph: &DepGraph) -> Vec<StateClass> {
    graph
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            if graph.outputs.contains(&index) {
                StateClass::ReplayFrontier
            } else if node.deps.is_empty() {
                StateClass::FoundationalImmutable
            } else {
                StateClass::EstablishedTask
            }
        })
        .collect()
}

fn classified_four_class_fixture() -> MemResult<(DepGraph, Vec<StateClass>)> {
    let graph = DepGraph::new(
        vec![
            DepNode {
                deps: vec![],
                size: 8,
            },
            DepNode {
                deps: vec![0],
                size: 16,
            },
            DepNode {
                deps: vec![1],
                size: 32,
            },
            DepNode {
                deps: vec![1],
                size: 24,
            },
            DepNode {
                deps: vec![2, 3],
                size: 16,
            },
            DepNode {
                deps: vec![4],
                size: 8,
            },
        ],
        vec![5],
    )?;
    let classes = vec![
        StateClass::FoundationalImmutable,
        StateClass::EstablishedTask,
        StateClass::Speculative,
        StateClass::EstablishedTask,
        StateClass::EstablishedTask,
        StateClass::ReplayFrontier,
    ];
    Ok((graph, classes))
}

/// Build the deterministic liveness-invariant report with repeated-run
/// invariance and schedule peak reductions, connected to the existing
/// pebbling/Sethi-Ullman scheduler.
pub fn build_liveness_invariant_report() -> MemResult<Json> {
    let (fixture_graph, fixture_classes) = classified_four_class_fixture()?;
    let fixture_order = fixture_graph.declaration_order()?;
    let fixture_report =
        check_liveness_invariants(&fixture_graph, &fixture_order, &fixture_classes)?;
    let fixture_repeat =
        repeated_run_invariance(&fixture_graph, &fixture_order, &fixture_classes, 8)?;

    let unbalanced = DepGraph::unbalanced_branch_pair(1, 8, 4, 16)?;
    let classes = classify_structural(&unbalanced);
    let plan = schedule_order(&unbalanced)?;
    let declaration_order = unbalanced.declaration_order()?;
    let declaration_report = check_liveness_invariants(&unbalanced, &declaration_order, &classes)?;
    let scheduled_report = check_liveness_invariants(&unbalanced, &plan.order, &classes)?;
    let scheduled_repeat = repeated_run_invariance(&unbalanced, &plan.order, &classes, 8)?;
    let reduction_ppm = if declaration_report.peak_live_bytes == 0 {
        0
    } else {
        declaration_report
            .peak_live_bytes
            .saturating_sub(scheduled_report.peak_live_bytes)
            .saturating_mul(1_000_000)
            / declaration_report.peak_live_bytes
    };

    Ok(Json::object([
        ("schema", Json::Str(LIVENESS_INVARIANT_SCHEMA.to_string())),
        ("task", Json::Str(LIVENESS_INVARIANT_TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native Rust exact owned-byte liveness/pebbling accounting; structural node-byte model, not process RSS and not HOL integration"
                    .to_string(),
            ),
        ),
        (
            "state_classes",
            Json::Arr(
                STATE_CLASSES
                    .iter()
                    .map(|class| Json::Str(class.token().to_string()))
                    .collect(),
            ),
        ),
        (
            "four_class_fixture",
            Json::object([
                (
                    "nodes",
                    Json::UInt(fixture_graph.nodes.len() as u64),
                ),
                (
                    "total_allocated_bytes",
                    Json::UInt(fixture_graph.total_allocated_bytes()),
                ),
                ("report", fixture_report.to_summary_json()),
                (
                    "class_totals",
                    Json::object([
                        (
                            "foundational_immutable",
                            Json::UInt(fixture_report.total_by_class[0]),
                        ),
                        (
                            "established_task",
                            Json::UInt(fixture_report.total_by_class[1]),
                        ),
                        ("speculative", Json::UInt(fixture_report.total_by_class[2])),
                        (
                            "replay_frontier",
                            Json::UInt(fixture_report.total_by_class[3]),
                        ),
                    ]),
                ),
                ("repeated", fixture_repeat.to_json()),
            ]),
        ),
        (
            "schedule_comparison",
            Json::object([
                ("fixture", Json::Str("unbalanced_branch_pair(1,8,4,16)".to_string())),
                ("nodes", Json::UInt(unbalanced.nodes.len() as u64)),
                (
                    "declaration_peak_bytes",
                    Json::UInt(declaration_report.peak_live_bytes),
                ),
                (
                    "scheduled_peak_bytes",
                    Json::UInt(scheduled_report.peak_live_bytes),
                ),
                ("scheduler_method", Json::Str(plan.method.clone())),
                ("reduction_ppm", Json::UInt(reduction_ppm)),
                (
                    "candidates",
                    Json::Arr(
                        plan.candidates
                            .iter()
                            .map(|candidate| {
                                Json::object([
                                    ("method", Json::Str(candidate.method.clone())),
                                    (
                                        "peak_live_bytes",
                                        Json::UInt(candidate.peak_live_bytes),
                                    ),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "declaration_invariants_hold",
                    Json::Bool(declaration_report.all_invariants_hold),
                ),
                (
                    "scheduled_invariants_hold",
                    Json::Bool(scheduled_report.all_invariants_hold),
                ),
                ("repeated", scheduled_repeat.to_json()),
            ]),
        ),
        (
            "measurements",
            Json::object([
                ("repeated_runs", Json::UInt(8)),
                (
                    "fixture_distinct_digests",
                    Json::UInt(fixture_repeat.distinct_digests as u64),
                ),
                (
                    "schedule_distinct_digests",
                    Json::UInt(scheduled_repeat.distinct_digests as u64),
                ),
                (
                    "peak_reduction_ppm",
                    Json::UInt(reduction_ppm),
                ),
                (
                    "repeated_invariance_holds",
                    Json::Bool(fixture_repeat.invariant && scheduled_repeat.invariant),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "All byte values are exact structural node-size accounting under the declared graph model; they are not process RSS measurements."
                        .to_string(),
                ),
                Json::Str(
                    "No HOL Light integration or emitted-script ordering is claimed; this is a native liveness/scheduler invariant prototype."
                        .to_string(),
                ),
                Json::Str(
                    "The schedule comparison uses one small committed-style fixture graph within the exact schedule node limit; the four-class fixture is synthetic."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
