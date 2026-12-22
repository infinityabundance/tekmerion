//! Persistent canonical immutable mathematical DAG (T11.123.3).
//!
//! **Not on the verdict path.** This is a Rust-native prototype for the
//! T11.123 memory-efficiency programme. It is deliberately independent of the
//! HOL Light emitter and does not replace kernel adjudication.
//!
//! The representation is:
//!
//! * immutable [`NodeData`] values in an arena, addressed by the compact typed
//!   [`NodeId`] (`u32` newtype);
//! * a bounded content-keyed interning table (FIFO/oldest eviction) that shares
//!   structurally identical subexpressions and never retains nodes through the
//!   table alone;
//! * content digests over canonical node descriptions for cross-store identity;
//! * exact structural equality (identity fast path, then recursive comparison,
//!   never hash equality alone);
//! * declared rewrite rules with certificates. Semantic equivalence is accepted
//!   only by identity or by a certificate that is replayed structurally against
//!   the DAG;
//! * copy-on-write persistent state (`Rc<BTreeMap<Name, NodeId>>`);
//! * a compact binary snapshot format with a SHA-256 trailer;
//! * exact owned-byte accounting of stored nodes versus the fully expanded
//!   tree baseline.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::rc::Rc;

use sha2::{Digest as _, Sha256};

use crate::tools::mathematical_transaction::{MathNode, WeakInterner};
use crate::tools::sha256;

/// Default bound for the interning table. Callers may choose a smaller limit;
/// zero is refused (a zero-entry table cannot intern anything and would make
/// every node a silent miss).
pub const DEFAULT_INTERN_TABLE_ENTRIES: usize = 65_536;

/// Magic and version of the compact binary snapshot.
const SNAPSHOT_MAGIC: &[u8; 8] = b"TMEMDAG1";
const SNAPSHOT_VERSION: u16 = 1;

/// Typed compact node identifier (4 bytes on the wire and in memory).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct NodeId(u32);

impl NodeId {
    pub fn from_raw(raw: u32) -> NodeId {
        NodeId(raw)
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "n{}", self.0)
    }
}

/// Typed node kind. The kind is part of the canonical description and digest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum NodeKind {
    Atom = 0,
    Symbol = 1,
    Add = 2,
    Mul = 3,
    Neg = 4,
    Eq = 5,
    Le = 6,
    And = 7,
    Or = 8,
    Not = 9,
    ProofStep = 10,
    Certificate = 11,
    Obligation = 12,
    Inductive = 13,
    Other = 14,
}

impl NodeKind {
    pub fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Option<NodeKind> {
        Some(match tag {
            0 => NodeKind::Atom,
            1 => NodeKind::Symbol,
            2 => NodeKind::Add,
            3 => NodeKind::Mul,
            4 => NodeKind::Neg,
            5 => NodeKind::Eq,
            6 => NodeKind::Le,
            7 => NodeKind::And,
            8 => NodeKind::Or,
            9 => NodeKind::Not,
            10 => NodeKind::ProofStep,
            11 => NodeKind::Certificate,
            12 => NodeKind::Obligation,
            13 => NodeKind::Inductive,
            14 => NodeKind::Other,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Atom => "atom",
            NodeKind::Symbol => "symbol",
            NodeKind::Add => "add",
            NodeKind::Mul => "mul",
            NodeKind::Neg => "neg",
            NodeKind::Eq => "eq",
            NodeKind::Le => "le",
            NodeKind::And => "and",
            NodeKind::Or => "or",
            NodeKind::Not => "not",
            NodeKind::ProofStep => "proof_step",
            NodeKind::Certificate => "certificate",
            NodeKind::Obligation => "obligation",
            NodeKind::Inductive => "inductive",
            NodeKind::Other => "other",
        }
    }
}

/// Canonical node description used as the interning key and as the structural
/// equality target.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct NodeDesc {
    pub kind: NodeKind,
    pub op: String,
    pub label: String,
    pub children: Vec<NodeId>,
}

/// One immutable stored node.
#[derive(Clone, Debug)]
pub struct NodeData {
    pub id: NodeId,
    pub desc: NodeDesc,
    pub digest: [u8; 32],
    /// Owned bytes of this node: `size_of::<NodeData>()` plus the heap
    /// capacities of `op`, `label`, and `children`.
    pub own_bytes: u64,
    pub depth: u32,
    pub expanded_nodes: u64,
    pub expanded_bytes: u64,
}

/// Error type with a stable machine-readable code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemError {
    pub code: &'static str,
    pub message: String,
}

impl MemError {
    pub fn new(code: &'static str, message: impl Into<String>) -> MemError {
        MemError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for MemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for MemError {}

pub type MemResult<T> = Result<T, MemError>;

fn err<T>(code: &'static str, message: impl Into<String>) -> MemResult<T> {
    Err(MemError::new(code, message))
}

/// Cumulative interning statistics for one DAG arena.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DagStats {
    pub intern_hits: u64,
    pub intern_misses: u64,
    pub table_evictions: u64,
}

/// Exact deterministic accounting for a set of roots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DagAccounting {
    pub unique_nodes: u64,
    pub expanded_nodes: u64,
    pub stored_bytes: u64,
    pub expanded_bytes: u64,
    pub sharing_ratio_ppm: u64,
    pub snapshot_bytes: u64,
    pub table_entries: u64,
    pub table_max_entries: u64,
    pub table_evictions: u64,
    pub intern_hits: u64,
    pub intern_misses: u64,
    pub max_depth: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactionReport {
    pub nodes_before: u64,
    pub nodes_after: u64,
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub orphan_nodes_removed: u64,
    pub duplicate_nodes_merged: u64,
}

/// A declared rewrite rule. Only rules with small, structurally checkable
/// right-hand sides are included; the certificate is replayed, not trusted.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum RewriteRule {
    AddCommute = 1,
    MulCommute = 2,
    AddZeroLeft = 3,
    AddZeroRight = 4,
    MulOneLeft = 5,
    MulOneRight = 6,
    NegNeg = 7,
    EqSym = 8,
    AddAssocRight = 9,
}

impl RewriteRule {
    pub fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Option<RewriteRule> {
        Some(match tag {
            1 => RewriteRule::AddCommute,
            2 => RewriteRule::MulCommute,
            3 => RewriteRule::AddZeroLeft,
            4 => RewriteRule::AddZeroRight,
            5 => RewriteRule::MulOneLeft,
            6 => RewriteRule::MulOneRight,
            7 => RewriteRule::NegNeg,
            8 => RewriteRule::EqSym,
            9 => RewriteRule::AddAssocRight,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            RewriteRule::AddCommute => "add-commute",
            RewriteRule::MulCommute => "mul-commute",
            RewriteRule::AddZeroLeft => "add-zero-left",
            RewriteRule::AddZeroRight => "add-zero-right",
            RewriteRule::MulOneLeft => "mul-one-left",
            RewriteRule::MulOneRight => "mul-one-right",
            RewriteRule::NegNeg => "neg-neg",
            RewriteRule::EqSym => "eq-sym",
            RewriteRule::AddAssocRight => "add-assoc-right",
        }
    }
}

/// A transformation certificate binds one declared rule to its input and output
/// nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformationCert {
    pub rule: RewriteRule,
    pub input: NodeId,
    pub output: NodeId,
}

/// An equivalence claim carrying both digests and an optional certificate.
/// This exists so tests (and callers) can present a hash-equality claim that
/// contains no valid transformation proof; the verifier must refuse it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EquivalenceClaim {
    pub left: NodeId,
    pub right: NodeId,
    pub left_digest: [u8; 32],
    pub right_digest: [u8; 32],
    pub certificate: Option<TransformationCert>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EquivalenceWitness {
    Identity,
    Certified(RewriteRule),
}

/// A persistent, copy-on-write map from mathematical names to DAG node ids.
#[derive(Clone, Debug)]
pub struct PersistentState {
    inner: Rc<BTreeMap<String, NodeId>>,
}

impl Default for PersistentState {
    fn default() -> Self {
        PersistentState::new()
    }
}

impl PersistentState {
    pub fn new() -> Self {
        PersistentState {
            inner: Rc::new(BTreeMap::new()),
        }
    }

    pub fn from_pairs(pairs: &[(&str, NodeId)]) -> MemResult<Self> {
        let mut map = BTreeMap::new();
        for (key, value) in pairs {
            if key.is_empty() {
                return err("empty-state-key", "state key must not be empty");
            }
            map.insert((*key).to_string(), *value);
        }
        Ok(PersistentState {
            inner: Rc::new(map),
        })
    }

    pub fn get(&self, key: &str) -> Option<NodeId> {
        self.inner.get(key).copied()
    }

    pub fn insert(&mut self, key: &str, value: NodeId) -> MemResult<Option<NodeId>> {
        if key.is_empty() {
            return err("empty-state-key", "state key must not be empty");
        }
        Ok(Rc::make_mut(&mut self.inner).insert(key.to_string(), value))
    }

    pub fn remove(&mut self, key: &str) -> Option<NodeId> {
        Rc::make_mut(&mut self.inner).remove(key)
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn entries(&self) -> Vec<(String, NodeId)> {
        self.inner
            .iter()
            .map(|(key, value)| (key.clone(), *value))
            .collect()
    }

    /// True while two handles still share the same immutable map allocation.
    pub fn shares_storage(&self, other: &PersistentState) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }

    pub fn state_digest(&self, dag: &CanonicalDag) -> MemResult<String> {
        let mut payload = String::new();
        for (key, id) in self.inner.iter() {
            let node = dag.node(*id)?;
            payload.push_str(key);
            payload.push('=');
            payload.push_str(&hex32(&node.digest));
            payload.push('\n');
        }
        Ok(sha256::hex(payload.as_bytes()))
    }
}

fn hex32(digest: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

fn digest_node(kind: NodeKind, op: &str, label: &str, child_digests: &[[u8; 32]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"tekmerion.memory-efficiency.dag.node.v1\0");
    hasher.update([kind.tag()]);
    hasher.update((op.as_bytes().len() as u32).to_le_bytes());
    hasher.update(op.as_bytes());
    hasher.update((label.as_bytes().len() as u32).to_le_bytes());
    hasher.update(label.as_bytes());
    hasher.update((child_digests.len() as u32).to_le_bytes());
    for child in child_digests {
        hasher.update(child);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Hash-consed immutable mathematical DAG arena with bounded interning.
#[derive(Clone, Debug)]
pub struct CanonicalDag {
    nodes: Vec<NodeData>,
    table: HashMap<NodeDesc, NodeId>,
    order: VecDeque<(NodeDesc, NodeId)>,
    max_table_entries: usize,
    stats: DagStats,
}

impl Default for CanonicalDag {
    fn default() -> Self {
        CanonicalDag {
            nodes: Vec::new(),
            table: HashMap::new(),
            order: VecDeque::new(),
            max_table_entries: DEFAULT_INTERN_TABLE_ENTRIES,
            stats: DagStats::default(),
        }
    }
}

impl CanonicalDag {
    pub fn new(max_table_entries: usize) -> MemResult<Self> {
        if max_table_entries == 0 {
            return err(
                "invalid-table-bound",
                "interning table bound must be positive",
            );
        }
        Ok(CanonicalDag {
            nodes: Vec::new(),
            table: HashMap::new(),
            order: VecDeque::new(),
            max_table_entries,
            stats: DagStats::default(),
        })
    }

    pub fn max_table_entries(&self) -> usize {
        self.max_table_entries
    }

    pub fn table_len(&self) -> usize {
        self.table.len()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn stats(&self) -> &DagStats {
        &self.stats
    }

    pub fn node(&self, id: NodeId) -> MemResult<&NodeData> {
        self.nodes.get(id.raw() as usize).ok_or_else(|| {
            MemError::new(
                "missing-node",
                format!("node {} is not in this DAG arena", id.raw()),
            )
        })
    }

    pub fn get(&self, id: NodeId) -> Option<&NodeData> {
        self.nodes.get(id.raw() as usize)
    }

    pub fn node_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len()).map(|i| NodeId(i as u32))
    }

    pub fn constant(&mut self, text: &str) -> MemResult<NodeId> {
        if text.is_empty() {
            return err("empty-constant", "constant token must not be empty");
        }
        let (id, _) = self.intern(NodeKind::Atom, text, text, &[])?;
        Ok(id)
    }

    pub fn zero(&mut self) -> MemResult<NodeId> {
        self.constant("0")
    }

    pub fn one(&mut self) -> MemResult<NodeId> {
        self.constant("1")
    }

    pub fn atom(&mut self, name: &str) -> MemResult<NodeId> {
        let (id, _) = self.intern(NodeKind::Atom, "atom", name, &[])?;
        Ok(id)
    }

    /// Intern `(kind, op, label, children)`.
    ///
    /// Returns `(id, created)`. A table hit reuses the existing node. A miss
    /// appends one immutable node and may evict the oldest interning-table
    /// entry if the declared table bound is exceeded. Evicting a table entry
    /// never invalidates a [`NodeId`] or frees an arena node; this is an
    /// explicit bounded-retention choice. [`Self::compact`] reclaims orphaned
    /// arena nodes.
    pub fn intern(
        &mut self,
        kind: NodeKind,
        op: &str,
        label: &str,
        children: &[NodeId],
    ) -> MemResult<(NodeId, bool)> {
        if op.len() > u32::MAX as usize || label.len() > u32::MAX as usize {
            return err("oversized-description", "op/label exceeds u32 length");
        }
        for child in children {
            if self.get(*child).is_none() {
                return err(
                    "missing-child",
                    format!("child node {} is not in this DAG arena", child.raw()),
                );
            }
        }
        let desc = NodeDesc {
            kind,
            op: op.to_string(),
            label: label.to_string(),
            children: children.to_vec(),
        };
        if let Some(existing) = self.table.get(&desc) {
            self.stats.intern_hits = self.stats.intern_hits.saturating_add(1);
            return Ok((*existing, false));
        }

        let mut child_digests = Vec::with_capacity(children.len());
        let mut depth = 0u32;
        let mut expanded_nodes = 1u64;
        let mut expanded_bytes = 0u64;
        for child in children {
            let child_node = self.node(*child)?;
            child_digests.push(child_node.digest);
            depth = depth.max(child_node.depth.saturating_add(1));
            expanded_nodes = expanded_nodes
                .checked_add(child_node.expanded_nodes)
                .ok_or_else(|| {
                    MemError::new("accounting-overflow", "expanded node count overflow")
                })?;
            expanded_bytes = expanded_bytes
                .checked_add(child_node.expanded_bytes)
                .ok_or_else(|| {
                    MemError::new("accounting-overflow", "expanded byte count overflow")
                })?;
        }
        let digest = digest_node(kind, op, label, &child_digests);
        let own_bytes = compute_own_bytes(&desc)?;
        expanded_bytes = expanded_bytes
            .checked_add(own_bytes)
            .ok_or_else(|| MemError::new("accounting-overflow", "expanded byte count overflow"))?;
        let raw = self.nodes.len();
        if raw >= u32::MAX as usize {
            return err("node-id-exhausted", "node id space is exhausted");
        }
        let id = NodeId(raw as u32);
        let data = NodeData {
            id,
            desc: desc.clone(),
            digest,
            own_bytes,
            depth,
            expanded_nodes,
            expanded_bytes,
        };
        self.nodes.push(data);
        self.table.insert(desc.clone(), id);
        self.order.push_back((desc, id));
        self.stats.intern_misses = self.stats.intern_misses.saturating_add(1);
        self.enforce_table_bound();
        Ok((id, true))
    }

    fn enforce_table_bound(&mut self) {
        while self.table.len() > self.max_table_entries {
            let Some((key, id)) = self.order.pop_front() else {
                break;
            };
            if self.table.get(&key) == Some(&id) {
                self.table.remove(&key);
                self.stats.table_evictions = self.stats.table_evictions.saturating_add(1);
            }
        }
    }

    pub fn set_max_table_entries(&mut self, max_table_entries: usize) -> MemResult<()> {
        if max_table_entries == 0 {
            return err(
                "invalid-table-bound",
                "interning table bound must be positive",
            );
        }
        self.max_table_entries = max_table_entries;
        self.enforce_table_bound();
        Ok(())
    }

    pub fn reachable_ids(&self, roots: &[NodeId]) -> MemResult<Vec<NodeId>> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<NodeId> = Vec::new();
        for root in roots {
            if self.get(*root).is_none() {
                return err(
                    "missing-node",
                    format!("root node {} is not in this DAG arena", root.raw()),
                );
            }
            stack.push(*root);
        }
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            for child in &self.node(id)?.desc.children {
                stack.push(*child);
            }
        }
        Ok(seen.into_iter().collect())
    }

    /// Exact structural equality. NodeId equality is the fast identity path;
    /// otherwise every kind/op/label/child edge is compared recursively.
    pub fn structural_eq(&self, a: NodeId, b: NodeId) -> MemResult<bool> {
        self.node(a)?;
        self.node(b)?;
        let mut memo: HashMap<(u32, u32), bool> = HashMap::new();
        self.structural_eq_inner(a, b, &mut memo)
    }

    fn structural_eq_inner(
        &self,
        a: NodeId,
        b: NodeId,
        memo: &mut HashMap<(u32, u32), bool>,
    ) -> MemResult<bool> {
        if a == b {
            return Ok(true);
        }
        let key = (a.raw(), b.raw());
        if let Some(value) = memo.get(&key) {
            return Ok(*value);
        }
        let left = self.node(a)?;
        let right = self.node(b)?;
        if left.digest != right.digest {
            memo.insert(key, false);
            return Ok(false);
        }
        let equal = left.desc.kind == right.desc.kind
            && left.desc.op == right.desc.op
            && left.desc.label == right.desc.label
            && left.desc.children.len() == right.desc.children.len();
        if !equal {
            memo.insert(key, false);
            return Ok(false);
        }
        for (lc, rc) in left.desc.children.iter().zip(right.desc.children.iter()) {
            if !self.structural_eq_inner(*lc, *rc, memo)? {
                memo.insert(key, false);
                return Ok(false);
            }
        }
        memo.insert(key, true);
        Ok(true)
    }

    /// Verify that a claimed description and optional digest really describe
    /// the node. A tampered description (or a colliding claimed digest) is
    /// refused; digest equality alone is never accepted as a description.
    pub fn verify_description(
        &self,
        id: NodeId,
        claimed: &NodeDesc,
        claimed_digest: Option<&[u8; 32]>,
    ) -> MemResult<()> {
        let node = self.node(id)?;
        if &node.desc != claimed {
            return err(
                "description-mismatch",
                format!("node {} does not have the claimed description", id.raw()),
            );
        }
        let mut child_digests = Vec::with_capacity(claimed.children.len());
        for child in &claimed.children {
            let child_node = self.node(*child)?;
            child_digests.push(child_node.digest);
        }
        let recomputed = digest_node(claimed.kind, &claimed.op, &claimed.label, &child_digests);
        if recomputed != node.digest {
            return err(
                "digest-mismatch",
                format!(
                    "node {} digest does not match its canonical description",
                    id.raw()
                ),
            );
        }
        if let Some(digest) = claimed_digest {
            if digest != &node.digest {
                return err(
                    "digest-mismatch",
                    format!("node {} does not have the claimed digest", id.raw()),
                );
            }
        }
        Ok(())
    }

    pub fn verify_digest(&self, id: NodeId, claimed_digest: &[u8; 32]) -> MemResult<()> {
        let node = self.node(id)?;
        if &node.digest != claimed_digest {
            return err(
                "digest-mismatch",
                format!("node {} does not have the claimed digest", id.raw()),
            );
        }
        Ok(())
    }

    fn is_constant_token(&self, id: NodeId, token: &str) -> MemResult<bool> {
        let node = self.node(id)?;
        Ok(node.desc.kind == NodeKind::Atom && node.desc.op == token)
    }

    fn expected_rule_output(&self, rule: RewriteRule, input: NodeId) -> MemResult<NodeDesc> {
        let node = self.node(input)?;
        let desc = &node.desc;
        match rule {
            RewriteRule::AddCommute | RewriteRule::MulCommute | RewriteRule::EqSym => {
                let expected_kind = match rule {
                    RewriteRule::AddCommute => NodeKind::Add,
                    RewriteRule::MulCommute => NodeKind::Mul,
                    RewriteRule::EqSym => NodeKind::Eq,
                    _ => unreachable!(),
                };
                if desc.kind != expected_kind || desc.children.len() != 2 {
                    return err(
                        "rewrite-shape",
                        format!(
                            "rule {} requires a binary {} node, got {} with {} children",
                            rule.name(),
                            expected_kind.name(),
                            desc.kind.name(),
                            desc.children.len()
                        ),
                    );
                }
                Ok(NodeDesc {
                    kind: desc.kind,
                    op: desc.op.clone(),
                    label: desc.label.clone(),
                    children: vec![desc.children[1], desc.children[0]],
                })
            }
            RewriteRule::AddZeroLeft | RewriteRule::AddZeroRight => {
                if desc.kind != NodeKind::Add || desc.children.len() != 2 {
                    return err("rewrite-shape", "add-zero rule requires a binary Add node");
                }
                let (zero_pos, other_pos) = match rule {
                    RewriteRule::AddZeroLeft => (0usize, 1usize),
                    RewriteRule::AddZeroRight => (1usize, 0usize),
                    _ => unreachable!(),
                };
                if !self.is_constant_token(desc.children[zero_pos], "0")? {
                    return err("rewrite-shape", "add-zero rule requires a literal 0 child");
                }
                let other = self.node(desc.children[other_pos])?;
                Ok(other.desc.clone())
            }
            RewriteRule::MulOneLeft | RewriteRule::MulOneRight => {
                if desc.kind != NodeKind::Mul || desc.children.len() != 2 {
                    return err("rewrite-shape", "mul-one rule requires a binary Mul node");
                }
                let (one_pos, other_pos) = match rule {
                    RewriteRule::MulOneLeft => (0usize, 1usize),
                    RewriteRule::MulOneRight => (1usize, 0usize),
                    _ => unreachable!(),
                };
                if !self.is_constant_token(desc.children[one_pos], "1")? {
                    return err("rewrite-shape", "mul-one rule requires a literal 1 child");
                }
                let other = self.node(desc.children[other_pos])?;
                Ok(other.desc.clone())
            }
            RewriteRule::NegNeg => {
                if desc.kind != NodeKind::Neg || desc.children.len() != 1 {
                    return err("rewrite-shape", "neg-neg rule requires a unary Neg node");
                }
                let inner = self.node(desc.children[0])?;
                if inner.desc.kind != NodeKind::Neg || inner.desc.children.len() != 1 {
                    return err(
                        "rewrite-shape",
                        "neg-neg rule requires a Neg child of a Neg node",
                    );
                }
                let result = self.node(inner.desc.children[0])?;
                Ok(result.desc.clone())
            }
            RewriteRule::AddAssocRight => {
                if desc.kind != NodeKind::Add || desc.children.len() != 2 {
                    return err("rewrite-shape", "add-assoc rule requires a binary Add node");
                }
                let left = self.node(desc.children[0])?;
                if left.desc.kind != NodeKind::Add || left.desc.children.len() != 2 {
                    return err("rewrite-shape", "add-assoc rule requires an Add left child");
                }
                let a = left.desc.children[0];
                let b = left.desc.children[1];
                let c = desc.children[1];
                // The output is Add(a, Add(b,c)); "Add(b,c)" must already be a
                // node in the DAG with the input's op/label. The caller must
                // intern it first (the certifier below does so).
                let mut found: Option<NodeDesc> = None;
                for candidate in self.nodes.iter() {
                    if candidate.desc.kind == NodeKind::Add
                        && candidate.desc.op == desc.op
                        && candidate.desc.label == desc.label
                        && candidate.desc.children == vec![b, c]
                    {
                        found = Some(NodeDesc {
                            kind: desc.kind,
                            op: desc.op.clone(),
                            label: desc.label.clone(),
                            children: vec![a, candidate.id],
                        });
                        break;
                    }
                }
                found.ok_or_else(|| {
                    MemError::new(
                        "rewrite-missing-intermediate",
                        "add-assoc-right requires the inner Add(b,c) node to exist",
                    )
                })
            }
        }
    }

    /// Validate a transformation certificate by replaying its rule against the
    /// DAG. The certificate is accepted only if the input has the rule's shape
    /// and the output node's canonical description is exactly the rule result.
    pub fn validate_transformation(&self, cert: &TransformationCert) -> MemResult<()> {
        let expected = self.expected_rule_output(cert.rule, cert.input)?;
        let output = self.node(cert.output)?;
        if output.desc != expected {
            return err(
                "certificate-mismatch",
                format!(
                    "certificate for rule {} does not derive node {} from node {}",
                    cert.rule.name(),
                    cert.output.raw(),
                    cert.input.raw()
                ),
            );
        }
        Ok(())
    }

    /// Apply a declared rule to `input`, interning the result, and return its
    /// certificate. No semantic claim is made until validation is replayed.
    pub fn certify_rule(
        &mut self,
        rule: RewriteRule,
        input: NodeId,
    ) -> MemResult<TransformationCert> {
        let expected = self.expected_rule_output(rule, input)?;
        // expected_rule_output may require an existing intermediate for
        // AddAssocRight; for the other rules it always returns a description.
        let (output, _) = self.intern(
            expected.kind,
            &expected.op,
            &expected.label,
            &expected.children,
        )?;
        let cert = TransformationCert {
            rule,
            input,
            output,
        };
        self.validate_transformation(&cert)?;
        Ok(cert)
    }

    /// Apply AddAssocRight by first interning the inner `Add(b,c)` node.
    pub fn certify_add_assoc_right(&mut self, input: NodeId) -> MemResult<TransformationCert> {
        let node = self.node(input)?;
        if node.desc.kind != NodeKind::Add || node.desc.children.len() != 2 {
            return err("rewrite-shape", "add-assoc rule requires a binary Add node");
        }
        let left = self.node(node.desc.children[0])?;
        if left.desc.kind != NodeKind::Add || left.desc.children.len() != 2 {
            return err("rewrite-shape", "add-assoc rule requires an Add left child");
        }
        let a = left.desc.children[0];
        let b = left.desc.children[1];
        let c = node.desc.children[1];
        let op = node.desc.op.clone();
        let label = node.desc.label.clone();
        let (inner, _) = self.intern(NodeKind::Add, &op, &label, &[b, c])?;
        let (output, _) = self.intern(NodeKind::Add, &op, &label, &[a, inner])?;
        let cert = TransformationCert {
            rule: RewriteRule::AddAssocRight,
            input,
            output,
        };
        self.validate_transformation(&cert)?;
        Ok(cert)
    }

    /// Accept semantic equivalence only by identity or by a certificate that
    /// binds `a -> b` and validates structurally.
    pub fn certified_equivalent(
        &self,
        a: NodeId,
        b: NodeId,
        cert: &TransformationCert,
    ) -> MemResult<bool> {
        self.node(a)?;
        self.node(b)?;
        if a == b {
            return Ok(true);
        }
        if cert.input != a || cert.output != b {
            return err(
                "certificate-binding",
                "certificate endpoints do not match the claimed pair",
            );
        }
        self.validate_transformation(cert)?;
        Ok(true)
    }

    /// Verify an explicit equivalence claim. Digest equality alone is not a
    /// proof: mismatched claimed digests are refused, and distinct nodes need a
    /// valid transformation certificate.
    pub fn verify_equivalence_claim(
        &self,
        claim: &EquivalenceClaim,
    ) -> MemResult<EquivalenceWitness> {
        let left = self.node(claim.left)?;
        let right = self.node(claim.right)?;
        if left.digest != claim.left_digest || right.digest != claim.right_digest {
            return err(
                "digest-mismatch",
                "equivalence claim digests do not match the referenced nodes",
            );
        }
        if claim.left == claim.right {
            return Ok(EquivalenceWitness::Identity);
        }
        let Some(cert) = &claim.certificate else {
            return err(
                "certificate-required",
                "distinct nodes require a validated transformation certificate",
            );
        };
        if !self.certified_equivalent(claim.left, claim.right, cert)? {
            return err(
                "certificate-required",
                "transformation certificate did not validate",
            );
        }
        Ok(EquivalenceWitness::Certified(cert.rule))
    }

    /// Exact owned-byte accounting for `roots`. `stored_bytes` counts each
    /// reachable unique node once; `expanded_bytes` counts each root's fully
    /// expanded tree, so repeated roots or shared subexpressions are counted
    /// as duplication in the baseline. `snapshot_bytes` is the compact binary
    /// encoding of the reachable subgraph.
    pub fn accounting(&self, roots: &[NodeId]) -> MemResult<DagAccounting> {
        let reachable = self.reachable_ids(roots)?;
        let mut stored_bytes = 0u64;
        let mut max_depth = 0u32;
        for id in &reachable {
            let node = self.node(*id)?;
            stored_bytes = stored_bytes
                .checked_add(node.own_bytes)
                .ok_or_else(|| MemError::new("accounting-overflow", "stored byte overflow"))?;
            max_depth = max_depth.max(node.depth);
        }
        let mut expanded_bytes = 0u64;
        let mut expanded_nodes = 0u64;
        for root in roots {
            let node = self.node(*root)?;
            expanded_bytes = expanded_bytes
                .checked_add(node.expanded_bytes)
                .ok_or_else(|| MemError::new("accounting-overflow", "expanded byte overflow"))?;
            expanded_nodes = expanded_nodes
                .checked_add(node.expanded_nodes)
                .ok_or_else(|| MemError::new("accounting-overflow", "expanded node overflow"))?;
        }
        let sharing_ratio_ppm = if stored_bytes == 0 {
            0
        } else {
            (expanded_bytes.saturating_mul(1_000_000)) / stored_bytes
        };
        let snapshot = self.encode_reachable_snapshot(roots)?;
        Ok(DagAccounting {
            unique_nodes: reachable.len() as u64,
            expanded_nodes,
            stored_bytes,
            expanded_bytes,
            sharing_ratio_ppm,
            snapshot_bytes: snapshot.len() as u64,
            table_entries: self.table.len() as u64,
            table_max_entries: self.max_table_entries as u64,
            table_evictions: self.stats.table_evictions,
            intern_hits: self.stats.intern_hits,
            intern_misses: self.stats.intern_misses,
            max_depth,
        })
    }

    /// Reclaim unreachable arena nodes and rebuild the interning table from
    /// the given roots. Returns before/after counts and bytes.
    pub fn compact(&mut self, roots: &[NodeId]) -> MemResult<CompactionReport> {
        let reachable_before = self.reachable_ids(roots)?;
        let nodes_before = self.nodes.len() as u64;
        let bytes_before = self.nodes.iter().map(|n| n.own_bytes).sum::<u64>();
        let mut new_dag = CanonicalDag::new(self.max_table_entries)?;
        let mut memo: HashMap<NodeId, NodeId> = HashMap::new();
        for root in roots {
            self.copy_node(*root, &mut new_dag, &mut memo)?;
        }
        let nodes_after = new_dag.nodes.len() as u64;
        let bytes_after = new_dag.nodes.iter().map(|n| n.own_bytes).sum::<u64>();
        self.nodes = new_dag.nodes;
        self.table = new_dag.table;
        self.order = new_dag.order;
        self.stats = new_dag.stats;
        let reachable_count = reachable_before.len() as u64;
        Ok(CompactionReport {
            nodes_before,
            nodes_after,
            bytes_before,
            bytes_after,
            orphan_nodes_removed: nodes_before.saturating_sub(reachable_count),
            duplicate_nodes_merged: reachable_count.saturating_sub(nodes_after),
        })
    }

    fn copy_node(
        &self,
        id: NodeId,
        target: &mut CanonicalDag,
        memo: &mut HashMap<NodeId, NodeId>,
    ) -> MemResult<NodeId> {
        if let Some(existing) = memo.get(&id) {
            return Ok(*existing);
        }
        let node = self.node(id)?;
        let mut children = Vec::with_capacity(node.desc.children.len());
        for child in &node.desc.children {
            children.push(self.copy_node(*child, target, memo)?);
        }
        let (new_id, _) =
            target.intern(node.desc.kind, &node.desc.op, &node.desc.label, &children)?;
        memo.insert(id, new_id);
        Ok(new_id)
    }

    fn encode_nodes_and_bindings(
        &self,
        roots: &[NodeId],
        bindings: &[(String, NodeId)],
    ) -> MemResult<Vec<u8>> {
        let reachable = self.reachable_ids(roots)?;
        let mut out = Vec::new();
        out.extend_from_slice(SNAPSHOT_MAGIC);
        out.extend_from_slice(&SNAPSHOT_VERSION.to_le_bytes());
        put_u32(&mut out, reachable.len() as u32)?;
        for id in &reachable {
            let node = self.node(*id)?;
            put_u32(&mut out, id.raw())?;
            out.push(node.desc.kind.tag());
            put_str(&mut out, &node.desc.op)?;
            put_str(&mut out, &node.desc.label)?;
            put_u32(&mut out, node.desc.children.len() as u32)?;
            for child in &node.desc.children {
                put_u32(&mut out, child.raw())?;
            }
        }
        let mut sorted_bindings = bindings.to_vec();
        sorted_bindings.sort_by(|a, b| a.0.cmp(&b.0));
        for pair in sorted_bindings.windows(2) {
            if pair[0].0 == pair[1].0 {
                return err("duplicate-binding", "duplicate state binding in snapshot");
            }
        }
        put_u32(&mut out, sorted_bindings.len() as u32)?;
        for (key, id) in &sorted_bindings {
            put_str(&mut out, key)?;
            put_u32(&mut out, id.raw())?;
        }
        let digest = Sha256::digest(&out);
        out.extend_from_slice(&digest);
        Ok(out)
    }

    pub fn encode_reachable_snapshot(&self, roots: &[NodeId]) -> MemResult<Vec<u8>> {
        self.encode_nodes_and_bindings(roots, &[])
    }

    pub fn encode_compact_snapshot(&self) -> MemResult<Vec<u8>> {
        let all: Vec<NodeId> = self.node_ids().collect();
        self.encode_reachable_snapshot(&all)
    }

    pub fn encode_state_snapshot(&self, state: &PersistentState) -> MemResult<Vec<u8>> {
        let bindings = state.entries();
        let roots: Vec<NodeId> = bindings.iter().map(|(_, id)| *id).collect();
        self.encode_nodes_and_bindings(&roots, &bindings)
    }

    /// Decode a compact binary snapshot, verifying magic, version, structural
    /// references and the SHA-256 trailer. Any malformed/truncated/tampered
    /// input is refused.
    pub fn decode_state_snapshot(
        bytes: &[u8],
        max_table_entries: usize,
    ) -> MemResult<(CanonicalDag, PersistentState)> {
        if bytes.len() < 8 + 2 + 4 + 32 {
            return err(
                "snapshot-too-short",
                "snapshot is shorter than its header/trailer",
            );
        }
        if &bytes[..8] != SNAPSHOT_MAGIC {
            return err("snapshot-magic", "snapshot magic does not match");
        }
        let payload_len = bytes.len() - 32;
        let expected = Sha256::digest(&bytes[..payload_len]);
        if expected.as_slice() != &bytes[payload_len..] {
            return err("snapshot-trailer", "snapshot SHA-256 trailer mismatch");
        }
        let payload = &bytes[..payload_len];
        let mut cursor = 8usize;
        let version = read_u16(payload, &mut cursor)?;
        if version != SNAPSHOT_VERSION {
            return err(
                "snapshot-version",
                format!("unsupported snapshot version {version}"),
            );
        }
        let node_count = read_u32(payload, &mut cursor)?;
        if node_count as usize > payload.len() {
            return err("snapshot-count", "snapshot node count exceeds input size");
        }
        let mut dag = CanonicalDag::new(max_table_entries)?;
        let mut old_to_new: HashMap<u32, NodeId> = HashMap::new();
        for _ in 0..node_count {
            let old_id = read_u32(payload, &mut cursor)?;
            if old_to_new.contains_key(&old_id) {
                return err("snapshot-duplicate-node", "snapshot repeats a node id");
            }
            let kind_tag = read_u8(payload, &mut cursor)?;
            let kind = NodeKind::from_tag(kind_tag).ok_or_else(|| {
                MemError::new(
                    "snapshot-kind",
                    format!("snapshot contains unknown node kind tag {kind_tag}"),
                )
            })?;
            let op = read_string(payload, &mut cursor)?;
            let label = read_string(payload, &mut cursor)?;
            let child_count = read_u32(payload, &mut cursor)? as usize;
            if child_count > payload.len() / 4 {
                return err("snapshot-count", "snapshot child count exceeds input size");
            }
            let mut children = Vec::with_capacity(child_count);
            for _ in 0..child_count {
                let old_child = read_u32(payload, &mut cursor)?;
                let mapped = old_to_new.get(&old_child).copied().ok_or_else(|| {
                    MemError::new(
                        "snapshot-reference",
                        format!("snapshot child id {old_child} was not decoded earlier"),
                    )
                })?;
                children.push(mapped);
            }
            let (new_id, _) = dag.intern(kind, &op, &label, &children)?;
            old_to_new.insert(old_id, new_id);
        }
        let binding_count = read_u32(payload, &mut cursor)? as usize;
        if binding_count > payload.len() {
            return err(
                "snapshot-count",
                "snapshot binding count exceeds input size",
            );
        }
        let mut state = PersistentState::new();
        for _ in 0..binding_count {
            let key = read_string(payload, &mut cursor)?;
            if key.is_empty() {
                return err("snapshot-binding", "snapshot contains an empty binding key");
            }
            let old_id = read_u32(payload, &mut cursor)?;
            let mapped = old_to_new.get(&old_id).copied().ok_or_else(|| {
                MemError::new(
                    "snapshot-reference",
                    format!("snapshot binding references unknown node id {old_id}"),
                )
            })?;
            if state.get(&key).is_some() {
                return err("snapshot-binding", "snapshot repeats a binding key");
            }
            state.insert(&key, mapped)?;
        }
        if cursor != payload.len() {
            return err("snapshot-trailing", "snapshot has trailing payload bytes");
        }
        Ok((dag, state))
    }
}

fn compute_own_bytes(desc: &NodeDesc) -> MemResult<u64> {
    let base = std::mem::size_of::<NodeData>() as u64;
    let op = desc.op.capacity() as u64;
    let label = desc.label.capacity() as u64;
    let children = (desc.children.capacity() as u64)
        .checked_mul(std::mem::size_of::<NodeId>() as u64)
        .ok_or_else(|| MemError::new("accounting-overflow", "child byte overflow"))?;
    base.checked_add(op)
        .and_then(|v| v.checked_add(label))
        .and_then(|v| v.checked_add(children))
        .ok_or_else(|| MemError::new("accounting-overflow", "node byte overflow"))
}

fn put_u32(out: &mut Vec<u8>, value: u32) -> MemResult<()> {
    out.extend_from_slice(&value.to_le_bytes());
    Ok(())
}

fn put_str(out: &mut Vec<u8>, text: &str) -> MemResult<()> {
    if text.len() > u32::MAX as usize {
        return err("oversized-string", "snapshot string exceeds u32 length");
    }
    put_u32(out, text.len() as u32)?;
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

fn read_u8(payload: &[u8], cursor: &mut usize) -> MemResult<u8> {
    if *cursor >= payload.len() {
        return err("snapshot-truncated", "unexpected end of snapshot payload");
    }
    let value = payload[*cursor];
    *cursor += 1;
    Ok(value)
}

fn read_u16(payload: &[u8], cursor: &mut usize) -> MemResult<u16> {
    if payload.len().saturating_sub(*cursor) < 2 {
        return err("snapshot-truncated", "unexpected end of snapshot payload");
    }
    let value = u16::from_le_bytes([payload[*cursor], payload[*cursor + 1]]);
    *cursor += 2;
    Ok(value)
}

fn read_u32(payload: &[u8], cursor: &mut usize) -> MemResult<u32> {
    if payload.len().saturating_sub(*cursor) < 4 {
        return err("snapshot-truncated", "unexpected end of snapshot payload");
    }
    let bytes = [
        payload[*cursor],
        payload[*cursor + 1],
        payload[*cursor + 2],
        payload[*cursor + 3],
    ];
    *cursor += 4;
    Ok(u32::from_le_bytes(bytes))
}

fn read_string(payload: &[u8], cursor: &mut usize) -> MemResult<String> {
    let len = read_u32(payload, cursor)? as usize;
    if payload.len().saturating_sub(*cursor) < len {
        return err("snapshot-truncated", "snapshot string is truncated");
    }
    let slice = &payload[*cursor..*cursor + len];
    *cursor += len;
    std::str::from_utf8(slice)
        .map(|s| s.to_string())
        .map_err(|_| MemError::new("snapshot-utf8", "snapshot string is not UTF-8"))
}

/// Integration adapter with the existing `mathematical_transaction` weak
/// interner: replicate a canonical DAG subgraph into the existing
/// `Rc<MathNode>` representation and return the root node. This demonstrates
/// that the compact DAG and the existing weak-interned representation describe
/// the same structural nodes without a parallel disconnected prototype.
pub fn replicate_into_weak_interner(
    dag: &CanonicalDag,
    root: NodeId,
    interner: &mut WeakInterner,
) -> MemResult<Rc<MathNode>> {
    let mut memo: HashMap<NodeId, Rc<MathNode>> = HashMap::new();
    replicate_rec(dag, root, interner, &mut memo)
}

fn replicate_rec(
    dag: &CanonicalDag,
    id: NodeId,
    interner: &mut WeakInterner,
    memo: &mut HashMap<NodeId, Rc<MathNode>>,
) -> MemResult<Rc<MathNode>> {
    if let Some(node) = memo.get(&id) {
        return Ok(node.clone());
    }
    let node = dag.node(id)?;
    let mut children = Vec::with_capacity(node.desc.children.len());
    for child in &node.desc.children {
        children.push(replicate_rec(dag, *child, interner, memo)?);
    }
    let op = if node.desc.op.is_empty() {
        node.desc.kind.name()
    } else {
        node.desc.op.as_str()
    };
    let (math_node, _) = interner
        .intern(op, &node.desc.label, &children)
        .map_err(|e| MemError::new("weak-interner", e.to_string()))?;
    memo.insert(id, math_node.clone());
    Ok(math_node)
}
