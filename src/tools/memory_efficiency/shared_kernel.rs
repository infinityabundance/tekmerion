//! T11.123.13 — second memory kernel prototype with maximal sharing.
//!
//! **NOT on the authoritative verdict path. NOT part of the trusted base.**
//! Nothing in `src/native/*` calls this module; no admission path, verdict
//! path or certificate constructor uses it, and it introduces no new axiom or
//! rule. It exists only as an independently written prototype that checks the
//! same five-rule [`Certificate`] calculus over a hash-consed shared term
//! arena, so its memory behaviour can be measured and its accept/refuse
//! behaviour compared against [`crate::native::check`].
//!
//! Terms are stored once in a shared arena of [`SharedTermId`]s with a bounded
//! interning table (FIFO eviction never invalidates existing ids).
//! Structural equality compares the shared nodes recursively with memoisation;
//! id equality is a fast path only when the interner returned the same id, and
//! two distinct ids produced after eviction remain structurally equal.
//!
//! The `bitblast` rule delegates to the same existing bit-blaster and LRAT
//! attacker (`crate::native::bitblast`, `Cnf::parse_dimacs`,
//! `crate::native::check_lrat`) that the trusted checker uses; the other four
//! rules (`refl`, `sym`, `trans`, `congr`) are implemented directly over the
//! shared arena. This prototype therefore shares the trusted primitives for
//! bit-blasting and LRAT and does not claim to be a fully independent second
//! implementation of those two primitives; its independent part is the term
//! representation and the four equational rules.
//!
//! Soundness / trusted-base statement: this module returns its own
//! [`SharedTheorem`] only for diagnostic comparison. It cannot produce a
//! `crate::native::Theorem` and no code path may treat its acceptance as an
//! authoritative verdict. Any future admission use would require an explicit
//! decision record and trusted-base analysis; none is proposed here.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use crate::native::{
    bitblast, check as native_check, check_lrat, Blob, BlobKind, Certificate, Cnf,
    Error as NativeError, Rule, Step, Term,
};

use crate::tools::json::Json;

use super::dag::{MemError, MemResult};

const ADD_COMM_FIXTURE: &str = include_str!("../../../tests/fixtures/native/add_comm_8.cert");

fn err<T>(code: &'static str, message: impl Into<String>) -> MemResult<T> {
    Err(MemError::new(code, message))
}

// ---------------------------------------------------------------------------
// Shared term arena
// ---------------------------------------------------------------------------

/// A compact 32-bit handle into a [`SharedArena`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SharedTermId(pub u32);

impl SharedTermId {
    pub fn raw(self) -> u32 {
        self.0
    }
}

/// One immutable hash-consed term node.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SharedNode {
    Bool(bool),
    Not(SharedTermId),
    Eq {
        width: u32,
        left: SharedTermId,
        right: SharedTermId,
    },
    Var {
        width: u32,
        name: String,
    },
    Const {
        width: u32,
        value: u64,
    },
    Add {
        width: u32,
        left: SharedTermId,
        right: SharedTermId,
    },
    Sub {
        width: u32,
        left: SharedTermId,
        right: SharedTermId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedArena {
    nodes: Vec<SharedNode>,
    table: BTreeMap<SharedNode, SharedTermId>,
    order: VecDeque<(SharedNode, SharedTermId)>,
    pub max_table_entries: usize,
    pub intern_hits: u64,
    pub intern_misses: u64,
    pub table_evictions: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SharedKernelError {
    DanglingRef(u32),
    RuleMismatch(&'static str),
    MissingBlob,
    BlobKindMismatch,
    CnfMismatch,
    BadDimacs,
    Lrat,
    MissingTheorem(u32),
    InvalidTerm,
    TableFull,
}

impl SharedKernelError {
    pub fn category(&self) -> &'static str {
        match self {
            SharedKernelError::DanglingRef(_) => "dangling-ref",
            SharedKernelError::RuleMismatch(_) => "rule-mismatch",
            SharedKernelError::MissingBlob => "missing-blob",
            SharedKernelError::BlobKindMismatch => "blob-kind-mismatch",
            SharedKernelError::CnfMismatch => "cnf-mismatch",
            SharedKernelError::BadDimacs => "bad-dimacs",
            SharedKernelError::Lrat => "lrat",
            SharedKernelError::MissingTheorem(_) => "missing-theorem",
            SharedKernelError::InvalidTerm => "invalid-term",
            SharedKernelError::TableFull => "table-full",
        }
    }
}

impl fmt::Display for SharedKernelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SharedKernelError::DanglingRef(id) => write!(f, "dangling-ref: step {id}"),
            SharedKernelError::RuleMismatch(why) => write!(f, "rule-mismatch: {why}"),
            SharedKernelError::MissingBlob => write!(f, "missing-blob"),
            SharedKernelError::BlobKindMismatch => write!(f, "blob-kind-mismatch"),
            SharedKernelError::CnfMismatch => write!(f, "cnf-mismatch"),
            SharedKernelError::BadDimacs => write!(f, "bad-dimacs"),
            SharedKernelError::Lrat => write!(f, "lrat"),
            SharedKernelError::MissingTheorem(id) => write!(f, "missing-theorem: {id}"),
            SharedKernelError::InvalidTerm => write!(f, "invalid-term"),
            SharedKernelError::TableFull => write!(f, "table-full"),
        }
    }
}

impl std::error::Error for SharedKernelError {}

impl SharedArena {
    pub fn new(max_table_entries: usize) -> MemResult<Self> {
        if max_table_entries == 0 {
            return err(
                "invalid-table-bound",
                "interning table bound must be positive",
            );
        }
        Ok(SharedArena {
            nodes: Vec::new(),
            table: BTreeMap::new(),
            order: VecDeque::new(),
            max_table_entries,
            intern_hits: 0,
            intern_misses: 0,
            table_evictions: 0,
        })
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: SharedTermId) -> Result<&SharedNode, SharedKernelError> {
        self.nodes
            .get(id.0 as usize)
            .ok_or(SharedKernelError::InvalidTerm)
    }

    fn child_valid(&self, id: SharedTermId) -> bool {
        (id.0 as usize) < self.nodes.len()
    }

    pub fn intern(&mut self, node: SharedNode) -> Result<SharedTermId, SharedKernelError> {
        match &node {
            SharedNode::Not(child) => {
                if !self.child_valid(*child) {
                    return Err(SharedKernelError::InvalidTerm);
                }
            }
            SharedNode::Eq { left, right, .. }
            | SharedNode::Add { left, right, .. }
            | SharedNode::Sub { left, right, .. } => {
                if !self.child_valid(*left) || !self.child_valid(*right) {
                    return Err(SharedKernelError::InvalidTerm);
                }
            }
            _ => {}
        }
        if let Some(existing) = self.table.get(&node) {
            self.intern_hits = self.intern_hits.saturating_add(1);
            return Ok(*existing);
        }
        if self.nodes.len() >= u32::MAX as usize {
            return Err(SharedKernelError::TableFull);
        }
        let id = SharedTermId(self.nodes.len() as u32);
        self.nodes.push(node.clone());
        self.table.insert(node.clone(), id);
        self.order.push_back((node, id));
        self.intern_misses = self.intern_misses.saturating_add(1);
        while self.table.len() > self.max_table_entries {
            let Some((key, evicted)) = self.order.pop_front() else {
                break;
            };
            if self.table.get(&key) == Some(&evicted) {
                self.table.remove(&key);
                self.table_evictions = self.table_evictions.saturating_add(1);
            }
        }
        Ok(id)
    }

    pub fn intern_native_term(&mut self, term: &Term) -> Result<SharedTermId, SharedKernelError> {
        let node = match term {
            Term::Bool(value) => SharedNode::Bool(*value),
            Term::Not(inner) => SharedNode::Not(self.intern_native_term(inner)?),
            Term::Eq { width, left, right } => SharedNode::Eq {
                width: *width,
                left: self.intern_native_term(left)?,
                right: self.intern_native_term(right)?,
            },
            Term::Var { width, name } => SharedNode::Var {
                width: *width,
                name: name.clone(),
            },
            Term::Const { width, value } => SharedNode::Const {
                width: *width,
                value: *value,
            },
            Term::Add { width, left, right } => SharedNode::Add {
                width: *width,
                left: self.intern_native_term(left)?,
                right: self.intern_native_term(right)?,
            },
            Term::Sub { width, left, right } => SharedNode::Sub {
                width: *width,
                left: self.intern_native_term(left)?,
                right: self.intern_native_term(right)?,
            },
        };
        self.intern(node)
    }

    pub fn to_native_term(&self, id: SharedTermId) -> Result<Term, SharedKernelError> {
        let node = self.node(id)?;
        match node {
            SharedNode::Bool(value) => Ok(Term::Bool(*value)),
            SharedNode::Not(inner) => {
                let child = self.to_native_term(*inner)?;
                Term::not(child).map_err(|_| SharedKernelError::InvalidTerm)
            }
            SharedNode::Eq { left, right, .. } => {
                let l = self.to_native_term(*left)?;
                let r = self.to_native_term(*right)?;
                Term::eq(l, r).map_err(|_| SharedKernelError::InvalidTerm)
            }
            SharedNode::Var { width, name } => {
                Term::var(*width, name).map_err(|_| SharedKernelError::InvalidTerm)
            }
            SharedNode::Const { width, value } => {
                Term::constant(*width, *value).map_err(|_| SharedKernelError::InvalidTerm)
            }
            SharedNode::Add { left, right, .. } => {
                let l = self.to_native_term(*left)?;
                let r = self.to_native_term(*right)?;
                Term::add(l, r).map_err(|_| SharedKernelError::InvalidTerm)
            }
            SharedNode::Sub { left, right, .. } => {
                let l = self.to_native_term(*left)?;
                let r = self.to_native_term(*right)?;
                Term::sub(l, r).map_err(|_| SharedKernelError::InvalidTerm)
            }
        }
    }

    /// Structural equality with memoisation; distinct ids are compared by
    /// structure, never by digest or id alone.
    pub fn structural_eq(&self, a: SharedTermId, b: SharedTermId) -> bool {
        let mut memo = BTreeMap::new();
        self.structural_eq_rec(a, b, &mut memo)
    }

    fn structural_eq_rec(
        &self,
        a: SharedTermId,
        b: SharedTermId,
        memo: &mut BTreeMap<(u32, u32), bool>,
    ) -> bool {
        if a == b {
            return true;
        }
        let key = (a.0, b.0);
        if let Some(found) = memo.get(&key) {
            return *found;
        }
        let result = match (self.node(a), self.node(b)) {
            (Ok(left), Ok(right)) => match (left, right) {
                (SharedNode::Bool(x), SharedNode::Bool(y)) => x == y,
                (SharedNode::Not(x), SharedNode::Not(y)) => self.structural_eq_rec(*x, *y, memo),
                (
                    SharedNode::Eq {
                        width: lw,
                        left: ll,
                        right: lr,
                    },
                    SharedNode::Eq {
                        width: rw,
                        left: rl,
                        right: rr,
                    },
                )
                | (
                    SharedNode::Add {
                        width: lw,
                        left: ll,
                        right: lr,
                    },
                    SharedNode::Add {
                        width: rw,
                        left: rl,
                        right: rr,
                    },
                )
                | (
                    SharedNode::Sub {
                        width: lw,
                        left: ll,
                        right: lr,
                    },
                    SharedNode::Sub {
                        width: rw,
                        left: rl,
                        right: rr,
                    },
                ) => {
                    lw == rw
                        && self.structural_eq_rec(*ll, *rl, memo)
                        && self.structural_eq_rec(*lr, *rr, memo)
                }
                (
                    SharedNode::Var {
                        width: lw,
                        name: ln,
                    },
                    SharedNode::Var {
                        width: rw,
                        name: rn,
                    },
                ) => lw == rw && ln == rn,
                (
                    SharedNode::Const {
                        width: lw,
                        value: lv,
                    },
                    SharedNode::Const {
                        width: rw,
                        value: rv,
                    },
                ) => lw == rw && lv == rv,
                _ => false,
            },
            _ => false,
        };
        memo.insert(key, result);
        result
    }

    pub fn arena_allocated_bytes(&self) -> u64 {
        let mut bytes =
            (self.nodes.capacity() as u64).saturating_mul(std::mem::size_of::<SharedNode>() as u64);
        for node in &self.nodes {
            if let SharedNode::Var { name, .. } = node {
                bytes = bytes.saturating_add(name.capacity() as u64);
            }
        }
        bytes
    }

    /// Model of the interning-table storage (`BTreeMap` node overhead is not
    /// exposed; this counts one key/value slot per live entry).
    pub fn table_bytes_model(&self) -> u64 {
        (self.table.len() as u64)
            .saturating_mul(std::mem::size_of::<(SharedNode, SharedTermId)>() as u64)
    }
}

// ---------------------------------------------------------------------------
// Shared kernel checker
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedReplayMode {
    Frontier,
    Retained,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedTheorem {
    pub root: SharedTermId,
    pub proposition: Term,
}

impl SharedTheorem {
    pub fn proposition(&self) -> &Term {
        &self.proposition
    }

    pub fn render(&self) -> String {
        self.proposition.render()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCheckStats {
    pub accepted: bool,
    pub error: Option<String>,
    pub steps: u64,
    pub arena_nodes: u64,
    pub arena_allocated_bytes: u64,
    pub table_entries_max: u64,
    pub table_entries: u64,
    pub table_bytes_model: u64,
    pub intern_hits: u64,
    pub intern_misses: u64,
    pub table_evictions: u64,
    pub peak_live_terms: u64,
    pub live_map_bytes_model: u64,
    pub native_retained_term_bytes_model: u64,
    pub native_map_entry_bytes_model: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCheckResult {
    pub result: Result<SharedTheorem, SharedKernelError>,
    pub stats: SharedCheckStats,
}

fn as_eq(arena: &SharedArena, id: SharedTermId) -> Option<(SharedTermId, SharedTermId)> {
    match arena.node(id).ok()? {
        SharedNode::Eq { left, right, .. } => Some((*left, *right)),
        _ => None,
    }
}

fn congruent(
    arena: &SharedArena,
    a: SharedTermId,
    b: SharedTermId,
    left: SharedTermId,
    right: SharedTermId,
) -> bool {
    match (arena.node(left), arena.node(right)) {
        (
            Ok(SharedNode::Add {
                width: lw,
                left: ll,
                right: lr,
            }),
            Ok(SharedNode::Add {
                width: rw,
                left: rl,
                right: rr,
            }),
        )
        | (
            Ok(SharedNode::Sub {
                width: lw,
                left: ll,
                right: lr,
            }),
            Ok(SharedNode::Sub {
                width: rw,
                left: rl,
                right: rr,
            }),
        ) => {
            lw == rw
                && ((arena.structural_eq(*ll, a)
                    && arena.structural_eq(*rl, b)
                    && arena.structural_eq(*lr, *rr))
                    || (arena.structural_eq(*lr, a)
                        && arena.structural_eq(*rr, b)
                        && arena.structural_eq(*ll, *rl)))
        }
        _ => false,
    }
}

fn native_error_category(error: &NativeError) -> &'static str {
    match error {
        NativeError::DanglingRef(_) => "dangling-ref",
        NativeError::RuleMismatch(_) => "rule-mismatch",
        NativeError::MissingBlob(_) => "missing-blob",
        NativeError::BlobKindMismatch { .. } => "blob-kind-mismatch",
        NativeError::CnfMismatch => "cnf-mismatch",
        NativeError::BadDimacs(_) => "bad-dimacs",
        NativeError::Lrat(_) => "lrat",
        NativeError::MissingTheorem(_) => "missing-theorem",
        _ => "other",
    }
}

fn apply_rule(
    arena: &mut SharedArena,
    cert: &Certificate,
    step: &Step,
    proved: &BTreeMap<u32, SharedTermId>,
) -> Result<SharedTermId, SharedKernelError> {
    match step.rule() {
        Rule::Refl => arena.intern_native_term(step.conclusion()),
        Rule::Sym => {
            let premise = *proved
                .get(&step.premises()[0])
                .ok_or(SharedKernelError::DanglingRef(step.premises()[0]))?;
            let (a, b) = as_eq(arena, premise)
                .ok_or(SharedKernelError::RuleMismatch("sym premise not equality"))?;
            let conclusion = arena.intern_native_term(step.conclusion())?;
            let (x, y) = as_eq(arena, conclusion).ok_or(SharedKernelError::RuleMismatch(
                "sym conclusion not equality",
            ))?;
            if arena.structural_eq(x, b) && arena.structural_eq(y, a) {
                Ok(conclusion)
            } else {
                Err(SharedKernelError::RuleMismatch("sym sides not exchanged"))
            }
        }
        Rule::Trans => {
            let first = *proved
                .get(&step.premises()[0])
                .ok_or(SharedKernelError::DanglingRef(step.premises()[0]))?;
            let second = *proved
                .get(&step.premises()[1])
                .ok_or(SharedKernelError::DanglingRef(step.premises()[1]))?;
            let (a, b) = as_eq(arena, first).ok_or(SharedKernelError::RuleMismatch(
                "trans first premise not equality",
            ))?;
            let (c, d) = as_eq(arena, second).ok_or(SharedKernelError::RuleMismatch(
                "trans second premise not equality",
            ))?;
            if !arena.structural_eq(b, c) {
                return Err(SharedKernelError::RuleMismatch("trans middle terms differ"));
            }
            let conclusion = arena.intern_native_term(step.conclusion())?;
            let (x, y) = as_eq(arena, conclusion).ok_or(SharedKernelError::RuleMismatch(
                "trans conclusion not equality",
            ))?;
            if arena.structural_eq(x, a) && arena.structural_eq(y, d) {
                Ok(conclusion)
            } else {
                Err(SharedKernelError::RuleMismatch(
                    "trans conclusion not outer pair",
                ))
            }
        }
        Rule::Congr => {
            let premise = *proved
                .get(&step.premises()[0])
                .ok_or(SharedKernelError::DanglingRef(step.premises()[0]))?;
            let (a, b) = as_eq(arena, premise).ok_or(SharedKernelError::RuleMismatch(
                "congr premise not equality",
            ))?;
            let conclusion = arena.intern_native_term(step.conclusion())?;
            let (left, right) = as_eq(arena, conclusion).ok_or(SharedKernelError::RuleMismatch(
                "congr conclusion not equality",
            ))?;
            if congruent(arena, a, b, left, right) {
                Ok(conclusion)
            } else {
                Err(SharedKernelError::RuleMismatch(
                    "congr does not replace one operand",
                ))
            }
        }
        Rule::Bitblast { cnf, lrat } => {
            let cnf_blob = cert.blob(*cnf, BlobKind::Cnf).map_err(|error| {
                match native_error_category(&error) {
                    "missing-blob" => SharedKernelError::MissingBlob,
                    "blob-kind-mismatch" => SharedKernelError::BlobKindMismatch,
                    _ => SharedKernelError::MissingBlob,
                }
            })?;
            let lrat_blob = cert.blob(*lrat, BlobKind::Lrat).map_err(|error| {
                match native_error_category(&error) {
                    "blob-kind-mismatch" => SharedKernelError::BlobKindMismatch,
                    _ => SharedKernelError::MissingBlob,
                }
            })?;
            let attached =
                Cnf::parse_dimacs(cnf_blob.bytes()).map_err(|_| SharedKernelError::BadDimacs)?;
            let expected = bitblast(step.conclusion()).map_err(|error| {
                if native_error_category(&error) == "bad-dimacs" {
                    SharedKernelError::BadDimacs
                } else {
                    SharedKernelError::InvalidTerm
                }
            })?;
            if attached != expected {
                return Err(SharedKernelError::CnfMismatch);
            }
            let text =
                std::str::from_utf8(lrat_blob.bytes()).map_err(|_| SharedKernelError::Lrat)?;
            check_lrat(&expected, text).map_err(|_| SharedKernelError::Lrat)?;
            arena.intern_native_term(step.conclusion())
        }
    }
}

/// Check a certificate over the shared arena in the requested retention mode.
/// This is diagnostic only and never constructs a `crate::native::Theorem`.
pub fn check_shared_measured(cert: &Certificate, mode: SharedReplayMode) -> SharedCheckResult {
    let mut arena = match SharedArena::new(4096) {
        Ok(arena) => arena,
        Err(_) => {
            return SharedCheckResult {
                result: Err(SharedKernelError::TableFull),
                stats: empty_stats(false, Some(SharedKernelError::TableFull.category())),
            }
        }
    };
    check_shared_with_arena(cert, mode, &mut arena)
}

/// Run the shared prototype kernel against an explicit arena so bounded
/// interning can be measured.
pub fn check_shared_with_arena(
    cert: &Certificate,
    mode: SharedReplayMode,
    arena: &mut SharedArena,
) -> SharedCheckResult {
    let steps = cert.steps();
    let ordered = match super::replay::certificate_steps_topological(cert) {
        Ok(order) => order,
        Err(error) => {
            return SharedCheckResult {
                result: Err(SharedKernelError::DanglingRef(0)),
                stats: empty_stats(false, Some(error.code)),
            }
        }
    };
    let theorem_id = cert.theorem_id();
    let mut remaining: BTreeMap<u32, usize> = BTreeMap::new();
    for step in steps {
        for &premise in step.premises() {
            *remaining.entry(premise).or_insert(0) += 1;
        }
    }
    let mut live: BTreeMap<u32, SharedTermId> = BTreeMap::new();
    let mut root: Option<SharedTermId> = None;
    let mut peak_live_terms = 0u64;
    let mut peak_live_map_bytes = 0u64;
    let mut native_retained_term_bytes = 0u64;
    for step in steps {
        native_retained_term_bytes = native_retained_term_bytes
            .saturating_add(super::replay::owned_term_bytes(step.conclusion()));
    }
    let native_map_entry_bytes =
        (steps.len() as u64).saturating_mul(std::mem::size_of::<(u32, Term)>() as u64);

    let mut processed = 0u64;
    let mut failure: Option<SharedKernelError> = None;
    for step in ordered {
        processed += 1;
        let id = step.id();
        let term = match apply_rule(arena, cert, step, &live) {
            Ok(term) => term,
            Err(error) => {
                failure = Some(error);
                break;
            }
        };
        if let Some(&premise) = step.premises().iter().find(|p| **p >= id) {
            failure = Some(SharedKernelError::DanglingRef(premise));
            break;
        }
        if id == theorem_id {
            root = Some(term);
        }
        match mode {
            SharedReplayMode::Retained => {
                live.insert(id, term);
            }
            SharedReplayMode::Frontier => {
                for &premise in step.premises() {
                    if let Some(count) = remaining.get_mut(&premise) {
                        if *count > 0 {
                            *count -= 1;
                        }
                        if *count == 0 {
                            live.remove(&premise);
                        }
                    }
                }
                let consumers = remaining.get(&id).copied().unwrap_or(0);
                if consumers > 0 {
                    live.insert(id, term);
                }
            }
        }
        let live_terms = live.len() as u64;
        let live_bytes =
            live_terms.saturating_mul(std::mem::size_of::<(u32, SharedTermId)>() as u64);
        peak_live_terms = peak_live_terms.max(live_terms);
        peak_live_map_bytes = peak_live_map_bytes.max(live_bytes);
    }

    let outcome: Result<SharedTheorem, SharedKernelError> = if let Some(error) = failure {
        Err(error)
    } else if let Some(root_id) = root {
        match arena.to_native_term(root_id) {
            Ok(proposition) => Ok(SharedTheorem {
                root: root_id,
                proposition,
            }),
            Err(error) => Err(error),
        }
    } else {
        Err(SharedKernelError::MissingTheorem(theorem_id))
    };

    let accepted = outcome.is_ok();
    let error = outcome
        .as_ref()
        .err()
        .map(|error| error.category().to_string());
    let stats = SharedCheckStats {
        accepted,
        error,
        steps: processed,
        arena_nodes: arena.len() as u64,
        arena_allocated_bytes: arena.arena_allocated_bytes(),
        table_entries_max: arena.max_table_entries as u64,
        table_entries: arena.table.len() as u64,
        table_bytes_model: arena.table_bytes_model(),
        intern_hits: arena.intern_hits,
        intern_misses: arena.intern_misses,
        table_evictions: arena.table_evictions,
        peak_live_terms,
        live_map_bytes_model: peak_live_map_bytes,
        native_retained_term_bytes_model: native_retained_term_bytes,
        native_map_entry_bytes_model: native_map_entry_bytes,
    };
    SharedCheckResult {
        result: outcome,
        stats,
    }
}

fn empty_stats(accepted: bool, error: Option<&str>) -> SharedCheckStats {
    SharedCheckStats {
        accepted,
        error: error.map(str::to_string),
        steps: 0,
        arena_nodes: 0,
        arena_allocated_bytes: 0,
        table_entries_max: 0,
        table_entries: 0,
        table_bytes_model: 0,
        intern_hits: 0,
        intern_misses: 0,
        table_evictions: 0,
        peak_live_terms: 0,
        live_map_bytes_model: 0,
        native_retained_term_bytes_model: 0,
        native_map_entry_bytes_model: 0,
    }
}

/// The prototype kernel entry point (not authoritative).
pub fn check_shared(cert: &Certificate) -> Result<SharedTheorem, SharedKernelError> {
    check_shared_measured(cert, SharedReplayMode::Frontier).result
}

// ---------------------------------------------------------------------------
// Corpus fixtures
// ---------------------------------------------------------------------------

pub struct KernelCorpusCase {
    pub name: &'static str,
    pub certificate: Certificate,
    pub expected_accept: bool,
}

fn var(width: u32, name: &str) -> Term {
    Term::var(width, name).expect("valid test variable")
}

fn eq_of(left: Term, right: Term) -> Term {
    Term::eq(left, right).expect("well-sorted test equality")
}

fn parse_fixture() -> Certificate {
    Certificate::parse(ADD_COMM_FIXTURE).expect("committed native fixture parses")
}

/// Corpus covering all five rules and the refusal cases that are structurally
/// representable as a `Certificate`.
pub fn corpus_cases() -> Vec<KernelCorpusCase> {
    let x = var(8, "x");
    let y = var(8, "y");
    let xx = eq_of(x.clone(), x.clone());
    let xy = eq_of(x.clone(), y.clone());

    let valid_four = Certificate::new(
        3,
        vec![
            Step::refl(0, xx.clone()),
            Step::sym(1, 0, xx.clone()),
            Step::trans(2, 0, 1, xx.clone()),
            Step::congr(
                3,
                0,
                eq_of(
                    Term::add(x.clone(), y.clone()).unwrap(),
                    Term::add(x.clone(), y.clone()).unwrap(),
                ),
            ),
        ],
        Vec::new(),
    )
    .expect("valid four-rule certificate");

    let invalid_sym = Certificate::new(
        1,
        vec![
            Step::refl(0, eq_of(y.clone(), y.clone())),
            Step::sym(1, 0, xx.clone()),
        ],
        Vec::new(),
    )
    .expect("structurally valid sym mismatch");

    let invalid_trans = Certificate::new(
        2,
        vec![
            Step::refl(0, eq_of(y.clone(), y.clone())),
            Step::refl(1, xx.clone()),
            Step::trans(2, 0, 1, eq_of(y.clone(), y.clone())),
        ],
        Vec::new(),
    )
    .expect("structurally valid trans mismatch");

    let invalid_congr = Certificate::new(
        1,
        vec![
            Step::refl(0, eq_of(y.clone(), y.clone())),
            Step::congr(
                1,
                0,
                eq_of(
                    Term::add(x.clone(), y.clone()).unwrap(),
                    Term::add(x.clone(), x.clone()).unwrap(),
                ),
            ),
        ],
        Vec::new(),
    )
    .expect("structurally valid congr mismatch");

    let forward_ref = Certificate::new(
        1,
        vec![Step::sym(0, 1, xx.clone()), Step::refl(1, xx.clone())],
        Vec::new(),
    )
    .expect("structurally valid forward reference");

    let malformed_lrat = {
        let original = parse_fixture();
        let mut steps = original.steps().to_vec();
        let mut blobs = original.blobs().to_vec();
        let mut new_cnf = None;
        let mut new_lrat = None;
        for step in &mut steps {
            if let Rule::Bitblast { cnf, lrat } = step.rule().clone() {
                let bad_lrat = Blob::new(BlobKind::Lrat, b"1 0 0\n".to_vec());
                let replacement =
                    Step::bitblast(step.id(), cnf, bad_lrat.digest(), step.conclusion().clone());
                new_cnf = Some(cnf);
                new_lrat = Some((lrat, bad_lrat));
                *step = replacement;
                break;
            }
        }
        let (old_lrat, bad_lrat) = new_lrat.expect("fixture has a bitblast step");
        let _ = new_cnf;
        blobs.retain(|blob| blob.digest() != old_lrat);
        blobs.push(bad_lrat);
        Certificate::new(original.theorem_id(), steps, blobs)
            .expect("structurally valid malformed-LRAT certificate")
    };

    vec![
        KernelCorpusCase {
            name: "valid_refl_sym_trans_congr",
            certificate: valid_four,
            expected_accept: true,
        },
        KernelCorpusCase {
            name: "valid_add_comm_bitblast",
            certificate: parse_fixture(),
            expected_accept: true,
        },
        KernelCorpusCase {
            name: "invalid_sym",
            certificate: invalid_sym,
            expected_accept: false,
        },
        KernelCorpusCase {
            name: "invalid_trans",
            certificate: invalid_trans,
            expected_accept: false,
        },
        KernelCorpusCase {
            name: "invalid_congr",
            certificate: invalid_congr,
            expected_accept: false,
        },
        KernelCorpusCase {
            name: "forward_premise_order",
            certificate: forward_ref,
            expected_accept: false,
        },
        KernelCorpusCase {
            name: "malformed_lrat",
            certificate: malformed_lrat,
            expected_accept: false,
        },
    ]
}

/// Structural refusal case: dangling step reference is rejected by
/// `Certificate::new` before any checker runs.
pub fn dangling_reference_certificate() -> Result<Certificate, NativeError> {
    let x = var(8, "x");
    let y = var(8, "y");
    let yx = eq_of(y, x);
    Certificate::new(0, vec![Step::sym(0, 7, yx)], Vec::new())
}

/// A valid certificate whose steps all carry the same large conclusion tree
/// (`t = t`), so a retained theorem map clones the tree once per step while the
/// shared arena stores each distinct node once.
pub fn build_sharing_stress_certificate(steps: u32) -> MemResult<Certificate> {
    if steps == 0 {
        return err(
            "empty-certificate",
            "stress certificate needs at least one step",
        );
    }
    let x = Term::var(8, "x").map_err(|e| MemError::new("term", e.to_string()))?;
    let one = Term::constant(8, 1).map_err(|e| MemError::new("term", e.to_string()))?;
    let mut term = x;
    for _ in 0..12 {
        term = Term::add(term, one.clone()).map_err(|e| MemError::new("term", e.to_string()))?;
    }
    let conclusion =
        Term::eq(term.clone(), term).map_err(|e| MemError::new("term", e.to_string()))?;
    let mut step_list = Vec::with_capacity(steps as usize);
    step_list.push(Step::refl(0, conclusion.clone()));
    for id in 1..steps {
        step_list.push(Step::trans(id, id - 1, 0, conclusion.clone()));
    }
    Certificate::new(steps - 1, step_list, Vec::new())
        .map_err(|e| MemError::new("certificate", e.to_string()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernelAgreementRow {
    pub name: &'static str,
    pub expected_accept: bool,
    pub native_accepted: bool,
    pub native_category: Option<String>,
    pub shared_accepted: bool,
    pub shared_category: Option<String>,
    pub agreement: bool,
    pub proposition_matches: bool,
    pub stats: SharedCheckStats,
}

pub fn run_corpus_agreement() -> Vec<KernelAgreementRow> {
    let mut rows = Vec::new();
    for case in corpus_cases() {
        let native_result = native_check(&case.certificate);
        let shared = check_shared_measured(&case.certificate, SharedReplayMode::Frontier);
        let (native_accepted, native_category, native_proposition) = match &native_result {
            Ok(theorem) => (true, None, Some(theorem.proposition().clone())),
            Err(error) => (false, Some(native_error_category(error).to_string()), None),
        };
        let (shared_accepted, shared_category) = match &shared.result {
            Ok(_theorem) => (true, None),
            Err(error) => (false, Some(error.category().to_string())),
        };
        let agreement = native_accepted == shared_accepted
            && native_accepted == case.expected_accept
            && (native_accepted || native_category == shared_category);
        let proposition_matches = match (&shared.result, &native_proposition) {
            (Ok(shared_theorem), Some(native_prop)) => shared_theorem.proposition == *native_prop,
            (Err(_), None) => true,
            _ => false,
        };
        rows.push(KernelAgreementRow {
            name: case.name,
            expected_accept: case.expected_accept,
            native_accepted,
            native_category,
            shared_accepted,
            shared_category,
            agreement,
            proposition_matches,
            stats: shared.stats,
        });
    }
    rows
}

// ---------------------------------------------------------------------------
// Report section
// ---------------------------------------------------------------------------

fn jstr(value: &str) -> Json {
    Json::Str(value.to_string())
}

fn jbool(value: bool) -> Json {
    Json::Bool(value)
}

fn ju(value: u64) -> Json {
    Json::UInt(value)
}

fn obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::object(pairs)
}

pub fn report_section() -> MemResult<Json> {
    let rows = run_corpus_agreement();
    let all_agree = rows
        .iter()
        .all(|row| row.agreement && row.proposition_matches);
    let corpus_rows: Vec<Json> = rows
        .iter()
        .map(|row| {
            obj(vec![
                ("name", jstr(row.name)),
                ("expected_accept", jbool(row.expected_accept)),
                ("native_accepted", jbool(row.native_accepted)),
                (
                    "native_category",
                    match &row.native_category {
                        Some(text) => jstr(text),
                        None => Json::Null,
                    },
                ),
                ("shared_accepted", jbool(row.shared_accepted)),
                (
                    "shared_category",
                    match &row.shared_category {
                        Some(text) => jstr(text),
                        None => Json::Null,
                    },
                ),
                ("agreement", jbool(row.agreement)),
                ("proposition_matches", jbool(row.proposition_matches)),
                ("steps", ju(row.stats.steps)),
                ("arena_nodes", ju(row.stats.arena_nodes)),
                ("arena_allocated_bytes", ju(row.stats.arena_allocated_bytes)),
                ("table_entries", ju(row.stats.table_entries)),
                ("table_bytes_model", ju(row.stats.table_bytes_model)),
                ("intern_hits", ju(row.stats.intern_hits)),
                ("intern_misses", ju(row.stats.intern_misses)),
                ("table_evictions", ju(row.stats.table_evictions)),
                ("peak_live_terms", ju(row.stats.peak_live_terms)),
                ("live_map_bytes_model", ju(row.stats.live_map_bytes_model)),
                (
                    "native_retained_term_bytes_model",
                    ju(row.stats.native_retained_term_bytes_model),
                ),
                (
                    "native_map_entry_bytes_model",
                    ju(row.stats.native_map_entry_bytes_model),
                ),
            ])
        })
        .collect();

    let structural_refusal = dangling_reference_certificate();
    let structural_refusal_category = match &structural_refusal {
        Err(NativeError::DanglingRef(_)) => Some("dangling-ref"),
        Err(_) => Some("other"),
        Ok(_) => None,
    };

    let stress_certificate = build_sharing_stress_certificate(64)?;
    let stress_native = native_check(&stress_certificate);
    let stress_shared = check_shared_measured(&stress_certificate, SharedReplayMode::Frontier);
    let stress_agree = stress_native.is_ok() && stress_shared.result.is_ok();
    let shared_bytes =
        stress_shared.stats.arena_allocated_bytes + stress_shared.stats.table_bytes_model;
    let native_bytes = stress_shared.stats.native_retained_term_bytes_model
        + stress_shared.stats.native_map_entry_bytes_model;
    let sharing_ratio_ppm = if shared_bytes == 0 {
        0
    } else {
        native_bytes.saturating_mul(1_000_000) / shared_bytes
    };

    // Bounded interning: the same valid stress certificate with a tiny table.
    let mut bounded_arena = SharedArena::new(8)?;
    let bounded = check_shared_with_arena(
        &stress_certificate,
        SharedReplayMode::Frontier,
        &mut bounded_arena,
    );
    let bounded_still_accepts = bounded.result.is_ok();

    Ok(obj(vec![
        (
            "authoritative_path",
            jstr(
                "NOT on the verdict path: src/native/check.rs and src/native/cert.rs were not modified; no admission or verdict code calls this module; no new axiom, rule or trusted-base entry was added.",
            ),
        ),
        (
            "corpus",
            Json::Arr(corpus_rows),
        ),
        (
            "corpus_summary",
            obj(vec![
                ("cases", ju(rows.len() as u64)),
                ("all_agree", jbool(all_agree)),
                (
                    "accepted_cases",
                    ju(rows.iter().filter(|row| row.native_accepted).count() as u64),
                ),
                (
                    "refused_cases",
                    ju(rows.iter().filter(|row| !row.native_accepted).count() as u64),
                ),
            ]),
        ),
        (
            "structural_refusals",
            obj(vec![
                ("dangling_reference_certificate_new_refused", jbool(structural_refusal.is_err())),
                (
                    "dangling_reference_category",
                    match structural_refusal_category {
                        Some(text) => jstr(text),
                        None => Json::Null,
                    },
                ),
            ]),
        ),
        (
            "sharing_stress",
            obj(vec![
                ("steps", ju(stress_certificate.steps().len() as u64)),
                (
                    "native_model_retained_bytes",
                    ju(native_bytes),
                ),
                ("shared_arena_bytes_with_table", ju(shared_bytes)),
                ("shared_arena_nodes", ju(stress_shared.stats.arena_nodes)),
                ("table_entries", ju(stress_shared.stats.table_entries)),
                ("intern_hits", ju(stress_shared.stats.intern_hits)),
                ("intern_misses", ju(stress_shared.stats.intern_misses)),
                ("peak_live_terms", ju(stress_shared.stats.peak_live_terms)),
                ("sharing_ratio_ppm", ju(sharing_ratio_ppm)),
                ("native_and_shared_accept", jbool(stress_agree)),
            ]),
        ),
        (
            "bounded_interning",
            obj(vec![
                ("max_table_entries", ju(8)),
                ("evictions", ju(bounded.stats.table_evictions)),
                ("arena_nodes", ju(bounded.stats.arena_nodes)),
                ("accepted_after_eviction", jbool(bounded_still_accepts)),
                (
                    "note",
                    jstr("Eviction never invalidates existing SharedTermIds; structural equality compares distinct ids recursively."),
                ),
            ]),
        ),
        (
            "soundness_and_trusted_base",
            jstr(
                "The shared kernel checks the same five rules over an independently implemented hash-consed term arena. refl/sym/trans/congr are implemented in this module; bitblast delegates to the existing crate::native::bitblast, Cnf::parse_dimacs and crate::native::check_lrat primitives, so it is not a fully independent second implementation of bit-blasting or LRAT. It returns its own SharedTheorem, which cannot be converted to crate::native::Theorem and is not consulted for admission or verdicts. No decision record is proposed because no admission/trusted-base change is made. Agreement is measured only on the finite corpus; this is a prototype, not a proof of equivalence.",
            ),
        ),
        (
            "honest_limits",
            jstr("Rust-native prototype only; no HOL Light execution, no stock-kernel agreement test, no admission integration. Byte models exclude allocator metadata and BTreeMap node overhead."),
        ),
    ]))
}
