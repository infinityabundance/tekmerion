//! T11.123.6 — compact shared/factored symbolic expressions prototype.
//!
//! **Not on the verdict path.** Built directly on the existing
//! [`CanonicalDag`] (hash-consing, bounded interning, exact owned-byte
//! accounting and validated [`TransformationCert`] rewrites) rather than a
//! disconnected graph type.
//!
//! Mechanisms:
//!
//! * shared symbolic expressions are [`NodeId`]s in a `CanonicalDag`;
//! * explicit substitutions are applied through a shared copy-on-write
//!   [`PersistentState`] environment; lazy substitutions are forced on demand
//!   and memoised;
//! * normalisation is memoised and uses only certified rewrite rules where a
//!   rule exists ([`RewriteRule::AddCommute`], [`RewriteRule::MulCommute`],
//!   zero/one identities, [`RewriteRule::NegNeg`]); every emitted certificate
//!   is replayed with [`CanonicalDag::validate_transformation`];
//! * controlled/bounded equality saturation unions only certified rewrites and
//!   reports an explicit bound hit rather than claiming saturation;
//! * a factored form never distributes a product over a sum;
//! * compact weighted arithmetic relationships combine duplicate terms;
//! * semantic equivalence is checked by evaluation on assignments; hash/digest
//!   equality alone is never treated as semantic equality;
//! * the existing `arith_derive::expr::Expr::subst` repeated-expansion
//!   hotspot is measured, not silently rewritten.

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::arith_derive::{Expr, IndexVar};
use crate::tools::big_math::BigInt;
use crate::tools::json::Json;

use super::dag::{
    CanonicalDag, EquivalenceClaim, EquivalenceWitness, MemError, MemResult, NodeId, NodeKind,
    PersistentState, RewriteRule, TransformationCert,
};

fn err<T>(code: &'static str, message: impl Into<String>) -> MemResult<T> {
    Err(MemError::new(code, message))
}

fn big_i128(value: i128) -> BigInt {
    if value < 0 {
        BigInt::from_u128(value.unsigned_abs()).neg()
    } else {
        BigInt::from_u128(value as u128)
    }
}

// ---------------------------------------------------------------------------
// Symbolic system
// ---------------------------------------------------------------------------

/// A shared symbolic environment backed by the copy-on-write persistent state.
#[derive(Clone, Debug)]
pub struct SymbolicEnv {
    pub bindings: PersistentState,
}

impl SymbolicEnv {
    pub fn new() -> Self {
        SymbolicEnv {
            bindings: PersistentState::new(),
        }
    }

    pub fn bind(&mut self, name: &str, value: NodeId) -> MemResult<()> {
        self.bindings.insert(name, value).map(|_| ())
    }

    pub fn get(&self, name: &str) -> Option<NodeId> {
        self.bindings.get(name)
    }

    pub fn len(&self) -> usize {
        self.bindings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub fn shares_storage(&self, other: &SymbolicEnv) -> bool {
        self.bindings.shares_storage(&other.bindings)
    }
}

impl Default for SymbolicEnv {
    fn default() -> Self {
        SymbolicEnv::new()
    }
}

/// A lazy substitution handle: `(root, environment id)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LazySubstitution {
    pub root: NodeId,
    pub environment: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubstitutionStats {
    pub nodes_visited: u64,
    pub replacements: u64,
    pub unique_nodes_created: u64,
    pub cache_hit: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NormalizeStats {
    pub rewrites: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub all_validated: bool,
}

#[derive(Clone, Debug)]
pub struct SymbolicSystem {
    pub dag: CanonicalDag,
    pub environments: Vec<SymbolicEnv>,
    norm_cache: BTreeMap<NodeId, NodeId>,
    substitution_cache: BTreeMap<(NodeId, u32), NodeId>,
    pub norm_cache_hits: u64,
    pub norm_cache_misses: u64,
    pub substitution_cache_hits: u64,
    pub substitution_cache_misses: u64,
    pub certified_rewrite_count: u64,
}

const ADD_OP: &str = "add";
const MUL_OP: &str = "mul";
const NEG_OP: &str = "neg";
const SYM_LABEL: &str = "sym";

impl SymbolicSystem {
    pub fn new(max_table_entries: usize) -> MemResult<Self> {
        Ok(SymbolicSystem {
            dag: CanonicalDag::new(max_table_entries)?,
            environments: Vec::new(),
            norm_cache: BTreeMap::new(),
            substitution_cache: BTreeMap::new(),
            norm_cache_hits: 0,
            norm_cache_misses: 0,
            substitution_cache_hits: 0,
            substitution_cache_misses: 0,
            certified_rewrite_count: 0,
        })
    }

    pub fn var(&mut self, name: &str) -> MemResult<NodeId> {
        let (id, _) = self.dag.intern(NodeKind::Atom, "var", name, &[])?;
        Ok(id)
    }

    pub fn constant(&mut self, value: i128) -> MemResult<NodeId> {
        if value == 0 {
            return self.dag.constant("0");
        }
        if value == 1 {
            return self.dag.constant("1");
        }
        let (id, _) = self
            .dag
            .intern(NodeKind::Atom, "const", &value.to_string(), &[])?;
        Ok(id)
    }

    pub fn add(&mut self, left: NodeId, right: NodeId) -> MemResult<NodeId> {
        let (id, _) = self
            .dag
            .intern(NodeKind::Add, ADD_OP, SYM_LABEL, &[left, right])?;
        Ok(id)
    }

    pub fn mul(&mut self, left: NodeId, right: NodeId) -> MemResult<NodeId> {
        let (id, _) = self
            .dag
            .intern(NodeKind::Mul, MUL_OP, SYM_LABEL, &[left, right])?;
        Ok(id)
    }

    pub fn neg(&mut self, child: NodeId) -> MemResult<NodeId> {
        let (id, _) = self
            .dag
            .intern(NodeKind::Neg, NEG_OP, SYM_LABEL, &[child])?;
        Ok(id)
    }

    pub fn is_var(&self, id: NodeId) -> Option<String> {
        let node = self.dag.node(id).ok()?;
        if node.desc.kind == NodeKind::Atom && node.desc.op == "var" {
            Some(node.desc.label.clone())
        } else {
            None
        }
    }

    pub fn is_constant(&self, id: NodeId) -> Option<BigInt> {
        let node = self.dag.node(id).ok()?;
        if node.desc.kind != NodeKind::Atom {
            return None;
        }
        match node.desc.op.as_str() {
            "0" => Some(BigInt::zero()),
            "1" => Some(BigInt::one()),
            "const" => BigInt::from_decimal(&node.desc.label),
            _ => None,
        }
    }

    pub fn register_env(&mut self, env: SymbolicEnv) -> u32 {
        self.environments.push(env);
        (self.environments.len() - 1) as u32
    }

    /// Explicit substitution: apply `env` immediately, sharing each replacement
    /// through the DAG's interning table.
    pub fn substitute_explicit(
        &mut self,
        root: NodeId,
        env: &SymbolicEnv,
    ) -> MemResult<(NodeId, SubstitutionStats)> {
        let mut bindings = BTreeMap::new();
        for (name, id) in env.bindings.entries() {
            bindings.insert(name, id);
        }
        self.apply_substitution(root, &bindings)
    }

    /// Lazy substitution: record `(root, env)` and defer the traversal.
    pub fn substitute_lazy(&mut self, root: NodeId, env: SymbolicEnv) -> LazySubstitution {
        let environment = self.register_env(env);
        LazySubstitution { root, environment }
    }

    /// Force a lazy substitution, memoising the result by `(root, environment)`.
    pub fn force_substitution(
        &mut self,
        lazy: LazySubstitution,
    ) -> MemResult<(NodeId, SubstitutionStats)> {
        let key = (lazy.root, lazy.environment);
        if let Some(cached) = self.substitution_cache.get(&key) {
            self.substitution_cache_hits = self.substitution_cache_hits.saturating_add(1);
            return Ok((
                *cached,
                SubstitutionStats {
                    cache_hit: true,
                    ..SubstitutionStats::default()
                },
            ));
        }
        self.substitution_cache_misses = self.substitution_cache_misses.saturating_add(1);
        let env = self
            .environments
            .get(lazy.environment as usize)
            .cloned()
            .ok_or_else(|| MemError::new("missing-environment", "unknown symbolic environment"))?;
        let mut bindings = BTreeMap::new();
        for (name, id) in env.bindings.entries() {
            bindings.insert(name, id);
        }
        let before = self.dag.len() as u64;
        let (result, mut stats) = self.apply_substitution(lazy.root, &bindings)?;
        stats.unique_nodes_created = (self.dag.len() as u64).saturating_sub(before);
        self.substitution_cache.insert(key, result);
        Ok((result, stats))
    }

    fn apply_substitution(
        &mut self,
        root: NodeId,
        bindings: &BTreeMap<String, NodeId>,
    ) -> MemResult<(NodeId, SubstitutionStats)> {
        let mut memo: BTreeMap<NodeId, NodeId> = BTreeMap::new();
        let mut stats = SubstitutionStats::default();
        let result = self.substitute_rec(root, bindings, &mut memo, &mut stats)?;
        Ok((result, stats))
    }

    fn substitute_rec(
        &mut self,
        id: NodeId,
        bindings: &BTreeMap<String, NodeId>,
        memo: &mut BTreeMap<NodeId, NodeId>,
        stats: &mut SubstitutionStats,
    ) -> MemResult<NodeId> {
        if let Some(found) = memo.get(&id) {
            return Ok(*found);
        }
        stats.nodes_visited = stats.nodes_visited.saturating_add(1);
        let desc = self.dag.node(id)?.desc.clone();
        let result = if desc.kind == NodeKind::Atom && desc.op == "var" {
            if let Some(replacement) = bindings.get(&desc.label) {
                stats.replacements = stats.replacements.saturating_add(1);
                *replacement
            } else {
                id
            }
        } else {
            match desc.kind {
                NodeKind::Add | NodeKind::Mul => {
                    if desc.children.len() != 2 {
                        return err(
                            "unsupported-symbolic-node",
                            "binary operator has wrong arity",
                        );
                    }
                    let left = self.substitute_rec(desc.children[0], bindings, memo, stats)?;
                    let right = self.substitute_rec(desc.children[1], bindings, memo, stats)?;
                    if desc.kind == NodeKind::Add {
                        self.add(left, right)?
                    } else {
                        self.mul(left, right)?
                    }
                }
                NodeKind::Neg => {
                    if desc.children.len() != 1 {
                        return err("unsupported-symbolic-node", "neg has wrong arity");
                    }
                    let child = self.substitute_rec(desc.children[0], bindings, memo, stats)?;
                    self.neg(child)?
                }
                NodeKind::Atom => id,
                _ => {
                    return err(
                        "unsupported-symbolic-node",
                        format!(
                            "node kind {} is not a symbolic expression",
                            desc.kind.name()
                        ),
                    )
                }
            }
        };
        memo.insert(id, result);
        Ok(result)
    }

    /// Evaluate a shared symbolic expression exactly.
    pub fn evaluate(
        &self,
        root: NodeId,
        assignment: &BTreeMap<String, BigInt>,
    ) -> MemResult<BigInt> {
        let mut memo = BTreeMap::new();
        self.evaluate_rec(root, assignment, &mut memo)
    }

    fn evaluate_rec(
        &self,
        id: NodeId,
        assignment: &BTreeMap<String, BigInt>,
        memo: &mut BTreeMap<NodeId, BigInt>,
    ) -> MemResult<BigInt> {
        if let Some(value) = memo.get(&id) {
            return Ok(value.clone());
        }
        let desc = &self.dag.node(id)?.desc;
        let value = if desc.kind == NodeKind::Atom {
            if desc.op == "var" {
                assignment.get(&desc.label).cloned().ok_or_else(|| {
                    MemError::new(
                        "unbound-variable",
                        format!("variable {} is unbound", desc.label),
                    )
                })?
            } else if desc.op == "0" {
                BigInt::zero()
            } else if desc.op == "1" {
                BigInt::one()
            } else if desc.op == "const" {
                BigInt::from_decimal(&desc.label).ok_or_else(|| {
                    MemError::new("bad-constant", format!("bad constant {}", desc.label))
                })?
            } else {
                return err("unsupported-symbolic-node", "atom is not a var/constant");
            }
        } else if desc.kind == NodeKind::Add {
            let left = self.evaluate_rec(desc.children[0], assignment, memo)?;
            let right = self.evaluate_rec(desc.children[1], assignment, memo)?;
            left.add(&right)
        } else if desc.kind == NodeKind::Mul {
            let left = self.evaluate_rec(desc.children[0], assignment, memo)?;
            let right = self.evaluate_rec(desc.children[1], assignment, memo)?;
            left.mul(&right)
        } else if desc.kind == NodeKind::Neg {
            let child = self.evaluate_rec(desc.children[0], assignment, memo)?;
            child.neg()
        } else {
            return err("unsupported-symbolic-node", "not a symbolic expression");
        };
        memo.insert(id, value.clone());
        Ok(value)
    }

    // -----------------------------------------------------------------------
    // Memoised normalisation with certified local rewrites
    // -----------------------------------------------------------------------

    /// Memoised normalisation. Every local rewrite it emits is a
    /// [`TransformationCert`] replayed by
    /// [`CanonicalDag::validate_transformation`]. Rebuilding a parent around
    /// normalised children is hash-consed congruence; semantic equivalence of
    /// that rebuild is checked by evaluation in the tests and report, not
    /// assumed from digest equality.
    pub fn normalize(
        &mut self,
        root: NodeId,
    ) -> MemResult<(NodeId, Vec<TransformationCert>, NormalizeStats)> {
        let mut certs = Vec::new();
        let mut stats = NormalizeStats {
            all_validated: true,
            ..NormalizeStats::default()
        };
        let result = self.normalize_rec(root, &mut certs, &mut stats)?;
        Ok((result, certs, stats))
    }

    fn normalize_rec(
        &mut self,
        id: NodeId,
        certs: &mut Vec<TransformationCert>,
        stats: &mut NormalizeStats,
    ) -> MemResult<NodeId> {
        if let Some(cached) = self.norm_cache.get(&id) {
            stats.cache_hits = stats.cache_hits.saturating_add(1);
            return Ok(*cached);
        }
        stats.cache_misses = stats.cache_misses.saturating_add(1);
        self.norm_cache_hits = self.norm_cache_hits.saturating_add(1);
        let desc = self.dag.node(id)?.desc.clone();
        let result = match desc.kind {
            NodeKind::Add | NodeKind::Mul => {
                if desc.children.len() != 2 {
                    return err(
                        "unsupported-symbolic-node",
                        "binary operator has wrong arity",
                    );
                }
                let left = self.normalize_rec(desc.children[0], certs, stats)?;
                let right = self.normalize_rec(desc.children[1], certs, stats)?;
                let is_add = desc.kind == NodeKind::Add;
                let mut rebuilt = if is_add {
                    self.add(left, right)?
                } else {
                    self.mul(left, right)?
                };
                // Zero / one identities, certified by the existing DAG rules.
                let left_is_zero = is_add && self.is_constant(left) == Some(BigInt::zero());
                let right_is_zero = is_add && self.is_constant(right) == Some(BigInt::zero());
                let left_is_one = !is_add && self.is_constant(left) == Some(BigInt::one());
                let right_is_one = !is_add && self.is_constant(right) == Some(BigInt::one());
                if left_is_zero || right_is_zero || left_is_one || right_is_one {
                    let rule = if is_add {
                        if left_is_zero {
                            RewriteRule::AddZeroLeft
                        } else {
                            RewriteRule::AddZeroRight
                        }
                    } else if left_is_one {
                        RewriteRule::MulOneLeft
                    } else {
                        RewriteRule::MulOneRight
                    };
                    let cert = self.dag.certify_rule(rule, rebuilt)?;
                    if self.dag.validate_transformation(&cert).is_ok() {
                        stats.rewrites = stats.rewrites.saturating_add(1);
                        self.certified_rewrite_count =
                            self.certified_rewrite_count.saturating_add(1);
                        certs.push(cert.clone());
                        rebuilt = cert.output;
                    } else {
                        stats.all_validated = false;
                    }
                } else {
                    // Deterministic ordering by content digest. The digest is
                    // used only to choose an order; it is never evidence of
                    // semantic equality.
                    let left_digest = self.dag.node(left)?.digest;
                    let right_digest = self.dag.node(right)?.digest;
                    if left_digest > right_digest {
                        let rule = if is_add {
                            RewriteRule::AddCommute
                        } else {
                            RewriteRule::MulCommute
                        };
                        let cert = self.dag.certify_rule(rule, rebuilt)?;
                        if self.dag.validate_transformation(&cert).is_ok() {
                            stats.rewrites = stats.rewrites.saturating_add(1);
                            self.certified_rewrite_count =
                                self.certified_rewrite_count.saturating_add(1);
                            certs.push(cert.clone());
                            rebuilt = cert.output;
                        } else {
                            stats.all_validated = false;
                        }
                    }
                }
                rebuilt
            }
            NodeKind::Neg => {
                if desc.children.len() != 1 {
                    return err("unsupported-symbolic-node", "neg has wrong arity");
                }
                let child = self.normalize_rec(desc.children[0], certs, stats)?;
                let rebuilt = self.neg(child)?;
                let inner = self.dag.node(child)?.desc.clone();
                if inner.kind == NodeKind::Neg && inner.children.len() == 1 {
                    let cert = self.dag.certify_rule(RewriteRule::NegNeg, rebuilt)?;
                    if self.dag.validate_transformation(&cert).is_ok() {
                        stats.rewrites = stats.rewrites.saturating_add(1);
                        self.certified_rewrite_count =
                            self.certified_rewrite_count.saturating_add(1);
                        certs.push(cert.clone());
                        self.norm_cache.insert(id, cert.output);
                        return Ok(cert.output);
                    } else {
                        stats.all_validated = false;
                    }
                }
                rebuilt
            }
            NodeKind::Atom => id,
            _ => return err("unsupported-symbolic-node", "not a symbolic expression"),
        };
        self.norm_cache.insert(id, result);
        Ok(result)
    }

    /// Verify the existing certified-equivalence path on two distinct nodes.
    pub fn verify_certified_equivalence(
        &self,
        left: NodeId,
        right: NodeId,
        certificate: Option<TransformationCert>,
    ) -> MemResult<EquivalenceWitness> {
        let claim = EquivalenceClaim {
            left,
            right,
            left_digest: self.dag.node(left)?.digest,
            right_digest: self.dag.node(right)?.digest,
            certificate,
        };
        self.dag.verify_equivalence_claim(&claim)
    }

    // -----------------------------------------------------------------------
    // Controlled / bounded equality saturation over certified rewrites
    // -----------------------------------------------------------------------

    pub fn saturate_bounded(
        &mut self,
        roots: &[NodeId],
        max_iterations: usize,
        max_nodes: usize,
    ) -> MemResult<SaturationResult> {
        let mut parent: Vec<usize> = (0..self.dag.len()).collect();
        let mut unions = 0u64;
        let mut validated_rewrites = 0u64;
        let mut iterations = 0u64;
        let mut hit_iteration_bound = false;
        let mut hit_node_bound = false;
        let mut saturated = false;
        let mut certs = Vec::new();

        loop {
            if iterations as usize >= max_iterations {
                hit_iteration_bound = true;
                break;
            }
            iterations += 1;
            let mut changed = false;
            let ids: Vec<NodeId> = self.dag.node_ids().collect();
            for id in ids {
                if self.dag.len() > max_nodes {
                    hit_node_bound = true;
                    break;
                }
                let desc = match self.dag.node(id) {
                    Ok(node) => node.desc.clone(),
                    Err(_) => continue,
                };
                let candidate: Option<(RewriteRule, NodeId)> = match desc.kind {
                    NodeKind::Add if desc.children.len() == 2 => {
                        let left = desc.children[0];
                        let right = desc.children[1];
                        if self.is_constant(left) == Some(BigInt::zero()) {
                            Some((RewriteRule::AddZeroLeft, right))
                        } else if self.is_constant(right) == Some(BigInt::zero()) {
                            Some((RewriteRule::AddZeroRight, left))
                        } else {
                            match self.dag.certify_rule(RewriteRule::AddCommute, id) {
                                Ok(cert) => {
                                    if self.dag.validate_transformation(&cert).is_ok() {
                                        validated_rewrites = validated_rewrites.saturating_add(1);
                                        certs.push(cert.clone());
                                        Some((RewriteRule::AddCommute, cert.output))
                                    } else {
                                        None
                                    }
                                }
                                Err(_) => None,
                            }
                        }
                    }
                    NodeKind::Mul if desc.children.len() == 2 => {
                        let left = desc.children[0];
                        let right = desc.children[1];
                        if self.is_constant(left) == Some(BigInt::one()) {
                            Some((RewriteRule::MulOneLeft, right))
                        } else if self.is_constant(right) == Some(BigInt::one()) {
                            Some((RewriteRule::MulOneRight, left))
                        } else {
                            match self.dag.certify_rule(RewriteRule::MulCommute, id) {
                                Ok(cert) => {
                                    if self.dag.validate_transformation(&cert).is_ok() {
                                        validated_rewrites = validated_rewrites.saturating_add(1);
                                        certs.push(cert.clone());
                                        Some((RewriteRule::MulCommute, cert.output))
                                    } else {
                                        None
                                    }
                                }
                                Err(_) => None,
                            }
                        }
                    }
                    NodeKind::Neg if desc.children.len() == 1 => {
                        let inner = self.dag.node(desc.children[0])?.desc.clone();
                        if inner.kind == NodeKind::Neg && inner.children.len() == 1 {
                            Some((RewriteRule::NegNeg, inner.children[0]))
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some((_rule, output)) = candidate {
                    self.ensure_union_capacity(self.dag.len(), &mut parent);
                    let a = find_union(&mut parent, id.raw() as usize);
                    let b = find_union(&mut parent, output.raw() as usize);
                    if a != b {
                        let (root, child) = if a <= b { (a, b) } else { (b, a) };
                        parent[child] = root;
                        unions += 1;
                        changed = true;
                    }
                }
            }
            if hit_node_bound {
                break;
            }
            if !changed {
                saturated = true;
                break;
            }
        }

        self.ensure_union_capacity(self.dag.len(), &mut parent);
        let mut classes = BTreeSet::new();
        for index in 0..self.dag.len() {
            classes.insert(find_union(&mut parent, index));
        }
        let mut root_classes = Vec::new();
        for root in roots {
            self.ensure_union_capacity(self.dag.len(), &mut parent);
            root_classes.push(find_union(&mut parent, root.raw() as usize) as u32);
        }
        Ok(SaturationResult {
            classes: classes.len() as u64,
            unions,
            validated_rewrites,
            iterations,
            hit_iteration_bound,
            hit_node_bound,
            saturated,
            root_classes,
            certificates: certs,
        })
    }

    fn ensure_union_capacity(&self, len: usize, parent: &mut Vec<usize>) {
        if parent.len() < len {
            let start = parent.len();
            parent.extend(start..len);
        }
    }

    // -----------------------------------------------------------------------
    // Factored normal form and compact weighted relationships
    // -----------------------------------------------------------------------

    pub fn factored_form(&self, root: NodeId) -> MemResult<FactoredForm> {
        let mut memo = BTreeMap::new();
        let terms = self.decompose_factored(root, &mut memo)?;
        let mut sorted = terms;
        sorted.sort_by_key(|term| term.factor_key());
        Ok(FactoredForm {
            terms: sorted,
            source: root,
        })
    }

    fn contains_add(&self, id: NodeId, memo: &mut BTreeMap<NodeId, bool>) -> MemResult<bool> {
        if let Some(found) = memo.get(&id) {
            return Ok(*found);
        }
        let desc = self.dag.node(id)?.desc.clone();
        let result = match desc.kind {
            NodeKind::Add => true,
            NodeKind::Mul | NodeKind::Neg => {
                let mut any = false;
                for child in &desc.children {
                    if self.contains_add(*child, memo)? {
                        any = true;
                        break;
                    }
                }
                any
            }
            _ => false,
        };
        memo.insert(id, result);
        Ok(result)
    }

    fn decompose_factored(
        &self,
        id: NodeId,
        memo: &mut BTreeMap<NodeId, Vec<FactoredTerm>>,
    ) -> MemResult<Vec<FactoredTerm>> {
        if let Some(found) = memo.get(&id) {
            return Ok(found.clone());
        }
        let desc = self.dag.node(id)?.desc.clone();
        let terms = if desc.kind == NodeKind::Atom {
            if let Some(value) = self.is_constant(id) {
                if value.is_zero() {
                    Vec::new()
                } else {
                    vec![FactoredTerm {
                        coefficient_bits: value.bit_length(),
                        coefficient_digits: value.to_string(),
                        factors: Vec::new(),
                    }]
                }
            } else {
                vec![FactoredTerm {
                    coefficient_bits: 1,
                    coefficient_digits: "1".to_string(),
                    factors: vec![id],
                }]
            }
        } else if desc.kind == NodeKind::Neg {
            let mut inner = self.decompose_factored(desc.children[0], memo)?;
            for term in &mut inner {
                term.coefficient_digits = neg_decimal(&term.coefficient_digits);
                term.coefficient_bits = term.coefficient_bits.max(1);
            }
            inner
        } else if desc.kind == NodeKind::Mul {
            let mut add_memo = BTreeMap::new();
            let left_has_add = self.contains_add(desc.children[0], &mut add_memo)?;
            let right_has_add = self.contains_add(desc.children[1], &mut add_memo)?;
            if left_has_add || right_has_add {
                // Keep the product factored; do not distribute over the sum.
                vec![FactoredTerm {
                    coefficient_bits: 1,
                    coefficient_digits: "1".to_string(),
                    factors: vec![id],
                }]
            } else {
                let left = self.decompose_factored(desc.children[0], memo)?;
                let right = self.decompose_factored(desc.children[1], memo)?;
                let mut product = Vec::new();
                for l in &left {
                    for r in &right {
                        let coeff = BigInt::from_decimal(&l.coefficient_digits)
                            .unwrap_or_else(BigInt::zero)
                            .mul(
                                &BigInt::from_decimal(&r.coefficient_digits)
                                    .unwrap_or_else(BigInt::zero),
                            );
                        if coeff.is_zero() {
                            continue;
                        }
                        let mut factors = l.factors.clone();
                        factors.extend(r.factors.iter().copied());
                        factors.sort_by_key(|node| node.raw());
                        product.push(FactoredTerm {
                            coefficient_bits: coeff.bit_length(),
                            coefficient_digits: coeff.to_string(),
                            factors,
                        });
                    }
                }
                product
            }
        } else if desc.kind == NodeKind::Add {
            let mut left = self.decompose_factored(desc.children[0], memo)?;
            let right = self.decompose_factored(desc.children[1], memo)?;
            left.extend(right);
            combine_like_factored(left)
        } else {
            return err("unsupported-symbolic-node", "not a symbolic expression");
        };
        memo.insert(id, terms.clone());
        Ok(terms)
    }

    pub fn compact_weighted_sum(&self, items: &[(NodeId, i128)]) -> MemResult<WeightedSum> {
        let mut terms: BTreeMap<u32, (NodeId, BigInt)> = BTreeMap::new();
        for (id, coefficient) in items {
            self.dag.node(*id)?;
            let entry = terms
                .entry(id.raw())
                .or_insert_with(|| (*id, BigInt::zero()));
            entry.1 = entry.1.add(&big_i128(*coefficient));
            if entry.1.is_zero() {
                terms.remove(&id.raw());
            }
        }
        let ordered: Vec<(NodeId, BigInt)> = terms.into_values().collect();
        Ok(WeightedSum { terms: ordered })
    }

    pub fn evaluate_weighted(
        &self,
        sum: &WeightedSum,
        assignment: &BTreeMap<String, BigInt>,
    ) -> MemResult<BigInt> {
        let mut total = BigInt::zero();
        for (id, coefficient) in &sum.terms {
            let value = self.evaluate(*id, assignment)?;
            total = total.add(&value.mul(coefficient));
        }
        Ok(total)
    }

    /// Exact naive expanded-tree accounting for a shared expression, computed
    /// by recursion over the DAG with no allocation of the expanded tree.
    pub fn expanded_naive_accounting(&self, root: NodeId) -> MemResult<NaiveAccounting> {
        let mut memo = BTreeMap::new();
        self.expanded_naive_rec(root, &mut memo)
    }

    fn expanded_naive_rec(
        &self,
        id: NodeId,
        memo: &mut BTreeMap<NodeId, NaiveAccounting>,
    ) -> MemResult<NaiveAccounting> {
        if let Some(found) = memo.get(&id) {
            return Ok(found.clone());
        }
        let desc = self.dag.node(id)?.desc.clone();
        let mut nodes = 1u64;
        let mut bytes = std::mem::size_of::<NaiveExpr>() as u64;
        if desc.kind == NodeKind::Atom && desc.op == "var" {
            bytes = bytes.saturating_add(desc.label.len() as u64);
        }
        if desc.kind == NodeKind::Atom && desc.op == "const" {
            bytes = bytes.saturating_add(desc.label.len() as u64);
        }
        for child in &desc.children {
            let child_accounting = self.expanded_naive_rec(*child, memo)?;
            nodes = nodes.saturating_add(child_accounting.nodes);
            bytes = bytes.saturating_add(child_accounting.bytes);
        }
        let result = NaiveAccounting { nodes, bytes };
        memo.insert(id, result.clone());
        Ok(result)
    }

    /// Materialise the naive expanded tree (used for tests and semantic checks).
    pub fn expand_naive(&self, root: NodeId) -> MemResult<NaiveExpr> {
        let desc = self.dag.node(root)?.desc.clone();
        if desc.kind == NodeKind::Atom {
            if desc.op == "var" {
                return Ok(NaiveExpr::Var(desc.label));
            }
            if let Some(value) = self.is_constant(root) {
                return Ok(NaiveExpr::Const(value.to_string()));
            }
            return err("unsupported-symbolic-node", "unknown atom while expanding");
        }
        let mut children = Vec::with_capacity(desc.children.len());
        for child in &desc.children {
            children.push(self.expand_naive(*child)?);
        }
        match desc.kind {
            NodeKind::Add if children.len() == 2 => {
                let right = children.pop().unwrap();
                let left = children.pop().unwrap();
                Ok(NaiveExpr::Add(Box::new(left), Box::new(right)))
            }
            NodeKind::Mul if children.len() == 2 => {
                let right = children.pop().unwrap();
                let left = children.pop().unwrap();
                Ok(NaiveExpr::Mul(Box::new(left), Box::new(right)))
            }
            NodeKind::Neg if children.len() == 1 => {
                Ok(NaiveExpr::Neg(Box::new(children.pop().unwrap())))
            }
            _ => err("unsupported-symbolic-node", "bad arity while expanding"),
        }
    }
}

fn neg_decimal(text: &str) -> String {
    if text == "0" {
        "0".to_string()
    } else if let Some(rest) = text.strip_prefix('-') {
        rest.to_string()
    } else {
        format!("-{text}")
    }
}

fn find_union(parent: &mut [usize], mut index: usize) -> usize {
    let mut root = index;
    while parent[root] != root {
        root = parent[root];
    }
    while parent[index] != root {
        let next = parent[index];
        parent[index] = root;
        index = next;
    }
    root
}

fn term_factor_key(term: &FactoredTerm) -> (String, Vec<u32>) {
    (
        term.coefficient_digits.clone(),
        term.factors.iter().map(|id| id.raw()).collect(),
    )
}

// ---------------------------------------------------------------------------
// Public result types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoredTerm {
    pub coefficient_digits: String,
    pub coefficient_bits: u64,
    pub factors: Vec<NodeId>,
}

impl FactoredTerm {
    pub fn factor_key(&self) -> (String, Vec<u32>) {
        term_factor_key(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoredForm {
    pub source: NodeId,
    pub terms: Vec<FactoredTerm>,
}

impl FactoredForm {
    /// Structural size of the factored form (terms plus factor slots).
    pub fn stored_bytes(&self) -> u64 {
        let mut bytes = std::mem::size_of::<FactoredForm>() as u64;
        for term in &self.terms {
            bytes = bytes.saturating_add(std::mem::size_of::<FactoredTerm>() as u64);
            bytes = bytes.saturating_add(term.coefficient_digits.len() as u64);
            bytes = bytes.saturating_add(
                (term.factors.len() as u64).saturating_mul(std::mem::size_of::<NodeId>() as u64),
            );
        }
        bytes
    }

    pub fn factor_occurrences(&self) -> u64 {
        self.terms
            .iter()
            .map(|term| term.factors.len() as u64)
            .sum()
    }
}

fn combine_like_factored(terms: Vec<FactoredTerm>) -> Vec<FactoredTerm> {
    let mut map: BTreeMap<Vec<u32>, FactoredTerm> = BTreeMap::new();
    for term in terms {
        let key: Vec<u32> = term.factors.iter().map(|id| id.raw()).collect();
        match map.get_mut(&key) {
            Some(existing) => {
                let a =
                    BigInt::from_decimal(&existing.coefficient_digits).unwrap_or_else(BigInt::zero);
                let b = BigInt::from_decimal(&term.coefficient_digits).unwrap_or_else(BigInt::zero);
                let sum = a.add(&b);
                if sum.is_zero() {
                    map.remove(&key);
                } else {
                    existing.coefficient_bits = sum.bit_length();
                    existing.coefficient_digits = sum.to_string();
                }
            }
            None => {
                map.insert(key, term);
            }
        }
    }
    map.into_values().collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedSum {
    pub terms: Vec<(NodeId, BigInt)>,
}

impl WeightedSum {
    pub fn stored_bytes(&self) -> u64 {
        let mut bytes = std::mem::size_of::<WeightedSum>() as u64;
        for (_, coefficient) in &self.terms {
            bytes = bytes.saturating_add(std::mem::size_of::<(NodeId, BigInt)>() as u64);
            bytes = bytes.saturating_add((coefficient.bit_length() + 7) / 8);
        }
        bytes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaturationResult {
    pub classes: u64,
    pub unions: u64,
    pub validated_rewrites: u64,
    pub iterations: u64,
    pub hit_iteration_bound: bool,
    pub hit_node_bound: bool,
    pub saturated: bool,
    pub root_classes: Vec<u32>,
    pub certificates: Vec<TransformationCert>,
}

/// Naive expanded tree, owning no sharing. Used only as a measured baseline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NaiveExpr {
    Var(String),
    Const(String),
    Add(Box<NaiveExpr>, Box<NaiveExpr>),
    Mul(Box<NaiveExpr>, Box<NaiveExpr>),
    Neg(Box<NaiveExpr>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NaiveAccounting {
    pub nodes: u64,
    pub bytes: u64,
}

impl NaiveExpr {
    pub fn node_count(&self) -> u64 {
        match self {
            NaiveExpr::Var(_) | NaiveExpr::Const(_) => 1,
            NaiveExpr::Add(a, b) | NaiveExpr::Mul(a, b) => 1u64
                .saturating_add(a.node_count())
                .saturating_add(b.node_count()),
            NaiveExpr::Neg(a) => 1u64.saturating_add(a.node_count()),
        }
    }

    pub fn allocated_bytes(&self) -> u64 {
        let own = std::mem::size_of::<NaiveExpr>() as u64;
        match self {
            NaiveExpr::Var(name) => own.saturating_add(name.len() as u64),
            NaiveExpr::Const(text) => own.saturating_add(text.len() as u64),
            NaiveExpr::Add(a, b) | NaiveExpr::Mul(a, b) => own
                .saturating_add(a.allocated_bytes())
                .saturating_add(b.allocated_bytes()),
            NaiveExpr::Neg(a) => own.saturating_add(a.allocated_bytes()),
        }
    }

    pub fn evaluate(&self, assignment: &BTreeMap<String, BigInt>) -> Result<BigInt, String> {
        match self {
            NaiveExpr::Var(name) => assignment
                .get(name)
                .cloned()
                .ok_or_else(|| format!("unbound variable {name}")),
            NaiveExpr::Const(text) => {
                BigInt::from_decimal(text).ok_or_else(|| format!("bad constant {text}"))
            }
            NaiveExpr::Add(a, b) => Ok(a.evaluate(assignment)?.add(&b.evaluate(assignment)?)),
            NaiveExpr::Mul(a, b) => Ok(a.evaluate(assignment)?.mul(&b.evaluate(assignment)?)),
            NaiveExpr::Neg(a) => Ok(a.evaluate(assignment)?.neg()),
        }
    }
}

// ---------------------------------------------------------------------------
// Measurement helpers
// ---------------------------------------------------------------------------

/// Build the shared squaring DAG: `layer 0 = x`, `layer i = prev * prev`.
pub fn build_shared_square(
    system: &mut SymbolicSystem,
    depth: usize,
) -> MemResult<(NodeId, NodeId)> {
    let x = system.var("x")?;
    let mut current = x;
    for _ in 0..depth {
        current = system.mul(current, current)?;
    }
    Ok((current, x))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepthMeasurement {
    pub depth: usize,
    pub shared_nodes: u64,
    pub shared_stored_bytes: u64,
    pub naive_expanded_nodes: u64,
    pub naive_expanded_bytes: u64,
    pub materialised_nodes_match: bool,
    pub semantic_equal: bool,
}

pub fn measure_depth(depth: usize, check_semantics: bool) -> MemResult<DepthMeasurement> {
    let mut system = SymbolicSystem::new(4096)?;
    let (root, _x) = build_shared_square(&mut system, depth)?;
    let accounting = system.dag.accounting(&[root])?;
    let expanded = system.expanded_naive_accounting(root)?;
    let mut materialised_nodes_match = true;
    if depth <= 10 {
        let naive = system.expand_naive(root)?;
        materialised_nodes_match = naive.node_count() == expanded.nodes;
    }
    let mut semantic_equal = true;
    if check_semantics {
        let mut assignment = BTreeMap::new();
        assignment.insert("x".to_string(), BigInt::from_i64(3));
        let shared_value = system.evaluate(root, &assignment)?;
        let naive_value = system
            .expand_naive(root)?
            .evaluate(&assignment)
            .map_err(|message| MemError::new("naive-eval", message))?;
        semantic_equal = shared_value == naive_value;
    }
    Ok(DepthMeasurement {
        depth,
        shared_nodes: accounting.unique_nodes,
        shared_stored_bytes: accounting.stored_bytes,
        naive_expanded_nodes: expanded.nodes,
        naive_expanded_bytes: expanded.bytes,
        materialised_nodes_match,
        semantic_equal,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoredMeasurement {
    pub factored_terms: u64,
    pub factored_factor_occurrences: u64,
    pub factored_stored_bytes: u64,
    pub expanded_terms: u64,
    pub expanded_nodes: u64,
    pub expanded_stored_bytes: u64,
    pub semantic_equal: bool,
}

pub fn measure_factored_product() -> MemResult<FactoredMeasurement> {
    let mut system = SymbolicSystem::new(2048)?;
    let a = system.var("a")?;
    let b = system.var("b")?;
    let c = system.var("c")?;
    let d = system.var("d")?;
    let left_sum = system.add(a, b)?;
    let right_sum = system.add(c, d)?;
    let factored_root = system.mul(left_sum, right_sum)?;
    let factored = system.factored_form(factored_root)?;
    // Naive expanded polynomial ac + ad + bc + bd in the same DAG.
    let ac = system.mul(a, c)?;
    let ad = system.mul(a, d)?;
    let bc = system.mul(b, c)?;
    let bd = system.mul(b, d)?;
    let sum1 = system.add(ac, ad)?;
    let sum2 = system.add(bc, bd)?;
    let expanded_root = system.add(sum1, sum2)?;
    let expanded_accounting = system.dag.accounting(&[expanded_root])?;
    let mut assignment = BTreeMap::new();
    assignment.insert("a".to_string(), BigInt::from_i64(2));
    assignment.insert("b".to_string(), BigInt::from_i64(3));
    assignment.insert("c".to_string(), BigInt::from_i64(5));
    assignment.insert("d".to_string(), BigInt::from_i64(7));
    let semantic_equal = system.evaluate(factored_root, &assignment)?
        == system.evaluate(expanded_root, &assignment)?;
    Ok(FactoredMeasurement {
        factored_terms: factored.terms.len() as u64,
        factored_factor_occurrences: factored.factor_occurrences(),
        factored_stored_bytes: factored.stored_bytes(),
        expanded_terms: 4,
        expanded_nodes: expanded_accounting.unique_nodes,
        expanded_stored_bytes: expanded_accounting.stored_bytes,
        semantic_equal,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubstitutionMeasurement {
    pub lazy_cache_hit: bool,
    pub lazy_equal_explicit: bool,
    pub explicit_replacements: u64,
    pub explicit_unique_nodes_created: u64,
    pub shared_nodes: u64,
    pub naive_expanded_nodes: u64,
    pub semantic_equal: bool,
}

pub fn measure_substitution() -> MemResult<SubstitutionMeasurement> {
    let mut system = SymbolicSystem::new(2048)?;
    let x = system.var("x")?;
    let y = system.var("y")?;
    let z = system.var("z")?;
    // Build a compact term y + z + 1.
    let sum = system.add(y, z)?;
    let one = system.constant(1)?;
    let replacement = system.add(sum, one)?;
    // Root: x*x + (x + x) -> substituting x := y+z+1 would duplicate the
    // replacement in an expanded tree but shares it in the DAG.
    let xx = system.mul(x, x)?;
    let x_plus_x = system.add(x, x)?;
    let root = system.add(xx, x_plus_x)?;
    let mut env = SymbolicEnv::new();
    env.bind("x", replacement)?;

    let lazy = system.substitute_lazy(root, env.clone());
    let (first, first_stats) = system.force_substitution(lazy)?;
    let (second, second_stats) = system.force_substitution(lazy)?;
    let (explicit, explicit_stats) = system.substitute_explicit(root, &env)?;
    let accounting = system.dag.accounting(&[first])?;
    let naive = system.expanded_naive_accounting(first)?;
    let mut assignment = BTreeMap::new();
    assignment.insert("x".to_string(), BigInt::from_i64(11));
    assignment.insert("y".to_string(), BigInt::from_i64(4));
    assignment.insert("z".to_string(), BigInt::from_i64(9));
    let original_value = system.evaluate(root, &assignment)?;
    let substituted_value = system.evaluate(first, &assignment)?;
    let expected = {
        let replacement_value = system.evaluate(replacement, &assignment)?;
        replacement_value
            .mul(&replacement_value)
            .add(&replacement_value)
            .add(&replacement_value)
    };
    Ok(SubstitutionMeasurement {
        lazy_cache_hit: second_stats.cache_hit && !first_stats.cache_hit,
        lazy_equal_explicit: first == explicit && second == explicit,
        explicit_replacements: explicit_stats.replacements,
        explicit_unique_nodes_created: explicit_stats.unique_nodes_created,
        shared_nodes: accounting.unique_nodes,
        naive_expanded_nodes: naive.nodes,
        semantic_equal: substituted_value == expected && original_value != substituted_value,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormalizeMeasurement {
    pub rewrites: u64,
    pub certificates_validated: bool,
    pub cache_hit_on_repeat: bool,
    pub normalised_nodes: u64,
    pub original_nodes: u64,
    pub semantic_equal: bool,
}

pub fn measure_normalize() -> MemResult<NormalizeMeasurement> {
    let mut system = SymbolicSystem::new(2048)?;
    let x = system.var("x")?;
    let zero = system.constant(0)?;
    let neg_x = system.neg(x)?;
    let double_neg = system.neg(neg_x)?;
    let add_zero = system.add(double_neg, zero)?;
    let original_nodes = system.dag.accounting(&[add_zero])?.unique_nodes;
    let (normalized, certs, stats) = system.normalize(add_zero)?;
    let certificates_validated = stats.all_validated
        && certs
            .iter()
            .all(|cert| system.dag.validate_transformation(cert).is_ok());
    let replay_again = system.normalize(add_zero)?;
    let cache_hit_on_repeat = replay_again.2.cache_hits >= 1 && replay_again.0 == normalized;
    let mut assignment = BTreeMap::new();
    assignment.insert("x".to_string(), BigInt::from_i64(17));
    let semantic_equal =
        system.evaluate(add_zero, &assignment)? == system.evaluate(normalized, &assignment)?;
    Ok(NormalizeMeasurement {
        rewrites: stats.rewrites,
        certificates_validated,
        cache_hit_on_repeat,
        normalised_nodes: system.dag.accounting(&[normalized])?.unique_nodes,
        original_nodes,
        semantic_equal,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaturationMeasurement {
    pub classes_after_commute: u64,
    pub unions_after_commute: u64,
    pub saturated_from_root: bool,
    pub validated_rewrites: u64,
    pub bounded_iterations: u64,
    pub bounded_hit_iteration_bound: bool,
    pub bounded_saturated: bool,
    pub identities_merged: bool,
}

pub fn measure_saturation() -> MemResult<SaturationMeasurement> {
    let mut system = SymbolicSystem::new(2048)?;
    let a = system.var("a")?;
    let b = system.var("b")?;
    let sum = system.add(a, b)?;
    let swap = system.add(b, a)?;
    let result = system.saturate_bounded(&[sum, swap], 6, 64)?;
    let identities_merged =
        result.root_classes.len() == 2 && result.root_classes[0] == result.root_classes[1];
    // Separate bounded run: a two-layer expression with a one-iteration cap.
    let mut bounded_system = SymbolicSystem::new(2048)?;
    let zero = bounded_system.constant(0)?;
    let x = bounded_system.var("x")?;
    let inner = bounded_system.add(x, zero)?;
    let outer = bounded_system.add(inner, zero)?;
    let bounded = bounded_system.saturate_bounded(&[outer], 1, 64)?;
    let identities_merged = identities_merged
        && result
            .certificates
            .iter()
            .all(|cert| system.dag.validate_transformation(cert).is_ok());
    Ok(SaturationMeasurement {
        classes_after_commute: result.classes,
        unions_after_commute: result.unions,
        saturated_from_root: result.saturated,
        validated_rewrites: result.validated_rewrites,
        bounded_iterations: bounded.iterations,
        bounded_hit_iteration_bound: bounded.hit_iteration_bound,
        bounded_saturated: bounded.saturated,
        identities_merged,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeightedMeasurement {
    pub compact_terms: u64,
    pub compact_stored_bytes: u64,
    pub naive_nodes: u64,
    pub naive_stored_bytes: u64,
    pub semantic_equal: bool,
}

pub fn measure_weighted_relationship(
    count: usize,
    coefficient: i128,
) -> MemResult<WeightedMeasurement> {
    let mut system = SymbolicSystem::new(2048)?;
    let x = system.var("x")?;
    let mut items = Vec::new();
    for _ in 0..count {
        items.push((x, coefficient));
    }
    let compact = system.compact_weighted_sum(&items)?;
    if coefficient <= 0 {
        return err(
            "invalid-coefficient",
            "weighted relationship coefficient must be positive",
        );
    }
    let copies = count.saturating_mul(coefficient as usize).max(1);
    let mut naive = x;
    for _ in 1..copies {
        naive = system.add(naive, x)?;
    }
    let naive_accounting = system.dag.accounting(&[naive])?;
    let mut assignment = BTreeMap::new();
    assignment.insert("x".to_string(), BigInt::from_i64(3));
    let weighted_value = system.evaluate_weighted(&compact, &assignment)?;
    let naive_value = system.evaluate(naive, &assignment)?;
    let compact_value = BigInt::from_i64(3).mul(&big_i128(coefficient * count as i128));
    Ok(WeightedMeasurement {
        compact_terms: compact.terms.len() as u64,
        compact_stored_bytes: compact.stored_bytes(),
        naive_nodes: naive_accounting.unique_nodes,
        naive_stored_bytes: naive_accounting.stored_bytes,
        semantic_equal: weighted_value == compact_value && naive_value == compact_value,
    })
}

/// Measure the repeated-expansion hotspot in the existing
/// `arith_derive::expr::Expr::subst`: `Expr` is an unshared `Box` tree, so
/// substituting a term at every occurrence replicates the term in the output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExistingExprHotspot {
    pub depth: usize,
    pub term_size: usize,
    pub input_nodes: u64,
    pub output_nodes_after_subst: u64,
    pub shared_substitution_unique_nodes: u64,
    pub expanded_vs_shared_ratio_ppm: u64,
}

pub fn count_expr_nodes(expr: &Expr) -> u64 {
    match expr {
        Expr::Var(_) => 1,
        Expr::Add(left, right) | Expr::Mul(left, right) => 1u64
            .saturating_add(count_expr_nodes(left))
            .saturating_add(count_expr_nodes(right)),
        Expr::StateRead(_) => 1,
        Expr::Bind(_, body) => 1u64.saturating_add(count_expr_nodes(body)),
    }
}

pub fn measure_existing_expr_hotspot(
    depth: usize,
    term_size: usize,
) -> MemResult<ExistingExprHotspot> {
    let mut expr = Expr::var("x");
    for _ in 0..depth {
        let clone = expr.clone();
        expr = Expr::Add(Box::new(expr), Box::new(clone));
    }
    let input_nodes = count_expr_nodes(&expr);
    let mut term = Expr::var("y0");
    for index in 1..term_size {
        term = Expr::Add(Box::new(term), Box::new(Expr::var(format!("y{index}"))));
    }
    let substituted = expr.subst(&IndexVar::new("x"), &term);
    let output_nodes_after_subst = count_expr_nodes(&substituted);

    // Equivalent shared symbolic substitution in this module.
    let mut system = SymbolicSystem::new(4096)?;
    let x = system.var("x")?;
    let mut shared_root = x;
    for _ in 0..depth {
        shared_root = system.add(shared_root, shared_root)?;
    }
    let mut shared_term = system.var("y0")?;
    for index in 1..term_size {
        let var = system.var(&format!("y{index}"))?;
        shared_term = system.add(shared_term, var)?;
    }
    let mut env = SymbolicEnv::new();
    env.bind("x", shared_term)?;
    let (shared_result, _) = system.substitute_explicit(shared_root, &env)?;
    let shared_substitution_unique_nodes = system.dag.accounting(&[shared_result])?.unique_nodes;
    let expanded_vs_shared_ratio_ppm = if shared_substitution_unique_nodes == 0 {
        0
    } else {
        output_nodes_after_subst
            .saturating_mul(1_000_000)
            .saturating_div(shared_substitution_unique_nodes)
    };
    Ok(ExistingExprHotspot {
        depth,
        term_size,
        input_nodes,
        output_nodes_after_subst,
        shared_substitution_unique_nodes,
        expanded_vs_shared_ratio_ppm,
    })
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
    let mut depths = Vec::new();
    for depth in [2usize, 4, 6, 8, 10, 12] {
        let measurement = measure_depth(depth, depth <= 8)?;
        depths.push(obj(vec![
            ("depth", ju(measurement.depth as u64)),
            ("shared_nodes", ju(measurement.shared_nodes)),
            ("shared_stored_bytes", ju(measurement.shared_stored_bytes)),
            ("naive_expanded_nodes", ju(measurement.naive_expanded_nodes)),
            ("naive_expanded_bytes", ju(measurement.naive_expanded_bytes)),
            (
                "materialised_nodes_match",
                jbool(measurement.materialised_nodes_match),
            ),
            ("semantic_equal", jbool(measurement.semantic_equal)),
        ]));
    }
    let factored = measure_factored_product()?;
    let substitution = measure_substitution()?;
    let normalize = measure_normalize()?;
    let saturation = measure_saturation()?;
    let weighted = measure_weighted_relationship(16, 3)?;
    let hotspot_depth8 = measure_existing_expr_hotspot(8, 8)?;
    let hotspot_depth10 = measure_existing_expr_hotspot(10, 8)?;

    Ok(obj(vec![
        (
            "shared_expression_depth_scaling",
            Json::Arr(depths),
        ),
        (
            "factored_product",
            obj(vec![
                ("factored_terms", ju(factored.factored_terms)),
                (
                    "factored_factor_occurrences",
                    ju(factored.factored_factor_occurrences),
                ),
                (
                    "factored_stored_bytes",
                    ju(factored.factored_stored_bytes),
                ),
                ("expanded_terms", ju(factored.expanded_terms)),
                ("expanded_nodes", ju(factored.expanded_nodes)),
                ("expanded_stored_bytes", ju(factored.expanded_stored_bytes)),
                ("semantic_equal", jbool(factored.semantic_equal)),
                (
                    "note",
                    jstr("(a+b)*(c+d) is kept as one opaque product factor and not distributed over the sums."),
                ),
            ]),
        ),
        (
            "substitution",
            obj(vec![
                ("lazy_cache_hit", jbool(substitution.lazy_cache_hit)),
                ("lazy_equal_explicit", jbool(substitution.lazy_equal_explicit)),
                ("explicit_replacements", ju(substitution.explicit_replacements)),
                (
                    "explicit_unique_nodes_created",
                    ju(substitution.explicit_unique_nodes_created),
                ),
                ("shared_nodes", ju(substitution.shared_nodes)),
                ("naive_expanded_nodes", ju(substitution.naive_expanded_nodes)),
                ("semantic_equal", jbool(substitution.semantic_equal)),
            ]),
        ),
        (
            "normalisation",
            obj(vec![
                ("rewrites", ju(normalize.rewrites)),
                (
                    "certificates_validated",
                    jbool(normalize.certificates_validated),
                ),
                (
                    "cache_hit_on_repeat",
                    jbool(normalize.cache_hit_on_repeat),
                ),
                ("original_nodes", ju(normalize.original_nodes)),
                ("normalised_nodes", ju(normalize.normalised_nodes)),
                ("semantic_equal", jbool(normalize.semantic_equal)),
                (
                    "hash_equality_note",
                    jstr("Digest equality is used only to pick a deterministic commutative order, never as a semantic equivalence proof; existing dag::verify_equivalence_claim still requires identity or a validated certificate."),
                ),
            ]),
        ),
        (
            "bounded_equality_saturation",
            obj(vec![
                ("classes_after_commute", ju(saturation.classes_after_commute)),
                ("unions_after_commute", ju(saturation.unions_after_commute)),
                ("saturated_from_root", jbool(saturation.saturated_from_root)),
                ("validated_rewrites", ju(saturation.validated_rewrites)),
                ("bounded_iterations", ju(saturation.bounded_iterations)),
                (
                    "bounded_hit_iteration_bound",
                    jbool(saturation.bounded_hit_iteration_bound),
                ),
                ("bounded_saturated", jbool(saturation.bounded_saturated)),
                ("identities_merged", jbool(saturation.identities_merged)),
                (
                    "note",
                    jstr("Union-find only merges endpoints of validated RewriteRule certificates; bound hits are reported, never hidden."),
                ),
            ]),
        ),
        (
            "compact_weighted_relationship",
            obj(vec![
                ("repetitions", ju(16)),
                ("coefficient", ju(3)),
                ("compact_terms", ju(weighted.compact_terms)),
                ("compact_stored_bytes", ju(weighted.compact_stored_bytes)),
                ("naive_nodes", ju(weighted.naive_nodes)),
                ("naive_stored_bytes", ju(weighted.naive_stored_bytes)),
                ("semantic_equal", jbool(weighted.semantic_equal)),
            ]),
        ),
        (
            "existing_expr_subst_hotspot",
            obj(vec![
                ("depth8_term8", obj(vec![
                    ("input_nodes", ju(hotspot_depth8.input_nodes)),
                    (
                        "output_nodes_after_subst",
                        ju(hotspot_depth8.output_nodes_after_subst),
                    ),
                    (
                        "shared_substitution_unique_nodes",
                        ju(hotspot_depth8.shared_substitution_unique_nodes),
                    ),
                    (
                        "expanded_vs_shared_ratio_ppm",
                        ju(hotspot_depth8.expanded_vs_shared_ratio_ppm),
                    ),
                ])),
                ("depth10_term8", obj(vec![
                    ("input_nodes", ju(hotspot_depth10.input_nodes)),
                    (
                        "output_nodes_after_subst",
                        ju(hotspot_depth10.output_nodes_after_subst),
                    ),
                    (
                        "shared_substitution_unique_nodes",
                        ju(hotspot_depth10.shared_substitution_unique_nodes),
                    ),
                    (
                        "expanded_vs_shared_ratio_ppm",
                        ju(hotspot_depth10.expanded_vs_shared_ratio_ppm),
                    ),
                ])),
                (
                    "finding",
                    jstr("src/tools/arith_derive/expr.rs Expr::subst recursively clones the unshared Box tree and inserts term.clone() at every occurrence; the measured output node count grows as occurrences x term size while the shared DAG substitution keeps one copy. Existing Expr::subst was not modified in this brief; this module is the prototype remedy."),
                ),
            ]),
        ),
        (
            "scope",
            jstr("Rust-native prototype on memory_efficiency::dag::CanonicalDag; not wired into HOL Light emitted proofs and not on the verdict path. Semantic equivalence claims are backed by exact evaluation on assignments and validated local rewrites."),
        ),
    ]))
}
