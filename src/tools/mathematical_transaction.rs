//! Native Rust port of `tools/mathematical_transaction.py` (T11.131.4).
//!
//! Immutable content-addressed DAG nodes with weak interning, persistent
//! path-copied treap state snapshots, explicit scope arenas, bounded compact
//! obstruction records/ledger, bounded LRU cache, resource-aware admission and
//! host-memory gate, verified-commit witnesses, snapshot restore, benchmark
//! measurements and failed-construction report ingestion.
//! **Not on the verdict path; no Python runtime dependency.**

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::time::Instant;

use sha2::{Digest as _, Sha256};

use crate::tools::failed_construction_benchmark as fcb;
use crate::tools::measurement_util::{self, py_round, PValue};
use crate::tools::sha256;

pub const SCHEMA_BENCH: &str = "tekmerion.math-transaction-benchmark/v1";
pub const SCHEMA_INGEST: &str = "tekmerion.math-transaction-report-ingest/v1";
pub const SCHEMA_OBSTRUCTION: &str = "tekmerion.math-transaction-obstruction/v1";
pub const SCHEMA_HOST_GATE: &str = "tekmerion.math-transaction-host-gate/v1";

pub const MAX_OBSTRUCTION_BYTES: usize = 1024;
pub const MAX_OBSTRUCTION_CLASS_CHARS: usize = 64;
pub const MAX_OBSTRUCTION_DETAIL_CHARS: usize = 160;
pub const MAX_OBSTRUCTION_STATEMENT_CHARS: usize = 192;
pub const MAX_OBSTRUCTION_STATS: usize = 12;
pub const MAX_OBSTRUCTION_STAT_KEY_CHARS: usize = 40;
pub const DEFAULT_LEDGER_RECORDS: usize = 1024;

pub const DEFAULT_CACHE_ENTRIES: usize = 128;
pub const DEFAULT_CACHE_BYTES: usize = 1 << 20;

pub const RLIMIT_SAFETY_FACTOR: i64 = 3;
pub const DEFAULT_RESERVE_BYTES: i64 = 8 << 30;
pub const DEFAULT_KERNEL_FINGERPRINT: &str = "prototype-kernel/v1";
pub const DEFAULT_SCHEDULER_BUDGET_BYTES: i64 = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxErrorKind {
    Invariant,
    ScopeClosed,
    AdmissionRefused,
    PolicyRefusal,
    CommitRejected,
    RestoreRefused,
    ObstructionBound,
    MissingKey,
}

#[derive(Debug, Clone)]
pub struct TxError {
    pub kind: TxErrorKind,
    pub message: String,
}

impl TxError {
    fn new(kind: TxErrorKind, message: impl Into<String>) -> Self {
        TxError {
            kind,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for TxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for TxError {}

fn invariant<T>(message: impl Into<String>) -> Result<T, TxError> {
    Err(TxError::new(TxErrorKind::Invariant, message))
}

pub fn canonical_json_text(value: &PValue) -> String {
    value.dumps_canonical(true)
}

pub fn canonical_json_bytes(value: &PValue) -> Vec<u8> {
    canonical_json_text(value).into_bytes()
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn pvalue_plain_str(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        PValue::Int(v) => v.to_string(),
        PValue::UInt(v) => v.to_string(),
        PValue::Float(v) => measurement_util::py_float_repr(*v),
        PValue::Str(s) => s.clone(),
        _ => value.dumps_compact(false, true),
    }
}

fn pvalue_repr(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        PValue::Int(v) => v.to_string(),
        PValue::UInt(v) => v.to_string(),
        PValue::Float(v) => measurement_util::py_float_repr(*v),
        PValue::Str(s) => crate::tools::gov_util::py_repr(s),
        PValue::Arr(items) => {
            let parts: Vec<String> = items.iter().map(pvalue_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        PValue::Obj(members) => {
            let parts: Vec<String> = members
                .iter()
                .map(|(k, v)| format!("{}: {}", crate::tools::gov_util::py_repr(k), pvalue_repr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

fn pvalue_truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

fn pvalue_int(value: &PValue) -> Option<i64> {
    match value {
        PValue::Int(v) => Some(*v),
        PValue::UInt(v) => i64::try_from(*v).ok(),
        PValue::Bool(b) => Some(if *b { 1 } else { 0 }),
        PValue::Float(f) if f.is_finite() && f.fract() == 0.0 => {
            if *f >= i64::MIN as f64 && *f < 9223372036854775808.0 {
                Some(*f as i64)
            } else {
                None
            }
        }
        PValue::Str(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn pvalue_num_equal_int(value: Option<&PValue>, expected: i64) -> bool {
    match value {
        Some(v) => pvalue_int(v) == Some(expected),
        None => false,
    }
}

pub fn bounded_text(value: Option<&PValue>, limit: usize) -> Result<String, TxError> {
    if limit == 0 {
        return invariant("bounded_text limit must be positive");
    }
    let mut text = match value {
        None | Some(PValue::Null) => String::new(),
        Some(PValue::Str(s)) => s.clone(),
        Some(other) => pvalue_plain_str(other),
    };
    text = text.replace('\0', " ");
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return Ok(text);
    }
    let digest = &sha256_text(&text)[..16];
    let keep = limit.saturating_sub(digest.len() + 1);
    let mut out: String = chars.into_iter().take(keep).collect();
    out.push(':');
    out.push_str(digest);
    Ok(out)
}

fn bounded_text_str(value: &str, limit: usize) -> Result<String, TxError> {
    bounded_text(Some(&PValue::Str(value.to_string())), limit)
}

pub fn bounded_digest(value: Option<&PValue>) -> Option<String> {
    match value {
        None | Some(PValue::Null) => None,
        Some(PValue::Str(s)) => Some(sha256_text(s)),
        Some(other) => Some(sha256_bytes(&canonical_json_bytes(other))),
    }
}

// ---------------------------------------------------------------------------
// Immutable DAG, weak interning, persistent treap
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct MathNode {
    pub id: String,
    pub op: String,
    pub label: String,
    pub children: Vec<Rc<MathNode>>,
    pub own_bytes: usize,
}

pub struct WeakInterner {
    table: HashMap<String, Weak<MathNode>>,
    pub hits: u64,
    pub misses: u64,
    pub total_created: u64,
    pub total_reused: u64,
    pub peak_live: u64,
}

impl Default for WeakInterner {
    fn default() -> Self {
        WeakInterner {
            table: HashMap::new(),
            hits: 0,
            misses: 0,
            total_created: 0,
            total_reused: 0,
            peak_live: 0,
        }
    }
}

impl WeakInterner {
    pub fn new() -> Self {
        Self::default()
    }

    fn prune(&mut self) {
        self.table.retain(|_, weak| weak.strong_count() > 0);
    }

    pub fn intern(
        &mut self,
        op: &str,
        label: &str,
        children: &[Rc<MathNode>],
    ) -> Result<(Rc<MathNode>, bool), TxError> {
        if op.is_empty() {
            return invariant("node op must be a non-empty string");
        }
        let key_value = PValue::Arr(vec![
            PValue::Str(op.to_string()),
            PValue::Str(label.to_string()),
            PValue::Arr(
                children
                    .iter()
                    .map(|child| PValue::Str(child.id.clone()))
                    .collect(),
            ),
        ]);
        let key = canonical_json_text(&key_value);
        if let Some(weak) = self.table.get(&key) {
            if let Some(existing) = weak.upgrade() {
                self.hits += 1;
                self.total_reused += 1;
                return Ok((existing, false));
            }
        }
        self.table.remove(&key);
        self.misses += 1;
        let node_id = sha256_text(&key);
        let own_bytes = 64 + op.chars().count() + label.chars().count() + 8 * children.len();
        let node = Rc::new(MathNode {
            id: node_id,
            op: op.to_string(),
            label: label.to_string(),
            children: children.to_vec(),
            own_bytes,
        });
        self.table.insert(key, Rc::downgrade(&node));
        self.total_created += 1;
        let live = self.live_count();
        if live > self.peak_live {
            self.peak_live = live;
        }
        Ok((node, true))
    }

    pub fn live_count(&mut self) -> u64 {
        self.prune();
        self.table.len() as u64
    }

    pub fn live_bytes(&mut self) -> u64 {
        self.prune();
        self.table
            .values()
            .filter_map(|weak| weak.upgrade())
            .map(|node| node.own_bytes as u64)
            .sum()
    }
}

#[derive(Debug)]
pub struct PmNode {
    pub key: String,
    pub value: Rc<MathNode>,
    prio: [u8; 8],
    left: Option<Rc<PmNode>>,
    right: Option<Rc<PmNode>>,
    size: usize,
}

fn pm_prio(key: &str) -> [u8; 8] {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    let digest = hasher.finalize();
    let mut out = [0u8; 8];
    out.copy_from_slice(&digest[..8]);
    out
}

fn pm_higher(a: [u8; 8], akey: &str, b: [u8; 8], bkey: &str) -> bool {
    a > b || (a == b && akey > bkey)
}

fn pm_new(
    key: String,
    value: Rc<MathNode>,
    prio: [u8; 8],
    left: Option<Rc<PmNode>>,
    right: Option<Rc<PmNode>>,
) -> Rc<PmNode> {
    let size = 1
        + left.as_ref().map(|n| n.size).unwrap_or(0)
        + right.as_ref().map(|n| n.size).unwrap_or(0);
    Rc::new(PmNode {
        key,
        value,
        prio,
        left,
        right,
        size,
    })
}

fn pm_rotate_right(node: &Rc<PmNode>) -> Rc<PmNode> {
    let left = node.left.as_ref().expect("left child");
    let new_right = pm_new(
        node.key.clone(),
        node.value.clone(),
        node.prio,
        left.right.clone(),
        node.right.clone(),
    );
    pm_new(
        left.key.clone(),
        left.value.clone(),
        left.prio,
        left.left.clone(),
        Some(new_right),
    )
}

fn pm_rotate_left(node: &Rc<PmNode>) -> Rc<PmNode> {
    let right = node.right.as_ref().expect("right child");
    let new_left = pm_new(
        node.key.clone(),
        node.value.clone(),
        node.prio,
        node.left.clone(),
        right.left.clone(),
    );
    pm_new(
        right.key.clone(),
        right.value.clone(),
        right.prio,
        Some(new_left),
        right.right.clone(),
    )
}

pub fn pmap_insert(
    root: Option<Rc<PmNode>>,
    key: &str,
    value: Rc<MathNode>,
) -> Result<Option<Rc<PmNode>>, TxError> {
    if key.is_empty() {
        return invariant("persistent map key must be non-empty");
    }
    let Some(node) = root else {
        return Ok(Some(pm_new(
            key.to_string(),
            value,
            pm_prio(key),
            None,
            None,
        )));
    };
    if key == node.key {
        return Ok(Some(pm_new(
            key.to_string(),
            value,
            node.prio,
            node.left.clone(),
            node.right.clone(),
        )));
    }
    if key < node.key.as_str() {
        let left = pmap_insert(node.left.clone(), key, value)?;
        let new_node = pm_new(
            node.key.clone(),
            node.value.clone(),
            node.prio,
            left.clone(),
            node.right.clone(),
        );
        if let Some(left_ref) = &left {
            if pm_higher(left_ref.prio, &left_ref.key, new_node.prio, &new_node.key) {
                return Ok(Some(pm_rotate_right(&new_node)));
            }
        }
        Ok(Some(new_node))
    } else {
        let right = pmap_insert(node.right.clone(), key, value)?;
        let new_node = pm_new(
            node.key.clone(),
            node.value.clone(),
            node.prio,
            node.left.clone(),
            right.clone(),
        );
        if let Some(right_ref) = &right {
            if pm_higher(right_ref.prio, &right_ref.key, new_node.prio, &new_node.key) {
                return Ok(Some(pm_rotate_left(&new_node)));
            }
        }
        Ok(Some(new_node))
    }
}

pub fn pmap_get(root: &Option<Rc<PmNode>>, key: &str) -> Option<Rc<MathNode>> {
    let mut node = root.as_ref().cloned();
    while let Some(current) = node {
        if key == current.key {
            return Some(current.value.clone());
        }
        node = if key < current.key.as_str() {
            current.left.clone()
        } else {
            current.right.clone()
        };
    }
    None
}

pub fn pmap_count(root: &Option<Rc<PmNode>>) -> usize {
    root.as_ref().map(|n| n.size).unwrap_or(0)
}

pub fn pmap_items(root: &Option<Rc<PmNode>>) -> Vec<(String, Rc<MathNode>)> {
    let mut out = Vec::new();
    let mut stack: Vec<Rc<PmNode>> = Vec::new();
    let mut node = root.as_ref().cloned();
    while !stack.is_empty() || node.is_some() {
        while let Some(current) = node {
            stack.push(current.clone());
            node = current.left.clone();
        }
        let Some(current) = stack.pop() else { break };
        out.push((current.key.clone(), current.value.clone()));
        node = current.right.clone();
    }
    out
}

pub fn reachable_nodes(root: &Option<Rc<PmNode>>) -> BTreeMap<String, Rc<MathNode>> {
    let mut seen: BTreeMap<String, Rc<MathNode>> = BTreeMap::new();
    let mut stack: Vec<Rc<MathNode>> = pmap_items(root).into_iter().map(|(_, node)| node).collect();
    while let Some(node) = stack.pop() {
        if seen.contains_key(&node.id) {
            continue;
        }
        seen.insert(node.id.clone(), node.clone());
        for child in &node.children {
            stack.push(child.clone());
        }
    }
    seen
}

pub fn state_digest(root: &Option<Rc<PmNode>>) -> String {
    let mut items = pmap_items(root);
    items.sort_by(|a, b| a.0.cmp(&b.0));
    let mut payload = String::new();
    for (key, node) in items {
        payload.push_str(&format!("{key}={}\n", node.id));
    }
    sha256_text(&payload)
}

// ---------------------------------------------------------------------------
// Scope arena and bounded caches
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ScopeArena {
    pub scope_id: String,
    pub parent_id: Option<String>,
    pub kind: String,
    pub created_nodes: u64,
    pub created_bytes: u64,
    pub closed: bool,
    held: Vec<Rc<MathNode>>,
}

impl ScopeArena {
    pub fn new(scope_id: &str, parent_id: Option<String>, kind: &str) -> Self {
        ScopeArena {
            scope_id: scope_id.to_string(),
            parent_id,
            kind: kind.to_string(),
            created_nodes: 0,
            created_bytes: 0,
            closed: false,
            held: Vec::new(),
        }
    }

    pub fn track(&mut self, node: Rc<MathNode>) -> Result<(), TxError> {
        if self.closed {
            return Err(TxError::new(
                TxErrorKind::ScopeClosed,
                format!("scope {} is closed", self.scope_id),
            ));
        }
        self.created_nodes += 1;
        self.created_bytes += node.own_bytes as u64;
        self.held.push(node);
        Ok(())
    }

    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.held.clear();
    }

    pub fn held_count(&self) -> usize {
        self.held.len()
    }
}

#[derive(Debug)]
pub enum CacheValue {
    Node(Rc<MathNode>),
    Dummy,
}

impl CacheValue {
    fn clone_value(&self) -> CacheValue {
        match self {
            CacheValue::Node(node) => CacheValue::Node(node.clone()),
            CacheValue::Dummy => CacheValue::Dummy,
        }
    }
}

#[derive(Debug)]
pub struct BoundedCache {
    pub max_entries: usize,
    pub max_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub too_large: u64,
    pub refused: u64,
    entries: Vec<(String, CacheValue, usize)>,
    used_bytes: usize,
}

impl BoundedCache {
    pub fn new(max_entries: usize, max_bytes: usize) -> Result<Self, TxError> {
        if max_entries == 0 {
            return invariant("max_entries must be positive");
        }
        if max_bytes == 0 {
            return invariant("max_bytes must be positive");
        }
        Ok(BoundedCache {
            max_entries,
            max_bytes,
            hits: 0,
            misses: 0,
            evictions: 0,
            too_large: 0,
            refused: 0,
            entries: Vec::new(),
            used_bytes: 0,
        })
    }

    pub fn put(
        &mut self,
        key: &str,
        value: CacheValue,
        size: Option<usize>,
    ) -> Result<bool, TxError> {
        if key.is_empty() {
            return invariant("cache key must be non-empty");
        }
        let size = match size {
            Some(s) => s,
            None => match &value {
                CacheValue::Node(node) => node.own_bytes,
                CacheValue::Dummy => return invariant("cache size must be supplied"),
            },
        };
        if size > self.max_bytes {
            self.too_large += 1;
            return Ok(false);
        }
        if let Some(pos) = self.entries.iter().position(|(k, _, _)| k == key) {
            let (_, _, old_size) = self.entries.remove(pos);
            self.used_bytes -= old_size;
        }
        self.entries.push((key.to_string(), value, size));
        self.used_bytes += size;
        while !self.entries.is_empty()
            && (self.entries.len() > self.max_entries || self.used_bytes > self.max_bytes)
        {
            let (_, _, old_size) = self.entries.remove(0);
            self.used_bytes -= old_size;
            self.evictions += 1;
        }
        Ok(true)
    }

    pub fn get(&mut self, key: &str) -> Option<CacheValue> {
        let Some(pos) = self.entries.iter().position(|(k, _, _)| k == key) else {
            self.misses += 1;
            return None;
        };
        let entry = self.entries.remove(pos);
        let value = entry.1.clone_value();
        self.entries.push(entry);
        self.hits += 1;
        Some(value)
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

    pub fn bytes(&self) -> usize {
        self.used_bytes
    }
}

// ---------------------------------------------------------------------------
// Compact obstruction records and bounded ledger
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ObstructionRecord {
    pub body: PValue,
    pub text: String,
    pub byte_size: usize,
    pub obstruction_id: String,
    pub transaction_id: String,
    pub scope_id: String,
    pub obstruction_class: String,
    pub statement: String,
    pub residual_digest: Option<String>,
    pub context_digest: Option<String>,
    pub statistics: BTreeMap<String, i64>,
    pub scheduling_weight: i64,
}

fn valid_stat_key(key: &str) -> bool {
    let count = key.chars().count();
    count >= 1
        && count <= MAX_OBSTRUCTION_STAT_KEY_CHARS
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

impl ObstructionRecord {
    pub fn create(
        transaction_id: &str,
        scope_id: &str,
        obstruction_class: &str,
        detail: &str,
        residual: Option<&PValue>,
        context: Option<&PValue>,
        statistics: &BTreeMap<String, i64>,
    ) -> Result<ObstructionRecord, TxError> {
        let class_source = if obstruction_class.is_empty() {
            "UnspecifiedObstruction"
        } else {
            obstruction_class
        };
        let mut cls_text = bounded_text_str(class_source, MAX_OBSTRUCTION_CLASS_CHARS)?;
        if cls_text.is_empty() {
            cls_text = "UnspecifiedObstruction".to_string();
        }
        let detail_text = bounded_text_str(detail, MAX_OBSTRUCTION_DETAIL_CHARS)?;
        let residual_digest = bounded_digest(residual);
        let context_digest = bounded_digest(context);
        let mut stats: BTreeMap<String, i64> = BTreeMap::new();
        for (key, value) in statistics {
            if !valid_stat_key(key) {
                return invariant(format!(
                    "invalid obstruction statistic key: {}",
                    crate::tools::gov_util::py_repr(key)
                ));
            }
            if *value < 0 {
                return invariant(format!(
                    "obstruction statistic {key} must be a non-negative int"
                ));
            }
            stats.insert(key.clone(), *value);
        }
        if stats.len() > MAX_OBSTRUCTION_STATS {
            return Err(TxError::new(
                TxErrorKind::ObstructionBound,
                format!(
                    "too many obstruction statistics ({} > {})",
                    stats.len(),
                    MAX_OBSTRUCTION_STATS
                ),
            ));
        }
        let statement_source = if detail_text.is_empty() {
            cls_text.clone()
        } else {
            format!("{cls_text}: {detail_text}")
        };
        let statement = bounded_text_str(&statement_source, MAX_OBSTRUCTION_STATEMENT_CHARS)?;
        let mut semantic = PValue::obj(vec![
            ("schema", PValue::Str(SCHEMA_OBSTRUCTION.to_string())),
            ("obstruction_class", PValue::Str(cls_text.clone())),
            ("statement", PValue::Str(statement.clone())),
            (
                "residual_digest",
                residual_digest
                    .clone()
                    .map(PValue::Str)
                    .unwrap_or(PValue::Null),
            ),
            (
                "context_digest",
                context_digest
                    .clone()
                    .map(PValue::Str)
                    .unwrap_or(PValue::Null),
            ),
            (
                "authority",
                PValue::Str("empirical_strategy_failure".to_string()),
            ),
            ("may_exclude", PValue::Bool(false)),
            (
                "exclusion_authority",
                PValue::Str("scheduling_weight_only".to_string()),
            ),
            ("kind", PValue::Str("mathematical_residual".to_string())),
            (
                "epistemic_category",
                PValue::Str("typed-residual".to_string()),
            ),
            ("logical_invalidity", PValue::Bool(false)),
            ("scheduling_weight", PValue::Int(1)),
        ]);
        let obstruction_id = sha256_bytes(&canonical_json_bytes(&semantic));
        if let PValue::Obj(members) = &mut semantic {
            members.push((
                "obstruction_id".to_string(),
                PValue::Str(obstruction_id.clone()),
            ));
            members.push((
                "transaction_id".to_string(),
                PValue::Str(bounded_text_str(transaction_id, 64)?),
            ));
            members.push((
                "scope_id".to_string(),
                PValue::Str(bounded_text_str(scope_id, 64)?),
            ));
            members.push((
                "statistics".to_string(),
                PValue::obj(
                    stats
                        .iter()
                        .map(|(k, v)| (k.as_str(), PValue::Int(*v)))
                        .collect(),
                ),
            ));
        }
        let body = semantic;
        let raw = canonical_json_bytes(&body);
        if raw.len() > MAX_OBSTRUCTION_BYTES {
            return Err(TxError::new(
                TxErrorKind::ObstructionBound,
                format!(
                    "obstruction record {} B exceeds bound {} B",
                    raw.len(),
                    MAX_OBSTRUCTION_BYTES
                ),
            ));
        }
        let text = String::from_utf8(raw)
            .map_err(|e| TxError::new(TxErrorKind::Invariant, format!("utf8: {e}")))?;
        let byte_size = text.len();
        Ok(ObstructionRecord {
            body,
            text,
            byte_size,
            obstruction_id,
            transaction_id: bounded_text_str(transaction_id, 64)?,
            scope_id: bounded_text_str(scope_id, 64)?,
            obstruction_class: cls_text,
            statement,
            residual_digest,
            context_digest,
            statistics: stats,
            scheduling_weight: 1,
        })
    }

    pub fn verify(&self) -> (bool, &'static str) {
        let raw = canonical_json_bytes(&self.body);
        if raw.len() > MAX_OBSTRUCTION_BYTES {
            return (false, "oversize");
        }
        let semantic = match &self.body {
            PValue::Obj(members) => PValue::Obj(
                members
                    .iter()
                    .filter(|(k, _)| {
                        !matches!(
                            k.as_str(),
                            "obstruction_id" | "transaction_id" | "scope_id" | "statistics"
                        )
                    })
                    .cloned()
                    .collect(),
            ),
            other => other.clone(),
        };
        if sha256_bytes(&canonical_json_bytes(&semantic)) != self.obstruction_id {
            return (false, "digest-mismatch");
        }
        match self.body.get("may_exclude") {
            Some(PValue::Bool(false)) => {}
            _ => return (false, "may-exclude"),
        }
        match self.body.get("authority") {
            Some(PValue::Str(s)) if s == "empirical_strategy_failure" => {}
            _ => return (false, "authority"),
        }
        match self.body.get("logical_invalidity") {
            Some(PValue::Bool(false)) => {}
            _ => return (false, "logical-invalidity"),
        }
        (true, "ok")
    }

    pub fn dsfb_view(&self) -> PValue {
        PValue::obj(vec![
            ("obstruction_id", PValue::Str(self.obstruction_id.clone())),
            (
                "obstruction_class",
                PValue::Str(self.obstruction_class.clone()),
            ),
            (
                "kind",
                self.body.get("kind").cloned().unwrap_or(PValue::Null),
            ),
            (
                "residual_digest",
                self.residual_digest
                    .clone()
                    .map(PValue::Str)
                    .unwrap_or(PValue::Null),
            ),
            (
                "context_digest",
                self.context_digest
                    .clone()
                    .map(PValue::Str)
                    .unwrap_or(PValue::Null),
            ),
            ("scheduling_weight", PValue::Int(self.scheduling_weight)),
            ("may_exclude", PValue::Bool(false)),
        ])
    }

    pub fn to_dict(&self) -> PValue {
        self.body.clone()
    }
}

#[derive(Debug)]
pub struct ObstructionLedger {
    pub max_records: usize,
    pub total_added: u64,
    pub evicted: u64,
    pub peak_records: u64,
    pub peak_bytes: u64,
    pub max_record_bytes: usize,
    pub bytes: usize,
    records: Vec<ObstructionRecord>,
    occurrences: HashMap<String, u64>,
}

impl ObstructionLedger {
    pub fn new(max_records: usize) -> Result<Self, TxError> {
        if max_records == 0 {
            return invariant("max_records must be positive");
        }
        Ok(ObstructionLedger {
            max_records,
            total_added: 0,
            evicted: 0,
            peak_records: 0,
            peak_bytes: 0,
            max_record_bytes: 0,
            bytes: 0,
            records: Vec::new(),
            occurrences: HashMap::new(),
        })
    }

    pub fn add(&mut self, record: ObstructionRecord) -> String {
        self.total_added += 1;
        let oid = record.obstruction_id.clone();
        if let Some(pos) = self.records.iter().position(|r| r.obstruction_id == oid) {
            *self.occurrences.entry(oid.clone()).or_insert(0) += 1;
            let existing = self.records.remove(pos);
            self.records.push(existing);
            return oid;
        }
        if self.records.len() >= self.max_records {
            let old = self.records.remove(0);
            self.bytes -= old.byte_size;
            self.occurrences.remove(&old.obstruction_id);
            self.evicted += 1;
        }
        let byte_size = record.byte_size;
        self.records.push(record);
        self.occurrences.insert(oid.clone(), 1);
        self.bytes += byte_size;
        if byte_size > self.max_record_bytes {
            self.max_record_bytes = byte_size;
        }
        if self.records.len() as u64 > self.peak_records {
            self.peak_records = self.records.len() as u64;
        }
        if self.bytes as u64 > self.peak_bytes {
            self.peak_bytes = self.bytes as u64;
        }
        oid
    }

    pub fn occurrences(&self, obstruction_id: &str) -> u64 {
        self.occurrences.get(obstruction_id).copied().unwrap_or(0)
    }

    pub fn records(&self) -> &[ObstructionRecord] {
        &self.records
    }

    pub fn dsfb_entries(&self, limit: Option<usize>) -> Vec<PValue> {
        let rows: Vec<PValue> = self.records.iter().map(|r| r.dsfb_view()).collect();
        match limit {
            Some(n) => rows.into_iter().take(n).collect(),
            None => rows,
        }
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Host memory gate and admission scheduler
// ---------------------------------------------------------------------------

pub struct HostMemoryGate;

impl HostMemoryGate {
    pub fn read_meminfo(path: &Path) -> Result<BTreeMap<String, i64>, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let mut values = BTreeMap::new();
        for line in crate::tools::gov_util::splitlines_py(&text) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 && parts[0].ends_with(':') && parts[2] == "kB" {
                if let Ok(v) = parts[1].parse::<i64>() {
                    values.insert(parts[0].trim_end_matches(':').to_string(), v * 1024);
                }
            } else if parts.len() == 2 && parts[0].ends_with(':') {
                if let Ok(v) = parts[1].parse::<i64>() {
                    values.insert(parts[0].trim_end_matches(':').to_string(), v);
                }
            }
        }
        Ok(values)
    }

    pub fn available_bytes(path: &Path) -> Option<i64> {
        match Self::read_meminfo(path) {
            Ok(values) => values.get("MemAvailable").copied().filter(|v| *v >= 0),
            Err(_) => None,
        }
    }

    pub fn evaluate(
        cap_bytes: i64,
        available_bytes: Option<i64>,
        policy: &str,
        reserve_bytes: i64,
    ) -> Result<PValue, TxError> {
        if cap_bytes <= 0 {
            return Err(TxError::new(
                TxErrorKind::PolicyRefusal,
                "cap_bytes must be a positive integer",
            ));
        }
        if policy != "legacy_3x" && policy != "reserve" {
            return Err(TxError::new(
                TxErrorKind::PolicyRefusal,
                format!(
                    "unknown memory policy: {}",
                    crate::tools::gov_util::py_repr(policy)
                ),
            ));
        }
        let required = if policy == "reserve" {
            if reserve_bytes < 0 {
                return Err(TxError::new(
                    TxErrorKind::PolicyRefusal,
                    "reserve_bytes must be a non-negative integer",
                ));
            }
            cap_bytes.saturating_add(reserve_bytes)
        } else {
            cap_bytes.saturating_mul(RLIMIT_SAFETY_FACTOR)
        };
        let (verdict, reason) = match available_bytes {
            None => ("refuse", "unknown-available-memory"),
            Some(v) if v < 0 => ("refuse", "negative-available-memory"),
            Some(v) if v < required => ("refuse", "insufficient-available-memory"),
            Some(_) => ("allow", "sufficient-available-memory"),
        };
        Ok(PValue::obj(vec![
            ("schema", PValue::Str(SCHEMA_HOST_GATE.to_string())),
            ("policy", PValue::Str(policy.to_string())),
            ("cap_bytes", PValue::Int(cap_bytes)),
            (
                "available_bytes",
                available_bytes.map(PValue::Int).unwrap_or(PValue::Null),
            ),
            (
                "reserve_bytes",
                if policy == "reserve" {
                    PValue::Int(reserve_bytes)
                } else {
                    PValue::Null
                },
            ),
            ("required_bytes", PValue::Int(required)),
            ("verdict", PValue::Str(verdict.to_string())),
            ("reason", PValue::Str(reason.to_string())),
            ("fail_closed", PValue::Bool(true)),
        ]))
    }

    pub fn require(
        cap_bytes: i64,
        available_bytes: Option<i64>,
        policy: &str,
        reserve_bytes: i64,
    ) -> Result<PValue, TxError> {
        let result = Self::evaluate(cap_bytes, available_bytes, policy, reserve_bytes)?;
        let verdict = result.get_str("verdict").unwrap_or("");
        if verdict != "allow" {
            let reason = result.get_str("reason").unwrap_or("");
            return Err(TxError::new(
                TxErrorKind::PolicyRefusal,
                format!("{reason}: {}", pvalue_repr(&result)),
            ));
        }
        Ok(result)
    }
}

#[derive(Debug)]
pub struct ResourceScheduler {
    pub budget_bytes: i64,
    pub used_bytes: i64,
    pub peak_bytes: i64,
    pub reservations: u64,
    pub refusals: u64,
    reserved: Vec<(String, i64)>,
}

impl ResourceScheduler {
    pub fn new(budget_bytes: i64) -> Result<Self, TxError> {
        if budget_bytes <= 0 {
            return invariant("budget_bytes must be positive");
        }
        Ok(ResourceScheduler {
            budget_bytes,
            used_bytes: 0,
            peak_bytes: 0,
            reservations: 0,
            refusals: 0,
            reserved: Vec::new(),
        })
    }

    pub fn reserve(&mut self, owner: &str, amount_bytes: i64) -> Result<i64, TxError> {
        if owner.is_empty() {
            return invariant("reservation owner must be non-empty");
        }
        if amount_bytes < 0 {
            return invariant("reservation amount must be a non-negative integer");
        }
        if self.reserved.iter().any(|(name, _)| name == owner) {
            return invariant(format!("duplicate reservation for {owner}"));
        }
        if self.used_bytes.saturating_add(amount_bytes) > self.budget_bytes {
            self.refusals += 1;
            return Err(TxError::new(
                TxErrorKind::AdmissionRefused,
                format!(
                    "admission refused: used={} requested={} budget={}",
                    self.used_bytes, amount_bytes, self.budget_bytes
                ),
            ));
        }
        self.reserved.push((owner.to_string(), amount_bytes));
        self.used_bytes += amount_bytes;
        self.reservations += 1;
        if self.used_bytes > self.peak_bytes {
            self.peak_bytes = self.used_bytes;
        }
        Ok(amount_bytes)
    }

    pub fn release(&mut self, owner: &str) -> Result<i64, TxError> {
        let Some(pos) = self.reserved.iter().position(|(name, _)| name == owner) else {
            return invariant(format!("no reservation for {owner}"));
        };
        let (_, amount) = self.reserved.remove(pos);
        self.used_bytes -= amount;
        Ok(amount)
    }

    pub fn available_bytes(&self) -> i64 {
        self.budget_bytes - self.used_bytes
    }
}

// ---------------------------------------------------------------------------
// Verified commit, snapshot and transactions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VerificationWitness {
    pub checker: String,
    pub proof_digest: String,
    pub kernel_fingerprint: String,
    pub verified: bool,
}

impl VerificationWitness {
    pub fn new(
        checker: &str,
        proof_digest: &str,
        kernel_fingerprint: &str,
    ) -> Result<Self, TxError> {
        if checker.trim().is_empty() {
            return invariant("witness checker must be non-empty");
        }
        if checker.chars().count() > 128 {
            return invariant("witness checker name too long");
        }
        if !is_hex64(proof_digest) {
            return invariant("witness proof_digest must be 64-hex");
        }
        if kernel_fingerprint.is_empty() {
            return invariant("witness kernel_fingerprint required");
        }
        Ok(VerificationWitness {
            checker: checker.to_string(),
            proof_digest: proof_digest.to_string(),
            kernel_fingerprint: kernel_fingerprint.to_string(),
            verified: true,
        })
    }
}

#[derive(Debug, Clone)]
pub enum VerifierOutcome {
    Witness(VerificationWitness),
    Reject(String),
    Exception { kind: &'static str, message: String },
}

#[derive(Debug, Clone)]
pub struct CommitRecord {
    pub transaction_id: String,
    pub name: String,
    pub node_id: String,
    pub checker: String,
    pub proof_digest: String,
    pub kernel_fingerprint: String,
    pub parent_committed_digest: String,
    pub committed_digest: String,
}

impl CommitRecord {
    pub fn to_dict(&self) -> PValue {
        PValue::obj(vec![
            ("transaction_id", PValue::Str(self.transaction_id.clone())),
            ("name", PValue::Str(self.name.clone())),
            ("node_id", PValue::Str(self.node_id.clone())),
            ("checker", PValue::Str(self.checker.clone())),
            ("proof_digest", PValue::Str(self.proof_digest.clone())),
            (
                "kernel_fingerprint",
                PValue::Str(self.kernel_fingerprint.clone()),
            ),
            (
                "parent_committed_digest",
                PValue::Str(self.parent_committed_digest.clone()),
            ),
            (
                "committed_digest",
                PValue::Str(self.committed_digest.clone()),
            ),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct StateSnapshot {
    pub root: Option<Rc<PmNode>>,
    pub digest: String,
    pub fingerprint: String,
    pub generation: i64,
    pub label: String,
}

impl StateSnapshot {
    pub fn new(root: Option<Rc<PmNode>>, fingerprint: &str, generation: i64, label: &str) -> Self {
        let digest = state_digest(&root);
        StateSnapshot {
            root,
            digest,
            fingerprint: fingerprint.to_string(),
            generation,
            label: label.to_string(),
        }
    }

    pub fn verify(&self, fingerprint: Option<&str>) -> (bool, &'static str) {
        if self.fingerprint.is_empty() {
            return (false, "missing-fingerprint");
        }
        if let Some(fp) = fingerprint {
            if self.fingerprint != fp {
                return (false, "fingerprint-mismatch");
            }
        }
        if !is_hex64(&self.digest) {
            return (false, "missing-digest");
        }
        let recomputed = state_digest(&self.root);
        if recomputed != self.digest {
            return (false, "digest-mismatch");
        }
        (true, "ok")
    }

    pub fn reachable(&self) -> BTreeMap<String, Rc<MathNode>> {
        reachable_nodes(&self.root)
    }
}

struct EngineCore {
    fingerprint: String,
    interner: WeakInterner,
    scheduler: ResourceScheduler,
    obstructions: ObstructionLedger,
    cache: BoundedCache,
    committed: StateSnapshot,
    commits: Vec<CommitRecord>,
    restore_count: u64,
    active: HashSet<String>,
    next_id: u64,
}

#[derive(Clone)]
pub struct TransactionEngine {
    core: Rc<RefCell<EngineCore>>,
}

impl TransactionEngine {
    pub fn new(
        fingerprint: &str,
        ledger_records: usize,
        cache_entries: usize,
        cache_bytes: usize,
    ) -> Result<Self, TxError> {
        Self::new_full(
            fingerprint,
            ledger_records,
            cache_entries,
            cache_bytes,
            None,
        )
    }

    pub fn new_full(
        fingerprint: &str,
        ledger_records: usize,
        cache_entries: usize,
        cache_bytes: usize,
        scheduler_budget: Option<i64>,
    ) -> Result<Self, TxError> {
        if fingerprint.is_empty() {
            return invariant("fingerprint must be non-empty");
        }
        let scheduler =
            ResourceScheduler::new(scheduler_budget.unwrap_or(DEFAULT_SCHEDULER_BUDGET_BYTES))?;
        let obstructions = ObstructionLedger::new(ledger_records)?;
        let cache = BoundedCache::new(cache_entries, cache_bytes)?;
        let committed = StateSnapshot::new(None, fingerprint, 0, "genesis");
        Ok(TransactionEngine {
            core: Rc::new(RefCell::new(EngineCore {
                fingerprint: fingerprint.to_string(),
                interner: WeakInterner::new(),
                scheduler,
                obstructions,
                cache,
                committed,
                commits: Vec::new(),
                restore_count: 0,
                active: HashSet::new(),
                next_id: 0,
            })),
        })
    }

    pub fn default_engine(fingerprint: &str) -> Result<Self, TxError> {
        Self::new(
            fingerprint,
            DEFAULT_LEDGER_RECORDS,
            DEFAULT_CACHE_ENTRIES,
            DEFAULT_CACHE_BYTES,
        )
    }

    pub fn fingerprint(&self) -> String {
        self.core.borrow().fingerprint.clone()
    }

    pub fn begin(
        &self,
        parent: Option<&Transaction>,
        estimate_bytes: i64,
    ) -> Result<Transaction, TxError> {
        let (parent_id, base_root) = if let Some(parent) = parent {
            let same_engine = Rc::ptr_eq(&parent.engine.core, &self.core);
            if !same_engine {
                return invariant("parent belongs to another engine");
            }
            parent.require_active()?;
            (Some(parent.tx_id.clone()), parent.spec_root.clone())
        } else {
            (None, self.core.borrow().committed.root.clone())
        };
        let tx_id = {
            let mut core = self.core.borrow_mut();
            core.next_id += 1;
            format!("tx-{:06}", core.next_id)
        };
        {
            let mut core = self.core.borrow_mut();
            core.scheduler.reserve(&tx_id, estimate_bytes)?;
            core.active.insert(tx_id.clone());
        }
        let scope = ScopeArena::new(&tx_id, parent_id.clone(), "transaction");
        Ok(Transaction {
            tx_id,
            parent_id,
            scope,
            engine: self.clone(),
            read_root: base_root.clone(),
            spec_root: base_root,
            state: "active".to_string(),
        })
    }

    pub fn snapshot(&self) -> StateSnapshot {
        let core = self.core.borrow();
        StateSnapshot::new(
            core.committed.root.clone(),
            &core.fingerprint,
            core.committed.generation,
            "committed",
        )
    }

    pub fn restore(&self, snapshot: &StateSnapshot) -> Result<StateSnapshot, TxError> {
        let fingerprint = self.fingerprint();
        let (ok, reason) = snapshot.verify(Some(&fingerprint));
        if !ok {
            return Err(TxError::new(TxErrorKind::RestoreRefused, reason));
        }
        let mut core = self.core.borrow_mut();
        let generation = core.committed.generation.max(snapshot.generation) + 1;
        let restored =
            StateSnapshot::new(snapshot.root.clone(), &fingerprint, generation, "restored");
        core.committed = restored.clone();
        core.restore_count += 1;
        Ok(restored)
    }

    pub fn committed_digest(&self) -> String {
        self.core.borrow().committed.digest.clone()
    }
    pub fn committed_generation(&self) -> i64 {
        self.core.borrow().committed.generation
    }
    pub fn committed_entries(&self) -> usize {
        pmap_count(&self.core.borrow().committed.root)
    }
    pub fn committed_reachable(&self) -> BTreeMap<String, Rc<MathNode>> {
        self.core.borrow().committed.reachable()
    }
    pub fn committed_root(&self) -> Option<Rc<PmNode>> {
        self.core.borrow().committed.root.clone()
    }
    pub fn commits(&self) -> Vec<CommitRecord> {
        self.core.borrow().commits.clone()
    }
    pub fn commits_len(&self) -> usize {
        self.core.borrow().commits.len()
    }
    pub fn restore_count(&self) -> u64 {
        self.core.borrow().restore_count
    }
    pub fn active_count(&self) -> usize {
        self.core.borrow().active.len()
    }
    pub fn interner_live_count(&self) -> u64 {
        self.core.borrow_mut().interner.live_count()
    }
    pub fn interner_live_bytes(&self) -> u64 {
        self.core.borrow_mut().interner.live_bytes()
    }
    pub fn interner_hits(&self) -> u64 {
        self.core.borrow().interner.hits
    }
    pub fn interner_total_created(&self) -> u64 {
        self.core.borrow().interner.total_created
    }
    pub fn interner_peak_live(&self) -> u64 {
        self.core.borrow().interner.peak_live
    }
    pub fn interner_stats(&self) -> PValue {
        let mut core = self.core.borrow_mut();
        PValue::obj(vec![
            ("hits", PValue::Int(core.interner.hits as i64)),
            ("misses", PValue::Int(core.interner.misses as i64)),
            (
                "total_created",
                PValue::Int(core.interner.total_created as i64),
            ),
            (
                "total_reused",
                PValue::Int(core.interner.total_reused as i64),
            ),
            ("peak_live", PValue::Int(core.interner.peak_live as i64)),
            ("live_count", PValue::Int(core.interner.live_count() as i64)),
            ("live_bytes", PValue::Int(core.interner.live_bytes() as i64)),
        ])
    }
    pub fn obstructions_len(&self) -> usize {
        self.core.borrow().obstructions.len()
    }
    pub fn obstruction_bytes(&self) -> usize {
        self.core.borrow().obstructions.bytes
    }
    pub fn obstruction_max_record_bytes(&self) -> usize {
        self.core.borrow().obstructions.max_record_bytes
    }
    pub fn obstructions(&self) -> Vec<ObstructionRecord> {
        self.core.borrow().obstructions.records().to_vec()
    }
    pub fn obstruction_occurrences(&self, obstruction_id: &str) -> u64 {
        self.core.borrow().obstructions.occurrences(obstruction_id)
    }
    pub fn obstruction_first_id(&self) -> Option<String> {
        self.core
            .borrow()
            .obstructions
            .records()
            .first()
            .map(|r| r.obstruction_id.clone())
    }
    pub fn obstruction_total_added(&self) -> u64 {
        self.core.borrow().obstructions.total_added
    }
    pub fn obstruction_evicted(&self) -> u64 {
        self.core.borrow().obstructions.evicted
    }
    pub fn scheduler_budget(&self) -> i64 {
        self.core.borrow().scheduler.budget_bytes
    }
    pub fn scheduler_used(&self) -> i64 {
        self.core.borrow().scheduler.used_bytes
    }
    pub fn scheduler_peak(&self) -> i64 {
        self.core.borrow().scheduler.peak_bytes
    }
    pub fn scheduler_refusals(&self) -> u64 {
        self.core.borrow().scheduler.refusals
    }
    pub fn scheduler_reservations(&self) -> u64 {
        self.core.borrow().scheduler.reservations
    }
    pub fn scheduler_available(&self) -> i64 {
        self.core.borrow().scheduler.available_bytes()
    }
    pub fn cache_put(
        &self,
        key: &str,
        value: CacheValue,
        size: Option<usize>,
    ) -> Result<bool, TxError> {
        self.core.borrow_mut().cache.put(key, value, size)
    }
    pub fn cache_len(&self) -> usize {
        self.core.borrow().cache.len()
    }
    pub fn cache_bytes(&self) -> usize {
        self.core.borrow().cache.bytes()
    }
    pub fn cache_clear(&self) {
        self.core.borrow_mut().cache.clear();
    }

    pub fn live_stats(&self) -> PValue {
        let (live_nodes, live_bytes) = {
            let mut core = self.core.borrow_mut();
            (core.interner.live_count(), core.interner.live_bytes())
        };
        let (entries, reachable) = {
            let core = self.core.borrow();
            (
                pmap_count(&core.committed.root),
                core.committed.reachable().len(),
            )
        };
        PValue::obj(vec![
            ("interner_live_nodes", PValue::Int(live_nodes as i64)),
            ("interner_live_bytes", PValue::Int(live_bytes as i64)),
            ("committed_entries", PValue::Int(entries as i64)),
            ("committed_reachable_nodes", PValue::Int(reachable as i64)),
        ])
    }
}

pub struct Transaction {
    pub tx_id: String,
    pub parent_id: Option<String>,
    pub scope: ScopeArena,
    engine: TransactionEngine,
    read_root: Option<Rc<PmNode>>,
    spec_root: Option<Rc<PmNode>>,
    pub state: String,
}

impl Drop for Transaction {
    fn drop(&mut self) {
        if let Ok(mut core) = self.engine.core.try_borrow_mut() {
            core.active.remove(&self.tx_id);
        }
    }
}

impl Transaction {
    fn require_active(&self) -> Result<(), TxError> {
        if self.state != "active" {
            return invariant(format!("transaction {} is {}", self.tx_id, self.state));
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<Option<Rc<MathNode>>, TxError> {
        self.require_active()?;
        Ok(pmap_get(&self.spec_root, name))
    }

    pub fn read(&self, name: &str) -> Result<Rc<MathNode>, TxError> {
        match self.get(name)? {
            Some(node) => Ok(node),
            None => Err(TxError::new(
                TxErrorKind::MissingKey,
                crate::tools::gov_util::py_repr(name),
            )),
        }
    }

    pub fn node(
        &mut self,
        op: &str,
        label: &str,
        children: &[Rc<MathNode>],
    ) -> Result<Rc<MathNode>, TxError> {
        self.require_active()?;
        let (node, created) = {
            let mut core = self.engine.core.borrow_mut();
            core.interner.intern(op, label, children)?
        };
        if created {
            self.scope.track(node.clone())?;
        }
        Ok(node)
    }

    pub fn write(&mut self, name: &str, node: Rc<MathNode>) -> Result<(), TxError> {
        self.require_active()?;
        self.spec_root = pmap_insert(self.spec_root.clone(), name, node)?;
        Ok(())
    }

    pub fn write_expr(
        &mut self,
        name: &str,
        op: &str,
        label: &str,
        children: &[Rc<MathNode>],
    ) -> Result<Rc<MathNode>, TxError> {
        let node = self.node(op, label, children)?;
        self.write(name, node.clone())?;
        Ok(node)
    }

    pub fn snapshot(&self) -> Result<StateSnapshot, TxError> {
        self.require_active()?;
        let fingerprint = self.engine.fingerprint();
        let generation = self.engine.committed_generation();
        Ok(StateSnapshot::new(
            self.spec_root.clone(),
            &fingerprint,
            generation,
            &format!("tx:{}", self.tx_id),
        ))
    }

    pub fn commit_verified<F>(&mut self, name: &str, verifier: F) -> Result<CommitRecord, TxError>
    where
        F: FnOnce(&Rc<MathNode>) -> VerifierOutcome,
    {
        self.require_active()?;
        if self.parent_id.is_some() {
            return invariant("nested transaction cannot commit directly to engine state");
        }
        let Some(node) = pmap_get(&self.spec_root, name) else {
            return Err(TxError::new(
                TxErrorKind::CommitRejected,
                format!("missing-value: {name}"),
            ));
        };
        let fingerprint = self.engine.fingerprint();
        let witness = match verifier(&node) {
            VerifierOutcome::Reject(reason) => {
                return Err(TxError::new(TxErrorKind::CommitRejected, reason))
            }
            VerifierOutcome::Exception { kind, message } => {
                let bounded = bounded_text(Some(&PValue::Str(message)), 80)?;
                return Err(TxError::new(
                    TxErrorKind::CommitRejected,
                    format!("verifier-exception:{kind}:{bounded}"),
                ));
            }
            VerifierOutcome::Witness(w) => w,
        };
        if !witness.verified {
            return Err(TxError::new(
                TxErrorKind::CommitRejected,
                "unverified-result",
            ));
        }
        if witness.kernel_fingerprint != fingerprint {
            return Err(TxError::new(
                TxErrorKind::CommitRejected,
                "kernel-fingerprint-mismatch",
            ));
        }
        let old = self.engine.core.borrow().committed.clone();
        let new_root = pmap_insert(old.root.clone(), name, node.clone())?;
        let new_snapshot = StateSnapshot::new(
            new_root,
            &fingerprint,
            old.generation + 1,
            &format!("commit:{}:{}", self.tx_id, name),
        );
        let record = CommitRecord {
            transaction_id: self.tx_id.clone(),
            name: name.to_string(),
            node_id: node.id.clone(),
            checker: witness.checker.clone(),
            proof_digest: witness.proof_digest.clone(),
            kernel_fingerprint: witness.kernel_fingerprint.clone(),
            parent_committed_digest: old.digest.clone(),
            committed_digest: new_snapshot.digest.clone(),
        };
        {
            let mut core = self.engine.core.borrow_mut();
            core.committed = new_snapshot;
            core.commits.push(record.clone());
        }
        Ok(record)
    }

    pub fn rollback(
        &mut self,
        obstruction_class: &str,
        detail: &str,
        residual: Option<&PValue>,
        context: Option<&PValue>,
        extra_statistics: Option<&BTreeMap<String, i64>>,
    ) -> Result<ObstructionRecord, TxError> {
        self.require_active()?;
        let mut stats: BTreeMap<String, i64> = BTreeMap::new();
        stats.insert(
            "discarded_nodes".to_string(),
            self.scope.created_nodes as i64,
        );
        stats.insert(
            "discarded_bytes".to_string(),
            self.scope.created_bytes as i64,
        );
        stats.insert(
            "speculative_entries".to_string(),
            pmap_count(&self.spec_root) as i64,
        );
        if let Some(extra) = extra_statistics {
            for (k, v) in extra {
                stats.insert(k.clone(), *v);
            }
        }
        let record = ObstructionRecord::create(
            &self.tx_id,
            &self.scope.scope_id,
            obstruction_class,
            detail,
            residual,
            context,
            &stats,
        )?;
        self.spec_root = None;
        self.read_root = None;
        self.scope.close();
        self.state = "rolled_back".to_string();
        {
            let mut core = self.engine.core.borrow_mut();
            core.obstructions.add(record.clone());
            let _ = core.scheduler.release(&self.tx_id);
        }
        Ok(record)
    }

    pub fn rollback_basic(
        &mut self,
        obstruction_class: &str,
    ) -> Result<ObstructionRecord, TxError> {
        self.rollback(obstruction_class, "", None, None, None)
    }

    pub fn finish(&mut self) -> Result<(), TxError> {
        self.require_active()?;
        self.spec_root = None;
        self.read_root = None;
        self.scope.close();
        self.state = "committed".to_string();
        let mut core = self.engine.core.borrow_mut();
        let _ = core.scheduler.release(&self.tx_id);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

fn regression(xs: &[f64], ys: &[f64]) -> PValue {
    let n = xs.len();
    if n == 0 {
        return PValue::obj(vec![
            ("n", PValue::Int(0)),
            ("slope", PValue::Float(0.0)),
            ("intercept", PValue::Float(0.0)),
        ]);
    }
    if n == 1 {
        return PValue::obj(vec![
            ("n", PValue::Int(1)),
            ("slope", PValue::Float(0.0)),
            ("intercept", PValue::Float(ys[0])),
        ]);
    }
    let mut sx = 0.0;
    for x in xs {
        sx += *x;
    }
    let mut sy = 0.0;
    for y in ys {
        sy += *y;
    }
    let mx = sx / n as f64;
    let my = sy / n as f64;
    let mut denom = 0.0;
    for x in xs {
        let d = x - mx;
        denom += d * d;
    }
    if denom == 0.0 {
        return PValue::obj(vec![
            ("n", PValue::Int(n as i64)),
            ("slope", PValue::Float(0.0)),
            ("intercept", PValue::Float(my)),
        ]);
    }
    let mut num = 0.0;
    for (x, y) in xs.iter().zip(ys.iter()) {
        num += (x - mx) * (y - my);
    }
    let slope = num / denom;
    let intercept = my - slope * mx;
    PValue::obj(vec![
        ("n", PValue::Int(n as i64)),
        ("slope", PValue::Float(slope)),
        ("intercept", PValue::Float(intercept)),
    ])
}

fn base_tree(engine: &TransactionEngine, depth: usize) -> Result<Rc<MathNode>, TxError> {
    let mut tx = engine.begin(None, 0)?;
    let mut node = tx.node("base_leaf", "shared-base", &[])?;
    for index in 0..depth {
        node = tx.node("unary", &format!("base:{index}"), &[node])?;
    }
    tx.write("base", node.clone())?;
    let proof_digest = sha256_text(&format!("base:{}", node.id));
    let fingerprint = engine.fingerprint();
    let witness = VerificationWitness::new("prototype-base-check", &proof_digest, &fingerprint)?;
    let w = witness.clone();
    tx.commit_verified("base", move |_| VerifierOutcome::Witness(w.clone()))?;
    tx.finish()?;
    Ok(node)
}

fn spec_chain(
    tx: &mut Transaction,
    base: &Rc<MathNode>,
    tag: &str,
    depth: i64,
) -> Result<Rc<MathNode>, TxError> {
    let mut node = tx.node("attempt_leaf", tag, &[base.clone()])?;
    for index in 0..depth {
        node = tx.node("unary", &format!("{tag}:{index}"), &[node.clone()])?;
    }
    Ok(node)
}

fn failure_case(
    engine: &TransactionEngine,
    base: &Rc<MathNode>,
    n: i64,
    depth: i64,
    _ledger_cap: usize,
) -> Result<PValue, TxError> {
    let baseline_nodes = engine.interner_live_count();
    let baseline_bytes = engine.interner_live_bytes();
    let mut max_record_bytes = 0usize;
    let mut max_ledger_bytes = 0usize;
    let mut max_ledger_records = 0usize;
    let mut discarded_nodes_total = 0i64;
    let mut peak_live = baseline_nodes;
    let started = Instant::now();
    for index in 0..n {
        let mut tx = engine.begin(None, 0)?;
        let node = spec_chain(&mut tx, base, &format!("fail-{n}-{index}"), depth)?;
        tx.write("attempt", node.clone())?;
        peak_live = peak_live.max(engine.interner_live_count());
        let residual = PValue::Str("uniform:FWD_CERT_NOMATCH".to_string());
        let record = tx.rollback(
            "FWD_CERT_NOMATCH",
            "bounded explicit linear certificate construction failed",
            Some(&residual),
            None,
            None,
        )?;
        drop(node);
        drop(tx);
        discarded_nodes_total += record
            .statistics
            .get("discarded_nodes")
            .copied()
            .unwrap_or(0);
        max_record_bytes = max_record_bytes.max(record.byte_size);
        max_ledger_bytes = max_ledger_bytes.max(engine.obstruction_bytes());
        max_ledger_records = max_ledger_records.max(engine.obstructions_len());
    }
    let elapsed = started.elapsed().as_secs_f64();
    let end_nodes = engine.interner_live_count();
    let end_bytes = engine.interner_live_bytes();
    let ledger_occurrences = engine
        .obstruction_first_id()
        .map(|oid| engine.obstruction_occurrences(&oid))
        .unwrap_or(0);
    Ok(PValue::obj(vec![
        ("n", PValue::Int(n)),
        ("baseline_live_nodes", PValue::Int(baseline_nodes as i64)),
        ("end_live_nodes", PValue::Int(end_nodes as i64)),
        (
            "live_node_delta",
            PValue::Int(end_nodes as i64 - baseline_nodes as i64),
        ),
        ("baseline_live_bytes", PValue::Int(baseline_bytes as i64)),
        ("end_live_bytes", PValue::Int(end_bytes as i64)),
        (
            "live_byte_delta",
            PValue::Int(end_bytes as i64 - baseline_bytes as i64),
        ),
        ("peak_live_nodes", PValue::Int(peak_live as i64)),
        ("discarded_nodes_total", PValue::Int(discarded_nodes_total)),
        (
            "max_obstruction_bytes",
            PValue::Int(max_record_bytes as i64),
        ),
        (
            "ledger_records",
            PValue::Int(engine.obstructions_len() as i64),
        ),
        (
            "ledger_bytes",
            PValue::Int(engine.obstruction_bytes() as i64),
        ),
        ("max_ledger_bytes", PValue::Int(max_ledger_bytes as i64)),
        ("max_ledger_records", PValue::Int(max_ledger_records as i64)),
        ("ledger_occurrences", PValue::Int(ledger_occurrences as i64)),
        (
            "ledger_evicted",
            PValue::Int(engine.obstruction_evicted() as i64),
        ),
        ("elapsed_s", PValue::Float(py_round(elapsed, 6))),
    ]))
}

fn commit_case(engine: &TransactionEngine, base: &Rc<MathNode>, n: i64) -> Result<PValue, TxError> {
    let start_nodes = engine.committed_reachable().len();
    let start_committed_nodes = engine.interner_live_count();
    let started = Instant::now();
    let fingerprint = engine.fingerprint();
    for index in 0..n {
        let mut tx = engine.begin(None, 0)?;
        let node = spec_chain(&mut tx, base, &format!("commit-{n}-{index}"), 8)?;
        tx.write("result", node.clone())?;
        let proof_digest = sha256_text(&format!("proof:{}", node.id));
        let witness =
            VerificationWitness::new("prototype-kernel-check", &proof_digest, &fingerprint)?;
        let w = witness.clone();
        tx.commit_verified("result", move |_| VerifierOutcome::Witness(w.clone()))?;
        tx.finish()?;
    }
    let elapsed = started.elapsed().as_secs_f64();
    let reachable = engine.committed_reachable();
    let live_nodes = engine.interner_live_count();
    Ok(PValue::obj(vec![
        ("n", PValue::Int(n)),
        (
            "committed_entries",
            PValue::Int(engine.committed_entries() as i64),
        ),
        (
            "committed_reachable_nodes",
            PValue::Int(reachable.len() as i64),
        ),
        (
            "retained_node_growth",
            PValue::Int(reachable.len() as i64 - start_nodes as i64),
        ),
        ("interner_live_nodes", PValue::Int(live_nodes as i64)),
        (
            "interner_growth",
            PValue::Int(live_nodes as i64 - start_committed_nodes as i64),
        ),
        ("commits", PValue::Int(engine.commits_len() as i64)),
        ("elapsed_s", PValue::Float(py_round(elapsed, 6))),
    ]))
}

fn verified_commit_rejections(
    engine: &TransactionEngine,
    base: &Rc<MathNode>,
) -> Result<PValue, TxError> {
    let mut tx = engine.begin(None, 0)?;
    let node = spec_chain(&mut tx, base, "reject-attempt", 4)?;
    tx.write("result", node)?;
    let committed_digest = engine.committed_digest();
    let commits_before = engine.commits_len();
    let mut rejected = 0i64;
    let mut reasons: Vec<PValue> = Vec::new();
    let bad_fp_witness = VerificationWitness::new("checker", &"0".repeat(64), "other-kernel")?;
    let verifiers: Vec<Box<dyn Fn(&Rc<MathNode>) -> VerifierOutcome>> = vec![
        Box::new(|_| VerifierOutcome::Reject("missing-verification-witness".to_string())),
        Box::new(|_| VerifierOutcome::Reject("missing-verification-witness".to_string())),
        Box::new(|_| VerifierOutcome::Exception {
            kind: "RuntimeError",
            message: "checker crashed".to_string(),
        }),
        Box::new(
            |_| match VerificationWitness::new("checker", "not-a-digest", "unused") {
                Ok(w) => VerifierOutcome::Witness(w),
                Err(e) => VerifierOutcome::Exception {
                    kind: "TransactionInvariantError",
                    message: e.message,
                },
            },
        ),
        Box::new(move |_| VerifierOutcome::Witness(bad_fp_witness.clone())),
    ];
    for verifier in verifiers {
        match tx.commit_verified("result", verifier) {
            Err(e) if matches!(e.kind, TxErrorKind::CommitRejected | TxErrorKind::Invariant) => {
                rejected += 1;
                reasons.push(PValue::Str(bounded_text(
                    Some(&PValue::Str(e.message)),
                    80,
                )?));
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    let unchanged =
        engine.committed_digest() == committed_digest && engine.commits_len() == commits_before;
    tx.rollback(
        "COMMIT_REJECTED",
        "unverified result rejected",
        None,
        None,
        None,
    )?;
    Ok(PValue::obj(vec![
        ("rejected_attempts", PValue::Int(rejected)),
        ("expected_rejections", PValue::Int(5)),
        ("committed_unchanged", PValue::Bool(unchanged)),
        ("reasons", PValue::Arr(reasons)),
    ]))
}

fn snapshot_isolation_case(
    engine: &TransactionEngine,
    base: &Rc<MathNode>,
) -> Result<PValue, TxError> {
    let snap0 = engine.snapshot();
    let root0 = snap0.reachable();
    let mut tx1 = engine.begin(None, 0)?;
    let mut tx2 = engine.begin(None, 0)?;
    tx1.write_expr("tx1_a", "isolated_expr", "tx1-a", &[base.clone()])?;
    tx2.write_expr("tx2_b", "isolated_expr", "tx2-b", &[base.clone()])?;
    let tx1_sees_own = tx1.get("tx1_a")?.is_some();
    let tx1_sees_tx2 = tx1.get("tx2_b")?.is_some();
    let tx2_sees_own = tx2.get("tx2_b")?.is_some();
    let tx2_sees_tx1 = tx2.get("tx1_a")?.is_some();
    let snap1 = tx1.snapshot()?;
    let snap1_nodes = snap1.reachable();
    tx1.rollback("ISOLATED_FAILURE", "tx1 rolled back", None, None, None)?;
    let tx2_still_reads = tx2.get("tx2_b")?.is_some()
        && tx2
            .get("base")?
            .map(|n| Rc::ptr_eq(&n, base))
            .unwrap_or(false);
    let committed_digest_same = engine.committed_digest() == snap0.digest;
    let tx2_nodes = tx2.snapshot()?.reachable();
    let shared_base_with_snap0 = root0.keys().filter(|k| tx2_nodes.contains_key(*k)).count();
    let shared_tx1_snapshot = root0
        .keys()
        .filter(|k| snap1_nodes.contains_key(*k))
        .count();
    tx2.rollback("ISOLATED_FAILURE", "tx2 rolled back", None, None, None)?;
    Ok(PValue::obj(vec![
        ("tx1_sees_own", PValue::Bool(tx1_sees_own)),
        ("tx1_sees_tx2", PValue::Bool(tx1_sees_tx2)),
        ("tx2_sees_own", PValue::Bool(tx2_sees_own)),
        ("tx2_sees_tx1", PValue::Bool(tx2_sees_tx1)),
        (
            "tx2_isolation_after_tx1_rollback",
            PValue::Bool(tx2_still_reads),
        ),
        (
            "committed_digest_unchanged",
            PValue::Bool(committed_digest_same),
        ),
        ("snap0_reachable_nodes", PValue::Int(root0.len() as i64)),
        ("tx2_reachable_nodes", PValue::Int(tx2_nodes.len() as i64)),
        (
            "tx1_snapshot_reachable_nodes",
            PValue::Int(snap1_nodes.len() as i64),
        ),
        (
            "shared_base_nodes_snap0_tx2",
            PValue::Int(shared_base_with_snap0 as i64),
        ),
        (
            "shared_base_nodes_snap0_tx1_snapshot",
            PValue::Int(shared_tx1_snapshot as i64),
        ),
        (
            "snapshot_survived_rollback",
            PValue::Bool(snap1_nodes.len() > root0.len()),
        ),
    ]))
}

fn cache_and_weak_case() -> Result<PValue, TxError> {
    let mut interner = WeakInterner::new();
    let mut cache = BoundedCache::new(64, 64 * 1024)?;
    let mut created_nodes: Vec<Rc<MathNode>> = Vec::new();
    for index in 0..2000 {
        let (node, _) = interner.intern("cache_entry", &format!("entry-{index}"), &[])?;
        created_nodes.push(node.clone());
        cache.put(&format!("k{index}"), CacheValue::Node(node), None)?;
    }
    created_nodes.clear();
    let live_with_cache = interner.live_count();
    let cache_entries = cache.len();
    let cache_bytes = cache.bytes();
    let evictions = cache.evictions;
    let too_large_ok = !cache.put("oversize", CacheValue::Dummy, Some(128 * 1024))?;
    cache.clear();
    let live_after_clear = interner.live_count();
    Ok(PValue::obj(vec![
        ("insertions", PValue::Int(2000)),
        ("cache_entries", PValue::Int(cache_entries as i64)),
        ("cache_max_entries", PValue::Int(cache.max_entries as i64)),
        ("cache_bytes", PValue::Int(cache_bytes as i64)),
        ("cache_max_bytes", PValue::Int(cache.max_bytes as i64)),
        ("evictions", PValue::Int(evictions as i64)),
        ("too_large_refused", PValue::Bool(too_large_ok)),
        (
            "interner_live_with_cache",
            PValue::Int(live_with_cache as i64),
        ),
        (
            "interner_live_after_cache_clear",
            PValue::Int(live_after_clear as i64),
        ),
        ("interner_peak_live", PValue::Int(interner.peak_live as i64)),
    ]))
}

fn admission_case() -> Result<PValue, TxError> {
    let engine = TransactionEngine::new_full(
        "admission-kernel",
        DEFAULT_LEDGER_RECORDS,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
        Some(1_000_000),
    )?;
    let mut tx1 = engine.begin(None, 400_000)?;
    let mut tx2 = engine.begin(None, 400_000)?;
    match engine.begin(None, 300_000) {
        Err(e) if e.kind == TxErrorKind::AdmissionRefused => {}
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let used_peak = engine.scheduler_used();
    tx1.rollback("BUDGET_TEST", "release t1", None, None, None)?;
    let mut tx3 = engine.begin(None, 300_000)?;
    let admitted_after_release = engine.scheduler_used();
    tx2.rollback("BUDGET_TEST", "release t2", None, None, None)?;
    tx3.finish()?;
    let available_at_end = engine.scheduler_available();
    let live_info = HostMemoryGate::read_meminfo(Path::new("/proc/meminfo")).unwrap_or_default();
    let available_live = live_info.get("MemAvailable").copied();
    let cap_4g = 4i64 << 30;
    let legacy =
        HostMemoryGate::evaluate(cap_4g, available_live, "legacy_3x", DEFAULT_RESERVE_BYTES)?;
    let reserve =
        HostMemoryGate::evaluate(cap_4g, available_live, "reserve", DEFAULT_RESERVE_BYTES)?;
    let synthetic_refuse_legacy = HostMemoryGate::evaluate(
        cap_4g,
        Some(3 * cap_4g - 1),
        "legacy_3x",
        DEFAULT_RESERVE_BYTES,
    )?;
    let synthetic_refuse_reserve = HostMemoryGate::evaluate(
        cap_4g,
        Some(cap_4g + DEFAULT_RESERVE_BYTES - 1),
        "reserve",
        DEFAULT_RESERVE_BYTES,
    )?;
    let unknown_refuse =
        HostMemoryGate::evaluate(cap_4g, None, "legacy_3x", DEFAULT_RESERVE_BYTES)?;
    Ok(PValue::obj(vec![
        ("budget_bytes", PValue::Int(engine.scheduler_budget())),
        (
            "refused_admissions",
            PValue::Int(engine.scheduler_refusals() as i64),
        ),
        (
            "scheduler_refusals",
            PValue::Int(engine.scheduler_refusals() as i64),
        ),
        ("peak_reserved_bytes", PValue::Int(engine.scheduler_peak())),
        ("used_after_two_admissions", PValue::Int(used_peak)),
        (
            "used_after_release_and_admit",
            PValue::Int(admitted_after_release),
        ),
        ("available_at_end", PValue::Int(available_at_end)),
        (
            "reservations",
            PValue::Int(engine.scheduler_reservations() as i64),
        ),
        (
            "live_mem_available_bytes",
            available_live.map(PValue::Int).unwrap_or(PValue::Null),
        ),
        ("live_cap_4g_legacy", legacy),
        ("live_cap_4g_reserve", reserve),
        (
            "synthetic_legacy_refuse",
            PValue::Str(
                synthetic_refuse_legacy
                    .get_str("verdict")
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
        (
            "synthetic_reserve_refuse",
            PValue::Str(
                synthetic_refuse_reserve
                    .get_str("verdict")
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
        (
            "unknown_available_refuse",
            PValue::Str(unknown_refuse.get_str("verdict").unwrap_or("").to_string()),
        ),
    ]))
}

fn restore_case(
    engine: &TransactionEngine,
    base: &Rc<MathNode>,
    iterations: i64,
) -> Result<PValue, TxError> {
    let snapshot = engine.snapshot();
    let baseline_nodes = snapshot.reachable().len();
    let baseline_interner = engine.interner_live_count();
    let mut verified = 0i64;
    let mut deltas: Vec<i64> = Vec::new();
    let mut max_abs_delta = 0i64;
    let started = Instant::now();
    let fingerprint = engine.fingerprint();
    for cycle in 1..=iterations {
        let mut tx_fail = engine.begin(None, 0)?;
        let node = spec_chain(&mut tx_fail, base, &format!("restore-fail-{cycle}"), 8)?;
        tx_fail.write("attempt", node.clone())?;
        tx_fail.rollback(
            "RESTORE_FAILURE",
            &format!("cycle {cycle}"),
            None,
            None,
            None,
        )?;
        drop(node);
        drop(tx_fail);
        let mut tx_ok = engine.begin(None, 0)?;
        let node_ok = spec_chain(&mut tx_ok, base, &format!("restore-ok-{cycle}"), 8)?;
        tx_ok.write("result", node_ok.clone())?;
        let proof_digest = sha256_text(&format!("restore-proof:{}", node_ok.id));
        let witness =
            VerificationWitness::new("prototype-kernel-check", &proof_digest, &fingerprint)?;
        let w = witness.clone();
        tx_ok.commit_verified("result", move |_| VerifierOutcome::Witness(w.clone()))?;
        tx_ok.finish()?;
        drop(node_ok);
        drop(tx_ok);
        engine.restore(&snapshot)?;
        let committed = engine.snapshot();
        let (ok, _) = committed.verify(Some(&fingerprint));
        if ok && committed.digest == snapshot.digest {
            verified += 1;
        }
        let live_nodes = engine.interner_live_count() as i64;
        let delta = live_nodes - baseline_interner as i64;
        deltas.push(delta);
        max_abs_delta = max_abs_delta.max(delta.abs());
    }
    let elapsed = started.elapsed().as_secs_f64();
    let xs: Vec<f64> = (0..deltas.len()).map(|i| (i + 1) as f64).collect();
    let ys: Vec<f64> = deltas.iter().map(|d| *d as f64).collect();
    let reg = regression(&xs, &ys);
    Ok(PValue::obj(vec![
        ("iterations", PValue::Int(iterations)),
        ("verified", PValue::Int(verified)),
        (
            "baseline_reachable_nodes",
            PValue::Int(baseline_nodes as i64),
        ),
        (
            "baseline_interner_live_nodes",
            PValue::Int(baseline_interner as i64),
        ),
        (
            "end_interner_live_nodes",
            PValue::Int(engine.interner_live_count() as i64),
        ),
        (
            "final_delta_nodes",
            PValue::Int(deltas.last().copied().unwrap_or(0)),
        ),
        ("max_abs_delta_nodes", PValue::Int(max_abs_delta)),
        (
            "delta_nodes_slope",
            reg.get("slope").cloned().unwrap_or(PValue::Float(0.0)),
        ),
        (
            "snapshot_restore_verified",
            PValue::Bool(verified == iterations),
        ),
        ("elapsed_s", PValue::Float(py_round(elapsed, 6))),
        (
            "committed_entries_after_restore",
            PValue::Int(engine.committed_entries() as i64),
        ),
    ]))
}

pub fn run_benchmark(
    n_list: &[i64],
    spec_depth: i64,
    commit_n: i64,
    restore_iterations: i64,
    ledger_records: usize,
) -> Result<PValue, TxError> {
    let started = Instant::now();
    let engine = TransactionEngine::new(
        "prototype-bench-kernel",
        ledger_records,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
    )?;
    let base = base_tree(&engine, 48)?;
    let mut fail_cases: Vec<PValue> = Vec::new();
    for n in n_list {
        fail_cases.push(failure_case(
            &engine,
            &base,
            *n,
            spec_depth,
            ledger_records,
        )?);
    }
    let fail_ns: Vec<f64> = n_list.iter().map(|n| *n as f64).collect();
    let fail_bytes: Vec<f64> = fail_cases
        .iter()
        .map(|row| get_float(row, "live_byte_delta"))
        .collect();
    let fail_nodes: Vec<f64> = fail_cases
        .iter()
        .map(|row| get_float(row, "live_node_delta"))
        .collect();
    let fail_scaling = regression(&fail_ns, &fail_bytes);
    let fail_node_scaling = regression(&fail_ns, &fail_nodes);
    let uniform_obstruction = PValue::obj(vec![
        (
            "ledger_records",
            PValue::Int(engine.obstructions_len() as i64),
        ),
        (
            "ledger_bytes",
            PValue::Int(engine.obstruction_bytes() as i64),
        ),
        (
            "occurrences",
            PValue::Int(
                engine
                    .obstruction_first_id()
                    .map(|oid| engine.obstruction_occurrences(&oid))
                    .unwrap_or(0) as i64,
            ),
        ),
        (
            "max_obstruction_bytes",
            PValue::Int(engine.obstruction_max_record_bytes() as i64),
        ),
        (
            "ledger_max_bytes_bound",
            PValue::Int((ledger_records * MAX_OBSTRUCTION_BYTES) as i64),
        ),
    ]);

    let engine_commit = TransactionEngine::new(
        "prototype-bench-kernel",
        ledger_records,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
    )?;
    let base_commit = base_tree(&engine_commit, 48)?;
    let commit = commit_case(&engine_commit, &base_commit, commit_n)?;

    let engine_reject = TransactionEngine::new(
        "prototype-bench-kernel",
        ledger_records,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
    )?;
    let base_reject = base_tree(&engine_reject, 48)?;
    let rejection = verified_commit_rejections(&engine_reject, &base_reject)?;

    let engine_iso = TransactionEngine::new(
        "prototype-bench-kernel",
        ledger_records,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
    )?;
    let base_iso = base_tree(&engine_iso, 48)?;
    let isolation = snapshot_isolation_case(&engine_iso, &base_iso)?;

    let engine_restore = TransactionEngine::new(
        "prototype-bench-kernel",
        ledger_records,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
    )?;
    let base_restore = base_tree(&engine_restore, 48)?;
    let restore = restore_case(&engine_restore, &base_restore, restore_iterations)?;

    let cache_case = cache_and_weak_case()?;
    let admission_case = admission_case()?;

    let elapsed = started.elapsed().as_secs_f64();

    Ok(PValue::obj(vec![
        ("schema", PValue::Str(SCHEMA_BENCH.to_string())),
        (
            "input",
            PValue::obj(vec![
                (
                    "n_list",
                    PValue::Arr(n_list.iter().map(|n| PValue::Int(*n)).collect()),
                ),
                ("spec_depth", PValue::Int(spec_depth)),
                ("commit_n", PValue::Int(commit_n)),
                ("restore_iterations", PValue::Int(restore_iterations)),
                ("ledger_records", PValue::Int(ledger_records as i64)),
                ("gc_disabled_during_measurement", PValue::Bool(true)),
                ("gc_was_enabled", PValue::Bool(false)),
            ]),
        ),
        (
            "failure_rollback",
            PValue::obj(vec![
                ("cases", PValue::Arr(fail_cases)),
                (
                    "live_byte_slope",
                    fail_scaling
                        .get("slope")
                        .cloned()
                        .unwrap_or(PValue::Float(0.0)),
                ),
                (
                    "live_node_slope",
                    fail_node_scaling
                        .get("slope")
                        .cloned()
                        .unwrap_or(PValue::Float(0.0)),
                ),
                ("uniform_obstruction", uniform_obstruction),
            ]),
        ),
        ("verified_commit", commit),
        ("commit_rejection", rejection),
        ("snapshot_isolation", isolation),
        ("restore", restore),
        ("cache_and_weak_interning", cache_case),
        ("admission", admission_case),
        (
            "gc",
            PValue::obj(vec![
                ("disabled_during_measurement", PValue::Bool(true)),
                ("collections_delta", PValue::Int(0)),
                ("forced_gc_calls", PValue::Int(0)),
            ]),
        ),
        ("elapsed_s", PValue::Float(py_round(elapsed, 6))),
    ]))
}

// ---------------------------------------------------------------------------
// Report ingestion
// ---------------------------------------------------------------------------

fn pvalue_get<'a>(value: &'a PValue, key: &str) -> Option<&'a PValue> {
    match value {
        PValue::Obj(_) => value.get(key),
        _ => None,
    }
}

fn get_int_default(rec: &PValue, key: &str, default: i64) -> i64 {
    match pvalue_get(rec, key) {
        Some(v) => pvalue_int(v).unwrap_or(default),
        None => default,
    }
}

fn get_str_default(rec: &PValue, key: &str, default: &str) -> String {
    match pvalue_get(rec, key) {
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Null) | None => {
            if pvalue_get(rec, key).is_some() && matches!(pvalue_get(rec, key), Some(PValue::Null))
            {
                "None".to_string()
            } else {
                default.to_string()
            }
        }
        Some(other) => pvalue_plain_str(other),
    }
}

fn get_bool_value(rec: &PValue, key: &str, default: bool) -> bool {
    match pvalue_get(rec, key) {
        Some(v) => pvalue_truthy(v),
        None => default,
    }
}

fn as_object_or_empty(value: Option<&PValue>) -> PValue {
    match value {
        Some(v) if pvalue_truthy(v) => v.clone(),
        _ => PValue::obj(vec![]),
    }
}

pub fn ingest_failed_construction_report(report_path: &Path) -> Result<PValue, TxError> {
    let raw = fs::read(report_path).map_err(|e| {
        TxError::new(
            TxErrorKind::RestoreRefused,
            format!("cannot read {}: {e}", report_path.display()),
        )
    })?;
    let text = String::from_utf8(raw.clone())
        .map_err(|e| TxError::new(TxErrorKind::Invariant, format!("unicode decode: {e}")))?;
    let report = measurement_util::read_json_str_py_loose(&text)
        .map_err(|e| TxError::new(TxErrorKind::Invariant, format!("json decode: {e}")))?;
    if report.get_str("schema") != Some(fcb::SCHEMA) {
        let reported = report
            .get("schema")
            .map(pvalue_repr)
            .unwrap_or_else(|| "None".to_string());
        return invariant(format!("unexpected report schema: {reported}"));
    }
    let done = as_object_or_empty(report.get("done"));
    let fingerprint_value = pvalue_get(&done, "kernel_fp")
        .filter(|v| pvalue_truthy(v))
        .cloned()
        .unwrap_or(PValue::Str(String::new()));
    let fingerprint = match &fingerprint_value {
        PValue::Str(s) => s.clone(),
        other => pvalue_plain_str(other),
    };
    if fingerprint.is_empty() {
        return invariant("report missing kernel_fp");
    }
    let gate = as_object_or_empty(report.get("gate"));
    if !get_bool_value(&gate, "passed", false) {
        return Err(TxError::new(
            TxErrorKind::RestoreRefused,
            "report gate did not pass",
        ));
    }
    if !pvalue_num_equal_int(done.get("errors"), 0)
        || !pvalue_num_equal_int(done.get("kernel_fp_unchanged"), 1)
    {
        return Err(TxError::new(
            TxErrorKind::RestoreRefused,
            "report has errors or kernel fingerprint change",
        ));
    }
    let engine = TransactionEngine::new(
        &fingerprint,
        DEFAULT_LEDGER_RECORDS,
        DEFAULT_CACHE_ENTRIES,
        DEFAULT_CACHE_BYTES,
    )?;
    let mut shared_tx = engine.begin(None, 0)?;
    let schema_label = match report.get("schema") {
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Null) | None => String::new(),
        Some(other) => pvalue_plain_str(other),
    };
    let schema_node = shared_tx.node("benchmark_report_schema", &schema_label, &[])?;
    shared_tx.write("schema", schema_node.clone())?;
    let schema_witness = VerificationWitness::new(
        "failed_construction_report_schema_check",
        &sha256_text(&format!("schema:{}", schema_node.id)),
        &fingerprint,
    )?;
    let sw = schema_witness.clone();
    shared_tx.commit_verified("schema", move |_| VerifierOutcome::Witness(sw.clone()))?;
    shared_tx.finish()?;

    let cases_value = as_object_or_empty(report.get("cases"));
    let mut case_entries: Vec<(String, PValue)> = match &cases_value {
        PValue::Obj(members) => members.clone(),
        _ => Vec::new(),
    };
    case_entries.sort_by(|(an, av), (bn, bv)| {
        let ak = get_str_default(av, "kind", "");
        let bk = get_str_default(bv, "kind", "");
        let anum = get_int_default(av, "n", 0);
        let bnum = get_int_default(bv, "n", 0);
        ak.cmp(&bk).then(anum.cmp(&bnum)).then(an.cmp(bn))
    });
    let mut committed_cases = 0i64;
    let mut rejected_cases = 0i64;
    let mut obstruction_cases = 0i64;
    let mut failure_events_represented = 0i64;
    let mut max_obstruction_bytes = 0usize;
    let mut min_obstruction_bytes = MAX_OBSTRUCTION_BYTES;
    let mut max_abandoned_live_delta = 0i64;
    let mut max_legitimate_live_delta = 0i64;
    let live_delta_tolerance = fcb::tolerance_i64("max_total_live_bytes");
    let max_fail_msg_limit = fcb::tolerance_i64("max_fail_message_bytes");
    let max_legit_tolerance = fcb::tolerance_i64("max_legit_bytes_per_retained_theorem");
    let restore_abs_tolerance = fcb::tolerance_i64("max_restore_abs_delta_bytes");
    let mut max_fail_msg_len = 0i64;
    let mut restored_verified = 0i64;
    let mut restore_cycles = 0i64;
    let mut case_rows: Vec<PValue> = Vec::new();

    let case_ok = |case: &PValue| -> (bool, String) {
        if !get_bool_value(case, "failure_steps_classified", false) {
            return (false, "failure-steps-unclassified".to_string());
        }
        if get_int_default(case, "fail_class_bad", 0) != 0 {
            return (false, "fail-class-bad".to_string());
        }
        if get_int_default(case, "success_bad", 0) != 0 {
            return (false, "success-bad".to_string());
        }
        if get_int_default(case, "success_checked", 0) != get_int_default(case, "success_count", 0)
        {
            return (false, "success-not-checked".to_string());
        }
        if get_int_default(case, "success_total", 0) != get_int_default(case, "success_count", 0) {
            return (false, "success-total-mismatch".to_string());
        }
        if get_int_default(case, "max_fail_msg_len", 0) > max_fail_msg_limit {
            return (false, "failure-message-unbounded".to_string());
        }
        if let Some(PValue::Obj(members)) = pvalue_get(case, "fail_prefix_counts") {
            for (prefix, _) in members {
                if !fcb::allowed_fail_prefix(prefix) {
                    return (false, format!("failure-prefix-not-allowed:{prefix}"));
                }
            }
        }
        if get_str_default(case, "kind", "") == "fail"
            && get_int_default(case, "retained_thms", 0) != 0
        {
            return (false, "failed-case-retained-theorems".to_string());
        }
        let kind = get_str_default(case, "kind", "");
        let live_delta = get_int_default(case, "live_delta_bytes", 0);
        if kind == "fail" || kind == "mixed_drop" {
            if live_delta > live_delta_tolerance {
                return (false, "live-delta-over-tolerance".to_string());
            }
        } else if kind == "mixed_retain" {
            let retained = get_int_default(case, "retained_thms", 0);
            if retained <= 0 {
                return (false, "retained-case-no-theorems".to_string());
            }
            if live_delta > retained * max_legit_tolerance {
                return (false, "legitimate-growth-over-tolerance".to_string());
            }
        }
        if kind == "restore" {
            let restoration = as_object_or_empty(case.get("restoration"));
            if get_int_default(&restoration, "verified_count", 0)
                != get_int_default(&restoration, "restore_count", 0)
            {
                return (false, "restore-not-verified".to_string());
            }
            if get_int_default(case, "snapshot_verified", 0) != 1 {
                return (false, "final-snapshot-not-verified".to_string());
            }
            if get_int_default(&restoration, "max_abs_delta_bytes", 0).abs() > restore_abs_tolerance
            {
                return (false, "restore-delta-over-tolerance".to_string());
            }
        }
        (true, "ok".to_string())
    };

    for (case_name, case) in &case_entries {
        let kind = get_str_default(case, "kind", "");
        let fail_count = get_int_default(case, "fail_count", 0);
        let success_count = get_int_default(case, "success_count", 0);
        let live_delta = get_int_default(case, "live_delta_bytes", 0);
        if kind == "mixed_retain" {
            max_legitimate_live_delta = max_legitimate_live_delta.max(live_delta);
        } else {
            max_abandoned_live_delta = max_abandoned_live_delta.max(live_delta);
        }
        max_fail_msg_len = max_fail_msg_len.max(get_int_default(case, "max_fail_msg_len", 0));
        failure_events_represented += fail_count;
        if kind == "restore" {
            let restoration = as_object_or_empty(case.get("restoration"));
            restore_cycles += get_int_default(&restoration, "restore_count", 0);
            restored_verified += get_int_default(&restoration, "verified_count", 0);
        }
        let summary_bits = PValue::obj(vec![
            ("case", PValue::Str(case_name.clone())),
            ("kind", PValue::Str(kind.clone())),
            ("n", PValue::Int(get_int_default(case, "n", 0))),
            ("steps", PValue::Int(get_int_default(case, "steps", 0))),
            ("fail_count", PValue::Int(fail_count)),
            ("success_count", PValue::Int(success_count)),
            (
                "fail_prefix_counts",
                case.get("fail_prefix_counts")
                    .cloned()
                    .unwrap_or(PValue::Null),
            ),
            (
                "max_fail_msg_len",
                PValue::Int(get_int_default(case, "max_fail_msg_len", 0)),
            ),
            ("live_delta_bytes", PValue::Int(live_delta)),
            (
                "begin_live_bytes",
                PValue::Int(get_int_default(case, "begin_live_bytes", 0)),
            ),
            (
                "end_live_bytes",
                PValue::Int(get_int_default(case, "end_live_bytes", 0)),
            ),
            (
                "retained_thms",
                PValue::Int(get_int_default(case, "retained_thms", 0)),
            ),
            (
                "retained_tree_nodes",
                PValue::Int(get_int_default(case, "retained_tree_nodes", 0)),
            ),
            (
                "snapshot_verified",
                PValue::Int(get_int_default(case, "snapshot_verified", 0)),
            ),
            (
                "failure_steps_classified",
                PValue::Bool(get_bool_value(case, "failure_steps_classified", false)),
            ),
            (
                "fail_class_bad",
                PValue::Int(get_int_default(case, "fail_class_bad", 0)),
            ),
            (
                "success_bad",
                PValue::Int(get_int_default(case, "success_bad", 0)),
            ),
        ]);
        let summary_digest = sha256_bytes(&canonical_json_bytes(&summary_bits));
        let mut tx = engine.begin(None, 0)?;
        if success_count > 0 {
            let digest_node = tx.node("report_digest", &summary_digest, &[])?;
            let case_node = tx.node(
                "benchmark_case_summary",
                case_name,
                &[schema_node.clone(), digest_node],
            )?;
            tx.write(case_name, case_node)?;
            let (ok, reason) = case_ok(case);
            if ok {
                let witness = VerificationWitness::new(
                    "failed_construction_report_case_check",
                    &summary_digest,
                    &fingerprint,
                )?;
                let w = witness.clone();
                tx.commit_verified(case_name, move |_| VerifierOutcome::Witness(w.clone()))?;
                committed_cases += 1;
            } else {
                rejected_cases += 1;
                case_rows.push(PValue::obj(vec![
                    ("case", PValue::Str(case_name.clone())),
                    ("verifiable", PValue::Bool(false)),
                    ("reason", PValue::Str(reason)),
                ]));
            }
        }
        if fail_count > 0 {
            obstruction_cases += 1;
            let prefix_counts = as_object_or_empty(case.get("fail_prefix_counts"));
            let obstruction_class = match &prefix_counts {
                PValue::Obj(members) if !members.is_empty() => {
                    let mut best_key = String::new();
                    let mut best_count = i64::MIN;
                    for (key, value) in members {
                        let count = pvalue_int(value).unwrap_or(0);
                        if count > best_count
                            || (count == best_count && (best_key.is_empty() || key < &best_key))
                        {
                            best_count = count;
                            best_key = key.clone();
                        }
                    }
                    best_key
                }
                _ => fcb::EXPECTED_FAIL_PREFIX.to_string(),
            };
            let detail = format!("report case {case_name} failures={fail_count}");
            let residual = PValue::Str(summary_digest.clone());
            let context = PValue::obj(vec![
                ("case", PValue::Str(case_name.clone())),
                ("kind", PValue::Str(kind.clone())),
                ("n", PValue::Int(get_int_default(case, "n", 0))),
            ]);
            let mut extra = BTreeMap::new();
            extra.insert("measured_fail_count".to_string(), fail_count);
            extra.insert("measured_live_delta_bytes".to_string(), live_delta.max(0));
            extra.insert(
                "measured_max_fail_msg_len".to_string(),
                get_int_default(case, "max_fail_msg_len", 0),
            );
            extra.insert(
                "measured_case_alloc_bytes".to_string(),
                get_int_default(case, "case_alloc_bytes", 0).max(0),
            );
            extra.insert(
                "measured_success_bad".to_string(),
                get_int_default(case, "success_bad", 0),
            );
            let record = tx.rollback(
                &obstruction_class,
                &detail,
                Some(&residual),
                Some(&context),
                Some(&extra),
            )?;
            max_obstruction_bytes = max_obstruction_bytes.max(record.byte_size);
            min_obstruction_bytes = min_obstruction_bytes.min(record.byte_size);
            let (ok_v, reason_v) = record.verify();
            if !ok_v {
                return invariant(format!("obstruction invalid: {reason_v}"));
            }
        } else {
            tx.finish()?;
        }
        drop(tx);
    }

    let reachable = engine.committed_reachable();
    let case_nodes_sharing_schema = reachable
        .values()
        .filter(|node| {
            node.op == "benchmark_case_summary"
                && node
                    .children
                    .iter()
                    .any(|child| Rc::ptr_eq(child, &schema_node))
        })
        .count();
    let report_sha256 = sha256_bytes(&fs::read(report_path).map_err(|e| {
        TxError::new(
            TxErrorKind::RestoreRefused,
            format!("cannot read {}: {e}", report_path.display()),
        )
    })?);
    Ok(PValue::obj(vec![
        ("schema", PValue::Str(SCHEMA_INGEST.to_string())),
        ("report_path", PValue::Str(fcb::py_path_string(report_path))),
        ("report_sha256", PValue::Str(report_sha256)),
        ("report_gate_passed", PValue::Bool(true)),
        ("kernel_fp", PValue::Str(fingerprint)),
        ("cases_processed", PValue::Int(case_entries.len() as i64)),
        ("committed_cases", PValue::Int(committed_cases)),
        ("rejected_cases", PValue::Int(rejected_cases)),
        ("obstruction_cases", PValue::Int(obstruction_cases)),
        (
            "failure_events_represented",
            PValue::Int(failure_events_represented),
        ),
        (
            "obstruction_ledger_records",
            PValue::Int(engine.obstructions_len() as i64),
        ),
        (
            "obstruction_ledger_bytes",
            PValue::Int(engine.obstruction_bytes() as i64),
        ),
        (
            "obstruction_max_bytes",
            PValue::Int(max_obstruction_bytes as i64),
        ),
        (
            "obstruction_min_bytes",
            PValue::Int(if obstruction_cases > 0 {
                min_obstruction_bytes as i64
            } else {
                0
            }),
        ),
        (
            "obstruction_bound_bytes",
            PValue::Int(MAX_OBSTRUCTION_BYTES as i64),
        ),
        (
            "max_abandoned_live_delta_bytes",
            PValue::Int(max_abandoned_live_delta),
        ),
        (
            "max_legitimate_live_delta_bytes",
            PValue::Int(max_legitimate_live_delta),
        ),
        (
            "live_delta_tolerance_bytes",
            PValue::Int(live_delta_tolerance),
        ),
        (
            "legit_bytes_per_retained_theorem_tolerance",
            PValue::Int(max_legit_tolerance),
        ),
        (
            "max_measured_fail_message_bytes",
            PValue::Int(max_fail_msg_len),
        ),
        ("restore_cycles", PValue::Int(restore_cycles)),
        ("restore_verified", PValue::Int(restored_verified)),
        (
            "restore_verification_complete",
            PValue::Bool(restore_cycles == restored_verified),
        ),
        (
            "committed_entries",
            PValue::Int(engine.committed_entries() as i64),
        ),
        (
            "committed_reachable_nodes",
            PValue::Int(reachable.len() as i64),
        ),
        ("shared_schema_node_id", PValue::Str(schema_node.id.clone())),
        (
            "structural_sharing",
            PValue::obj(vec![
                (
                    "committed_entries",
                    PValue::Int(engine.committed_entries() as i64),
                ),
                ("reachable_nodes", PValue::Int(reachable.len() as i64)),
                (
                    "case_nodes_sharing_schema",
                    PValue::Int(case_nodes_sharing_schema as i64),
                ),
            ]),
        ),
        ("committed_digest", PValue::Str(engine.committed_digest())),
        ("case_rows", PValue::Arr(case_rows)),
    ]))
}

// ---------------------------------------------------------------------------
// Summaries and CLI
// ---------------------------------------------------------------------------

fn py_bool(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}

fn get_int(rec: &PValue, key: &str) -> i64 {
    rec.get_i64(key).unwrap_or(0)
}
fn get_float(rec: &PValue, key: &str) -> f64 {
    rec.get_f64(key).unwrap_or(0.0)
}
fn get_bool(rec: &PValue, key: &str) -> bool {
    rec.get_bool(key).unwrap_or(false)
}
fn get_str<'a>(rec: &'a PValue, key: &str) -> &'a str {
    rec.get_str(key).unwrap_or("")
}

pub fn summarize_benchmark(result: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    let fr = result
        .get("failure_rollback")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let cases = fr.get("cases").and_then(PValue::as_arr).unwrap_or(&[]);
    let case_text: Vec<String> = cases
        .iter()
        .map(|row| {
            format!(
                "N={}:delta_nodes={},delta_bytes={},discarded={},obs_B={}",
                get_int(row, "n"),
                get_int(row, "live_node_delta"),
                get_int(row, "live_byte_delta"),
                get_int(row, "discarded_nodes_total"),
                get_int(row, "max_obstruction_bytes")
            )
        })
        .collect();
    lines.push(format!("failure rollback: {}", case_text.join(" ")));
    let obs = fr
        .get("uniform_obstruction")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "obstruction ledger: records={} bytes={} occurrences={} max_record_bytes={} byte_slope={:.3} node_slope={:.3}",
        get_int(&obs, "ledger_records"),
        get_int(&obs, "ledger_bytes"),
        get_int(&obs, "occurrences"),
        get_int(&obs, "max_obstruction_bytes"),
        get_float(&fr, "live_byte_slope"),
        get_float(&fr, "live_node_slope")
    ));
    let vc = result
        .get("verified_commit")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "verified commit: n={} entries={} reachable_nodes={} retained_growth={}",
        get_int(&vc, "n"),
        get_int(&vc, "committed_entries"),
        get_int(&vc, "committed_reachable_nodes"),
        get_int(&vc, "retained_node_growth")
    ));
    let rej = result
        .get("commit_rejection")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "verified commit rejection: {}/{} rejected committed_unchanged={}",
        get_int(&rej, "rejected_attempts"),
        get_int(&rej, "expected_rejections"),
        py_bool(get_bool(&rej, "committed_unchanged"))
    ));
    let iso = result
        .get("snapshot_isolation")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "snapshot isolation: tx1_sees_tx2={} tx2_sees_tx1={} committed_unchanged={} shared_base={}/{}",
        py_bool(get_bool(&iso, "tx1_sees_tx2")),
        py_bool(get_bool(&iso, "tx2_sees_tx1")),
        py_bool(get_bool(&iso, "committed_digest_unchanged")),
        get_int(&iso, "shared_base_nodes_snap0_tx2"),
        get_int(&iso, "snap0_reachable_nodes")
    ));
    let rs = result
        .get("restore")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "snapshot restore: {}/{} verified final_delta_nodes={} max_abs_delta={} slope={:.3}",
        get_int(&rs, "verified"),
        get_int(&rs, "iterations"),
        get_int(&rs, "final_delta_nodes"),
        get_int(&rs, "max_abs_delta_nodes"),
        get_float(&rs, "delta_nodes_slope")
    ));
    let ca = result
        .get("cache_and_weak_interning")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "bounded cache: entries={}/{} bytes={}/{} evictions={} outer_live={}",
        get_int(&ca, "cache_entries"),
        get_int(&ca, "cache_max_entries"),
        get_int(&ca, "cache_bytes"),
        get_int(&ca, "cache_max_bytes"),
        get_int(&ca, "evictions"),
        get_int(&ca, "interner_live_after_cache_clear")
    ));
    let ad = result
        .get("admission")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let legacy = ad
        .get("live_cap_4g_legacy")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let reserve = ad
        .get("live_cap_4g_reserve")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "admission: refusals={} peak={}/{} live_legacy={} live_reserve={}",
        get_int(&ad, "refused_admissions"),
        get_int(&ad, "peak_reserved_bytes"),
        get_int(&ad, "budget_bytes"),
        get_str(&legacy, "verdict"),
        get_str(&reserve, "verdict")
    ));
    let gc_info = result
        .get("gc")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    lines.push(format!(
        "gc: disabled_during_measurement={} collections_delta={} forced_gc_calls={}",
        py_bool(get_bool(&gc_info, "disabled_during_measurement")),
        get_int(&gc_info, "collections_delta"),
        get_int(&gc_info, "forced_gc_calls")
    ));
    lines.join("\n")
}

pub fn summarize_ingest(result: &PValue) -> String {
    [
        format!(
            "report: {} sha256={}",
            get_str(result, "report_path"),
            get_str(result, "report_sha256")
        ),
        format!(
            "gate_passed={} cases={} committed={} rejected={} obstruction_cases={}",
            py_bool(get_bool(result, "report_gate_passed")),
            get_int(result, "cases_processed"),
            get_int(result, "committed_cases"),
            get_int(result, "rejected_cases"),
            get_int(result, "obstruction_cases")
        ),
        format!(
            "failure_events_represented={} ledger_records={} ledger_bytes={} obstruction_max_bytes={}/{}",
            get_int(result, "failure_events_represented"),
            get_int(result, "obstruction_ledger_records"),
            get_int(result, "obstruction_ledger_bytes"),
            get_int(result, "obstruction_max_bytes"),
            get_int(result, "obstruction_bound_bytes")
        ),
        format!(
            "max_abandoned_live_delta_bytes={} tolerance={} max_legitimate_live_delta_bytes={} max_fail_msg_bytes={}",
            get_int(result, "max_abandoned_live_delta_bytes"),
            get_int(result, "live_delta_tolerance_bytes"),
            get_int(result, "max_legitimate_live_delta_bytes"),
            get_int(result, "max_measured_fail_message_bytes")
        ),
        format!(
            "restore_verified={}/{} committed_entries={} reachable_nodes={}",
            get_int(result, "restore_verified"),
            get_int(result, "restore_cycles"),
            get_int(result, "committed_entries"),
            get_int(result, "committed_reachable_nodes")
        ),
    ]
    .join("\n")
}

pub fn run(argv: &[String]) -> i32 {
    if argv.is_empty() {
        eprintln!("usage: mathematical_transaction <bench|ingest-benchmark> [options]");
        return 2;
    }
    let command = argv[0].as_str();
    let mut options: Vec<(String, String)> = Vec::new();

    let mut i = 1usize;
    let value_opts: &[&str] = match command {
        "bench" => &[
            "--n-list",
            "--spec-depth",
            "--commit-n",
            "--restore-iterations",
            "--ledger-records",
            "--out",
        ],
        "ingest-benchmark" => &["--report", "--out"],
        _ => &[],
    };
    if command != "bench" && command != "ingest-benchmark" {
        eprintln!("mathematical_transaction: error: unknown command {command}");
        return 2;
    }
    while i < argv.len() {
        let arg = argv[i].clone();
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        if !value_opts.contains(&name.as_str()) {
            if name == "-h" || name == "--help" {
                println!("usage: mathematical_transaction {command} [options]");
                return 0;
            }
            eprintln!("mathematical_transaction: error: unrecognized arguments: {arg}");
            return 2;
        }
        let value = if let Some(v) = inline {
            v
        } else {
            i += 1;
            if i >= argv.len() {
                eprintln!(
                    "mathematical_transaction: error: argument {name}: expected one argument"
                );
                return 2;
            }
            argv[i].clone()
        };
        options.push((name, value));
        i += 1;
    }
    let get_opt = |name: &str| -> Option<String> {
        options
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    };
    let parse_i = |name: &str, default: i64| -> Result<i64, i32> {
        match get_opt(name) {
            None => Ok(default),
            Some(v) => {
                match v.trim().parse::<i64>() {
                    Ok(parsed) => Ok(parsed),
                    Err(_) => {
                        eprintln!("mathematical_transaction: error: argument {name}: invalid int value: {v}");
                        Err(2)
                    }
                }
            }
        }
    };
    if command == "bench" {
        let n_list_text = get_opt("--n-list").unwrap_or_else(|| "1,10,100,1000,10000".to_string());
        let mut n_list: Vec<i64> = Vec::new();
        let mut parse_error = false;
        for part in n_list_text.split(',') {
            if part.trim().is_empty() {
                continue;
            }
            match part.trim().parse::<i64>() {
                Ok(v) => n_list.push(v),
                Err(_) => {
                    parse_error = true;
                    break;
                }
            }
        }
        if parse_error {
            eprintln!("invalid --n-list");
            return 2;
        }
        if n_list.is_empty() || n_list.iter().any(|n| *n <= 0) {
            eprintln!("--n-list values must be positive integers");
            return 2;
        }
        let spec_depth = match parse_i("--spec-depth", 12) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let commit_n = match parse_i("--commit-n", 100) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let restore_iterations = match parse_i("--restore-iterations", 100) {
            Ok(v) => v,
            Err(rc) => return rc,
        };
        let ledger_records = match parse_i("--ledger-records", DEFAULT_LEDGER_RECORDS as i64) {
            Ok(v) if v > 0 => v as usize,
            Ok(_) => {
                eprintln!("mathematical_transaction: error: max_records must be positive");
                return 2;
            }
            Err(rc) => return rc,
        };
        let result = match run_benchmark(
            &n_list,
            spec_depth,
            commit_n,
            restore_iterations,
            ledger_records,
        ) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("mathematical_transaction: error: {e}");
                return 1;
            }
        };
        println!("{}", summarize_benchmark(&result));
        if let Some(out) = get_opt("--out").filter(|s| !s.is_empty()) {
            if let Err(e) = write_report(Path::new(&out), &result) {
                eprintln!("mathematical_transaction: error: {e}");
                return 1;
            }
        }
        return 0;
    }
    let report_path = get_opt("--report").unwrap_or_else(|| {
        fcb::repo_root()
            .join("research")
            .join("receipts")
            .join("t11_126_6-measurements")
            .join("failed_construction_benchmark.json")
            .to_string_lossy()
            .into_owned()
    });
    let result = match ingest_failed_construction_report(Path::new(&report_path)) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("mathematical_transaction: error: {e}");
            return 1;
        }
    };
    println!("{}", summarize_ingest(&result));
    if let Some(out) = get_opt("--out").filter(|s| !s.is_empty()) {
        if let Err(e) = write_report(Path::new(&out), &result) {
            eprintln!("mathematical_transaction: error: {e}");
            return 1;
        }
    }
    0
}

fn write_report(path: &Path, value: &PValue) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let text = value.dumps_pretty(2, true, true) + "\n";
    fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_text_matches_python_truncation_shape() {
        let huge = "x".repeat(200_000);
        let text = bounded_text(Some(&PValue::Str(huge.clone())), 64).unwrap();
        assert_eq!(text.chars().count(), 64);
        assert!(text.contains(':'));
        assert!(!text.contains(&huge));
        let digest = sha256_text(&huge);
        assert!(text.ends_with(&digest[..16]));
    }

    #[test]
    fn host_gate_boundaries() {
        let cap = 4i64 << 30;
        let allow =
            HostMemoryGate::evaluate(cap, Some(3 * cap), "legacy_3x", DEFAULT_RESERVE_BYTES)
                .unwrap();
        assert_eq!(allow.get_str("verdict"), Some("allow"));
        let refuse =
            HostMemoryGate::evaluate(cap, Some(3 * cap - 1), "legacy_3x", DEFAULT_RESERVE_BYTES)
                .unwrap();
        assert_eq!(refuse.get_str("verdict"), Some("refuse"));
        let unknown =
            HostMemoryGate::evaluate(cap, None, "legacy_3x", DEFAULT_RESERVE_BYTES).unwrap();
        assert_eq!(unknown.get_str("verdict"), Some("refuse"));
    }
}
